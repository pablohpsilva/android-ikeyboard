//! Learn user vocabulary/habits behind the `SecureStore` port; user dictionary
//! and whitelist (the sole writer of the lexical learned-data domain, ADR-14).
//!
//! This crate owns **one** thing: what words *this user* uses. It keeps an
//! in-memory user dictionary (`word -> frequency count`) plus a whitelist of
//! words the user has explicitly marked as correct, and it is the *only*
//! component that writes the lexical user-dictionary namespace
//! ([`Namespace::UserDict`]), where it persists the whole model as one atomic
//! blob. Persistence, encryption and I/O are **not** done
//! here — they belong to `secure-store`, reached only through the
//! [`SecureStore`] port (SEDD §5.4, ADR-12 Dependency Rule). This crate depends
//! on the *trait*, never the adapter, so the composition root injects the
//! concrete store.
//!
//! Closes (this crate's part of the MVP substrate) BR-7 (learn the user's
//! vocabulary) and BR-13 (on-device only): there is no network, no clock and no
//! global state — every byte of learned data is local and flows through the
//! injected store, so "on-device only" holds *structurally*.
//!
//! Note: sensitive-field gating (never learn from password/OTP fields, BR-26)
//! happens **upstream** at the composition root via the `SensitiveContextSource`
//! port (`sensitive-context`), which suppresses `observe` calls before they
//! reach this crate. This model performs no gating of its own — if it is told to
//! observe a word, it learns it.

use std::collections::{BTreeMap, BTreeSet};

use featherkey_contracts::{Namespace, SecureStore, StoreError};
use featherkey_word_standing::WordEvidence;

mod codec;

/// Storage key for the model's single blob under [`Namespace::UserDict`].
/// Versioned so a future encoding change can be detected rather than silently
/// mis-parsed.
const BLOB_KEY: &[u8] = b"v1";

/// Storage key for the personal proper-noun blob (BR-69), a *separate* value
/// under [`Namespace::UserDict`]. Kept apart from [`BLOB_KEY`] because the
/// proper-noun encoding (folded → canonical) would be ambiguous inside the
/// frequency/whitelist blob. An install without this key loads an empty set.
const PROPER_KEY: &[u8] = b"proper_v1";

/// Upper bound on learned personal proper nouns (BR-69). Once full, new keys are
/// ignored (existing keys still update), so the encrypted blob stays bounded.
const PROPER_NOUN_CAP: usize = 2000;

/// Storage key for the dispute blob (BR-77) — a *third* value under
/// [`Namespace::UserDict`], kept apart from [`BLOB_KEY`] for the same reason as
/// [`PROPER_KEY`]: that blob classifies a line purely by the presence of a tab,
/// so a third record kind cannot join it unambiguously. An install without this
/// key loads an empty map (a pre-BR-77 install).
const DISPUTE_KEY: &[u8] = b"disputes_v1";

/// Upper bound on disputed words (BR-77). Once full, a *new* word is ignored and
/// existing entries still update — the same policy as [`PROPER_NOUN_CAP`], so
/// the encrypted blob stays bounded. This map is sparse by construction (a user
/// cannot revert more corrections than they make), so the cap is a backstop
/// rather than a routine limit.
const DISPUTE_CAP: usize = 2000;

/// A word is storable only if it is non-empty and free of the codec's line/field
/// separators (`\n`, `\t`). A word containing one would corrupt the encoded blob
/// (making the model unloadable) or silently split into two words on load. Typed
/// tokens never contain these; this guards the import path (BR-57) and misuse.
fn is_storable(word: &str) -> bool {
    !word.is_empty() && !word.contains(['\n', '\t'])
}

