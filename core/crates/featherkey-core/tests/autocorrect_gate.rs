//! Task 12 — the personalized autocorrect gate, end-to-end via the public API.
//!
//! Pins the BDD scenarios in `core/features/autocorrect-gate.feature`: a strong
//! correction still applies at cold start; one revert stops that correction
//! recurring (BR-77 — it used to take eight, and the gate alone did the work);
//! reverts on other words still train the gate; a known/intended word is never
//! clobbered no matter how eager the gate has become (the no-clobber veto is
//! absolute and runs *before* the gate is ever consulted); and a sensitive
//! field records nothing, so the identical revert sequence that suppresses the
//! correction in an ordinary field leaves it fully applying there.
//!
//! Unlike the module-internal unit tests in `correct.rs`/`learn.rs` (which
//! reach `pub(crate)` fields for fine-grained assertions), everything here goes
//! through `FeatherKeyCore`'s public surface only — `choose_correction` and
//! `observe_autocorrect_outcome` — the same surface the shell (and the UniFFI
//! layer) calls.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use featherkey_core::{AutocorrectOutcome, FeatherKeyCore, SensitiveContextSource};

/// An ordinary field: outcomes are recorded and train the gate.
struct Ordinary;
impl SensitiveContextSource for Ordinary {
    fn is_sensitive(&self) -> bool {
        false
    }
}

/// A sensitive field (password/OTP): outcomes MUST be dropped (E-2, BR-26).
struct Sensitive;
impl SensitiveContextSource for Sensitive {
    fn is_sensitive(&self) -> bool {
        true
    }
}

/// The Background: a frequency-ordered English lexicon ("cat" is the commonest
/// word, "bat" the rarest). "xat" is one substitution from all four, so the
/// commonest-neighbour rule (and the sticky fix) both pick "cat" — a
/// high-confidence winner (~0.749), well above `AUTOCORRECT_FLOOR` (0.3), so it
/// applies even at cold start (mirrors `correct::gate_tests::en_core`).
fn core() -> FeatherKeyCore {
    FeatherKeyCore::new(vec![(
        "en".to_owned(),
        vec![
            "cat".to_owned(),
            "dog".to_owned(),
            "hat".to_owned(),
            "bat".to_owned(),
        ],
    )])
    .expect("valid single-language core")
}

#[test]
fn a_strong_correction_still_applies_at_cold_start() {
    let mut fk = core();
    let got = fk.choose_correction("xat", &[], vec![]).expect("ok");
    assert!(
        got.applied,
        "a high-confidence correction must apply at cold start"
    );
    assert_eq!(got.primary, "cat");
}

/// BR-77 retired this test's original premise, and the replacement records why.
///
/// It used to revert "xat" **eight** times and assert the gate had pushed the
/// correction under its floor while still surfacing `withheld: Some("cat")` for
/// the counterfactual signal. That took eight reverts because suppression was
/// the gate's job alone.
///
/// Since BR-77 a single revert makes "xat" the user's own word, so the
/// no-clobber veto (BR-12) fires first and `choose_correction` returns before
/// the gate is consulted at all — which is why `withheld` is now `None`. The
/// user gets what they asked for after one correction instead of eight, and
/// this asserts that stronger claim rather than the old weaker one.
#[test]
fn reverting_a_correction_once_stops_it_recurring() {
    let mut fk = core();
    let first = fk.choose_correction("xat", &[], vec![]).expect("ok");
    assert!(
        first.applied,
        "the fixture must actually correct 'xat' — otherwise this proves nothing"
    );
    fk.observe_autocorrect_outcome(AutocorrectOutcome::Reverted, &Ordinary);

    let got = fk.choose_correction("xat", &[], vec![]).expect("ok");
    assert!(
        !got.applied,
        "one revert must be enough to stop the keyboard fighting the user"
    );
    assert_eq!(
        got.primary, "xat",
        "an unapplied correction leaves the typed token untouched"
    );
    assert_eq!(
        got.withheld.as_deref(),
        None,
        "the veto runs before the gate, so there is no withheld winner to report"
    );
}

/// The gate still trains on reverts — BR-77 short-circuits the *repeat* of one
/// word, not the feature-based learning that generalizes across words. Reverts
/// on one typo must still move the gate's residual for another.
#[test]
fn a_revert_still_trains_the_gate_for_other_words() {
    let mut fk = core();
    let before = fk
        .choose_correction("bxt", &[], vec![])
        .expect("ok")
        .applied;
    // Each word can contribute only ONE revert now (the second time round it is
    // the user's own word), so the eight-ish updates the gate needs to cross its
    // floor have to come from eight different words.
    for typo in [
        "xat", "xog", "xot", "xas", "cxt", "dxg", "hxt", "cax", "dox", "hax",
    ] {
        let _ = fk.choose_correction(typo, &[], vec![]).expect("ok");
        fk.observe_autocorrect_outcome(AutocorrectOutcome::Reverted, &Ordinary);
    }
    // "bxt" was never typed by the user, so it has no standing of its own; any
    // change here is the gate's doing, not the BR-77 veto's.
    let after = fk
        .choose_correction("bxt", &[], vec![])
        .expect("ok")
        .applied;
    assert!(
        before && !after,
        "reverts elsewhere must still push an untouched word's correction under \
         the floor (before={before}, after={after})"
    );
}

#[test]
fn a_known_word_is_never_clobbered_regardless_of_gate_state() {
    let mut fk = core();
    // Drive the gate through a long run of confirming (Reached) outcomes on an
    // unrelated correction first. This is deliberately a no-op for the
    // assertion below (a known word never reaches the gate at all — see next
    // comment) — it is here to make that structural fact explicit rather than
    // leave it implicit at the untrained cold-start prior, and to guard
    // against a future regression that made the veto gate-state-dependent.
    for _ in 0..200 {
        let _ = fk.choose_correction("xat", &[], vec![]).expect("ok");
        fk.observe_autocorrect_outcome(AutocorrectOutcome::Reached, &Ordinary);
    }
    // "cat" IS the intended word: the no-clobber veto (BR-12) is absolute and
    // runs before the gate is even consulted (`choose_correction` returns the
    // no-clobber outcome verbatim whenever `assessment.available` is `None`),
    // so the gate's trained state above can have no bearing on this outcome.
    let got = fk.choose_correction("cat", &[], vec![]).expect("ok");
    assert!(
        !got.applied,
        "a word the user clearly intended must never be corrected, regardless of gate state"
    );
    assert_eq!(got.primary, "cat");
}

#[test]
fn a_sensitive_field_records_nothing_for_the_gate() {
    let mut fk = core();
    // A revert sequence that in an ordinary field would suppress this after the
    // very first one (see `reverting_a_correction_once_stops_it_recurring`)
    // must leave it fully applying here — proving the sensitive-field gate
    // drops the signal entirely, rather than merely training it more slowly.
    // Eight rounds, not one, so the assertion also covers the gate path.
    for _ in 0..8 {
        let _ = fk.choose_correction("xat", &[], vec![]).expect("ok");
        fk.observe_autocorrect_outcome(AutocorrectOutcome::Reverted, &Sensitive);
    }
    let got = fk.choose_correction("xat", &[], vec![]).expect("ok");
    assert!(
        got.applied,
        "a sensitive-field revert must not move the gate (else it would have suppressed this too)"
    );
    assert_eq!(got.primary, "cat");
}
