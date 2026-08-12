import XCTest
@testable import FeatherKeyKit

/// Proves the emoji catalog/recents FFI surface (P0-D / BR-44) round-trips
/// from Swift against the real core. This is the only genuinely
/// cross-language executable proof this task has: no JVM unit test in this
/// repo can reach the native core (see `EmojiRecentsMigrationTest.kt`'s doc
/// comment), so the migration's idempotence — the acceptance criterion for
/// this task — is proven on the JVM side only for the Kotlin-side parsing,
/// and here, at a real FFI boundary, for the actual import call.
final class EmojiTests: XCTestCase {

    func testEmojiCategoriesReturnsTheBundledCatalog() throws {
        let core = try makeTestCore()
        let categories = core.emojiCategories()
        XCTAssertEqual(categories.count, 9)
        XCTAssertEqual(categories.first?.tabGlyph, "😀")
        XCTAssertFalse(categories.first?.emojis.isEmpty ?? true)
    }

    func testANewCoreHasNoEmojiRecents() throws {
        let core = try makeTestCore()
        XCTAssertTrue(core.emojiRecents().isEmpty)
    }

    func testRecordEmojiUsePutsTheNewestEmojiFirst() throws {
        let core = try makeTestCore()
        core.recordEmojiUse(emoji: "😀")
        core.recordEmojiUse(emoji: "🎹")
        XCTAssertEqual(core.emojiRecents(), ["🎹", "😀"])
    }

    /// The data-migration acceptance criterion (see the crate README): a
    /// legacy SharedPreferences list, most-recent-first, must land in the
    /// same order after import.
    func testImportEmojiRecentsCarriesTheLegacyListAcross() throws {
        let core = try makeTestCore()
        core.importEmojiRecents(recents: ["😀", "🎹"])
        XCTAssertEqual(core.emojiRecents(), ["😀", "🎹"])
    }

    /// An interrupted upgrade retries the migration; running the same import
    /// twice through the real FFI call must not double the list.
    func testImportEmojiRecentsIsIdempotent() throws {
        let core = try makeTestCore()
        core.importEmojiRecents(recents: ["😀", "🎹"])
        core.importEmojiRecents(recents: ["😀", "🎹"])
        XCTAssertEqual(core.emojiRecents(), ["😀", "🎹"])
    }
}
