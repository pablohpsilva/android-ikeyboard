//! Derive learning signals from the user's correction behaviour.
//!
//! The shell already observes the raw editing events — an autocorrect commit, a
//! backspace-undo, a suggestion pick, a delete-then-retype. This turns them into
//! the signals the correction model consumes, with a fixed one-slot lookback and
//! no platform types, so every shell derives them identically instead of
//! re-deriving the edge cases in its own language.
//!
//! Ported from the Android Kotlin `CorrectionDetector`, whose unit test is
//! reproduced verbatim in `tests.rs` as the specification of these rules.

#[cfg(test)]
mod tests;

/// The real-world outcome of the last gated autocorrect: the training signal the
/// neural gate consumes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The user immediately undid the correction.
    Reverted,
    /// The user typed on or hit a boundary — the correction survived.
    Kept,
    /// The user reached, by hand, a correction the gate declined to apply.
    Reached,
}

/// A learning signal derived from the user's correction behaviour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorrectionSignal {
    /// The user immediately undid an autocorrect — `word` is what they had typed
    /// (the "from" the autocorrect replaced), a strong "leave my word alone" hint.
    RevertAfterAutocorrect { word: String },
    /// The user picked a suggestion that was not the top-ranked one for `prefix`;
    /// `picked` is what they chose (only emitted when the pick's index > 0).
    LowerRankedPick { prefix: String, picked: String },
    /// The user deleted a just-committed word and retyped — `word` is the form
    /// they rejected (a low-weight negative signal).
    DeleteRetype { word: String },
}

/// A fixed one-slot lookback state machine over the shell's editing events.
///
/// The only retained state is the "from" word of the most recent autocorrect;
/// any other event clears it, so [`on_backspace_undo`](Self::on_backspace_undo)
/// emits a revert only when the backspace *immediately* follows an autocorrect.
/// The pick and delete-retype events are stateless and report directly.
///
/// Single-threaded by intent, like the rest of the per-keystroke path; the
/// composition root holds it behind the core's own lock.
#[derive(Debug, Default)]
pub struct CorrectionDetector {
    /// The "from" word of the last autocorrect, or `None` once consumed/cleared.
    pending_autocorrect: Option<String>,
    /// The word a correction was WITHHELD in favour of (the core would have
    /// corrected to it but the gate held back). Consulted by
    /// [`on_manual_word`](Self::on_manual_word); its lifetime is BOUNDED to the
    /// immediately-following manual commit/pick — a non-matching `on_manual_word`
    /// expires it — so a common word withheld once and never reached cannot fire
    /// a false [`Outcome::Reached`] a sentence (or field) later. Not touched by
    /// [`reset`](Self::reset), so it survives the intervening character edits
    /// between the withhold and a same-window manual landing.
    last_withheld: Option<String>,
    /// True only for the single `on_manual_word` call that immediately follows a
    /// `note_withheld` within the same commit. It shields the withheld note from
    /// being expired by that same-commit self-check (the boundary that typed the
    /// weak word also runs an `on_manual_word` on it), so a delete-then-retype
    /// reach at the NEXT commit still sees the note.
    withheld_fresh: bool,
}

impl CorrectionDetector {
    /// Record that the field autocorrected `from` → `to`. Arms the one-slot
    /// lookback so a following [`on_backspace_undo`](Self::on_backspace_undo) is
    /// read as a revert.
    ///
    /// `to` is unused today and is kept in the signature because the call site
    /// has it and a future weighting of the signal will want it; dropping it
    /// would mean changing every shell's call when that happens.
    pub fn on_autocorrect(&mut self, from: &str, _to: &str) {
        self.pending_autocorrect = Some(from.to_owned());
    }

    /// Clear the one-slot lookback. The shell calls this on any input event that
    /// is not the autocorrect itself or the immediate backspace after it — a
    /// typed character, an uncorrected word commit, a newline — so the revert
    /// signal fires ONLY when the backspace immediately follows the autocorrect.
    /// Without it a backspace many words later would be misread as a revert.
    /// Idempotent.
    ///
    /// Returns [`Outcome::Kept`] when it actually clears a pending autocorrect:
    /// the user typed on / hit a boundary rather than reverting, so the
    /// correction survived — a confirming training signal. Returns `None` when
    /// there was no pending autocorrect. Does NOT touch the withheld note.
    pub fn reset(&mut self) -> Option<Outcome> {
        self.pending_autocorrect.take().map(|_| Outcome::Kept)
    }

