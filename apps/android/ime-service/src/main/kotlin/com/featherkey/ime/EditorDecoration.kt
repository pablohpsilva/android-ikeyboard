package com.featherkey.ime

/*
 * The sole owner of the editor's decoration state — composing region and spans.
 *
 * Two features want to decorate the text at once: an inline prediction (gray
 * completion, W1) and a correction underline (W8). Both are implemented with
 * setComposingText and both would otherwise call it directly, so the last
 * writer would silently win. This class centralises the decision and states
 * the precedence explicitly, so the IME service has exactly one place that
 * touches the composing region.
 *
 * Pure: it decides *what* the decoration should be. Applying it to the live
 * InputConnection is the service's job, so this stays unit-testable off-device.
 */

/** What the editor should currently be showing beyond committed text. */
sealed interface Decoration {
    /** A gray completion [suffix] appended after the caret, accepted with Space. */
    data class Inline(val suffix: String) : Decoration

    /** [corrected] is shown underlined; [original] is what a revert restores. */
    data class Underline(val corrected: String, val original: String) : Decoration
}

class EditorDecoration {

    private var inlineWord: String? = null
    private var inlinePrefix: String = ""
    private var correction: Decoration.Underline? = null
    private var swipeSpanActive: Boolean = false

    /** Offer [word] as the completion of the typed [prefix]. */
    fun setInlinePrediction(word: String, prefix: String) {
        inlineWord = word
        inlinePrefix = prefix
    }

    /** Drop any pending inline prediction (the user typed on, or accepted it). */
    fun clearInlinePrediction() {
        inlineWord = null
        inlinePrefix = ""
    }

    /** Show [corrected] underlined, remembering [original] for a revert. */
    fun setCorrectionUnderline(original: String, corrected: String) {
        correction = Decoration.Underline(corrected = corrected, original = original)
    }

    /** Drop the correction underline (reverted, or the user moved on). */
    fun clearCorrection() {
        correction = null
    }

    /** Whether a swiped word currently occupies an atomic span. */
    fun setSwipeSpanActive(active: Boolean) {
        swipeSpanActive = active
    }

    /**
     * The decoration to apply right now, or null for none.
     *
     * Precedence, highest first:
     *  1. A live swipe span suppresses everything — the swiped word is already
     *     an atomic unit and a composing region over it breaks whole-word delete.
     *  2. A correction underline — it has already changed the user's text, so it
     *     must remain visible and revertible.
     *  3. An inline prediction — only an offer, so it yields to anything real.
     */
    fun resolve(): Decoration? {
        if (swipeSpanActive) return null
        correction?.let { return it }
        val word = inlineWord ?: return null
        if (!word.startsWith(inlinePrefix) || word.length == inlinePrefix.length) return null
        return Decoration.Inline(word.substring(inlinePrefix.length))
    }
}
