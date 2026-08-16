//! Unit tests for the no-clobber corrector.
//!
//! Split out of `lib.rs` to keep that file within the 500-line fitness
//! budget; the crate's cross-boundary tests live in `tests/no_clobber.rs`
//! and `tests/live_policy.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::*;
use featherkey_locale_manager::LangId;
use proptest::prelude::*;

/// A pack whose bundled rank follows the fixture's own (frequency) order,
/// even when that differs from byte order: `dict` needs byte-sorted input
/// ([`Dictionary::from_sorted_words`]'s contract), so it is built from a
/// sorted copy, while `rank` is keyed off `words`' original position —
/// exactly mirroring how the real composition root treats bundled asset
/// order (`LexiconPack`'s own doc comment) versus the byte-sorted `fst`.
fn pack(tag: &str, words: &[&str]) -> LexiconPack {
    let mut sorted: Vec<&str> = words.to_vec();
    sorted.sort_unstable();
    LexiconPack {
        lang: tag.to_owned(),
        dict: dict(&sorted),
        rank: words
            .iter()
            .enumerate()
            .map(|(i, w)| ((*w).to_owned(), i as u32))
            .collect(),
    }
}

fn mom(tag: &str) -> Momentum {
    Momentum::new(tag, &[tag.to_owned()])
}

/// Build a dictionary from pre-sorted fixture words. `expect` is confined to
/// tests, never library code (SEDD §5.5 r3).
fn dict(words: &[&str]) -> Dictionary {
    Dictionary::from_sorted_words(words.iter().copied()).expect("fixture is sorted")
}

/// A single active language over the given lexicon.
fn locales(tag: &str, words: &[&str]) -> LocaleManager {
    LocaleManager::new(vec![(LangId::new(tag), dict(words))]).expect("valid active set")
}

/// A corrector over `words` with the caller's own personalization model, so a
/// test can give a word whatever standing it needs. The sole active language
/// has an empty lexicon, so validity comes only from the pack and the model.
fn corrector_with(words: &[&str], personal: Personalization) -> NoClobberCorrector {
    NoClobberCorrector::new(
        vec![pack("xx", words)],
        personal,
        locales("xx", &[]),
        mom("xx"),
    )
}

/// A corrector whose validity comes solely from its own dictionary: the
/// personalization model is empty and the sole active language has an empty
/// lexicon, so neither can veto a correction on its own.
fn corrector_over(words: &[&str]) -> NoClobberCorrector {
    corrector_with(words, Personalization::new())
}

fn token(text: &str) -> Token {
    Token {
        text: text.to_owned(),
    }
}

fn correct(c: &NoClobberCorrector, text: &str) -> Correction {
    c.correct(
        &token(text),
        &TypingContext::default(),
        &DeviceHints::default(),
    )
}

// --- BR-12 no-clobber: a valid word is returned verbatim ------------------

#[test]
fn a_dictionary_word_is_never_clobbered() {
    let c = corrector_over(&["cat", "cot", "hat"]);
    let got = correct(&c, "cat");
    assert_eq!(got.primary, "cat");
    assert!(!got.applied);
    assert!(got.alternatives.is_empty());
}

#[test]
fn a_whitelisted_word_is_never_clobbered() {
    // "acme" is in no lexicon, but the user whitelisted it: no-clobber holds
    // even though fuzzy neighbours ("acre"/"acne") exist in the dictionary.
    let mut personal = Personalization::new();
    personal.whitelist("acme");
    let c = NoClobberCorrector::new(
        vec![pack("xx", &["acne", "acre"])],
        personal,
        locales("xx", &[]),
        mom("xx"),
    );
    let got = correct(&c, "acme");
    assert_eq!(got.primary, "acme");
    assert!(!got.applied);
    assert!(got.alternatives.is_empty());
}

/// THE defect, end to end. This replaces `a_learned_word_is_never_clobbered`,
/// which observed "brb" ONCE and asserted it survived — the exact behaviour
/// BR-77 removes. "brb" is one edit from "bra"/"orb", so before BR-77 a single
/// observation made it permanently uncorrectable, and since learning defaults
/// on, every typo the user ever made accumulated that protection.
#[test]
fn a_word_typed_once_is_no_longer_treated_as_intended() {
    let mut personal = Personalization::new();
    personal.observe("brb");
    let c = corrector_with(&["bra", "orb"], personal);
    assert!(correct(&c, "brb").applied);
}

