//! Language use cases: which locales are active, and language-momentum tracking.
//!
//! Split out of the composition façade so each capability owns one file
//! (spec §7.1) — thirteen parallel workstreams cannot share `lib.rs`.

use featherkey_dictionary::Dictionary;
use featherkey_layout_engine::Layout;
use featherkey_locale_manager::LangId;

use crate::gesture;
use crate::packs::{build_packs, primary_tag, LangInput};
use crate::{FeatherKeyCore, FeatherKeyError};

impl FeatherKeyCore {
    /// Replace the active language set atomically: the new set is fully validated
    /// before anything is committed, so a rejected switch leaves the current set
    /// intact (ARCH §9.1 `SwitchLanguage`).
    ///
    /// # Errors
    /// Same conditions as [`Self::new`].
    pub fn set_active_languages(
        &mut self,
        languages: Vec<(String, Vec<String>)>,
    ) -> Result<(), FeatherKeyError> {
        self.set_active_languages_with_proper(languages.into_iter().map(LangInput::from).collect())
    }

    /// As [`Self::set_active_languages`], with per-language canonical-cased
    /// proper-noun lists (BR-69). Invalidates the cached proper-noun set.
    ///
    /// # Errors
    /// Same conditions as [`Self::new`].
    pub(crate) fn set_active_languages_with_proper(
        &mut self,
        languages: Vec<LangInput>,
    ) -> Result<(), FeatherKeyError> {
        self.packs = build_packs(languages)?;
        // The bundled proper-noun set changed with the language set.
        self.proper_caser = None;
        // The swipe-gesture index is a function of the lexicons — rebuild it.
        let (gesture_index, gesture_rank) = gesture::build_gesture_index(&self.packs);
        self.gesture_index = gesture_index;
        self.gesture_rank = gesture_rank;
        // The alpha script follows the (new) primary language.
        let primary = primary_tag(&self.packs);
        let tags: Vec<String> = self
            .packs
            .iter()
            .map(|p| p.lang.as_str().to_owned())
            .collect();
        self.momentum.set_languages(&primary, &tags);
        self.layout = Layout::alpha_for(&primary, self.latin_override);
        Ok(())
    }

    /// The active language tags, in preference order (ARCH §9.1 `ActiveLanguages`).
    #[must_use]
    pub fn active_languages(&self) -> Vec<String> {
        self.packs
            .iter()
            .map(|p| p.lang.as_str().to_owned())
            .collect()
    }

    /// Fold one committed word's recogniser languages into momentum. Caller is
    /// responsible for consent/sensitivity gating (this is not called in a
    /// sensitive field or with learning disabled).
    pub fn observe_language(&mut self, recognizers: Vec<String>) {
        self.momentum.observe(&recognizers);
    }

    /// Current momentum weight for `lang` (test/inspection seam).
    #[must_use]
    pub fn language_weight(&self, lang: &str) -> f64 {
        self.momentum.weight_of(lang)
    }

    /// Clone each active lexicon — the derived read engines (predictor, corrector)
    /// own their inputs by value, so the façade hands them clones of its packs.
    pub(crate) fn lexicon_clones(&self) -> Vec<Dictionary> {
        self.packs.iter().map(|p| p.dict.clone()).collect()
    }

    /// The active packs as `(LangId, Dictionary)` pairs for [`LocaleManager`],
    /// which only needs the tag+lexicon (not the frequency rank).
    pub(crate) fn locale_packs(&self) -> Vec<(LangId, Dictionary)> {
        self.packs
            .iter()
            .map(|p| (p.lang.clone(), p.dict.clone()))
            .collect()
    }
}