/// A per-user lexical model: a frequency-counted user dictionary plus a
/// whitelist of explicitly-accepted words.
///
/// * [`observe`](Personalization::observe) folds a typed word into the learned
///   counts.
/// * [`whitelist`](Personalization::whitelist) marks a word as always-correct
///   even if it has never been typed.
/// * [`is_known`](Personalization::is_known) answers whether a word should be
///   treated as valid vocabulary (learned *or* whitelisted).
///
/// The frequency map and whitelist are persisted **together**, as one atomic
/// blob under [`Namespace::UserDict`] (the user's dictionary) through the
/// injected [`SecureStore`], so a persist can never leave those two halves out
/// of step with each other — that pairing is what the atomicity is for.
///
/// The proper nouns (BR-69) and the dispute counters (BR-77) each ride in their
/// own blob under the same namespace. They are independent of the frequency
/// model and of each other, so nothing is lost by writing them separately, and
/// each is free to use an encoding the shared blob could not represent
/// unambiguously.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Personalization {
    /// Learned words and how often each has been observed. Counts are `>= 1`;
    /// a word is removed from consideration only by never being observed.
    frequencies: BTreeMap<String, u32>,
    /// Words the user has explicitly accepted, independent of frequency.
    whitelist: BTreeSet<String>,
    /// Personal proper nouns (BR-69): folded key → canonical-cased spelling,
    /// learned from words the user habitually capitalizes mid-sentence. Bounded
    /// by [`PROPER_NOUN_CAP`]; persisted under [`PROPER_KEY`].
    proper_nouns: BTreeMap<String, String>,
    /// Per-word dispute history (BR-77): how often the user defended a word and
    /// how often they replaced it themselves. **Sparse** — an entry exists only
    /// once a word has been disputed — so this grows with disagreements, not
    /// with vocabulary. Bounded by [`DISPUTE_CAP`]; persisted under
    /// [`DISPUTE_KEY`], never in the frequency blob (design §4.2.1).
    disputes: BTreeMap<String, codec::Dispute>,
}

impl Personalization {
    /// A fresh model that knows no words.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one observation of `word`, incrementing its learned frequency.
    ///
    /// Empty input is ignored: an empty string is not a word, and admitting it
    /// would make the persisted encoding ambiguous with "no words". The count
    /// saturates at [`u32::MAX`] so an unbounded typing stream can never
    /// overflow or panic (SEDD §5.5 r3).
    pub fn observe(&mut self, word: &str) {
        if !is_storable(word) {
            return;
        }
        let count = self.frequencies.entry(word.to_owned()).or_insert(0);
        *count = count.saturating_add(1);
    }

    /// How many times `word` has been observed. `0` if never seen (a
    /// whitelisted-but-untyped word still reports `0`).
    #[must_use]
    pub fn frequency(&self, word: &str) -> u32 {
        self.frequencies.get(word).copied().unwrap_or(0)
    }

    /// The whole learned frequency map, read-only, for consumers that must
    /// *enumerate* it rather than probe a single word: the predictor's ranking
    /// snapshot and the shell's swipe-bias export. Ordered (`BTreeMap`), so any
    /// derived iteration is deterministic.
    #[must_use]
    pub fn frequencies(&self) -> &BTreeMap<String, u32> {
        &self.frequencies
    }

    /// Bulk-set learned frequencies from a prior export (migrating the legacy
    /// Kotlin `usage.tsv`). **Set-semantics**: each count *replaces* any existing
    /// value rather than adding to it, so re-running the same import is idempotent
    /// — the crash-safety guarantee the one-time migration relies on. Unstorable
    /// words (control chars) and non-positive counts are skipped, preserving the
    /// frequency-map invariant (counts are `>= 1`).
    pub fn import<I: IntoIterator<Item = (String, u32)>>(&mut self, frequencies: I) {
        for (word, count) in frequencies {
            if count > 0 && is_storable(&word) {
                self.frequencies.insert(word, count);
            }
        }
    }

    /// `true` if `word` is part of the user's vocabulary — either it has been
    /// observed at least once, or it is on the whitelist.
    #[must_use]
    pub fn is_known(&self, word: &str) -> bool {
        self.frequencies.contains_key(word) || self.whitelist.contains(word)
    }

    /// Mark `word` as always-correct, independent of how often it is typed.
    ///
    /// Empty input is ignored for the same encoding-unambiguity reason as
    /// [`observe`](Personalization::observe).
    pub fn whitelist(&mut self, word: &str) {
        if !is_storable(word) {
            return;
        }
        self.whitelist.insert(word.to_owned());
    }

