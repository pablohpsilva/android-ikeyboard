package com.featherkey.keyboard

/**
 * Pure keyboard geometry — no Android types, so it is unit-testable off-device.
 * The strip band is reserved on strip-bearing pages regardless of whether any
 * suggestions are currently shown, so the reported IME height never changes on
 * suggestion open/close (the host app stops shifting).
 */
object KeyboardGeometry {
    /** Total keyboard height in px: content rows + function row + system inset,
     *  plus a reserved suggestion band ([stripPx]) when [stripReserved].
     *  Deliberately has no `suggestions` parameter — the height cannot depend on
     *  strip contents. */
    fun totalHeightPx(
        stripReserved: Boolean,
        rowPx: Float,
        funcPx: Float,
        insetPx: Float,
        stripPx: Float,
        contentRows: Int = 3,
    ): Float = (if (stripReserved) stripPx else 0f) + rowPx * contentRows + funcPx + insetPx

    /**
     * The empty band to reserve below the function row, in px.
     *
     * The system paints its own IME navigation bar — hide-keyboard chevron,
     * gesture pill, IME switcher — *inside* our window, and it centres those
     * glyphs on the TOP EDGE of the navigation-bar inset rather than within it.
     * Half of every glyph therefore lands above the inset, on our bottom row.
     * Measured on a Pixel 8 Pro (Android 17, gesture nav, density 2.25): window
     * `[0,1623]..[1008,2244]`, `navigationBars().bottom` = 54px, and the switcher
     * glyph spans y 2172..2208 about the 2190 boundary — 18 of its 37px drawn
     * over the enter key. Reserving [navInsetPx] verbatim is always one
     * glyph-radius short, which is why [glyphClearancePx] is added on top.
     *
     * None of that applies when the system draws no IME navigation bar into our
     * window — three-button navigation, or a device with no navigation bar at
     * all. There [navInsetPx] alone is exactly right, and adding clearance would
     * be dead space at the bottom of every keyboard. So [imeNavBarPresent]
     * gates it: the caller detects, this decides.
     *
     * [minBandPx] is the floor for the case that motivated all of this — devices
     * that draw the IME nav bar while reporting an IME *no* inset for it, where
     * the reported value reserves nothing and the whole bar lands on `123`,
     * emoji, space and enter.
     *
     * A negative inset is treated as zero.
     */
    fun bottomBandPx(
        navInsetPx: Float,
        imeNavBarPresent: Boolean,
        minBandPx: Float,
        glyphClearancePx: Float,
    ): Float =
        if (!imeNavBarPresent) navInsetPx.coerceAtLeast(0f)
        else maxOf(navInsetPx, minBandPx, 0f) + glyphClearancePx

    /** The y-offset where the key grid starts: below a reserved strip band, else 0. */
    fun contentTopPx(stripReserved: Boolean, stripPx: Float): Float =
        if (stripReserved) stripPx else 0f

    /** Sub-rects of the strip band `[0,width] x [0,band]`: a square settings icon
     *  (left), a square voice icon (right), and three equal suggestion cells
     *  filling the middle. [iconW] is clamped to `[0, width/3]` so the middle
     *  never collapses on very narrow screens. */
    fun stripSubRects(width: Float, band: Float, iconW: Float): StripRects {
        val ic = iconW.coerceIn(0f, width / 3f)
        val settings = Rect4(0f, 0f, ic, band)
        val voice = Rect4(width - ic, 0f, width, band)
        val cw = (width - 2f * ic) / 3f
        val suggestions = (0..2).map { i -> Rect4(ic + i * cw, 0f, ic + (i + 1) * cw, band) }
        return StripRects(settings, suggestions, voice)
    }
}

/** A rectangle as plain floats — Android-type-free, so it unit-tests off-device. */
data class Rect4(val left: Float, val top: Float, val right: Float, val bottom: Float)

/** Layout of the suggestion strip band: a square settings icon pinned left, a
 *  square voice icon pinned right, and three equal suggestion cells between. */
data class StripRects(val settings: Rect4, val suggestions: List<Rect4>, val voice: Rect4)

/**
 * Identity of a computed key-cell layout. `buildCells` output depends on exactly
 * these inputs; a repeated draw with an equal key can reuse the cached cells.
 * Excludes `shifted` (applied at draw time) and `suggestions` (strip band is
 * always reserved), which do not change cell geometry.
 */
data class CellLayoutKey(
    val width: Int,
    val height: Int,
    val pageOrdinal: Int,
    val keysVersion: Int,
    val affixKeys: List<String> = emptyList(),
)
