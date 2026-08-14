//! FeatherKey composition façade.
//!
//! This is the **composition root** for the Rust core (ARCH §9.3): the single
//! place that names concrete types and wires the domain crates behind the
//! `contracts` ports. Everywhere else depends on traits; here we assemble
//! [`NearestKeyDecoder`], [`StatisticalPredictor`], [`NoClobberCorrector`],
//! [`LocaleManager`], [`Personalization`], [`TouchModel`] and the
//! [`SecureStore`] adapter into one [`FeatherKeyCore`] handle, and expose the
//! narrow use-case API the shell calls (ARCH §9.1: decode, suggest, correct,
//! switch/active languages, learn-from-input, manage-user-dictionary).
//!
//! # UniFFI surface
//! The public methods are authored **UniFFI-ready** — owned plain types
//! (`String`, `f32`, `bool`, flat structs/enums) cross the boundary, and every
//! fallible call returns [`FeatherKeyError`], which has a `Display` message. The
//! actual `#[uniffi::export]` scaffolding and Kotlin-binding generation are
//! applied in Wave 5 (ADR-18): the workspace forbids `unsafe`, which UniFFI's
//! generated scaffolding requires, and binding generation needs the Android NDK.
//! Keeping the surface FFI-shaped now means Wave 5 annotates, it does not redesign.
//!
//! # E-2 — sensitive-context ordering (BR-26)
//! Every learning entry point ([`FeatherKeyCore::learn_word`],
//! [`FeatherKeyCore::observe_tap`]) consults [`SensitivityPolicy`] *before*
//! touching any learned state, so a keystroke typed into a password/OTP field is
//! dropped before it can be observed. This ordering is proven by the property
//! test in `tests/e2_sensitive_ordering.rs`.

mod correct;
mod correction_events;
mod decode_api;
mod diagnostics_api;
mod editing_api;
mod emoji_api;
mod error;
mod gesture;
mod keymap_api;
mod lang_api;
mod layout_api;
mod learn;
mod packs;
mod propercase;
mod rank;
mod rank_features;
mod recent;
mod spatial;
mod typing;

#[cfg(feature = "uniffi")]
mod ffi;

#[cfg(feature = "uniffi")]
uniffi::setup_scaffolding!();

pub use crate::correct::AutocorrectOutcome;
pub use crate::error::FeatherKeyError;

// Re-exported so the shell depends only on this façade, never on the internal
// crates directly (SEDD §3.6, EP-3 boundary).
pub use featherkey_contracts::{
    Candidate, Correction, Namespace, RankedCandidate, SecureStore, SensitiveContextSource,
    StoreError, Suggestion, Suggestions, Token, TypingContext,
};
pub use featherkey_diagnostics::{DiagnosticCode, DiagnosticEvent};
pub use featherkey_layout_engine::{LatinLayout, Layout, LayoutKind};
pub use featherkey_secure_store::RedbSecureStore;

use featherkey_autocorrect_gate::AutocorrectGate;
use featherkey_context::Context;
use featherkey_correction_events::CorrectionDetector;
use featherkey_corrections::Corrections;
use featherkey_diagnostics::Diagnostics;
use featherkey_input_decoder::NearestKeyDecoder;
use featherkey_language_momentum::Momentum;
use featherkey_neural_lm::NextWordLm;
use featherkey_neural_ranker::NeuralRanker;
use featherkey_neural_tap::TapWarp;
use featherkey_personalization::Personalization;

use crate::correct::LastCorrection;
use crate::diagnostics_api::SystemClock;
use crate::packs::{build_packs, primary_tag, LangInput, Pack};
use crate::rank::PRIOR_COEFFS;
use crate::rank_features::RankSnapshot;
use crate::recent::RecentWords;
use featherkey_sensitive_context::SensitivityPolicy;
use featherkey_tap_sequence::TapSequence;
use featherkey_touch_model::TouchModel;

