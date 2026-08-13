package com.featherkey.keyboard.render

/*
 * Everything about the system bars that sit under the keyboard: reading the
 * navigation-bar inset, deciding whether the OS draws its IME navigation bar
 * inside our window, and turning the two into the band held clear below the
 * bottom row.
 *
 * Extensions on KeyboardView rather than members of it, for the same reason
 * CellLayout and TouchDispatch are: the view owns the state (`bottomInset`,
 * `imeNavBarPresent`), this owns the rule that reads it.
 */

import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import com.featherkey.keyboard.KeyboardGeometry
import com.featherkey.keyboard.KeyboardView

/**
 * Floor for the reserved band, in dp — the height of the system's IME nav bar
 * when it paints one. Measured, not chosen: a Pixel 8 Pro in gesture navigation
 * reports `navigationBars().bottom` = 54px at density 2.25, i.e. exactly 24dp.
 * It is a floor rather than the value because some devices report an IME no
 * inset and draw that bar anyway.
 */
internal const val MIN_IME_NAV_BAND_DP = 24f

/**
 * Extra clearance above the band, in dp.
 *
 * 8dp is the geometric minimum: the system centres its IME nav glyphs on the
 * band's top edge, and the switcher measured 37px tall on a Pixel 8 Pro, so
 * 18px — 8dp — overhangs onto the bottom row. Merely not overlapping still
 * reads as cramped, though, and leaves nothing for devices whose glyphs are
 * larger than the ones measured here.
 *
 * 24dp is therefore a comfort margin judged on-device, not a measurement. It is
 * only ever paid when the IME service says the bar is actually there.
 */
internal const val IME_NAV_GLYPH_CLEARANCE_DP = 24f

/**
 * The empty band held below the bottom row so the OS IME nav buttons never
 * paint over a key. See [KeyboardGeometry.bottomBandPx] for the geometry.
 */
internal val KeyboardView.bottomBand: Float get() = KeyboardGeometry.bottomBandPx(
    navInsetPx = bottomInset.toFloat(),
    imeNavBarPresent = imeNavBarPresent,
    minBandPx = dp(MIN_IME_NAV_BAND_DP),
    glyphClearancePx = dp(IME_NAV_GLYPH_CLEARANCE_DP),
)

/**
 * Take the navigation-bar inset from the root window.
 *
 * The apply-insets listener only fires when the window dispatches insets, which
 * on some devices never happens for an IME window; this seeds the value so a
 * keyboard that is shown once and never resized still holds the band.
 *
 * Deliberately assigns without calling [KeyboardView.requestLayout]: attachment
 * is always followed by a measure pass, which reads the field, and a layout
 * request from a lifecycle callback is what broke the IME show handshake twice
 * over (see the note at the top of `KeyboardView.onMeasure`).
 */
internal fun KeyboardView.seedNavInsetFromRoot() {
    ViewCompat.getRootWindowInsets(this)
        ?.getInsets(WindowInsetsCompat.Type.navigationBars())
        ?.bottom
        ?.let { bottomInset = it }
}
