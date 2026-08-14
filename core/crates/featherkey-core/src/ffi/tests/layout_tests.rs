//! Unit tests for `ffi/layout.rs` (44.12% line coverage before this file).
//!
//! The page switches and the language setter had no pure-Rust test — only the
//! `map_latin` helper beneath them did. What is tested here is the *wiring*:
//! that each exported switch actually reaches the core and changes what
//! `layout_keys` reports, and that `set_active_languages` replaces rather than
//! merges.

use super::super::*;

fn core() -> std::sync::Arc<KeyboardCore> {
    let dir = tempfile::tempdir().expect("tempdir");
    KeyboardCore::open(
        dir.path()
            .join("layout.redb")
            .to_string_lossy()
            .into_owned(),
        vec![7u8; 32],
        vec![LanguagePack {
            tag: "en".into(),
            words: vec!["cat".into()],
            proper: vec![],
        }],
    )
    .expect("open")
}

fn labels(c: &KeyboardCore) -> Vec<String> {
    c.layout_keys().into_iter().map(|k| k.label).collect()
}

#[test]
fn layout_keys_reports_the_alpha_page_by_default() {
    let c = core();
    let l = labels(&c);
    assert!(!l.is_empty());
    assert!(
        l.iter().any(|s| s == "a"),
        "the default page is the letter page, got {l:?}"
    );
}

#[test]
fn each_page_switch_changes_what_layout_keys_reports() {
    let c = core();
    let alpha = labels(&c);

    c.use_numeric_layout();
    let numeric = labels(&c);
    assert_ne!(alpha, numeric, "the numeric page must differ from alpha");

    c.use_symbols_layout();
    let symbols = labels(&c);
    assert_ne!(
        numeric, symbols,
        "the symbols page must differ from numeric"
    );

    c.use_alpha_layout();
    assert_eq!(
        labels(&c),
        alpha,
        "switching back must restore the letter page"
    );
}

#[test]
fn layout_keys_carry_a_non_degenerate_rect() {
    // The shell draws from these and `decode` resolves against them, so a
    // zero-width key is an untappable key.
    let c = core();
    for k in c.layout_keys() {
        assert!(
            k.width > 0.0 && k.height > 0.0,
            "degenerate key {}",
            k.label
        );
    }
}

#[test]
fn set_latin_layout_reaches_the_core_for_every_variant() {
    let c = core();
    let qwerty = {
        c.set_latin_layout(FfiLatinLayout::Qwerty);
        labels(&c)
    };
    c.set_latin_layout(FfiLatinLayout::Azerty);
    assert_ne!(
        labels(&c),
        qwerty,
        "AZERTY must not render as QWERTY — this is the wiring `map_latin`'s \
         own test cannot see"
    );
    c.set_latin_layout(FfiLatinLayout::Qwertz);
    let qwertz = labels(&c);
    assert_ne!(qwertz, qwerty);
    c.set_latin_layout(FfiLatinLayout::Auto);
    assert!(!labels(&c).is_empty());
}

#[test]
fn active_languages_reports_what_was_opened_with() {
    let c = core();
    assert_eq!(c.active_languages(), vec!["en".to_owned()]);
}

#[test]
fn set_active_languages_replaces_atomically_rather_than_merging() {
    let c = core();
    c.set_active_languages(vec![LanguagePack {
        tag: "de".into(),
        words: vec!["hallo".into()],
        proper: vec![],
    }])
    .expect("accepted");
    assert_eq!(
        c.active_languages(),
        vec!["de".to_owned()],
        "the new set replaces the old one; a union would silently keep \
         languages the user just removed"
    );
}

#[test]
fn set_active_languages_rejects_an_empty_set() {
    let c = core();
    assert!(matches!(
        c.set_active_languages(vec![]),
        Err(FfiError::NoLanguages)
    ));
    assert_eq!(
        c.active_languages(),
        vec!["en".to_owned()],
        "a rejected replacement must leave the previous set intact"
    );
}

