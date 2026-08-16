package com.featherkey.keyboard

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * BR-76 — the letter a key SHOWS is the letter it will COMMIT.
 *
 * Before this rule existed the board drew every letter upper-case regardless of
 * shift state, so the user had no way to see whether the next keystroke would
 * land as `a` or `A` — the keys said `A` and typed `a`. The two decisions lived
 * in two places (`KeyPainter.drawKeys` upper-cased unconditionally; the commit
 * path in `TouchHandler` upper-cased only when shifted), which is why they could
 * disagree at all. This tests the single rule both now call.
 */
class KeyCapTest {

    @Test
    fun `unshifted keys show the letter the way it will commit — lower case`() {
        assertEquals("a", ShiftMode.OFF.keyCap("a"))
        assertEquals("q", ShiftMode.OFF.keyCap("q"))
    }

    @Test
    fun `a one-shot shift shows capitals, because the next letter commits as one`() {
        assertEquals("A", ShiftMode.ONE_SHOT.keyCap("a"))
    }

    @Test
    fun `caps lock shows capitals, because every letter commits as one`() {
        assertEquals("A", ShiftMode.LOCKED.keyCap("a"))
    }

    /** The board is laid out in lower case for every script the app ships
     *  (`grid_row("qwertyuiop")`, `"йцукенгшщзхъ"`, `"ςερτυθιοπ"`), so the rule
     *  has to hold beyond ASCII — Cyrillic and Greek keys must light up too. */
    @Test
    fun `non-latin scripts case with the rest`() {
        assertEquals("Й", ShiftMode.LOCKED.keyCap("й"))
        assertEquals("й", ShiftMode.OFF.keyCap("й"))
        assertEquals("Θ", ShiftMode.ONE_SHOT.keyCap("θ"))
    }

    /** Long-press alternates run through the same rule: the popup showed `É`
     *  while an unshifted pick committed `é`. */
    @Test
    fun `accented alternates follow the same rule`() {
        assertEquals("é", ShiftMode.OFF.keyCap("é"))
        assertEquals("É", ShiftMode.ONE_SHOT.keyCap("é"))
        assertEquals("Ç", ShiftMode.LOCKED.keyCap("ç"))
    }

    /** Digits and punctuation have no case. Shift must leave them untouched
     *  rather than, say, turning `.` into something else — the number and symbol
     *  pages share this rule with the letter page. */
    @Test
    fun `caseless characters are returned unchanged in every mode`() {
        for (mode in ShiftMode.entries) {
            assertEquals("7", mode.keyCap("7"))
            assertEquals(".", mode.keyCap("."))
            assertEquals("€", mode.keyCap("€"))
        }
    }

    /**
     * The rule is locale-independent on purpose. `String.uppercase()` with no
     * argument is `Locale.ROOT`, not the device locale: the alternative would
     * make a Turkish device draw `İ` on a key that commits `I`, which is the
     * exact draw/commit split this requirement exists to close. When FeatherKey
     * ships a Turkish lexicon this becomes a real decision and moves to the
     * shared core with the language in hand; today none of the seven bundled
     * languages (de, en, es, fr, it, lb, pt) case differently from root.
     */
    @Test
    fun `casing does not follow the device locale`() {
        val previous = java.util.Locale.getDefault()
        try {
            java.util.Locale.setDefault(java.util.Locale.forLanguageTag("tr"))
            assertEquals("I", ShiftMode.LOCKED.keyCap("i"))
        } finally {
            java.util.Locale.setDefault(previous)
        }
    }
}
