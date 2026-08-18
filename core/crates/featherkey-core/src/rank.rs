//! The suggestion-strip blend: everything that turns a keystroke into the words
//! the shell renders.
//!
//! This is the read-only half of the façade (ARCH §9.1 `Suggest`, design option
//! **b**). [`FeatherKeyCore`](crate::FeatherKeyCore) in `lib.rs` owns the state —
//! packs, learned models, momentum; this module owns the *policy* that combines
//! them: the ranked predictor's completions, the shell's device candidates, the
//! correction-signal bias, the language-momentum ordering, and the accent/
//! apostrophe variant guarantee. None of it mutates learned state (the write
//! side lives in `learn.rs`), so the whole path stays safe to run per keystroke.
//!
//! Keeping it out of `lib.rs` is also what keeps both files inside the
//! no-god-file bound (ARCH §6).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use featherkey_candidate_ranker::{LM_WEIGHT_LANG, SOURCE_PRIOR_DEVICE, SOURCE_PRIOR_LEXICON};
use featherkey_contracts::{Candidate, RankedCandidate, Source, TypingContext};
use featherkey_dictionary::Dictionary;
use featherkey_neural_lm::LmScores;
use featherkey_prediction::{StatisticalPredictor, MAX_SUGGESTIONS};

use crate::{FeatherKeyCore, CORRECTION_STICKY_WEIGHT, CORRECTION_UNWANTED_WEIGHT};

/// Weight on a hypothesis's spatial log-probability when it competes in the
/// ranker. Spatial fit nudges; frequency, learning, context and momentum still
/// decide.
const SPATIAL_WEIGHT: f64 = 0.35;

/// Cold-start weight of the `lm_logprob` feature slot: the LM's confidence-
/// gated, uniform-centered next-word log-probability (see
/// [`FeatherKeyCore::rank_features`](crate::rank_features)). At cold start
/// (`NextWordLm::confidence() == 0.0`) the feature itself is the literal
/// `0.0`, so this coefficient has no effect until the LM has warmed up;
/// once warm, it weights the term at unit strength alongside the other
/// linear-parity slots. Kept within
/// `|coeff| * FEATURE_BOUND(20) < PRIOR_OFFSET_C(64)`.
const LM_LOGPROB_COEFF: f32 = 1.0;

/// The deepest index at which the typed token's fold-group variant still counts
/// as reachable by the user (see [`FeatherKeyCore::guarantee_fold_variant`]).
///
/// Index 1, not 0: the guarantee must not displace the top candidate, which is
/// usually what the user is actually typing. It is deliberately far below
/// [`MAX_SUGGESTIONS`] (16) — this list is ranking depth, while the strip shows
/// three, and conflating the two is what let the guarantee pass while showing
/// the user nothing.
const GUARANTEED_SLOT: usize = 1;

/// Bound on the strip's `ln_momentum` feature.
///
/// `Momentum` accumulates a raw weight per language, so `ln` of it is the only
/// **unbounded** slot in an otherwise bounded feature vector, and it grows with
/// every word typed — a measured gap of 4.23 against a lexicon prior of 0.2.
/// Left unbounded, no fixed counterweight stays correct for the life of the
/// install.
///
/// **The clamp must bite for the design to work at all.** Measured: with the
/// bound effectively removed (1000.0), the acceptance table's row 1 fails for
/// every continuation reward up to 3.0 — momentum simply outgrows any of them.
/// The full grid is in the Task 4 audit log of
/// `docs/superpowers/plans/2026-08-18-strip-ranking-rebalance.md`.
///
/// 1.0 is the **largest** bound (so the least disturbance to language ordering)
/// that still admits a reward below the level at which continuation would
/// outrank being sixteen places down the list. Do not raise it without re-running
/// that grid: at 1.5 the table needs a reward of 3.0, which crosses that line.
pub(crate) const MOMENTUM_BOUND: f32 = 1.0;

