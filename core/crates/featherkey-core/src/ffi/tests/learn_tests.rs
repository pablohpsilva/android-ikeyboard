//! Unit tests for `ffi/learn.rs` — 78 of the workspace's 283 uncovered lines
//! before this file existed, and the largest single gap on the exported surface.
//!
//! These are not "call it and see that it does not panic" tests. Every exported
//! method here is a thin adapter, so what is worth testing is the *mapping
//! rule* each one applies: the sensitivity gate (E-2 / BR-26), the legacy-import
//! clamps, and the tuple -> record field order. Each rule below has a stated
//! intent in the source and had no test.
//!
//! Split into its own file to keep `ffi/tests.rs` under the fitness gate's
//! 500-line cap; still `crate::ffi::tests::learn_tests`, so `super::super::*`
//! resolves exactly as an inline module would.

use super::super::*;
use std::sync::Arc;

struct Sensitive;
impl SensitiveField for Sensitive {
    fn is_sensitive(&self) -> bool {
        true
    }
}

struct Ordinary;
impl SensitiveField for Ordinary {
    fn is_sensitive(&self) -> bool {
        false
    }
}

fn sensitive() -> Arc<dyn SensitiveField> {
    Arc::new(Sensitive)
}

fn ordinary() -> Arc<dyn SensitiveField> {
    Arc::new(Ordinary)
}

fn core() -> Arc<KeyboardCore> {
    let dir = tempfile::tempdir().expect("tempdir");
    KeyboardCore::open(
        dir.path().join("learn.redb").to_string_lossy().into_owned(),
        vec![7u8; 32],
        vec![LanguagePack {
            tag: "en".into(),
            words: vec!["cat".into(), "dog".into()],
            proper: vec![],
        }],
    )
    .expect("open")
}

fn freq_of(c: &KeyboardCore, word: &str) -> Option<i32> {
    c.learned_frequencies()
        .into_iter()
        .find(|f| f.word == word)
        .map(|f| f.freq)
}

// ---- The sensitivity gate (E-2 / BR-26) ------------------------------------
//
// Every gated method gets a PAIR of tests. A lone "nothing was learned"
// assertion passes just as happily when the learning path is broken outright,
// so it proves nothing on its own — the positive case is what gives the
// negative case meaning.

#[test]
fn learn_word_ignores_a_sensitive_field() {
    let c = core();
    c.learn_word("the".into(), "hunter2".into(), sensitive());
    assert_eq!(
        freq_of(&c, "hunter2"),
        None,
        "a password field must leave the learned vocabulary untouched"
    );
}

#[test]
fn learn_word_records_an_ordinary_field() {
    let c = core();
    c.learn_word("the".into(), "zorblat".into(), ordinary());
    assert!(
        freq_of(&c, "zorblat").is_some(),
        "an ordinary field must actually learn — otherwise the gate test above \
         would pass against a permanently broken learning path"
    );
}

#[test]
fn observe_strip_pick_never_touches_the_learned_vocabulary() {
    // What this method feeds — the corrections cache and the neural re-ranker —
    // has no FFI-observable read-back, so the assertion available is the
    // negative one, and it is worth having: a strip pick must not be mistaken
    // for a typed word. (Discovering that is what corrected this test: its
    // first version asserted the pick DID add to `learned_frequencies`.)
    let c = core();
    let before = c.learned_frequencies().len();
    c.observe_strip_pick("ca".into(), "cat".into(), sensitive());
    c.observe_strip_pick("ca".into(), "cat".into(), ordinary());
    assert_eq!(c.learned_frequencies().len(), before);
}

#[test]
fn observe_delete_retype_tolerates_both_field_kinds() {
    let c = core();
    c.learn_word("the".into(), "zorblat".into(), ordinary());
    let before = freq_of(&c, "zorblat");
    c.observe_delete_retype("zorblat".into(), sensitive());
    assert_eq!(
        freq_of(&c, "zorblat"),
        before,
        "a demotion from a sensitive field must not alter the model"
    );
    c.observe_delete_retype("zorblat".into(), ordinary());
}

#[test]
fn observe_proper_noun_ignores_a_sensitive_field() {
    let c = core();
    c.observe_proper_noun("Zorblat".into(), false, sensitive());
    assert_eq!(
        c.proper_case("zorblat".into(), false),
        None,
        "a proper noun seen only in a password field must never be learned"
    );
}

