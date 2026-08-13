package com.featherkey.ime.input

/*
 * The suggestion-strip seam of [FeatherKeyImeService]: what the strip shows for
 * the word in progress (or, on an empty prefix, for the word just committed),
 * and the device-dictionary variants blended into it.
 *
 * Extracted verbatim from FeatherKeyImeService as `internal` extensions on the
 * service, so the service keeps ownership of the state these read and write.
 */

import com.featherkey.ffi.generated.FfiRankCandidate
import com.featherkey.ffi.generated.FfiSource
import com.featherkey.ime.Diacritics
import com.featherkey.ime.FeatherKeyImeService
import com.featherkey.ime.FeatherKeyImeService.Companion.SUGGESTIONS
import com.featherkey.ime.SuggestionStrip
import com.featherkey.platform.DeviceDictionary

/**
 * Live predictions. While typing a word: words that usually follow the
 * previous one (context) and the user's own learned words first, then
 * frequency across languages. On an empty prefix just after a word: the
 * next-word predictions for the previous word (BR-10 next-word ranking).
 *
 * Ranking always runs on the lower-cased prefix (that is how the lexicons are
 * keyed), but under caps lock the strip is shown — and therefore committed —
 * upper-cased, so picking a suggestion mid-sentence can't silently drop the
 * user out of capitals.
 */
internal fun FeatherKeyImeService.updateSuggestions() {
    val ranked = rankForStrip(pending.toString().lowercase())
    keyboard?.suggestions =
        if (keyboard?.capsLocked == true) ranked.map { it.uppercase() } else ranked
}

/**
 * The suggestion strip for [prefix]: on an empty prefix, the next-word
 * predictions for the previous word; otherwise the bundled per-language
 * completions plus (in a non-sensitive field) the device dictionary's
 * completions for scripts we ship no list for, all blended by the core ranker
 * so language momentum decides the order. The device lookup is async
 * ([DeviceDictionary.refresh]) and its callback re-runs this method when
 * results land. Skipped entirely in a sensitive field, so a password is never
 * sent to the system spell checker (E-2/BR-26). The core is the sole ranking
 * source now (W5): if it throws or returns empty the strip degrades to empty
 * rather than to a bundled per-language list, so [ensureBridgeReady] is called
 * first to close the cold-start window before the core has opened.
 */
internal fun FeatherKeyImeService.rankForStrip(prefix: String): List<String> =
    // BR-15: predictions off means no completions AND no next-word predictions,
    // and no device-dictionary lookup either — the whole block below is skipped
    // rather than its result discarded. Swiped words are unaffected: they never
    // pass through here (GestureHandler writes them straight to the strip).
    completionsIfEnabled(typing) { rankedCompletions(prefix) }

private fun FeatherKeyImeService.rankedCompletions(prefix: String): List<String> {
    ensureBridgeReady() // cold start: don't rank against a not-yet-open core (empty strip)
    val preceding = lastWord ?: ""
    // Device-dictionary completions (scripts we ship no list for) are gathered
    // in the shell — the only source the core can't see — and blended by the
    // core ranker. Skipped on an empty prefix (next-word prediction) and in a
    // sensitive field, where the word is never sent to the spell checker (E-2).
    val deviceCands = ArrayList<FfiRankCandidate>()
    if (prefix.isNotEmpty() && !field.isSensitive()) {
        deviceDict.refresh(prefix)
        for ((lang, words) in deviceDict.candidatesByLanguage())
            words.forEachIndexed { i, w ->
                if (w.lowercase() != prefix) deviceCands.add(FfiRankCandidate(w, lang, FfiSource.DEVICE, i))
            }
    }
    // ONE core call handles both cases: non-empty prefix -> completions + device
    // + momentum + the dictionary fold-group variant guarantee; empty prefix ->
    // next-word predictions from the bigram context of `preceding`.
    val ranked = runCatching {
        bridge?.rankSuggestions(preceding, prefix, deviceCands)?.map { it.word } ?: emptyList()
    }.getOrDefault(emptyList())
    if (prefix.isEmpty()) return ranked // next-word predictions: no typed variant to guarantee
    // The core already guarantees the DICTIONARY fold-group variant; keep only the
    // DEVICE-derived variant as a thin post-step so a device-only accented/
    // apostrophe form still gets a slot over a commoner plain twin.
    return SuggestionStrip.withGuaranteedVariant(ranked, accentVariants(prefix), SUGGESTIONS)
}

/**
 * The DEVICE-dictionary accent/apostrophe variants of the typed [prefix] to
 * guarantee a strip slot — apostrophe/accent corrections the OS spell-checker
 * returned for the same base letters. The shipped-dictionary fold-group variant
 * is now guaranteed by the core, so it is no longer added here. Derived from the
 * OS dictionary, never a hand-authored table. Empty in a sensitive field, where
 * the word is never sent to the spell checker (E-2/BR-26).
 */
internal fun FeatherKeyImeService.accentVariants(prefix: String): List<String> {
    if (field.isSensitive()) return emptyList()
    val f = Diacritics.fold(prefix)
    return deviceDict.candidatesByLanguage().values.asSequence().flatten()
        .filter { Diacritics.fold(it) == f && !it.equals(prefix, ignoreCase = true) }
        .distinct()
        .toList()
}