/// Reward for a candidate that continues the typed prefix rather than
/// correcting it.
///
/// Paired with [`MOMENTUM_BOUND`] and meaningless alone — the two satisfy
/// `K > 2B - SOURCE_PRIOR_LEXICON`, so neither can be tuned independently. 1.5
/// is the smallest reward that passes the acceptance table at `B = 1.0`, and it
/// sits below `ln(MAX_SUGGESTIONS) = 2.77`, the point at which a continuation
/// would outrank a non-continuation sixteen places better placed.
pub(crate) const CONTINUES_PREFIX_COEFF: f32 = 1.5;

/// Cold-start coefficients for the neural re-ranker, one per feature slot in
/// `RankFeatures::to_array` order: `[positional, ln_momentum, is_lexicon,
/// is_device, correction_promote, correction_demote, spatial, lm_logprob,
/// bias]`. Assembled from the *same* source consts the classic linear ranking
/// uses (via `as f32` casts, so a change there can never silently drift the
/// prior — pinned by `prior_coeffs_match_the_source_constants`), so the net
/// reproduces today's order until trained (Task 11+). The unit `1.0`/`-1.0`
/// slots are for features pre-weighted at their call sites; the trailing
/// `0.0` is the bias slot.
pub(crate) const PRIOR_COEFFS: [f32; featherkey_neural_ranker::INPUTS] = [
    1.0,
    LM_WEIGHT_LANG as f32,
    SOURCE_PRIOR_LEXICON as f32,
    SOURCE_PRIOR_DEVICE as f32,
    1.0,
    -1.0,
    SPATIAL_WEIGHT as f32,
    LM_LOGPROB_COEFF,
    CONTINUES_PREFIX_COEFF,
    0.0,
];

impl FeatherKeyCore {
    /// The whole suggestion-strip blend, core-owned (ARCH §9.1 `Suggest`,
    /// option **b**): predictor completions + shell-gathered `device` candidates
    /// → language-momentum ranking → dictionary fold-group variant guarantee.
    /// Read-only — never mutates learned state. The shell just renders the words.
    ///
    /// Ordering within a language is context → learned → bundled rank (via the
    /// ranked predictor); across languages it is the momentum-weighted
    /// [`candidate_ranker`](featherkey_candidate_ranker). Finally the accent/
    /// apostrophe variant of the typed token is guaranteed a slot so a commoner
    /// plain twin (`hell`) cannot crowd out `he'll` — derived from the shipped
    /// lexicons' fold index, never a hand-authored replacement table.
    ///
    /// # Speed (BR-46 / plan Global Constraint)
    /// The learned `freq`/`dict_rank` snapshots handed to the predictor are
    /// **scoped to just this query's completions**, so no whole-vocabulary map is
    /// cloned per keystroke. (The lexicons themselves are cloned into the
    /// predictor exactly as the legacy [`suggest`](Self::suggest) already does;
    /// materialising them is the deferred W4 follow-up.)
    #[must_use]
    pub fn rank_suggestions(
        &mut self,
        preceding: &str,
        prefix: &str,
        device: Vec<Candidate>,
    ) -> Vec<RankedCandidate> {
        let context = self.context.next_counts(preceding);
        let (freq, dict_rank) = self.scoped_learned_snapshots(prefix);
        let lang_lexicons: Vec<(String, Dictionary)> = self
            .packs
            .iter()
            .map(|p| (p.lang.as_str().to_owned(), p.dict.clone()))
            .collect();
        let predictor =
            StatisticalPredictor::new_ranked(lang_lexicons, &freq, &dict_rank, &context);
        let mut cands = predictor.suggest_ranked(&TypingContext {
            preceding: preceding.to_owned(),
            prefix: prefix.to_owned(),
        });
        cands.extend(device);
        // Score every candidate through the neural re-ranker. At cold start its
        // weights are `PRIOR_COEFFS`, so this reproduces the classic linear blend
        // (positional + momentum + source prior + correction net + spatial): the
        // features carry the correction and spatial signals the old per-word bias
        // applied, so no candidate is dropped before its promotion is counted.
        let spatial = self.spatial_hypotheses(prefix);
        for (word, _) in &spatial {
            if !cands.iter().any(|c| &c.word == word) {
                cands.push(Candidate {
                    word: word.clone(),
                    lang: self.primary_lang(),
                    source: Source::Lexicon,
                    // A spatial candidate enters at the back of the lexicon
                    // ordering; its own bias is what lifts it, so it competes
                    // rather than arriving pre-promoted.
                    source_rank: MAX_SUGGESTIONS as u32,
                });
            }
        }
        // The LM's 2-word context for `preceding`, computed once per query.
        let ctx_owned = self.recent.two_word_context(preceding);
        let ctx: Vec<&str> = ctx_owned.iter().map(String::as_str).collect();
        // Word-boundary seeding (Task 6) — see `lm_seed_candidates` docs.
        if prefix.is_empty() {
            cands.extend(self.lm_seed_candidates(&ctx, &cands));
        }
        // Shared by every candidate below — see `lm_scores_for` docs.
        let lm_scores = self.lm_scores_for(&ctx);
        let ranked = featherkey_candidate_ranker::rank_by(&cands, MAX_SUGGESTIONS, |c| {
            self.neural_ranker
                .score(&self.rank_features(c, prefix, &spatial, lm_scores.as_ref()))
        });
        // Cache the shown set so a later strip pick can train the net against what
        // the user saw (Task 12); bounded to one snapshot, overwritten each query.
        self.last_ranked =
            Some(self.snapshot_shown(prefix, &ranked, &cands, &spatial, lm_scores.as_ref()));
        self.guarantee_fold_variant(prefix, ranked)
    }

