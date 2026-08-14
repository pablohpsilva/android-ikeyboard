//! The shift key's state machine.
//!
//! Capitalization has two halves: [`auto_capitalize`](crate::auto_capitalize)
//! decides whether the *caret* wants a capital, and this decides what the *key*
//! is currently asking for. They meet in [`shift_after_auto_caps`], which is why
//! both live in this crate rather than in two.
//!
//! Pure transitions — `(state, input) -> state`. The state itself stays with the
//! shell, which already stores it to draw the key; moving it here would mean two
//! copies to keep in sync across an FFI boundary for no gain.
//!
//! Ported from the Android Kotlin `ShiftKey`, whose unit test is reproduced in
//! this file's test module as the specification.

/// What the shift key is currently asking for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShiftMode {
    /// Letters commit as typed.
    #[default]
    Off,
    /// One-shot: the next letter is upper-cased, then shift clears. Set by a
    /// single shift tap and by auto-capitalization at a sentence start.
    OneShot,
    /// Caps lock: every letter is upper-cased until shift is tapped again.
    Locked,
}

/// Longest gap between two shift taps that still reads as a double-tap.
/// Matches Android's `ViewConfiguration.getDoubleTapTimeout()`.
pub const DOUBLE_TAP_MS: i64 = 300;

/// The mode after a shift tap that landed `gap_ms` after the previous shift tap.
///
/// `gap_ms` is signed because every shell measures it with a signed clock
/// (Kotlin `Long`, Swift `Int64`). The shell passes `i64::MAX` when no shift tap
/// immediately preceded this one — a tap on any other key breaks the window, so
/// "shift, type, shift" can never lock by accident. A **negative** gap means the
/// clock ran backwards; locking on that would be a surprise, so it reads as
/// "long ago" like the sentinel does.
///
/// Note the lock check comes first: a third quick tap releases rather than
/// re-locking, so a triple-tap is not a no-op.
#[must_use]
pub fn shift_on_tap(current: ShiftMode, gap_ms: i64) -> ShiftMode {
    if current == ShiftMode::Locked {
        ShiftMode::Off
    } else if (0..=DOUBLE_TAP_MS).contains(&gap_ms) {
        ShiftMode::Locked
    } else if current == ShiftMode::OneShot {
        ShiftMode::Off
    } else {
        ShiftMode::OneShot
    }
}

/// The mode after a letter is committed: a one-shot is spent, a lock holds.
/// This is what lets the user type many words in capitals off one double-tap.
#[must_use]
pub fn shift_after_letter(current: ShiftMode) -> ShiftMode {
    if current == ShiftMode::OneShot {
        ShiftMode::Off
    } else {
        current
    }
}

