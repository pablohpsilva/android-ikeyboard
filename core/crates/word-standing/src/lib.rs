//! Has this word earned the right to veto an autocorrect? (BR-77)
//!
//! This crate owns **one** decision and holds no state. It exists apart from
//! `featherkey-personalization` because the two have different reasons to
//! change: the store changes when persistence does, this changes when the
//! policy is tuned. Merging them would mean every tuning pass edits the crate
//! that owns the encrypted blob.
//!
//! The defect it closes: `Personalization::is_known` answered "have I ever
//! typed this?" and `autocorrect` read the answer as BR-12's "clearly
//! intended". Typing a word once therefore made it permanently uncorrectable,
//! and since learning defaults on, every typo a user ever made accumulated
//! into permanent protection.

/// How many un-rejected observations earn a word its veto.
///
/// **A starting value, not a measurement.** Two occurrences are within the
/// range of repeating one slip; three starts to look like a habit. It moves
/// only on a device observation that shows it wrong in one of two directions —
/// a once-typed typo surviving, or a real word being fought over — and the
/// observation is recorded with the change. Tests pin the *behaviour*, never
/// this number.
pub const EARN: u32 = 3;

/// What the user's own behaviour says about a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WordEvidence {
    /// Times observed in the user's typing.
    pub typed: u32,
    /// Times the user actively defended it — reverted an autocorrect of it, or
    /// chose it over a higher-ranked suggestion.
    pub kept: u32,
    /// Times the user themselves replaced it, having typed it.
    pub rejected: u32,
    /// Explicitly added to the personal dictionary by a deliberate action.
    pub whitelisted: bool,
}

/// How much authority a word carries against a proposed correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Never seen. Carries no weight.
    Unknown,
    /// In the user's typing history — informs ranking and prediction, but does
    /// **not** veto a correction. This middle ground is what BR-77 adds.
    Seen,
    /// The user's own word. Vetoes any correction (BR-12).
    Mine,
}

/// The standing `e` has earned.
///
/// Three rules, each answering to something observable:
///
/// 1. Added deliberately → yours, absolutely.
/// 2. Defended once → yours, immediately. Undoing an autocorrect is the most
///    explicit statement a user can make without opening settings, so one is
///    enough: fight the keyboard once and it stops.
/// 3. Typed repeatedly without being repeatedly undone → yours. `rejected`
///    subtracts, so a habitual typo the user keeps fixing never graduates
///    however often it is typed — the case a plain count threshold gets wrong.
#[must_use]
pub fn standing(e: &WordEvidence) -> Standing {
    if e.whitelisted || e.kept > 0 {
        return Standing::Mine;
    }
    if e.typed == 0 {
        return Standing::Unknown;
    }
    if e.typed.saturating_sub(e.rejected) >= EARN {
        Standing::Mine
    } else {
        Standing::Seen
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::{standing, Standing, WordEvidence, EARN};
    use proptest::prelude::*;

    /// A word the user has typed `n` times and done nothing else with.
    fn typed(n: u32) -> WordEvidence {
        WordEvidence {
            typed: n,
            kept: 0,
            rejected: 0,
            whitelisted: false,
        }
    }

    #[test]
    fn a_word_never_seen_is_unknown() {
        assert_eq!(standing(&typed(0)), Standing::Unknown);
    }

    /// THE defect. Before BR-77 this returned "known" and vetoed forever.
    #[test]
    fn a_word_typed_once_is_seen_but_not_mine() {
        assert_eq!(standing(&typed(1)), Standing::Seen);
    }

    #[test]
    fn repeated_use_earns_it() {
        assert_eq!(standing(&typed(EARN - 1)), Standing::Seen);
        assert_eq!(standing(&typed(EARN)), Standing::Mine);
    }

    /// One revert is enough — the rule that makes the keyboard stop fighting
    /// the user after a single correction.
    #[test]
    fn defending_a_word_once_earns_it_immediately() {
        let e = WordEvidence {
            typed: 1,
            kept: 1,
            rejected: 0,
            whitelisted: false,
        };
        assert_eq!(standing(&e), Standing::Mine);
    }

    #[test]
    fn a_habitual_typo_the_user_keeps_fixing_never_graduates() {
        let e = WordEvidence {
            typed: 50,
            kept: 0,
            rejected: 50,
            whitelisted: false,
        };
        assert_eq!(standing(&e), Standing::Seen);
    }

    #[test]
    fn rejections_do_not_underflow() {
        let e = WordEvidence {
            typed: 1,
            kept: 0,
            rejected: u32::MAX,
            whitelisted: false,
        };
        assert_eq!(standing(&e), Standing::Seen);
    }

    #[test]
    fn an_explicitly_added_word_is_mine_even_untyped() {
        let e = WordEvidence {
            typed: 0,
            kept: 0,
            rejected: 0,
            whitelisted: true,
        };
        assert_eq!(standing(&e), Standing::Mine);
    }

    proptest! {
        /// I-1: a whitelisted word is Mine whatever else is true.
        #[test]
        fn whitelisting_always_wins(t: u32, k: u32, r: u32) {
            let e = WordEvidence { typed: t, kept: k, rejected: r, whitelisted: true };
            prop_assert_eq!(standing(&e), Standing::Mine);
        }

        /// I-2: one defence is enough, whatever else is true.
        #[test]
        fn any_defence_wins(t: u32, r: u32, k in 1u32..) {
            let e = WordEvidence { typed: t, kept: k, rejected: r, whitelisted: false };
            prop_assert_eq!(standing(&e), Standing::Mine);
        }

        /// Total and panic-free on every input (SEDD §5.5 r3).
        #[test]
        fn never_panics(t: u32, k: u32, r: u32, w: bool) {
            let _ = standing(&WordEvidence { typed: t, kept: k, rejected: r, whitelisted: w });
        }
    }
}
