//! Correction-event use cases: the shell reports what the user just did, and the
//! core answers with the learning signal it means.
//!
//! Thin delegation to [`featherkey_correction_events::CorrectionDetector`], held
//! in the composition root so the state lives on the same side of the FFI as the
//! model that consumes it (`featherkey-corrections`). The detector is transient:
//! it holds a one-slot lookback and a bounded withheld note, never anything worth
//! persisting, so nothing here touches the secure store.

use featherkey_correction_events::{CorrectionSignal, Outcome};

use crate::FeatherKeyCore;

impl FeatherKeyCore {
    /// Record that the field autocorrected `from` → `to`, arming the revert
    /// lookback.
    pub fn correction_on_autocorrect(&mut self, from: &str, to: &str) {
        self.correction_events.on_autocorrect(from, to);
    }

    /// Clear the revert lookback after an intervening edit; reports
    /// [`Outcome::Kept`] when a correction survived.
    pub fn correction_reset(&mut self) -> Option<Outcome> {
        self.correction_events.reset()
    }

    /// A backspace that undoes the last edit.
    pub fn correction_on_backspace_undo(&mut self) -> Option<CorrectionSignal> {
        self.correction_events.on_backspace_undo()
    }

    /// The user picked suggestion `picked` at `index` for `prefix`.
    pub fn correction_on_suggestion_picked(
        &mut self,
        prefix: &str,
        index: i32,
        picked: &str,
    ) -> Option<CorrectionSignal> {
        self.correction_events
            .on_suggestion_picked(prefix, index, picked)
    }

    /// The user deleted a committed word and retyped.
    pub fn correction_on_delete_retype(&mut self, old: &str) -> CorrectionSignal {
        self.correction_events.on_delete_retype(old)
    }

    /// Record that the gate withheld a correction to `word`.
    pub fn correction_note_withheld(&mut self, word: &str) {
        self.correction_events.note_withheld(word);
    }

    /// The user manually committed/picked `word`.
    pub fn correction_on_manual_word(&mut self, word: &str) -> Option<Outcome> {
        self.correction_events.on_manual_word(word)
    }

    /// A hard context boundary (a new field): drop all retained state.
    pub fn correction_clear(&mut self) {
        self.correction_events.clear();
    }

    /// Bound the withheld note's reach window without emitting a signal.
    pub fn correction_expire_withheld(&mut self) {
        self.correction_events.expire_withheld();
    }
}
