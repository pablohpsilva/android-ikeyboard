//! Unit tests for `ffi/correct.rs` (44.12% line coverage before this file).
//!
//! `choose_correction` was reached by `autocorrect_outcome_tests`; `correct`
//! (the frozen alias — see the note on its signature in `ffi/correct.rs`) and
//! `proper_case` were not reached at all.

use super::super::*;

fn core_en() -> std::sync::Arc<KeyboardCore> {
    // Mirrors `autocorrect_outcome_tests::ffi_core_en`: "xat" is one
    // substitution from the commonest word "cat", well above the gate's floor,
    // so a correction applies even at cold start.
    let dir = tempfile::tempdir().expect("tempdir");
    KeyboardCore::open(
        dir.path()
            .join("correct.redb")
            .to_string_lossy()
            .into_owned(),
        vec![7u8; 32],
        vec![LanguagePack {
            tag: "en".into(),
            words: vec!["bat".into(), "cat".into(), "dog".into(), "hat".into()],
            proper: vec!["Berlin".into()],
        }],
    )
    .expect("open")
}

// ---- the frozen `correct` alias --------------------------------------------

#[test]
fn correct_agrees_with_choose_correction_on_the_same_text() {
    // `correct` exists only so the committed bindings keep resolving; its whole
    // contract is "behaves as choose_correction". Nothing tested that it does.
    let a = core_en();
    let b = core_en();
    let via_alias = a
        .correct("xat".into(), String::new(), String::new())
        .expect("ok");
    let direct = b
        .choose_correction("xat".into(), vec![], vec![])
        .expect("ok");
    assert_eq!(via_alias.primary, direct.primary);
    assert_eq!(via_alias.applied, direct.applied);
    assert_eq!(via_alias.alternatives, direct.alternatives);
    assert_eq!(via_alias.withheld, direct.withheld);
}

#[test]
fn correct_ignores_its_two_frozen_arguments() {
    // `preceding` and `prefix` are dead — their names are frozen for the
    // bindings, not their behaviour. If a future edit started reading them,
    // this catches it.
    let c = core_en();
    let empty = c
        .correct("xat".into(), String::new(), String::new())
        .expect("ok");
    let junk = c
        .correct("xat".into(), "zzz".into(), "qqq".into())
        .expect("ok");
    assert_eq!(empty.primary, junk.primary);
    assert_eq!(empty.applied, junk.applied);
}

#[test]
fn correcting_a_known_word_leaves_it_alone() {
    // BR-12: never replace a word the user clearly intended.
    let c = core_en();
    let got = c
        .choose_correction("cat".into(), vec![], vec![])
        .expect("ok");
    assert_eq!(got.primary, "cat");
    assert!(!got.applied, "a dictionary word needs no correction");
}

#[test]
fn a_device_known_word_is_not_corrected() {
    let c = core_en();
    let got = c
        .choose_correction("zorblat".into(), vec!["zorblat".into()], vec![])
        .expect("ok");
    assert_eq!(
        got.primary, "zorblat",
        "a word the device speller knows must survive"
    );
}

// ---- proper_case -----------------------------------------------------------

#[test]
fn proper_case_returns_the_canonical_spelling_for_a_known_proper_noun() {
    let c = core_en();
    assert_eq!(
        c.proper_case("berlin".into(), false).as_deref(),
        Some("Berlin")
    );
}

#[test]
fn proper_case_returns_none_to_mean_leave_as_typed() {
    // None and Some(same) are different answers across this boundary: None
    // tells the shell not to touch the text at all, which is what keeps the
    // composing region and the undo stack intact.
    let c = core_en();
    assert_eq!(c.proper_case("cat".into(), false), None);
}

#[test]
fn proper_case_handles_an_empty_word_without_panicking() {
    let c = core_en();
    let _ = c.proper_case(String::new(), false);
    let _ = c.proper_case(String::new(), true);
}

#[test]
fn proper_case_declines_at_a_sentence_start_and_defers_to_auto_capitalization() {
    // Deliberate: `ProperCaser::case` returns None whenever is_sentence_start,
    // because the first word of a sentence is auto-capitalization's decision.
    // Two systems both capitalising the same word is how "Berlin" becomes
    // double-handled; this pins which one owns the position.
    let c = core_en();
    assert_eq!(c.proper_case("berlin".into(), true), None);
    assert_eq!(
        c.proper_case("berlin".into(), false).as_deref(),
        Some("Berlin"),
        "mid-sentence is where proper-noun casing does apply (BR-69)"
    );
}
