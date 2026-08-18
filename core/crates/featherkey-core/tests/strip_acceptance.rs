//! The suggestion strip's ranking acceptance table (design 2026-08-18 §5).
//!
//! These rows FIX the two ranking constants: `MOMENTUM_BOUND` and
//! `CONTINUES_PREFIX_COEFF` are whatever pair passes every row with the smallest
//! reward. The table is the measurement; the constants are its output — never
//! the other way round. The grid of losing pairs is in the plan's audit log.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use featherkey_core::FeatherKeyCore;

mod common;
use common::lexicon;

/// The reproducing condition: real lexicons, en/pt/lb active, `pt` warmed.
/// A cold core does not show the defect at all, which is why every existing
/// test missed it.
fn pt_dominant_core() -> FeatherKeyCore {
    let mut core =
        FeatherKeyCore::new(["en", "pt", "lb"].iter().map(|t| lexicon(t)).collect()).expect("core");
    for _ in 0..20 {
        core.observe_language(vec!["pt".into()]);
    }
    core
}

fn device(words: &[(&str, &str)]) -> Vec<featherkey_contracts::Candidate> {
    words
        .iter()
        .enumerate()
        .map(|(i, (w, lang))| featherkey_contracts::Candidate {
            word: (*w).to_owned(),
            lang: (*lang).to_owned(),
            source: featherkey_contracts::Source::Device,
            source_rank: i as u32,
        })
        .collect()
}

/// Membership in the three slots the strip actually shows — not an exact
/// ordering, so the table pins behaviour rather than incidental score ties.
fn top3(
    core: &mut FeatherKeyCore,
    prefix: &str,
    dev: Vec<featherkey_contracts::Candidate>,
) -> Vec<String> {
    core.rank_suggestions("", prefix, dev)
        .into_iter()
        .take(3)
        .map(|c| c.word)
        .collect()
}

const HEL_DEVICE: [(&str, &str); 3] = [("gel", "pt"), ("bel", "pt"), ("Helena", "pt")];

/// Row 1 — the reported defect. An exact continuation in a cold language must
/// be reachable, not buried by a warm language's non-matching corrections.
#[test]
fn row1_a_continuation_in_a_cold_language_reaches_the_strip() {
    let mut core = pt_dominant_core();
    let got = top3(&mut core, "hel", device(&HEL_DEVICE));
    assert!(
        got.iter().any(|w| w == "help"),
        "expected `help` in {got:?}"
    );
}

/// Row 2 — the device's value is not thrown away. `Helena` continues `hel` and
/// comes from the OS dictionary (contacts/personal), which we cannot supply.
#[test]
fn row2_a_continuing_device_word_still_surfaces() {
    let mut core = pt_dominant_core();
    let got = top3(&mut core, "hel", device(&HEL_DEVICE));
    assert!(
        got.iter().any(|w| w == "Helena"),
        "expected `Helena` in {got:?}"
    );
}

/// Row 3 — a non-continuing candidate must stay reachable when continuations
/// do not fill the strip, so the reward cannot starve the strip of corrections.
///
/// The design's original row asserted `teh` offers `the`. That was wrong, and
/// neutralising **both** constants proved it: the result is `["teheran"]` either
/// way. `the` is a *correction*, produced by `choose_correction` (which has its
/// own test), not by `rank_suggestions` — the strip does completions plus device
/// candidates. The row was testing a path the strip never had.
#[test]
fn row3_a_non_continuing_candidate_stays_reachable() {
    let mut core = pt_dominant_core();
    // "hte" has no bundled continuation, so the device's correction is all
    // there is — the strip must offer it rather than go empty.
    let got = top3(&mut core, "hte", device(&[("the", "en")]));
    assert!(got.iter().any(|w| w == "the"), "expected `the` in {got:?}");
}

/// Row 4 — BR-80 regression: the apostrophe variant keeps its guaranteed slot.
#[test]
fn row4_the_apostrophe_variant_keeps_its_guaranteed_slot() {
    let mut core = pt_dominant_core();
    let dev = device(&[
        ("don't", "en"),
        ("font", "en"),
        ("song", "en"),
        ("Sony", "en"),
        ("done", "en"),
        ("font", "pt"),
        ("Sony", "pt"),
        ("dono", "pt"),
        ("Rony", "pt"),
        ("fonte", "pt"),
    ]);
    let got = top3(&mut core, "dont", dev);
    assert!(
        got.iter().any(|w| w == "don't"),
        "expected `don't` in {got:?}"
    );
}

/// Row 5 — BR-80 regression, Luxembourgish half.
#[test]
fn row5_the_luxembourgish_elision_still_reaches_the_strip() {
    let mut core = pt_dominant_core();
    let got = top3(&mut core, "deischt", vec![]);
    assert!(
        got.iter().any(|w| w == "d'éischt"),
        "expected `d'éischt` in {got:?}"
    );
}

/// Row 6 — momentum must still do its job: for a Portuguese-dominant user, a
/// Portuguese continuation leads.
#[test]
fn row6_momentum_still_orders_the_dominant_language_first() {
    let mut core = pt_dominant_core();
    let got = top3(&mut core, "obrig", vec![]);
    assert!(
        got.iter().any(|w| w == "obrigado"),
        "expected `obrigado` in {got:?}"
    );
}

/// Row 7 — with no momentum asymmetry the behaviour is unchanged.
#[test]
fn row7_a_cold_core_still_offers_the_continuation() {
    let mut core =
        FeatherKeyCore::new(["en", "pt", "lb"].iter().map(|t| lexicon(t)).collect()).expect("core");
    let got = top3(&mut core, "hel", device(&HEL_DEVICE));
    assert!(
        got.iter().any(|w| w == "help"),
        "expected `help` in {got:?}"
    );
}
