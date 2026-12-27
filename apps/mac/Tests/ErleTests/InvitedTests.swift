import XCTest
@testable import Erle

/// The same cases as `invited` in crates/gtk/src/setup.rs and `Laptop.invited` on the phone.
final class InvitedTests: XCTestCase {
    func testAnInvitationIsAnAddressAndAKey() {
        for (link, address, key) in [(" erle://100.64.0.12:8439/a-Key_1\n", "100.64.0.12:8439", "a-Key_1"), ("erle://[fd7a::1]:8439/k/", "[fd7a::1]:8439", "k")] {
            let read = Service.invited(link)
            XCTAssertEqual(read?.address, address)
            XCTAssertEqual(read?.key, key)
        }
        for not in ["", "erle://", "erle://laptop", "erle://laptop/", "erle:///k", "erle://laptop/a/b", "erle://me@laptop/k", "http://laptop/k"] {
            XCTAssertNil(Service.invited(not), not)
        }
    }
}
