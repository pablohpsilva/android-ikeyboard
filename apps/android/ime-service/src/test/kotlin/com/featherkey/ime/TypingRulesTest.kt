package com.featherkey.ime

import android.text.InputType
import android.view.inputmethod.EditorInfo
import com.featherkey.keyboard.InitialPage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Pure decision logic behind the reported bugs. Android SDK constants used are
 *  compile-time literals, so these run under plain JUnit (no Robolectric). */
class TypingRulesTest {

    // --- Auto-caps: field-type check (the only part still in Kotlin — the
    // sentence-start/double-space/collapse-space/case-match logic moved to
    // featherkey_smart_typing; see the typing_parity_tests module in
    // featherkey-core's src/ffi/tests.rs and TypingRules.kt's header comment) -

    private val text = InputType.TYPE_CLASS_TEXT
    private val password = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
    private val email = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS

    @Test fun ordinary_text_fields_are_capitalizable() {
        assertTrue(AutoCaps.isCapitalizableTextField(text))
    }

    @Test fun password_and_email_fields_are_never_capitalizable() {
        assertFalse(AutoCaps.isCapitalizableTextField(password))
        assertFalse(AutoCaps.isCapitalizableTextField(email))
    }

    // --- Bug: Enter is a dead key --------------------------------------------

    @Test fun enter_is_a_newline_in_a_no_action_field() {
        // Samsung Notes body: TEXT | CAP_SENTENCES, action NONE -> newline.
        val notes = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
        assertTrue(EnterKey.insertsNewline(notes, EditorInfo.IME_ACTION_NONE))
    }

    @Test fun enter_is_a_newline_in_a_multiline_field() {
        val multi = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
        assertTrue(EnterKey.insertsNewline(multi, EditorInfo.IME_ACTION_SEND))
    }

    @Test fun enter_fires_the_action_in_a_single_line_action_field() {
        assertFalse(EnterKey.insertsNewline(InputType.TYPE_CLASS_TEXT, EditorInfo.IME_ACTION_SEARCH))
        assertFalse(EnterKey.insertsNewline(InputType.TYPE_CLASS_TEXT, EditorInfo.IME_ACTION_SEND))
    }

    // --- Bug: fat-finger tap between keys types nothing / wrong letter --------

    private val live = setOf("bring", "cat", "casa")
    private fun isLive(p: String) = live.any { it.startsWith(p) }

    @Test fun returns_the_geometric_best_when_there_is_no_word_in_progress() {
        val cands = listOf("c" to 1.0f, "x" to 0.9f)
        assertEquals("c", TapDisambiguator.choose("c", cands, "", 0.5f, ::isLive))
    }

    @Test fun keeps_best_when_it_already_spells_a_word_even_if_a_rival_would_too() {
        // prefix "ca": best 's' -> "cas" is live (casa); it is kept, no override.
        val cands = listOf("s" to 1.0f, "t" to 0.9f)
        assertEquals("s", TapDisambiguator.choose("s", cands, "ca", 0.5f, ::isLive))
    }

    @Test fun rescues_a_dead_best_toward_a_near_confidence_live_neighbor() {
        // Prefix "brin"; best 'g' spells "bring" (live). Here best is 'h' (dead:
        // "brinh"), rival 'g' at 0.8*best keeps "bring" alive -> choose 'g'.
        val cands = listOf("h" to 1.0f, "g" to 0.8f)
        assertEquals("g", TapDisambiguator.choose("h", cands, "brin", 0.5f, ::isLive))
    }

    @Test fun does_not_rescue_toward_a_far_low_confidence_neighbor() {
        // 'g' would help but its confidence is far below best -> leave best as typed.
        val cands = listOf("h" to 1.0f, "g" to 0.2f)
        assertEquals("h", TapDisambiguator.choose("h", cands, "brin", 0.5f, ::isLive))
    }

    // --- Bug: accented/contracted forms never show in the suggestion strip ----

    @Test fun guaranteed_variant_is_inserted_after_the_top_prediction() {
        // Typing "hell": the strip is full of commoner words; "he'll" must still
        // be offered, right after the leading prediction, dropping the overflow.
        val strip = SuggestionStrip.withGuaranteedVariant(
            ranked = listOf("hello", "hell", "help"),
            variants = listOf("he'll"),
            cap = 3,
        )
        assertEquals(listOf("hello", "he'll", "hell"), strip)
    }

    @Test fun guaranteed_variant_is_a_noop_when_already_shown() {
        val strip = SuggestionStrip.withGuaranteedVariant(
            ranked = listOf("I've", "ivy", "ive"),
            variants = listOf("I've"),
            cap = 3,
        )
        assertEquals(listOf("I've", "ivy", "ive"), strip) // unchanged
    }

    @Test fun guaranteed_variant_matches_case_insensitively_before_inserting() {
        // "It's" already present as "it's" — don't add a duplicate.
        val strip = SuggestionStrip.withGuaranteedVariant(
            ranked = listOf("its", "it's"),
            variants = listOf("It's"),
            cap = 3,
        )
        assertEquals(listOf("its", "it's"), strip)
    }

    @Test fun guaranteed_variant_below_the_visible_slots_is_promoted_not_treated_as_shown() {
        // `ranked` is ranking depth (the core returns 16); `cap` is what the user
        // sees. Treating "present anywhere in ranked" as "already shown" made the
        // guarantee no-op precisely when the list was crowded — the only time it
        // is needed. Observed on device: the spell checker returned the same
        // words tagged en AND pt, the warmer language's copies swept the top, and
        // "don't" sat at index 5 while the strip showed font | Sony | dono.
        val strip = SuggestionStrip.withGuaranteedVariant(
            ranked = listOf("font", "Sony", "dono", "Rony", "fonte", "don't", "dont"),
            variants = listOf("don't"),
            cap = 3,
        )
        assertEquals(listOf("font", "don't", "Sony"), strip)
    }

