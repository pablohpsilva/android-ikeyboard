//! Unit tests for `ffi/shift.rs`.
//!
//! The transitions themselves are pinned in `featherkey-smart-typing`; what is
//! tested here is the boundary — that each exported method reaches the pure
//! function, and that the sentinel and negative gaps survive the crossing.

use super::super::*;

fn core_en() -> std::sync::Arc<KeyboardCore> {
    let dir = tempfile::tempdir().expect("tempdir");
    KeyboardCore::open(
        dir.path().join("shift.redb").to_string_lossy().into_owned(),
        vec![7u8; 32],
        vec![LanguagePack {
            tag: "en".into(),
            words: vec!["cat".into()],
            proper: vec![],
        }],
    )
    .expect("open")
}

#[test]
fn a_lone_tap_arms_the_one_shot() {
    let c = core_en();
    assert_eq!(
        c.shift_on_tap(FfiShiftMode::Off, i64::MAX),
        FfiShiftMode::OneShot
    );
}

#[test]
fn two_quick_taps_lock() {
    let c = core_en();
    assert_eq!(
        c.shift_on_tap(FfiShiftMode::OneShot, 120),
        FfiShiftMode::Locked
    );
}

#[test]
fn a_third_tap_releases_the_lock() {
    let c = core_en();
    assert_eq!(c.shift_on_tap(FfiShiftMode::Locked, 50), FfiShiftMode::Off);
}

/// The shell passes `Long.MAX_VALUE` for "no shift tap preceded this one". It
/// must not wrap into the 300 ms lock window.
#[test]
fn the_no_prior_tap_sentinel_never_locks() {
    let c = core_en();
    assert_eq!(
        c.shift_on_tap(FfiShiftMode::Off, i64::MAX),
        FfiShiftMode::OneShot
    );
    assert_eq!(
        c.shift_on_tap(FfiShiftMode::OneShot, i64::MAX),
        FfiShiftMode::Off
    );
}

/// A negative gap means the clock went backwards. Locking on that would be a
/// surprise, so it reads as "long ago" — and must never panic or wrap into a
/// small positive number.
#[test]
fn a_negative_gap_reads_as_long_ago_rather_than_a_double_tap() {
    let c = core_en();
    assert_eq!(c.shift_on_tap(FfiShiftMode::Off, -1), FfiShiftMode::OneShot);
    assert_eq!(
        c.shift_on_tap(FfiShiftMode::OneShot, i64::MIN),
        FfiShiftMode::Off
    );
}

#[test]
fn a_letter_spends_a_one_shot_but_not_the_lock() {
    let c = core_en();
    assert_eq!(
        c.shift_after_letter(FfiShiftMode::OneShot),
        FfiShiftMode::Off
    );
    assert_eq!(
        c.shift_after_letter(FfiShiftMode::Locked),
        FfiShiftMode::Locked
    );
    assert_eq!(c.shift_after_letter(FfiShiftMode::Off), FfiShiftMode::Off);
}

#[test]
fn auto_caps_is_inert_under_the_lock() {
    let c = core_en();
    assert_eq!(
        c.shift_after_auto_caps(FfiShiftMode::Locked, false),
        FfiShiftMode::Locked
    );
    assert_eq!(
        c.shift_after_auto_caps(FfiShiftMode::Off, true),
        FfiShiftMode::OneShot
    );
    assert_eq!(
        c.shift_after_auto_caps(FfiShiftMode::OneShot, false),
        FfiShiftMode::Off
    );
}

/// The transitions are pure, so nothing about them may depend on core state —
/// two cores must answer identically for the same input.
#[test]
fn the_transitions_are_stateless() {
    let a = core_en();
    let b = core_en();
    a.shift_on_tap(FfiShiftMode::Off, 10);
    assert_eq!(
        a.shift_on_tap(FfiShiftMode::Off, i64::MAX),
        b.shift_on_tap(FfiShiftMode::Off, i64::MAX)
    );
}
