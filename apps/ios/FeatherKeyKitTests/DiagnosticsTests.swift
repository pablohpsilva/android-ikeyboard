import XCTest
@testable import FeatherKeyKit

/// Proves the opt-in diagnostics FFI surface (P0-F / BR-60, BR-61) round-trips
/// from Swift against the real core. Like `KeymapTests.swift`, this is the
/// only genuinely cross-language executable proof this task has: no JVM unit
/// test in this repo can reach the native core (see `EmojiTests.swift`'s doc
/// comment for the same constraint), so the opt-in / default-off / clear-on-
/// withdraw behaviour — which is the whole point of this feature (BR-21,
/// BR-22) — is proven here, at a real FFI boundary, against the actual
/// `KeyboardCore`.
final class DiagnosticsTests: XCTestCase {

    func testDiagnosticsAreDisabledByDefault() throws {
        let core = try makeTestCore()
        XCTAssertTrue(core.diagnosticsSnapshot().isEmpty)
    }

    func testEnablingDiagnosticsRecordsAtARealSeam() throws {
        let core = try makeTestCore()
        core.setDiagnosticsEnabled(enabled: true)
        core.useNumericLayout()
        let snapshot = core.diagnosticsSnapshot()
        XCTAssertEqual(snapshot.count, 1)
        XCTAssertEqual(snapshot.first?.code, "LayoutSwitched")
        // A millisecond timestamp crossed the FFI, not any typed text.
        XCTAssertGreaterThanOrEqual(snapshot.first?.atMillis ?? -1, 0)
    }

    func testDisablingDiagnosticsClearsTheBuffer() throws {
        // BR-22: withdrawing consent removes what was already collected, not
        // just what would come next.
        let core = try makeTestCore()
        core.setDiagnosticsEnabled(enabled: true)
        core.useNumericLayout()
        XCTAssertEqual(core.diagnosticsSnapshot().count, 1)

        core.setDiagnosticsEnabled(enabled: false)
        XCTAssertTrue(core.diagnosticsSnapshot().isEmpty)
    }
}