/// The other half of the same claim: protection is available, it just has to
/// be earned. One defence — the user undoing an autocorrect of it — is enough.
#[test]
fn a_word_the_user_has_stood_behind_is_never_clobbered() {
    let mut personal = Personalization::new();
    personal.observe("brb");
    personal.note_kept("brb");
    let c = corrector_with(&["bra", "orb"], personal);
    let got = correct(&c, "brb");
    assert_eq!(got.primary, "brb");
    assert!(!got.applied);
}

/// Repeated use with nothing against it also earns the veto.
#[test]
fn a_word_typed_often_and_never_undone_is_never_clobbered() {
    let mut personal = Personalization::new();
    for _ in 0..3 {
        personal.observe("brb");
    }
    let c = corrector_with(&["bra", "orb"], personal);
    assert!(!correct(&c, "brb").applied);
}

/// Standing is losable: a word the user keeps fixing themselves never
/// graduates, however often it is typed. This is the case a plain occurrence
/// threshold gets wrong.
#[test]
fn a_habitual_typo_the_user_keeps_fixing_stays_correctable() {
    let mut personal = Personalization::new();
    for _ in 0..10 {
        personal.observe("brb");
        personal.note_rejected("brb");
    }
    let c = corrector_with(&["bra", "orb"], personal);
    assert!(correct(&c, "brb").applied);
}

/// Regression, BR-12: an explicit dictionary addition still wins absolutely,
/// with no observations at all behind it. BR-77 must not weaken this.
#[test]
fn an_explicitly_added_word_is_never_clobbered_without_being_typed() {
    let mut personal = Personalization::new();
    personal.whitelist("brb");
    let c = corrector_with(&["bra", "orb"], personal);
    assert!(!correct(&c, "brb").applied);
}

/// A word with no fuzzy neighbour is unchanged whatever its standing — losing
/// the veto only matters where a correction actually exists.
#[test]
fn a_word_with_no_neighbour_is_unchanged_even_though_it_is_only_seen() {
    let mut personal = Personalization::new();
    personal.observe("qqzzxx");
    let c = corrector_with(&["bra", "orb"], personal);
    assert!(!correct(&c, "qqzzxx").applied);
}

// --- BR-18 validity spans every active language ---------------------------

#[test]
fn a_word_valid_only_in_a_second_active_language_is_not_corrected() {
    // The fuzzy dictionary is English and does NOT contain "mundo"; the
    // corrector must still leave it alone because Portuguese — the *second*
    // active language — recognises it (BR-18: all active languages count).
    let both = LocaleManager::new(vec![
        (LangId::new("en"), dict(&["hello", "world"])),
        (LangId::new("pt"), dict(&["mundo", "olph"])),
    ])
    .expect("valid active set");
    let c = NoClobberCorrector::new(
        vec![pack("en", &["hello", "world"])],
        Personalization::new(),
        both,
        mom("en"),
    );
    let got = correct(&c, "mundo");
    assert_eq!(got.primary, "mundo");
    assert!(!got.applied);
}

// --- correction path: only a non-word is corrected ------------------------

#[test]
fn a_non_word_is_corrected_to_its_best_neighbour_with_the_rest_as_alternatives() {
    // "zat" is a non-word one substitution from each of "bat"/"cat"/"hat";
    // lexicographic order makes "bat" the primary and the rest alternatives.
    let c = corrector_over(&["bat", "cat", "hat"]);
    let got = correct(&c, "zat");
    assert!(got.applied);
    assert_eq!(got.primary, "bat");
    assert_eq!(got.alternatives, ["cat", "hat"]);
}

#[test]
fn a_non_word_with_a_single_neighbour_has_no_alternatives() {
    let c = corrector_over(&["cat"]);
    let got = correct(&c, "caz");
    assert!(got.applied);
    assert_eq!(got.primary, "cat");
    assert!(got.alternatives.is_empty());
    assert_ne!(got.primary, "caz");
}

#[test]
fn a_non_word_with_no_neighbours_is_left_unchanged() {
    // "qqqq" is far from every dictionary word: nothing to offer, so the
    // token is returned as typed (no-clobber even for a non-word).
    let c = corrector_over(&["cat", "dog"]);
    let got = correct(&c, "qqqq");
    assert_eq!(got.primary, "qqqq");
    assert!(!got.applied);
    assert!(got.alternatives.is_empty());
}

