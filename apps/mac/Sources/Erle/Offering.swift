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

    /// What can be chosen: each once, and no more than three.
    var choices: [Choice] {
        var seen = Set<String>()
        let once = found.offers.enumerated().filter { seen.insert($0.element.trimmingCharacters(in: .whitespaces)).inserted }
        return once.prefix(3).map { Choice(fix: $0.element, card: card($0.offset), lit: $0.offset == 0 ? found.lit ?? [] : []) }
    }
    /// What the words that were written mean, if that is known.
    var wrote: Card? { card(found.offers.count) }
    /// Whether it is known what the words mean, so that they can be shown side by side.
    var which: Bool { choices.contains { $0.card != nil } }

    private func card(_ at: Int) -> Card? {
        guard let cards = found.cards, cards.count == found.offers.count + 1 else { return nil }
        return cards[at]
    }
}

/// One thing that could stand there, what it means, and the letters in it to look at.
struct Choice: Equatable {
    let fix: String
    let card: Card?
    let lit: [Int]
}

/// What the writer pressed or selected in a part that is no mistake.
enum Pressed: Equatable {
    /// A sentence that could say who did it.
    case who(Block, Passive)
    /// A word that is right, and other words for it.
    case word(Block, Place, [Sense])

    var block: Block {
        switch self {
        case .who(let block, _), .word(let block, _, _): return block
        }
    }
}

/// What is open over the line: one thing at a time. It keeps what it is about, for the caret
/// may leave the part while it is open.
enum Panel: Equatable {
    case which(Offer)
    case pressed(Pressed)
    case lessons([Lesson])

    /// The part it is about, as it read when it was opened.
    var block: Block? {
        switch self {
        case .which(let offer): return offer.block
        case .pressed(let one): return one.block
        case .lessons: return nil
        }
    }
}

/// What the line above the bar is about: one thing at a time.
enum Line: Equatable {
    case wish
    case pressed(Pressed)
    case offer(Offer)
    case lesson(Lesson)

    /// What the writer asked for comes before what Erle offers, and a mistake before what is worth remembering.
    static func now(asking: Bool, pressed: Pressed?, offer: Offer?, lesson: Lesson?) -> Line? {
        if asking { return .wish }
        return pressed.map(Line.pressed) ?? offer.map(Line.offer) ?? lesson.map(Line.lesson)
    }
}

/// The words the writer had put right, and the patterns they follow.
struct Learnt {
    private struct Right: Equatable {
        let name: String
        let was: String
        let now: String
    }
    private var all: [Right] = []
    private(set) var lessons: [Lesson] = []
    /// The names of those the writer has put away.
    private var away: Set<String> = []
    /// The pairs that the lessons are about, or that are being asked about.
    private var asked: [[String]] = []

    /// The one to show.
    var shown: Lesson? { lessons.first { !away.contains($0.name) } }

    mutating func right(_ was: String, _ now: String, in name: String) {
        let one = Right(name: name, was: was, now: now.trimmingCharacters(in: .whitespaces))
        if !all.contains(one) { all.append(one) }
    }

    /// What to ask about now that the document reads so, or nothing if that is known. A fix that
    /// was undone is not in it.
    mutating func ask(_ name: String, _ blocks: [Block]) -> [[String]]? {
        let pairs = all.filter { one in one.name == name && blocks.contains { Offering.holds($0.text, one.now) } }.map { [$0.was, $0.now] }
        guard pairs != asked else { return nil }
        asked = pairs
        // One slip is no pattern.
        if pairs.count < 2 { lessons = []; return nil }
        return pairs
    }

    /// The answer, if it is still about what stands.
    mutating func told(_ now: [Lesson], about pairs: [[String]]) {
        if pairs == asked { lessons = now }
    }

