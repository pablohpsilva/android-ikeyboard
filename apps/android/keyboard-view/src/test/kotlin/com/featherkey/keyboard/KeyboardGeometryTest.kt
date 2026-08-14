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

    @Test fun no_band_is_reserved_when_no_ime_nav_bar_is_drawn() {
        // Measured on a Galaxy A16 (3-button nav, density 450): the view asked
        // for 758px INCLUDING a 135px band of its own, and the framework made
        // the WINDOW 893px = 758 + 135. The framework already reserves the
        // navigation bar outside our view, so reserving it again put exactly one
        // nav bar of dead space between the bottom row and the buttons.
        //
        // Reserve nothing here. The inset is the framework's to hold, not ours.
        val band = KeyboardGeometry.bottomBandPx(
            navInsetPx = 135f, imeNavBarPresent = false, minBandPx = 54f, glyphClearancePx = 22f,
        )
        assertEquals(0f, band, 0.001f)
    }

    @Test fun bottom_band_is_zero_when_there_is_no_bar_and_no_inset() {
        // A device with no navigation bar at all pays nothing.
        val band = KeyboardGeometry.bottomBandPx(
            navInsetPx = 0f, imeNavBarPresent = false, minBandPx = 54f, glyphClearancePx = 22f,
        )
        assertEquals(0f, band, 0.001f)
    }

    @Test fun neither_the_floor_nor_the_inset_is_applied_when_no_bar_is_drawn() {
        // The floor exists only to cover a drawn-but-unreported IME nav bar, and
        // the inset belongs to the framework. Neither may reach the band here,
        // whatever the reported inset happens to be.
        val band = KeyboardGeometry.bottomBandPx(
            navInsetPx = 12f, imeNavBarPresent = false, minBandPx = 54f, glyphClearancePx = 22f,
        )
        assertEquals(0f, band, 0.001f)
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

    // --- metricScale (BR-73) -------------------------------------------------

    @Test fun the_reference_device_scales_by_exactly_one() {
        // 384dp is the Galaxy A16, the device confirmed correct in use. Exact
        // equality: any drift here silently resizes the control device.
        assertEquals(1f, KeyboardGeometry.metricScale(384f), 0f)
    }

    @Test fun a_wider_canvas_scales_the_bands_up() {
        // Pixel 8 Pro: 448dp shortest side -> 448/384.
        assertEquals(1.1666f, KeyboardGeometry.metricScale(448f), 0.0005f)
    }

    @Test fun a_narrower_canvas_scales_the_bands_down() {
        assertEquals(0.9375f, KeyboardGeometry.metricScale(360f), 0.0005f)
    }

    @Test fun the_scale_is_clamped_at_both_ends() {
        assertEquals(0.85f, KeyboardGeometry.metricScale(200f), 0f)
        assertEquals(1.30f, KeyboardGeometry.metricScale(1200f), 0f)
    }

    @Test fun a_degenerate_configuration_cannot_collapse_the_board() {
        // Some emulators report 0dp mid-rotation; the clamp must floor it.
        assertEquals(0.85f, KeyboardGeometry.metricScale(0f), 0f)
        assertEquals(0.85f, KeyboardGeometry.metricScale(-50f), 0f)
    }

    @Test fun key_aspect_matches_across_devices_within_two_percent() {
        // The BR-73 requirement itself, expressed as geometry rather than pixels.
        // The margin/gap constants restate CellLayout.newGrid's: they are
        // KeyboardView members needing a Context, so they cannot be imported here.
        fun aspect(shortSideDp: Float): Float {
            val keyW = (shortSideDp - 4f * 2 - 5f * 9) / 10f          // baseKeyW
            val keyH = 52f * KeyboardGeometry.metricScale(shortSideDp) - 6f // rowHeight - rowGap
            return keyH / keyW
        }
        val a16 = aspect(384f)
        val pixel = aspect(448f)
        // Tolerance, not equality: rowGap is deliberately unscaled, so a shorter
        // row gives the gap a marginally larger share (design 4.1).
        assertEquals(a16, pixel, a16 * 0.02f)
    }

    @Test fun the_dialpad_is_taller_than_the_letter_page() {
        // Four rows of a taller band, no function row. On the A16 reference:
        // 42 + 4*65 + 17.5 = 319.5dp against the letter page's 269.5dp.
        val strip = 42f
        val dialRow = KeyboardGeometry.dialRowPx(52f)
        val band = 17.5f
        val dial = KeyboardGeometry.totalHeightPx(
            stripReserved = true, rowPx = dialRow, funcPx = 0f,
            insetPx = band, stripPx = strip, contentRows = 4,
        )
        val letters = KeyboardGeometry.totalHeightPx(
            stripReserved = true, rowPx = 52f, funcPx = 54f,
            insetPx = band, stripPx = strip, contentRows = 3,
        )
        assertEquals(319.5f, dial, 0.01f)
        assertEquals(269.5f, letters, 0.01f)
        assertTrue(dial > letters)
    }

    @Test fun a_dialpad_row_is_taller_than_a_letter_row() {
        // Three keys across a full-width grid make a dialpad key far wider than
        // tall at the shared row height; this is the correction.
        assertTrue(KeyboardGeometry.dialRowPx(52f) > 52f)
        assertEquals(65f, KeyboardGeometry.dialRowPx(52f), 0.01f)
        // It scales with whatever row height it is given, so the keyboard-height
        // setting and metricScale both still apply.
        assertEquals(2f * KeyboardGeometry.dialRowPx(52f), KeyboardGeometry.dialRowPx(104f), 0.01f)
    }

    @Test fun the_bottom_band_is_independent_of_metric_scale() {
        // Scaling the nav-glyph band would re-open the 2026-08-13 overlap bug,
        // so bottomBandPx must take no scale argument at all.
        assertEquals(108f, KeyboardGeometry.bottomBandPx(54f, true, 54f, 54f), 0f)
    }
}
