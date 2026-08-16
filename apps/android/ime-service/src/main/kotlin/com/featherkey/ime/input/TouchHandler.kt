package com.featherkey.ime.input

/*
 * The tap seam of [FeatherKeyImeService]: turning a touch into a committed
 * letter — key rendering, decode, the fat-finger word-continuation rescue, the
 * long-press accent pick, and the per-user tap-offset learning.
 *
 * Extracted verbatim from FeatherKeyImeService as `internal` extensions on the
 * service, so the service keeps ownership of the state these read and write.
 */

import android.graphics.PointF
import com.featherkey.ime.FeatherKeyImeService
import com.featherkey.ime.FeatherKeyImeService.Companion.AMBIGUOUS_TAP_RATIO
import com.featherkey.ime.TapDisambiguator
import com.featherkey.keyboard.RenderKey
import com.featherkey.keyboard.ShiftMode
import com.featherkey.keyboard.keyCap

internal fun FeatherKeyImeService.renderKeys(): List<RenderKey> =
    runCatching {
        bridge?.layoutKeys()?.map { RenderKey(it.label, it.x, it.y, it.width, it.height) } ?: emptyList()
    }.getOrDefault(emptyList())
        .also { keys ->
            keyCenters = keys.filter { it.label.length == 1 }
                .associate { it.label.first().lowercaseChar() to PointF(it.x + it.width / 2f, it.y + it.height / 2f) }
        }

/** A letter touch, already mapped to the Rust layout's logical space. */
internal fun FeatherKeyImeService.handleTouch(x: Float, y: Float) {
    val ic = currentInputConnection ?: return
    // A tap after a swiped (already-spaced) word starts a NEW word rather than
    // extending the finished one; release the swiped word before appending.
    if (swipedWordIsSpaced()) pending.clear()
    atomicSpan = 0 // typing edits the word char-by-char, so backspace is char-wise
    ensureBridgeReady() // cold start: the first tap waits for the core to open
    val result = runCatching { bridge?.decode(x, y) }.getOrNull() ?: return
    val decoded = chooseKey(result) ?: return
    observeTap(decoded, x, y)
    val kb = keyboard
    // keyCap, not a local upper-case: the board draws its letters through the
    // same call, so what the key shows is what this commits (BR-76).
    val ch = (kb?.shiftMode ?: ShiftMode.OFF).keyCap(decoded)
    // A typed character is an intervening event: it clears the autocorrect
    // revert lookback so a later backspace isn't misread as undoing a correction
    // that happened words ago (CorrectionDetector's one-slot contract).
    clearCorrectionLookback()
    pending.append(ch)
    ic.commitText(ch, 1)
    consumeShift() // spends a one-shot shift; caps lock holds
    updateSuggestions()
}

/**
 * Pick which key a touch meant. Starts from the decoder's geometric best (the
 * per-user tap model already folded in), but when a word is in progress and
 * that best would kill the word — no dictionary word continues "prefix+best" —
 * it looks at the decoder's other near-confidence candidates and, if one keeps
 * a real word alive, prefers it. This is the lightweight fat-finger / low-vision
 * rescue: a tap landing between two keys resolves to the letter that spells a
 * word, not the fractionally-closer one that spells nothing. Purely additive —
 * with no pending word, an unambiguous tap, or no live alternative, it returns
 * the geometric best unchanged.
 */
internal fun FeatherKeyImeService.chooseKey(result: com.featherkey.ffi.generated.FfiDecode): String? {
    val best = result.best ?: result.candidates.firstOrNull()?.key ?: return null
    return TapDisambiguator.choose(
        best = best,
        candidates = result.candidates.map { it.key to it.confidence },
        prefix = pending.toString(),
        ratio = AMBIGUOUS_TAP_RATIO,
        isLivePrefix = vocab::hasWordPrefix,
    )
}

/**
 * A long-press accent (or its base letter) chosen from the popup. Unlike a
 * normal tap this is an explicit pick, so it skips decode and tap-learning:
 * it is appended to the pending word exactly (upper-cased when shifted) and
 * committed, so it participates in the current word, autocorrect and learning
 * just like a decoded letter would.
 */
internal fun FeatherKeyImeService.handleAccent(ch: String) {
    val ic = currentInputConnection ?: return
    atomicSpan = 0 // an explicit letter pick edits the word char-by-char
    val kb = keyboard
    // Same rule as the popup that offered it — drawAccentPopup draws each
    // variant through keyCap, so `É` in the popup commits `É` (BR-76).
    val out = (kb?.shiftMode ?: ShiftMode.OFF).keyCap(ch)
    // An explicit letter pick is an intervening event, like a decoded tap: it
    // clears the autocorrect revert lookback (CorrectionDetector's contract).
    clearCorrectionLookback()
    pending.append(out)
    ic.commitText(out, 1)
    consumeShift() // spends a one-shot shift; caps lock holds
    updateSuggestions()
}

/**
 * Teach the core's adaptive tap model where this user actually landed
 * relative to the key the decoder chose: the running-mean offset lets future
 * decodes correct for a systematic finger bias (BR-7). Same gates as
 * [learnWord] — consent (BR-22) and field sensitivity (E-2/BR-26) — so
 * password/secure fields never feed the model. The core update is O(1) and
 * allocation-free (BR-46), so it is safe on the input path.
 */
internal fun FeatherKeyImeService.observeTap(decoded: String, x: Float, y: Float) {
    if (field.isSensitive() || !learningEnabled) return
    val ch = decoded.firstOrNull()?.lowercaseChar() ?: return
    val center = keyCenters[ch] ?: return
    runCatching { bridge?.observeTap(ch.toString(), x - center.x, y - center.y, field) }
}
