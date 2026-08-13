package com.featherkey.keyboard

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class KeyboardGeometryTest {
    // px stand-ins (dp-independent): strip=42, row=52, func=54, inset=10
    @Test fun strip_bearing_height_includes_the_strip_band() {
        val h = KeyboardGeometry.totalHeightPx(
            stripReserved = true, rowPx = 52f, funcPx = 54f, insetPx = 10f, stripPx = 42f,
        )
        assertEquals(42f + 52f * 3 + 54f + 10f, h, 0.001f)
    }

    @Test fun emoji_height_excludes_the_strip_band() {
        val h = KeyboardGeometry.totalHeightPx(
            stripReserved = false, rowPx = 52f, funcPx = 54f, insetPx = 10f, stripPx = 42f,
        )
        assertEquals(52f * 3 + 54f + 10f, h, 0.001f)
    }

    @Test fun content_top_offset_matches_the_reserved_band() {
        assertEquals(42f, KeyboardGeometry.contentTopPx(stripReserved = true, stripPx = 42f), 0.001f)
        assertEquals(0f, KeyboardGeometry.contentTopPx(stripReserved = false, stripPx = 42f), 0.001f)
    }
    // Note: neither function takes `suggestions` — height cannot depend on strip contents by construction.

    @Test fun dialpad_reserves_a_fourth_content_row() {
        val three = KeyboardGeometry.totalHeightPx(
            stripReserved = true, rowPx = 52f, funcPx = 54f, insetPx = 10f, stripPx = 42f,
        )
        val four = KeyboardGeometry.totalHeightPx(
            stripReserved = true, rowPx = 52f, funcPx = 54f, insetPx = 10f, stripPx = 42f,
            contentRows = 4,
        )
        assertEquals(three + 52f, four, 0.001f) // exactly one extra row
    }

    @Test fun dialpad_has_no_function_row() {
        // Fully-numeric dialpad: 4 content rows, NO shared function row (funcPx = 0).
        val dialpad = KeyboardGeometry.totalHeightPx(
            stripReserved = true, rowPx = 52f, funcPx = 0f, insetPx = 10f, stripPx = 42f,
            contentRows = 4,
        )
        assertEquals(42f + 52f * 4 + 10f, dialpad, 0.001f) // strip + 4 rows + inset, no func row
        // And it is exactly one function-row shorter than a dialpad that still had one:
        val withFuncRow = KeyboardGeometry.totalHeightPx(
            stripReserved = true, rowPx = 52f, funcPx = 54f, insetPx = 10f, stripPx = 42f,
            contentRows = 4,
        )
        assertEquals(withFuncRow - 54f, dialpad, 0.001f)
    }

    // --- The band reserved below the function row (the system's IME nav bar) ---
    //
    // Measured on a Pixel 8 Pro (Android 17, gesture nav, density 2.25): the IME
    // window is [0,1623]..[1008,2244]; navigationBars().bottom = 54px; the system
    // paints its IME-switcher glyph across y 2172..2208 — centred on 2190, the
    // TOP EDGE of that 54px band. 18 of its 37px land above the band, on the
    // enter key. So the reserved band must exceed the reported inset.

    @Test fun bottom_band_adds_clearance_for_a_glyph_centred_on_the_inset_edge() {
        val band = KeyboardGeometry.bottomBandPx(
            navInsetPx = 54f, imeNavBarPresent = true, minBandPx = 54f, glyphClearancePx = 22f,
        )
        assertEquals(76f, band, 0.001f)
        // The half-glyph measured 18px; the band must clear it, not merely equal it.
        assertTrue("band must clear the 18px overhang", band - 54f >= 18f)
    }

    @Test fun bottom_band_falls_back_to_the_minimum_when_no_inset_is_reported() {
        // The reported failure: devices that draw the IME nav bar but hand an IME
        // a zero navigation-bar inset for it. Reserving the inset verbatim
        // reserves nothing and the whole bar lands on the bottom row.
        val band = KeyboardGeometry.bottomBandPx(
            navInsetPx = 0f, imeNavBarPresent = true, minBandPx = 54f, glyphClearancePx = 22f,
        )
        assertEquals(76f, band, 0.001f)
    }

    @Test fun bottom_band_follows_an_inset_larger_than_the_minimum() {
        val band = KeyboardGeometry.bottomBandPx(
            navInsetPx = 120f, imeNavBarPresent = true, minBandPx = 54f, glyphClearancePx = 22f,
        )
        assertEquals(142f, band, 0.001f)
    }

    @Test fun bottom_band_ignores_a_negative_inset() {
        val band = KeyboardGeometry.bottomBandPx(
            navInsetPx = -30f, imeNavBarPresent = true, minBandPx = 54f, glyphClearancePx = 22f,
        )
        assertEquals(76f, band, 0.001f)
    }

    // --- No IME nav bar: reserve the inset and not one px more ---------------

    @Test fun bottom_band_is_the_bare_inset_when_no_ime_nav_bar_is_drawn() {
        // Three-button navigation: the system's own buttons sit in the inset, but
        // nothing is centred on its top edge, so the clearance would be dead
        // space at the bottom of every keyboard.
        val band = KeyboardGeometry.bottomBandPx(
            navInsetPx = 120f, imeNavBarPresent = false, minBandPx = 54f, glyphClearancePx = 22f,
        )
        assertEquals(120f, band, 0.001f)
    }

    @Test fun bottom_band_is_zero_when_there_is_no_bar_and_no_inset() {
        // A device with no navigation bar at all pays nothing.
        val band = KeyboardGeometry.bottomBandPx(
            navInsetPx = 0f, imeNavBarPresent = false, minBandPx = 54f, glyphClearancePx = 22f,
        )
        assertEquals(0f, band, 0.001f)
    }

    @Test fun bottom_band_does_not_apply_the_floor_when_no_bar_is_drawn() {
        // The floor exists only to cover a drawn-but-unreported IME nav bar; it
        // must never inflate a small honest inset.
        val band = KeyboardGeometry.bottomBandPx(
            navInsetPx = 12f, imeNavBarPresent = false, minBandPx = 54f, glyphClearancePx = 22f,
        )
        assertEquals(12f, band, 0.001f)
    }

    @Test fun bottom_band_is_what_the_total_height_reserves() {
        val band = KeyboardGeometry.bottomBandPx(
            navInsetPx = 54f, imeNavBarPresent = true, minBandPx = 54f, glyphClearancePx = 22f,
        )
        val h = KeyboardGeometry.totalHeightPx(
            stripReserved = true, rowPx = 52f, funcPx = 54f, insetPx = band, stripPx = 42f,
        )
        assertEquals(42f + 52f * 3 + 54f + 76f, h, 0.001f)
    }

    @Test fun strip_places_square_icons_left_and_right_with_three_middle_cells() {
        val s = KeyboardGeometry.stripSubRects(width = 300f, band = 42f, iconW = 42f)
        assertEquals(Rect4(0f, 0f, 42f, 42f), s.settings)      // left square
        assertEquals(Rect4(258f, 0f, 300f, 42f), s.voice)      // right square
        assertEquals(3, s.suggestions.size)
        // middle [42,258] split into three equal 72-wide cells, contiguous:
        assertEquals(Rect4(42f, 0f, 114f, 42f), s.suggestions[0])
        assertEquals(Rect4(114f, 0f, 186f, 42f), s.suggestions[1])
        assertEquals(Rect4(186f, 0f, 258f, 42f), s.suggestions[2])
        // no gaps/overlap at the icon boundaries:
        assertEquals(s.settings.right, s.suggestions.first().left, 0.001f)
        assertEquals(s.voice.left, s.suggestions.last().right, 0.001f)
    }

    @Test fun strip_clamps_icon_width_so_the_middle_never_collapses() {
        // iconW larger than a third of the width is clamped to width/3.
        val s = KeyboardGeometry.stripSubRects(width = 90f, band = 42f, iconW = 42f)
        assertEquals(30f, s.settings.right, 0.001f)            // clamped to 90/3
        assertEquals(60f, s.voice.left, 0.001f)
        assertEquals(3, s.suggestions.size)
        assertEquals(30f, s.suggestions.first().left, 0.001f)
        assertEquals(60f, s.suggestions.last().right, 0.001f)
    }

    @Test fun memo_key_is_equal_for_identical_inputs_and_differs_per_field() {
        val base = CellLayoutKey(width = 1080, height = 900, pageOrdinal = 0, keysVersion = 3)
        assertEquals(base, CellLayoutKey(1080, 900, 0, 3))
        // Any layout-affecting input change produces a different key:
        assertNotEquals(base, CellLayoutKey(1081, 900, 0, 3)) // width
        assertNotEquals(base, CellLayoutKey(1080, 901, 0, 3)) // height
        assertNotEquals(base, CellLayoutKey(1080, 900, 1, 3)) // page
        assertNotEquals(base, CellLayoutKey(1080, 900, 0, 4)) // keys version (language switch)
        assertNotEquals(base, CellLayoutKey(1080, 900, 0, 3, listOf("@", "."))) // affix keys
        assertEquals(
            CellLayoutKey(1080, 900, 0, 3, listOf("@", ".")),
            CellLayoutKey(1080, 900, 0, 3, listOf("@", ".")),
        ) // equal affixes still hit the cache
    }
}
