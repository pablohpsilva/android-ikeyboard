//! Long-press accent alternates use case (BR-72, BR-18).
//!
//! Thin delegation onto `featherkey_keymap`: the ordering rule itself is
//! already proven in that crate's own tests. What lives here is the
//! wiring — the core already knows its active languages ([`Self::active_languages`]),
//! so the shell no longer passes them in on every call.

use crate::FeatherKeyCore;

impl FeatherKeyCore {
    /// Long-press accent variants for `base`, ordered by the active
    /// languages (primary first); empty for a letter with no accents.
    #[must_use]
    pub fn alternates_for(&self, base: char) -> Vec<String> {
        featherkey_keymap::alternates_for(base, &self.active_languages())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn core() -> FeatherKeyCore {
        FeatherKeyCore::new(vec![("en".to_owned(), vec!["cat".to_owned()])]).unwrap()
    }

    #[test]
    fn alternates_for_delegates_to_the_keymap_crate() {
        let c = core();
        assert_eq!(
            c.alternates_for('e'),
            featherkey_keymap::alternates_for('e', &["en".to_owned()])
        );
    }

    #[test]
    fn a_letter_with_no_accents_is_empty() {
        assert!(core().alternates_for('q').is_empty());
    }

    #[test]
    fn ordering_follows_the_active_languages() {
        let mut c = core();
        c.set_active_languages(vec![("de".to_owned(), vec!["katze".to_owned()])])
            .unwrap();
        assert_eq!(c.alternates_for('a').first().unwrap(), "ä");
    }
}
