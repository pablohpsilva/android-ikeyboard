//! Correction candidates with a no-clobber policy; implements the AutoCorrect port.
//!
//! This crate owns **one** decision (SEDD §5.2 single responsibility): given a
//! typed [`Token`], should it be replaced, and if so by what? It carries the
//! strict **no-clobber** rule (BR-12): a word the user clearly intended is
//! *never* rewritten. A token is intended — and returned verbatim with
//! `applied == false` — whenever it is a real word:
//!
//! * exactly present in the corrector's own [`Dictionary`], **or**
//! * exactly present in any active language's lexicon via
//!   [`LocaleManager::recognizes`], **or**
//! * the user's own word — but only once it has **earned** that standing
//!   (BR-77), which `featherkey-word-standing` decides from the user's own
//!   behaviour. Merely having typed a word once is not enough: that test was
//!   [`Personalization::is_known`], and because learning defaults on it made
//!   every typo the user ever made permanently uncorrectable. An explicit
//!   dictionary addition still protects a word absolutely.
//!
//! Validity is always *exact membership*, never [`LocaleManager::detect`]:
//! detect answers "which language is this token from?" and scores prefix breadth
//! so an in-progress token can be placed (ADR-10), which makes a mere prefix look
//! like a real word and silently suppresses correction.
//!
//! Validity is therefore checked across **all** active languages, not one
//! (BR-18): a genuine word in *any* active language survives untouched, so
//! mixed-language typing is not "corrected" into a single language.
//!
//! Only a token that clears none of those bars may be corrected. Then the
//! corrector offers the dictionary's edit-distance-1 neighbours
//! ([`Dictionary::fuzzy`]): the first is `primary`, the rest are `alternatives`,
//! and `applied` is `true`. With no neighbours there is nothing to offer, so the
//! token is again returned unchanged.
//!
//! It carries no other policy — no ranking model, no learning, no persistence.
//! Errors are values, never panics (SEDD §5.5 r3):
//! [`correct`](AutoCorrect::correct) is total and returns plain data on every
//! path; no `unwrap`/`expect`/`panic!` appears in this crate.

use std::collections::HashMap;

use featherkey_contracts::{AutoCorrect, Correction, DeviceHints, Token, TypingContext};
use featherkey_dictionary::Dictionary;
use featherkey_language_momentum::Momentum;
use featherkey_locale_manager::LocaleManager;
use featherkey_personalization::Personalization;
use featherkey_word_standing::{standing, Standing, WordEvidence};

mod rank;

pub use rank::{AvailableCorrection, CorrectionAssessment, CORE_FUZZY_PRIOR};

/// One active language's lexical substrate: its tag, its lexicon, and the
/// **bundled frequency rank** of each word (`0` = commonest).
///
/// A [`Dictionary`] is a byte-sorted `fst` and deliberately carries no
/// frequency, so commonness travels alongside it. The composition root builds
/// these from the shell's activation order (the bundled asset order), which is
/// generated and gated by `core/tools/order_lexicons.py`.
#[derive(Debug, Clone)]
pub struct LexiconPack {
    /// The language tag, e.g. `"en"`.
    pub lang: String,
    /// The byte-sorted lexicon.
    pub dict: Dictionary,
    /// `word -> bundled rank` (`0` = commonest). A word absent here sorts last.
    pub rank: HashMap<String, u32>,
}

/// A no-clobber corrector over every active language's [`LexiconPack`], the
/// user's [`Personalization`] model, the active-language [`LocaleManager`], and
/// the current language [`Momentum`].
///
/// The packs play two roles: they are one source of validity
/// ([`contains`](Dictionary::contains)) and the sole source of lexicon
/// correction candidates ([`fuzzy`](Dictionary::fuzzy)). The locale manager
/// widens validity to every active language (BR-18); personalization widens it
/// to the user's own vocabulary; [`DeviceHints::known`] widens it to whatever
/// the platform dictionary recognises. None of them can *cause* a correction —
/// they can only veto one — which is exactly the no-clobber guarantee (BR-12).
/// Momentum never vetoes either; it only orders the candidates that survive.
#[derive(Debug)]
pub struct NoClobberCorrector {
    packs: Vec<LexiconPack>,
    personalization: Personalization,
    locales: LocaleManager,
    momentum: Momentum,
}

impl NoClobberCorrector {
    /// Assemble a corrector from the substrate it consults: every active
    /// language's lexicon and bundled ranks, the user's learned/whitelisted
    /// vocabulary, the active-language set, and the current momentum. All are
    /// owned so the corrector is self-contained and `correct` needs no further
    /// wiring.
    #[must_use]
    pub fn new(
        packs: Vec<LexiconPack>,
        personalization: Personalization,
        locales: LocaleManager,
        momentum: Momentum,
    ) -> Self {
        Self {
            packs,
            personalization,
            locales,
            momentum,
        }
    }

