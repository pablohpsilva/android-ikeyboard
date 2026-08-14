package com.featherkey.keyboard

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class AlternatesTest {
    @Test fun a_cell_carried_alternate_wins_over_the_keymap() {
        assertEquals(listOf(","), Alternates.of(alt = ",", fromKeymap = emptyList()))
    }

    @Test fun a_cell_carried_alternate_is_used_even_when_the_keymap_has_some() {
        // The dialpad's separator must offer exactly the other separator, not
        // whatever the keymap happens to hold for that character.
        assertEquals(listOf("."), Alternates.of(alt = ".", fromKeymap = listOf("x", "y")))
    }

    @Test fun a_cell_with_no_alternate_falls_back_to_the_keymap() {
        assertEquals(listOf("€", "£"), Alternates.of(alt = "", fromKeymap = listOf("€", "£")))
    }

    @Test fun a_plain_char_key_has_no_alternates_and_so_still_fires_on_contact() {
        // The regression guard for '.' on the 123 and #+= pages: the whole
        // reason the alternate is cell data rather than a keymap entry.
        assertTrue(Alternates.of(alt = "", fromKeymap = emptyList()).isEmpty())
    }
}
