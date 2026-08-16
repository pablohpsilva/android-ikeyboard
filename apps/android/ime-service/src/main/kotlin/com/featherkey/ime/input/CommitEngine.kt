package com.featherkey.ime.input

/*
 * The text-commit seam of [FeatherKeyImeService]: everything that decides what
 * actually lands in the editor at a word boundary — accent upgrade, proper
 * case, autocorrect, the double-space period — plus the suggestion pick, the
 * backspace rules (atomic-span, revert, grapheme delete) and the Enter flush.
 *
 * Extracted verbatim from FeatherKeyImeService as `internal` extensions on the
 * service, so the service keeps ownership of the state these read and write.
 */

import android.view.inputmethod.InputConnection
import com.featherkey.ffi.generated.FfiRankCandidate
import com.featherkey.ffi.generated.FfiSource
import com.featherkey.ffi.AutocorrectOutcome
import com.featherkey.ffi.CorrectionSignal
import com.featherkey.ime.FeatherKeyImeService
import com.featherkey.ime.FeatherKeyImeService.Companion.GRAPHEME_LOOKBEHIND
import com.featherkey.ime.GraphemeDeletion

/** Commit a tapped suggestion, replacing the pending word. */
internal fun FeatherKeyImeService.commitSuggestion(index: Int) {
    val ic = currentInputConnection ?: return
    val word = keyboard?.suggestions?.getOrNull(index) ?: return
    val cur = pending.toString()
    // Keep the case the word was heading toward: if the pending word was
    // capitalized (sentence start / auto-caps), the picked suggestion is too,
    // so tapping a completion for "Hel" gives "Hello", not "hello" — and an
    // all-caps prefix from caps lock ("HEL") completes to "HELLO".
    val out = runCatching { bridge?.matchCase(cur, word) }.getOrNull() ?: word
    // A swiped word already carries a trailing space; strip that too so the
    // pick replaces the whole "word " unit, not just the word. Captured before
    // the commits below reset `atomicSpan`, because the promotion branch needs
    // to know this pick displaced a gesture-committed word.
    val wasSpacedSwipe = swipedWordIsSpaced()
    val extra = if (wasSpacedSwipe) 1 else 0
    if (cur.isNotEmpty()) ic.deleteSurroundingText(cur.length + extra, 0)
    ic.commitText("$out ", 1)
    // Picking a suggestion is an intervening edit: if it lands right after a
    // boundary autocorrect (the BR-10 next-word flow — nothing typed since),
    // that correction survived, so emit KEPT before consuming the lookback.
    clearCorrectionLookback()
    // A non-top pick is a signal the ranking was off for this prefix; feed it to
    // the core (gated exactly like learning) before advancing the context.
    // `correctionOnSuggestionPicked` is called either way for its own bookkeeping
    // (it clears the pending-autocorrect slot); only the promotion branches.
    val pick = runCatching { bridge?.correctionOnSuggestionPicked(cur.lowercase(), index, out) }.getOrNull()
    if (observeGate()) {
        if (wasSpacedSwipe) {
            // The word was committed by a gesture, so ANY pick replaces it — and
            // the index carries no information. It must not be gated on
            // `LowerRankedPick`: that signal only fires for index > 0, and the
            // strip no longer echoes the committed word, so the alternative the
            // user wants now sits at index 0. Gating here would mean nothing
            // records the replacement and the correction would never stick.
            runCatching { bridge?.observeSwipeReplaced(cur, out, field) }
        } else if (pick is CorrectionSignal.LowerRankedPick) {
            // Exactly one of the two: they share the promotion, so firing both
            // would count one user action as two defences (BR-77/BR-78).
            runCatching { bridge?.observeStripPick(pick.prefix, pick.picked, field) }
        }
    }
    // Picking the exact word a correction was withheld in favour of confirms the
    // gate should have applied it (the counterfactual REACHED signal).
    val reached = runCatching { bridge?.correctionOnManualWord(out.lowercase()) }.getOrNull()
    if (reached != null) emitOutcome(reached)
    learnWord(out)
    pending.clear()
    atomicSpan = out.length + 1 // word + its space clears whole on next backspace
    lastAtomicWord = out
    updateSuggestions() // now show next-word predictions for this word
    applyAutoCaps()
    schedulePersist()
}

