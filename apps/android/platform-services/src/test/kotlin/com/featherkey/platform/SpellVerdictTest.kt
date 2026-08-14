package com.featherkey.platform

import android.view.textservice.SuggestionsInfo
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * How much of a device spell-checker's answer we are willing to believe.
 *
 * The constants are compile-time literals on `SuggestionsInfo`, so this runs on
 * a plain host JVM with no Android framework.
 */
class SpellVerdictTest {
    private val inDict = SuggestionsInfo.RESULT_ATTR_IN_THE_DICTIONARY
    private val typo = SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO
    private val recommended = SuggestionsInfo.RESULT_ATTR_HAS_RECOMMENDED_SUGGESTIONS

    @Test fun a_plain_in_the_dictionary_answer_asserts_the_word_is_known() {
        assertTrue(SpellVerdict.assertsKnown(inDict))
    }

    @Test fun a_typo_answer_does_not_assert_the_word_is_known() {
        assertFalse(SpellVerdict.assertsKnown(typo or recommended))
        assertFalse(SpellVerdict.assertsKnown(typo))
        assertFalse(SpellVerdict.assertsKnown(0))
    }

    @Test fun a_checker_claiming_both_in_the_dictionary_and_corrections_is_not_believed() {
        // Measured on a Galaxy A16: Samsung's checker answers 0x5 —
        // IN_THE_DICTIONARY | HAS_RECOMMENDED_SUGGESTIONS — with two EMPTY
        // suggestions, for every word tried including "teh", "xat" and
        // "recieve". Believing it made every word "known", which is exactly the
        // input BR-12's no-clobber policy uses to refuse a correction, so
        // autocorrect could never fire at all.
        //
        // A word cannot both be in the dictionary and have recommended
        // corrections; a checker asserting both is not answering the question.
        assertEquals(0x5, inDict or recommended)
        assertFalse(SpellVerdict.assertsKnown(inDict or recommended))
    }

    @Test fun other_flags_alongside_in_the_dictionary_do_not_disqualify_it() {
        // Only the recommended-suggestions contradiction disqualifies. A checker
        // that also sets, say, DONT_SHOW_UI is still answering coherently.
        val dontShowUi = SuggestionsInfo.RESULT_ATTR_DONT_SHOW_UI_FOR_SUGGESTIONS
        assertTrue(SpellVerdict.assertsKnown(inDict or dontShowUi))
    }

    @Test fun blank_suggestions_are_not_suggestions() {
        // The same broken checker returns empty strings as its "suggestions";
        // they were being fed to the core's ranker as device candidates.
        assertEquals(listOf("the"), SpellVerdict.usableSuggestions(listOf("", "the", "  ", "")))
        assertEquals(emptyList<String>(), SpellVerdict.usableSuggestions(listOf("", "")))
        assertEquals(emptyList<String>(), SpellVerdict.usableSuggestions(emptyList()))
    }

    @Test fun real_suggestions_keep_their_order_and_content() {
        assertEquals(
            listOf("the", "ten", "tea"),
            SpellVerdict.usableSuggestions(listOf("the", "ten", "tea")),
        )
    }
}
