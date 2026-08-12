//! UniFFI surface for long-press accent alternates (BR-72, BR-18).
//!
//! `base` crosses as `String`, not `char`: UniFFI has no char type (see
//! `ffi/typing.rs`). An empty string yields no alternates rather than
//! panicking, so a shell bug cannot crash the core.

use crate::ffi::KeyboardCore;

#[uniffi::export]
impl KeyboardCore {
    /// Long-press accent variants for `base`, ordered by the core's active
    /// languages; empty for a letter with no accents (or an empty `base`).
    pub fn alternates_for(&self, base: String) -> Vec<String> {
        match base.chars().next() {
            Some(ch) => self.lock().alternates_for(ch),
            None => Vec::new(),
        }
    }
}
