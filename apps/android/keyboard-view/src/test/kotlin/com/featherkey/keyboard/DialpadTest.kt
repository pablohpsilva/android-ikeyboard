package com.featherkey.keyboard

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DialpadTest {
    @Test fun rows_are_the_e161_telephone_keypad() {
        val rows = Dialpad.rows(".", ",")
        assertEquals(4, rows.size)
        // Row 4 is two character keys; the view adds backspace as the third
        // cell, so all four rows share one 3-column grid.
        assertEquals(listOf(3, 3, 3, 2), rows.map { it.size })
        assertEquals(
            listOf("1", "2", "3", "4", "5", "6", "7", "8", "9", ".", "0"),
            rows.flatten().map { it.label },
        )
        // E.161 letter subtitles, and the "+" hint under zero.
        assertEquals(
            listOf("", "ABC", "DEF", "GHI", "JKL", "MNO", "PQRS", "TUV", "WXYZ", "", "+"),
            rows.flatten().map { it.sub },
        )
    }

    @Test fun the_separator_key_carries_the_other_separator_as_its_alternate() {
        assertEquals(",", Dialpad.rows(".", ",").last()[0].alt)
        assertEquals(".", Dialpad.rows(",", ".").last()[0].alt)
        assertEquals(",", Dialpad.rows(",", ".").last()[0].label)
    }

    @Test fun zero_offers_plus_on_long_press() {
        val zero = Dialpad.rows(".", ",").last()[1]
        assertEquals("0", zero.label)
        assertEquals("+", zero.sub)
        assertEquals("+", zero.alt)
    }

    @Test fun the_digits_have_no_alternates_so_they_still_fire_on_contact() {
        val digits = Dialpad.rows(".", ",").flatten()
            .filter { it.label.toIntOrNull() != null && it.label != "0" }
        assertEquals(9, digits.size)
        assertTrue(digits.all { it.alt.isEmpty() })
    }
}
