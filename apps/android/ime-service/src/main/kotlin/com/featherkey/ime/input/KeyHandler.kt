package com.featherkey.ime.input

/*
 * The non-letter key seam of [FeatherKeyImeService]: the function keys (space,
 * backspace, enter, globe, mic), verbatim symbol/number keys, and the emoji
 * page's commit + catalog refresh.
 *
 * Extracted verbatim from FeatherKeyImeService as `internal` extensions on the
 * service, so the service keeps ownership of the state these read and write.
 */

import com.featherkey.ime.EnterKey
import com.featherkey.ime.FeatherKeyImeService
import com.featherkey.keyboard.EmojiCategory
import com.featherkey.keyboard.FunctionKey
import com.featherkey.keyboard.KeyboardView

internal fun FeatherKeyImeService.handleFunction(fk: FunctionKey) {
    val ic = currentInputConnection ?: return
    when (fk) {
        FunctionKey.SPACE -> boundary(ic)
        FunctionKey.BACKSPACE -> { backspace(ic); updateSuggestions(); applyAutoCaps() }
        FunctionKey.ENTER -> {
            flushWord(ic)
            // A multi-line field (Notes, message bodies) always wants a real
            // newline; a single-line field with a requested action (Search/
            // Send/Next/…) wants that action. Otherwise fall back to a newline
            // so Enter is never a dead key (the bug: sendDefaultEditorAction did
            // nothing for multi-line / no-action fields).
            // A real requested action (Search/Send/Go/Next/Done) fires that
            // action; a multi-line or no-action field (note bodies) gets a
            // literal newline — so Enter is never a dead key (the bug:
            // sendDefaultEditorAction did nothing for a no-action field).
            if (EnterKey.insertsNewline(editorInputType, editorImeOptions)) ic.commitText("\n", 1)
            else ic.performEditorAction(editorAction)
            keyboard?.suggestions = emptyList()
            applyAutoCaps()
        }
        FunctionKey.GLOBE -> openKeyboardPreferences()
        FunctionKey.MIC -> startVoiceInput()
    }
}

/** A number/symbol key: commit verbatim; it ends the current learnable word. */
internal fun FeatherKeyImeService.handleChar(ch: String) {
    val ic = currentInputConnection ?: return
    // "word ," → "word,": a sentence/clause mark typed right after a space
    // pulls tight against the word, dropping the (any) preceding space.
    if (runCatching { bridge?.collapsesPrecedingSpace(ch) }.getOrNull() == true &&
        ic.getTextBeforeCursor(1, 0)?.lastOrNull() == ' '
    ) {
        ic.deleteSurroundingText(1, 0)
    }
    ic.commitText(ch, 1)
    pending.clear()
    atomicSpan = 0
    // A symbol/number clears the revert lookback and, never checking the
    // withheld note itself, also bounds its reach.
    clearCorrectionLookback(boundWithheld = true)
    keyboard?.suggestions = emptyList()
}

/**
 * An emoji tapped on the emoji page: commit it verbatim and record it as
 * recent. Emoji never go through the decoder or the tap-learning path — they
 * are picked, not typed — so this just ends the current word's tracking like
 * any non-letter and drops the preceding-word context. Committing text is
 * always allowed; only *learning* is gated, and we learn nothing here.
 */
internal fun FeatherKeyImeService.handleEmoji(emoji: String) {
    val ic = currentInputConnection ?: return
    ic.commitText(emoji, 1)
    pending.clear()
    atomicSpan = 0
    lastWord = null
    // An emoji clears the revert lookback and, never checking the withheld
    // note itself, also bounds its reach.
    clearCorrectionLookback(boundWithheld = true)
    keyboard?.suggestions = emptyList()
    runCatching { bridge?.recordEmojiUse(emoji) }; bridge?.let { keyboard?.recents = runCatching { it.emojiRecents() }.getOrNull().orEmpty() }
}

/** Push the bridge's emoji catalog + recents into [view] (BR-44); called once at bridge-ready/view-create — not per tap, which would re-marshal the whole ~690-entry catalog for no reason (see [handleEmoji], which refreshes only recents). */
internal fun FeatherKeyImeService.refreshEmojiState(view: KeyboardView?) = bridge?.let { b ->
    view?.emojiCategories = runCatching { b.emojiCategories() }.getOrNull().orEmpty().map { EmojiCategory(it.tabGlyph, it.emojis) }
    view?.recents = runCatching { b.emojiRecents() }.getOrNull().orEmpty()
}