/** Word boundary: correct + accent the pending word, learn it (gated), then
 *  space — or, on a bare second space, end the sentence with ". ". */
internal fun FeatherKeyImeService.boundary(ic: InputConnection) {
    // A swiped word already carries its auto-space, so a space now is a SECOND
    // space (→ double-space period), not a re-commit of the already-done word.
    if (swipedWordIsSpaced()) pending.clear()
    val word = pending.toString()
    // A word boundary is an intervening event: clear the autocorrect revert
    // lookback up front so an uncorrected commit (or a double-space period) can't
    // leave a stale slot that a later backspace would misread as a revert. When
    // this very boundary IS an autocorrect, onAutocorrect below re-arms it.
    clearCorrectionLookback()
    if (word.isEmpty()) {
        // No word in progress: a space right after "<word> " becomes ". ".
        if (maybeDoubleSpacePeriod(ic)) return
    }
    if (word.isNotEmpty()) {
        // Restore accents/apostrophes on what was typed first (tambem → também,
        // im → I'm); only if that finds nothing do we fall back to the core's
        // edit-distance typo fix — otherwise a contraction like "ive" would be
        // "corrected" to a near lexicon word ("ice") before it could become "I've".
        // Compute the word's sentence position ONCE, before any delete/commit
        // mutates the field — reused for both the proper-case decision and the
        // habit-learning signal below.
        val sentenceStart = precedingIsSentenceStart(ic, word)
        val out = properCase(word, sentenceStart) ?: accentUpgrade(word) ?: correctedWord(word) ?: word
        if (out != word) {
            ic.deleteSurroundingText(word.length, 0)
            ic.commitText(out, 1)
            // Arm the one-slot revert lookback: an immediate backspace after this
            // means the user rejected the correction (keep their original word).
            runCatching { bridge?.correctionOnAutocorrect(word, out) }
            // This word's OWN autocorrect never checks a withheld note (that only
            // happens on the uncorrected branch below) — so it can't be a match for
            // a note left over from an earlier word either; bound its reach here.
            runCatching { bridge?.correctionExpireWithheld() }
        } else {
            // The user's typed word stood uncorrected: if it is the exact word a
            // correction was earlier WITHHELD in favour of (e.g. deleted a weak
            // "xat" and retyped "cat"), that reach confirms the gate was too shy.
            val reached = runCatching { bridge?.correctionOnManualWord(word.lowercase()) }.getOrNull()
            if (reached != null) emitOutcome(reached)
        }
        learnWord(out)
        // Learn the committed form as a habitual proper noun if the user
        // capitalized it mid-sentence (BR-69). The core re-checks title-case,
        // sentence position, common-word, and sensitivity; the shell mirrors
        // the learnWord gate to skip a needless FFI call when learning is off.
        if (!field.isSensitive() && learningEnabled) {
            runCatching { bridge?.observeProperNoun(out, sentenceStart, field) }
        }
    }
    ic.commitText(" ", 1)
    pending.clear()
    atomicSpan = 0 // after a manual space, backspace deletes char-by-char again
    updateSuggestions() // next-word predictions for the word just committed
    applyAutoCaps() // CAP_WORDS fields (names) re-capitalize after each space
    schedulePersist()
}

/**
 * Double-space → ". ": if the cursor sits just after "<letter-or-digit><space>",
 * replace that lone trailing space with a period and space, so a second tap of
 * the space bar ends the sentence (the universal Gboard/iOS convention). Reads
 * the actual text before the cursor rather than tracking state, so it fires only
 * when there really is a word-then-space to punctuate (never after "..", "  ",
 * or at the start of a field). Returns true when it fired — the caller must then
 * NOT also commit its own space.
 */
