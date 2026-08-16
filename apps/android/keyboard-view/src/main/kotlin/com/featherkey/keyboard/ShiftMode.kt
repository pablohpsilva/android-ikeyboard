package com.featherkey.keyboard

/** What the shift key is currently asking for. */
enum class ShiftMode {
    /** Letters commit as typed. */
    OFF,

    /** One-shot: the next letter is upper-cased, then shift clears. Set by a
     *  single shift tap and by auto-capitalization at a sentence start. */
    ONE_SHOT,

    /** Caps lock: every letter is upper-cased until shift is tapped again. */
    LOCKED,
}

/*
 * The transitions between these modes — a tap, a committed letter, an auto-caps
 * re-evaluation — used to live beside this enum as `object ShiftKey`. They now
 * live in `featherkey-smart-typing` so iOS gets the same double-tap-to-lock rule
 * instead of re-deriving it. Only the type stays here, because the view stores
 * it to draw the key and this module must never reach the native bridge.
 */

/**
 * The glyph a key shows under this mode — which is, by construction, the glyph
 * it will commit (BR-76).
 *
 * This is presentation, not a typing decision: the *mode* is decided by the
 * shared core (`featherkey-smart-typing`'s state machine, reached through the
 * bridge), and all this does is render it. It lives here rather than in the core
 * for the reason stated above — `:keyboard-view` must never reach the native
 * bridge, and the board re-lays out on every frame, so a per-glyph per-frame FFI
 * hop would be the cost of moving it. When casing stops being locale-independent
 * (see `KeyCapTest.casing does not follow the device locale`) that trade changes
 * and the rule belongs in the core with the active language in hand.
 *
 * The one thing that must not happen again is *two* copies of it. The board drew
 * `label.uppercase()` unconditionally while the commit path upper-cased only
 * when shifted, so the keys said `A` and typed `a`. Both call sites now call
 * this; `check_one_key_cap_rule` in core/tools/fitness/check.py fails the build
 * if a third grows.
 *
 * Caseless characters (digits, punctuation, symbols) are returned unchanged,
 * which is what makes it safe to apply on the number and symbol pages too.
 */
fun ShiftMode.keyCap(text: String): String =
    if (this == ShiftMode.OFF) text else text.uppercase()
