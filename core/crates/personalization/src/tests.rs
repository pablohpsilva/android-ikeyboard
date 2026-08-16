//! Unit tests for the personalization model.
//!
//! Split out of `lib.rs` to keep that file under the 500-line fitness
//! limit, following the same convention as `featherkey-autocorrect` and
//! `featherkey-correction-events`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::*;

#[test]
fn new_model_knows_nothing() {
    let p = Personalization::new();
    assert_eq!(p.frequency("word"), 0);
    assert!(!p.is_known("word"));
    // `Default` and `new` agree.
    assert_eq!(p, Personalization::default());
}

#[test]
fn observe_increments_frequency_each_time() {
    let mut p = Personalization::new();
    assert_eq!(p.frequency("cat"), 0);
    p.observe("cat");
    assert_eq!(p.frequency("cat"), 1);
    p.observe("cat");
    p.observe("cat");
    assert_eq!(p.frequency("cat"), 3);
}

#[test]
fn observing_makes_a_word_known() {
    let mut p = Personalization::new();
    assert!(!p.is_known("dog"));
    p.observe("dog");
    assert!(p.is_known("dog"));
}

#[test]
fn observe_ignores_the_empty_string() {
    let mut p = Personalization::new();
    p.observe("");
    assert_eq!(p.frequency(""), 0);
    assert!(!p.is_known(""));
}

#[test]
fn separator_bearing_words_are_rejected() {
    let mut p = Personalization::new();
    // A word carrying the codec's separators must not enter the model, or a
    // persist/load round-trip would corrupt it or silently split it in two.
    p.observe("a\nb");
    p.observe("c\td");
    p.whitelist("e\nf");
    assert_eq!(p.frequency("a\nb"), 0);
    assert!(!p.is_known("e\nf"));
    // A clean word is still accepted.
    p.observe("ok");
    assert_eq!(p.frequency("ok"), 1);
}

#[test]
fn whitelist_makes_a_word_known_without_frequency() {
    let mut p = Personalization::new();
    p.whitelist("acme");
    assert!(p.is_known("acme"));
    // Whitelisting is not an observation: frequency stays 0.
    assert_eq!(p.frequency("acme"), 0);
}

#[test]
fn whitelist_ignores_the_empty_string() {
    let mut p = Personalization::new();
    p.whitelist("");
    assert!(!p.is_known(""));
}

// --- BR-69: personal proper nouns ----------------------------------------

#[derive(Default)]
struct MemStore {
    map: std::cell::RefCell<std::collections::HashMap<Vec<u8>, Vec<u8>>>,
}
impl SecureStore for MemStore {
    fn put(&self, _ns: Namespace, key: &[u8], val: &[u8]) -> Result<(), StoreError> {
        self.map.borrow_mut().insert(key.to_vec(), val.to_vec());
        Ok(())
    }
    fn get(&self, _ns: Namespace, key: &[u8]) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.map.borrow().get(key).cloned())
    }
}

#[test]
fn learns_and_reads_back_a_personal_proper_noun() {
    let mut p = Personalization::new();
    p.observe_proper_noun("zoe", "Zoë");
    assert_eq!(p.proper_nouns().get("zoe").map(String::as_str), Some("Zoë"));
}

#[test]
fn proper_noun_rejects_separator_bearing_strings() {
    let mut p = Personalization::new();
    p.observe_proper_noun("a\tb", "X");
    p.observe_proper_noun("k", "A\nB");
    p.observe_proper_noun("", "X");
    assert!(p.proper_nouns().is_empty());
}

#[test]
fn proper_noun_map_is_bounded_but_updates_existing_keys() {
    let mut p = Personalization::new();
    for i in 0..(PROPER_NOUN_CAP + 50) {
        p.observe_proper_noun(&format!("k{i}"), &format!("K{i}"));
    }
    assert_eq!(p.proper_nouns().len(), PROPER_NOUN_CAP);
    // An existing key still updates its canonical form even when full.
    p.observe_proper_noun("k0", "Updated");
    assert_eq!(
        p.proper_nouns().get("k0").map(String::as_str),
        Some("Updated")
    );
}

#[test]
fn proper_nouns_survive_persist_and_load() {
    let store = MemStore::default();
    let mut p = Personalization::new();
    p.observe("cat"); // the frequency blob rides alongside, untouched
    p.observe_proper_noun("zoe", "Zoë");
    p.persist(&store).unwrap();
    let loaded = Personalization::load(&store).unwrap();
    assert_eq!(
        loaded.proper_nouns().get("zoe").map(String::as_str),
        Some("Zoë")
    );
    assert_eq!(loaded.frequency("cat"), 1);
}

#[test]
fn load_without_a_proper_blob_yields_an_empty_set() {
    let store = MemStore::default();
    let mut p = Personalization::new();
    p.observe_proper_noun("zoe", "Zoë");
    p.persist(&store).unwrap();
    // Simulate a pre-BR-69 install that never wrote the proper-noun blob.
    store.map.borrow_mut().remove(&PROPER_KEY.to_vec());
    let loaded = Personalization::load(&store).unwrap();
    assert!(loaded.proper_nouns().is_empty());
}

// --- Dispute history (BR-77) ---

#[test]
fn a_fresh_word_has_no_disputes() {
    let p = Personalization::new();
    assert_eq!(p.kept("word"), 0);
    assert_eq!(p.rejected("word"), 0);
}

#[test]
fn defences_and_rejections_accumulate_independently() {
    let mut p = Personalization::new();
    p.note_kept("dog");
    p.note_kept("dog");
    p.note_rejected("dog");
    assert_eq!(p.kept("dog"), 2);
    assert_eq!(p.rejected("dog"), 1);
}