/// Weight of the correction "sticky-fix" bonus in the strip ranking. A candidate
/// the user has repeatedly picked for the current prefix gets
/// `CORRECTION_STICKY_WEIGHT * ln(1 + picks)` added to its rank score. At weight
/// `1.0` the crossover is intuitive against the ranker's positional step
/// (`positional_score(rank) = -ln(1 + rank)`): the widest adjacent gap is
/// rank0→rank1 (`ln 2 ≈ 0.69`), which `ln(1 + picks)` ties at the 1st pick and
/// clears by the 2nd (`ln 3 ≈ 1.10`) — so a *repeatedly* chosen lower suggestion
/// overtakes a higher default in about two picks, while a single stray pick never
/// dominates. The bonus grows sub-linearly, so it saturates rather than runs away.
const CORRECTION_STICKY_WEIGHT: f64 = 1.0;

/// Weight of the correction "unwanted" demotion — a word the user repeatedly
/// deletes and retypes (`observe_delete_retype`) is pushed *down* by
/// `CORRECTION_UNWANTED_WEIGHT * ln(1 + unwanted)`. Half the promotion weight on
/// purpose: a delete-retype is a weaker, noisier negative signal than an explicit
/// pick, so a single one is only a ~0.35 nudge (well under the `ln 2 ≈ 0.69`
/// rank0→rank1 step) and cannot bury a strong default; it takes ~4 delete-retypes
/// to move a word down one rank position. Like the promotion it saturates.
const CORRECTION_UNWANTED_WEIGHT: f64 = 0.5;

/// One ranked key candidate for a touch: the committed character and the
/// decoder's confidence in it (`0.0..=1.0`).
#[derive(Debug, Clone, PartialEq)]
pub struct KeyCandidate {
    /// The character the key commits.
    pub key: String,
    /// Inverse-distance confidence share for this key.
    pub confidence: f32,
}

/// The outcome of decoding one touch: the best key (if any) and the full ranked
/// candidate list, best first.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodeResult {
    /// The most likely committed character, or `None` for an empty candidate set.
    pub best: Option<String>,
    /// All candidates, best first.
    pub candidates: Vec<KeyCandidate>,
}

