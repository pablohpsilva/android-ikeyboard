//! Executable form of features/autocorrect.feature — exercises the public
//! `AutoCorrect` surface across the crate boundary (BR-12, BR-18).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use featherkey_autocorrect::{LexiconPack, NoClobberCorrector};
use featherkey_contracts::{AutoCorrect, DeviceHints, Token, TypingContext};
use featherkey_dictionary::Dictionary;
use featherkey_language_momentum::Momentum;
use featherkey_locale_manager::{LangId, LocaleManager};
use featherkey_personalization::Personalization;

fn dict(words: &[&str]) -> Dictionary {
    Dictionary::from_sorted_words(words.iter().copied()).expect("fixture is sorted")
}

/// Background: an English fuzzy dictionary with English and Portuguese both
/// active. "cat"/"cot"/"hat" are English words; "mundo" is Portuguese only.
fn corrector() -> NoClobberCorrector {
    let active = LocaleManager::new(vec![
        (LangId::new("en"), dict(&["cat", "cot", "hat"])),
        (LangId::new("pt"), dict(&["mundo", "olph"])),
    ])
    .expect("valid active set");
    let words = ["cat", "cot", "hat"];
    let pack = LexiconPack {
        lang: "en".to_owned(),
        dict: dict(&words),
        rank: words
            .iter()
            .enumerate()
            .map(|(i, w)| ((*w).to_owned(), i as u32))
            .collect(),
    };
    NoClobberCorrector::new(
        vec![pack],
        Personalization::new(),
        active,
        Momentum::new("en", &["en".to_owned(), "pt".to_owned()]),
    )
}

fn correct(text: &str) -> featherkey_contracts::Correction {
    corrector().correct(
        &Token {
            text: text.to_owned(),
        },
        &TypingContext::default(),
        &DeviceHints::default(),
    )
}

#[test]
fn br12_a_real_word_is_returned_unchanged() {
    let got = correct("cat");
    assert_eq!(got.primary, "cat");
    assert!(!got.applied);
    assert!(got.alternatives.is_empty());
}

#[test]
fn br18_a_word_from_a_second_active_language_is_not_corrected() {
    // "mundo" is absent from the English fuzzy dictionary but valid in the
    // second active language, so BR-12 still protects it (BR-18).
    let got = correct("mundo");
    assert_eq!(got.primary, "mundo");
    assert!(!got.applied);
}

#[test]
fn br12_a_non_word_is_offered_correction_candidates() {
    // "cxt" is no language's word; it is one edit from both "cat" and "cot".
    let got = correct("cxt");
    assert!(got.applied);
    assert_eq!(got.primary, "cat");
    assert_eq!(got.alternatives, ["cot"]);
    assert_ne!(got.primary, "cxt");
}

#[test]
fn br12_a_non_word_with_no_neighbours_is_left_untouched() {
    let got = correct("qqqq");
    assert_eq!(got.primary, "qqqq");
    assert!(!got.applied);
}

#[test]
fn br12_a_whitelisted_word_is_never_clobbered() {
    let active = LocaleManager::new(vec![(LangId::new("en"), dict(&["acne", "acre"]))])
        .expect("valid active set");
    let mut personal = Personalization::new();
    personal.whitelist("acme");
    let words = ["acne", "acre"];
    let c = NoClobberCorrector::new(
        vec![LexiconPack {
            lang: "en".to_owned(),
            dict: dict(&words),
            rank: words
                .iter()
                .enumerate()
                .map(|(i, w)| ((*w).to_owned(), i as u32))
                .collect(),
        }],
        personal,
        active,
        Momentum::new("en", &["en".to_owned()]),
    );
    let got = c.correct(
        &Token {
            text: "acme".to_owned(),
        },
        &TypingContext::default(),
        &DeviceHints::default(),
    );
    assert_eq!(got.primary, "acme");
    assert!(!got.applied);
}

// --- validity is exact membership, not language attribution (BR-12/BR-18) ----

/// A pack from words in **frequency order** (rank = input position), byte-sorted
/// for the fst — the shape `build_packs` produces from the bundled assets.
fn pack(tag: &str, words: &[&str]) -> LexiconPack {
    let rank = words
        .iter()
        .enumerate()
        .map(|(i, w)| ((*w).to_owned(), i as u32))
        .collect();
    let mut sorted: Vec<&str> = words.to_vec();
    sorted.sort_unstable();
    LexiconPack {
        lang: tag.to_owned(),
        dict: dict(&sorted),
        rank,
    }
}

fn tok(text: &str) -> Token {
    Token {
        text: text.to_owned(),
    }
}

#[test]
fn br12_a_typo_that_only_prefixes_a_word_in_another_language_is_corrected() {
    // "teh" is a word in no active language, but it prefixes lb "teheran".
    // A prefix is not a word, so the no-clobber veto must not fire.
    // ("the" is a transposition of "teh": a genuine edit-distance-1 neighbour.)
    let locales = LocaleManager::new(vec![
        (LangId::new("en"), dict(&["ten", "the"])),
        (LangId::new("lb"), dict(&["teheran"])),
    ])
    .expect("valid active set");
    let c = NoClobberCorrector::new(
        vec![pack("en", &["the", "ten"])],
        Personalization::new(),
        locales,
        Momentum::new("en", &["en".to_owned(), "lb".to_owned()]),
    );
    let got = c.correct(
        &tok("teh"),
        &TypingContext::default(),
        &DeviceHints::default(),
    );
    assert!(got.applied, "a prefix is not a word: {got:?}");
    assert_eq!(got.primary, "the");
}

#[test]
fn br18_an_exact_word_in_a_non_pack_language_is_still_never_clobbered() {
    // The control: narrowing validity to exact membership must not narrow it too
    // far. "adn" is a real French word (ADN = DNA) present only in the locale
    // set, not in the correcting pack — it keeps its veto.
    let locales = LocaleManager::new(vec![
        (LangId::new("en"), dict(&["ad", "and"])),
        (LangId::new("fr"), dict(&["adn"])),
    ])
    .expect("valid active set");
    let c = NoClobberCorrector::new(
        vec![pack("en", &["and", "ad"])],
        Personalization::new(),
        locales,
        Momentum::new("en", &["en".to_owned(), "fr".to_owned()]),
    );
    let got = c.correct(
        &tok("adn"),
        &TypingContext::default(),
        &DeviceHints::default(),
    );
    assert!(
        !got.applied,
        "a real word in any active language is intended"
    );
    assert_eq!(got.primary, "adn");
}
