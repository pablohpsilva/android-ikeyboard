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
import com.featherkey.ime.FeatherKeyImeService
import com.featherkey.platform.TypingSignals

/**
 * Feed a committed word to the core: language momentum always, and the learned
 * vocabulary only with consent.
 *
 * The two signals carry different gates, and [TypingSignals] is where that
 * asymmetry is stated and tested. **Sensitivity (E-2/BR-26) binds both** — a
 * password field feeds nothing. **Consent (BR-22) binds only learning**, because
 * only learning collects anything: momentum is an in-memory, continuously decayed
 * per-language weight that is never persisted.
 *
 * Gating momentum on consent (as this function used to, by putting
 * `!learningEnabled` in the same early-return) left every non-primary language
 * pinned at the momentum floor for users with learning off. The correction
 * ranker scores `ln(weight)`, so those languages sat ~2.6 below the autocorrect
 * threshold — beyond the neural gate's ±1.5 authority — and autocorrect was
 * unreachable rather than merely cold.
 */
internal fun FeatherKeyImeService.learnWord(word: String) {
    val sensitive = field.isSensitive()
    if (!TypingSignals.mayObserveLanguage(word, sensitive)) return
    val w = word.lowercase()
    if (TypingSignals.mayLearn(word, sensitive, learningEnabled)) {
        // The core owns frequency + next-word (bigram) learning: pass the
        // preceding committed word so it records the transition. `preceding`
        // must be read BEFORE lastWord is advanced.
        val preceding = lastWord ?: ""
        runCatching { bridge?.learnWord(preceding, word, field) }
        lastWord = w
    }
    // Fold the committing word's recogniser languages into core momentum. The
    // device dictionary may be consulted here because a sensitive field already
    // returned above — that guard is now this function's precondition rather
    // than an inline check.
    val recognizers = (vocab.languagesOf(w) + deviceDict.knownLanguages(w)).toList()
    runCatching { bridge?.observeLanguage(recognizers) }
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
    val kept = runCatching { bridge?.correctionReset() }.getOrNull()
    if (kept != null) emitOutcome(kept)
    if (boundWithheld) runCatching { bridge?.correctionExpireWithheld() }
}

/** Feed the core's neural autocorrect gate the real-world [outcome] of the last
 *  gated correction, gated exactly like [learnWord] (consent + non-sensitive);
 *  the core also gates internally, so this only avoids a needless FFI call. */
internal fun FeatherKeyImeService.emitOutcome(outcome: AutocorrectOutcome) {
    if (!observeGate()) return
    runCatching { bridge?.observeAutocorrectOutcome(outcome, field) }
}
