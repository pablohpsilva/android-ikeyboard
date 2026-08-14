//! Unit tests for `ffi.rs` (the UniFFI export layer `KeyboardCore`). Kept as a
//! file-based module (ARCH §6: no god-files) so `ffi.rs` stays under the
//! 500-line fitness limit while every test remains an in-crate unit test with
//! visibility into `ffi`'s private items.

use super::*;

#[test]
fn ffi_latin_layout_maps_auto_to_none() {
    use crate::LatinLayout;
    assert_eq!(map_latin(FfiLatinLayout::Auto), None);
    assert_eq!(map_latin(FfiLatinLayout::Qwerty), Some(LatinLayout::Qwerty));
    assert_eq!(map_latin(FfiLatinLayout::Qwertz), Some(LatinLayout::Qwertz));
    assert_eq!(map_latin(FfiLatinLayout::Azerty), Some(LatinLayout::Azerty));
}

#[test]
fn ffi_candidate_converts_to_contract_candidate() {
    let c: featherkey_contracts::Candidate = FfiRankCandidate {
        word: "hola".into(),
        lang: "es".into(),
        source: FfiSource::Device,
        source_rank: 2,
    }
    .into();
    assert_eq!(c.word, "hola");
    assert_eq!(c.lang, "es");
    assert_eq!(c.source, featherkey_contracts::Source::Device);
    assert_eq!(c.source_rank, 2);
}

/// Task 10: `observe_autocorrect_outcome` FFI surface + `FfiCorrection.withheld`.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod autocorrect_outcome_tests {
    use super::super::*;
    use std::sync::Arc;

    struct Ordinary;
    impl SensitiveField for Ordinary {
        fn is_sensitive(&self) -> bool {
            false
        }
    }

    fn ordinary_ffi_field() -> Arc<dyn SensitiveField> {
        Arc::new(Ordinary)
    }

    /// A high-confidence single-language fixture (mirrors `correct::rank_tests`):
    /// "xat" is one substitution from the commonest word "cat", well above
    /// `AUTOCORRECT_FLOOR`, so the gate applies it even at cold start.
    fn ffi_core_en() -> Arc<KeyboardCore> {
        let dir = tempfile::tempdir().expect("tempdir");
        KeyboardCore::open(
            dir.path().join("en.redb").to_string_lossy().into_owned(),
            vec![7u8; 32],
            vec![LanguagePack {
                tag: "en".into(),
                words: vec!["cat".into(), "dog".into(), "hat".into(), "bat".into()],
                proper: vec![],
            }],
        )
        .expect("open")
    }

    /// A deliberately-weak fixture (mirrors `correct::gate_tests::core_with_weak_only`)
    /// whose winner earns no sticky bonus and sits under `AUTOCORRECT_FLOOR` once
    /// `fr` is warmed by one observed word — so the winner is withheld.
    fn ffi_core_weak() -> Arc<KeyboardCore> {
        let dir = tempfile::tempdir().expect("tempdir");
        let core = KeyboardCore::open(
            dir.path().join("weak.redb").to_string_lossy().into_owned(),
            vec![7u8; 32],
            vec![
                LanguagePack {
                    tag: "en".into(),
                    words: vec!["hello".into()],
                    proper: vec![],
                },
                LanguagePack {
                    tag: "de".into(),
                    words: vec!["xoq".into()],
                    proper: vec![],
                },
                LanguagePack {
                    tag: "fr".into(),
                    words: vec!["xöz".into()],
                    proper: vec![],
                },
            ],
        )
        .expect("open");
        core.observe_language(vec!["fr".into()]);
        core
    }

    #[test]
    fn ffi_forwards_the_autocorrect_outcome() {
        let core = ffi_core_en();
        let got = core
            .choose_correction("xat".into(), vec![], vec![])
            .expect("ok");
        assert!(got.applied);
        assert!(
            got.withheld.is_none(),
            "an applied correction withholds nothing"
        );
        // no panic; behaviour covered by the core test — this pins the FFI surface.
        core.observe_autocorrect_outcome(FfiAutocorrectOutcome::Reverted, ordinary_ffi_field());
    }

    #[test]
    fn a_withheld_correction_surfaces_the_withheld_word() {
        let core = ffi_core_weak();
        let got = core
            .choose_correction("xöq".into(), vec![], vec![])
            .expect("ok");
        assert!(!got.applied);
        assert_eq!(got.withheld.as_deref(), Some("xöz"));
        // The outcome wrapper must not panic against a withheld decision either.
        core.observe_autocorrect_outcome(FfiAutocorrectOutcome::Kept, ordinary_ffi_field());
    }

    #[test]
    fn ffi_autocorrect_outcome_enum_maps_onto_the_core_outcome_1to1() {
        use crate::correct::AutocorrectOutcome;
        assert_eq!(
            AutocorrectOutcome::from(FfiAutocorrectOutcome::Reverted),
            AutocorrectOutcome::Reverted
        );
        assert_eq!(
            AutocorrectOutcome::from(FfiAutocorrectOutcome::Kept),
            AutocorrectOutcome::Kept
        );
        assert_eq!(
            AutocorrectOutcome::from(FfiAutocorrectOutcome::Reached),
            AutocorrectOutcome::Reached
        );
    }
}

