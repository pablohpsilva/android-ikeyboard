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
 *
 * ## `lexicons/` is NOT a stale copy of `freq/` (BR-80)
 *
 * `freq/` is a frequency RANKING from a web corpus — it contains whatever the
 * corpus did, misspellings included. `lexicons/` is a SPELLING AUTHORITY derived
 * from Hunspell dictionaries (see `NOTICES`). Every difference between them is
 * one of two deliberate filters:
 *
 *  1. a word a bundled companion language carries is not duplicated — adding
 *     `lb` activates `de, fr, en` ([LanguageBundle]) and the core code-switches,
 *     so `net`/`och`/`mat`/`dat`/`eng`/`ass` are absent from `lexicons/lb.txt`
 *     on purpose, because German carries them;
 *  2. corpus artefacts are excluded — `freq/lb.txt` holds `gët`, `nët`, `waat`,
 *     `emmer`, `gudd`, which are misspellings.
 *
 * **Never regenerate a lexicon from `freq/`.** It would load misspellings into
 * the autocorrect dictionary, and `gët` is one edit from `gëtt` (BR-12, BR-78).
 * Analysis: `docs/superpowers/specs/2026-08-17-lexicon-single-source-design.md`.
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