/// One key of the active layout, in the layout's logical coordinate space — the
/// shell renders each `label` at `(x, y, width, height)` and reports touches back
/// in the same space, so what is drawn is exactly what the core decodes.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutKey {
    /// The character the key commits (e.g. `"q"`, `"1"`, `"."`).
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The composed core handle. Owns the single source of truth for learned and
/// language state; the derived read engines (predictor, corrector, locale
/// manager) are rebuilt on demand from it so there is no cache to fall stale.
#[derive(Debug)]
pub struct FeatherKeyCore {
    layout: Layout,
    decoder: NearestKeyDecoder,
    touch_model: TouchModel,
    /// Per-user coordinate warp applied to a touch before decode (cold-start
    /// prior, near-zero shift). See [`Self::decode`].
    tap_warp: TapWarp,
    personalization: Personalization,
    /// On-device next-word (bigram) model, persisted under `PersonalLm`.
    context: Context,
    /// On-device correction-signal model, persisted under `Corrections`.
    corrections: Corrections,
    /// Derives the learning signals `corrections` consumes from the shell's raw
    /// editing events. Transient (never persisted) — see `correction_events.rs`.
    correction_events: CorrectionDetector,
    /// The user's recently-used emoji, persisted under `EmojiRecents`.
    emoji: featherkey_emoji::Recents,
    /// The tiny neural re-ranker, initialised to the cold-start prior
    /// ([`PRIOR_COEFFS`]) and persisted under `RankerModel`. Held here so it
    /// survives language switches; scores the suggestion strip in
    /// [`rank_suggestions`](Self::rank_suggestions).
    neural_ranker: NeuralRanker,
    /// The tiny per-user autocorrect gate (cold-start prior, persisted under
    /// `AutocorrectGate`); `pub(crate)` so the correction use-case reaches it.
    pub(crate) autocorrect_gate: AutocorrectGate,
    /// The most recent ranked query's shown set (words + the features that ranked
    /// them), bounded to one snapshot. Written by every `rank_suggestions`; read
    /// by the pairwise trainer (reinforce-from-pick) in `learn.rs`.
    last_ranked: Option<RankSnapshot>,
    /// The most recent gated correction decision, read by the gate trainer.
    last_correction: Option<LastCorrection>,
    /// Active languages, each with its validated lexicon, in preference order.
    packs: Vec<Pack>,
    sensitivity: SensitivityPolicy,
    /// Recency-weighted per-language weight tracking which active language the
    /// user is currently writing in; seeded on construction and re-seeded on
    /// every language switch.
    momentum: Momentum,
    /// The taps of the word in progress, as distributions rather than committed
    /// characters, so an early slip can still be reconsidered (BR-5/BR-6).
    /// Transient in-memory state: never persisted, no `Namespace` (BR-26).
    taps: TapSequence,
    /// The user's chosen Latin arrangement, or `None` for the per-language
    /// default ("Auto"). Held across language switches so a switch never drops
    /// the choice (design §4.2). Latin-only: non-Latin scripts ignore it.
    latin_override: Option<LatinLayout>,
    /// The tiny on-device next-word embedding model, cold-started and
    /// persisted under `PersonalLm` (alongside `context`'s bigram model, under
    /// a distinct key). Trained on the commit path by `learn_word` and
    /// consulted for ranking in `rank_features`/`lm_seed_candidates`; held
    /// here so it survives language switches like every other learned model.
    lm: NextWordLm,
    /// Ephemeral 2-word context buffer for the LM (never persisted, no
    /// `Namespace` — matches `taps`). Wired at both call sites: pushed on the
    /// commit path alongside `lm.observe`, and read in `rank_suggestions` to
    /// build the LM's next-word context.
    recent: RecentWords,
    /// Cached merged proper-noun set (bundled + personal), rebuilt lazily and
    /// invalidated on language or personal-set changes (BR-69).
    proper_caser: Option<featherkey_propercase::ProperCaser>,
    /// Prebuilt swipe-gesture index over the active lexicons and the merged
    /// `word → rank` map it scores with. Rebuilt only on a language switch (never
    /// per gesture — the perf trap); learned words are discounted at decode time,
    /// not indexed here. See `gesture.rs`.
    gesture_index: featherkey_gesture::GestureIndex,
    gesture_rank: std::collections::HashMap<String, u32>,
    /// Opt-in, content-free diagnostics ring buffer (BR-60, BR-61). `None`
    /// while disabled — which is also the state right after consent is
    /// withdrawn, since disabling drops the buffer outright rather than
    /// pausing it (BR-21 default-off, BR-22 withdrawable). See
    /// `diagnostics_api`.
    diagnostics: Option<Diagnostics<SystemClock>>,
}

impl FeatherKeyCore {
    /// Assemble a core over one or more active languages, each a `(tag, words)`
    /// pair whose `words` are in **frequency order** (most-common first — the
    /// shell's asset order). The core records each word's input position as its
    /// bundled rank and byte-sorts internally for the `fst`, so word *order* is
    /// no longer a rejection reason (DECISION option A). The alpha page follows
    /// the primary (first) language's script (`Layout::alpha_for`), so a Cyrillic
    /// or Greek locale opens on a native block; switch pages with
    /// [`Self::use_numeric_layout`] / [`Self::use_symbols_layout`] /
    /// [`Self::use_alpha_layout`].
    ///
    /// # Errors
    /// - [`FeatherKeyError::NoLanguages`] if `languages` is empty.
    /// - [`FeatherKeyError::Locale`] if two languages share a tag.
    pub fn new(languages: Vec<(String, Vec<String>)>) -> Result<Self, FeatherKeyError> {
        Self::new_with_proper(languages.into_iter().map(LangInput::from).collect())
    }

