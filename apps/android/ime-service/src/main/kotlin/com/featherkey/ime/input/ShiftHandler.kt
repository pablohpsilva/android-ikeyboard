package com.featherkey.ime.input

/*
 * The shift seam of [FeatherKeyImeService]: the view reports a tap or a
 * committed letter, the core says what that does to the mode, and the view is
 * assigned the result.
 *
 * The two enums exist because `:keyboard-view` must never reach the native
 * bridge (it would put a native call on onTouchEvent/onMeasure), so the view
 * carries its own [ShiftMode] and the bridge its own [ShiftState]. This file is
 * the only place that knows both — the rule itself lives once, in
 * `featherkey-smart-typing`.
 */

import com.featherkey.ffi.ShiftState
import com.featherkey.ime.FeatherKeyImeService
import com.featherkey.keyboard.ShiftMode

private fun ShiftMode.toBridge(): ShiftState = when (this) {
    ShiftMode.OFF -> ShiftState.OFF
    ShiftMode.ONE_SHOT -> ShiftState.ONE_SHOT
    ShiftMode.LOCKED -> ShiftState.LOCKED
}

private fun ShiftState.toView(): ShiftMode = when (this) {
    ShiftState.OFF -> ShiftMode.OFF
    ShiftState.ONE_SHOT -> ShiftMode.ONE_SHOT
    ShiftState.LOCKED -> ShiftMode.LOCKED
}

/**
 * A shift tap [gapMs] after the previous one. Resolved through the core, so the
 * double-tap-to-lock rule is shared with iOS rather than re-derived per shell.
 *
 * A dead bridge leaves the mode unchanged. That is not a new failure mode: with
 * no core, [handleTouch] cannot decode a tap either, so no letter types at all —
 * the shift key's state would be moot. The keyboard degrades as one piece.
 */
internal fun FeatherKeyImeService.applyShiftTap(gapMs: Long) {
    val kb = keyboard ?: return
    ensureBridgeReady() // cold start: the first shift tap waits for the core
    val next = runCatching { bridge?.shiftOnTap(kb.shiftMode.toBridge(), gapMs) }.getOrNull()
    kb.armShift(next?.toView() ?: kb.shiftMode)
}

/** A letter was committed: spend a one-shot shift, hold a caps lock. */
internal fun FeatherKeyImeService.consumeShift() {
    val kb = keyboard ?: return
    val next = runCatching { bridge?.shiftAfterLetter(kb.shiftMode.toBridge()) }.getOrNull()
    kb.consumeShift(next?.toView() ?: kb.shiftMode)
}

/** Auto-capitalization re-evaluated the caret. Inert under caps lock. */
internal fun FeatherKeyImeService.armShift(wantsCaps: Boolean) {
    val kb = keyboard ?: return
    val next = runCatching { bridge?.shiftAfterAutoCaps(kb.shiftMode.toBridge(), wantsCaps) }.getOrNull()
    kb.armShift(next?.toView() ?: kb.shiftMode)
}
