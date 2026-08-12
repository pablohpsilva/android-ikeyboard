//! The user's recently-used emoji, most-recent-first and deduped, for the
//! emoji page's "recents" tab (BR-44). Which emoji you picked is a
//! convenience preference, not personal text — it never goes through the
//! tap-learning path, and is persisted as its own atomic blob under
//! [`Namespace::EmojiRecents`] through the injected [`SecureStore`] port
//! (this crate is the sole writer of that namespace).
//!
//! Ported from the retired Kotlin `EmojiRecents`, which stored the same
//! newest-first, deduped, 30-capped list newline-joined in plain
//! `SharedPreferences`. [`Recents::import`] carries that list across on
//! upgrade — see the crate README for why a migrated entry lands behind
//! (not in front of) anything already recorded natively.

use featherkey_contracts::{Namespace, SecureStore, StoreError};

/// Cap on the recents list, matching the retired Kotlin `EmojiRecents.MAX`.
const MAX_RECENTS: usize = 30;

/// Storage key for the model's single blob under [`Namespace::EmojiRecents`].
/// Versioned so a future encoding change can be detected rather than silently
/// mis-parsed.
const BLOB_KEY: &[u8] = b"v1";

/// The user's recently-used emoji, most-recent-first, deduped, capped at
/// [`MAX_RECENTS`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recents {
    list: Vec<String>,
}

impl Recents {
    /// A fresh model with no recorded recents.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record `emoji` as the most recent, moving it to the front (deduping)
    /// if it was already present, then capping at [`MAX_RECENTS`]. Empty
    /// input is ignored — there is nothing meaningful to record.
    pub fn record(&mut self, emoji: &str) {
        if emoji.is_empty() {
            return;
        }
        self.list.retain(|e| e != emoji);
        self.list.insert(0, emoji.to_owned());
        self.list.truncate(MAX_RECENTS);
    }

    /// The recents, most-recent-first (possibly empty).
    #[must_use]
    pub fn list(&self) -> Vec<String> {
        self.list.clone()
    }

    /// Merge a legacy `recents` list (already most-recent-first, as
    /// `EmojiRecents.list()` returned it) in, for migrating the Kotlin
    /// SharedPreferences data.
    ///
    /// Set-semantics / idempotent: an entry already known — whether from a
    /// prior import or from local use since — is left exactly where it is,
    /// so re-running an interrupted migration can never reorder or
    /// duplicate the list, and a migrated entry can never displace something
    /// the user has actually done on this device. A genuinely new entry is
    /// appended *behind* the existing list (in its legacy relative order),
    /// never jumping to the front — the stale snapshot never outranks
    /// current native use. The result is still capped at [`MAX_RECENTS`].
    pub fn import<I: IntoIterator<Item = String>>(&mut self, recents: I) {
        for emoji in recents {
            if emoji.is_empty() || self.list.contains(&emoji) {
                continue;
            }
            self.list.push(emoji);
        }
        self.list.truncate(MAX_RECENTS);
    }

    /// Encrypt-and-store the model through the injected store.
    ///
    /// # Errors
    /// Propagates any [`StoreError`] from the underlying store.
    pub fn persist(&self, store: &impl SecureStore) -> Result<(), StoreError> {
        let blob = self.list.join("\n");
        store.put(Namespace::EmojiRecents, BLOB_KEY, blob.as_bytes())
    }

