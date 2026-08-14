//! Ported one-for-one from the Kotlin `CorrectionDetectorTest`, which was the
//! only written specification of these rules. Test names and the reasoning in
//! their comments are kept so the port is checkable against its source.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{CorrectionDetector, CorrectionSignal, Outcome};

// --- Revert after autocorrect ---------------------------------------------

#[test]
fn revert_after_autocorrect_is_detected() {
    let mut d = CorrectionDetector::default();
    d.on_autocorrect("teh", "the");
    assert_eq!(
        d.on_backspace_undo(),
        Some(CorrectionSignal::RevertAfterAutocorrect { word: "teh".into() })
    );
}

#[test]
fn backspace_without_a_preceding_autocorrect_emits_nothing() {
    let mut d = CorrectionDetector::default();
    assert_eq!(d.on_backspace_undo(), None);
}

#[test]
fn revert_fires_only_immediately_after_the_autocorrect() {
    let mut d = CorrectionDetector::default();
    d.on_autocorrect("teh", "the");
    // Any intervening event clears the 1-slot lookback.
    d.on_suggestion_picked("ca", 0, "cat");
    assert_eq!(d.on_backspace_undo(), None);
}

#[test]
fn revert_is_a_one_shot_signal() {
    let mut d = CorrectionDetector::default();
    d.on_autocorrect("teh", "the");
    assert!(d.on_backspace_undo().is_some());
    // A second backspace has no pending autocorrect to undo.
    assert_eq!(d.on_backspace_undo(), None);
}

// --- Lower-ranked pick -----------------------------------------------------

#[test]
fn lower_ranked_pick_reports_prefix_and_word() {
    let mut d = CorrectionDetector::default();
    assert_eq!(
        d.on_suggestion_picked("te", 1, "teh"),
        Some(CorrectionSignal::LowerRankedPick {
            prefix: "te".into(),
            picked: "teh".into(),
        })
    );
}

#[test]
fn top_pick_emits_no_signal() {
    let mut d = CorrectionDetector::default();
    assert_eq!(d.on_suggestion_picked("te", 0, "the"), None);
}

#[test]
fn deeper_picks_still_report() {
    let mut d = CorrectionDetector::default();
    assert_eq!(
        d.on_suggestion_picked("ca", 3, "casa"),
        Some(CorrectionSignal::LowerRankedPick {
            prefix: "ca".into(),
            picked: "casa".into(),
        })
    );
}

/// A negative index cannot occur in Kotlin (`Int` from a list position) but can
/// arrive over the FFI, where `i32` is used deliberately so Java can call it.
/// It must read as "not a lower-ranked pick", never panic or wrap.
#[test]
fn a_negative_pick_index_emits_no_signal() {
    let mut d = CorrectionDetector::default();
    assert_eq!(d.on_suggestion_picked("te", -1, "the"), None);
}

// --- Delete-retype ---------------------------------------------------------

#[test]
fn delete_retype_reports_the_old_word() {
    let mut d = CorrectionDetector::default();
    assert_eq!(
        d.on_delete_retype("recieve"),
        CorrectionSignal::DeleteRetype {
            word: "recieve".into()
        }
    );
}

// --- The lookback is exactly one slot --------------------------------------

#[test]
fn a_pick_clears_a_pending_autocorrect() {
    let mut d = CorrectionDetector::default();
    d.on_autocorrect("teh", "the");
    d.on_suggestion_picked("te", 1, "teh");
    assert_eq!(d.on_backspace_undo(), None);
}

#[test]
fn a_delete_retype_clears_a_pending_autocorrect() {
    let mut d = CorrectionDetector::default();
    d.on_autocorrect("teh", "the");
    d.on_delete_retype("the");
    assert_eq!(d.on_backspace_undo(), None);
}

#[test]
fn reset_clears_a_pending_autocorrect() {
    let mut d = CorrectionDetector::default();
    d.on_autocorrect("teh", "the");
    // The service calls reset() on any intervening event (a typed character, an
    // uncorrected word commit, a newline) so a later backspace is not a revert.
    d.reset();
    assert_eq!(d.on_backspace_undo(), None);
}

#[test]
fn reset_is_idempotent_with_no_pending_autocorrect() {
    let mut d = CorrectionDetector::default();
    d.reset();
    assert_eq!(d.on_backspace_undo(), None);
}

// --- Kept: a boundary/intervening edit after an unreverted autocorrect ------

#[test]
fn an_intervening_edit_after_an_autocorrect_is_a_kept_signal() {
    let mut d = CorrectionDetector::default();
    d.on_autocorrect("teh", "the");
    // The user typed on / hit a boundary instead of reverting: the correction
    // survived — reset (the intervening-edit hook) reports it as Kept.
    assert_eq!(d.reset(), Some(Outcome::Kept));
}

#[test]
fn reset_without_a_pending_autocorrect_reports_nothing() {
    let mut d = CorrectionDetector::default();
    assert_eq!(d.reset(), None);
}

#[test]
fn a_reverted_autocorrect_does_not_also_report_kept() {
    let mut d = CorrectionDetector::default();
    d.on_autocorrect("teh", "the");
    assert!(d.on_backspace_undo().is_some());
    // The slot was consumed by the revert, so a following intervening edit is
    // not a second (contradictory) Kept signal for the same autocorrect.
    assert_eq!(d.reset(), None);
}

#[test]
fn kept_is_a_one_shot_signal() {
    let mut d = CorrectionDetector::default();
    d.on_autocorrect("teh", "the");
    assert_eq!(d.reset(), Some(Outcome::Kept));
    assert_eq!(d.reset(), None);
}