    mutating func leave() {
        if let shown { away.insert(shown.name) }
    }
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
    /// The parts that the model had not read when they were checked.
    private var half: Set<Int> = []
    /// The sentences in each part that could say who did it.
    private(set) var passives: [Int: [Passive]] = [:]
    /// What the writer pressed, for as long as it stands.
    private(set) var pressed: Pressed?
    /// What the editor suggested and the writer has not yet answered.
    private(set) var editing: [Edit] = []
    /// Words the writer said to keep, and suggestions turned down, for as long as the window is open.
    private var mine: Set<String> = []
    private var refused: Set<String> = []
    /// Words that are right where they stand, each with the words beside it: the same word can be wrong elsewhere.
    private var certain: Set<String> = []
    /// What is offered. It stays until the writer does something about it.
    private(set) var shown: Offer?

    /// Another document is opened.
    mutating func open(_ now: [Block]) {
        (blocks, found, looked, editing, shown) = (now, [:], [:], [], nil)
        (passives, pressed, half) = ([:], nil, [])
        settle()
    }

    /// The document reads so now.
    mutating func stand(_ now: [Block]) {
        blocks = now
        // What was found in other words than stand there now is not about them.
        let same = Set(now.filter(knows).map(\.id))
        found = found.filter { same.contains($0.key) }
        passives = passives.filter { same.contains($0.key) }
        if let pressed, !stands(pressed.block) { self.pressed = nil }
        editing = editing.filter { offer($0) != nil }
        settle()
    }

    /// The caret goes to a part: what is about that part comes before what was offered.
    mutating func go(_ part: Int?) {
        if let part, part != writing { (shown, pressed) = (nil, nil) }
        writing = part
        settle()
    }

    func knows(_ block: Block) -> Bool { looked[block.id] == block.text }

    /// What is to be checked: first what has not been, and then what the model has not read.
    var unchecked: [Block] { blocks.filter { !knows($0) } + blocks.filter(unread) }

    /// It was checked, but the model had not read it.
    func unread(_ block: Block) -> Bool { knows(block) && half.contains(block.id) }

    /// Seconds to wait before what is left is checked again, after this many times in vain.
    static func pause(_ tries: Int) -> Double { min(5 * pow(2, Double(tries)), 60) }

    private func stands(_ block: Block) -> Bool { blocks.contains { $0.id == block.id && $0.text == block.text } }

    /// The checker found these in a part. If it has changed since, they are not about it.
    mutating func checked(_ block: Block, _ all: [Found], _ could: [Passive] = [], typed: Bool = true) {
        guard stands(block) else { return }
        looked[block.id] = block.text
        if typed { half.remove(block.id) } else { half.insert(block.id) }
        let left = all.filter { one in
            let was = Offering.words(block.text, one.start, one.end)
            return !was.isEmpty && !mine.contains(was) && !(Offering.placed(one) && certain.contains(Offering.around(block.text, one.start, one.end)))
        }
        found[block.id] = left.isEmpty ? nil : left
        let whole = could.filter { $0.at.count == 2 && !$0.who.isEmpty }
        passives[block.id] = whole.isEmpty ? nil : whole
        settle()
    }

    /// The writer pressed here, counted in characters: what was found there is offered, or else it is
    /// asked who did it.
    mutating func press(_ block: Block, _ at: Int) {
        pressed = nil
        guard stands(block), knows(block) else { return }
        if let one = found[block.id]?.first(where: { $0.start <= at && at <= $0.end }) {
            shown = Offer(block: block, found: one, was: Offering.words(block.text, one.start, one.end))
            settle()
        } else if let one = passives[block.id]?.first(where: { $0.at[0] <= at && at <= $0.at[1] }) {
            pressed = .who(block, one)
        }
    }

    /// The sentence the caret is in, if it could say who did it.
    mutating func who(_ block: Block, _ at: Int) {
        guard stands(block), knows(block), let one = passives[block.id]?.first(where: { $0.start <= at && at <= $0.end }) else { return }
        pressed = .who(block, one)
    }

    /// There are other words for this one.
    mutating func pick(_ block: Block, _ word: Place, _ senses: [Sense]) {
        pressed = stands(block) && !senses.isEmpty ? .word(block, word, senses) : nil
    }

    mutating func letGo() { pressed = nil }

