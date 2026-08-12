package com.featherkey.keyboard

/*
 * The emoji-page category shape (BR-44). The bundled catalog itself lives in
 * the Rust core (`featherkey-emoji`); this view module only renders it, via
 * KeyboardView.emojiCategories, set by the IME from the core.
 */

/** One category on the emoji page: a tab glyph plus its emoji, in display order. */
data class EmojiCategory(val tabGlyph: String, val emojis: List<String>)
