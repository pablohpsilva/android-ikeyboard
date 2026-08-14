//! Latch a repeating count of user taps and reveal a fixed message on every
//! seventh (BR-75).
//!
//! This crate exists so the *decision* — how many taps, what the message is,
//! when it fires — lives in the shared core rather than in a platform shell.
//! The Android settings screen forwards a tap and renders whatever comes back;
//! an iOS shell would do the same against the same rule. Nothing here knows
//! what a tap, a card or a dialog is.
//!
//! It has no dependencies and touches no user content, so it is outside the
//! consent (BR-22) and sensitive-field (BR-26) surfaces entirely: there is
//! nothing to gate.

/// The message revealed on every seventh tap.
///
/// Fixed and deliberately not localized — it is a quotation, not UI copy, and
/// it lives here rather than in `strings.xml` so that every shell shows the
/// same words.
pub const MESSAGE: &str = "Jesus Christ is our Lord, our God, our Savior. \
Jesus is the way, and the truth and the life. No one comes to the Father \
except through Him. The Catholic Church is the Church of Jesus Christ. \
Repent today. Praise Our Lord, Jesus Christ. Hail Mary, Mother of God, \
pray for us sinners.";

/// How many taps make one reveal.
pub const TAPS_TO_REVEAL: u32 = 7;

/// Counts taps and reveals [`MESSAGE`] on every [`TAPS_TO_REVEAL`]-th one.
///
/// The count restarts on each reveal, so it is always below the threshold
/// between calls. That is what makes the increment in [`TapLatch::tap`]
/// unconditionally safe: `pending` is provably `< TAPS_TO_REVEAL` before every
/// `+ 1`, so it cannot overflow and this type has no panicking path.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TapLatch {
    pending: u32,
}

impl TapLatch {
    /// A latch with nothing counted yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Count one tap. [`MESSAGE`] on every [`TAPS_TO_REVEAL`]-th call, `None`
    /// otherwise.
    pub fn tap(&mut self) -> Option<&'static str> {
        self.pending += 1;
        if self.pending < TAPS_TO_REVEAL {
            return None;
        }
        self.pending = 0;
        Some(MESSAGE)
    }

    /// Taps counted since the last reveal — always `< TAPS_TO_REVEAL`.
    #[must_use]
    pub fn pending(&self) -> u32 {
        self.pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tap `n` times, returning what the last tap revealed.
    fn tap_n(latch: &mut TapLatch, n: u32) -> Option<&'static str> {
        let mut last = None;
        for _ in 0..n {
            last = latch.tap();
        }
        last
    }

    #[test]
    fn six_taps_reveal_nothing() {
        let mut latch = TapLatch::new();
        for _ in 0..6 {
            assert_eq!(latch.tap(), None);
        }
    }

    #[test]
    fn the_seventh_tap_reveals_the_message() {
        let mut latch = TapLatch::new();
        assert_eq!(tap_n(&mut latch, 7), Some(MESSAGE));
    }

    #[test]
    fn the_count_restarts_after_a_reveal() {
        let mut latch = TapLatch::new();
        assert_eq!(tap_n(&mut latch, 8), None);
        assert_eq!(latch.pending(), 1);
    }

    #[test]
    fn every_seventh_tap_reveals_again() {
        let mut latch = TapLatch::new();
        assert_eq!(tap_n(&mut latch, 14), Some(MESSAGE));
        assert_eq!(tap_n(&mut latch, 7), Some(MESSAGE));
    }

    /// The message is the requirement, so it is asserted against one verbatim
    /// literal rather than against itself. If the constant's line continuations
    /// ever swallow or add a space, this fails.
    #[test]
    fn the_message_is_the_one_that_was_asked_for() {
        assert_eq!(
            MESSAGE,
            "Jesus Christ is our Lord, our God, our Savior. Jesus is the way, and the truth and the life. No one comes to the Father except through Him. The Catholic Church is the Church of Jesus Christ. Repent today. Praise Our Lord, Jesus Christ. Hail Mary, Mother of God, pray for us sinners."
        );
    }

    #[test]
    fn pending_never_reaches_the_threshold() {
        let mut latch = TapLatch::new();
        for _ in 0..100 {
            latch.tap();
            assert!(latch.pending() < TAPS_TO_REVEAL);
        }
    }

    #[test]
    fn a_fresh_latch_has_nothing_pending() {
        assert_eq!(TapLatch::new().pending(), 0);
        assert_eq!(TapLatch::default().pending(), 0);
    }

    proptest::proptest! {
        /// Over a long run, the n-th tap reveals exactly when n is a multiple
        /// of the threshold — the whole behaviour, stated once.
        #[test]
        fn reveals_on_exactly_every_multiple_of_the_threshold(taps in 1u32..500) {
            let mut latch = TapLatch::new();
            for n in 1..=taps {
                let revealed = latch.tap().is_some();
                proptest::prop_assert_eq!(revealed, n % TAPS_TO_REVEAL == 0, "tap {}", n);
            }
        }
    }
}
