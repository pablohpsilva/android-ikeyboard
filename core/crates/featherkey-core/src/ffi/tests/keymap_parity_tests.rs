//! FFI parity tests for long-press accent alternates (BR-72, BR-18). Split
//! out of `ffi/tests.rs` to keep that file under the fitness gate's 500-line
//! cap; still `crate::ffi::tests::keymap_parity_tests` for module-path
//! purposes, so `super::super::*` resolves exactly as an inline module would.

use super::super::*;

fn minimal_core() -> std::sync::Arc<KeyboardCore> {
    let dir = tempfile::tempdir().expect("tempdir");
    KeyboardCore::open(
        dir.path()
            .join("keymap.redb")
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

// The retired Kotlin `AccentsTest.vowels_offer_the_full_western_european_set`
// and `letters_without_accents_are_empty`, exercised at the FFI boundary.
#[test]
fn ffi_alternates_for_offers_the_full_inventory() {
    let core = minimal_core();
    assert_eq!(core.alternates_for("e".into()), vec!["é", "è", "ê", "ë"]);
    assert!(core.alternates_for("q".into()).is_empty());
}

#[test]
fn ffi_alternates_for_an_empty_base_is_empty_not_a_panic() {
    let core = minimal_core();
    assert!(core.alternates_for(String::new()).is_empty());
}

// The ordering acceptance criterion (Kotlin `french_primary`/`german_primary`
// equivalents): switching the active languages re-orders the alternates
// without the caller passing languages in on the call itself.
#[test]
fn ffi_alternates_for_orders_by_the_active_languages() {
    let core = minimal_core();
    core.set_active_languages(vec![LanguagePack {
        tag: "de".into(),
        words: vec!["katze".into()],
        proper: vec![],
    }])
    .expect("set_active_languages");
    assert_eq!(
        core.alternates_for("a".into()).first(),
        Some(&"ä".to_owned())
    );

    core.set_active_languages(vec![LanguagePack {
        tag: "fr".into(),
        words: vec!["chat".into()],
        proper: vec![],
    }])
    .expect("set_active_languages");
    let fr = core.alternates_for("e".into());
    let pos_acute = fr.iter().position(|s| s == "é").expect("é present");
    let pos_diaeresis = fr.iter().position(|s| s == "ë").expect("ë present");
    assert!(pos_acute < pos_diaeresis);
}
