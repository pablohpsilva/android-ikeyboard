package com.featherkey.keyboard

/**
 * One dialpad key: the digit/char it types, its E.161 telephone letters or
 * sub-label ("" when it has none), and its long-press alternate ("" = none).
 *
 * [alt] is carried as data rather than looked up in the core's keymap on
 * purpose. Arming a long-press defers a key's commit from finger-down to
 * release, and `featherkey-keymap` deliberately excludes '.', '?' and '!' for
 * exactly that reason — a key people only ever tap should not pay for a popup
 * nobody opens. Keeping the alternate here confines that cost to the dialpad's
 * separator and '0', and leaves '.' on the symbol pages firing on contact.
 */
data class DialKey(val label: String, val sub: String, val alt: String = "")

/*
 * The rows themselves — which digit carries which E.161 letters, and which
 * character the separator key shows — now come from
 * `featherkey-layout-engine::dialpad_rows`, pushed in by the IME via
 * `KeyboardView.setDialpadRows`. Only the type stays here, because the view
 * lays it out and this module must never reach the native bridge. The built-in
 * fallback used before the core answers is `render/CellLayout.FALLBACK_DIALPAD`,
 * beside the equivalent `FALLBACK_QWERTY`.
 */
