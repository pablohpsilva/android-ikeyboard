package com.featherkey.ime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/**
 * Pure, on-JVM coverage for the emoji-recents migration (P0-D / BR-44): the
 * legacy-format parser and the marker-file orchestration (import -> mark,
 * abort-keeps-retrying). Unlike [LegacyMigration], the real data source is
 * `SharedPreferences` (needs a Context, so [EmojiRecentsMigration.migrate]'s
 * `Context`-taking overload is not covered here — see that class's doc
 * comment) but the parsing and orchestration are Context-free by design and
 * so are fully covered on a plain JVM, mirroring [LegacyMigrationTest].
 */
class EmojiRecentsMigrationTest {

    @get:Rule val tmp = TemporaryFolder()

    // --- parseRecents (mirrors the retired EmojiRecents.list()) --------------

    @Test fun parseRecents_reads_newline_joined_entries_most_recent_first() {
        assertEquals(listOf("😀", "🎹"), EmojiRecentsMigration.parseRecents("😀\n🎹"))
    }

    @Test fun parseRecents_of_null_is_empty() {
        assertEquals(emptyList<String>(), EmojiRecentsMigration.parseRecents(null))
    }

    @Test fun parseRecents_drops_empty_entries() {
        // Mirrors EmojiRecents.list()'s `.filter { it.isNotEmpty() }`.
        assertEquals(listOf("😀", "🎹"), EmojiRecentsMigration.parseRecents("😀\n\n🎹\n"))
    }

    @Test fun parseRecents_of_empty_string_is_empty() {
        assertEquals(emptyList<String>(), EmojiRecentsMigration.parseRecents(""))
    }

    // --- migrate orchestration -------------------------------------------

    @Test fun migrate_imports_the_legacy_list_and_marks_done() {
        val dir = tmp.newFolder()
        var seen: List<String>? = null
        assertTrue(EmojiRecentsMigration.isPending(dir))

        val ran = EmojiRecentsMigration.migrate(dir, "😀\n🎹") { recents -> seen = recents }

        assertTrue(ran)
        assertEquals(listOf("😀", "🎹"), seen)
        assertFalse("migration no longer pending", EmojiRecentsMigration.isPending(dir))
    }

    @Test fun migrate_is_idempotent_once_marker_written() {
        val dir = tmp.newFolder()
        EmojiRecentsMigration.migrate(dir, "😀\n🎹") { }

        var calledAgain = false
        val ran = EmojiRecentsMigration.migrate(dir, "😀\n🎹") { calledAgain = true }

        assertFalse(ran)
        assertFalse(calledAgain)
    }

    @Test fun migrate_with_no_legacy_prefs_marks_done_without_importing() {
        val dir = tmp.newFolder()
        var called = false

        val ran = EmojiRecentsMigration.migrate(dir, null) { called = true }

        assertFalse(ran)
        assertFalse(called)
        assertFalse(EmojiRecentsMigration.isPending(dir))
    }

    @Test fun migrate_abort_on_apply_failure_keeps_retrying() {
        val dir = tmp.newFolder()

        val err = runCatching {
            EmojiRecentsMigration.migrate(dir, "😀") { throw RuntimeException("import failed") }
        }

        assertTrue(err.isFailure)
        assertTrue("no marker written on failure", EmojiRecentsMigration.isPending(dir))
    }
}
