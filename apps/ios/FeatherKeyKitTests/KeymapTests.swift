import XCTest
@testable import FeatherKeyKit

/// Proves the long-press accent alternates FFI surface (P0-E / BR-72, BR-18)
/// round-trips from Swift against the real core. This is the only genuinely
/// cross-language executable proof this task has: no JVM unit test in this
/// repo can reach the native core (see `EmojiTests.swift`'s doc comment for
/// the same constraint), so the language-ordering acceptance criterion — the
/// post-Tier-1 fix that must survive the move out of Kotlin — is proven here,
/// at a real FFI boundary, against the actual `KeyboardCore`.
final class KeymapTests: XCTestCase {

    func testAlternatesForOffersTheFullInventory() throws {
        let core = try makeTestCore()
        XCTAssertEqual(core.alternatesFor(base: "e"), ["é", "è", "ê", "ë"])
    }

    func testALetterWithNoAccentsIsEmpty() throws {
        let core = try makeTestCore()
        XCTAssertTrue(core.alternatesFor(base: "q").isEmpty)
    }

    func testAnEmptyBaseIsEmptyNotACrash() throws {
        let core = try makeTestCore()
        XCTAssertTrue(core.alternatesFor(base: "").isEmpty)
    }

    /// The ordering acceptance criterion: switching the active languages
    /// re-orders the alternates without the caller passing languages in on
    /// the call itself — the core already knows them.
    func testActiveLanguagesOrderTheAlternates() throws {
        let core = try makeTestCore()
        try core.setActiveLanguages(languages: [
            LanguagePack(tag: "de", words: ["katze"], proper: []),
        ])
        XCTAssertEqual(core.alternatesFor(base: "a").first, "ä")

        try core.setActiveLanguages(languages: [
            LanguagePack(tag: "fr", words: ["chat"], proper: []),
        ])
        let french = core.alternatesFor(base: "e")
        let acuteIndex = french.firstIndex(of: "é")
        let diaeresisIndex = french.firstIndex(of: "ë")
        XCTAssertNotNil(acuteIndex)
        XCTAssertNotNil(diaeresisIndex)
        XCTAssertLessThan(acuteIndex!, diaeresisIndex!)
    }
}
