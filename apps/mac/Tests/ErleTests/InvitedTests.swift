import XCTest
@testable import Erle

/// The same cases as `invited` in crates/gtk/src/setup.rs and `Laptop.invited` on the phone.
final class InvitedTests: XCTestCase {
    private struct Case: Decodable {
        let link: String
        let address: String?
        let key: String?
    }

    func testAnInvitationIsAnAddressAndAKey() throws {
        // From apps/mac/Tests/ErleTests to the top of the repository.
        let top = (0..<5).reduce(URL(fileURLWithPath: #filePath)) { at, _ in at.deletingLastPathComponent() }
        let cases = try JSONDecoder().decode([Case].self, from: Data(contentsOf: top.appendingPathComponent("crates/core/tests/cases/invited.json")))
        XCTAssertFalse(cases.isEmpty)
        for one in cases {
            let read = Service.invited(one.link)
            XCTAssertEqual(read?.address, one.address, one.link)
            XCTAssertEqual(read?.key, one.key, one.link)
        }
    }
}