    /// As [`Self::new`], but each language may also carry a canonical-cased
    /// proper-noun list (BR-69). The FFI constructor uses this; the plain
    /// `(tag, words)` [`Self::new`] delegates here with empty proper lists.
    ///
    /// # Errors
    /// Same conditions as [`Self::new`].
    pub(crate) fn new_with_proper(languages: Vec<LangInput>) -> Result<Self, FeatherKeyError> {
        let packs = build_packs(languages)?;
        let primary = primary_tag(&packs);
        let tags: Vec<String> = packs.iter().map(|p| p.lang.as_str().to_owned()).collect();
        let (gesture_index, gesture_rank) = gesture::build_gesture_index(&packs);
        Ok(Self {
            layout: Layout::alpha_for(&primary, None),
            decoder: NearestKeyDecoder::new(),
            touch_model: TouchModel::default(),
            tap_warp: TapWarp::from_prior(),
            personalization: Personalization::new(),
            context: Context::new(),
            corrections: Corrections::new(),
            correction_events: CorrectionDetector::default(),
            emoji: featherkey_emoji::Recents::new(),
            neural_ranker: NeuralRanker::from_prior(&PRIOR_COEFFS),
            autocorrect_gate: AutocorrectGate::from_prior(),
            last_ranked: None,
            last_correction: None,
            packs,
            sensitivity: SensitivityPolicy::new(),
            momentum: Momentum::new(&primary, &tags),
            taps: TapSequence::new(),
            latin_override: None,
            lm: NextWordLm::new(),
            recent: RecentWords::new(),
            proper_caser: None,
            gesture_index,
            gesture_rank,
            diagnostics: None,
        })
    }

    /// Rank shell-gathered candidates (bundled + device + decode) with the current
    /// language momentum. Read-only.
    #[must_use]
    pub fn rank_candidates(&self, cands: Vec<Candidate>, k: usize) -> Vec<RankedCandidate> {
        featherkey_candidate_ranker::rank(&cands, &self.momentum, k)
    }

    /// The held neural re-ranker. Test-only accessor: production ranking and
    /// persistence reach the ranker through the `neural_ranker` field directly.
    #[cfg(test)]
    pub(crate) fn neural_ranker(&self) -> &NeuralRanker {
        &self.neural_ranker
    }

    /// The held tap-warp. Test-only accessor for decode-path probes.
    #[cfg(test)]
    pub(crate) fn tap_warp(&self) -> &TapWarp {
        &self.tap_warp
    }

    /// The held next-word LM. Test-only accessor for persist/restore probes.
    #[cfg(test)]
    pub(crate) fn lm(&self) -> &NextWordLm {
        &self.lm
    }

    /// Mutable access to the held next-word LM. Test-only seam: `learn_word`
    /// drives `NextWordLm::observe` on the commit path (Task 7), but some
    /// tests (e.g. the `lm_logprob` re-ranker feature) want a *warm* LM
    /// without also exercising the commit path, so they train it directly
    /// through this accessor instead.
    #[cfg(test)]
    pub(crate) fn lm_mut(&mut self) -> &mut NextWordLm {
        &mut self.lm
    }

    /// Mutable access to the ephemeral 2-word context buffer. Test-only seam:
    /// `learn_word` advances this via `RecentWords::push` on the commit path
    /// (Task 7), but some tests want the buffer positioned at a specific
    /// 2-word boundary directly, without going through a commit.
    #[cfg(test)]
    pub(crate) fn recent_mut(&mut self) -> &mut RecentWords {
        &mut self.recent
    }

    /// The active layout. Test-only accessor for decode-path probes.
    #[cfg(test)]
    pub(crate) fn layout(&self) -> &Layout {
        &self.layout
    }
}

#[cfg(test)]
mod tests;