#[test]
fn an_empty_token_is_returned_unchanged() {
    // An empty token has no word to correct; it must not be turned into a
    // single-letter dictionary word via fuzzy insertion.
    let c = corrector_over(&["a", "i"]);
    let got = correct(&c, "");
    assert_eq!(got.primary, "");
    assert!(!got.applied);
    assert!(got.alternatives.is_empty());
}

#[test]
fn a_capitalized_valid_word_is_not_clobbered() {
    // "Cat" is "cat" capitalized — a word the user clearly intended. Case-
    // insensitive validity keeps it unchanged (BR-12); without it, "Cat"
    // would be "corrected" to a lowercase neighbour.
    let c = corrector_over(&["cat", "cot", "cut"]);
    let got = correct(&c, "Cat");
    assert_eq!(got.primary, "Cat");
    assert!(!got.applied);
    assert!(got.alternatives.is_empty());
}

#[test]
fn debug_is_implemented() {
    // missing_debug_implementations is a workspace lint; prove Debug renders.
    let c = corrector_over(&["cat"]);
    assert!(format!("{c:?}").contains("NoClobberCorrector"));
}

// --- assess(): surfacing the winner's confidence for the gate ------------

#[test]
fn assess_reports_no_available_correction_for_a_known_word() {
    let c = corrector_over(&["hello"]);
    let a = c.assess(
        &token("hello"),
        &TypingContext::default(),
        &DeviceHints::default(),
    );
    assert!(a.available.is_none());
    assert!(!a.correction.applied);
}

#[test]
fn assess_reports_the_winner_and_a_finite_confidence_for_a_typo() {
    let c = corrector_over(&["cat", "hat", "bat"]);
    let a = c.assess(
        &token("xat"),
        &TypingContext::default(),
        &DeviceHints::default(),
    );
    let av = a.available.expect("a correction is available");
    assert_eq!(av.winner, "cat");
    assert!(av.winner_confidence.is_finite());
    assert_eq!(av.edit_distance, 1);
}

// --- MANDATORY property test (ARCH §8): the BR-12 no-clobber invariant -----

proptest! {
    /// BR-12 headline invariant: for *any* word present in the dictionary,
    /// `correct` returns it UNCHANGED with `applied == false` and no
    /// alternatives — a real word is never clobbered, whatever it is.
    #[test]
    fn dictionary_words_are_never_clobbered(
        words in prop::collection::btree_set("[a-z]{1,8}", 1..12),
    ) {
        // A `btree_set` yields ASCII-lowercase words in sorted (byte) order,
        // exactly the contract `from_sorted_words` requires.
        let sorted: Vec<String> = words.iter().cloned().collect();
        let dictionary = Dictionary::from_sorted_words(&sorted).expect("btree_set is sorted");
        let rank = sorted
            .iter()
            .enumerate()
            .map(|(i, w)| (w.clone(), i as u32))
            .collect();
        let corrector = NoClobberCorrector::new(
            vec![LexiconPack { lang: "xx".to_owned(), dict: dictionary, rank }],
            Personalization::new(),
            locales("xx", &[]),
            mom("xx"),
        );
        for word in &sorted {
            let got =
                corrector.correct(&token(word), &TypingContext::default(), &DeviceHints::default());
            prop_assert_eq!(&got.primary, word);
            prop_assert!(!got.applied);
            prop_assert!(got.alternatives.is_empty());
        }
    }

    /// The same no-clobber guarantee via personalization: any whitelisted
    /// word is returned unchanged, even against a dictionary that could
    /// otherwise suggest neighbours.
    #[test]
    fn whitelisted_words_are_never_clobbered(
        words in prop::collection::btree_set("[a-z]{1,8}", 1..12),
    ) {
        let mut personal = Personalization::new();
        for word in &words {
            personal.whitelist(word);
        }
        let corrector = NoClobberCorrector::new(
            vec![pack("xx", &["cat", "cot", "dog"])],
            personal,
            locales("xx", &[]),
            mom("xx"),
        );
        for word in &words {
            let got =
                corrector.correct(&token(word), &TypingContext::default(), &DeviceHints::default());
            prop_assert_eq!(&got.primary, word);
            prop_assert!(!got.applied);
            prop_assert!(got.alternatives.is_empty());
        }
    }
}