    /// Record a personal proper noun as `folded` key → `canonical` spelling
    /// (BR-69). Bounded: once at [`PROPER_NOUN_CAP`], a *new* key is ignored (an
    /// existing key still updates its canonical form). Either string carrying the
    /// codec's separators is rejected, exactly like [`observe`](Self::observe).
    pub fn observe_proper_noun(&mut self, folded: &str, canonical: &str) {
        if !is_storable(folded) || !is_storable(canonical) {
            return;
        }
        if !self.proper_nouns.contains_key(folded) && self.proper_nouns.len() >= PROPER_NOUN_CAP {
            return;
        }
        self.proper_nouns
            .insert(folded.to_owned(), canonical.to_owned());
    }

    /// The learned personal proper-noun set (folded → canonical), read-only.
    /// Ordered (`BTreeMap`) so any derived iteration is deterministic.
    #[must_use]
    pub fn proper_nouns(&self) -> &BTreeMap<String, String> {
        &self.proper_nouns
    }

    /// `true` if `word` was added to the dictionary by a deliberate user action,
    /// as opposed to merely having been typed (BR-77). The distinction matters
    /// because an explicit addition is unconditional evidence of intent, while
    /// an observation is not.
    #[must_use]
    pub fn is_whitelisted(&self, word: &str) -> bool {
        self.whitelist.contains(word)
    }

    /// How many times the user has actively defended `word` — reverted an
    /// autocorrect of it, or chosen it over a higher-ranked suggestion. `0` if
    /// it has never been disputed.
    #[must_use]
    pub fn kept(&self, word: &str) -> u32 {
        self.disputes.get(word).map_or(0, |d| d.kept)
    }

    /// How many times the user has themselves replaced `word` after typing it.
    /// `0` if it has never been disputed.
    #[must_use]
    pub fn rejected(&self, word: &str) -> u32 {
        self.disputes.get(word).map_or(0, |d| d.rejected)
    }

    /// Every word this model holds *any* opinion about — typed, disputed, or
    /// explicitly added. Deduplicated and ordered (`BTreeSet`), so a derived
    /// iteration is deterministic.
    ///
    /// The three sources must be unioned rather than read from `frequencies`
    /// alone: `kept`/`rejected` live in their own blob (BR-77), so a word can
    /// carry a dispute with no frequency, and a whitelisted word may never have
    /// been typed. Enumerating only the frequency map would silently miss both.
    #[must_use]
    pub fn opinionated_words(&self) -> BTreeSet<&str> {
        self.frequencies
            .keys()
            .chain(self.disputes.keys())
            .chain(self.whitelist.iter())
            .map(String::as_str)
            .collect()
    }

    /// Everything the user's own behaviour says about `word`, gathered into the
    /// shape the standing policy consumes.
    ///
    /// The join lives here, beside the four counters it reads, so it has one
    /// definition: both the autocorrect veto (BR-12/BR-77) and the swipe bias
    /// (BR-78) need it, and a second copy would be two places to update when
    /// the evidence gains a term. Only the *gathering* is here — the policy
    /// over it (`standing`, `EARN`, the tiers) stays in
    /// `featherkey-word-standing`, so tuning still never touches the crate that
    /// owns the encrypted blob.
    #[must_use]
    pub fn evidence(&self, word: &str) -> WordEvidence {
        WordEvidence {
            typed: self.frequency(word),
            kept: self.kept(word),
            rejected: self.rejected(word),
            whitelisted: self.is_whitelisted(word),
        }
    }

    /// Record that the user defended `word` — reverted an autocorrect of it, or
    /// chose it over a higher-ranked suggestion. One defence is enough to earn
    /// the veto; see `featherkey-word-standing`.
    pub fn note_kept(&mut self, word: &str) {
        self.bump_dispute(word, |d| d.kept = d.kept.saturating_add(1));
    }

    /// Record that the user replaced `word` with something else after typing it.
    pub fn note_rejected(&mut self, word: &str) {
        self.bump_dispute(word, |d| d.rejected = d.rejected.saturating_add(1));
    }