    /// Is `word` a real word the user clearly intended (BR-12)? True when it is
    /// exactly in an active lexicon, known to the user, exactly recognised by
    /// *any* active language (BR-18), or confirmed by the device dictionary. An
    /// empty token has no word to correct, so it is treated as intended rather
    /// than run through fuzzy generation, which would otherwise invent a
    /// single-letter "correction".
    ///
    /// Validity means **exact membership**
    /// ([`LocaleManager::recognizes`]) — never [`LocaleManager::detect`]. Detect
    /// answers a different question (which language does this token belong to?)
    /// and deliberately scores prefix breadth so an in-progress token can still
    /// be placed (ADR-10). Used here it vetoed any typo that merely *prefixed*
    /// some word in some active lexicon: with the shipped lexicons, `teh` was
    /// held intended because Luxembourgish contains `teheran`, and `cax` because
    /// Portuguese contains `caxias`. A prefix is not a word.
    fn is_intended(&self, word: &str, device_known: &[String]) -> bool {
        if word.is_empty() {
            return true;
        }
        // BR-77: the user's own vocabulary vetoes a correction only once the
        // word has EARNED it. The test here used to be `is_known`, which
        // answered "have I ever typed this" — so one typo became permanent.
        if standing(&self.evidence(word)) == Standing::Mine {
            return true;
        }
        // Validity is case-insensitive so a legitimately capitalized word (e.g.
        // sentence-initial "Cat") is never clobbered to "cat" (BR-12). Casing is
        // smart-typing's concern, not ours — we only refuse to destroy a word.
        let lower = word.to_lowercase();
        self.packs
            .iter()
            .any(|p| p.dict.contains(word) || p.dict.contains(&lower))
            || self.locales.recognizes(word)
            || self.locales.recognizes(&lower)
            || device_known.iter().any(|w| w.eq_ignore_ascii_case(word))
    }

    /// Join the store's plain counters into the policy crate's evidence. Kept
    /// here rather than on [`Personalization`] so the store never depends on
    /// the policy's vocabulary — the two have different reasons to change.
    fn evidence(&self, word: &str) -> WordEvidence {
        WordEvidence {
            typed: self.personalization.frequency(word),
            kept: self.personalization.kept(word),
            rejected: self.personalization.rejected(word),
            whitelisted: self.personalization.is_whitelisted(word),
        }
    }
}

/// The no-clobber outcome: `word` committed verbatim, nothing applied.
fn unchanged(word: &str) -> Correction {
    Correction {
        primary: word.to_owned(),
        alternatives: Vec::new(),
        applied: false,
        withheld: None,
    }
}

impl NoClobberCorrector {
    /// Decide the same outcome as [`correct`](AutoCorrect::correct), but also
    /// surface the winning candidate's own confidence, edit distance, language,
    /// and bundled rank — the detail an autocorrect *gate* needs to weigh
    /// whether to actually apply what `correct` would otherwise do
    /// unconditionally. `correct` is a thin delegation to this method precisely
    /// so the two can never drift.
    #[must_use]
    pub fn assess(
        &self,
        token: &Token,
        _ctx: &TypingContext,
        device: &DeviceHints,
    ) -> CorrectionAssessment {
        let word = token.text.as_str();
        // (1) BR-12: a word the user clearly intended is never clobbered, and
        // there is nothing to gate.
        if self.is_intended(word, &device.known) {
            return CorrectionAssessment {
                correction: unchanged(word),
                available: None,
            };
        }
        // (2) Candidates: all-language fuzzy (per-language frequency rank) ∪ the
        // device's own candidates.
        let cands = rank::gather_candidates(&self.packs, word, device.candidates.clone());
        if cands.is_empty() {
            // Nothing to offer: leave the token as typed rather than guess,
            // keeping the no-clobber promise even for a non-word. Again
            // nothing to gate.
            return CorrectionAssessment {
                correction: unchanged(word),
                available: None,
            };
        }
        // (3) Score with the sticky-fix bonus, then take the winner + alternatives.
        let scored = rank::score_with_sticky(&cands, &self.packs, &self.momentum);
        let winner_index = scored[0].0;
        let winner = cands[winner_index].word.clone();
        let applied = winner != word;
        let alternatives = if applied {
            rank::distinct_alternatives(&scored, &cands, &winner)
        } else {
            Vec::new()
        };
        // `applied == (winner != word)`, so when nothing is applied `winner`
        // already equals the typed word — one clone serves both cases. `assess`
        // /`correct` never withhold; the composition-root gate is what does.
        let correction = Correction {
            primary: winner.clone(),
            alternatives,
            applied,
            withheld: None,
        };
        let available = applied.then(|| {
            rank::available_correction(
                &self.packs,
                word,
                &winner,
                cands[winner_index].lang.clone(),
                scored[0].1,
            )
        });
        CorrectionAssessment {
            correction,
            available,
        }
    }
}

impl AutoCorrect for NoClobberCorrector {
    fn correct(&self, token: &Token, ctx: &TypingContext, device: &DeviceHints) -> Correction {
        self.assess(token, ctx, device).correction
    }
}

#[cfg(test)]
mod tests;
