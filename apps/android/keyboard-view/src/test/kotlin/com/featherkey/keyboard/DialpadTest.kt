package com.featherkey.keyboard

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The rows themselves are now decided by `featherkey-layout-engine::dialpad_rows`
 * and pinned by its tests. What stays testable here is the shell's half: the
 * built-in fallback used before the core answers, and the cache identity that
 * makes a pushed change actually redraw.
 */
class DialpadTest {

    @Test fun the_fallback_keypad_is_a_full_e161_grid() {
        // Used when the core has not answered (cold start, or safe mode). A
        // numeric field must never render blank.
        val rows = com.featherkey.keyboard.render.FALLBACK_DIALPAD
        assertEquals(listOf(3, 3, 3, 2), rows.map { it.size })
        assertEquals(
            listOf("1", "2", "3", "4", "5", "6", "7", "8", "9", ".", "0"),
            rows.flatten().map { it.label },
        )
        assertEquals(
            listOf("", "ABC", "DEF", "GHI", "JKL", "MNO", "PQRS", "TUV", "WXYZ", "", "+"),
            rows.flatten().map { it.sub },
        )
    }

    @Test fun the_fallback_digits_carry_no_alternate_so_they_fire_on_contact() {
        val digits = com.featherkey.keyboard.render.FALLBACK_DIALPAD.flatten()
            .filter { it.label.toIntOrNull() != null && it.label != "0" }
        assertEquals(9, digits.size)
        assertTrue(digits.all { it.alt.isEmpty() })
    }

    /**
     * The defect this guards: `buildCells` reads the rows, so the cell cache has
     * to change identity when they do. Without it, switching primary language
     * with a numeric field open redraws the cached cells and silently keeps
     * showing the old separator.
     */
    @Test fun a_rows_change_changes_the_cell_cache_identity() {
        val before = CellLayoutKey(1080, 700, 4, 1, emptyList(), dialRowsVersion = 0)
        val after = before.copy(dialRowsVersion = 1)
        assertNotEquals(before, after)
    }

    @Test fun an_unchanged_rows_version_keeps_the_cache_identity() {
        val a = CellLayoutKey(1080, 700, 4, 1, emptyList(), dialRowsVersion = 3)
        val b = CellLayoutKey(1080, 700, 4, 1, emptyList(), dialRowsVersion = 3)
        assertEquals(a, b)
    }
}