    /// The LM's next-word distribution for `ctx`, computed with a SINGLE
    /// forward pass ready to share across every candidate in this query
    /// (`rank_by`'s closure and `snapshot_shown`) — instead of each candidate
    /// re-running [`NextWordLm::score_next`](featherkey_neural_lm::NextWordLm::score_next)
    /// (and therefore the full `MlpMulti::forward` + softmax) against the
    /// identical context. `None` at cold start (`confidence() == 0.0`), which
    /// keeps [`Self::rank_features`]'s `lm_logprob` guarantee (`0.0`, never
    /// computed) intact.
    fn lm_scores_for(&self, ctx: &[&str]) -> Option<LmScores> {
        (self.lm.confidence() > 0.0).then(|| self.lm.scores(ctx))
    }

    /// The correction score split into its two non-negative components:
    /// `(promote, demote)`. The neural re-ranker consumes them as independent
    /// features (`correction_promote` weighted `+1`, `correction_demote` `-1`), so
    /// their net reproduces the sticky-fix-minus-unwanted adjustment the classic
    /// linear ranking applied — now expressed as two slots of [`PRIOR_COEFFS`].
    ///
    /// * **`promote`** `CORRECTION_STICKY_WEIGHT * ln(1 + picks)`, or `0.0` when
    ///   `picks == 0` — `picks` is how often the user chose this completion for
    ///   this prefix (`observe_strip_pick`).
    /// * **`demote`** `CORRECTION_UNWANTED_WEIGHT * ln(1 + unwanted)`, or `0.0`
    ///   when `unwanted == 0` — `unwanted` is how often the user deleted and
    ///   retyped this word (`observe_delete_retype`), counted per word. Half the
    ///   promotion weight on purpose: a delete-retype is a weaker, noisier signal.
    ///
    /// Both are always `>= 0.0`.
    pub(crate) fn correction_parts(&self, prefix: &str, word: &str) -> (f64, f64) {
        let picks = self.corrections.pref_count(prefix, word);
        let unwanted = self.corrections.unwanted_count(word);
        let promote = if picks == 0 {
            0.0
        } else {
            CORRECTION_STICKY_WEIGHT * f64::from(1 + picks).ln()
        };
        let demote = if unwanted == 0 {
            0.0
        } else {
            CORRECTION_UNWANTED_WEIGHT * f64::from(1 + unwanted).ln()
        };
        (promote, demote)
    }

