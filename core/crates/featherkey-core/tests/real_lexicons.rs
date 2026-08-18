//! Autocorrect against the **real bundled lexicons**, in a real multilingual
//! configuration (BR-12, BR-18).
//!
//! Every other autocorrect test in this workspace builds a toy lexicon of two to
//! four words, and almost all use a single language — which is therefore always
//! the primary one and always momentum-warm. Two shipped defects were invisible
//! at that scale:
//!
//! * a 4-word lexicon has almost no prefixes for the no-clobber veto to trip on,
//!   so nobody noticed the veto fired for a token that merely *prefixed* a word;
//! * a single-language fixture never has a winner in a language the user has not
//!   been observed writing, so nobody noticed such a winner scores
//!   `ln(momentum FLOOR) = -3.0` and can never clear `AUTOCORRECT_FLOOR`.
//!
//! This suite loads the assets the app actually ships, in the language order of
//! the device that reported the bug (Lëtzebuergesch primary, then English,
//! Portuguese, German, French). It is the only test in the workspace that failed
//! before the fix.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use featherkey_core::FeatherKeyCore;

/// The bundled lexicons, relative to this crate's manifest. Resolved from
/// `CARGO_MANIFEST_DIR` rather than the process working directory so the path
/// cannot silently resolve somewhere else depending on how the test is invoked.
const LEX_REL: &str = "../../../apps/android/ime-service/src/main/assets/lexicons";

/// One shipped lexicon as `(tag, words)` in bundled (frequency) order.
///
/// A missing file **fails** rather than skips: a regression test that quietly
/// skips when its fixture disappears is the exact failure mode this suite exists
/// to prevent.
fn lexicon(tag: &str) -> (String, Vec<String>) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(LEX_REL)
        .join(format!("{tag}.txt"));
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("bundled lexicon {} is required: {e}", path.display()));
    let words = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    (tag.to_owned(), words)
}

/// The reporting device: five concurrently active languages, `lb` primary.
fn device_core() -> FeatherKeyCore {
    FeatherKeyCore::new(
        ["lb", "en", "pt", "de", "fr"]
            .iter()
            .map(|t| lexicon(t))
            .collect(),
    )
    .expect("core")
}

#[test]
fn a_prefix_of_a_word_in_another_language_is_still_corrected() {
    // "teh" is a word in no active language, but it prefixes lb "teheran".
    // `LocaleManager::detect` scores prefix breadth on purpose (ADR-10, so an
    // in-progress token can be attributed to a language) — but a prefix is not a
    // word, and using detect as a validity oracle vetoed this correction (BR-12).
    let mut core = device_core();
    core.observe_language(vec!["en".into()]); // one English word: en is warm
    let got = core.choose_correction("teh", &[], vec![]).expect("ok");
    assert!(got.applied, "a prefix is not a word: {got:?}");
    assert_eq!(got.primary, "the");
}

#[test]
fn a_typo_in_a_non_primary_language_is_corrected_once_that_language_is_observed() {
    // The winner "receive" is English while the primary language is lb. Its
    // score carries `ln(momentum.weight_of("en"))`; once en has been observed
    // that term is ~0 and the winner clears AUTOCORRECT_FLOOR comfortably.
    let mut core = device_core();
    core.observe_language(vec!["en".into()]);
    let got = core.choose_correction("recieve", &[], vec![]).expect("ok");
    assert!(got.applied, "expected a correction, got {got:?}");
    assert_eq!(got.primary, "receive");
}

#[test]
fn an_unobserved_language_withholds_rather_than_applies() {
    // Pins the mechanism rather than leaving it accidental: with momentum never
    // observed, en sits at FLOOR (0.05) and ln(0.05) = -3.0 puts the winner
    // ~2.6 below the floor — further than the gate's bounded ±1.5 residual can
    // ever reach. This is *why* the shell must observe momentum independently of
    // the learning-consent switch; if this test ever starts failing, that
    // coupling has changed and the shell gate should be revisited.
    let mut core = device_core();
    let got = core.choose_correction("recieve", &[], vec![]).expect("ok");
    assert!(!got.applied);
    assert_eq!(got.withheld.as_deref(), Some("receive"));
}

/// The 46 English contractions the bundled lexicon carries — listed literally.
///
/// Deliberately duplicated from `core/tools/apostrophe_forms.py`'s constant
/// rather than derived from it: a test that imports the value it is checking
/// asserts nothing. English contractions are suppletive (`won't` ← *will not*),
/// so unlike the Luxembourgish elisions they cannot be derived from a stem —
/// only 30 of these 46 satisfy any stem rule, and those by coincidence.
const EXPECTED_EN_CONTRACTIONS: [&str; 46] = [
    "we're",
    "it's",
    "we'll",
    "I'm",
    "I've",
    "don't",
    "can't",
    "won't",
    "isn't",
    "aren't",
    "wasn't",
    "weren't",
    "doesn't",
    "didn't",
    "hasn't",
    "haven't",
    "hadn't",
    "wouldn't",
    "couldn't",
    "shouldn't",
    "mustn't",
    "you're",
    "they're",
    "you've",
    "we've",
    "they've",
    "that's",
    "what's",
    "he's",
    "she's",
    "there's",
    "here's",
    "who's",
    "where's",
    "how's",
    "you'll",
    "they'll",
    "you'd",
    "he'd",
    "they'd",
    "he'll",
    "I'll",
    "I'd",
    "let's",
    "she'll",
    "she'd",
];

