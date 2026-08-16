//! FFI value types (records/enums) marshalled across the UniFFI boundary, and
//! their pure conversions to/from the core's own domain types.
//!
//! Split out of `ffi.rs` purely to keep both files under the repo's file-size
//! fitness gate (ARCH §4 / `core/tools/fitness/check.py`): this module has no
//! behaviour of its own beyond `From`/mapping impls, so it carries no
//! additional design weight — `ffi.rs` still owns the exported `KeyboardCore`
//! object and the foreign-trait boundary.

use crate::correct::AutocorrectOutcome;
use crate::{DecodeResult, FeatherKeyError};
use featherkey_correction_events::{CorrectionSignal, Outcome as CorrectionOutcome};
use featherkey_layout_engine::DialKey;
use featherkey_smart_typing::ShiftMode;

/// One active language and its sorted lexicon, as handed across the FFI.
#[derive(uniffi::Record)]
pub struct LanguagePack {
    pub tag: String,
    /// Words in **frequency order, most frequent first** — NOT alphabetical.
    ///
    /// `build_packs` records each word's rank from its position here and sorts
    /// a *copy* for the fst, so this list does not need to be sorted and must
    /// not be: a caller who helpfully sorts alphabetically before handing it
    /// over silently replaces the frequency ranking with an alphabetical one,
    /// and every suggestion is then ordered by spelling.
    ///
    /// (This comment previously said "non-decreasing (sorted) order", which
    /// described the internal fst requirement rather than this field's
    /// contract — it invited exactly the mistake above.)
    pub words: Vec<String>,
    /// Canonical-cased proper nouns for this language (BR-69). Unordered.
    pub proper: Vec<String>,
}

/// A decoded key candidate for the shell to render.
#[derive(uniffi::Record)]
pub struct FfiCandidate {
    pub key: String,
    pub confidence: f32,
}

/// The outcome of decoding one touch.
#[derive(uniffi::Record)]
pub struct FfiDecode {
    pub best: Option<String>,
    pub candidates: Vec<FfiCandidate>,
}

/// A ranked completion.
///
/// `score` is `i32` rather than `u32` deliberately (spec §0.1 portable
/// subset): unsigned integers become Kotlin inline value classes that Java
/// cannot call.
#[derive(uniffi::Record)]
pub struct FfiSuggestion {
    pub word: String,
    pub score: i32,
}

/// One point of a swipe/glide path, in the layout's logical coordinate frame — the
/// same frame `layout_keys` reports and `decode` resolves against.
#[derive(uniffi::Record)]
pub struct FfiPoint {
    pub x: f32,
    pub y: f32,
}

/// An autocorrect decision.
#[derive(uniffi::Record)]
pub struct FfiCorrection {
    pub primary: String,
    pub alternatives: Vec<String>,
    pub applied: bool,
    /// When the neural gate withheld an otherwise-available correction
    /// (`applied == false` but a winner existed), the winner it declined to
    /// apply — mirrors [`featherkey_contracts::Correction::withheld`]. `None`
    /// when nothing was withheld (a correction applied, or there was no
    /// candidate to gate). The shell surfaces this as the counterfactual
    /// "reached" signal for `observe_autocorrect_outcome`.
    pub withheld: Option<String>,
}

/// One key of the active layout for the shell to render, in the layout's logical
/// coordinate space. What the shell draws from these is exactly what `decode`
/// resolves against.
#[derive(uniffi::Record)]
pub struct FfiKey {
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The dialpad's separator key: the character it shows, and the one behind its
/// long-press (BR-74).
///
/// A record rather than a two-character string — a caller cannot index the wrong
/// half of a record, and UniFFI generates a named type for it on both Kotlin and
/// Swift.
#[derive(uniffi::Record)]
pub struct FfiSeparatorKey {
    pub label: String,
    pub alternate: String,
}

/// The single flat error the whole surface returns. Mirrors [`FeatherKeyError`]
/// plus the two FFI-only failures (bad key length, store-open failure).
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    #[error("at least one active language is required")]
    NoLanguages,
    #[error("a language word list is not a sorted set")]
    Lexicon,
    #[error("the active-language set was rejected")]
    Locale,
    #[error("the active layout has no keys to decode against")]
    EmptyLayout,
    #[error("the tap observation was rejected")]
    TouchModel,
    #[error("the secure store failed")]
    Store,
    #[error("the device key must be exactly 32 bytes")]
    BadKeyLength,
    #[error("the secure store could not be opened")]
    StoreOpen,
    /// A cursor/selection UTF-16 offset was negative, past the end of the
    /// text, or landed inside a surrogate pair (BR-49's offset contract —
    /// see `editing_api`'s module docs). Covers both the `i32 -> usize`
    /// boundary conversion and [`featherkey_editing::EditError`].
    #[error("the cursor or selection offset was not valid for this text")]
    InvalidOffset,
}

