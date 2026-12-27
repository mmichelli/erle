import XCTest
@testable import Erle

/// What was typed while the service was away, or did not answer: spec/Together.tla for the Mac.
final class UnsentTests: XCTestCase {
    /// The service, as `Vault::change_as_seen` and `once=` have it.
    struct Desk {
        var blocks: [Block]
        var next: Int
        var done: Set<String> = []

        init(_ texts: [String]) {
            blocks = texts.enumerated().map { Block(id: $0, kind: "by hand", level: 0, text: $1) }
            next = texts.count
        }

        var doc: Doc { Doc(name: "Doc", blocks: blocks, beside: nil) }

        private mutating func put(_ text: String, after: Int?) -> Bool {
            var at = 0
            if let after {
                guard let found = blocks.firstIndex(where: { $0.id == after }) else { return false }
                at = found + 1
            }
            blocks.insert(Block(id: next, kind: "by hand", level: 0, text: text), at: at)
            next += 1
            return true
        }

        /// The document after the change, or nil if it is refused.
        mutating func take(_ body: [String: Any], _ once: String) -> Doc? {
            if done.contains(once) { return doc }
            var beside = false
            guard let change = body["change"] as? [String: Any] else { return nil }
            if let add = change["add"] as? [String: Any] {
                guard put(add["text"] as! String, after: add["after"] as? Int) else { return nil }
            } else {
                let rework = change["rework"] as? [String: Any], cut = change["cut"] as? [String: Any]
                let id = (rework ?? cut)?["id"] as? Int, was = body["was"] as? String
                let at = blocks.firstIndex { $0.id == id && $0.text == was } ?? blocks.firstIndex { $0.text == was }
                if let text = rework?["text"] as? String {
                    if let at {
                        blocks[at] = Block(id: blocks[at].id, kind: "by hand", level: 0, text: text)
                    } else {
                        beside = true
                        _ = put(text, after: (blocks.first { $0.id == id } ?? blocks.last)?.id)
                    }
                } else {
                    guard let at else { return nil }
                    blocks.remove(at: at)
                }
            }
            done.insert(once)
            return Doc(name: "Doc", blocks: blocks, beside: beside)
        }
    }

    private func texts(_ blocks: [Block]) -> [String] { blocks.map(\.text) }

    /// The service is back: all that waits is sent. Gives back the document as it was last told.
    private func send(_ unsent: inout Unsent, _ desk: inout Desk) -> Doc {
        var open = desk.doc
        for _ in 0..<50 {
            guard let one = unsent.next else { break }
            if let doc = desk.take(unsent.body(one), one.once) {
                unsent.landed(one, doc.blocks)
                open = doc
            } else {
                _ = unsent.refused(one, desk.blocks)
                open = desk.doc
            }
        }
        return open
    }

    func testWhatIsTypedWhileTheServiceIsAwayStaysAndIsSentInOrder() {
        var unsent = Unsent(), desk = Desk(["one", "two"])
        let doc = desk.doc
        unsent.enter(0, "one", in: "Doc")
        XCTAssertTrue(unsent.rewrite(0, "one", "one and", in: "Doc"))
        XCTAssertTrue(unsent.rewrite(0, "one", "one and more", in: "Doc"))
        XCTAssertFalse(unsent.rewrite(0, "one", "one and more", in: "Doc"))
        let first = unsent.add("new", after: 0, in: "Doc")
        let second = unsent.add("newer", after: first, in: "Doc")
        XCTAssertTrue(first < -1 && second < -1 && first != second, "-1 is the top of the page")
        XCTAssertEqual(texts(unsent.shown(doc)), ["one and more", "new", "newer", "two"])
        XCTAssertEqual(unsent.all.map(\.was), ["one", "one and", "", ""])
        _ = send(&unsent, &desk)
        XCTAssertEqual(texts(desk.blocks), ["one and more", "new", "newer", "two"])
        XCTAssertEqual(unsent.stands[second], 3)
        XCTAssertNil(unsent.next)
    }