/// The mode after auto-capitalization re-evaluates the caret (`wants_caps` is
/// [`auto_capitalize`](crate::auto_capitalize)'s verdict, recomputed on every
/// space, backspace, enter and suggestion pick).
///
/// Inert under caps lock: a mid-sentence "wants lowercase" must not cancel a lock
/// the user deliberately set.
#[must_use]
pub fn shift_after_auto_caps(current: ShiftMode, wants_caps: bool) -> ShiftMode {
    match (current, wants_caps) {
        (ShiftMode::Locked, _) => ShiftMode::Locked,
        (_, true) => ShiftMode::OneShot,
        (_, false) => ShiftMode::Off,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::{
        shift_after_auto_caps, shift_after_letter, shift_on_tap, ShiftMode, DOUBLE_TAP_MS,
    };

    /// No shift tap immediately preceded this one — what the shell passes after
    /// any other key was pressed, and for the very first tap on a fresh field.
    const ALONE: i64 = i64::MAX;

    fn tap(current: ShiftMode) -> ShiftMode {
        shift_on_tap(current, ALONE)
    }

    #[test]
    fn a_lone_tap_toggles_the_one_shot() {
        assert_eq!(tap(ShiftMode::Off), ShiftMode::OneShot);
        assert_eq!(tap(ShiftMode::OneShot), ShiftMode::Off);
    }

    #[test]
    fn two_quick_taps_lock_caps() {
        let first = tap(ShiftMode::Off);
        assert_eq!(first, ShiftMode::OneShot);
        assert_eq!(shift_on_tap(first, DOUBLE_TAP_MS - 1), ShiftMode::Locked);
    }

    #[test]
    fn the_double_tap_window_is_inclusive_at_its_edge() {
        assert_eq!(
            shift_on_tap(ShiftMode::OneShot, DOUBLE_TAP_MS),
            ShiftMode::Locked
        );
        assert_eq!(
            shift_on_tap(ShiftMode::OneShot, DOUBLE_TAP_MS + 1),
            ShiftMode::Off
        );
    }

    #[test]
    fn two_slow_taps_do_not_lock() {
        let first = tap(ShiftMode::Off);
        assert_eq!(shift_on_tap(first, 900), ShiftMode::Off);
    }

    #[test]
    fn a_second_quick_tap_locks_even_when_the_first_disarmed_auto_caps() {
        // Auto-caps armed the one-shot; tap 1 clears it, tap 2 still means "lock".
        let after_first = tap(ShiftMode::OneShot);
        assert_eq!(after_first, ShiftMode::Off);
        assert_eq!(shift_on_tap(after_first, 120), ShiftMode::Locked);
    }

    #[test]
    fn the_next_tap_always_releases_the_lock() {
        assert_eq!(shift_on_tap(ShiftMode::Locked, 50), ShiftMode::Off); // triple-tap
        assert_eq!(shift_on_tap(ShiftMode::Locked, ALONE), ShiftMode::Off); // much later
    }

    #[test]
    fn releasing_the_lock_then_tapping_again_re_locks() {
        let released = shift_on_tap(ShiftMode::Locked, 50);
        assert_eq!(released, ShiftMode::Off);
        assert_eq!(shift_on_tap(released, 50), ShiftMode::Locked);
    }

    // --- Typing under the lock ----------------------------------------------

    #[test]
    fn a_letter_spends_a_one_shot_but_never_the_lock() {
        assert_eq!(shift_after_letter(ShiftMode::OneShot), ShiftMode::Off);
        assert_eq!(shift_after_letter(ShiftMode::Locked), ShiftMode::Locked);
        assert_eq!(shift_after_letter(ShiftMode::Off), ShiftMode::Off);
    }

    #[test]
    fn auto_caps_cannot_cancel_the_lock() {
        // The auto-caps pass runs after every space/backspace/enter and says
        // "lowercase please" mid-sentence — that must not unlock.
        assert_eq!(
            shift_after_auto_caps(ShiftMode::Locked, false),
            ShiftMode::Locked
        );
        assert_eq!(
            shift_after_auto_caps(ShiftMode::Locked, true),
            ShiftMode::Locked
        );
        // Unlocked, it behaves exactly as before.
        assert_eq!(
            shift_after_auto_caps(ShiftMode::Off, true),
            ShiftMode::OneShot
        );
        assert_eq!(
            shift_after_auto_caps(ShiftMode::OneShot, false),
            ShiftMode::Off
        );
    }

    /// The whole journey the feature exists for: double-tap, type several words
    /// in capitals, then one tap to go back to normal typing.
    #[test]
    fn double_tap_type_many_words_then_one_tap_returns_to_default() {
        let mut mode = ShiftMode::Off;

        mode = shift_on_tap(mode, ALONE);
        mode = shift_on_tap(mode, 140);
        assert_eq!(mode, ShiftMode::Locked, "two quick taps must lock");

        // Type "HELLO BIG WORLD": every letter is upper-cased and the lock holds
        // across letters, spaces and the auto-caps pass that follows each space.
        for ch in "hello big world".chars() {
            if ch == ' ' {
                mode = shift_after_auto_caps(mode, false); // mid-sentence
            } else {
                assert_eq!(mode, ShiftMode::Locked, "letter '{ch}' must be capitalised");
                mode = shift_after_letter(mode);
            }
            assert_eq!(mode, ShiftMode::Locked, "the lock must survive '{ch}'");
        }

        // One more tap — long after the last one, since the user has been typing.
        mode = shift_on_tap(mode, ALONE);
        assert_eq!(mode, ShiftMode::Off, "a single tap returns to default");

        // And typing is lower-case again.
        assert_eq!(shift_after_letter(mode), ShiftMode::Off);
    }

    #[test]
    fn an_intervening_key_press_breaks_the_double_tap() {
        // "shift, a, shift" typed fast: the shell reports no preceding shift tap,
        // so the second tap toggles the one-shot back on instead of locking.
        let first = tap(ShiftMode::Off);
        assert_eq!(shift_on_tap(ShiftMode::Off, ALONE), ShiftMode::OneShot);
        assert_eq!(first, ShiftMode::OneShot);
    }

    /// New here: the sentinel must read as "long ago", never overflow into the
    /// lock window.
    #[test]
    fn a_saturated_gap_never_reads_as_a_double_tap() {
        assert_eq!(shift_on_tap(ShiftMode::Off, i64::MAX), ShiftMode::OneShot);
        assert_eq!(shift_on_tap(ShiftMode::OneShot, i64::MAX), ShiftMode::Off);
    }

    /// A backwards clock must not lock, and must not panic or wrap into a small
    /// positive gap. Unreachable from Kotlin; reachable over the FFI.
    #[test]
    fn a_negative_gap_reads_as_long_ago() {
        assert_eq!(shift_on_tap(ShiftMode::Off, -1), ShiftMode::OneShot);
        assert_eq!(shift_on_tap(ShiftMode::OneShot, i64::MIN), ShiftMode::Off);
    }
}