impl From<FeatherKeyError> for FfiError {
    fn from(e: FeatherKeyError) -> Self {
        match e {
            FeatherKeyError::NoLanguages => FfiError::NoLanguages,
            FeatherKeyError::Lexicon => FfiError::Lexicon,
            FeatherKeyError::Locale => FfiError::Locale,
            FeatherKeyError::EmptyLayout => FfiError::EmptyLayout,
            FeatherKeyError::TouchModel => FfiError::TouchModel,
            FeatherKeyError::Store => FfiError::Store,
        }
    }
}

impl From<featherkey_editing::EditError> for FfiError {
    fn from(_: featherkey_editing::EditError) -> Self {
        // Both `EditError` variants (out of bounds / not a char boundary)
        // reach the shell as one value: neither distinction is actionable
        // across the FFI — the caller cannot recover differently either way,
        // only surface "that offset was not valid".
        FfiError::InvalidOffset
    }
}

impl From<DecodeResult> for FfiDecode {
    fn from(d: DecodeResult) -> Self {
        FfiDecode {
            best: d.best,
            candidates: d
                .candidates
                .into_iter()
                .map(|c| FfiCandidate {
                    key: c.key,
                    confidence: c.confidence,
                })
                .collect(),
        }
    }
}

impl From<crate::LayoutKey> for FfiKey {
    fn from(k: crate::LayoutKey) -> Self {
        FfiKey {
            label: k.label,
            x: k.x,
            y: k.y,
            width: k.width,
            height: k.height,
        }
    }
}

/// Where a shell-gathered candidate came from — mirrors [`featherkey_contracts::Source`].
#[derive(Debug, uniffi::Enum)]
pub enum FfiSource {
    Lexicon,
    Device,
}

/// The Latin arrangement a user picked, or `Auto` (per-language default).
/// Mirrors [`crate::LatinLayout`] plus an `Auto` variant for "no override".
#[derive(Debug, uniffi::Enum)]
pub enum FfiLatinLayout {
    Auto,
    Qwerty,
    Qwertz,
    Azerty,
}

/// The real-world outcome of the last gated correction (Task 9's training
/// signal), marshalled across the FFI. Mirrors [`AutocorrectOutcome`] 1:1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiAutocorrectOutcome {
    /// The user reverted/undid it: push the gate toward "withhold".
    Reverted,
    /// The user kept it, with no strong signal either way.
    Kept,
    /// The user typed on past it cleanly: a confirming signal.
    Reached,
}

impl From<FfiAutocorrectOutcome> for AutocorrectOutcome {
    fn from(o: FfiAutocorrectOutcome) -> Self {
        match o {
            FfiAutocorrectOutcome::Reverted => AutocorrectOutcome::Reverted,
            FfiAutocorrectOutcome::Kept => AutocorrectOutcome::Kept,
            FfiAutocorrectOutcome::Reached => AutocorrectOutcome::Reached,
        }
    }
}

/// Pure boundary mapping (kept out of the exported method so it is unit-testable).
pub fn map_latin(layout: FfiLatinLayout) -> Option<crate::LatinLayout> {
    use crate::LatinLayout;
    match layout {
        FfiLatinLayout::Auto => None,
        FfiLatinLayout::Qwerty => Some(LatinLayout::Qwerty),
        FfiLatinLayout::Qwertz => Some(LatinLayout::Qwertz),
        FfiLatinLayout::Azerty => Some(LatinLayout::Azerty),
    }
}

/// One correction/suggestion candidate the shell gathered (e.g. from the device
/// spell-checker), tagged by language and its rank within its own source.
///
/// `source_rank` is `i32` rather than `u32` deliberately (spec §0.1 portable
/// subset): unsigned integers become Kotlin inline value classes that Java
/// cannot call.
#[derive(Debug, uniffi::Record)]
pub struct FfiRankCandidate {
    pub word: String,
    pub lang: String,
    pub source: FfiSource,
    pub source_rank: i32,
}

/// A candidate after ranking, in final blended-score order.
#[derive(uniffi::Record)]
pub struct FfiRanked {
    pub word: String,
    pub lang: String,
}

/// One learned word and its observed frequency, handed to the shell's swipe
/// decoder so gesture paths can be ranked by the user's own usage.
///
/// `freq` is `i32` rather than `u32` deliberately (spec §0.1 portable
/// subset): unsigned integers become Kotlin inline value classes that Java
/// cannot call.
#[derive(uniffi::Record)]
pub struct FfiWordFreq {
    pub word: String,
    pub freq: i32,
}

/// One word the user has an opinion about, and the swipe discount that opinion
/// has earned it (lower = likelier). BR-78.
///
/// The shell treats this as an **override map**: a word absent from the list has
/// no opinion attached and must fall through to the bundled-frequency curve, not
/// to a flat default — otherwise every unlearned word would rank identically.
#[derive(uniffi::Record)]
pub struct FfiSwipeBias {
    pub word: String,
    pub discount: f32,
}

