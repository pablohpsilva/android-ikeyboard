//! Cursor-movement and selection use cases.
//!
//! # The offset contract
//! `featherkey-editing` works in **byte** offsets into a Rust `&str`. Both
//! shells work in **UTF-16 code units** — Kotlin's `CharSequence` and Swift's
//! `NSRange`/`UITextInput` are UTF-16 at the editor boundary. Converting in
//! each shell would mean two implementations of the same fiddly rule, and the
//! one that drifts would corrupt emoji. So the FFI speaks UTF-16 and converts
//! here, once, for every shell.
//!
//! An offset that falls inside a surrogate pair has no byte equivalent and is
//! rejected as a value rather than guessed at.

use crate::FeatherKeyCore;

/// The byte offset corresponding to UTF-16 code-unit offset `u16_idx`, or
/// `None` if it is out of range or splits a surrogate pair.
pub(crate) fn utf16_to_byte(text: &str, u16_idx: usize) -> Option<usize> {
    if u16_idx == 0 {
        return Some(0);
    }
    let mut units = 0usize;
    for (byte_idx, ch) in text.char_indices() {
        if units == u16_idx {
            return Some(byte_idx);
        }
        units += ch.len_utf16();
    }
    (units == u16_idx).then_some(text.len())
}

/// The UTF-16 code-unit offset corresponding to byte offset `byte_idx`, or
/// `None` if it is out of range or not a character boundary.
pub(crate) fn byte_to_utf16(text: &str, byte_idx: usize) -> Option<usize> {
    if byte_idx > text.len() || !text.is_char_boundary(byte_idx) {
        return None;
    }
    Some(text[..byte_idx].chars().map(char::len_utf16).sum())
}

impl FeatherKeyCore {
    /// One grapheme left of `idx`, in UTF-16 offsets.
    ///
    /// # Errors
    /// [`featherkey_editing::EditError`] if `idx` is not a valid position.
    pub fn cursor_left(
        &self,
        text: &str,
        idx: usize,
    ) -> Result<usize, featherkey_editing::EditError> {
        let b = utf16_to_byte(text, idx).ok_or(featherkey_editing::EditError::OutOfBounds)?;
        let moved = featherkey_editing::move_left(text, b)?;
        byte_to_utf16(text, moved).ok_or(featherkey_editing::EditError::OutOfBounds)
    }

    /// One grapheme right of `idx`, in UTF-16 offsets.
    ///
    /// # Errors
    /// [`featherkey_editing::EditError`] if `idx` is not a valid position.
    pub fn cursor_right(
        &self,
        text: &str,
        idx: usize,
    ) -> Result<usize, featherkey_editing::EditError> {
        let b = utf16_to_byte(text, idx).ok_or(featherkey_editing::EditError::OutOfBounds)?;
        let moved = featherkey_editing::move_right(text, b)?;
        byte_to_utf16(text, moved).ok_or(featherkey_editing::EditError::OutOfBounds)
    }

    /// The start of the previous word from `idx`, in UTF-16 offsets.
    ///
    /// # Errors
    /// [`featherkey_editing::EditError`] if `idx` is not a valid position.
    pub fn cursor_word_left(
        &self,
        text: &str,
        idx: usize,
    ) -> Result<usize, featherkey_editing::EditError> {
        let b = utf16_to_byte(text, idx).ok_or(featherkey_editing::EditError::OutOfBounds)?;
        let moved = featherkey_editing::word_left(text, b)?;
        byte_to_utf16(text, moved).ok_or(featherkey_editing::EditError::OutOfBounds)
    }

    /// The end of the next word from `idx`, in UTF-16 offsets.
    ///
    /// # Errors
    /// [`featherkey_editing::EditError`] if `idx` is not a valid position.
    pub fn cursor_word_right(
        &self,
        text: &str,
        idx: usize,
    ) -> Result<usize, featherkey_editing::EditError> {
        let b = utf16_to_byte(text, idx).ok_or(featherkey_editing::EditError::OutOfBounds)?;
        let moved = featherkey_editing::word_right(text, b)?;
        byte_to_utf16(text, moved).ok_or(featherkey_editing::EditError::OutOfBounds)
    }

    /// The `[start, end)` range of the word at `idx`, in UTF-16 offsets.
    ///
    /// # Errors
    /// [`featherkey_editing::EditError`] if `idx` is not a valid position.
    pub fn select_word_at(
        &self,
        text: &str,
        idx: usize,
    ) -> Result<(usize, usize), featherkey_editing::EditError> {
        let b = utf16_to_byte(text, idx).ok_or(featherkey_editing::EditError::OutOfBounds)?;
        let (start, end) = featherkey_editing::select_word(text, b)?;
        let start16 =
            byte_to_utf16(text, start).ok_or(featherkey_editing::EditError::OutOfBounds)?;
        let end16 = byte_to_utf16(text, end).ok_or(featherkey_editing::EditError::OutOfBounds)?;
        Ok((start16, end16))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_offsets_are_identical_in_both_encodings() {
        assert_eq!(utf16_to_byte("hello", 3), Some(3));
        assert_eq!(byte_to_utf16("hello", 3), Some(3));
    }

    #[test]
    fn a_multibyte_char_shifts_byte_offsets_but_not_utf16_ones() {
        // "café" — é is 2 bytes in UTF-8, 1 UTF-16 code unit.
        assert_eq!(utf16_to_byte("café", 4), Some(5));
        assert_eq!(byte_to_utf16("café", 5), Some(4));
    }

    #[test]
    fn an_emoji_is_two_utf16_units_and_four_bytes() {
        // "a🎹b" — the piano is a surrogate pair in UTF-16, 4 bytes in UTF-8.
        assert_eq!(utf16_to_byte("a🎹b", 3), Some(5));
        assert_eq!(byte_to_utf16("a🎹b", 5), Some(3));
    }

    #[test]
    fn an_offset_inside_a_surrogate_pair_is_rejected() {
        // Index 2 splits the piano's surrogate pair — there is no byte offset
        // that means it, so return None rather than guess.
        assert_eq!(utf16_to_byte("a🎹b", 2), None);
    }

    #[test]
    fn an_out_of_range_offset_is_rejected() {
        assert_eq!(utf16_to_byte("hi", 99), None);
        assert_eq!(byte_to_utf16("hi", 99), None);
    }

    #[test]
    fn the_end_offset_is_valid() {
        assert_eq!(utf16_to_byte("hi", 2), Some(2));
        assert_eq!(byte_to_utf16("hi", 2), Some(2));
    }
}
