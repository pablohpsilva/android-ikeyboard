package com.featherkey.ime.input

/*
 * The learning seam of [FeatherKeyImeService]: what the core is allowed to be
 * told about what was typed, and the autocorrect-outcome signals derived from
 * the editing events. Every entry point here is gated on consent (BR-22) and
 * field sensitivity (E-2/BR-26).
 *
 * Extracted verbatim from FeatherKeyImeService as `internal` extensions on the
 * service, so the service keeps ownership of the state these read and write.
 */

import com.featherkey.ffi.AutocorrectOutcome
import com.featherkey.ime.CorrectionDetector
import com.featherkey.ime.FeatherKeyImeService
import com.featherkey.ime.Outcome

/**
 * Learn a committed word into the core (frequency + next-word context +
 * autocorrect protection) — gated by consent (BR-22) and field sensitivity
 * (E-2/BR-26), so password/secure fields are never learned.
 */
internal fun FeatherKeyImeService.learnWord(word: String) {
    if (word.isEmpty() || field.isSensitive() || !learningEnabled) return
    // The core owns frequency + next-word (bigram) learning: pass the preceding
    // committed word so it records the transition. `preceding` must be read
    // BEFORE lastWord is advanced below.
    val preceding = lastWord ?: ""
    runCatching { bridge?.learnWord(preceding, word, field) }
    val w = word.lowercase()
    // Fold the committing word's recogniser languages into core momentum. The
    // device dictionary is only consulted when the field is not sensitive
    // (E-2/BR-26); this whole method is already gated on consent + sensitivity.
    val recognizers = (vocab.languagesOf(w) +
        (if (!field.isSensitive()) deviceDict.knownLanguages(w) else emptySet())).toList()
    runCatching { bridge?.observeLanguage(recognizers) }
    lastWord = w
}

/** True when learning may be recorded: consent is on and the field is not
 *  sensitive (E-2/BR-26). Gates the correction observations, mirroring
 *  [learnWord]; the core also gates internally, so this only avoids needless FFI. */
internal fun FeatherKeyImeService.observeGate(): Boolean = learningEnabled && !field.isSensitive()

/** Clear the autocorrect revert lookback (the service's per-intervening-edit
 *  hook, [CorrectionDetector.reset]). When the cleared slot means a correction
 *  survived to this edit without being reverted, feed the core a KEPT training
 *  signal (gated like all learning).
 *
 *  [boundWithheld] additionally bounds the withheld-reach counterfactual
 *  ([CorrectionDetector.expireWithheld]) for event kinds that never call
 *  [CorrectionDetector.onManualWord] — a swipe, a symbol/emoji, a whole-word
 *  delete-retype, or a newline — so a withheld note can't survive across them
 *  indefinitely and later fire a stale Reached for an unrelated later
 *  occurrence of the same word. Left false for a plain typed character/letter
 *  pick (mid-word, must not cut off a same-window delete-and-retype) and for
 *  the suggestion-pick/boundary commits that already self-check the note via
 *  `onManualWord` right after this call. */
internal fun FeatherKeyImeService.clearCorrectionLookback(boundWithheld: Boolean = false) {
    val kept = corrections.reset()
    if (kept != null) emitOutcome(kept)
    if (boundWithheld) corrections.expireWithheld()
}

/** Feed the core's neural autocorrect gate the real-world [outcome] of the last
 *  gated correction, gated exactly like [learnWord] (consent + non-sensitive);
 *  the core also gates internally, so this only avoids a needless FFI call. */
internal fun FeatherKeyImeService.emitOutcome(outcome: Outcome) {
    if (!observeGate()) return
    val ffi = when (outcome) {
        Outcome.REVERTED -> AutocorrectOutcome.REVERTED
        Outcome.KEPT -> AutocorrectOutcome.KEPT
        Outcome.REACHED -> AutocorrectOutcome.REACHED
    }
    runCatching { bridge?.observeAutocorrectOutcome(ffi, field) }
}