    func testAnAnswerThatWasLostDoesNotWriteAParagraphTwice() {
        var unsent = Unsent(), desk = Desk(["one"])
        let new = unsent.add("new", after: 0, in: "Doc")
        let one = unsent.next!
        XCTAssertNotNil(desk.take(unsent.body(one), one.once))
        // Nobody heard that. It waits as it did, and is sent again with the same name.
        XCTAssertEqual(unsent.next, one)
        XCTAssertTrue((8...64).contains(one.once.count) && one.once.allSatisfy { $0 == "-" || $0.isHexDigit }, "or the service does not take it")
        _ = send(&unsent, &desk)
        XCTAssertEqual(texts(desk.blocks), ["one", "new"])
        XCTAssertEqual(unsent.stands[new], 1)
    }

    func testWhatWasWrittenElsewhereIsNotWrittenOver() {
        var unsent = Unsent(), desk = Desk(["one"])
        unsent.enter(0, "one", in: "Doc")
        _ = unsent.rewrite(0, "one", "mine", in: "Doc")
        desk.blocks[0] = Block(id: 0, kind: "by hand", level: 0, text: "theirs")
        var open = send(&unsent, &desk)
        XCTAssertEqual(texts(open.blocks), ["theirs", "mine"])
        // The caret is still in the part, and what is typed on is about the writer's own words.
        XCTAssertTrue(unsent.rewrite(0, "theirs", "mine too", in: "Doc"))
        open = send(&unsent, &desk)
        XCTAssertEqual(texts(open.blocks), ["theirs", "mine too"])
        // Once the caret has left it, the field reads as the part does again.
        unsent.leave(0, in: "Doc")
        XCTAssertFalse(unsent.rewrite(0, "theirs", "theirs", in: "Doc"))
    }

    func testWhatIsRefusedIsNotSentForeverAndNotThrownAway() {
        var unsent = Unsent(), desk = Desk(["one", "two"])
        _ = unsent.rewrite(0, "one", "one\nmore", in: "Doc")
        XCTAssertFalse(unsent.refused(unsent.next!, desk.blocks))
        XCTAssertNil(unsent.next)
        XCTAssertTrue(unsent.holds("Doc"))
        XCTAssertEqual(texts(unsent.shown(desk.doc)), ["one\nmore", "two"])
        // Typed in again: this stands for both, and it is told what the part really reads.
        _ = unsent.rewrite(0, "one\nmore", "one more", in: "Doc")
        XCTAssertEqual(unsent.all.map(\.was), ["one"])
        _ = send(&unsent, &desk)
        XCTAssertEqual(texts(desk.blocks), ["one more", "two"])

        // The part it was typed after is gone: it goes last.
        _ = unsent.add("new", after: 0, in: "Doc")
        desk.blocks.removeFirst()
        _ = send(&unsent, &desk)
        XCTAssertEqual(texts(desk.blocks), ["two", "new"])
    }

