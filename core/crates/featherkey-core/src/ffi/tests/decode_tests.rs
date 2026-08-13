//! Unit tests for `ffi/decode.rs` — the file was at **0.00% line coverage**
//! before this one existed: not one of `decode`, `suggest`, `decode_gesture`,
//! `rank_suggestions` or `rank` had a pure-Rust test, only on-device use.
//!
//! What is worth testing in a thin adapter is its *mapping*: the `i32`
//! saturations that spec §0.1's portable subset forces, the documented
//! negative-`k` clamp, and the rank-as-score contract `decode_gesture` promises
//! so the shell need not re-sort.

use super::super::*;

fn core() -> std::sync::Arc<KeyboardCore> {
    let dir = tempfile::tempdir().expect("tempdir");
    KeyboardCore::open(
        dir.path()
            .join("decode.redb")
            .to_string_lossy()
            .into_owned(),
        vec![7u8; 32],
        vec![LanguagePack {
            tag: "en".into(),
            words: vec!["cat".into(), "car".into(), "cart".into(), "dog".into()],
            proper: vec![],
        }],
    )
    .expect("open")
}

fn cand(word: &str, lang: &str, rank: i32) -> FfiRankCandidate {
    FfiRankCandidate {
        word: word.into(),
        lang: lang.into(),
        source: FfiSource::Device,
        source_rank: rank,
    }
}

// ---- decode ----------------------------------------------------------------

#[test]
fn decode_resolves_a_touch_to_a_key_on_the_active_layout() {
    let c = core();
    let keys = c.layout_keys();
    let k = keys.first().expect("the layout has keys");
    let got = c
        .decode(k.x + k.width / 2.0, k.y + k.height / 2.0)
        .expect("a touch inside a key decodes");
    assert_eq!(got.best.as_deref(), Some(k.label.as_str()));
    assert!(
        got.candidates.iter().any(|cd| cd.key == k.label),
        "the best key must also appear among the candidates"
    );
}

#[test]
fn decode_candidates_carry_a_confidence() {
    let c = core();
    let k = c.layout_keys().into_iter().next().expect("keys");
    let got = c.decode(k.x + 1.0, k.y + 1.0).expect("ok");
    assert!(
        got.candidates.iter().all(|cd| cd.confidence.is_finite()),
        "a NaN confidence would sort unpredictably in the shell"
    );
}

// ---- suggest ---------------------------------------------------------------

#[test]
fn suggest_completes_a_prefix() {
    let c = core();
    let out = c.suggest(String::new(), "ca".into());
    assert!(out.iter().any(|s| s.word == "cat"));
    assert!(out.iter().all(|s| s.word.starts_with("ca")));
}

#[test]
fn suggest_returns_nothing_for_a_prefix_no_word_starts_with() {
    let c = core();
    assert!(c.suggest(String::new(), "zzzz".into()).is_empty());
}

#[test]
fn suggest_scores_never_wrap_negative() {
    // The score crosses the boundary as `i32::try_from(u32).unwrap_or(i32::MAX)`
    // — a saturation, not a cast. `as i32` would turn any score above 2^31 into
    // a negative number and invert the strip's order.
    let c = core();
    assert!(c
        .suggest(String::new(), "ca".into())
        .iter()
        .all(|s| s.score >= 0));
}

// ---- decode_gesture --------------------------------------------------------

#[test]
fn decode_gesture_scores_are_the_zero_based_rank() {
    // The documented contract: "`score` on each suggestion is its 0-based rank
    // (0 = best), so the shell renders in order without re-sorting."
    let c = core();
    let keys = c.layout_keys();
    let pts: Vec<FfiPoint> = keys
        .iter()
        .take(6)
        .map(|k| FfiPoint {
            x: k.x + k.width / 2.0,
            y: k.y + k.height / 2.0,
        })
        .collect();
    let out = c.decode_gesture(pts);
    for (i, s) in out.iter().enumerate() {
        assert_eq!(
            s.score,
            i32::try_from(i).unwrap_or(i32::MAX),
            "position {i} must carry its own rank as the score"
        );
    }
}

#[test]
fn decode_gesture_returns_nothing_for_too_few_points() {
    let c = core();
    assert!(c.decode_gesture(vec![]).is_empty());
    assert!(c
        .decode_gesture(vec![FfiPoint { x: 1.0, y: 1.0 }])
        .is_empty());
}

// ---- rank ------------------------------------------------------------------

#[test]
fn rank_clamps_a_negative_k_to_zero_rather_than_erroring() {
    // Documented intent: "A negative `k` is clamped to zero rather than
    // rejected". The failure mode this guards is `k as usize`, which turns -1
    // into usize::MAX and asks for the whole vocabulary.
    let c = core();
    assert!(c.rank(vec![cand("cat", "en", 0)], -1).is_empty());
}

#[test]
fn rank_returns_at_most_k_results() {
    let c = core();
    let got = c.rank(
        vec![
            cand("cat", "en", 0),
            cand("dog", "en", 1),
            cand("car", "en", 2),
        ],
        2,
    );
    assert!(got.len() <= 2, "asked for 2, got {}", got.len());
}

#[test]
fn rank_preserves_each_candidates_language() {
    let c = core();
    let got = c.rank(vec![cand("cat", "en", 0)], 5);
    assert!(
        got.iter().all(|r| r.lang == "en"),
        "the language tag must survive the round trip — the shell uses it to \
         attribute the pick back to a language"
    );
}

#[test]
fn rank_accepts_a_negative_source_rank_by_clamping_it() {
    // FfiRankCandidate -> Candidate clamps a negative source_rank to 0 (best).
    // A misbehaving shell must not be able to panic the core.
    let c = core();
    let got = c.rank(vec![cand("cat", "en", -7)], 5);
    assert!(got.iter().any(|r| r.word == "cat"));
}

// ---- rank_suggestions ------------------------------------------------------

#[test]
fn rank_suggestions_blends_completions_with_device_candidates() {
    let c = core();
    let got = c.rank_suggestions(String::new(), "ca".into(), vec![cand("cart", "en", 0)]);
    assert!(!got.is_empty());
    assert!(got.iter().all(|r| !r.word.is_empty()));
}

#[test]
fn rank_suggestions_with_no_device_candidates_still_completes() {
    let c = core();
    let got = c.rank_suggestions(String::new(), "ca".into(), vec![]);
    assert!(
        got.iter().any(|r| r.word == "cat"),
        "an empty device list must not suppress the core's own completions"
    );
}
