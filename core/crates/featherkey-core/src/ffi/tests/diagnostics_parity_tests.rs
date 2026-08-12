//! FFI parity tests for opt-in diagnostics (BR-60, BR-61). Split out of
//! `ffi/tests.rs` to keep that file under the fitness gate's 500-line cap;
//! still `crate::ffi::tests::diagnostics_parity_tests` for module-path
//! purposes, so `super::super::*` resolves exactly as an inline module would.

use super::super::*;

fn minimal_core() -> std::sync::Arc<KeyboardCore> {
    let dir = tempfile::tempdir().expect("tempdir");
    KeyboardCore::open(
        dir.path()
            .join("diagnostics.redb")
            .to_string_lossy()
            .into_owned(),
        vec![7u8; 32],
        vec![LanguagePack {
            tag: "en".into(),
            words: vec!["hello".into()],
            proper: vec![],
        }],
    )
    .expect("open")
}

#[test]
fn ffi_diagnostics_are_disabled_by_default() {
    // BR-21: no collection without explicit opt-in.
    let core = minimal_core();
    assert!(core.diagnostics_snapshot().is_empty());
}

#[test]
fn ffi_enabling_diagnostics_starts_recording_at_a_real_seam() {
    let core = minimal_core();
    core.set_diagnostics_enabled(true);
    core.use_numeric_layout();
    let snap = core.diagnostics_snapshot();
    assert_eq!(snap.len(), 1);
    assert_eq!(snap[0].code, "LayoutSwitched");
    // A millisecond timestamp crossed the FFI, not user text.
    assert!(snap[0].at_millis >= 0);
}

#[test]
fn ffi_disabling_diagnostics_clears_the_buffer() {
    // BR-22: withdrawing consent removes what was collected, not just what
    // would come next.
    let core = minimal_core();
    core.set_diagnostics_enabled(true);
    core.use_numeric_layout();
    assert_eq!(core.diagnostics_snapshot().len(), 1);
    core.set_diagnostics_enabled(false);
    assert!(core.diagnostics_snapshot().is_empty());
}