    /// Where the dots go in a part: under what was done, if nothing else was found there.
    static func dots(_ passives: [Passive], beside found: [Found]) -> [Found] {
        passives.map { Found(start: $0.at[0], end: $0.at[1], kind: "passive", why: "", offers: []) }
            .filter { dot in found.allSatisfy { $0.end <= dot.start || $0.start >= dot.end } }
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
        pressed = nil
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

    /// The writer keeps the words as they are: those shown, or those of an offer that was opened.
    mutating func keep(_ opened: Offer? = nil) {
        guard let shown = opened ?? shown else { return }
        if let answer = shown.answer {
            editing.removeAll { $0.answer == answer }
        } else if shown.edited {
            refused.insert(shown.turned)
            editing = editing.filter { edit in edit.answer != nil || offer(edit).map { !refused.contains($0.turned) } ?? false }
        } else if Offering.placed(shown.found) {
            let sure = Offering.around(shown.block.text, shown.found.start, shown.found.end)
            certain.insert(sure)
            for (id, all) in found {
                let left = all.filter { !Offering.placed($0) || Offering.around(looked[id] ?? "", $0.start, $0.end) != sure }
                found[id] = left.isEmpty ? nil : left
            }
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

    /// The word is one that exists, so whether it is right depends on where it stands.
    private static func placed(_ found: Found) -> Bool { found.kind == "doubt" || found.kind == "grammar" }

    /// A text with other words from one place to another. None if there is no such place in it.
    static func put(_ new: String, _ from: Int, _ to: Int, in text: String) -> String? {
        let long = text.unicodeScalars.count
        guard from >= 0, from <= to, to <= long else { return nil }
        return words(text, 0, from) + new + words(text, to, long)
    }

    /// Words with the one before and the one after.
    static func around(_ text: String, _ from: Int, _ to: Int) -> String {
        let before = words(text, 0, from).split(whereSeparator: \.isWhitespace).last ?? ""
        let after = words(text, to, text.unicodeScalars.count).split(whereSeparator: \.isWhitespace).first ?? ""
        return "\(before)\n\(words(text, from, to))\n\(after)"
    }

    private static func letter(_ one: Unicode.Scalar) -> Bool { CharacterSet.letters.contains(one) || "'’-".unicodeScalars.contains(one) }

    /// The one word that is selected, or that the caret is in. Nothing if it is part of one, or several.
    static func word(_ text: String, _ from: Int, _ to: Int) -> (start: Int, end: Int)? {
        let all = Array(text.unicodeScalars)
        guard from >= 0, from <= to, to <= all.count else { return nil }
        var (start, end) = (from, to)
        if from == to {
            while start > 0, letter(all[start - 1]) { start -= 1 }
            while end < all.count, letter(all[end]) { end += 1 }
        } else {
            // A double click can take the space after it too.
            while start < end, all[start].properties.isWhitespace { start += 1 }
            while end > start, all[end - 1].properties.isWhitespace { end -= 1 }
        }
        guard start < end, all[start..<end].allSatisfy(letter) else { return nil }
        guard start == 0 || !letter(all[start - 1]), end == all.count || !letter(all[end]) else { return nil }
        return (start, end)
    }

    /// Whether these words stand in a text, and not as a part of longer ones.
    static func holds(_ text: String, _ words: String) -> Bool {
        var rest = text.startIndex..<text.endIndex
        while !words.isEmpty, let at = text.range(of: words, range: rest) {
            let before = text[..<at.lowerBound].unicodeScalars.last, after = text[at.upperBound...].unicodeScalars.first
            if !(before.map(letter) ?? false), !(after.map(letter) ?? false) { return true }
            rest = at.upperBound..<text.endIndex
        }
        return false
    }

    /// A word in pieces, those to look at apart from the rest.
    static func pieces(_ word: String, lit: [Int]) -> [Piece] {
        var all: [Piece] = []
        for (at, one) in word.unicodeScalars.enumerated() {
            let on = lit.contains(at)
            if let last = all.last, last.lit == on { all[all.count - 1].text.unicodeScalars.append(one) } else { all.append(Piece(text: String(one), lit: on)) }
        }
        return all
    }
}

struct Piece: Equatable {
    var text: String
    let lit: Bool
}
