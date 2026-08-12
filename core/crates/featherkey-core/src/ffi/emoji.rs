//! UniFFI surface for the emoji catalog and recently-used model (BR-44).

use crate::ffi::KeyboardCore;

/// One category on the emoji page: a tab glyph plus its emoji, in display
/// order. Mirrors [`featherkey_emoji::EmojiCategory`].
#[derive(uniffi::Record)]
pub struct FfiEmojiCategory {
    pub tab_glyph: String,
    pub emojis: Vec<String>,
}

impl From<featherkey_emoji::EmojiCategory> for FfiEmojiCategory {
    fn from(c: featherkey_emoji::EmojiCategory) -> Self {
        FfiEmojiCategory {
            tab_glyph: c.tab_glyph,
            emojis: c.emojis,
        }
    }
}

#[uniffi::export]
impl KeyboardCore {
    /// The bundled emoji catalog, in display order.
    pub fn emoji_categories(&self) -> Vec<FfiEmojiCategory> {
        self.lock()
            .emoji_categories()
            .into_iter()
            .map(FfiEmojiCategory::from)
            .collect()
    }

    /// The user's recently-used emoji, most-recent-first.
    pub fn emoji_recents(&self) -> Vec<String> {
        self.lock().emoji_recents()
    }

    /// Record `emoji` as the most recently used.
    pub fn record_emoji_use(&self, emoji: String) {
        self.lock().record_emoji_use(&emoji);
    }

    /// Migrate legacy recents (already most-recent-first) from the Kotlin
    /// SharedPreferences store (set-semantics; idempotent).
    pub fn import_emoji_recents(&self, recents: Vec<String>) {
        self.lock().import_emoji_recents(recents);
    }
}