/// The apostrophe half of `accent_variants`' documented contract
/// (`ive → I've`, `hell → he'll`). The accent half works because accented words
/// ship; these did not, so half a tested contract was unreachable — the core
/// reads only the bundled lexicons, and every apostrophe form had been filtered
/// out of all seven of them (BR-80).
#[test]
fn the_bundled_lexicon_offers_english_contractions() {
    let mut core = device_core();
    for (typed, want) in [
        ("ive", "I've"),
        ("dont", "don't"),
        ("hell", "he'll"),
        // Auto-caps sends the sentence-initial token capitalised, so the device
        // asks for "Dont" where the host test asked for "dont". The fold is
        // case-insensitive, so this must behave identically — it is the seam
        // where learned-vs-vocabulary case has bitten this codebase before.
        ("Dont", "don't"),
        ("Ive", "I've"),
    ] {
        let got = core.rank_suggestions("", typed, vec![]);
        assert!(
            got.iter().any(|c| c.word == want),
            "typing {typed:?} must offer {want:?}; got {:?}",
            got.iter().map(|c| &c.word).collect::<Vec<_>>()
        );
    }
}

/// The Luxembourgish half of the same gap: `d'` elisions are the commonest
/// apostrophe construction in the language.
#[test]
fn the_bundled_lexicon_offers_luxembourgish_elisions() {
    let mut core = device_core();
    let got = core.rank_suggestions("", "deischt", vec![]);
    assert!(
        got.iter().any(|c| c.word == "d'éischt"),
        "typing \"deischt\" must offer \"d'éischt\"; got {:?}",
        got.iter().map(|c| &c.word).collect::<Vec<_>>()
    );
}

/// Rule 1 (BR-80): a word a bundled companion language carries is NOT
/// duplicated into lb's lexicon. `LanguageBundle` activates `de, fr, en`
/// alongside `lb` precisely so the core can code-switch to them. Green today —
/// a guard, not a goal.
#[test]
fn luxembourgish_does_not_duplicate_words_its_companions_carry() {
    let (_, lb) = lexicon("lb");
    for w in ["net", "och", "mat", "dat", "eng", "ass", "sinn", "kann"] {
        assert!(
            !lb.iter().any(|x| x == w),
            "{w} must stay out of lb (rule 1)"
        );
    }
}

/// Rule 2 (BR-80 / BR-12): the lexicon is a spelling authority. `freq/lb.txt`
/// is a web-corpus ranking and holds misspellings; none may enter. `gët` is one
/// edit from `gëtt` — the BR-78 pair — so this guard is load-bearing.
#[test]
fn luxembourgish_admits_no_corpus_misspellings() {
    let (_, lb) = lexicon("lb");
    for w in [
        "gët", "nët", "waat", "emmer", "nemmen", "gudd", "haat", "wees",
    ] {
        assert!(!lb.iter().any(|x| x == w), "{w} is corpus noise (rule 2)");
    }
}

/// The admission rule discriminates: a well-formed elision is admitted, its
/// misspelling is not, and acronyms and proper nouns stay out.
#[test]
fn the_admission_rule_separates_words_from_corpus_noise() {
    let (_, lb) = lexicon("lb");
    let has = |w: &str| lb.iter().any(|x| x == w);
    assert!(has("d'éischt"), "a well-formed elision is admitted");
    assert!(!has("d'eischt"), "its misspelling is not");
    for w in ["d'bgl", "d'qst", "d'angelina", "d'italia"] {
        assert!(!has(w), "{w} is an acronym or a name");
    }
}

/// Every apostrophe word in the Luxembourgish lexicon satisfies the derived
/// admission rule — the stem after the elision is itself a lexicon word.
/// Asserted over the whole set rather than sampled. English is excluded by
/// design (see [`EXPECTED_EN_CONTRACTIONS`]).
/// Two `d'` forms predate the derivation rule: they came from the Hunspell
/// source itself, which vouches for them directly, and their stems (`or`,
/// `union` — both French) sit outside the lb lexicon. They are grandfathered by
/// name rather than through a loophole, and
/// [`the_grandfathered_elisions_are_exactly_these_two`] stops the list growing
/// quietly. (`d'mannst`, the third pre-existing form, needs no exemption — its
/// stem `mannst` is in the lexicon.)
const GRANDFATHERED_LB_ELISIONS: [&str; 2] = ["d'or", "d'union"];

