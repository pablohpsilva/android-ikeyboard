//! Autocorrect against the **real bundled lexicons**, in a real multilingual
//! configuration (BR-12, BR-18).
//!
//! Every other autocorrect test in this workspace builds a toy lexicon of two to
//! four words, and almost all use a single language — which is therefore always
//! the primary one and always momentum-warm. Two shipped defects were invisible
//! at that scale:
//!
//! * a 4-word lexicon has almost no prefixes for the no-clobber veto to trip on,
//!   so nobody noticed the veto fired for a token that merely *prefixed* a word;
//! * a single-language fixture never has a winner in a language the user has not
//!   been observed writing, so nobody noticed such a winner scores
//!   `ln(momentum FLOOR) = -3.0` and can never clear `AUTOCORRECT_FLOOR`.
//!
//! This suite loads the assets the app actually ships, in the language order of
//! the device that reported the bug (Lëtzebuergesch primary, then English,
//! Portuguese, German, French). It is the only test in the workspace that failed
//! before the fix.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use featherkey_core::FeatherKeyCore;

/// The bundled lexicons, relative to this crate's manifest. Resolved from
/// `CARGO_MANIFEST_DIR` rather than the process working directory so the path
/// cannot silently resolve somewhere else depending on how the test is invoked.
const LEX_REL: &str = "../../../apps/android/ime-service/src/main/assets/lexicons";

/// One shipped lexicon as `(tag, words)` in bundled (frequency) order.
///
/// A missing file **fails** rather than skips: a regression test that quietly
/// skips when its fixture disappears is the exact failure mode this suite exists
/// to prevent.
fn lexicon(tag: &str) -> (String, Vec<String>) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(LEX_REL)
        .join(format!("{tag}.txt"));
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("bundled lexicon {} is required: {e}", path.display()));
    let words = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    (tag.to_owned(), words)
}

/// The reporting device: five concurrently active languages, `lb` primary.
fn device_core() -> FeatherKeyCore {
    FeatherKeyCore::new(
        ["lb", "en", "pt", "de", "fr"]
            .iter()
            .map(|t| lexicon(t))
            .collect(),
    )
    .expect("core")
}

#[test]
fn a_prefix_of_a_word_in_another_language_is_still_corrected() {
    // "teh" is a word in no active language, but it prefixes lb "teheran".
    // `LocaleManager::detect` scores prefix breadth on purpose (ADR-10, so an
    // in-progress token can be attributed to a language) — but a prefix is not a
    // word, and using detect as a validity oracle vetoed this correction (BR-12).
    let mut core = device_core();
    core.observe_language(vec!["en".into()]); // one English word: en is warm
    let got = core.choose_correction("teh", &[], vec![]).expect("ok");
    assert!(got.applied, "a prefix is not a word: {got:?}");
    assert_eq!(got.primary, "the");
}

#[test]
fn a_typo_in_a_non_primary_language_is_corrected_once_that_language_is_observed() {
    // The winner "receive" is English while the primary language is lb. Its
    // score carries `ln(momentum.weight_of("en"))`; once en has been observed
    // that term is ~0 and the winner clears AUTOCORRECT_FLOOR comfortably.
    let mut core = device_core();
    core.observe_language(vec!["en".into()]);
    let got = core.choose_correction("recieve", &[], vec![]).expect("ok");
    assert!(got.applied, "expected a correction, got {got:?}");
    assert_eq!(got.primary, "receive");
}

#[test]
fn an_unobserved_language_withholds_rather_than_applies() {
    // Pins the mechanism rather than leaving it accidental: with momentum never
    // observed, en sits at FLOOR (0.05) and ln(0.05) = -3.0 puts the winner
    // ~2.6 below the floor — further than the gate's bounded ±1.5 residual can
    // ever reach. This is *why* the shell must observe momentum independently of
    // the learning-consent switch; if this test ever starts failing, that
    // coupling has changed and the shell gate should be revisited.
    let mut core = device_core();
    let got = core.choose_correction("recieve", &[], vec![]).expect("ok");
    assert!(!got.applied);
    assert_eq!(got.withheld.as_deref(), Some("receive"));
}

#[test]
fn a_real_word_in_any_active_language_is_never_clobbered() {
    // The control for the fix. Narrowing validity from "detect says something"
    // to "exactly present in some active lexicon" must not narrow it too far:
    // "adn" is real French (ADN = DNA) and "mundo" real Portuguese, neither in
    // the primary language. Both keep their BR-12/BR-18 veto.
    let mut core = device_core();
    for w in ["adn", "mundo"] {
        let got = core.choose_correction(w, &[], vec![]).expect("ok");
        assert!(!got.applied, "{w} is a real word: {got:?}");
        assert_eq!(got.primary, w);
    }
}