    /// The one place the dispute map's storability and cap rules live, so the
    /// two writers above cannot drift apart.
    fn bump_dispute(&mut self, word: &str, f: impl FnOnce(&mut codec::Dispute)) {
        if !is_storable(word) {
            return;
        }
        if !self.disputes.contains_key(word) && self.disputes.len() >= DISPUTE_CAP {
            return;
        }
        f(self.disputes.entry(word.to_owned()).or_default());
    }

    /// Encrypt-and-store the whole model through the injected store.
    ///
    /// The entire model — frequency dictionary *and* whitelist — is serialized
    /// into one blob and written with a **single** [`put`](SecureStore::put)
    /// under [`Namespace::UserDict`], the user's dictionary. Persisting as one
    /// atomic write means a failure can never leave the store holding a new
    /// dictionary beside a stale whitelist (or vice versa); either the whole new
    /// model lands or none of it does. This crate is the sole writer of that
    /// namespace (ADR-14).
    ///
    /// # Errors
    /// Propagates any [`StoreError`] from the underlying store; this crate adds
    /// no error of its own on the write path.
    pub fn persist(&self, store: &impl SecureStore) -> Result<(), StoreError> {
        let blob = codec::encode_model(&self.frequencies, &self.whitelist);
        store.put(Namespace::UserDict, BLOB_KEY, &blob)?;
        // Proper nouns ride in their own blob (BR-69) — see `PROPER_KEY`.
        let proper = codec::encode_proper(&self.proper_nouns);
        store.put(Namespace::UserDict, PROPER_KEY, &proper)?;
        // Dispute counters likewise (BR-77) — see `DISPUTE_KEY`.
        let disputes = codec::encode_disputes(&self.disputes);
        store.put(Namespace::UserDict, DISPUTE_KEY, &disputes)
    }

    /// Load a model previously written by [`persist`](Personalization::persist).
    ///
    /// Reads the single blob under [`Namespace::UserDict`]. A namespace with no
    /// stored blob loads as an empty model (a first run), so this never fails
    /// merely because the user has not typed yet.
    ///
    /// # Errors
    /// Returns the store's [`StoreError`] on a backend/crypto failure, or
    /// [`StoreError::Backend`] if the stored blob is corrupt (not valid UTF-8 or
    /// not in the expected encoding) — corruption is a backend fault, not a
    /// value the caller can act on.
    pub fn load(store: &impl SecureStore) -> Result<Self, StoreError> {
        let (frequencies, whitelist) = match store.get(Namespace::UserDict, BLOB_KEY)? {
            Some(bytes) => codec::decode_model(&bytes)?,
            None => (BTreeMap::new(), BTreeSet::new()),
        };
        // A missing proper-noun blob is a clean pre-BR-69 install: empty set.
        let proper_nouns = match store.get(Namespace::UserDict, PROPER_KEY)? {
            Some(bytes) => codec::decode_proper(&bytes)?,
            None => BTreeMap::new(),
        };
        // A missing dispute blob is a clean pre-BR-77 install: no disputes.
        let disputes = match store.get(Namespace::UserDict, DISPUTE_KEY)? {
            Some(bytes) => codec::decode_disputes(&bytes)?,
            None => BTreeMap::new(),
        };
        Ok(Self {
            frequencies,
            whitelist,
            proper_nouns,
            disputes,
        })
    }

    /// Seed a word's dispute counters directly. Test-only: the saturation test
    /// must reach [`u32::MAX`] without a billion calls.
    #[cfg(test)]
    fn set_dispute_for_test(&mut self, word: &str, kept: u32, rejected: u32) {
        self.disputes
            .insert(word.to_owned(), codec::Dispute { kept, rejected });
    }

    /// How many words carry a dispute record. Test-only: the cap test needs to
    /// see the bound hold without exposing the map.
    #[cfg(test)]
    fn dispute_len_for_test(&self) -> usize {
        self.disputes.len()
    }
}

#[cfg(test)]
mod tests;
