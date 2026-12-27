import XCTest
@testable import Erle

final class WordsTests: XCTestCase {
    func testWhatWentWrongIsSaidAsTheServiceSaysIt() {
        XCTAssertEqual(Service.words(["error": "no editor", "say": "As the service puts it"], 503), "As the service puts it")
        XCTAssertEqual(Service.words(["error": "no editor"], 503), "The AI editor is off")
        XCTAssertEqual(Service.words(["error": "taken"], 409), "Something went wrong (409)")
        XCTAssertEqual(Service.words([:], 500), "Something went wrong (500)")
    }
}
