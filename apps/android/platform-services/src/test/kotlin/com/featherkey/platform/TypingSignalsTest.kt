package com.featherkey.platform

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TypingSignalsTest {

    // --- momentum: BR-26 only -------------------------------------------------

    @Test
    fun `momentum is observed without learning consent`() {
        // The defect this pins: momentum used to sit behind the learning-consent
        // switch, so turning personalization off silently killed autocorrect in
        // every non-primary language.
        assertTrue(TypingSignals.mayObserveLanguage("hello", sensitive = false))
    }

    @Test
    fun `momentum is never observed in a sensitive field`() {
        assertFalse(TypingSignals.mayObserveLanguage("hunter2", sensitive = true))
    }

    @Test
    fun `an empty word is never observed`() {
        assertFalse(TypingSignals.mayObserveLanguage("", sensitive = false))
    }

    // --- learning: BR-22 and BR-26 -------------------------------------------

    @Test
    fun `learning requires consent`() {
        assertFalse(TypingSignals.mayLearn("hello", sensitive = false, consented = false))
        assertTrue(TypingSignals.mayLearn("hello", sensitive = false, consented = true))
    }

    @Test
    fun `learning is refused in a sensitive field even with consent`() {
        assertFalse(TypingSignals.mayLearn("hunter2", sensitive = true, consented = true))
    }

    @Test
    fun `an empty word is never learned`() {
        assertFalse(TypingSignals.mayLearn("", sensitive = false, consented = true))
    }

    // --- the relationship between the two gates ------------------------------

    @Test
    fun `whatever may be learned may also be observed`() {
        // The asymmetry is one-directional by construction: learning is strictly
        // the stronger gate. If this ever inverts, a word could be stored that
        // was never allowed to touch ephemeral state, which would be incoherent.
        for (word in listOf("", "hello")) {
            for (sensitive in listOf(true, false)) {
                for (consented in listOf(true, false)) {
                    if (TypingSignals.mayLearn(word, sensitive, consented)) {
                        assertTrue(
                            "learnable but not observable: '$word' sensitive=$sensitive",
                            TypingSignals.mayObserveLanguage(word, sensitive),
                        )
                    }
                }
            }
        }
    }

    @Test
    fun `consent alone never unlocks a sensitive field`() {
        // BR-26 is not a preference: no consent value opens a sensitive field.
        for (consented in listOf(true, false)) {
            assertFalse(TypingSignals.mayLearn("secret", sensitive = true, consented = consented))
        }
    }
}