internal fun FeatherKeyImeService.maybeDoubleSpacePeriod(ic: InputConnection): Boolean {
    val before = ic.getTextBeforeCursor(2, 0)?.toString() ?: ""
    val replacement = periodShortcutIfEnabled(typing) {
        runCatching { bridge?.doubleSpacePeriod(before, " ") }.getOrNull()
    } ?: return false
    ic.deleteSurroundingText(1, 0) // drop the lone trailing space
    ic.commitText(replacement, 1)
    atomicSpan = 0
    lastWord = null // "." ends the sentence: no next-word context carries across it
    keyboard?.suggestions = emptyList()
    applyAutoCaps() // capitalize the first letter of the new sentence
    return true
}

/**
 * The canonical accented spelling to auto-apply for a fully-typed word at a
 * boundary (the user opted into auto-accent on space), or null to leave it as
 * typed. Only lowercase words of length ≥ 3 are upgraded: this restores the
 * common cases (tambem → também, voce → você) while leaving very short,
 * meaning-ambiguous tokens (e/é, a/à, da/dá) exactly as the user typed them.
 */
internal fun FeatherKeyImeService.accentUpgrade(word: String): String? {
    val lower = word.lowercase()
    val allLower = word == lower
    // Title-case (only the first letter upper) is what auto-caps produces at a
    // sentence start — still eligible, re-capitalized after lookup so "Tambem"
    // → "Também". ALLCAPS or interior caps are left exactly as deliberately typed.
    val titleCase = !allLower && word[0].isUpperCase() && word.substring(1) == word.substring(1).lowercase()
    if (!allLower && !titleCase) return null // filters ALL-CAPS first: matchCase below has an all-caps branch matchLeading never had, so this guard is what keeps that call behavior-preserving — relaxing/moving it changes behavior silently
    val canon = vocab.accentedCanonical(lower) ?: return null
    // Skip very short words (e→é, a→à traps) — UNLESS the canonical is a
    // contraction (im→I'm, ive→I've), which is unambiguous even at length 2.
    val isContraction = canon.any { it == '\'' || it == '’' }
    if (word.length < 3 && !isContraction) return null
    return runCatching { bridge?.matchCase(word, canon) }.getOrNull() ?: canon
}

/**
 * The canonical proper-noun spelling to auto-apply for a fully-typed word at
 * a boundary (BR-69), or null to leave it as typed. Delegates the decision
 * (bundled lexicon + common-word guard) to the core; passes whether the word
 * began a sentence so auto-caps keeps that position. Null-safe: any bridge
 * error leaves the word untouched.
 */
internal fun FeatherKeyImeService.properCase(word: String, sentenceStart: Boolean): String? {
    if (word.isEmpty()) return null
    val out = runCatching { bridge?.properCase(word, sentenceStart) }.getOrNull() ?: return null
    return if (out != word) out else null
}

/** True if the pending [word] began a new sentence — i.e. the text before it
 *  is empty or ends a sentence ('.'/'!'/'?' optionally + space, or newline).
 *  The word's own characters are already in the field, so they are stripped
 *  from the tail before inspecting what precedes them (BR-69). */
internal fun FeatherKeyImeService.precedingIsSentenceStart(ic: InputConnection, word: String): Boolean {
    val before = ic.getTextBeforeCursor(word.length + 3, 0)?.toString() ?: ""
    return runCatching { bridge?.precedingWordStartsSentence(before, word) }.getOrNull() ?: true
}

/**
 * The word to commit at a boundary, or `null` to keep what was typed.
 * Delegates to the core's `chooseCorrection` — an all-active-language,
 * momentum-aware edit-distance fix — passing along what the device
 * dictionary knows so a word recognised there is treated as known too.
 * It never clobbers a word already known in any active language, in the
 * device dictionary, or a mixed-case token (guarded above); otherwise it
 * picks the momentum-weighted correction the core judges most likely.
 */
internal fun FeatherKeyImeService.correctedWord(word: String): String? =
    // BR-15: when auto-correction is off the lambda is never entered, so the
    // core is not consulted at all — not consulted and the answer discarded.
    correctIfEnabled(typing, word) { chooseCorrectionFor(it) }.takeIf { it != word }

