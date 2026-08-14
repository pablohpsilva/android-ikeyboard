package com.featherkey.platform

import android.view.textservice.SuggestionsInfo

/**
 * How much of a device spell-checker's answer to believe.
 *
 * Split out of [DeviceDictionary] so the judgement is a pure function of the
 * response, testable on a host JVM: the rest of that class is
 * `SpellCheckerSession` plumbing that cannot be constructed off-device.
 *
 * ## Why this exists
 *
 * On a Galaxy A16 (Android 15), Samsung's spell checker answers **every** query
 * — `teh`, `xat`, `recieve`, outright nonsense — with attributes `0x5`
 * (`IN_THE_DICTIONARY | HAS_RECOMMENDED_SUGGESTIONS`) and two empty-string
 * suggestions. Taken at face value that makes every word "known to the device
 * dictionary", which is precisely the input the core's no-clobber policy
 * (BR-12) uses to refuse a correction. Autocorrect was therefore dead on that
 * device: not broken in the core, but starved by a false input from the shell.
 *
 * The core was behaving correctly. The shell was lying to it.
 */
object SpellVerdict {
    /**
     * Does this response actually assert that the queried word is a real word?
     *
     * True only when the checker says the word is in the dictionary **and** does
     * not simultaneously claim to have recommended corrections for it. Those two
     * assertions contradict each other — a word that is in the dictionary is not
     * a word the checker wants to replace — and a checker making both is not
     * answering the question, so its answer is no evidence either way.
     *
     * On a healthy checker this changes nothing: `the` comes back as
     * `IN_THE_DICTIONARY` alone (known), `teh` as
     * `LOOKS_LIKE_TYPO | HAS_RECOMMENDED_SUGGESTIONS` (not known).
     *
     * The exposure if some checker legitimately sets both for a word it knows is
     * that the word loses its device-dictionary protection — but the core still
     * applies its own no-clobber policy against the bundled lexicons and the
     * neural gate before any correction lands.
     */
    fun assertsKnown(attributes: Int): Boolean {
        val inDictionary = attributes and SuggestionsInfo.RESULT_ATTR_IN_THE_DICTIONARY != 0
        val hasCorrections =
            attributes and SuggestionsInfo.RESULT_ATTR_HAS_RECOMMENDED_SUGGESTIONS != 0
        return inDictionary && !hasCorrections
    }

    /**
     * The usable entries of a suggestion list: a blank is not a suggestion.
     *
     * The same broken checker returns empty strings as its suggestions, and they
     * were reaching the core's ranker as device candidates. Order and content of
     * real suggestions are preserved.
     */
    fun usableSuggestions(raw: List<String>): List<String> = raw.filter { it.isNotBlank() }
}
