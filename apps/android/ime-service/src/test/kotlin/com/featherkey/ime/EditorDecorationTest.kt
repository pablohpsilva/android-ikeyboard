package com.featherkey.ime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class EditorDecorationTest {

    @Test
    fun `no decoration yields no composing text`() {
        val d = EditorDecoration()
        assertNull(d.resolve())
    }

    @Test
    fun `an inline prediction composes the completion suffix`() {
        val d = EditorDecoration()
        d.setInlinePrediction("hello", "hel")
        assertEquals(Decoration.Inline("lo"), d.resolve())
    }

    @Test
    fun `a correction underline wins over an inline prediction`() {
        // Precedence is not arbitrary: a correction has already changed the
        // user's text, so it must stay visible. A prediction is only an offer.
        val d = EditorDecoration()
        d.setInlinePrediction("hello", "hel")
        d.setCorrectionUnderline("teh", "the")
        assertEquals(Decoration.Underline("the", "teh"), d.resolve())
    }

    @Test
    fun `clearing the correction restores the pending prediction`() {
        val d = EditorDecoration()
        d.setInlinePrediction("hello", "hel")
        d.setCorrectionUnderline("teh", "the")
        d.clearCorrection()
        assertEquals(Decoration.Inline("lo"), d.resolve())
    }

    @Test
    fun `a prediction that does not extend the prefix is rejected`() {
        val d = EditorDecoration()
        d.setInlinePrediction("world", "hel")
        assertNull(d.resolve())
    }

    @Test
    fun `an active swipe span suppresses all decoration`() {
        // A swiped word is already an atomic span; layering a composing region
        // over it is what produced the double-delete bug the atomic-span
        // tracking exists to prevent.
        val d = EditorDecoration()
        d.setInlinePrediction("hello", "hel")
        d.setSwipeSpanActive(true)
        assertNull(d.resolve())
    }
}
