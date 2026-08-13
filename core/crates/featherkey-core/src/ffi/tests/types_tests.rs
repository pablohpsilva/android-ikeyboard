//! Unit tests for `ffi/ffi_types.rs` (43.40% line coverage before this file)
//! and for `ffi/lifecycle.rs`'s error paths.
//!
//! These are the pure boundary conversions — no core needed for most of them.
//! They exist because the portable-subset rules in spec §0.1 are *encoded as
//! saturating conversions*, and a saturation that silently becomes a wrapping
//! cast is invisible to the compiler and to every integration test.

use super::super::*;

// ---- FfiError conversions --------------------------------------------------

#[test]
fn every_core_error_maps_to_its_own_ffi_variant() {
    use crate::FeatherKeyError;
    // A collapsed arm here (two core errors reaching the same FFI value) would
    // make a shell-side diagnosis point at the wrong subsystem.
    assert!(matches!(
        FfiError::from(FeatherKeyError::NoLanguages),
        FfiError::NoLanguages
    ));
    assert!(matches!(
        FfiError::from(FeatherKeyError::Lexicon),
        FfiError::Lexicon
    ));
    assert!(matches!(
        FfiError::from(FeatherKeyError::Locale),
        FfiError::Locale
    ));
    assert!(matches!(
        FfiError::from(FeatherKeyError::EmptyLayout),
        FfiError::EmptyLayout
    ));
    assert!(matches!(
        FfiError::from(FeatherKeyError::TouchModel),
        FfiError::TouchModel
    ));
    assert!(matches!(
        FfiError::from(FeatherKeyError::Store),
        FfiError::Store
    ));
}

#[test]
fn both_edit_errors_deliberately_collapse_to_one_ffi_value() {
    // Documented intent: the distinction is not actionable across the FFI.
    // This pins the decision so a future edit does not "fix" it into two
    // variants and break the committed bindings (ADR-21).
    use featherkey_editing::EditError;
    assert!(matches!(
        FfiError::from(EditError::OutOfBounds),
        FfiError::InvalidOffset
    ));
    assert!(matches!(
        FfiError::from(EditError::NotCharBoundary),
        FfiError::InvalidOffset
    ));
}

#[test]
fn every_ffi_error_renders_a_non_empty_message() {
    // These strings surface in shell diagnostics; an empty one is a dead end.
    for e in [
        FfiError::NoLanguages,
        FfiError::Lexicon,
        FfiError::Locale,
        FfiError::EmptyLayout,
        FfiError::TouchModel,
        FfiError::Store,
        FfiError::BadKeyLength,
        FfiError::StoreOpen,
        FfiError::InvalidOffset,
    ] {
        assert!(!e.to_string().is_empty(), "{e:?} has no message");
    }
}

// ---- record conversions ----------------------------------------------------

#[test]
fn decode_result_maps_best_and_every_candidate() {
    let d = crate::DecodeResult {
        best: Some("e".into()),
        candidates: vec![
            crate::KeyCandidate {
                key: "e".into(),
                confidence: 0.9,
            },
            crate::KeyCandidate {
                key: "r".into(),
                confidence: 0.1,
            },
        ],
    };
    let f = FfiDecode::from(d);
    assert_eq!(f.best.as_deref(), Some("e"));
    assert_eq!(f.candidates.len(), 2);
    assert_eq!(f.candidates[0].key, "e");
    assert!((f.candidates[0].confidence - 0.9).abs() < 1e-6);
    assert_eq!(f.candidates[1].key, "r");
}

#[test]
fn a_decode_with_no_best_key_maps_to_none() {
    let f = FfiDecode::from(crate::DecodeResult {
        best: None,
        candidates: vec![],
    });
    assert!(f.best.is_none());
    assert!(f.candidates.is_empty());
}

#[test]
fn layout_key_maps_every_geometry_field_to_its_own_slot() {
    // Four same-typed f32 fields in a row: a transposition compiles cleanly and
    // would render the whole board wrong.
    let f = FfiKey::from(crate::LayoutKey {
        label: "q".into(),
        x: 1.0,
        y: 2.0,
        width: 3.0,
        height: 4.0,
    });
    assert_eq!(f.label, "q");
    assert!((f.x - 1.0).abs() < 1e-6, "x");
    assert!((f.y - 2.0).abs() < 1e-6, "y");
    assert!((f.width - 3.0).abs() < 1e-6, "width");
    assert!((f.height - 4.0).abs() < 1e-6, "height");
}

#[test]
fn a_lexicon_candidate_keeps_its_source() {
    let c: featherkey_contracts::Candidate = FfiRankCandidate {
        word: "chat".into(),
        lang: "fr".into(),
        source: FfiSource::Lexicon,
        source_rank: 0,
    }
    .into();
    assert_eq!(c.source, featherkey_contracts::Source::Lexicon);
    assert_eq!(c.lang, "fr");
}

#[test]
fn a_negative_source_rank_clamps_to_best_rather_than_wrapping() {
    // `as u32` would turn -1 into 4294967295 — the *worst* rank, exactly
    // inverting the intended "clamp to best".
    let c: featherkey_contracts::Candidate = FfiRankCandidate {
        word: "cat".into(),
        lang: "en".into(),
        source: FfiSource::Device,
        source_rank: -1,
    }
    .into();
    assert_eq!(c.source_rank, 0);
}

// ---- lifecycle error paths -------------------------------------------------

#[test]
fn opening_with_a_wrong_length_key_is_an_error_not_a_panic() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("bad.redb").to_string_lossy().into_owned();
    let pack = || {
        vec![LanguagePack {
            tag: "en".into(),
            words: vec!["cat".into()],
            proper: vec![],
        }]
    };
    assert!(matches!(
        KeyboardCore::open(path.clone(), vec![7u8; 31], pack()),
        Err(FfiError::BadKeyLength)
    ));
    assert!(matches!(
        KeyboardCore::open(path.clone(), vec![], pack()),
        Err(FfiError::BadKeyLength)
    ));
    assert!(matches!(
        KeyboardCore::open(path, vec![7u8; 33], pack()),
        Err(FfiError::BadKeyLength)
    ));
}

#[test]
fn opening_with_no_languages_is_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    assert!(KeyboardCore::open(
        dir.path().join("none.redb").to_string_lossy().into_owned(),
        vec![7u8; 32],
        vec![],
    )
    .is_err());
}

#[test]
fn persist_then_reopen_restores_what_was_learned() {
    // The round trip is the whole point of `persist`, and nothing exercised it
    // from the FFI surface. Both handles use the same path and key.
    use std::sync::Arc;
    struct Ordinary;
    impl SensitiveField for Ordinary {
        fn is_sensitive(&self) -> bool {
            false
        }
    }

    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("round.redb").to_string_lossy().into_owned();
    let pack = || {
        vec![LanguagePack {
            tag: "en".into(),
            words: vec!["cat".into()],
            proper: vec![],
        }]
    };

    let first = KeyboardCore::open(path.clone(), vec![7u8; 32], pack()).expect("open");
    first.learn_word("the".into(), "zorblat".into(), Arc::new(Ordinary));
    first.persist().expect("persist");
    drop(first);

    let second = KeyboardCore::open(path, vec![7u8; 32], pack()).expect("reopen");
    assert!(
        second
            .learned_frequencies()
            .iter()
            .any(|f| f.word == "zorblat"),
        "a persisted word must come back on the next session"
    );
}