#[test]
fn every_luxembourgish_elision_has_an_authorised_stem() {
    let (_, words) = lexicon("lb");
    let set: std::collections::HashSet<&str> = words.iter().map(String::as_str).collect();
    for w in words
        .iter()
        .filter(|w| w.contains('\''))
        .filter(|w| !GRANDFATHERED_LB_ELISIONS.contains(&w.as_str()))
    {
        let stem = w.split('\'').nth(1).unwrap_or("");
        assert!(
            !stem.is_empty() && set.contains(stem),
            "lb: {w} has no authorised stem — rule 2 breached"
        );
    }
}

/// The grandfather list is closed. Without this, the exemption above would be a
/// place to hide any future word whose stem cannot be justified.
#[test]
fn the_grandfathered_elisions_are_exactly_these_two() {
    let (_, words) = lexicon("lb");
    let set: std::collections::HashSet<&str> = words.iter().map(String::as_str).collect();
    let unauthorised: Vec<&String> = words
        .iter()
        .filter(|w| w.contains('\''))
        .filter(|w| {
            let stem = w.split('\'').nth(1).unwrap_or("");
            stem.is_empty() || !set.contains(stem)
        })
        .collect();
    let mut got: Vec<&str> = unauthorised.iter().map(|w| w.as_str()).collect();
    got.sort_unstable();
    let mut want = GRANDFATHERED_LB_ELISIONS.to_vec();
    want.sort_unstable();
    assert_eq!(got, want, "the grandfathered elision list drifted");
}

/// The English additions are exactly the reviewed 46 — no more, no fewer. An
/// enumerated set is only defensible if it is actually pinned.
#[test]
fn english_contractions_are_exactly_the_reviewed_set() {
    let (_, words) = lexicon("en");
    let mut got: Vec<&str> = words
        .iter()
        .filter(|w| w.contains('\''))
        .map(String::as_str)
        .collect();
    got.sort_unstable();
    let mut want = EXPECTED_EN_CONTRACTIONS.to_vec();
    want.sort_unstable();
    assert_eq!(got, want, "the English contraction set drifted");
}

#[test]
fn a_real_word_in_any_active_language_is_never_clobbered() {
    // The control for the fix. Narrowing validity from "detect says something"
    // to "exactly present in some active lexicon" must not narrow it too far:
    // "adn" is real French (ADN = DNA) and "mundo" real Portuguese, neither in
    // the primary language. Both keep their BR-12/BR-18 veto.
    let mut core = device_core();
    for w in ["adn", "mundo"] {
        let got = core.choose_correction(w, &[], vec![]).expect("ok");
        assert!(!got.applied, "{w} is a real word: {got:?}");
        assert_eq!(got.primary, w);
    }
}

/// The device-candidate set logged from a Pixel 8 Pro (2026-08-17) at the
/// moment the strip went wrong: the OS spell checker returned the same surface
/// words tagged **twice**, once for `en` and once for `pt`. The user writes
/// Portuguese, so the `pt` copies carry warm momentum and sweep the top of the
/// ranking, pushing `don't` — the exact apostrophe variant of what was typed —
/// to position 6, far outside the three slots the strip actually shows.
fn device_spellchecker_candidates() -> Vec<featherkey_contracts::Candidate> {
    [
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
    ]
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

/// The fold-group variant must occupy a **visible** slot, not merely be present
/// somewhere in the sixteen the core returns.
///
/// `guarantee_fold_variant` treated "already in `ranked`" as "already shown", so
/// a variant crowded down to position 6 satisfied the guarantee while being
/// invisible — the guarantee silently no-opped in precisely the crowded case it
/// exists for. Observed on device: typing `dont` offered `font | Sony | dono`
/// and never `don't`.
#[test]
fn the_fold_variant_is_guaranteed_a_visible_slot_not_merely_a_place_in_the_list() {
    let mut core =
        FeatherKeyCore::new(["en", "pt", "lb"].iter().map(|t| lexicon(t)).collect()).expect("core");
    // The device's condition, not a cold core: this user writes Portuguese, so
    // pt momentum is warm while en sits near the floor. That asymmetry is what
    // lets the pt-tagged duplicates outscore every English lexicon candidate.
    for _ in 0..20 {
        core.observe_language(vec!["pt".into()]);
    }
    let got = core.rank_suggestions("", "dont", device_spellchecker_candidates());
    let words: Vec<&str> = got.iter().map(|c| c.word.as_str()).collect();
    let at = words.iter().position(|w| *w == "don't");
    assert!(
        matches!(at, Some(i) if i <= 1),
        "don't must sit in a visible slot (index <= 1), was {at:?} in {words:?}"
    );
}

// ---------------------------------------------------------------------------
// Strip acceptance table (design 2026-08-18 §5). These rows FIX the two ranking
// constants: `MOMENTUM_BOUND` and `CONTINUES_PREFIX_COEFF` are whatever pair
// passes every row with the smallest reward. The table is the measurement; the
// constants are its output — never the other way round.
// ---------------------------------------------------------------------------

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