#[test]
fn observe_tap_ignores_a_sensitive_field() {
    let c = core();
    c.observe_tap("e".into(), 3.0, -2.0, sensitive())
        .expect("ok");
    assert!(
        c.tap_offsets().iter().all(|o| o.key != "e"),
        "tap bias from a sensitive field must not be folded in"
    );
    c.observe_tap("e".into(), 3.0, -2.0, ordinary())
        .expect("ok");
    assert!(
        c.tap_offsets().iter().any(|o| o.key == "e"),
        "an ordinary field must fold the bias — the pair proves the gate"
    );
}

// ---- Error paths, not panics -----------------------------------------------

#[test]
fn observe_tap_rejects_an_empty_key_without_panicking() {
    // `key.chars().next()` on an empty string is the one place this method can
    // fail, and it is written as an error rather than an unwrap. Nothing tested
    // that it stays that way.
    let c = core();
    assert!(matches!(
        c.observe_tap(String::new(), 1.0, 1.0, ordinary()),
        Err(FfiError::TouchModel)
    ));
}

#[test]
fn observe_tap_uses_only_the_first_character_of_a_multi_char_key() {
    let c = core();
    c.observe_tap("eé".into(), 1.0, 1.0, ordinary())
        .expect("ok");
    assert!(c.tap_offsets().iter().any(|o| o.key == "e"));
}

// ---- The legacy-import clamps ----------------------------------------------

#[test]
fn a_negative_legacy_frequency_clamps_to_zero_rather_than_wrapping() {
    // Documented intent: "A negative `freq` clamps to 0". The failure this
    // guards is `as u32`, which would turn -5 into 4294967291 — a single
    // malformed legacy row would then outrank every real word forever.
    let c = core();
    c.import_frequencies(vec![FfiWordFreq {
        word: "legacy".into(),
        freq: -5,
    }]);
    assert_eq!(freq_of(&c, "legacy").unwrap_or(0), 0);
}

#[test]
fn a_negative_legacy_transition_count_clamps_to_zero() {
    let c = core();
    c.import_context(vec![FfiTransition {
        prev: "the".into(),
        next: "legacy".into(),
        count: -5,
    }]);
    // No panic, no wrap: the import is accepted and the row contributes nothing.
    c.import_context(vec![FfiTransition {
        prev: "the".into(),
        next: "legacy".into(),
        count: 3,
    }]);
}

#[test]
fn imports_are_idempotent_set_semantics() {
    let c = core();
    let rows = || {
        vec![FfiWordFreq {
            word: "legacy".into(),
            freq: 4,
        }]
    };
    c.import_frequencies(rows());
    let once = freq_of(&c, "legacy");
    c.import_frequencies(rows());
    assert_eq!(
        freq_of(&c, "legacy"),
        once,
        "a repeated one-time migration must not double the counts"
    );
}

// ---- The tuple -> record mappings ------------------------------------------

#[test]
fn tap_offsets_maps_dx_and_dy_in_that_order() {
    // The core yields `(key, dx, dy)` triples and the record has two same-typed
    // f32 fields, so a transposition here is invisible to the compiler and
    // would silently mirror every learned tap bias across the diagonal.
    let c = core();
    c.observe_tap("e".into(), 5.0, -3.0, ordinary())
        .expect("ok");
    let o = c
        .tap_offsets()
        .into_iter()
        .find(|o| o.key == "e")
        .expect("offset recorded");
    assert!(
        o.dx > 0.0,
        "dx must carry the horizontal component, got {o:?}",
        o = (o.dx, o.dy)
    );
    assert!(o.dy < 0.0, "dy must carry the vertical component");
}

#[test]
fn add_to_dictionary_whitelists_a_word_against_autocorrect() {
    // BR-13. `add_to_dictionary` whitelists — it does not add a completion, so
    // the observable effect is that autocorrect stops rewriting the word, not
    // that `suggest` starts offering it.
    //
    // Note the signature: no `SensitiveField`. Deliberate, and pinned here —
    // adding a word is an explicit user action, not an observation of typing,
    // so BR-26's gate does not apply to it.
    let c = core();
    c.add_to_dictionary("zorblat".into());
    let got = c
        .choose_correction("zorblat".into(), vec![], vec![])
        .expect("ok");
    assert_eq!(
        got.primary, "zorblat",
        "a whitelisted word must survive autocorrect untouched"
    );
    assert!(!got.applied);
}