#[test]
fn dispute_counts_saturate_rather_than_overflow() {
    let mut p = Personalization::new();
    p.set_dispute_for_test("dog", u32::MAX, u32::MAX);
    p.note_kept("dog");
    p.note_rejected("dog");
    assert_eq!(p.kept("dog"), u32::MAX);
    assert_eq!(p.rejected("dog"), u32::MAX);
}

#[test]
fn an_unstorable_word_is_never_recorded() {
    let mut p = Personalization::new();
    p.note_kept("");
    p.note_rejected("a\nb");
    assert_eq!(p.kept(""), 0);
    assert_eq!(p.rejected("a\nb"), 0);
}

#[test]
fn the_dispute_map_is_capped() {
    let mut p = Personalization::new();
    for i in 0..(DISPUTE_CAP + 50) {
        p.note_rejected(&format!("w{i}"));
    }
    assert_eq!(p.dispute_len_for_test(), DISPUTE_CAP);
    // An EXISTING entry still updates once the cap is reached.
    p.note_rejected("w0");
    assert_eq!(p.rejected("w0"), 2);
}

#[test]
fn is_whitelisted_reports_only_explicit_additions() {
    let mut p = Personalization::new();
    p.observe("typed");
    p.whitelist("added");
    assert!(!p.is_whitelisted("typed"));
    assert!(p.is_whitelisted("added"));
}

#[test]
fn disputes_survive_a_persist_and_load() {
    let store = MemStore::default();
    let mut p = Personalization::new();
    p.note_kept("dog");
    p.note_rejected("cat");
    p.persist(&store).unwrap();
    let loaded = Personalization::load(&store).unwrap();
    assert_eq!(loaded.kept("dog"), 1);
    assert_eq!(loaded.rejected("cat"), 1);
}

/// A pre-BR-77 install has no dispute blob. It must load as an empty map,
/// exactly as a pre-BR-69 install does for proper nouns — not as an error.
#[test]
fn an_install_with_no_dispute_blob_loads_empty() {
    let store = MemStore::default();
    let mut p = Personalization::new();
    p.observe("hello");
    p.persist(&store).unwrap();
    store.map.borrow_mut().remove(&DISPUTE_KEY.to_vec());
    let loaded = Personalization::load(&store).unwrap();
    assert_eq!(loaded.frequency("hello"), 1);
    assert_eq!(loaded.kept("hello"), 0);
}

/// The load-bearing regression: the main blob and every reader of it are
/// untouched by this change (design §4.2.1).
#[test]
fn the_frequency_blob_format_is_unchanged_by_disputes() {
    let mut with = Personalization::new();
    with.observe("hello");
    with.note_rejected("hello");
    let mut without = Personalization::new();
    without.observe("hello");
    assert_eq!(
        codec::encode_model(&with.frequencies, &with.whitelist),
        codec::encode_model(&without.frequencies, &without.whitelist),
    );
}

#[test]
fn frequencies_exposes_the_learned_map() {
    let mut p = Personalization::new();
    p.observe("cat");
    p.observe("cat");
    p.observe("dog");
    let f = p.frequencies();
    assert_eq!(f.get("cat"), Some(&2));
    assert_eq!(f.get("dog"), Some(&1));
    assert_eq!(f.get("bird"), None);
}

#[test]
fn import_sets_counts_and_is_idempotent() {
    let mut p = Personalization::new();
    p.observe("cat"); // pre-existing count of 1
    p.import([("cat".to_owned(), 5), ("dog".to_owned(), 3)]);
    // set-semantics: "cat" is replaced (5), not incremented to 6.
    assert_eq!(p.frequency("cat"), 5);
    assert_eq!(p.frequency("dog"), 3);
    // re-running the same import changes nothing (crash-safe migration).
    p.import([("cat".to_owned(), 5), ("dog".to_owned(), 3)]);
    assert_eq!(p.frequency("cat"), 5);
    assert_eq!(p.frequency("dog"), 3);
}

#[test]
fn import_skips_unstorable_words_and_zero_counts() {
    let mut p = Personalization::new();
    p.import([
        ("ok".to_owned(), 4),
        ("zero".to_owned(), 0),  // non-positive → skipped
        ("ta\tb".to_owned(), 2), // contains tab → skipped
        ("".to_owned(), 7),      // empty → skipped
    ]);
    assert_eq!(p.frequency("ok"), 4);
    assert_eq!(p.frequency("zero"), 0);
    assert_eq!(p.frequency("ta\tb"), 0);
    assert!(!p.is_known(""));
}

#[test]
fn distinct_words_are_counted_independently() {
    let mut p = Personalization::new();
    p.observe("a");
    p.observe("b");
    p.observe("b");
    assert_eq!(p.frequency("a"), 1);
    assert_eq!(p.frequency("b"), 2);
    assert_eq!(p.frequency("c"), 0);
}

// ---- The evidence join (design 2026-08-16-swipe-word-standing §4.1) --------

#[test]
fn evidence_joins_the_four_counters_the_policy_needs() {
    let mut p = Personalization::new();
    p.observe("cat");
    p.observe("cat");
    p.note_kept("cat");
    p.note_rejected("cat");
    p.whitelist("dog");
    assert_eq!(
        p.evidence("cat"),
        WordEvidence {
            typed: 2,
            kept: 1,
            rejected: 1,
            whitelisted: false
        }
    );
    assert_eq!(
        p.evidence("dog"),
        WordEvidence {
            typed: 0,
            kept: 0,
            rejected: 0,
            whitelisted: true
        }
    );
    // A word with no history at all is the zero value, not an error.
    assert_eq!(p.evidence("zzz"), WordEvidence::default());
}
