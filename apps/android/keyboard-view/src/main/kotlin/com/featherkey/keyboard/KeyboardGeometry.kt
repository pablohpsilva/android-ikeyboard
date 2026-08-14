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
     * all. There the band is **zero**, because the framework already reserves
     * the navigation bar *outside* the input view: it grows the IME window by
     * the inset so the view keeps the height it asked for above the bar.
     *
     * Measured on a Galaxy A16 (Android 15, density 450, three-button nav): the
     * view asked for 758px of which 135px was a band of its own, and
     * `dumpsys window` reported the window as 893px — exactly 758 + 135, with
     * the `navigationBars` inset source at `[0,2205][1080,2340]`. Content ended
     * at y=2070 and the buttons began at y=2205: one whole nav bar of empty
     * keyboard background, because the inset was counted twice.
     *
     * So do not reserve it here. [imeNavBarPresent] gates the difference: the
     * caller detects, this decides.
     *
     * **The two branches are not symmetric, and that asymmetry is measured, not
     * assumed.** After the three-button fix above it was suspected that the
     * gesture branch double-counted the inset the same way. It does not —
     * confirmed twice, on an emulator and then on the real device:
     *
     * * API 35 emulator (Android 15, density 2.625, gesture nav): requested
     *   **749px**, IME window `[0,1651][1080,2400]` = **also 749px, not grown**;
     *   `navigationBars` source `[0,2337][1080,2400]`.
     * * Pixel 8 Pro (Android 17, density 2.25, gesture nav, `mInputShown=true`):
     *   requested **769px**, IME window `[0,1475][1008,2244]` = **also 769px,
     *   not grown**; `navigationBars` source `[0,2190][1008,2244]`. On screen the
     *   bottom row ends at y≈2128 and the system's chevron, IME-switcher globe
     *   and gesture pill render at y≈2190..2218 — inside the reserved band,
     *   clear of the keys.
     *
     * The window therefore spans straight through the navigation-bar region, and
     * the system draws its own IME chrome inside it.
     *
     * The framework grows the IME window only when it draws **no** IME
     * navigation bar into it. When it does draw one, the keyboard must reserve
     * the room itself — which is exactly what these two branches do.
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
        if (!imeNavBarPresent) 0f
        else maxOf(navInsetPx, minBandPx, 0f) + glyphClearancePx

    /**
     * How much to scale the board's vertical bands so a key keeps the same shape
     * — and, because dp is not physically constant, very nearly the same
     * physical size — on every device.
     *
     * Key WIDTH is already a fraction of the screen (`CellLayout`'s `baseKeyW`),
     * so it needs no correction. Key HEIGHT is absolute dp, so on a wider dp
     * canvas the same key grows sideways and not downwards and the board
     * flattens. Measured on two 6.7" phones: a Galaxy A16 (384x832dp, declared
     * density 450 for a ~393ppi panel) renders a 46dp key at 0.329"; a Pixel 8
     * Pro (448x997dp, density 360 for ~367ppi) renders the same 46dp key at
     * 0.282" — 14.4% shorter, on the same size of glass.
     *
     * [shortestSideDp], not the width: `screenWidthDp` swaps with the height on
     * rotation, which would make the board 2.2x taller in landscape. The
     * shortest side is the device's "phone width" in both orientations, so the
     * scale is orientation-stable.
     *
     * [REFERENCE_SHORT_SIDE_DP] is the A16 — the device whose rendering was
     * confirmed correct in use — so it scales by exactly 1.0 and its appearance
     * is unchanged by this rule.
     *
     * Clamped at both ends: below [MIN_METRIC_SCALE] a small phone gets unusably
     * short rows, above [MAX_METRIC_SCALE] a tablet gets a comically tall board,
     * and the floor also absorbs the 0dp some emulators report mid-rotation.
     */
    fun metricScale(shortestSideDp: Float): Float =
        (shortestSideDp / REFERENCE_SHORT_SIDE_DP).coerceIn(MIN_METRIC_SCALE, MAX_METRIC_SCALE)

    /** The Galaxy A16's shortest side, in dp: the sizing reference ([metricScale]). */
    const val REFERENCE_SHORT_SIDE_DP = 384f
    const val MIN_METRIC_SCALE = 0.85f
    const val MAX_METRIC_SCALE = 1.30f

    /**
     * A dialpad row's height, from the letter page's [rowPx].
     *
     * The dialpad is three keys across a full-width grid, so at the shared row
     * height each key is about 2.65x wider than tall — a letterbox that both
     * wastes the width and leaves its E.161 letters nowhere to sit. Measured on
     * the reference device: 122dp wide by 46dp tall.
     *
     * Derived from [rowPx] rather than being its own dp constant, so the
     * keyboard-height setting and [metricScale] both still apply to it.
     */
    fun dialRowPx(rowPx: Float): Float = rowPx * DIAL_ROW_FACTOR

    /** How much taller a dialpad row is than a letter row (see [dialRowPx]). */
    const val DIAL_ROW_FACTOR = 1.25f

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
    /** The dialpad rows' version counter. An input to `buildCells`, so it has to
     *  be part of the identity: without it, changing primary language while a
     *  numeric field is open would redraw the cached cells and silently keep
     *  showing the old separator. A counter rather than the rows themselves —
     *  cheap to compare, and it cannot be got wrong field-by-field. */
    val dialRowsVersion: Int = 0,
)
