package com.featherkey.ime.input

/*
 * The swipe seam of [FeatherKeyImeService]: decoding a glide into a word,
 * committing it as one spaced atomic unit, and the two geometry/labelling
 * helpers that only the gesture path uses.
 *
 * Extracted verbatim from FeatherKeyImeService as `internal` extensions on the
 * service, so the service keeps ownership of the state these read and write.
 */

import android.graphics.PointF
import com.featherkey.ffi.generated.FfiRankCandidate
import com.featherkey.ffi.generated.FfiSource
import com.featherkey.ime.FeatherKeyImeService
import com.featherkey.ime.FeatherKeyImeService.Companion.SUGGESTIONS
import com.featherkey.ime.GestureDecoder
import com.featherkey.ime.GestureGeometry

/** True when the pending word was committed by a swipe and already carries a
 *  trailing auto-space — the strip can still swap it, but it is otherwise a
 *  finished, spaced word. Derived from existing state (atomicSpan spans the
 *  word plus its one space), so there is no separate flag to keep in sync. */
internal fun FeatherKeyImeService.swipedWordIsSpaced(): Boolean =
    pending.isNotEmpty() && atomicSpan == pending.length + 1

/** A swipe over the letters: decode to a word, commit it (with a trailing
 *  space), offer alternatives that can still swap it in place. */
internal fun FeatherKeyImeService.handleGesture(pathPts: List<PointF>, centers: Map<Char, PointF>) {
    val ic = currentInputConnection ?: return
    val prevWasSpacedSwipe = swipedWordIsSpaced() // capture before atomicSpan resets
    atomicSpan = 0 // a fresh gesture; re-armed below only if it commits a word
    // A gesture is intervening input: clear the autocorrect revert lookback so a
    // later backspace can't spuriously whitelist a typo, even when this swipe
    // decodes to nothing (early return below). A swipe never checks the withheld
    // note (it doesn't call onManualWord), so also bound its reach here.
    clearCorrectionLookback(boundWithheld = true)
    ensureBridgeReady() // cold start: the first swipe waits for the core to open
    ensureVocabReady() // cold start: don't decode the first swipe against an empty list
    // Re-centre the keys by the core's learned per-key tap offsets and bias the
    // decode by the user's own learned word frequencies (both owned by the core).
    val shifted = shiftedCenters(centers)
    val learned = runCatching { bridge?.learnedFrequencies() }.getOrNull()
        ?.associate { it.word to it.freq } ?: emptyMap()
    val words = GestureDecoder.decode(pathPts, shifted, gestureIndex, vocab::rankOf, learned, limit = 4)
    if (words.isEmpty()) return
    // Tag each decoded word by the languages that recognise it (fallback: the
    // primary language) and let the core ranker blend in language momentum.
    val fallback = currentTags.firstOrNull() ?: "en"
    val cands = ArrayList<FfiRankCandidate>()
    words.forEachIndexed { i, w ->
        val langs = vocab.languagesOf(w).ifEmpty { setOf(fallback) }
        for (lang in langs) cands.add(FfiRankCandidate(w, lang, FfiSource.LEXICON, i))
    }
    val ranked = runCatching { bridge?.rank(cands, SUGGESTIONS)?.map { it.word } ?: emptyList() }
        .getOrDefault(emptyList())
    val best = ranked.firstOrNull() ?: words.firstOrNull() ?: return
    if (pending.isNotEmpty()) { // finalise the previous word
        if (prevWasSpacedSwipe) {
            pending.clear() // already committed with its space and learned
        } else {
            learnWord(pending.toString())
            ic.commitText(" ", 1)
            pending.clear()
        }
    }
    // Honor auto-caps for swipe too: a sentence-initial glide capitalizes its
    // word just as typing would (the shift is armed by applyAutoCaps). Under
    // caps lock the whole glided word is upper-cased, not just its first
    // letter — a locked keyboard would have typed it that way.
    val kb = keyboard
    val out = when {
        kb?.capsLocked == true -> best.uppercase()
        kb?.shifted == true -> runCatching { bridge?.matchCase("A", best) }.getOrNull() ?: best
        else -> best
    }
    kb?.consumeShift()
    ic.commitText("$out ", 1) // a swipe commits the word AND its trailing space
    learnWord(out) // a swiped word is finished: learn it now (gated)
    pending.clear(); pending.append(out) // keep as current word so alts can swap it
    atomicSpan = out.length + 1 // word + its auto-space clears whole on backspace
    lastAtomicWord = out
    val alts = ranked.take(3).ifEmpty { words.take(3) }
    // Match the strip to what a pick would commit (see updateSuggestions).
    keyboard?.suggestions = if (kb?.capsLocked == true) alts.map { it.uppercase() } else alts
    schedulePersist()
}

/**
 * [centers] re-centred by the core's learned per-key tap offsets (BR-7): the
 * gesture decoder should trace ideal paths through where this user actually
 * lands, not the nominal key centres. Falls back to the raw centres when the
 * bridge isn't ready or no offsets have been learned. Bridges the PointF/Pair
 * gap around the PointF-free [GestureGeometry].
 */
internal fun FeatherKeyImeService.shiftedCenters(centers: Map<Char, PointF>): Map<Char, PointF> {
    val offsets = runCatching { bridge?.tapOffsets() }.getOrNull()
        ?.mapNotNull { o -> o.key.firstOrNull()?.let { it to (o.dx to o.dy) } }
        ?.toMap()
        ?: return centers
    if (offsets.isEmpty()) return centers
    val asPairs = centers.mapValues { it.value.x to it.value.y }
    return GestureGeometry.shiftCenters(asPairs, offsets)
        .mapValues { PointF(it.value.first, it.value.second) }
}

/** The space-bar language hint, e.g. "EN" or "EN PT" (primary first). */
internal fun FeatherKeyImeService.spaceHint(tags: List<String>): String =
    tags.take(3).joinToString(" ") { it.uppercase() }