private fun FeatherKeyImeService.chooseCorrectionFor(word: String): String? {
    if (word != word.lowercase()) return null // don't mangle Caps/ALLCAPS
    // The device dictionary is the base for languages we bundle no list for.
    // Skipped in a sensitive field (the word would go to the spell checker).
    val deviceOn = !field.isSensitive()
    val deviceKnown = if (deviceOn) {
        if (deviceDict.knownLanguages(word).isNotEmpty()) listOf(word) else emptyList()
    } else emptyList()
    val deviceCands = ArrayList<FfiRankCandidate>()
    if (deviceOn) for ((lang, words) in deviceDict.candidatesByLanguage())
        words.forEachIndexed { i, w -> deviceCands.add(FfiRankCandidate(w, lang, FfiSource.DEVICE, i)) }
    val c = runCatching { bridge?.chooseCorrection(word, deviceKnown, deviceCands) }.getOrNull() ?: return null
    // The gate withheld an otherwise-available correction: remember the word it
    // would have applied, so a later manual landing on it is a REACHED signal
    // (the counterfactual that tells the gate it was too cautious).
    c.withheld?.let { w -> runCatching { bridge?.correctionNoteWithheld(w) } }
    return if (c.applied && c.primary != word) c.primary else null
}

internal fun FeatherKeyImeService.backspace(ic: InputConnection) {
    // A word committed as one unit (swipe or picked suggestion) clears whole on
    // the first backspace after it; the arming is one-shot.
    if (atomicSpan > 0) {
        val rejected = lastAtomicWord
        ic.deleteSurroundingText(atomicSpan, 0)
        atomicSpan = 0
        pending.clear()
        lastWord = null // the deleted word is gone: no next-word context
        lastAtomicWord = null
        // Deleting a just-committed word whole is an intervening edit: surface a
        // KEPT for any autocorrect it displaced before recording the delete. This
        // delete-retype never checks the withheld note via onManualWord itself, so
        // also bound its reach here.
        clearCorrectionLookback(boundWithheld = true)
        // Deleting a just-committed word whole is a low-weight negative signal.
        if (rejected != null && observeGate()) {
            runCatching {
                val sig = bridge?.correctionOnDeleteRetype(rejected)
                if (sig is CorrectionSignal.DeleteRetype) bridge?.observeDeleteRetype(sig.word, field)
            }
        }
        return
    }
    // A backspace immediately after an autocorrect reverts it: the user wants
    // their original word kept, so protect it from being re-corrected.
    val undo = runCatching { bridge?.correctionOnBackspaceUndo() }.getOrNull()
    if (undo is CorrectionSignal.RevertAfterAutocorrect && observeGate()) {
        runCatching { bridge?.addToDictionary(undo.word) }
        // The user rejected the correction: push the gate toward withholding it.
        emitOutcome(AutocorrectOutcome.REVERTED)
    }
    if (pending.isNotEmpty()) {
        // Mid-word: each pending char is a single BMP letter, so char-wise.
        pending.deleteCharAt(pending.length - 1)
        ic.deleteSurroundingText(1, 0)
        return
    }
    // Nothing composing: delete a whole grapheme cluster so an emoji (surrogate
    // pair, ZWJ/skin-tone/flag sequence) or a base+combining pair clears on one
    // press instead of leaving an orphaned half-character.
    val before = ic.getTextBeforeCursor(GRAPHEME_LOOKBEHIND, 0)
    val n = GraphemeDeletion.lastClusterLength(before)
    ic.deleteSurroundingText(if (n > 0) n else 1, 0)
}

internal fun FeatherKeyImeService.flushWord(ic: InputConnection) {
    learnWord(pending.toString())
    pending.clear()
    atomicSpan = 0
    lastWord = null // Enter ends the line: start the next with no context
    // A newline is an intervening event: drop the revert lookback and, never
    // checking the withheld note itself, also bound its reach.
    clearCorrectionLookback(boundWithheld = true)
}