    /// Two write in one note, and the Mac's line loses things. Every text is written once, so one
    /// that is lost or doubled is seen.
    func testWhateverIsLostOnTheWayTheNoteKeepsWhatBothWrote() {
        var lost = 0, beside = 0, refused = 0
        for seed in 0..<3000 as Range<UInt64> {
            var dice = OfferingTests.Dice(at: seed)
            var unsent = Unsent(), desk = Desk(["a", "b", "c"])
            var open = desk.doc
            // The field the caret is in, and what is in it.
            var field: (id: Int, text: String)?
            var mine: Set<String> = [], theirs: Set<String> = [], over: Set<String> = [], count = 0
            func fresh(_ who: String) -> String { count += 1; return who + String(count) }
            func went(_ reach: Int) {
                guard let one = unsent.next else { return }
                if reach == 0 { return }
                let doc = desk.take(unsent.body(one), one.once)
                if reach == 1 { lost += 1; return } // the answer does not come back
                if let doc {
                    if doc.beside == true { beside += 1 }
                    unsent.landed(one, doc.blocks)
                    open = doc
                } else {
                    refused += 1
                    _ = unsent.refused(one, desk.blocks)
                    open = desk.doc
                }
            }
            for _ in 0..<40 {
                let page = unsent.shown(open)
                switch Int.random(in: 0..<8, using: &dice) {
                case 0, 1:
                    // As in the window, a paragraph that waits cannot be typed in.
                    if field == nil || Bool.random(using: &dice) {
                        if let field { unsent.leave(field.id, in: "Doc") }
                        guard let part = page.filter({ $0.id >= 0 }).randomElement(using: &dice) else { field = nil; continue }
                        unsent.enter(part.id, part.text, in: "Doc")
                        field = (id: part.id, text: part.text)
                    }
                    guard let at = field else { continue }
                    let text = Int.random(in: 0..<5, using: &dice) == 0 ? "" : fresh("m")
                    // The part may read otherwise by now. What is typed over is what was in the field.
                    XCTAssertTrue(unsent.rewrite(at.id, page.first { $0.id == at.id }?.text ?? at.text, text, in: "Doc"))
                    over.insert(at.text)
                    if !text.isEmpty { mine.insert(text) }
                    if text.isEmpty {
                        unsent.leave(at.id, in: "Doc")
                        field = nil
                    } else {
                        field = (id: at.id, text: text)
                    }
                case 2:
                    let text = fresh("m")
                    _ = unsent.add(text, after: page.randomElement(using: &dice)?.id ?? -1, in: "Doc")
                    mine.insert(text)
                case 3:
                    guard let at = desk.blocks.indices.randomElement(using: &dice) else { continue }
                    let text = fresh("t")
                    over.insert(desk.blocks[at].text)
                    theirs.insert(text)
                    desk.blocks[at] = Block(id: desk.blocks[at].id, kind: "by hand", level: 0, text: text)
                case 4:
                    guard let at = desk.blocks.indices.randomElement(using: &dice) else { continue }
                    over.insert(desk.blocks.remove(at: at).text)
                default: went(Int.random(in: 0..<4, using: &dice))
                }
                // Typed words are on the page until they are written.
                let now = Set(texts(unsent.shown(open)))
                for one in unsent.all where !one.text.isEmpty && !unsent.all.contains(where: { $0.was == one.text }) {
                    XCTAssertTrue(now.contains(one.text), "off the page: \(one.text), seed \(seed)")
                }
            }
            for _ in 0..<200 where unsent.next != nil { went(2) }
            XCTAssertNil(unsent.next, "seed \(seed)")
            let note = texts(desk.blocks)
            XCTAssertEqual(Set(note).count, note.count, "written twice, seed \(seed): \(note)")
            XCTAssertTrue(mine.union(theirs).subtracting(over).isSubset(of: note), "lost, seed \(seed): \(note)")
        }
        XCTAssertTrue(lost > 1000 && beside > 300 && refused > 100, "it hardly did anything: \(lost) \(beside) \(refused)")
    }

    func testWhatWasSaidInOnePlaceStandsInTheOrderItWasSaid() {
        var spoken = Spoken()
        spoken.add(Data(), after: 1, in: "A b")
        XCTAssertEqual(spoken.all[0].path, "/doc/say?name=A%20b&after=1&later=1&once=\(spoken.all[0].once)")
        spoken.add(Data(), after: 1, in: "A b")
        spoken.add(Data(), after: nil, in: "A b")
        spoken.add(Data(), after: 1, in: "C")
        XCTAssertEqual(Set(spoken.all.map(\.once)).count, 4)
        spoken.answered(7)
        XCTAssertEqual(spoken.all.map(\.after), [7, nil, 1])
        // Held by the service, which keeps the order itself, or refused.
        spoken.answered(nil)
        XCTAssertEqual(spoken.all.map(\.after), [nil, 1])
    }
}
