// What is offered to somebody who writes, one thing at a time: what the checker found, and what the
// editor suggests. The promises are in spec/Suggest.tla, and the tests walk this code at random
// against them.
import Foundation

/// What is offered now: the part, what was found in it, and the words it is about.
struct Offer: Equatable {
    let block: Block
    let found: Found
    let was: String
    /// From the editor, and not from the checker.
    var edited = false

    /// The words and what could stand there: what is remembered when it is turned down.
    fileprivate var turned: String { was + "\n" + found.offers.joined(separator: "\n") }
}

/// What the editor suggests about one part, and what the part read when it was read.
struct Edit: Equatable {
    let block: Int
    var text: String
    var found: Found
}

struct Offering {
    private var blocks: [Block] = []
    /// The part the caret is in, if any.
    private(set) var writing: Int?
    /// What the checker found in each part, and the words of the part it was found in.
    private(set) var found: [Int: [Found]] = [:]
    private var looked: [Int: String] = [:]
    /// What the editor suggested and the writer has not yet answered.
    private(set) var editing: [Edit] = []
    /// Words the writer said to keep, and suggestions turned down, for as long as the window is open.
    private var mine: Set<String> = []
    private var refused: Set<String> = []
    /// What is offered. It stays until the writer does something about it.
    private(set) var shown: Offer?

    /// Another document is opened.
    mutating func open(_ now: [Block]) {
        (blocks, found, looked, editing, shown) = (now, [:], [:], [], nil)
        settle()
    }

    /// The document reads so now.
    mutating func stand(_ now: [Block]) {
        blocks = now
        let here = Set(now.map(\.id))
        found = found.filter { here.contains($0.key) }
        editing.removeAll { edit in !now.contains { $0.id == edit.block && $0.text == edit.text } }
        settle()
    }

    /// The caret goes to a part: what is about that part comes before what was offered.
    mutating func go(_ part: Int?) {
        if let part, part != writing { shown = nil }
        writing = part
        settle()
    }

    func knows(_ block: Block) -> Bool { looked[block.id] == block.text }

    /// The checker found these in a part.
    mutating func checked(_ block: Block, _ all: [Found]) {
        looked[block.id] = block.text
        let left = all.filter { one in
            let was = Offering.words(block.text, one.start, one.end)
            return !was.isEmpty && !mine.contains(was)
        }
        found[block.id] = left.isEmpty ? nil : left
        settle()
    }

    /// The editor suggested these about the document as it read then. They come after the ones
    /// that are not yet answered.
    mutating func suggested(_ all: [Suggestion], about then: [Block]) {
        for one in all {
            guard let block = blocks.first(where: { $0.id == one.block }), then.contains(where: { $0.id == one.block && $0.text == block.text }) else { continue }
            let edit = Edit(block: one.block, text: block.text, found: Found(start: one.start, end: one.end, kind: one.sort, why: one.why, offers: one.offers))
            let over = editing.contains { $0.block == edit.block && $0.found.start < one.end && one.start < $0.found.end }
            if !over, let offer = offer(edit), !refused.contains(offer.turned) { editing.append(edit) }
        }
        settle()
    }

    /// One of the editor's was taken, and the document reads so now. Its others about the same
    /// part are about the part as it reads now.
    mutating func accepted(_ offer: Offer, _ now: [Block]) {
        let text = now.first { $0.id == offer.block.id }?.text ?? ""
        let by = text.unicodeScalars.count - offer.block.text.unicodeScalars.count
        editing = editing.compactMap { edit in
            guard edit.block == offer.block.id, edit.text == offer.block.text else { return edit }
            if edit.found.start < offer.found.end && edit.found.end > offer.found.start || edit.found == offer.found { return nil }
            return Edit(block: edit.block, text: text, found: edit.found.moved(edit.found.start >= offer.found.end ? by : 0))
        }
        stand(now)
    }

    /// The writer keeps the words as they are.
    mutating func keep() {
        guard let shown else { return }
        if shown.edited {
            refused.insert(shown.turned)
            editing = editing.filter { edit in offer(edit).map { !refused.contains($0.turned) } ?? false }
        } else {
            mine.insert(shown.was)
            for (id, all) in found {
                let left = all.filter { Offering.words(looked[id] ?? "", $0.start, $0.end) != shown.was }
                found[id] = left.isEmpty ? nil : left
            }
        }
        settle()
    }

    /// No model is chosen any more, and nothing it said is shown.
    mutating func forget() {
        editing = []
        settle()
    }

    private func offer(_ edit: Edit) -> Offer? {
        guard let block = blocks.first(where: { $0.id == edit.block }), block.text == edit.text else { return nil }
        return Offer(block: block, found: edit.found, was: Offering.words(edit.text, edit.found.start, edit.found.end), edited: true)
    }

    /// What is shown stays for as long as it stands. If not, the next one: first in the part that
    /// is written in, the editor's before the checker's, and then the editor's anywhere.
    private mutating func settle() {
        let edits = editing.compactMap(offer)
        var slips: [Offer] = []
        if let block = blocks.first(where: { $0.id == writing }), knows(block) {
            slips = (found[block.id] ?? []).map { Offer(block: block, found: $0, was: Offering.words(block.text, $0.start, $0.end)) }
        }
        if let old = shown, let same = (edits + slips).first(where: { $0.block.id == old.block.id && $0.block.text == old.block.text && $0.found == old.found && $0.edited == old.edited }) {
            shown = same
        } else {
            shown = edits.first { $0.block.id == writing } ?? slips.first ?? edits.first
        }
    }

    static func words(_ text: String, _ from: Int, _ to: Int) -> String {
        let all = Array(text.unicodeScalars)
        guard from >= 0, from <= to, to <= all.count else { return "" }
        var out = String.UnicodeScalarView()
        out.append(contentsOf: all[from..<to])
        return String(out)
    }
}