#[test]
fn a_word_list_is_frequency_ordered_not_alphabetical() {
    // Writing this test is what corrected `LanguagePack.words`'s doc comment,
    // which said "non-decreasing (sorted) order" — the fst's internal
    // requirement, not this field's contract. `build_packs` sorts a *copy* and
    // takes each word's rank from its position here, so an alphabetically
    // pre-sorted list is accepted and silently mis-ranked. Pinning the real
    // contract: unsorted input is valid, and earlier means more frequent.
    let c = core();
    c.set_active_languages(vec![LanguagePack {
        tag: "en".into(),
        words: vec!["zebra".into(), "apple".into()],
        proper: vec![],
    }])
    .expect("a frequency-ordered list is not required to be sorted");
    let out = c.suggest(String::new(), "".into());
    if let (Some(z), Some(a)) = (
        out.iter().position(|s| s.word == "zebra"),
        out.iter().position(|s| s.word == "apple"),
    ) {
        assert!(
            z < a,
            "input position is frequency rank, got {out:?}",
            out = out.iter().map(|s| &s.word).collect::<Vec<_>>()
        );
    }
}

#[test]
fn set_active_languages_rejects_a_duplicate_tag() {
    // The LocaleManager validation inside build_packs; its error path across
    // the FFI had no test.
    let c = core();
    let dup = || LanguagePack {
        tag: "en".into(),
        words: vec!["cat".into()],
        proper: vec![],
    };
    assert!(
        c.set_active_languages(vec![dup(), dup()]).is_err(),
        "the same language twice is a caller bug, not a merge"
    );
}

#[test]
fn set_active_languages_carries_the_proper_nouns_through() {
    let c = core();
    c.set_active_languages(vec![LanguagePack {
        tag: "en".into(),
        words: vec!["cat".into()],
        proper: vec!["Zorblat".into()],
    }])
    .expect("accepted");
    assert_eq!(
        c.proper_case("zorblat".into(), false).as_deref(),
        Some("Zorblat"),
        "the `proper` field must not be dropped on the way through"
    );
}

// ---- dialpad_keys (BR-74) --------------------------------------------------

/// The rows must survive the crossing with their shape intact — in particular
/// the short last row, which is the reason the wire format is nested.
#[test]
fn dialpad_keys_cross_the_boundary_as_four_rows_of_3_3_3_2() {
    let dir = tempfile::tempdir().expect("tempdir");
    let c = KeyboardCore::open(
        dir.path().join("dial.redb").to_string_lossy().into_owned(),
        vec![7u8; 32],
        vec![LanguagePack {
            tag: "en".into(),
            words: vec!["cat".into()],
            proper: vec![],
        }],
    )
    .expect("open");
    let rows = c.dialpad_keys();
    assert_eq!(
        rows.iter().map(Vec::len).collect::<Vec<_>>(),
        vec![3, 3, 3, 2]
    );
    assert_eq!(rows[3][0].label, ".");
    assert_eq!(rows[3][0].alt, ",");
    assert_eq!(rows[3][1].label, "0");
    assert_eq!(rows[3][1].alt, "+");
}

/// The locale reaches the rows: a comma-decimal language flips the separator
/// key, and only that key.
#[test]
fn dialpad_keys_follow_the_primary_active_language() {
    let dir = tempfile::tempdir().expect("tempdir");
    let c = KeyboardCore::open(
        dir.path()
            .join("dial_pt.redb")
            .to_string_lossy()
            .into_owned(),
        vec![7u8; 32],
        vec![LanguagePack {
            tag: "pt-BR".into(),
            words: vec!["casa".into()],
            proper: vec![],
        }],
    )
    .expect("open");
    let rows = c.dialpad_keys();
    assert_eq!(rows[3][0].label, ",");
    assert_eq!(rows[3][0].alt, ".");
    assert_eq!(rows[0][1].label, "2"); // the digit rows are locale-invariant
}
