import XCTest

/// On the simulator the app must launch, render SwiftUI, and run the Keychain-backed
/// session. With no server reachable it settles on the "can't reach" screen, which this
/// asserts — a smoke test beyond the compile-only build.
final class LaunchUITests: XCTestCase {
    func testLandsOnCannotReachServer() {
        let app = XCUIApplication()
        app.launch()
        XCTAssertTrue(
            app.staticTexts["Can't reach your server"].waitForExistence(timeout: 20),
            "Expected the can't-reach-server screen on launch with no server."
        )
    }
}