#[test]
fn a_next_word_pick_after_an_autocorrect_still_surfaces_kept() {
    // BR-10 next-word flow: "teh " autocorrects to "the " (arms the lookback),
    // then the user taps a next-word suggestion before typing anything. The
    // service routes that pick's intervening edit through reset() FIRST, so the
    // survived autocorrect is reported KEPT and is not swallowed by the pick.
    let mut d = CorrectionDetector::default();
    d.on_autocorrect("teh", "the");
    assert_eq!(d.reset(), Some(Outcome::Kept)); // the service's pre-pick hook
                                                // on_suggestion_picked then finds no pending autocorrect left to consume.
    assert_eq!(d.on_suggestion_picked("", 0, "cat"), None);
}

// --- Reached: the user manually lands on a withheld correction -------------

#[test]
fn reaching_the_withheld_word_is_a_reached_signal() {
    let mut d = CorrectionDetector::default();
    d.note_withheld("cat"); // core withheld "cat" for a weak "xat"
    assert_eq!(d.on_manual_word("cat"), Some(Outcome::Reached));
    d.note_withheld("cat");
    assert_eq!(d.on_manual_word("dog"), None); // different word -> no signal
}

#[test]
fn a_manual_word_with_no_withheld_note_is_not_reached() {
    let mut d = CorrectionDetector::default();
    assert_eq!(d.on_manual_word("cat"), None);
}

#[test]
fn reached_is_a_one_shot_signal() {
    let mut d = CorrectionDetector::default();
    d.note_withheld("cat");
    assert_eq!(d.on_manual_word("cat"), Some(Outcome::Reached));
    // The counterfactual is consumed: a second landing is not a second signal.
    assert_eq!(d.on_manual_word("cat"), None);
}

#[test]
fn a_non_matching_manual_word_leaves_the_withheld_note_intact() {
    let mut d = CorrectionDetector::default();
    d.note_withheld("cat");
    // The weak word's own boundary self-check (shielded) does not expire the
    // note, so the immediately-following delete-then-retype reach still fires.
    assert_eq!(d.on_manual_word("xat"), None);
    assert_eq!(d.on_manual_word("cat"), Some(Outcome::Reached));
}

#[test]
fn a_withheld_note_does_not_fire_reached_after_an_intervening_word() {
    // Mirrors the service: the boundary that typed the weak word "xat" both
    // notes the withheld "cat" AND self-checks it (shielded, so the note
    // survives). But if the user then commits an UNRELATED word instead of
    // reaching "cat", the note expires — so typing "cat" a sentence later is
    // NOT a false REACHED (bounded lifetime: BR-26/gate-quality safety).
    let mut d = CorrectionDetector::default();
    d.note_withheld("cat");
    assert_eq!(d.on_manual_word("xat"), None); // same-commit self-check, note kept
    assert_eq!(d.on_manual_word("dog"), None); // an intervening word — expires it
    assert_eq!(d.on_manual_word("cat"), None); // reached late: must NOT be Reached
}

#[test]
fn clear_drops_a_pending_autocorrect_and_a_withheld_note() {
    // A hard field boundary (onStartInput) must leak no correction judgment.
    let mut d = CorrectionDetector::default();
    d.on_autocorrect("teh", "the");
    d.note_withheld("cat");
    d.clear();
    assert_eq!(d.on_backspace_undo(), None); // no revert leaks into the new field
    assert_eq!(d.on_manual_word("cat"), None); // no reach leaks into the new field
}

// --- Bounding the withheld note beyond the immediately-following commit ----
//
// on_manual_word already expires a stale note when the NEXT event IS a checked
// manual word. But a swipe, a symbol/emoji, a whole-word delete-retype, a
// newline, or a DIFFERENT word's own autocorrect never call it at all, so none
// of them used to expire the note — it could survive indefinitely and fire a
// stale Reached when the user later, unrelatedly, typed the withheld word.
// expire_withheld is the seam the service routes those events through.

#[test]
fn expire_withheld_drops_a_stale_note_without_a_signal() {
    let mut d = CorrectionDetector::default();
    d.note_withheld("cat");
    assert_eq!(d.on_manual_word("xat"), None); // same-commit self-check: note kept
    d.expire_withheld();
    assert_eq!(d.on_manual_word("cat"), None); // reached late, unrelated
}

#[test]
fn expire_withheld_does_not_block_an_immediate_same_window_reach() {
    let mut d = CorrectionDetector::default();
    d.note_withheld("cat");
    assert_eq!(d.on_manual_word("xat"), None); // same-commit self-check: note kept
                                               // No intervening non-manual-word event happened: the immediately-following
                                               // manual landing on "cat" (delete-then-retype in the same window) still
                                               // reaches — expire_withheld is never called on this path.
    assert_eq!(d.on_manual_word("cat"), Some(Outcome::Reached));
}

#[test]
fn expire_withheld_is_idempotent_with_no_pending_note() {
    let mut d = CorrectionDetector::default();
    d.expire_withheld(); // nothing to drop
    assert_eq!(d.on_manual_word("cat"), None);
}

#[test]
fn expire_withheld_does_not_touch_a_pending_autocorrect() {
    // expire_withheld is the withheld-note-only half of clear(); it must not
    // also drop the unrelated one-slot revert lookback.
    let mut d = CorrectionDetector::default();
    d.on_autocorrect("teh", "the");
    d.expire_withheld();
    assert_eq!(
        d.on_backspace_undo(),
        Some(CorrectionSignal::RevertAfterAutocorrect { word: "teh".into() })
    );
}
