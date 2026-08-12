import XCTest
@testable import FeatherKeyKit

/// Proves the smart-typing FFI surface round-trips from Swift.
/// The iOS keyboard UI is deliberately untouched this cycle; this test exists
/// so the surface cannot quietly become Kotlin-only.
final class SmartTypingTests: XCTestCase {

    func testAutoCapitalizeAtSentenceStart() throws {
        let core = try makeTestCore()
        XCTAssertTrue(core.autoCapitalize(preceding: ""))
        XCTAssertTrue(core.autoCapitalize(preceding: "Hello. "))
        XCTAssertTrue(core.autoCapitalize(preceding: "hello\n"))
        XCTAssertFalse(core.autoCapitalize(preceding: "hello wor"))
    }

    func testDoubleSpacePeriod() throws {
        let core = try makeTestCore()
        XCTAssertEqual(core.doubleSpacePeriod(preceding: "hello ", typed: " "), ". ")
        XCTAssertNil(core.doubleSpacePeriod(preceding: "hello", typed: " "))
    }

    func testSmartQuoteCurlsByContext() throws {
        let core = try makeTestCore()
        XCTAssertEqual(core.smartQuote(preceding: "", typed: "\""), "\u{201C}")
        XCTAssertEqual(core.smartQuote(preceding: "bye", typed: "\""), "\u{201D}")
    }

    func testMatchCase() throws {
        let core = try makeTestCore()
        XCTAssertEqual(core.matchCase(source: "Hel", target: "hello"), "Hello")
        XCTAssertEqual(core.matchCase(source: "HELL", target: "hello"), "HELLO")
    }

    /// BR-69's proper-noun capitalization input — the second gap found while
    /// porting `TypingRules.kt`'s Kotlin oracle (not in the original task
    /// brief; see the task report).
    func testPrecedingWordStartsSentence() throws {
        let core = try makeTestCore()
        XCTAssertTrue(core.precedingWordStartsSentence(before: "", word: ""))
        XCTAssertTrue(core.precedingWordStartsSentence(before: "Hi. paris", word: "paris"))
        XCTAssertFalse(core.precedingWordStartsSentence(before: "hi paris", word: "paris"))
    }

    /// "word ," -> "word," — the other gap found while porting the oracle.
    func testCollapsesPrecedingSpace() throws {
        let core = try makeTestCore()
        XCTAssertTrue(core.collapsesPrecedingSpace(typed: ","))
        XCTAssertFalse(core.collapsesPrecedingSpace(typed: "a"))
        XCTAssertFalse(core.collapsesPrecedingSpace(typed: ""))
    }
}
