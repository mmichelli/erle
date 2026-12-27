import XCTest
@testable import Erle

/// spec/Suggest.tla on the real code: whatever the writer, the checker and the model do, and in
/// whatever order, the promises hold after each step.
final class OfferingTests: XCTestCase {
    struct Dice: RandomNumberGenerator {
        var at: UInt64
        mutating func next() -> UInt64 {
            at &+= 0x9E37_79B9_7F4A_7C15
            var z = at
            z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
            z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
            return z ^ (z >> 31)
        }
    }

    private func part(_ id: Int, _ text: String) -> Block { Block(id: id, kind: "by hand", level: 0, text: text) }

    private func words(_ dice: inout Dice) -> String {
        (0..<Int.random(in: 1...4, using: &dice)).map { _ in ["teh", "recieve", "big", "lira", "æøå", "𝄞"].randomElement(using: &dice)! }.joined(separator: " ")
    }

    /// Something about one word of a text.
    private func about(_ text: String, _ dice: inout Dice) -> (Int, Int, String) {
        let all = text.split(separator: " ").map { $0.unicodeScalars.count }
        let word = Int.random(in: 0..<all.count, using: &dice)
        let start = all[..<word].reduce(0, +) + word
        return (start, start + all[word], ["the", "large"].randomElement(using: &dice)!)
    }

    func testWhateverHappensWhatIsOfferedKeepsThePromises() {
        var taken = 0, kept = 0, late = 0
        for seed in 0..<2000 as Range<UInt64> {
            var dice = Dice(at: seed)
            var offering = Offering(), model = Bool.random(using: &dice)
            var parts = (1...3).map { part($0, words(&dice)) }
            var down: Set<String> = [], mine: Set<String> = []
            var flight: [Block]?
            offering.open(parts)
            for step in 0..<60 {
                let before = offering.shown
                var writer = true, suggested = false
                switch Int.random(in: 0..<10, using: &dice) {
                case 0:
                    let at = Int.random(in: 0..<3, using: &dice)
                    offering.go(parts[at].id)
                    parts[at] = part(parts[at].id, words(&dice))
                    offering.stand(parts)
                case 1: offering.go([nil, 1, 2, 3].randomElement(using: &dice)!)
                case 2:
                    guard let offer = offering.shown, let at = parts.firstIndex(where: { $0.id == offer.block.id }) else { continue }
                    let all = Array(parts[at].text.unicodeScalars)
                    var now = String.UnicodeScalarView(all[..<offer.found.start])
                    now.append(contentsOf: offer.found.offers[0].unicodeScalars)
                    now.append(contentsOf: all[offer.found.end...])
                    parts[at] = part(offer.block.id, String(now))
                    if offer.edited { offering.accepted(offer, parts) } else { offering.stand(parts) }
                    taken += 1
                case 3:
                    guard let offer = offering.shown else { continue }
                    if offer.edited { down.insert(offer.was + ">" + offer.found.offers[0]) } else { mine.insert(offer.was) }
                    offering.keep()
                    kept += 1
                case 4:
                    model.toggle()
                    if !model { offering.forget() }
                case 5, 6:
                    writer = false
                    // The answer of the checker may be about words that do not stand any more.
                    let block = Bool.random(using: &dice) ? parts.randomElement(using: &dice)! : part(Int.random(in: 1...3, using: &dice), words(&dice))
                    let (start, end, fix) = about(block.text, &dice)
                    offering.checked(block, Bool.random(using: &dice) ? [] : [Found(start: start, end: end, kind: "slip", why: "", offers: [fix])])
                case 7: if model, flight == nil { flight = parts }; continue
                default:
                    writer = false
                    guard let then = flight else { continue }
                    flight = nil
                    if then != parts { late += 1 }
                    // As the window does: an answer is not taken in when no model is chosen.
                    guard model else { continue }
                    suggested = true
                    offering.suggested(then.map { block in
                        let (start, end, fix) = about(block.text, &dice)
                        return Suggestion(block: block.id, sort: "shorter", start: start, end: end, why: "", offers: [fix])
                    }, about: then)
                }
                let at = "seed \(seed), step \(step)"
                // Steady: gone by itself only if the checker, asked again, does not find it any more.
                if !writer, let before, before != offering.shown { XCTAssertTrue(!before.edited && !suggested, at) }
                guard let offer = offering.shown else { continue }
                // OnlyWhatStands
                XCTAssertTrue(parts.contains(offer.block), at)
                XCTAssertEqual(offer.was, Offering.words(offer.block.text, offer.found.start, offer.found.end), at)
                XCTAssertFalse(offer.was.isEmpty || offer.was.contains(" "), at)
                // NothingOfItsStays
                XCTAssertTrue(model || !offer.edited, at)
                // TurnedDown
                XCTAssertFalse(offer.edited ? down.contains(offer.was + ">" + offer.found.offers[0]) : mine.contains(offer.was), at)
            }
        }
        XCTAssertTrue(taken > 1000 && kept > 1000 && late > 1000, "it hardly did anything: \(taken) \(kept) \(late)")
    }

    func testAnOfferThatArrivesDoesNotTakeThePlaceOfTheOneShown() {
        var offering = Offering()
        let parts = [part(1, "teh lira"), part(2, "big lira")]
        offering.open(parts)
        offering.go(1)
        offering.checked(parts[0], [Found(start: 0, end: 3, kind: "slip", why: "", offers: ["the"])])
        let shorter = { Suggestion(block: $0, sort: "shorter", start: 4, end: 8, why: "", offers: ["money"]) }
        offering.suggested([shorter(1), shorter(2)], about: parts)
        XCTAssertEqual(offering.shown?.was, "teh")
        offering.keep()
        XCTAssertEqual(offering.shown?.block.id, 1)
        // Going to another part asks about that one.
        offering.go(2)
        XCTAssertEqual(offering.shown?.block.id, 2)
        offering.forget()
        XCTAssertNil(offering.shown)
    }
}
