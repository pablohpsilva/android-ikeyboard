//! The shift key's transitions, exported across the FFI boundary.
//!
//! Pure `(state, input) -> state`: the shell owns the mode (it already stores it
//! to draw the key) and passes it in, so there is no shift state on this side to
//! keep in sync. That is why these take `&self` but never lock the core.

use crate::ffi::ffi_types::*;
use crate::ffi::KeyboardCore;

#[uniffi::export]
impl KeyboardCore {
    /// The mode after a shift tap that landed `gap_ms` after the previous shift
    /// tap. Pass `i64::MAX` when no shift tap immediately preceded this one — a
    /// tap on any other key breaks the double-tap window, so "shift, type,
    /// shift" never locks by accident.
    pub fn shift_on_tap(&self, current: FfiShiftMode, gap_ms: i64) -> FfiShiftMode {
        featherkey_smart_typing::shift_on_tap(current.into(), gap_ms).into()
    }

    /// The mode after a letter is committed: a one-shot is spent, a lock holds.
    pub fn shift_after_letter(&self, current: FfiShiftMode) -> FfiShiftMode {
        featherkey_smart_typing::shift_after_letter(current.into()).into()
    }

    /// The mode after auto-capitalization re-evaluates the caret. Inert under
    /// caps lock: a mid-sentence "wants lowercase" must not cancel a lock the
    /// user deliberately set.
    pub fn shift_after_auto_caps(&self, current: FfiShiftMode, wants_caps: bool) -> FfiShiftMode {
        featherkey_smart_typing::shift_after_auto_caps(current.into(), wants_caps).into()
    }
}
