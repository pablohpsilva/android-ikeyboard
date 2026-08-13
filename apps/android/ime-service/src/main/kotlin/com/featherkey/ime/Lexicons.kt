package com.featherkey.ime

import android.content.Context
import com.featherkey.ffi.Language

/**
 * Loads the active languages' lexicons from `assets/lexicons/<tag>.txt` (one word
 * per line) for the core's correction/autocorrect. The words are passed in asset
 * order and NOT re-sorted here: the core records that input position as each word's
 * bundled rank (frequency-carry, option A) before it byte-sorts them internally, so
 * a commoner word outranks a rarer one across languages. Suggestion and swipe
 * ranking also use the frequency-ordered lists via [Vocabulary].
 *
 * That makes the assets' LINE ORDER a load-bearing signal, so it is generated and
 * gated rather than trusted: `core/tools/order_lexicons.py` orders each lexicon by
 * its word's position in `assets/freq/<tag>.txt`, and `--check` fails CI if one
 * drifts. It had drifted — the files shipped alphabetically for several waves, so
 * every consumer read alphabetical position as if it were commonness.
 */
object Lexicons {
    fun load(context: Context, tags: List<String>): List<Language> =
        tags.map { tag ->
            // `words` keep asset LINE ORDER (= frequency rank); `proper` (BR-69) is
            // an unordered canonical-cased set. A missing file degrades to empty.
            val words = readAsset(context, "lexicons/$tag.txt")
            val proper = readAsset(context, "proper/$tag.txt")
            Language(tag, words, proper)
        }

    private fun readAsset(context: Context, path: String): List<String> =
        runCatching {
            context.assets.open(path).bufferedReader().useLines { lines ->
                lines.map { it.trim() }.filter { it.isNotEmpty() }.toList()
            }
        }.getOrDefault(emptyList())
}