    /// A backspace that undoes the last edit. Emits
    /// [`CorrectionSignal::RevertAfterAutocorrect`] iff it immediately follows an
    /// autocorrect; the signal is one-shot (the slot is cleared).
    pub fn on_backspace_undo(&mut self) -> Option<CorrectionSignal> {
        self.pending_autocorrect
            .take()
            .map(|word| CorrectionSignal::RevertAfterAutocorrect { word })
    }

    /// The user picked suggestion `picked` at `index` for `prefix`. Emits
    /// [`CorrectionSignal::LowerRankedPick`] only when `index` > 0 (a non-top
    /// pick). Clears any pending autocorrect (this is a distinct event).
    ///
    /// `index` is signed because the FFI uses `i32` so Java can call it; a
    /// negative index reads as "not a lower-ranked pick" rather than wrapping.
    pub fn on_suggestion_picked(
        &mut self,
        prefix: &str,
        index: i32,
        picked: &str,
    ) -> Option<CorrectionSignal> {
        self.pending_autocorrect = None;
        if index > 0 {
            Some(CorrectionSignal::LowerRankedPick {
                prefix: prefix.to_owned(),
                picked: picked.to_owned(),
            })
        } else {
            None
        }
    }

    /// The user deleted a committed word and retyped; `old` is the rejected form.
    /// Clears any pending autocorrect (this is a distinct event).
    pub fn on_delete_retype(&mut self, old: &str) -> CorrectionSignal {
        self.pending_autocorrect = None;
        CorrectionSignal::DeleteRetype {
            word: old.to_owned(),
        }
    }

    /// Record that the core WITHHELD a correction to `word` (a counterfactual: it
    /// would have corrected to `word` but the gate held back). Arms the reach
    /// lookback so a later [`on_manual_word`](Self::on_manual_word) that lands on
    /// `word` is read as a confirming [`Outcome::Reached`]. Overwrites any prior
    /// un-reached withhold.
    pub fn note_withheld(&mut self, word: &str) {
        self.last_withheld = Some(word.to_owned());
        self.withheld_fresh = true;
    }

    /// The user manually committed/picked `word`. Returns [`Outcome::Reached`]
    /// iff it matches the last withheld correction — the user reached, by hand,
    /// the word the gate declined to auto-apply, confirming the gate was too
    /// cautious.
    ///
    /// The signal is one-shot (a match consumes the note). A NON-match also
    /// consumes the note — bounding its lifetime to the immediately-following
    /// manual word — UNLESS this is the shielded same-commit self-check
    /// (`withheld_fresh`), so the weak word's own boundary does not expire the
    /// note before a next-commit reach. This prevents a stale note from firing a
    /// false Reached a word/sentence/field later.
    pub fn on_manual_word(&mut self, word: &str) -> Option<Outcome> {
        if self.last_withheld.as_deref() == Some(word) {
            self.last_withheld = None;
            self.withheld_fresh = false;
            return Some(Outcome::Reached);
        }
        if !self.withheld_fresh {
            self.last_withheld = None; // expire a stale, un-reached note
        }
        self.withheld_fresh = false;
        None
    }

    /// Drop ALL retained state — the revert lookback AND the withheld note —
    /// without emitting any signal. The shell calls this at a hard context
    /// boundary (a new input field) so no correction judgment leaks across
    /// fields.
    pub fn clear(&mut self) {
        self.pending_autocorrect = None;
        self.last_withheld = None;
        self.withheld_fresh = false;
    }

    /// Bound the withheld note's reach window: drop it without emitting any
    /// signal. [`on_manual_word`](Self::on_manual_word) already expires a stale
    /// note when the very next event IS a checked manual word (an uncorrected
    /// boundary commit or a suggestion pick) — but a swipe, a symbol/emoji, a
    /// whole-word delete-retype, a newline, or a DIFFERENT word's own autocorrect
    /// never call it at all, so none of those used to expire the note: it could
    /// survive across them indefinitely and later fire a false
    /// [`Outcome::Reached`] when the user, unrelatedly, typed the withheld word
    /// (a stale counterfactual mis-training the gate). The shell calls this
    /// alongside [`reset`](Self::reset) for exactly those event kinds — never for
    /// a plain typed character or the same-commit self-check — so a genuine
    /// same-window delete-and-retype (the `withheld_fresh` shield) still reaches.
    /// Does not touch the revert lookback. Idempotent.
    pub fn expire_withheld(&mut self) {
        self.last_withheld = None;
        self.withheld_fresh = false;
    }
}
