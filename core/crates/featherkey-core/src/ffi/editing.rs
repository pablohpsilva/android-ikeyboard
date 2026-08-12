//! UniFFI surface for cursor movement and word selection (BR-49).
//!
//! Every offset here is `i32` per the portable subset (spec §0.1): unsigned
//! integers become Kotlin inline value classes that Java cannot call. Offsets
//! are **UTF-16 code units**, converted to/against Rust byte offsets inside
//! `editing_api` — see that module's doc comment for why the conversion lives
//! there rather than in each shell. A negative `i32` cannot name a valid
//! offset, so it becomes [`FfiError::InvalidOffset`] like any other invalid
//! offset, never a panic.

use crate::ffi::ffi_types::FfiError;
use crate::ffi::KeyboardCore;

/// A text selection in UTF-16 code-unit offsets, half-open `[start, end)`.
#[derive(uniffi::Record)]
pub struct FfiSelection {
    pub start: i32,
    pub end: i32,
}

#[uniffi::export]
impl KeyboardCore {
    /// One grapheme cluster left of `idx`, in UTF-16 code-unit offsets.
    pub fn cursor_left(&self, text: String, idx: i32) -> Result<i32, FfiError> {
        let idx = usize::try_from(idx).map_err(|_| FfiError::InvalidOffset)?;
        let moved = self.lock().cursor_left(&text, idx)?;
        i32::try_from(moved).map_err(|_| FfiError::InvalidOffset)
    }

    /// One grapheme cluster right of `idx`, in UTF-16 code-unit offsets.
    pub fn cursor_right(&self, text: String, idx: i32) -> Result<i32, FfiError> {
        let idx = usize::try_from(idx).map_err(|_| FfiError::InvalidOffset)?;
        let moved = self.lock().cursor_right(&text, idx)?;
        i32::try_from(moved).map_err(|_| FfiError::InvalidOffset)
    }

    /// The start of the previous word from `idx`, in UTF-16 code-unit offsets.
    pub fn cursor_word_left(&self, text: String, idx: i32) -> Result<i32, FfiError> {
        let idx = usize::try_from(idx).map_err(|_| FfiError::InvalidOffset)?;
        let moved = self.lock().cursor_word_left(&text, idx)?;
        i32::try_from(moved).map_err(|_| FfiError::InvalidOffset)
    }

    /// The end of the next word from `idx`, in UTF-16 code-unit offsets.
    pub fn cursor_word_right(&self, text: String, idx: i32) -> Result<i32, FfiError> {
        let idx = usize::try_from(idx).map_err(|_| FfiError::InvalidOffset)?;
        let moved = self.lock().cursor_word_right(&text, idx)?;
        i32::try_from(moved).map_err(|_| FfiError::InvalidOffset)
    }

    /// The word at `idx`, as a UTF-16 code-unit `[start, end)` selection.
    pub fn select_word_at(&self, text: String, idx: i32) -> Result<FfiSelection, FfiError> {
        let idx = usize::try_from(idx).map_err(|_| FfiError::InvalidOffset)?;
        let (start, end) = self.lock().select_word_at(&text, idx)?;
        Ok(FfiSelection {
            start: i32::try_from(start).map_err(|_| FfiError::InvalidOffset)?,
            end: i32::try_from(end).map_err(|_| FfiError::InvalidOffset)?,
        })
    }
}
