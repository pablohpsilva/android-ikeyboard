package com.featherkey.keyboard.render

/*
 * The keyboard's colour scheme, resolved per draw from the system light/dark
 * mode. Moved out of KeyboardView unchanged (SEDD §5.1).
 */

import android.graphics.Color

internal class Palette(
    val bg: Int, val key: Int, val shadow: Int, val pressed: Int,
    val label: Int, val icon: Int, val iconMuted: Int, val accent: Int,
    val suggestion: Int, val divider: Int, val hint: Int, val border: Int,
) {
    companion object {
        val LIGHT = Palette(
            bg = Color.parseColor("#D1D5DB"), key = Color.parseColor("#FFFFFF"),
            shadow = Color.parseColor("#8D9099"), pressed = Color.parseColor("#E6E8EC"),
            label = Color.parseColor("#111114"), icon = Color.parseColor("#1A1A1D"),
            iconMuted = Color.parseColor("#8A8D93"), accent = Color.parseColor("#1177FF"),
            suggestion = Color.parseColor("#1A1A1D"), divider = Color.parseColor("#AEB2B9"),
            hint = Color.parseColor("#9A9DA3"), border = Color.parseColor("#B7BBC2"),
        )
        val DARK = Palette(
            bg = Color.parseColor("#2B2B2E"), key = Color.parseColor("#6C6C70"),
            shadow = Color.parseColor("#141416"), pressed = Color.parseColor("#8A8A8E"),
            label = Color.parseColor("#FFFFFF"), icon = Color.parseColor("#F2F2F5"),
            iconMuted = Color.parseColor("#9A9A9E"), accent = Color.parseColor("#3B9BFF"),
            suggestion = Color.parseColor("#EDEDEF"), divider = Color.parseColor("#4A4A4E"),
            hint = Color.parseColor("#B8B8BC"), border = Color.parseColor("#54545A"),
        )
    }
}
