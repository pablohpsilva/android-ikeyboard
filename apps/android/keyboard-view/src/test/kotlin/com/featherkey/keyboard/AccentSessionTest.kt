package com.featherkey.keyboard

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AccentSessionTest {

    @Test fun opening_with_variants_activates() {
        val s = AccentSession()
        assertTrue(s.open('e', listOf("é", "è", "ê", "ë")))
        assertTrue(s.active)
        assertEquals(listOf("é", "è", "ê", "ë"), s.variants)
        assertEquals(-1, s.index)
    }

    @Test fun opening_with_no_variants_does_not_activate() {
        val s = AccentSession()
        assertFalse(s.open('q', emptyList()))
        assertFalse(s.active)
    }

    @Test fun release_without_moving_commits_the_base_letter() {
        val s = AccentSession()
        s.open('e', listOf("é", "è", "ê", "ë"))
        assertEquals("e", s.release())
    }

    @Test fun release_after_moving_commits_the_highlighted_variant() {
        val s = AccentSession()
        s.open('e', listOf("é", "è", "ê", "ë"))
        s.moveTo(x = 150f, left = 100f, cellW = 40f) // (150-100)/40 = 1 -> è
        assertEquals("è", s.release())
    }

    @Test fun release_when_inactive_is_null() {
        assertNull(AccentSession().release())
    }

    @Test fun reset_clears_state() {
        val s = AccentSession()
        s.open('e', listOf("é", "è", "ê", "ë"))
        s.reset()
        assertFalse(s.active)
        assertEquals(-1, s.index)
    }

    // --- Popup hit-test (ported from the retired Accents.variantIndexAt tests) ---

    @Test fun hit_test_maps_x_to_cell_index() {
        val s = AccentSession()
        s.open('e', listOf("é", "è", "ê", "ë")) // 4 cells
        // Popup left=100, each cell 40 wide, 4 cells -> spans [100,260).
        s.moveTo(110f, left = 100f, cellW = 40f)
        assertEquals(0, s.index)
        s.moveTo(185f, left = 100f, cellW = 40f)
        assertEquals(2, s.index)
        s.moveTo(255f, left = 100f, cellW = 40f)
        assertEquals(3, s.index)
    }

    @Test fun hit_test_outside_the_band_leaves_the_highlight_unchanged() {
        val s = AccentSession()
        s.open('e', listOf("é", "è", "ê", "ë"))
        s.moveTo(150f, left = 100f, cellW = 40f) // index 1
        assertEquals(1, s.index)
        s.moveTo(90f, left = 100f, cellW = 40f) // left of band: no-op
        assertEquals(1, s.index)
        s.moveTo(260f, left = 100f, cellW = 40f) // right of band: no-op
        assertEquals(1, s.index)
    }
}