    /// Load a model previously written by [`persist`](Recents::persist).
    ///
    /// A namespace with no stored blob loads as an empty model (a first
    /// run), so this never fails merely because the user has no recents yet.
    ///
    /// # Errors
    /// Returns the store's [`StoreError`] on a backend/crypto failure, or
    /// [`StoreError::Backend`] if the stored blob is not valid UTF-8.
    pub fn load(store: &impl SecureStore) -> Result<Self, StoreError> {
        let list = match store.get(Namespace::EmojiRecents, BLOB_KEY)? {
            Some(bytes) => {
                let text = String::from_utf8(bytes).map_err(|_| StoreError::Backend)?;
                if text.is_empty() {
                    Vec::new()
                } else {
                    text.split('\n').map(str::to_owned).collect()
                }
            }
            None => Vec::new(),
        };
        Ok(Self { list })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_model_is_empty() {
        assert!(Recents::new().list().is_empty());
    }

    #[test]
    fn the_most_recent_emoji_leads() {
        let mut r = Recents::new();
        r.record("😀");
        r.record("🎹");
        assert_eq!(r.list(), vec!["🎹", "😀"]);
    }

    #[test]
    fn recording_an_existing_emoji_moves_it_to_the_front_without_duplicating() {
        let mut r = Recents::new();
        r.record("😀");
        r.record("🎹");
        r.record("😀");
        assert_eq!(r.list(), vec!["😀", "🎹"]);
    }

    #[test]
    fn the_list_is_capped() {
        let mut r = Recents::new();
        for i in 0..(MAX_RECENTS + 10) {
            r.record(&format!("e{i}"));
        }
        assert_eq!(r.list().len(), MAX_RECENTS);
    }

    #[test]
    fn an_empty_emoji_is_ignored() {
        let mut r = Recents::new();
        r.record("");
        assert!(r.list().is_empty());
    }

    #[test]
    fn import_is_idempotent_and_preserves_order() {
        // The migration from SharedPreferences must be safe to run twice —
        // an interrupted upgrade must not double the list.
        let mut r = Recents::new();
        r.import(vec!["😀".into(), "🎹".into()]);
        r.import(vec!["😀".into(), "🎹".into()]);
        assert_eq!(r.list(), vec!["😀", "🎹"]);
    }

    #[test]
    fn import_does_not_clobber_newer_local_use() {
        let mut r = Recents::new();
        r.record("🎹");
        r.import(vec!["😀".into()]);
        assert_eq!(r.list(), vec!["🎹", "😀"]);
    }

    #[test]
    fn a_repeated_import_item_within_one_call_is_not_duplicated() {
        let mut r = Recents::new();
        r.import(vec!["😀".into(), "😀".into()]);
        assert_eq!(r.list(), vec!["😀"]);
    }

    #[test]
    fn import_caps_at_max_recents() {
        let mut r = Recents::new();
        let legacy: Vec<String> = (0..(MAX_RECENTS + 10)).map(|i| format!("e{i}")).collect();
        r.import(legacy);
        assert_eq!(r.list().len(), MAX_RECENTS);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod persistence_tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap as Map;

    /// `(namespace, key) -> value` backing map for the test store.
    type StoreData = Map<(String, Vec<u8>), Vec<u8>>;

    /// A minimal in-memory `SecureStore` for exercising persist/load without
    /// the real encrypted redb adapter.
    #[derive(Default)]
    struct MemStore {
        data: RefCell<StoreData>,
    }
    impl SecureStore for MemStore {
        fn put(&self, ns: Namespace, key: &[u8], val: &[u8]) -> Result<(), StoreError> {
            self.data
                .borrow_mut()
                .insert((ns.as_str().to_owned(), key.to_vec()), val.to_vec());
            Ok(())
        }
        fn get(&self, ns: Namespace, key: &[u8]) -> Result<Option<Vec<u8>>, StoreError> {
            Ok(self
                .data
                .borrow()
                .get(&(ns.as_str().to_owned(), key.to_vec()))
                .cloned())
        }
    }

    #[test]
    fn recents_survive_persist_then_load() {
        let store = MemStore::default();
        let mut r = Recents::new();
        r.record("😀");
        r.record("🎹");
        r.persist(&store).unwrap();

        let loaded = Recents::load(&store).unwrap();
        assert_eq!(loaded, r);
        assert_eq!(loaded.list(), vec!["🎹", "😀"]);
    }

    #[test]
    fn an_absent_blob_loads_an_empty_model() {
        let store = MemStore::default();
        let loaded = Recents::load(&store).unwrap();
        assert_eq!(loaded, Recents::new());
    }

    #[test]
    fn an_empty_model_round_trips_through_the_store() {
        let store = MemStore::default();
        let r = Recents::new();
        r.persist(&store).unwrap();
        assert_eq!(Recents::load(&store).unwrap(), r);
    }
}