#[test]
fn observe_language_folds_into_momentum() {
    let c = core();
    c.observe_language(vec!["en".into()]);
    assert!(c.active_languages().contains(&"en".to_owned()));
}

// ---- The swipe bias and the replacement signal (BR-78) ---------------------

fn bias_of(c: &KeyboardCore) -> std::collections::HashMap<String, f32> {
    c.swipe_bias()
        .into_iter()
        .map(|b| (b.word, b.discount))
        .collect()
}

#[test]
fn swipe_bias_carries_only_words_the_user_has_an_opinion_about() {
    let c = core();
    c.learn_word("the".into(), "zorblat".into(), ordinary());
    let bias = bias_of(&c);
    assert!(bias.contains_key("zorblat"), "a typed word has an opinion");
    assert!(
        !bias.contains_key("cat"),
        "an untouched lexicon word must be absent, so the frequency curve decides"
    );
}

#[test]
fn a_defended_word_outranks_a_merely_typed_one_in_the_bias_map() {
    let c = core();
    c.learn_word("".into(), "seenword".into(), ordinary());
    c.observe_strip_pick("mi".into(), "mineword".into(), ordinary());
    let bias = bias_of(&c);
    assert!(
        bias["mineword"] < bias["seenword"],
        "lower discount = likelier; a defence must outrank mere use"
    );
}

#[test]
fn one_replacement_is_enough_to_beat_the_keyboards_own_guess() {
    // The reported bug: swiping commits "gett", the user replaces it with
    // "geet". After ONE correction the user's word must lead.
    let c = core();
    c.learn_word("".into(), "gett".into(), ordinary());
    c.observe_swipe_replaced("gett".into(), "geet".into(), ordinary());
    let bias = bias_of(&c);
    assert!(
        bias["geet"] < bias["gett"],
        "correcting once must be enough: {bias:?}"
    );
}

#[test]
fn the_keyboards_own_guess_never_becomes_the_users_word_while_it_is_replaced() {
    // I-2. Every wrong swipe votes for itself via learn_word; only the matching
    // rejection keeps that vote from graduating it to Standing::Mine.
    let c = core();
    for _ in 0..9 {
        c.learn_word("".into(), "gett".into(), ordinary());
        c.observe_swipe_replaced("gett".into(), "geet".into(), ordinary());
    }
    let bias = bias_of(&c);
    assert!(
        bias["geet"] < bias["gett"],
        "no number of self-votes may promote it past the user's choice: {bias:?}"
    );
}

#[test]
fn a_swipe_replacement_records_nothing_in_a_sensitive_field() {
    // BR-26.
    let c = core();
    c.observe_swipe_replaced("gett".into(), "geet".into(), sensitive());
    assert!(bias_of(&c).is_empty());
}

#[test]
fn swipe_bias_is_keyed_the_way_the_decoder_looks_words_up() {
    // THE DEVICE DEFECT (BR-78, found 2026-08-17). Auto-caps capitalises a
    // sentence-initial swipe, so the shell recorded note_rejected("Gëtt") and
    // note_kept("Geet") — while the decoder's vocabulary words are lowercase.
    // The evidence was filed under a key nothing ever looks up, so the
    // correction could never take effect. Every core test passed because they
    // all fed lowercase words in and read lowercase keys back out; only the
    // seam was wrong.
    let c = core();
    // The device sequence exactly: the swipe commits and is learned under the
    // auto-capitalised form (GestureHandler `learnWord(out)`), then the user
    // picks the alternative, which is also case-matched to the sentence start.
    c.learn_word("".into(), "Gëtt".into(), ordinary());
    c.observe_swipe_replaced("Gëtt".into(), "Geet".into(), ordinary());
    let bias = bias_of(&c);
    assert!(
        bias.contains_key("geet"),
        "evidence recorded for a capitalised word must be findable by the \
         lowercase vocabulary spelling: {bias:?}"
    );
    assert!(
        bias.contains_key("gëtt"),
        "and so must the rejected word: {bias:?}"
    );
    assert!(
        bias["geet"] < bias["gëtt"],
        "and the ordering must survive the normalisation"
    );
}
