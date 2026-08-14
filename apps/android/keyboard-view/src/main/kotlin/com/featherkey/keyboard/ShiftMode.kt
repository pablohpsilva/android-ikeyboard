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
