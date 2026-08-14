//! Correction-event use cases exported across the FFI boundary.
//!
//! Nine methods rather than one "report an event" call with a tagged union: each
//! is a distinct thing the user did, the shell already knows which one happened,
//! and a single entry point would only move the `match` to the wrong side of the
//! boundary while making the signature grow with every new event kind.
//!
//! The detector's state lives in the core (see `crate::correction_events`), so
//! the shell holds none of it and every shell derives the same signals.

use crate::ffi::ffi_types::*;
use crate::ffi::KeyboardCore;

#[uniffi::export]
impl KeyboardCore {
    /// Record that the field autocorrected `from` → `to`, arming the one-slot
    /// revert lookback.
    pub fn correction_on_autocorrect(&self, from: String, to: String) {
        self.lock().correction_on_autocorrect(&from, &to);
    }

    /// Clear the revert lookback after an intervening edit. Returns
    /// [`FfiAutocorrectOutcome::Kept`] when a correction survived, `None` when
    /// there was nothing pending. Idempotent.
    pub fn correction_reset(&self) -> Option<FfiAutocorrectOutcome> {
        self.lock().correction_reset().map(Into::into)
    }

    /// A backspace that undoes the last edit; a revert signal iff it immediately
    /// follows an autocorrect.
    pub fn correction_on_backspace_undo(&self) -> Option<FfiCorrectionSignal> {
        self.lock().correction_on_backspace_undo().map(Into::into)
    }

    /// The user picked suggestion `picked` at `index` for `prefix`. A signal only
    /// for a non-top pick.
    ///
    /// `index` is `i32` rather than `u32` deliberately: unsigned integers become
    /// Kotlin inline value classes that Java cannot call. A negative index reads
    /// as "not a lower-ranked pick" rather than wrapping.
    pub fn correction_on_suggestion_picked(
        &self,
        prefix: String,
        index: i32,
        picked: String,
    ) -> Option<FfiCorrectionSignal> {
        self.lock()
            .correction_on_suggestion_picked(&prefix, index, &picked)
            .map(Into::into)
    }

    /// The user deleted a committed word and retyped; `old` is the rejected form.
    pub fn correction_on_delete_retype(&self, old: String) -> FfiCorrectionSignal {
        self.lock().correction_on_delete_retype(&old).into()
    }

    /// Record that the gate withheld a correction to `word`, arming the reach
    /// lookback.
    pub fn correction_note_withheld(&self, word: String) {
        self.lock().correction_note_withheld(&word);
    }

    /// The user manually committed/picked `word`; [`FfiAutocorrectOutcome::Reached`]
    /// iff it matches the withheld correction.
    pub fn correction_on_manual_word(&self, word: String) -> Option<FfiAutocorrectOutcome> {
        self.lock().correction_on_manual_word(&word).map(Into::into)
    }

    /// A hard context boundary (a new input field): drop all retained state so no
    /// correction judgment leaks across fields.
    pub fn correction_clear(&self) {
        self.lock().correction_clear();
    }

    /// Bound the withheld note's reach window without emitting a signal.
    pub fn correction_expire_withheld(&self) {
        self.lock().correction_expire_withheld();
    }
}
