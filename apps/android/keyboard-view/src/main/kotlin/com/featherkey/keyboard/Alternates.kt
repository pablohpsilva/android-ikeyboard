package com.featherkey.keyboard

/**
 * Which long-press variants a key offers: the one the cell carries itself, or
 * failing that whatever the core's keymap holds for its character.
 *
 * Two sources rather than one because they answer different questions. The
 * keymap knows a *character's* variants and is shared by every page — arming a
 * long-press there arms it everywhere that character appears, which is why
 * `featherkey-keymap` deliberately excludes '.', '?' and '!'. A cell-carried
 * alternate is a property of *this key on this page*, so the dialpad's separator
 * can offer its counterpart without slowing the '.' on the symbol pages.
 *
 * Pure, so it unit-tests off-device.
 */
object Alternates {
    fun of(alt: String, fromKeymap: List<String>): List<String> =
        if (alt.isNotEmpty()) listOf(alt) else fromKeymap
}