/// One key's learned tap-offset bias, for the shell to re-centre gesture key
/// positions before swipe decoding.
#[derive(uniffi::Record)]
pub struct FfiTapOffset {
    pub key: String,
    pub dx: f32,
    pub dy: f32,
}

/// One `prev -> next` bigram transition with its count, for migrating the legacy
/// Kotlin `context.tsv` into the encrypted core.
///
/// `count` is `i32` rather than `u32` deliberately (spec §0.1 portable
/// subset): unsigned integers become Kotlin inline value classes that Java
/// cannot call.
#[derive(uniffi::Record)]
pub struct FfiTransition {
    pub prev: String,
    pub next: String,
    pub count: i32,
}

impl From<FfiRankCandidate> for featherkey_contracts::Candidate {
    fn from(c: FfiRankCandidate) -> Self {
        featherkey_contracts::Candidate {
            word: c.word,
            lang: c.lang,
            source: match c.source {
                FfiSource::Lexicon => featherkey_contracts::Source::Lexicon,
                FfiSource::Device => featherkey_contracts::Source::Device,
            },
            // A negative source_rank from a misbehaving shell clamps to 0
            // (best) rather than erroring — the contracts-side type stays
            // u32 since it never crosses the FFI (spec §0.1 is a boundary
            // rule, not a whole-program one).
            source_rank: u32::try_from(c.source_rank).unwrap_or(0),
        }
    }
}

/// A learning signal derived from how the user reacted to a correction — the FFI
/// twin of [`featherkey_correction_events::CorrectionSignal`].
///
/// A payload enum rather than three separate nullable returns: each variant
/// carries exactly the strings its consumer needs, so the shell pattern-matches
/// instead of checking which of several out-parameters happens to be non-null.
#[derive(uniffi::Enum, Debug, Clone, PartialEq, Eq)]
pub enum FfiCorrectionSignal {
    /// The user immediately undid an autocorrect; `word` is what they had typed.
    RevertAfterAutocorrect { word: String },
    /// The user picked a suggestion that was not the top-ranked one for `prefix`.
    LowerRankedPick { prefix: String, picked: String },
    /// The user deleted a just-committed word and retyped; `word` is the form
    /// they rejected.
    DeleteRetype { word: String },
}

impl From<CorrectionSignal> for FfiCorrectionSignal {
    fn from(s: CorrectionSignal) -> Self {
        match s {
            CorrectionSignal::RevertAfterAutocorrect { word } => {
                Self::RevertAfterAutocorrect { word }
            }
            CorrectionSignal::LowerRankedPick { prefix, picked } => {
                Self::LowerRankedPick { prefix, picked }
            }
            CorrectionSignal::DeleteRetype { word } => Self::DeleteRetype { word },
        }
    }
}

impl From<CorrectionOutcome> for FfiAutocorrectOutcome {
    fn from(o: CorrectionOutcome) -> Self {
        match o {
            CorrectionOutcome::Reverted => Self::Reverted,
            CorrectionOutcome::Kept => Self::Kept,
            CorrectionOutcome::Reached => Self::Reached,
        }
    }
}

/// What the shift key is currently asking for — the FFI twin of
/// [`featherkey_smart_typing::ShiftMode`].
///
/// The shell stores this (it already does, to draw the key) and passes it back
/// in; the core holds no shift state of its own, so there is nothing to keep in
/// sync across the boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiShiftMode {
    /// Letters commit as typed.
    Off,
    /// The next letter is upper-cased, then shift clears.
    OneShot,
    /// Every letter is upper-cased until shift is tapped again.
    Locked,
}

impl From<FfiShiftMode> for ShiftMode {
    fn from(m: FfiShiftMode) -> Self {
        match m {
            FfiShiftMode::Off => Self::Off,
            FfiShiftMode::OneShot => Self::OneShot,
            FfiShiftMode::Locked => Self::Locked,
        }
    }
}

impl From<ShiftMode> for FfiShiftMode {
    fn from(m: ShiftMode) -> Self {
        match m {
            ShiftMode::Off => Self::Off,
            ShiftMode::OneShot => Self::OneShot,
            ShiftMode::Locked => Self::Locked,
        }
    }
}

/// One dialpad key for the shell to render (BR-74) — the FFI twin of
/// [`featherkey_layout_engine::DialKey`].
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct FfiDialKey {
    /// The character this key types.
    pub label: String,
    /// Its E.161 telephone letters, or the "+" hint under zero. Empty if none.
    pub sub: String,
    /// Its long-press alternate. Empty when the key has none — which is why the
    /// digits still commit on contact rather than on release.
    pub alt: String,
}

impl From<DialKey> for FfiDialKey {
    fn from(k: DialKey) -> Self {
        Self {
            label: k.label,
            sub: k.sub,
            alt: k.alt,
        }
    }
}
