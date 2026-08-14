//! Unit tests for `ffi/correction_events.rs`.
//!
//! The detector's own rules are pinned in `featherkey-correction-events`; what
//! is tested here is the *boundary*: that the nine exported methods reach the
//! core's single detector instance, that the payload enum round-trips, and that
//! state is per-core rather than shared or reset by an unrelated call.

use super::super::*;

fn core_en() -> std::sync::Arc<KeyboardCore> {
    let dir = tempfile::tempdir().expect("tempdir");
    KeyboardCore::open(
        dir.path()
            .join("correction_events.redb")
            .to_string_lossy()
            .into_owned(),
        vec![7u8; 32],
        vec![LanguagePack {
            tag: "en".into(),
            words: vec!["cat".into(), "dog".into(), "the".into()],
            proper: vec![],
        }],
    )
    .expect("open")
}

#[test]
fn a_revert_round_trips_across_the_boundary_with_its_payload() {
    let c = core_en();
    c.correction_on_autocorrect("teh".into(), "the".into());
    assert_eq!(
        c.correction_on_backspace_undo(),
        Some(FfiCorrectionSignal::RevertAfterAutocorrect {
            word: "teh".into()
        })
    );
}

#[test]
fn the_detector_state_is_held_by_the_core_between_calls() {
    // The point of holding it core-side: two separate FFI calls must see one
    // detector. If each call built a fresh one, the lookback would never arm.
    let c = core_en();
    c.correction_on_autocorrect("teh".into(), "the".into());
    assert!(c.correction_on_backspace_undo().is_some());
    // ...and the slot is consumed, so a second call sees nothing.
    assert_eq!(c.correction_on_backspace_undo(), None);
}

#[test]
fn two_cores_do_not_share_a_detector() {
    let a = core_en();
    let b = core_en();
    a.correction_on_autocorrect("teh".into(), "the".into());
    assert_eq!(b.correction_on_backspace_undo(), None);
    assert!(a.correction_on_backspace_undo().is_some());
}

#[test]
fn kept_maps_to_the_shared_outcome_enum() {
    let c = core_en();
    c.correction_on_autocorrect("teh".into(), "the".into());
    assert_eq!(c.correction_reset(), Some(FfiAutocorrectOutcome::Kept));
    assert_eq!(c.correction_reset(), None);
}

#[test]
fn reached_maps_to_the_shared_outcome_enum() {
    let c = core_en();
    c.correction_note_withheld("cat".into());
    assert_eq!(
        c.correction_on_manual_word("cat".into()),
        Some(FfiAutocorrectOutcome::Reached)
    );
}

#[test]
fn a_lower_ranked_pick_carries_both_strings() {
    let c = core_en();
    assert_eq!(
        c.correction_on_suggestion_picked("te".into(), 1, "teh".into()),
        Some(FfiCorrectionSignal::LowerRankedPick {
            prefix: "te".into(),
            picked: "teh".into(),
        })
    );
    assert_eq!(
        c.correction_on_suggestion_picked("te".into(), 0, "the".into()),
        None
    );
}

#[test]
fn a_negative_pick_index_crosses_the_boundary_without_panicking() {
    // `i32` is deliberate so Java can call it (spec §0.1), which makes a
    // negative index reachable here in a way it never was from Kotlin.
    let c = core_en();
    assert_eq!(
        c.correction_on_suggestion_picked("te".into(), -1, "the".into()),
        None
    );
}

#[test]
fn a_delete_retype_always_returns_a_signal() {
    let c = core_en();
    assert_eq!(
        c.correction_on_delete_retype("recieve".into()),
        FfiCorrectionSignal::DeleteRetype {
            word: "recieve".into()
        }
    );
}

#[test]
fn clear_drops_both_lookbacks_at_a_field_boundary() {
    let c = core_en();
    c.correction_on_autocorrect("teh".into(), "the".into());
    c.correction_note_withheld("cat".into());
    c.correction_clear();
    assert_eq!(c.correction_on_backspace_undo(), None);
    assert_eq!(c.correction_on_manual_word("cat".into()), None);
}

#[test]
fn expire_withheld_bounds_the_reach_window_but_spares_the_revert_slot() {
    let c = core_en();
    c.correction_on_autocorrect("teh".into(), "the".into());
    c.correction_note_withheld("cat".into());
    c.correction_expire_withheld();
    assert_eq!(c.correction_on_manual_word("cat".into()), None);
    // The revert lookback is a separate slot and must survive.
    assert!(c.correction_on_backspace_undo().is_some());
}
