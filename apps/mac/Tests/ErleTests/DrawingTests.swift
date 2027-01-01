import AppKit
import XCTest
@testable import Erle

final class DrawingTests: XCTestCase {
    func testADrawingCanBeDrawnOnThisMac() {
        let svg = #"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 52 52" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 26h24 M20 17l9 9-9 9"/><circle cx="41" cy="26" r="6.5"/></svg>"#
        XCTAssertEqual(Meant.drawing(svg)?.isTemplate, true)
        XCTAssertNil(Meant.drawing(""))
        XCTAssertNil(Meant.drawing("no drawing"))
    }
}
