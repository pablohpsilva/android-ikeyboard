//! Dispute counters fed from correction behaviour (BR-77).
//!
//! A child module of `learn::tests` so that file stays under the 500-line
//! fitness limit; the parent's fixtures are in scope through `use super::*`.

use super::*;
/// A typo one substitution from `correction_core()`'s "cat". The revert tests
/// below are meaningless unless the fixture really produces a correction —
/// `observe_autocorrect_outcome` returns early when `last_correction` is
/// `None`, which would make them pass while proving nothing. The first test
/// asserts the correction happened, so the fixture cannot silently rot.
const TYPO: &str = "cst";

#[test]
fn reverting_an_autocorrect_defends_the_word_the_user_typed() {
    let mut core = correction_core();
    let c = core
        .choose_correction(TYPO, &[], no_device())
        .expect("choose_correction");
    assert!(c.applied, "fixture must actually correct {TYPO}");
    core.observe_autocorrect_outcome(AutocorrectOutcome::Reverted, &non_sensitive());
    assert_eq!(core.personalization.kept(TYPO), 1);
}

/// It must promote what the user TYPED, never what the correction proposed.
/// `LastCorrection` held only `winner` before BR-77, which is the wrong word.
#[test]
fn a_revert_never_defends_the_correction_that_was_rejected() {
    let mut core = correction_core();
    let c = core
        .choose_correction(TYPO, &[], no_device())
        .expect("choose_correction");
    core.observe_autocorrect_outcome(AutocorrectOutcome::Reverted, &non_sensitive());
    assert_eq!(core.personalization.kept(&c.primary), 0);
}

/// A correction that was KEPT is not a defence of the typed word — the
/// opposite. Only `Reverted` promotes.
#[test]
fn keeping_a_correction_defends_nothing() {
    let mut core = correction_core();
    let _ = core.choose_correction(TYPO, &[], no_device());
    core.observe_autocorrect_outcome(AutocorrectOutcome::Kept, &non_sensitive());
    assert_eq!(core.personalization.kept(TYPO), 0);
}

#[test]
fn deleting_and_retyping_a_word_rejects_it() {
    let mut core = core();
    core.observe_delete_retype("recieve", &non_sensitive());
    assert_eq!(core.personalization.rejected("recieve"), 1);
}

#[test]
fn picking_a_word_from_the_strip_defends_it() {
    let mut core = core();
    core.observe_strip_pick("tea", "teach", &non_sensitive());
    assert_eq!(core.personalization.kept("teach"), 1);
}

/// BR-26. The gate is already in place on all three paths; this pins that the
/// new writes are INSIDE it and were not accidentally hoisted above.
#[test]
fn nothing_is_recorded_in_a_sensitive_field() {
    let mut core = core();
    core.observe_delete_retype("secret", &sensitive());
    core.observe_strip_pick("sec", "secret", &sensitive());
    assert_eq!(core.personalization.rejected("secret"), 0);
    assert_eq!(core.personalization.kept("secret"), 0);
}

/// A correction attempt with no winner (the BR-12 veto, or simply no candidate)
/// must clear the snapshot. Left stale, the next revert would credit a defence
/// to whatever word was corrected some arbitrary time earlier — handing a
/// permanent veto to a word the user never defended.
#[test]
fn a_revert_after_a_vetoed_word_defends_nothing() {
    let mut core = correction_core();
    let c = core
        .choose_correction(TYPO, &[], no_device())
        .expect("choose_correction");
    assert!(c.applied, "fixture must actually correct {TYPO}");
    // "cat" is in the lexicon, so it is intended and no correction is offered.
    let vetoed = core
        .choose_correction("cat", &[], no_device())
        .expect("choose_correction");
    assert!(!vetoed.applied);
    core.observe_autocorrect_outcome(AutocorrectOutcome::Reverted, &non_sensitive());
    assert_eq!(
        core.personalization.kept(TYPO),
        0,
        "the earlier correction must not be credited by a later, unrelated revert"
    );
    assert_eq!(core.personalization.kept("cat"), 0);
}