/// Task 3 (P0-B): parity tests for the smart-typing FFI surface, exercised
/// through a real `KeyboardCore` rather than the domain crate directly.
///
/// This is the actual deletion-discipline proof for `TypingRules.kt`'s
/// `AutoCaps`/`PunctuationRules`/`CaseMatch` objects: no JVM unit test in this
/// repo can reach the real native core (JNA is wired for the Android
/// dispatcher only; `ffi-bridge` has no host `.dylib` on the test classpath —
/// see `LegacyMigrationTest.kt` and the coverage-gate comment in
/// `tools/ci-local.sh`, both of which document "on-device only" as the
/// deliberate FFI-testing boundary for this codebase). A `SmartTypingParityTest.kt`
/// that called the bridge would throw `UnsatisfiedLinkError` under plain
/// `./gradlew test`, so — unlike the domain-crate tests in
/// `featherkey-smart-typing`, which prove the *rules* against the Kotlin
/// oracle — these prove the *marshalling* (String/Option round-tripping,
/// empty-string-means-no-character) that only exists at this boundary.
///
/// The Kotlin rewiring in `FeatherKeyImeService.kt`'s call sites is verified
/// by the Kotlin compiler only; it is not covered here or anywhere else in
/// this repo's JVM tests. See the task report for how that gap is tracked.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod typing_parity_tests {
    use super::super::*;

    /// A `KeyboardCore` with no learned state; the typing rules under test
    /// are pure functions of their arguments and touch no language data.
    fn minimal_core() -> std::sync::Arc<KeyboardCore> {
        let dir = tempfile::tempdir().expect("tempdir");
        KeyboardCore::open(
            dir.path()
                .join("typing.redb")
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
    fn ffi_auto_capitalize_matches_the_oracle_and_the_newline_fix() {
        let core = minimal_core();
        assert!(core.auto_capitalize(String::new()));
        assert!(core.auto_capitalize("Hello. ".into()));
        // The BR-48 newline fix (Step 3), now proven through the FFI too.
        assert!(core.auto_capitalize("hello\n".into()));
        assert!(!core.auto_capitalize("hello wor".into()));
        assert!(!core.auto_capitalize("hello world ".into()));
    }

    #[test]
    fn ffi_double_space_period_matches_the_kotlin_oracle() {
        // Cases ported from PunctuationRules.doubleSpaceMakesPeriod's oracle
        // in TypingRulesTest.kt: Kotlin's `before` (the 2 chars already in the
        // field when the new space is typed) is exactly this crate's
        // `preceding`, with the incoming space as `typed`.
        let core = minimal_core();
        assert_eq!(
            core.double_space_period("o ".into(), " ".into()),
            Some(". ".to_string())
        );
        assert_eq!(
            core.double_space_period("5 ".into(), " ".into()),
            Some(". ".to_string())
        );
        assert_eq!(core.double_space_period(". ".into(), " ".into()), None);
        assert_eq!(core.double_space_period("  ".into(), " ".into()), None);
        assert_eq!(core.double_space_period("x".into(), " ".into()), None);
        assert_eq!(core.double_space_period(String::new(), " ".into()), None);
        // FFI-specific: an empty `typed` means "no character typed" and
        // returns the identity `None`, rather than panicking.
        assert_eq!(
            core.double_space_period("hello ".into(), String::new()),
            None
        );
    }

    #[test]
    fn ffi_smart_quote_curls_and_never_panics_on_empty_typed() {
        let core = minimal_core();
        assert_eq!(core.smart_quote(String::new(), "\"".into()), "\u{201C}");
        assert_eq!(core.smart_quote("bye".into(), "\"".into()), "\u{201D}");
        // FFI-specific identity guard, mirrored from double_space_period.
        assert_eq!(core.smart_quote("bye".into(), String::new()), "");
    }

    #[test]
    fn ffi_match_case_matches_the_kotlin_oracle() {
        // Ported from CaseMatch.matchCase/matchLeading's oracle in
        // TypingRulesTest.kt; match_case subsumes matchLeading (see typing.rs).
        let core = minimal_core();
        assert_eq!(core.match_case("HEL".into(), "hello".into()), "HELLO");
        assert_eq!(core.match_case("TAMBEM".into(), "também".into()), "TAMBÉM");
        assert_eq!(core.match_case("Hel".into(), "hello".into()), "Hello");
        assert_eq!(core.match_case("hel".into(), "hello".into()), "hello");
        assert_eq!(core.match_case("I".into(), "i'm".into()), "I'm");
        assert_eq!(core.match_case("H".into(), "hello".into()), "Hello");
        assert_eq!(core.match_case("Tambem".into(), "também".into()), "Também");
    }

    #[test]
    fn ffi_preceding_word_starts_sentence_matches_the_kotlin_oracle() {
        // Ported from AutoCaps.precedingWordStartsSentence's oracle.
        let core = minimal_core();
        assert!(core.preceding_word_starts_sentence(String::new(), String::new()));
        assert!(core.preceding_word_starts_sentence("paris".into(), "paris".into()));
        assert!(!core.preceding_word_starts_sentence("hi paris".into(), "paris".into()));
        assert!(!core.preceding_word_starts_sentence("met paris".into(), "paris".into()));
        assert!(core.preceding_word_starts_sentence("Hi. paris".into(), "paris".into()));
        assert!(core.preceding_word_starts_sentence("Hi! paris".into(), "paris".into()));
        assert!(core.preceding_word_starts_sentence("ok?  paris".into(), "paris".into()));
        assert!(core.preceding_word_starts_sentence("line\nparis".into(), "paris".into()));
    }

    #[test]
    fn ffi_collapses_preceding_space_matches_the_kotlin_oracle() {
        // Ported from PunctuationRules.collapsesPrecedingSpace's oracle.
        let core = minimal_core();
        for p in [".", ",", "!", "?", ":", ";"] {
            assert!(
                core.collapses_preceding_space(p.to_string()),
                "{p:?} should collapse"
            );
        }
        for p in ["a", "1", "-", "'", ")", "(", "\"", "..", ""] {
            assert!(
                !core.collapses_preceding_space(p.to_string()),
                "{p:?} should not collapse"
            );
        }
    }
}

/// Task 4 (P0-C): parity tests for the cursor-movement/word-selection FFI
/// surface (BR-49), exercised through a real `KeyboardCore`. This is the
/// coverage-gate counterpart to `EditingTests.swift`: the Swift smoke test
/// proves the surface is callable from another language, but does not run
/// under `cargo llvm-cov`, so the UTF-16 offset contract's success and error
/// paths (see `editing_api`'s module doc) need their own proof here.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod editing_parity_tests {
    use super::super::*;

    fn minimal_core() -> std::sync::Arc<KeyboardCore> {
        let dir = tempfile::tempdir().expect("tempdir");
        KeyboardCore::open(
            dir.path()
                .join("editing.redb")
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
    fn ffi_cursor_left_and_right_step_over_a_whole_emoji_cluster() {
        let core = minimal_core();
        // "a🎹b": UTF-16 offsets 0="a" | 1..3=piano surrogate pair | 3="b" | 4=end.
        assert_eq!(core.cursor_left("a🎹b".into(), 3).unwrap(), 1);
        assert_eq!(core.cursor_right("a🎹b".into(), 1).unwrap(), 3);
    }

    #[test]
    fn ffi_cursor_left_and_right_step_over_ascii() {
        let core = minimal_core();
        assert_eq!(core.cursor_left("abc".into(), 2).unwrap(), 1);
        assert_eq!(core.cursor_right("abc".into(), 1).unwrap(), 2);
    }

    #[test]
    fn ffi_cursor_word_left_and_right_land_on_word_boundaries() {
        let core = minimal_core();
        assert_eq!(core.cursor_word_right("hello world".into(), 0).unwrap(), 5);
        assert_eq!(core.cursor_word_left("hello world".into(), 11).unwrap(), 6);
    }

    #[test]
    fn ffi_select_word_at_returns_utf16_bounds() {
        let core = minimal_core();
        let sel = core.select_word_at("hello world".into(), 8).unwrap();
        assert_eq!(sel.start, 6);
        assert_eq!(sel.end, 11);
    }

    #[test]
    fn ffi_a_negative_offset_is_rejected_not_a_panic() {
        let core = minimal_core();
        assert!(matches!(
            core.cursor_left("hello".into(), -1),
            Err(FfiError::InvalidOffset)
        ));
        assert!(matches!(
            core.cursor_right("hello".into(), -1),
            Err(FfiError::InvalidOffset)
        ));
        assert!(matches!(
            core.cursor_word_left("hello".into(), -1),
            Err(FfiError::InvalidOffset)
        ));
        assert!(matches!(
            core.cursor_word_right("hello".into(), -1),
            Err(FfiError::InvalidOffset)
        ));
        assert!(matches!(
            core.select_word_at("hello".into(), -1),
            Err(FfiError::InvalidOffset)
        ));
    }

    #[test]
    fn ffi_an_out_of_range_offset_is_rejected() {
        let core = minimal_core();
        assert!(matches!(
            core.cursor_left("hi".into(), 99),
            Err(FfiError::InvalidOffset)
        ));
        assert!(matches!(
            core.select_word_at("hi".into(), 99),
            Err(FfiError::InvalidOffset)
        ));
    }

    #[test]
    fn ffi_an_offset_inside_a_surrogate_pair_is_rejected_on_every_method() {
        let core = minimal_core();
        // UTF-16 offset 2 splits the piano's surrogate pair in "a🎹b".
        assert!(matches!(
            core.cursor_left("a🎹b".into(), 2),
            Err(FfiError::InvalidOffset)
        ));
        assert!(matches!(
            core.cursor_right("a🎹b".into(), 2),
            Err(FfiError::InvalidOffset)
        ));
        assert!(matches!(
            core.cursor_word_left("a🎹b".into(), 2),
            Err(FfiError::InvalidOffset)
        ));
        assert!(matches!(
            core.cursor_word_right("a🎹b".into(), 2),
            Err(FfiError::InvalidOffset)
        ));
        assert!(matches!(
            core.select_word_at("a🎹b".into(), 2),
            Err(FfiError::InvalidOffset)
        ));
    }
}

/// Task 5 (P0-D): parity tests for the emoji catalog/recents FFI surface
/// (BR-44), exercised through a real `KeyboardCore`. The `EmojiTests.swift`
/// smoke test proves the surface is callable from another language, but does
/// not run under `cargo llvm-cov`; the migration's idempotence in particular
/// is the acceptance criterion for this task (see the crate README), so it
/// is proven here at the actual FFI boundary, not just in `featherkey-emoji`.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod emoji_parity_tests {
    use super::super::*;

    fn minimal_core() -> std::sync::Arc<KeyboardCore> {
        let dir = tempfile::tempdir().expect("tempdir");
        KeyboardCore::open(
            dir.path().join("emoji.redb").to_string_lossy().into_owned(),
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
    fn ffi_emoji_categories_matches_the_domain_catalog() {
        let core = minimal_core();
        let cats = core.emoji_categories();
        let expected = featherkey_emoji::categories();
        assert_eq!(cats.len(), expected.len());
        for (got, want) in cats.iter().zip(expected.iter()) {
            assert_eq!(got.tab_glyph, want.tab_glyph);
            assert_eq!(got.emojis, want.emojis);
        }
    }

    #[test]
    fn ffi_a_new_core_has_no_emoji_recents() {
        let core = minimal_core();
        assert!(core.emoji_recents().is_empty());
    }

    #[test]
    fn ffi_record_emoji_use_updates_recents_most_recent_first() {
        let core = minimal_core();
        core.record_emoji_use("😀".into());
        core.record_emoji_use("🎹".into());
        assert_eq!(core.emoji_recents(), vec!["🎹", "😀"]);
    }

    #[test]
    fn ffi_import_emoji_recents_carries_the_legacy_list_across() {
        // The migration acceptance criterion: a legacy SharedPreferences
        // list, most-recent-first, lands on the Rust side in the same order.
        let core = minimal_core();
        core.import_emoji_recents(vec!["😀".into(), "🎹".into()]);
        assert_eq!(core.emoji_recents(), vec!["😀", "🎹"]);
    }

    #[test]
    fn ffi_import_emoji_recents_is_idempotent_across_two_ffi_calls() {
        // An interrupted upgrade retries the migration; the second call must
        // not double the list. Exercised at the FFI boundary (not just the
        // domain crate) because this is the exact call shape
        // `EmojiRecentsMigration.kt` makes.
        let core = minimal_core();
        core.import_emoji_recents(vec!["😀".into(), "🎹".into()]);
        core.import_emoji_recents(vec!["😀".into(), "🎹".into()]);
        assert_eq!(core.emoji_recents(), vec!["😀", "🎹"]);
    }
}

// Split into its own file (rather than inline, like the modules above): this
// file was already brushing the fitness gate's 500-line cap (ARCH §6:
// no god-files).
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod keymap_parity_tests;

/// Task 7 (P0-F): parity tests for the diagnostics FFI surface (BR-60,
/// BR-61). Also split into its own file for the same 500-line reason.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod diagnostics_parity_tests;

// D2: coverage for the exported surface itself. Before these, `ffi/decode.rs`
// was at 0.00% and `src/ffi/` held 213 of the workspace's 283 uncovered lines —
// most exported methods had no pure-Rust test at all, only on-device use. One
// file per exported module, all split out for the same 500-line reason.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod correct_tests;

/// Boundary tests for the correction-event use cases (`ffi/correction_events.rs`).
mod correction_event_tests;
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod decode_tests;
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod layout_tests;
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod learn_tests;
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod types_tests;
