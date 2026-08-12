//! Smart-typing use cases: auto-capitalization, the double-space period, smart
//! quotes and case matching.
//!
//! Pure delegation to `featherkey-smart-typing`. The composition root exposes
//! it so both shells share one implementation instead of each carrying its own
//! (the Kotlin `TypingRules` copy this replaces had already drifted on the
//! newline case).

use crate::FeatherKeyCore;

impl FeatherKeyCore {
    /// Should the next character begin a capitalized word?
    #[must_use]
    pub fn auto_capitalize(&self, preceding: &str) -> bool {
        featherkey_smart_typing::auto_capitalize(preceding)
    }

    /// The `". "` replacement for the double-space shortcut, or `None`.
    #[must_use]
    pub fn double_space_period(&self, preceding: &str, typed: char) -> Option<String> {
        featherkey_smart_typing::double_space_period(preceding, typed)
    }

    /// `typed` curled to its typographic form, or returned unchanged.
    #[must_use]
    pub fn smart_quote(&self, preceding: &str, typed: char) -> char {
        featherkey_smart_typing::smart_quote(preceding, typed)
    }

    /// `target` recased to match `source`.
    #[must_use]
    pub fn match_case(&self, source: &str, target: &str) -> String {
        featherkey_smart_typing::match_case(source, target)
    }

    /// Did the word ending at the caret (`word`, already present in
    /// `before`'s tail) begin a new sentence? BR-69's proper-noun
    /// capitalization uses this to defer to auto-capitalization at a
    /// sentence start rather than compete with it.
    #[must_use]
    pub fn preceding_word_starts_sentence(&self, before: &str, word: &str) -> bool {
        featherkey_smart_typing::preceding_word_starts_sentence(before, word)
    }

    /// Should `typed` pull tight against a preceding space (`"word ," ->
    /// "word,"`)? The caller still checks separately whether the caret is
    /// actually preceded by a space to collapse.
    #[must_use]
    pub fn collapses_preceding_space(&self, typed: &str) -> bool {
        featherkey_smart_typing::collapses_preceding_space(typed)
    }
}
