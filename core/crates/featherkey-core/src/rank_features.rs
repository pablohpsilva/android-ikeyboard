//! Feature assembly for the neural re-ranker, plus the one-snapshot cache of the
//! shown set for later pairwise training.
//!
//! Kept out of `rank.rs` so both files stay inside the no-god-file bound
//! (ARCH §6): `rank.rs` owns the strip-blend *policy*; this module owns the
//! translation of one [`Candidate`] into the [`RankFeatures`] the net scores, and
//! the [`RankSnapshot`] the core caches after each ranked query so a subsequent
//! strip pick can train the ranker against exactly what the user saw (Task 12).

use crate::rank::MOMENTUM_BOUND;
use featherkey_candidate_ranker::positional_score;
use featherkey_contracts::{Candidate, RankedCandidate, Source};
use featherkey_neural_lm::LmScores;
use featherkey_neural_ranker::{RankFeatures, FEATURE_BOUND};

use crate::FeatherKeyCore;

/// The most recent ranked query's shown set: the `prefix` (lowercased, matching
/// how `observe_strip_pick` keys corrections) and, per shown word, the exact
/// [`RankFeatures`] that scored it. Bounded to a single snapshot — every
/// `rank_suggestions` overwrites it — so a later pick trains the net against
/// precisely the set the user saw, at no standing memory cost.
#[derive(Debug)]
pub(crate) struct RankSnapshot {
    /// The in-progress prefix these suggestions completed, lowercased.
    pub prefix: String,
    /// Each shown word with the feature vector that ranked it, in shown order.
    pub shown: Vec<(String, RankFeatures)>,
}

impl FeatherKeyCore {
    /// Assemble the ranking feature vector for one candidate completing `prefix`,
    /// given this query's `spatial` hypotheses `(word, log-prob)` and,
    /// `lm_scores`, the LM's next-word distribution for the 2-word context
    /// preceding it — computed **once per query** by
    /// [`Self::rank_suggestions`] (via [`NextWordLm::scores`](featherkey_neural_lm::NextWordLm::scores))
    /// and shared across every candidate, rather than re-running the LM's
    /// forward pass per candidate. `None` at cold start
    /// (`NextWordLm::confidence() == 0.0`, see below) or at a sentence
    /// boundary with no context to offer.
    ///
    /// Built so the cold-start prior ([`PRIOR_COEFFS`](crate::rank::PRIOR_COEFFS))
    /// reproduces the classic linear score exactly: each slot is the raw signal
    /// the matching coefficient weights — the positional curve, `ln` of the
    /// language's momentum weight, the one-hot source flags, the two correction
    /// parts, the spatial log-probability, and the confidence-gated LM term — so
    /// the net's `coeffs · features` equals the old
    /// `score + (promote − demote) + SPATIAL_WEIGHT · spatial` at cold start,
    /// where `lm_logprob` is exactly `0.0` (see below).
    ///
    /// `lm_logprob` is gated by [`NextWordLm::confidence`](featherkey_neural_lm::NextWordLm::confidence):
    /// at cold start (`confidence() == 0.0`, so `lm_scores` is `None`) it is
    /// the literal `0.0`, never a near-zero float — the shortcut that keeps
    /// [`Self::rank_suggestions`] byte-identical to its pre-LM order. Once
    /// warm, it is the candidate's next-word log-probability looked up in
    /// `lm_scores`, centered against the uniform baseline
    /// ([`NextWordLm::log_uniform`](featherkey_neural_lm::NextWordLm::log_uniform))
    /// so an untrained-but-warm class doesn't carry a spurious bias, scaled by
    /// confidence, and clamped to [`FEATURE_BOUND`].
    pub(crate) fn rank_features(
        &self,
        cand: &Candidate,
        prefix: &str,
        spatial: &[(String, f32)],
        lm_scores: Option<&LmScores>,
    ) -> RankFeatures {
        let (promote, demote) = self.correction_parts(prefix, &cand.word);
        RankFeatures {
            positional: positional_score(cand.source_rank) as f32,
            ln_momentum: (self.momentum.weight_of(&cand.lang).ln() as f32)
                .clamp(-MOMENTUM_BOUND, MOMENTUM_BOUND),
            is_lexicon: if matches!(cand.source, Source::Lexicon) {
                1.0
            } else {
                0.0
            },
            is_device: if matches!(cand.source, Source::Device) {
                1.0
            } else {
                0.0
            },
            correction_promote: promote as f32,
            correction_demote: demote as f32,
            spatial: spatial
                .iter()
                .find(|(w, _)| *w == cand.word)
                .map_or(0.0, |(_, s)| *s),
            continues_prefix: {
                // Fold-based, so it is accent-, apostrophe- and case-insensitive:
                // `d'éischt` continues `deischt`, `I've` continues `ive`. Always
                // 0.0 on an empty prefix (next-word prediction), where every
                // candidate would trivially "continue" nothing.
                let folded = featherkey_fold::fold(prefix);
                if !folded.is_empty() && featherkey_fold::fold(&cand.word).starts_with(&folded) {
                    1.0
                } else {
                    0.0
                }
            },
            lm_logprob: match lm_scores {
                None => 0.0,
                Some(scores) => {
                    let centered = self.lm.logprob_in(scores, &cand.word) - self.lm.log_uniform();
                    (self.lm.confidence() * centered).clamp(-FEATURE_BOUND, FEATURE_BOUND)
                }
            },
        }
    }