    @Test fun a_promoted_variant_is_moved_rather_than_duplicated() {
        // "he'll" sits at index 4 with only four slots visible, so it is promoted
        // — and must leave its old position rather than appear twice.
        val strip = SuggestionStrip.withGuaranteedVariant(
            ranked = listOf("a", "b", "c", "d", "he'll"),
            variants = listOf("he'll"),
            cap = 4,
        )
        assertEquals(listOf("a", "he'll", "b", "c"), strip)
        assertEquals(1, strip.count { it == "he'll" })
    }

    @Test fun a_variant_inside_the_visible_window_is_left_where_it_is() {
        // The counterpart: already reachable, so spending a promotion on it
        // would only push a genuine alternative out of the strip.
        val strip = SuggestionStrip.withGuaranteedVariant(
            ranked = listOf("a", "b", "he'll", "d"),
            variants = listOf("he'll"),
            cap = 3,
        )
        assertEquals(listOf("a", "b", "he'll"), strip)
    }

    @Test fun guaranteed_variant_handles_empty_and_short_strips() {
        assertEquals(
            listOf("você"),
            SuggestionStrip.withGuaranteedVariant(emptyList(), listOf("você"), 3),
        )
        assertEquals(
            listOf("voce", "você"),
            SuggestionStrip.withGuaranteedVariant(listOf("voce"), listOf("você"), 3),
        )
        // No variant to add: just capped and de-duped.
        assertEquals(
            listOf("a", "b", "c"),
            SuggestionStrip.withGuaranteedVariant(listOf("a", "b", "c", "d"), emptyList(), 3),
        )
    }

    // --- Bug: emoji needs two backspaces to delete ---------------------------
    // A single backspace must remove one grapheme cluster, not one UTF-16 code
    // unit; an emoji is a surrogate pair (2 units) so a code-unit delete left an
    // orphaned half that required a second press. BreakIterator is ICU-backed on
    // Android, so skin-tone/flag/ZWJ clusters also delete whole on-device; the
    // host JDK under-segments those, so we only assert the surrogate-pair symptom.

    @Test fun backspace_deletes_a_whole_emoji_not_half_a_surrogate_pair() {
        assertEquals(2, GraphemeDeletion.lastClusterLength("😀"))   // 1 emoji = 2 UTF-16 units
        assertEquals(2, GraphemeDeletion.lastClusterLength("hi😀")) // trailing emoji after text
    }

    @Test fun backspace_deletes_one_ordinary_character() {
        assertEquals(1, GraphemeDeletion.lastClusterLength("hello")) // last cluster "o"
        assertEquals(1, GraphemeDeletion.lastClusterLength("a"))
    }

    @Test fun backspace_deletes_a_base_plus_combining_mark_together() {
        // Decomposed e + combining acute (U+0301) is one cluster: both units
        // go on a single press.
        assertEquals(2, GraphemeDeletion.lastClusterLength("e\u0301"))
        // A precomposed accented letter (U+00E9) is a single unit.
        assertEquals(1, GraphemeDeletion.lastClusterLength("caf\u00E9"))
    }

    @Test fun backspace_on_empty_or_null_deletes_nothing() {
        assertEquals(0, GraphemeDeletion.lastClusterLength(""))
        assertEquals(0, GraphemeDeletion.lastClusterLength(null))
    }

    // --- Context-aware initial layout (FieldLayout) ---------------------------

    private val phone = InputType.TYPE_CLASS_PHONE
    private val datetime = InputType.TYPE_CLASS_DATETIME
    private val number = InputType.TYPE_CLASS_NUMBER
    private val numberPin = InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD
    private val uri = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
    private val webEmail = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS

    @Test fun number_and_phone_fields_open_on_the_dialpad() {
        assertEquals(InitialPage.DIALPAD, FieldLayout.initialPage(number))
        assertEquals(InitialPage.DIALPAD, FieldLayout.initialPage(phone))
        assertEquals(InitialPage.DIALPAD, FieldLayout.initialPage(numberPin)) // numeric PIN → dialpad
    }

    @Test fun datetime_fields_keep_the_123_numbers_page() {
        assertEquals(InitialPage.NUMBERS, FieldLayout.initialPage(datetime))
    }

    @Test fun text_family_fields_open_on_letters() {
        assertEquals(InitialPage.LETTERS, FieldLayout.initialPage(text))
        assertEquals(InitialPage.LETTERS, FieldLayout.initialPage(email))
        assertEquals(InitialPage.LETTERS, FieldLayout.initialPage(uri))
        assertEquals(InitialPage.LETTERS, FieldLayout.initialPage(0))
    }

    @Test fun email_and_url_fields_get_affix_keys() {
        assertEquals(listOf("@", "."), FieldLayout.affixKeys(email))
        assertEquals(listOf("@", "."), FieldLayout.affixKeys(webEmail))
        assertEquals(listOf(".", "/"), FieldLayout.affixKeys(uri))
    }

    @Test fun ordinary_and_non_text_fields_get_no_affix_keys() {
        assertTrue(FieldLayout.affixKeys(text).isEmpty())
        assertTrue(FieldLayout.affixKeys(password).isEmpty())
        assertTrue(FieldLayout.affixKeys(number).isEmpty()) // numeric class, not text
        assertTrue(FieldLayout.affixKeys(0).isEmpty())
    }
}
