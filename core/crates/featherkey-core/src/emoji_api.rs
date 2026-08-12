//! Emoji catalog and recently-used use cases (BR-44).
//!
//! Thin delegation onto `featherkey_emoji`: the catalog is stateless data,
//! and the recents model's own behaviour (dedup, cap, import semantics) is
//! already proven in that crate's own tests. What lives here is the wiring —
//! holding the model on [`FeatherKeyCore`] so it persists across sessions
//! like every other learned/preference state (see `learn.rs`'s
//! `persist`/`restore`).

use featherkey_emoji::EmojiCategory;

use crate::FeatherKeyCore;

impl FeatherKeyCore {
    /// The bundled emoji catalog, in display order.
    #[must_use]
    pub fn emoji_categories(&self) -> Vec<EmojiCategory> {
        featherkey_emoji::categories()
    }

    /// The user's recently-used emoji, most-recent-first.
    #[must_use]
    pub fn emoji_recents(&self) -> Vec<String> {
        self.emoji.list()
    }

    /// Record `emoji` as the most recently used.
    pub fn record_emoji_use(&mut self, emoji: &str) {
        self.emoji.record(emoji);
    }

    /// Migrate legacy recents (already most-recent-first, as the retired
    /// Kotlin `EmojiRecents.list()` returned them) from the plain
    /// `SharedPreferences` store. Set-semantics, idempotent: safe to call
    /// again on a retried/interrupted upgrade without doubling the list.
    pub fn import_emoji_recents<I: IntoIterator<Item = String>>(&mut self, recents: I) {
        self.emoji.import(recents);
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
    fn emoji_categories_delegates_to_the_catalog() {
        assert_eq!(core().emoji_categories(), featherkey_emoji::categories());
    }

    #[test]
    fn a_new_core_has_no_emoji_recents() {
        assert!(core().emoji_recents().is_empty());
    }

    #[test]
    fn recording_and_reading_recents_round_trips() {
        let mut c = core();
        c.record_emoji_use("😀");
        c.record_emoji_use("🎹");
        assert_eq!(c.emoji_recents(), vec!["🎹", "😀"]);
    }

    #[test]
    fn import_emoji_recents_is_idempotent() {
        let mut c = core();
        c.import_emoji_recents(vec!["😀".to_owned(), "🎹".to_owned()]);
        c.import_emoji_recents(vec!["😀".to_owned(), "🎹".to_owned()]);
        assert_eq!(c.emoji_recents(), vec!["😀".to_owned(), "🎹".to_owned()]);
    }
}