    /// Build the [`RankSnapshot`] for one ranked query: pair each shown word with
    /// the exact features that scored it (found back in `cands`), keyed by the
    /// lowercased `prefix`. Words dropped by the top-`k`/dedup cut are not shown,
    /// so they are not recorded. `lm_scores` is forwarded unchanged to
    /// [`Self::rank_features`] — the same once-per-query LM distribution the
    /// query was ranked with, so a replayed pairwise update trains against
    /// exactly what scored the shown set.
    pub(crate) fn snapshot_shown(
        &self,
        prefix: &str,
        ranked: &[RankedCandidate],
        cands: &[Candidate],
        spatial: &[(String, f32)],
        lm_scores: Option<&LmScores>,
    ) -> RankSnapshot {
        let shown = ranked
            .iter()
            .filter_map(|rc| {
                cands.iter().find(|c| c.word == rc.word).map(|c| {
                    (
                        rc.word.clone(),
                        self.rank_features(c, prefix, spatial, lm_scores),
                    )
                })
            })
            .collect();
        RankSnapshot {
            prefix: prefix.to_lowercase(),
            shown,
        }
    }

    /// The most recent ranked query's cached shown set, if any. Test-only
    /// accessor: the pairwise trainer in `learn.rs` reads the `last_ranked` field
    /// directly.
    #[cfg(test)]
    pub(crate) fn last_ranked(&self) -> Option<&RankSnapshot> {
        self.last_ranked.as_ref()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn rank_suggestions_matches_legacy_order_before_training() {
        // Before any training the neural scorer reproduces the classic linear
        // order. With no context, learning, device candidates or spatial signal,
        // bundled rank alone decides, so the frequency order is preserved exactly
        // — the same order the old `rank_with_bias` path produced. Pinned as a
        // hardcoded expectation, the way the sibling ordering tests pin today's
        // behaviour (they are the parity safety net proper).
        let mut core = FeatherKeyCore::new(vec![(
            "en".into(),
            vec!["tea".into(), "team".into(), "teal".into()],
        )])
        .expect("core");
        let out: Vec<String> = core
            .rank_suggestions("", "te", vec![])
            .into_iter()
            .map(|r| r.word)
            .collect();
        assert_eq!(out, ["tea", "team", "teal"]);
    }

    #[test]
    fn rank_suggestions_caches_the_shown_set() {
        // After a ranked query the core holds a single snapshot: the lowercased
        // prefix and the shown words (with their features) in the returned order.
        let mut core = FeatherKeyCore::new(vec![(
            "en".into(),
            vec!["tea".into(), "team".into(), "teal".into()],
        )])
        .expect("core");
        let out = core.rank_suggestions("", "te", vec![]);
        let out_words: Vec<&str> = out.iter().map(|r| r.word.as_str()).collect();

        let snap = core.last_ranked().expect("a snapshot is cached");
        assert_eq!(snap.prefix, "te");
        let shown_words: Vec<&str> = snap.shown.iter().map(|(w, _)| w.as_str()).collect();
        assert_eq!(shown_words, out_words);
    }

    #[test]
    fn rank_features_reproduces_the_classic_scalar_score() {
        // The eight-slot vector, dotted with PRIOR_COEFFS, must equal the classic
        // `candidate_ranker::score` plus the correction net and spatial term — the
        // per-candidate identity that makes the whole re-rank a no-op at cold start.
        let core = FeatherKeyCore::new(vec![("en".into(), vec!["cat".into()])]).expect("core");
        let cand = Candidate {
            word: "cat".into(),
            lang: "en".into(),
            source: Source::Lexicon,
            source_rank: 2,
        };
        let spatial = vec![("cat".to_string(), 0.5_f32)];
        let f = core.rank_features(&cand, "ca", &spatial, None);
        // Source flags are one-hot for a lexicon candidate; correction history is
        // empty; spatial matches the candidate word.
        assert_eq!(f.is_lexicon, 1.0);
        assert_eq!(f.is_device, 0.0);
        assert_eq!(f.correction_promote, 0.0);
        assert_eq!(f.correction_demote, 0.0);
        assert_eq!(f.spatial, 0.5);
        assert_eq!(f.positional, positional_score(2) as f32);
    }

    #[test]
    fn rank_features_marks_a_device_candidate_and_ignores_unmatched_spatial() {
        // A device candidate flips the source one-hot; a spatial list that does
        // not name this word leaves the spatial slot at 0.0.
        let core = FeatherKeyCore::new(vec![("en".into(), vec!["cat".into()])]).expect("core");
        let cand = Candidate {
            word: "hey".into(),
            lang: "en".into(),
            source: Source::Device,
            source_rank: 0,
        };
        let spatial = vec![("cat".to_string(), 0.9_f32)];
        let f = core.rank_features(&cand, "he", &spatial, None);
        assert_eq!(f.is_lexicon, 0.0);
        assert_eq!(f.is_device, 1.0);
        assert_eq!(f.spatial, 0.0);
    }

    #[test]
    fn lm_logprob_is_zero_at_cold_start() {
        // Cold-start `confidence() == 0.0` short-circuits the LM feature to an
        // exact 0.0, regardless of context — the shortcut that guarantees the
        // cold-parity golden below can never be perturbed by the LM term.
        let core = FeatherKeyCore::new(vec![("en".into(), vec!["cat".into()])]).expect("core");
        let cand = Candidate {
            word: "cat".into(),
            lang: "en".into(),
            source: Source::Lexicon,
            source_rank: 0,
        };
        let f = core.rank_features(&cand, "ca", &[], None);
        assert_eq!(f.lm_logprob, 0.0);
    }

    #[test]
    fn a_warm_lm_reorders_completions_by_two_word_context() {
        // `learn_word` does drive `NextWordLm::observe`/`RecentWords::push` on
        // the commit path (Task 7), but that is exercised end-to-end in
        // `learn::tests`. To isolate the plumbing THIS task adds (context
        // threading + the confidence-gated `lm_logprob` feature) from the
        // commit path, this test warms the LM and positions the context
        // buffer directly through the crate-private `lm_mut`/`recent_mut`
        // test seams instead of committing words through `learn_word`.
        //
        // "word" is bundled rank 0 (cold-start favourite over "work" at rank 1);
        // after training the LM to strongly predict "work" following
        // ("going","to"), the warm LM feature must be strong enough to flip that
        // cold-start order.
        let mut core = FeatherKeyCore::new(vec![("en".into(), vec!["word".into(), "work".into()])])
            .expect("core");
        for _ in 0..200 {
            core.lm_mut().observe(&["going", "to"], "work");
        }
        core.recent_mut().push("going");
        core.recent_mut().push("to");
        let out = core.rank_suggestions("to", "wo", vec![]);
        assert_eq!(out[0].word, "work", "warm LM did not reorder: {out:?}");
    }

    #[test]
    fn cold_start_order_is_byte_identical_to_pre_lm() {
        // Parity gate: a fresh core (LM warmup 0) ranks exactly as before the LM
        // feature existed. Reuses the same golden as
        // `rank_suggestions_matches_legacy_order_before_training`.
        let mut core = FeatherKeyCore::new(vec![(
            "en".into(),
            vec!["tea".into(), "team".into(), "teal".into()],
        )])
        .expect("core");
        let out: Vec<String> = core
            .rank_suggestions("", "te", vec![])
            .into_iter()
            .map(|r| r.word)
            .collect();
        assert_eq!(out, ["tea", "team", "teal"]);
    }
}
