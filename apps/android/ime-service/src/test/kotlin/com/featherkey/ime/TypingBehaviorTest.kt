package com.featherkey.ime

import com.featherkey.ime.input.autoCapsIfEnabled
import com.featherkey.ime.input.completionsIfEnabled
import com.featherkey.ime.input.correctIfEnabled
import com.featherkey.ime.input.periodShortcutIfEnabled
import com.featherkey.platform.TypingBehavior
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * BR-15's four switches.
 *
 * The real assertion in every "off" case is `calls` being **empty** — the core
 * was not consulted. Checking only the returned value would pass just as
 * happily for an implementation that asks and discards, which is a different
 * and worse behaviour: it still sends the user's word to a component they
 * asked to stop using.
 *
 * Every "off" case is paired with an "on" case. Without the pair, a permanently
 * broken path would satisfy the off-assertion forever.
 */
class TypingBehaviorTest {

    /** Records which guarded work was reached, so an absent call is observable. */
    private class Recorder {
        val calls = mutableListOf<String>()

        fun correct(word: String): String? {
            calls += "correct($word)"
            return "cat"
        }

        fun complete(): List<String> {
            calls += "complete"
            return listOf("cat", "car")
        }

        fun autoCaps(): Boolean {
            calls += "autoCaps"
            return true
        }

        fun period(): String? {
            calls += "period"
            return ". "
        }
    }

    // ---- defaults: the upgrade contract ------------------------------------

    @Test
    fun `every behaviour defaults to on so an upgrade changes nothing`() {
        val b = TypingBehavior()
        assertTrue(
            "a user who never opens settings must get the keyboard they had",
            b.autoCorrect && b.predictions && b.autoCapitalize && b.periodShortcut,
        )
    }

    // ---- auto-correction ---------------------------------------------------

    @Test
    fun `autocorrect off means the correction is never requested`() {
        val r = Recorder()
        val out = correctIfEnabled(TypingBehavior(autoCorrect = false), "xat") { r.correct(it) }
        assertEquals("the typed word is committed unchanged", "xat", out)
        assertEquals("the core must not be consulted at all", emptyList<String>(), r.calls)
    }

    @Test
    fun `autocorrect on does request the correction and applies it`() {
        val r = Recorder()
        val out = correctIfEnabled(TypingBehavior(autoCorrect = true), "xat") { r.correct(it) }
        assertEquals("cat", out)
        assertEquals(listOf("correct(xat)"), r.calls)
    }

    @Test
    fun `autocorrect on with no correction found keeps the typed word`() {
        val out = correctIfEnabled(TypingBehavior(autoCorrect = true), "zorblat") { null }
        assertEquals("zorblat", out)
    }

    // ---- predictions -------------------------------------------------------

    @Test
    fun `predictions off empties the strip without ranking anything`() {
        val r = Recorder()
        val strip = completionsIfEnabled(TypingBehavior(predictions = false)) { r.complete() }
        assertEquals(emptyList<String>(), strip)
        assertEquals(emptyList<String>(), r.calls)
    }

    @Test
    fun `predictions on returns the completions`() {
        val r = Recorder()
        val strip = completionsIfEnabled(TypingBehavior(predictions = true)) { r.complete() }
        assertEquals(listOf("cat", "car"), strip)
        assertEquals(listOf("complete"), r.calls)
    }

    // ---- auto-capitalisation ----------------------------------------------

    @Test
    fun `auto-capitalisation off never arms shift and never asks`() {
        val r = Recorder()
        assertEquals(false, autoCapsIfEnabled(TypingBehavior(autoCapitalize = false)) { r.autoCaps() })
        assertEquals(emptyList<String>(), r.calls)
    }

    @Test
    fun `auto-capitalisation on defers to the core`() {
        val r = Recorder()
        assertEquals(true, autoCapsIfEnabled(TypingBehavior(autoCapitalize = true)) { r.autoCaps() })
        assertEquals(listOf("autoCaps"), r.calls)
    }

    // ---- the period shortcut ----------------------------------------------

    @Test
    fun `the period shortcut off leaves a double space as two spaces`() {
        val r = Recorder()
        assertEquals(null, periodShortcutIfEnabled(TypingBehavior(periodShortcut = false)) { r.period() })
        assertEquals(emptyList<String>(), r.calls)
    }

    @Test
    fun `the period shortcut on produces the replacement`() {
        val r = Recorder()
        assertEquals(". ", periodShortcutIfEnabled(TypingBehavior(periodShortcut = true)) { r.period() })
        assertEquals(listOf("period"), r.calls)
    }

    // ---- independence ------------------------------------------------------

    @Test
    fun `each switch gates only its own behaviour`() {
        // The failure this catches is a shared "smart typing" flag masquerading
        // as four switches — one setting that turns off four unrelated things is
        // the setting users cannot predict.
        val r = Recorder()
        val b = TypingBehavior(autoCorrect = false, predictions = true)
        correctIfEnabled(b, "xat") { r.correct(it) }
        val strip = completionsIfEnabled(b) { r.complete() }
        assertEquals("predictions must be unaffected by the autocorrect switch", listOf("cat", "car"), strip)
        assertEquals(listOf("complete"), r.calls)
    }
}
