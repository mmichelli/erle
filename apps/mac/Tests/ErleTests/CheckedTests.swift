import XCTest
@testable import Erle

/// What the service says of a part, and what the window makes of it.
final class CheckedTests: XCTestCase {
    private func part(_ id: Int, _ text: String) -> Block { Block(id: id, kind: "by hand", level: 0, text: text) }
    private func read(_ json: String) throws -> Checked { try JSONDecoder().decode(Checked.self, from: Data(json.utf8)) }
    private let text = "🫐 Anna ran. The window was broken. Look over their."

    /// "their" in the text, which may be right.
    private var doubt: Found {
        Found(start: 45, end: 50, kind: "doubt", why: "Are you sure?", offers: ["there"],
              cards: [Card(meaning: "in that place", example: "Look there.", drawing: "<svg/>"), nil])
    }
    private var passive: Passive {
        Passive(start: 12, end: 34, at: [23, 33], asks: "Who broke the window?", who: [.init(name: "Anna", text: "Anna broke the window."), .init(name: "They", text: "They broke the window.")])
    }

    private func standing(_ found: [Found], _ could: [Passive] = []) -> Offering {
        var offering = Offering()
        offering.open([part(1, text)])
        offering.go(1)
        offering.checked(part(1, text), found, could)
        return offering
    }

