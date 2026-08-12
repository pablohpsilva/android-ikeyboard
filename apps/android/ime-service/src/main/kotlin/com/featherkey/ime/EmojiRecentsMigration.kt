package com.featherkey.ime

/*
 * One-time migration of the legacy `EmojiRecents` SharedPreferences list into
 * the encrypted core (P0-D / BR-44). The retired `EmojiRecents.kt` stored the
 * user's recently-used emoji, most-recent-first and newline-joined, in a plain
 * `featherkey_emoji`/`recents` SharedPreferences entry. Moving the model into
 * the core without carrying that list across would silently empty every
 * existing user's recents on upgrade — there is no crash, no error, just a
 * quietly reset list. This migration exists to make that impossible.
 *
 * Mirrors LegacyMigration.kt's shape deliberately: a pure parser
 * ([parseRecents]) plus a testable orchestration overload keyed on a
 * `filesDir` marker file rather than `Context`, so — unlike a design that
 * threads `SharedPreferences` straight through — both pieces run on a plain
 * JVM unit test. Only the real entry point ([migrate] taking a [Context])
 * needs Android and is therefore exercised on-device only, exactly like
 * `LegacyMigration.migrate(filesDir, bridge)`'s own Context-free design.
 *
 * Crash-safety: `importEmojiRecents` is set-semantics (idempotent), so a
 * migration that runs again after a crash mid-import cannot double the list.
 * The marker is written only after the import call returns, so a failure
 * there leaves the marker absent and the migration retries on the next
 * launch — same ordering as LegacyMigration.
 *
 * Not consent-gated, for the same reason as LegacyMigration: which emoji the
 * user picked is not new learning, it is the user's own prior data already
 * recorded (as a plain, non-learned preference) under the old model.
 */

import android.content.Context
import com.featherkey.ffi.FeatherKeyBridge
import java.io.File

object EmojiRecentsMigration {

    private const val PREFS_FILE = "featherkey_emoji"
    private const val PREFS_KEY = "recents"
    /** Versioned so a future migration can define its own marker without clashing. */
    private const val MARKER_FILE = "emoji_recents_migrated.v1"

    /**
     * Parse the legacy newline-joined recents blob exactly as the retired
     * `EmojiRecents.list()` read it: split on `\n`, drop empty entries. `null`
     * (no SharedPreferences entry ever written) parses as an empty list.
     */
    fun parseRecents(raw: String?): List<String> =
        raw?.split("\n")?.filter { it.isNotEmpty() }.orEmpty()

    /** True if the migration still needs to run for [filesDir]. */
    fun isPending(filesDir: File): Boolean = !File(filesDir, MARKER_FILE).exists()

    /**
     * Testable core of the migration. [rawPrefsValue] is the raw
     * `featherkey_emoji`/`recents` SharedPreferences string (or `null` if
     * never written). [apply] receives the parsed, most-recent-first list and
     * MUST import it; it must throw if the import/persist fails so the marker
     * is not written and the next launch retries. Returns `true` if anything
     * was actually imported.
     */
    internal fun migrate(
        filesDir: File,
        rawPrefsValue: String?,
        apply: (List<String>) -> Unit,
    ): Boolean {
        val marker = File(filesDir, MARKER_FILE)
        if (marker.exists()) return false
        val recents = parseRecents(rawPrefsValue)
        if (recents.isNotEmpty()) apply(recents)
        runCatching { marker.createNewFile() }
        return recents.isNotEmpty()
    }

    /**
     * Real entry point: reads the legacy `featherkey_emoji`/`recents`
     * SharedPreferences entry from [context] and imports it into [bridge].
     * Not JVM-testable (SharedPreferences needs an Android context) — see
     * [migrate] above for the pure, testable core this delegates to.
     */
    fun migrate(context: Context, filesDir: File, bridge: FeatherKeyBridge): Boolean {
        val prefs = context.getSharedPreferences(PREFS_FILE, Context.MODE_PRIVATE)
        return migrate(filesDir, prefs.getString(PREFS_KEY, null)) { recents ->
            bridge.importEmojiRecents(recents)
        }
    }
}
