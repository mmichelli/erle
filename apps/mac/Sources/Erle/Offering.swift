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
    /// What the writer asked for, if it is that.
    var answer: Answer?

    /// The words and what could stand there: what is remembered when it is turned down.
    fileprivate var turned: String { was + "\n" + found.offers.joined(separator: "\n") }
}

/// What the editor suggests about one part, and what the part read when it was read.
struct Edit: Equatable {
    let block: Int
    var text: String
    var found: Found
    /// It answers what the writer asked, about these parts as they read then.
    var answer: Answer?
    var parts: [Block] = []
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
        editing = editing.filter { offer($0) != nil }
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

    /// The editor answered what the writer asked. The first answer is offered at once.
    mutating func answered(_ all: [Answer], about then: [Block]) {
        for one in all {
            let parts = one.marks.compactMap { mark in then.first { $0.id == mark.block } }
            guard let first = one.marks.first, parts.count == one.marks.count else { continue }
            let edit = Edit(block: first.block, text: parts[0].text, found: Found(start: first.start, end: first.end, kind: one.sort, why: one.why, offers: one.offers), answer: one, parts: parts)
            guard let offer = offer(edit) else { continue }
            // Asked about once more, it may be said once more, in place of what was said by itself.
            refused.remove(offer.turned)
            editing.removeAll { old in
                old.answer.map { $0.moves == one.moves && $0.marks.contains { mark in one.marks.contains { Offering.over(mark, $0) } } }
                    ?? one.marks.contains { Offering.over(Place(block: old.block, start: old.found.start, end: old.found.end), $0) }
            }
            editing.append(edit)
        }
        settle()
    }

    private static func over(_ a: Place, _ b: Place) -> Bool { a.block == b.block && a.start < b.end && b.start < a.end }

    /// One of the editor's was taken, and the document reads so now. Its others about the same
    /// part are about the part as it reads now.
    mutating func accepted(_ offer: Offer, _ now: [Block]) {
        let text = now.first { $0.id == offer.block.id }?.text ?? ""
        let by = text.unicodeScalars.count - offer.block.text.unicodeScalars.count
        // The one that was taken, once: another may say the same of other words.
        if offer.answer != nil, let at = editing.firstIndex(where: { $0.answer == offer.answer && $0.block == offer.block.id }) { editing.remove(at: at) }
        let one = offer.answer.map { $0.marks.count == 1 && !$0.moves } ?? true
        let taken = Place(block: offer.block.id, start: offer.found.start, end: offer.found.end)
        editing = editing.compactMap { edit in
            if let answer = edit.answer {
                return one ? Offering.after(edit, answer, taken, was: offer.block.text, now: now.first { $0.id == offer.block.id }, by) : edit
            }
            guard one else { return edit }
            guard edit.block == offer.block.id, edit.text == offer.block.text else { return edit }
            if edit.found.start < offer.found.end && edit.found.end > offer.found.start || edit.found == offer.found { return nil }
            return Edit(block: edit.block, text: text, found: edit.found.moved(edit.found.start >= offer.found.end ? by : 0))
        }
        stand(now)
    }

    /// An answer once other words stand in one part: where it is about now, or none if it was
    /// about those words. A part that would move does so whatever it reads.
    private static func after(_ edit: Edit, _ answer: Answer, _ taken: Place, was: String, now: Block?, _ by: Int) -> Edit? {
        guard let at = answer.marks.firstIndex(where: { $0.block == taken.block }), edit.parts[at].text == was, let now else { return edit }
        let mark = answer.marks[at]
        var (from, words, marks, parts) = (answer.from, answer.was, answer.marks, edit.parts)
        parts[at] = now
        if answer.moves {
            guard let place = words.range(of: was) else { return nil }
            words.replaceSubrange(place, with: now.text)
            marks[at] = Place(block: mark.block, start: 0, end: now.text.unicodeScalars.count)
        } else {
            if over(mark, taken) { return nil }
            if mark.start >= taken.end {
                marks[at] = Place(block: mark.block, start: mark.start + by, end: mark.end + by)
                if at == 0 { from += by }
            }
        }
        let new = Answer(sort: answer.sort, marks: marks, from: from, was: words, why: answer.why, offers: answer.offers, before: answer.before)
        let found = Found(start: marks[0].start, end: marks[0].end, kind: edit.found.kind, why: edit.found.why, offers: edit.found.offers)
        return Edit(block: edit.block, text: parts[0].text, found: found, answer: new, parts: parts)
    }

    /// The writer keeps the words as they are.
    mutating func keep() {
        guard let shown else { return }
        if let answer = shown.answer {
            editing.removeAll { $0.answer == answer }
        } else if shown.edited {
            refused.insert(shown.turned)
            editing = editing.filter { edit in edit.answer != nil || offer(edit).map { !refused.contains($0.turned) } ?? false }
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
        guard let at = blocks.firstIndex(where: { $0.id == edit.block }), blocks[at].text == edit.text else { return nil }
        let block = blocks[at]
        if let answer = edit.answer {
            let stand = blocks[at...].prefix(edit.parts.count)
            guard stand.count == edit.parts.count, zip(stand, edit.parts).allSatisfy({ $0.id == $1.id && $0.text == $1.text }),
                  answer.before.map({ to in blocks.contains { $0.id == to } }) ?? true else { return nil }
            return Offer(block: block, found: edit.found, was: answer.was, edited: true, answer: answer)
        }
        return Offer(block: block, found: edit.found, was: Offering.words(edit.text, edit.found.start, edit.found.end), edited: true)
    }

    /// What is shown stays for as long as it stands. If not, the next one: first what was asked
    /// for, from the top, then in the part that is written in, the editor's before the checker's, and then the editor's anywhere.
    private mutating func settle() {
        let edits = editing.compactMap(offer)
        let places = Dictionary(uniqueKeysWithValues: blocks.enumerated().map { ($1.id, $0) })
        let answers = edits.filter { $0.answer != nil }.sorted { (places[$0.block.id] ?? 0, $0.found.start, $0.answer!.moves ? 1 : 0) < (places[$1.block.id] ?? 0, $1.found.start, $1.answer!.moves ? 1 : 0) }
        var slips: [Offer] = []
        if let block = blocks.first(where: { $0.id == writing }), knows(block) {
            slips = (found[block.id] ?? []).map { Offer(block: block, found: $0, was: Offering.words(block.text, $0.start, $0.end)) }
        }
        if let old = shown, let same = (edits + slips).first(where: { $0.block.id == old.block.id && $0.block.text == old.block.text && $0.found == old.found && $0.edited == old.edited && $0.answer == old.answer }), same.answer != nil || answers.isEmpty {
            shown = same
        } else {
            shown = answers.first ?? edits.first { $0.block.id == writing } ?? slips.first ?? edits.first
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
