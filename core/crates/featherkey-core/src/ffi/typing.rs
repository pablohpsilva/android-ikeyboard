//! UniFFI surface for the smart-typing rules.
//!
//! `typed` crosses as `String`, not `char`: UniFFI has no char type. An empty
//! string is treated as "no character typed" and yields the identity result,
//! so a shell bug cannot panic the core.

use crate::ffi::KeyboardCore;

#[uniffi::export]
impl KeyboardCore {
    /// Should the next character begin a capitalized word?
    pub fn auto_capitalize(&self, preceding: String) -> bool {
        self.lock().auto_capitalize(&preceding)
    }

    /// The `". "` replacement for the double-space shortcut, or `None`.
    pub fn double_space_period(&self, preceding: String, typed: String) -> Option<String> {
        let ch = typed.chars().next()?;
        self.lock().double_space_period(&preceding, ch)
    }

    /// `typed` curled to its typographic form, or returned unchanged.
    pub fn smart_quote(&self, preceding: String, typed: String) -> String {
        match typed.chars().next() {
            Some(ch) => self.lock().smart_quote(&preceding, ch).to_string(),
            None => typed,
        }
    }

    /// `target` recased to match `source`'s casing.
    pub fn match_case(&self, source: String, target: String) -> String {
        self.lock().match_case(&source, &target)
    }

    /// Did the word ending at the caret (`word`, already present in
    /// `before`'s tail) begin a new sentence? BR-69's proper-noun
    /// capitalization input.
    pub fn preceding_word_starts_sentence(&self, before: String, word: String) -> bool {
        self.lock().preceding_word_starts_sentence(&before, &word)
    }

    /// Should `typed` pull tight against a preceding space? An empty or
    /// multi-character `typed` never does, rather than panicking.
    pub fn collapses_preceding_space(&self, typed: String) -> bool {
        self.lock().collapses_preceding_space(&typed)
    }
}