    /// The learned `freq` and bundled `dict_rank` snapshots the ranked predictor
    /// needs — restricted to the words that `prefix` actually completes to, so a
    /// keystroke never clones the whole learned/bundled vocabulary. An empty
    /// prefix completes to nothing here (the predictor's empty-prefix branch uses
    /// only `context`), so both maps are empty.
    fn scoped_learned_snapshots(
        &self,
        prefix: &str,
    ) -> (BTreeMap<String, u32>, BTreeMap<String, u32>) {
        if prefix.is_empty() {
            return (BTreeMap::new(), BTreeMap::new());
        }
        let folded = featherkey_fold::fold(prefix);
        let mut words: BTreeSet<String> = BTreeSet::new();
        for p in &self.packs {
            for w in p.dict.fold_prefix(&folded) {
                words.insert(w);
            }
        }
        let mut freq = BTreeMap::new();
        let mut dict_rank = BTreeMap::new();
        for w in &words {
            let f = self.personalization.frequency(w);
            if f > 0 {
                freq.insert(w.clone(), f);
            }
            if let Some(r) = self
                .packs
                .iter()
                .filter_map(|p| p.rank.get(w).copied())
                .min()
            {
                dict_rank.insert(w.clone(), r);
            }
        }
        (freq, dict_rank)
    }

    /// Guarantee the typed token's accent/apostrophe variant a strip slot, exactly
    /// as the Kotlin `SuggestionStrip.withGuaranteedVariant` did — moved core-side
    /// (plan W5 Step 1). The **device**-derived variant stays a thin Kotlin
    /// post-step; this covers the shipped-lexicon fold group only.
    ///
    /// A *slot*, not a mention. This returns [`MAX_SUGGESTIONS`] (16) candidates
    /// but the strip shows three, so "already present in `ranked`" is not the
    /// same as "the user can see it". Treating the two as equal made the
    /// guarantee no-op in exactly the crowded case it exists for: on a device
    /// whose spell checker returned the same words tagged for two languages, the
    /// copies in the warmer language swept the top and pushed `don't` to
    /// position 6 — present, invisible, and counted as satisfied. So a variant
    /// ranked below [`GUARANTEED_SLOT`] is **promoted** to it rather than
    /// skipped; only one at or above it is left alone.
    fn guarantee_fold_variant(
        &self,
        prefix: &str,
        ranked: Vec<RankedCandidate>,
    ) -> Vec<RankedCandidate> {
        if prefix.is_empty() {
            return dedup_cap(ranked, MAX_SUGGESTIONS);
        }
        let variants = self.accent_variants(prefix);
        let visible: HashSet<String> = ranked
            .iter()
            .take(GUARANTEED_SLOT + 1)
            .map(|r| r.word.to_lowercase())
            .collect();
        // Some variant already holds a visible slot: the guarantee is met, and
        // promoting a second one would spend another slot on the same job.
        if variants
            .iter()
            .any(|v| visible.contains(&v.word.to_lowercase()))
        {
            return dedup_cap(ranked, MAX_SUGGESTIONS);
        }
        let Some(variant) = variants.into_iter().next() else {
            return dedup_cap(ranked, MAX_SUGGESTIONS);
        };
        let key = variant.word.to_lowercase();
        let mut out = ranked;
        // Move it if it is already down the list — taking the ranked entry keeps
        // its computed score — otherwise insert the variant itself.
        let promoted = match out.iter().position(|r| r.word.to_lowercase() == key) {
            Some(i) => out.remove(i),
            None => variant,
        };
        let slot = std::cmp::min(GUARANTEED_SLOT, out.len());
        out.insert(slot, promoted);
        dedup_cap(out, MAX_SUGGESTIONS)
    }

