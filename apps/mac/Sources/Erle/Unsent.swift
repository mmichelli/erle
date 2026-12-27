// What was typed and is not yet in the documents: on its way to the service, or waiting for one
// that is away. It stays on the page, and is sent in the order it was typed. The promises are in
// spec/Together.tla, and the tests walk this code at random against them.
import Foundation

struct Unsent {
    enum What: Equatable {
        /// A new paragraph after a part, or first after -1.
        case add(after: Int)
        case rework(Int)
        case cut(Int)
    }

    struct Change: Equatable {
        /// Made up once, so that a change that is sent again is written once.
        let once: String
        let name: String
        var what: What
        let text: String
        /// What the part read when it was typed in.
        var was: String
        /// The number it has on the page until the service gives it one: under -1.
        let local: Int
        /// The service said no. It is not sent again before something more is typed in its document.
        var refused = false
    }

    /// A field that the caret is in.
    private struct Field: Hashable {
        let name: String
        let part: Int
    }

    private(set) var all: [Change] = []
    /// The numbers the service gave to new paragraphs, by the ones they had here.
    private(set) var stands: [Int: Int] = [:]
    /// What each field read when its words were last taken from the page, or handed in. The part
    /// may read otherwise by now, and that is not what is being typed over.
    private var fields: [Field: String] = [:]
    private var last = -1

    /// The oldest that is to be sent.
    var next: Change? { all.first { !$0.refused } }

    func holds(_ name: String) -> Bool { all.contains { $0.name == name } }

    /// The caret is in a part, and its field reads as the part does.
    mutating func enter(_ id: Int, _ text: String, in name: String) { fields[Field(name: name, part: id)] = text }

    mutating func leave(_ id: Int, in name: String) { fields[Field(name: name, part: id)] = nil }

    /// A part that read `was` was typed in. False if that is nothing new.
    mutating func rewrite(_ id: Int, _ was: String, _ text: String, in name: String) -> Bool {
        let field = Field(name: name, part: id)
        var stood = fields[field] ?? was
        guard text != stood else { return false }
        if fields[field] != nil { fields[field] = text }
        // What was refused was never written: this stands for both.
        if let at = all.firstIndex(where: { $0.refused && $0.name == name && $0.text == stood }) { stood = all.remove(at: at).was }
        if text != stood { wait(text.isEmpty ? .cut(id) : .rework(id), text, stood, name) }
        return true
    }

    /// A new paragraph was typed. Gives back its number on the page.
    mutating func add(_ text: String, after: Int, in name: String) -> Int {
        wait(.add(after: after), text, "", name)
        return last
    }

    private mutating func wait(_ what: What, _ text: String, _ was: String, _ name: String) {
        for at in all.indices where all[at].name == name { all[at].refused = false }
        last -= 1
        all.append(Change(once: UUID().uuidString, name: name, what: what, text: text, was: was, local: last))
    }

    /// The service's number for a place: for a paragraph it does not have, the place that was after.
    private func place(_ after: Int) -> Int {
        if let now = stands[after] { return now }
        guard let one = all.first(where: { $0.local == after }), case .add(let before) = one.what else { return after }
        return place(before)
    }

    /// What the service is asked.
    func body(_ one: Change) -> [String: Any] {
        switch one.what {
        case .add(let after):
            let at = place(after)
            let below: Any = at >= 0 ? at : NSNull()
            return ["name": one.name, "change": ["add": ["after": below, "level": 0, "text": one.text, "kind": "by hand"] as [String: Any]]]
        case .rework(let id):
            return ["name": one.name, "was": one.was, "change": ["rework": ["id": id, "text": one.text, "kind": "by hand"] as [String: Any]]]
        case .cut(let id):
            return ["name": one.name, "was": one.was, "change": ["cut": ["id": id]]]
        }
    }

    /// It is written, and its document reads so now.
    mutating func landed(_ one: Change, _ now: [Block]) {
        if case .add(let after) = one.what {
            let same = now.filter { $0.text == one.text }.map(\.id).max()
            let below = Unsent.below(place(after), now)
            stands[one.local] = same ?? (below < now.count ? now[below].id : nil)
        }
        all.removeAll { $0.once == one.once }
    }

    /// The service said no, and its document reads so now, if there is one. The words stay here.
    /// True if there is another place for them to be sent to at once.
    mutating func refused(_ one: Change, _ now: [Block]?) -> Bool {
        guard let at = all.firstIndex(where: { $0.once == one.once }) else { return false }
        switch one.what {
        case .cut:
            all.remove(at: at) // there are no words in it
        case .rework:
            // What was typed over this stands for both.
            if let later = all.indices.first(where: { $0 > at && all[$0].name == one.name && all[$0].was == one.text }) {
                all[later].was = one.was
                all.remove(at: at)
            } else {
                all[at].refused = true
            }
        case .add(let after):
            let to = place(after)
            if let now, to >= 0, !now.contains(where: { $0.id == to }) {
                // The part it was typed after is gone. It goes last, as what is said does.
                all[at].what = .add(after: now.last?.id ?? -1)
                return true
            }
            all[at].refused = true
        }
        return false
    }

    /// The page: the document as the service has it, with what waits in it.
    func shown(_ doc: Doc) -> [Block] {
        var blocks = doc.blocks
        for one in all where one.name == doc.name {
            let new = Block(id: one.local, kind: "by hand", level: 0, text: one.text)
            switch one.what {
            case .add(let after):
                blocks.insert(new, at: Unsent.below(stands[after] ?? after, blocks))
            case .rework(let id):
                if let at = Unsent.find(id, one.was, blocks) {
                    blocks[at] = Block(id: blocks[at].id, kind: "by hand", level: blocks[at].level, text: one.text)
                } else {
                    blocks.insert(new, at: Unsent.below(id, blocks))
                }
            case .cut(let id):
                if let at = Unsent.find(id, one.was, blocks) { blocks.remove(at: at) }
            }
        }
        return blocks
    }

    /// A part as the service finds it: by its number, or else by what it read.
    private static func find(_ id: Int, _ was: String, _ blocks: [Block]) -> Int? {
        blocks.firstIndex { $0.id == id && $0.text == was } ?? blocks.firstIndex { $0.text == was }
    }

    /// Where what comes after a part stands. If the part is gone, that is last.
    private static func below(_ after: Int, _ blocks: [Block]) -> Int {
        after == -1 ? 0 : blocks.firstIndex { $0.id == after }.map { $0 + 1 } ?? blocks.count
    }
}

/// What was said into documents, until the service has answered for it: held in memory, the oldest
/// first. The file it was recorded in is gone by then.
struct Spoken {
    struct One {
        let name: String
        /// The part it goes after. None is last.
        var after: Int?
        let wav: Data
        /// Made up once, so that one that is sent again is written once.
        let once = UUID().uuidString

        var path: String {
            let after = self.after.map { "&after=\($0)" } ?? ""
            return "/doc/say?name=\(Service.percent(name))\(after)&later=1&once=\(once)"
        }
    }

    private(set) var all: [One] = []

    mutating func add(_ wav: Data, after: Int?, in name: String) { all.append(One(name: name, after: after, wav: wav)) }

    /// The oldest is answered for, and has become this part, if any. What was said after it, at the
    /// same place, goes after its words.
    mutating func answered(_ new: Int?) {
        let done = all.removeFirst()
        guard let new else { return }
        for at in all.indices where all[at].name == done.name && all[at].after == done.after { all[at].after = new }
    }
}