    func testAnOlderServiceIsStillUnderstood() throws {
        let old = try read(#"{"found": [{"start": 0, "end": 3, "kind": "spelling", "why": "Spelling", "offers": ["the"]}]}"#)
        XCTAssertEqual(old.found, [Found(start: 0, end: 3, kind: "spelling", why: "Spelling", offers: ["the"])])
        XCTAssertNil(old.passives)
    }

    func testWhatTheServiceSaysIsRead() throws {
        let now = try read(#"""
        {"found": [{"start": 45, "end": 50, "kind": "doubt", "why": "Are you sure?", "offers": ["there"], "sure": false, "lit": [2, 3],
          "cards": [{"meaning": "in that place", "example": "Look there.", "drawing": "<svg/>"}, null]}],
         "passives": [{"start": 12, "end": 34, "at": [23, 33], "asks": "Who broke the window?", "who": [{"name": "Anna", "text": "Anna broke the window."}]}], "typed": true}
        """#)
        XCTAssertEqual(now.found[0].lit, [2, 3])
        XCTAssertEqual(now.found[0].cards, doubt.cards)
        XCTAssertEqual(now.passives?[0].who[0].text, "Anna broke the window.")
        XCTAssertEqual(now.found[0].moved(2).cards, doubt.cards)
        XCTAssertEqual(Offering.words(text, 45, 50), "their")
        XCTAssertEqual(Offering.words(text, 23, 33), "was broken")
    }

    func testWhatIsChosenBetweenIsShownOnceWithItsOwnMeaning() {
        let card = { Card(meaning: $0, example: "", drawing: "") }
        let found = Found(start: 0, end: 3, kind: "grammar", why: "", offers: ["to", " to", "two", "toe", "tow"], lit: [1], cards: [card("a"), card("b"), card("c"), nil, nil, card("was")])
        let offer = Offer(block: part(1, "too"), found: found, was: "too")
        XCTAssertEqual(offer.choices, [Choice(fix: "to", card: card("a"), lit: [1]), Choice(fix: "two", card: card("c"), lit: []), Choice(fix: "toe", card: nil, lit: [])])
        XCTAssertEqual(offer.wrote, card("was"))
        XCTAssertTrue(offer.which)
        let bare = Offer(block: part(1, "teh"), found: Found(start: 0, end: 3, kind: "spelling", why: "", offers: ["the"]), was: "teh")
        XCTAssertFalse(bare.which)
        XCTAssertNil(bare.wrote)
    }

    func testAWordThatIsKeptIsAskedAboutAgainOnlyElsewhere() {
        let two = "Look over their. I saw their dog."
        for (kind, elsewhere) in [("doubt", true), ("grammar", true), ("spelling", false)] {
            let at = { Found(start: $0, end: $0 + 5, kind: kind, why: "", offers: ["there"]) }
            var offering = Offering()
            offering.open([part(1, two)])
            offering.go(1)
            offering.checked(part(1, two), [at(10), at(23)])
            offering.keep()
            XCTAssertEqual(offering.shown?.found.start, elsewhere ? 23 : nil, kind)
            offering.checked(part(1, two), [at(10), at(23)])
            XCTAssertEqual(offering.found[1], elsewhere ? [at(23)] : nil, kind)
        }
    }

    func testOtherWordsChangeWhatStandsBesideThemToo() throws {
        let text = "It is a big day.", big = Place(block: 1, start: 8, end: 11)
        let read = { try JSONDecoder().decode(Sense.self, from: Data(($0 as String).utf8)) }
        let now = try read(#"{"says": "a big day", "offers": ["major", "important"], "puts": [{"start": 8, "end": 11, "text": "major"}, {"start": 6, "end": 11, "text": "an important"}]}"#)
        let put = now.put(1, for: big)
        XCTAssertEqual(Offering.put(put.text, put.start, put.end, in: text), "It is an important day.")
        let old = try read(#"{"says": "a big day", "offers": ["major", "important"]}"#).put(0, for: big)
        XCTAssertEqual(Offering.put(old.text, old.start, old.end, in: text), "It is a major day.")
        XCTAssertNil(Offering.put("x", 8, 99, in: text), "there is no such place")
    }

    func testWhatTheModelHasNotReadIsCheckedAgain() throws {
        XCTAssertEqual(try read(#"{"found": [], "typed": false}"#).typed, false)
        let (one, two) = (part(1, "teh"), part(2, "big"))
        var offering = Offering()
        offering.open([one, two])
        XCTAssertEqual(offering.unchecked, [one, two])
        offering.checked(one, [], typed: false)
        XCTAssertEqual(offering.unchecked, [two, one], "what nothing is known of comes first")
        offering.checked(two, [])
        XCTAssertEqual(offering.unchecked, [one])
        offering.checked(one, [], typed: true)
        XCTAssertEqual(offering.unchecked, [])
        XCTAssertEqual([0, 1, 2, 9].map(Offering.pause), [5, 10, 20, 60])
    }

    func testAServiceThatIsAwayHasCheckedNothing() async {
        let said = await Service(port: 1, key: "k").check("teh")
        XCTAssertNil(said)
    }

    func testAnOfferThatIsOpenCanBeKeptAfterTheCaretHasLeft() {
        var offering = standing([doubt])
        let opened = offering.shown
        offering.go(nil)
        XCTAssertNil(offering.shown)
        offering.keep(opened)
        XCTAssertNil(offering.found[1])
    }

    func testAPressAsksWhoDidIt() {
        var offering = standing([doubt], [passive])
        XCTAssertNil(offering.pressed, "it is not asked by itself")
        XCTAssertEqual(Offering.dots([passive], beside: [doubt]).map(\.start), [23])
        XCTAssertEqual(Offering.dots([passive], beside: [Found(start: 27, end: 33, kind: "spelling", why: "", offers: [])]), [])
        offering.press(part(1, text), 25)
        XCTAssertEqual(offering.pressed, .who(part(1, text), passive))
        // Elsewhere puts it away, and a slip that is pressed is offered.
        offering.press(part(1, text), 14)
        XCTAssertNil(offering.pressed)
        offering.press(part(1, text), 47)
        XCTAssertNil(offering.pressed)
        XCTAssertEqual(offering.shown?.was, "their")
        // From the keyboard anywhere in the sentence does.
        offering.who(part(1, text), 14)
        XCTAssertNotNil(offering.pressed)
        offering.stand([part(1, text + " More.")])
        XCTAssertNil(offering.pressed)
        XCTAssertTrue(offering.passives.isEmpty && offering.found.isEmpty, "they were found in other words")
    }

    func testAnAnswerAboutOtherWordsIsDropped() {
        var offering = standing([])
        offering.stand([part(1, "Something else.")])
        offering.checked(part(1, text), [doubt], [passive])
        XCTAssertTrue(offering.found.isEmpty && offering.passives.isEmpty)
        offering.pick(part(1, text), Place(block: 1, start: 45, end: 50), [Sense(says: "a", offers: ["b"])])
        XCTAssertNil(offering.pressed)
    }

    func testOneThingIsOnTheLine() {
        let offer = Offer(block: part(1, text), found: doubt, was: "their")
        let pressed = Pressed.who(part(1, text), passive)
        let lesson = Lesson(name: "Double the letter", words: [])
        XCTAssertEqual(Line.now(asking: true, pressed: pressed, offer: offer, lesson: lesson), .wish)
        XCTAssertEqual(Line.now(asking: false, pressed: pressed, offer: offer, lesson: lesson), .pressed(pressed))
        XCTAssertEqual(Line.now(asking: false, pressed: nil, offer: offer, lesson: lesson), .offer(offer))
        XCTAssertEqual(Line.now(asking: false, pressed: nil, offer: nil, lesson: lesson), .lesson(lesson))
        XCTAssertNil(Line.now(asking: false, pressed: nil, offer: nil, lesson: nil))
    }

    func testTheWordThatIsSelectedIsAWholeOne() {
        let text = "🫐 A big, well-known dog"
        func word(_ from: Int, _ to: Int) -> String? { Offering.word(text, from, to).map { Offering.words(text, $0.start, $0.end) } }
        XCTAssertEqual(word(4, 7), "big")
        XCTAssertEqual(word(9, 20), "well-known")
        XCTAssertEqual(word(20, 23), "dog")
        XCTAssertEqual(word(19, 23), "dog", "with the space before it")
        XCTAssertEqual(word(5, 5), "big", "the caret is in it")
        XCTAssertEqual(word(7, 7), "big")
        XCTAssertNil(word(4, 6), "a part of it")
        XCTAssertNil(word(2, 7), "two words")
        XCTAssertNil(word(0, 1))
        XCTAssertNil(word(0, 0))
        XCTAssertNil(word(20, 99))
    }

    func testLettersAndWordsAreCountedAsTheServiceCounts() {
        XCTAssertEqual(Offering.put("there", 45, 50, in: text), "🫐 Anna ran. The window was broken. Look over there.")
        XCTAssertEqual(Offering.pieces("running", lit: [2, 3]), [Piece(text: "ru", lit: false), Piece(text: "nn", lit: true), Piece(text: "ing", lit: false)])
        XCTAssertEqual(Offering.pieces("", lit: [1]), [])
        XCTAssertTrue(Offering.holds("He was running.", "running"))
        XCTAssertTrue(Offering.holds("overrunning, running", "running"))
        XCTAssertFalse(Offering.holds("overrunning", "running"))
        XCTAssertFalse(Offering.holds("a", ""))
    }

    func testOnlyWhatStillStandsIsWorthRemembering() {
        var learnt = Learnt()
        let both = [part(1, "He was running and stopped.")], undone = [part(1, "He was runing and stopped.")]
        let lesson = Lesson(name: "Double the letter", words: [.init(word: "running", lit: [2, 3]), .init(word: "stopped", lit: [3, 4])])
        learnt.right("runing", "running", in: "A")
        XCTAssertNil(learnt.ask("A", both), "one slip is no pattern")
        learnt.right("stoped", "stopped", in: "A")
        let pairs = learnt.ask("A", both)
        XCTAssertEqual(pairs, [["runing", "running"], ["stoped", "stopped"]])
        XCTAssertNil(learnt.ask("A", both), "it is asked once")
        learnt.told([lesson], about: pairs!)
        XCTAssertEqual(learnt.shown, lesson)
        XCTAssertNil(learnt.ask("A", undone))
        XCTAssertNil(learnt.shown)
        learnt.told([lesson], about: pairs!)
        XCTAssertNil(learnt.shown, "the answer is about words that do not stand any more")
        learnt.told([lesson], about: learnt.ask("A", both)!)
        learnt.leave()
        XCTAssertNil(learnt.shown)
        XCTAssertEqual(learnt.lessons, [lesson], "it can still be looked up")
        XCTAssertNil(learnt.ask("B", both), "they were put right in another document")
        XCTAssertEqual(learnt.lessons, [])
    }
}