    /// Real dictionary words in `prefix`'s **exact** accent-fold group whose
    /// spelling differs from what was typed (`ive → I've`, `voce → você`,
    /// `hell → he'll`, `tambem → também`), best-ranked (commonest) first. Derived
    /// purely from the shipped lexicons via the fold index — the Rust twin of
    /// `Vocabulary.accentVariantsOf`.
    fn accent_variants(&self, prefix: &str) -> Vec<RankedCandidate> {
        let folded = featherkey_fold::fold(prefix);
        let lower_prefix = prefix.to_lowercase();
        let mut seen: HashSet<String> = HashSet::new();
        let mut hits: Vec<(String, String, u32)> = Vec::new();
        for p in &self.packs {
            for w in p.dict.fold_prefix(&folded) {
                // fold_prefix returns prefix matches; keep only the *exact* group.
                if featherkey_fold::fold(&w) != folded || w.to_lowercase() == lower_prefix {
                    continue;
                }
                if !seen.insert(w.to_lowercase()) {
                    continue;
                }
                let rank = self
                    .packs
                    .iter()
                    .filter_map(|q| q.rank.get(&w).copied())
                    .min()
                    .unwrap_or(u32::MAX);
                hits.push((w, p.lang.as_str().to_owned(), rank));
            }
        }
        hits.sort_by_key(|(_, _, rank)| *rank); // most frequent first
        hits.into_iter()
            .map(|(word, lang, _)| {
                let score = featherkey_candidate_ranker::score(
                    &Candidate {
                        word: word.clone(),
                        lang: lang.clone(),
                        source: Source::Lexicon,
                        source_rank: 0,
                    },
                    &self.momentum,
                );
                RankedCandidate { word, lang, score }
            })
            .collect()
    }

    /// LM next-word candidates to union onto an empty-prefix candidate set at
    /// a word boundary (Task 6) — the generalisation payoff: a next-word the
    /// bigram model never recorded for `ctx` can still surface once the LM
    /// ranks it, since its own `lm_logprob` re-ranker feature (not
    /// `source_rank`) is what lifts it, not pre-promotion. Skips any word
    /// already present in `existing` (dedup by word). Mirrors the spatial
    /// seeding block above: language-tagged by the first active pack whose
    /// dictionary contains the word, else [`Self::primary_lang`]; enters at
    /// the back of the lexicon ordering (`source_rank: MAX_SUGGESTIONS`), so
    /// it competes rather than arriving pre-promoted. At cold start (`self.lm`'s
    /// vocab empty) `rank_next` yields nothing, so this is a no-op and
    /// cold-start parity holds untouched.
    fn lm_seed_candidates(&self, ctx: &[&str], existing: &[Candidate]) -> Vec<Candidate> {
        self.lm
            .rank_next(ctx, MAX_SUGGESTIONS)
            .into_iter()
            .filter(|(word, _)| !existing.iter().any(|c| &c.word == word))
            .map(|(word, _)| {
                let lang = self
                    .packs
                    .iter()
                    .find(|p| p.dict.contains(&word))
                    .map_or_else(|| self.primary_lang(), |p| p.lang.as_str().to_owned());
                Candidate {
                    word,
                    lang,
                    source: Source::Lexicon,
                    source_rank: MAX_SUGGESTIONS as u32,
                }
            })
            .collect()
    }
}

/// De-duplicate `words` by lowercased spelling (first occurrence wins, preserving
/// order) and cap to `cap`. Mirrors the Kotlin `SuggestionStrip.dedupCap`.
fn dedup_cap(words: Vec<RankedCandidate>, cap: usize) -> Vec<RankedCandidate> {
    let mut seen: HashSet<String> = HashSet::new();
    words
        .into_iter()
        .filter(|w| seen.insert(w.word.to_lowercase()))
        .take(cap)
        .collect()
}
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests;
