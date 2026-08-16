//! Learning use cases exported across the FFI boundary: vocabulary/next-word
//! learning, tap/strip/proper-noun observation, and legacy-data import — all
//! gated by field sensitivity (E-2 / BR-26) where the shell hands one in.

use crate::ffi::ffi_types::*;
use crate::ffi::{FieldSource, KeyboardCore, SensitiveField};

#[uniffi::export]
impl KeyboardCore {
    /// Learn `word` typed after `preceding` — updating both the learned
    /// vocabulary and the next-word model — unless `field` is sensitive
    /// (E-2 / BR-26), in which case both are left untouched.
    pub fn learn_word(
        &self,
        preceding: String,
        word: String,
        field: std::sync::Arc<dyn SensitiveField>,
    ) {
        let mut core = self.lock();
        core.learn_word(&preceding, &word, &FieldSource(field.as_ref()));
    }

    /// Record `word` as a personal proper noun if it is a habitual mid-sentence
    /// capital (BR-69), gated by consent + field sensitivity (BR-22/BR-26).
    pub fn observe_proper_noun(
        &self,
        word: String,
        is_sentence_start: bool,
        field: std::sync::Arc<dyn SensitiveField>,
    ) {
        let mut core = self.lock();
        core.observe_proper_noun(&word, is_sentence_start, &FieldSource(field.as_ref()));
    }

    /// Every learned word paired with its observed frequency (for swipe ranking).
    pub fn learned_frequencies(&self) -> Vec<FfiWordFreq> {
        self.lock()
            .learned_frequencies()
            .into_iter()
            .map(|(word, freq)| FfiWordFreq {
                word,
                freq: i32::try_from(freq).unwrap_or(i32::MAX),
            })
            .collect()
    }

    /// The swipe decoder's bias: every word the user has an opinion about, with
    /// the discount it has earned (BR-78). An override map — a word absent here
    /// must fall through to the shell's bundled-frequency curve.
    pub fn swipe_bias(&self) -> Vec<FfiSwipeBias> {
        self.lock()
            .swipe_bias()
            .into_iter()
            .map(|(word, discount)| FfiSwipeBias { word, discount })
            .collect()
    }

    /// The user replaced `rejected` — a word committed from a gesture — with
    /// `picked` (BR-78). Records against the displaced word and promotes the
    /// chosen one. Unless `field` is sensitive, in which case nothing is kept.
    ///
    /// Call this **or** `observe_strip_pick` for a pick, never both: the
    /// promotion is shared, so calling both counts one user action twice.
    pub fn observe_swipe_replaced(
        &self,
        rejected: String,
        picked: String,
        field: std::sync::Arc<dyn SensitiveField>,
    ) {
        let mut core = self.lock();
        core.observe_swipe_replaced(&rejected, &picked, &FieldSource(field.as_ref()));
    }

    /// Every observed key's learned tap-offset bias (for gesture re-centring).
    pub fn tap_offsets(&self) -> Vec<FfiTapOffset> {
        self.lock()
            .tap_offsets()
            .into_iter()
            .map(|(key, dx, dy)| FfiTapOffset { key, dx, dy })
            .collect()
    }

    /// Record a strip pick (`prefix -> picked`) — unless `field` is sensitive.
    pub fn observe_strip_pick(
        &self,
        prefix: String,
        picked: String,
        field: std::sync::Arc<dyn SensitiveField>,
    ) {
        self.lock()
            .observe_strip_pick(&prefix, &picked, &FieldSource(field.as_ref()));
    }

    /// Record a delete-and-retype demotion for `word` — unless `field` is sensitive.
    pub fn observe_delete_retype(&self, word: String, field: std::sync::Arc<dyn SensitiveField>) {
        self.lock()
            .observe_delete_retype(&word, &FieldSource(field.as_ref()));
    }

    /// Migrate legacy `(prev, next, count)` bigram transitions into the encrypted
    /// next-word model (set-semantics; idempotent). A deliberate one-time import.
    ///
    /// A negative `count` from a malformed legacy row clamps to 0 rather than
    /// erroring — the core-side model stays `u32` since it never crosses the
    /// FFI (spec §0.1 is a boundary rule, not a whole-program one).
    pub fn import_context(&self, transitions: Vec<FfiTransition>) {
        self.lock().import_context(
            transitions
                .into_iter()
                .map(|t| (t.prev, t.next, u32::try_from(t.count).unwrap_or(0))),
        );
    }

    /// Migrate legacy `(word, count)` learned frequencies into the encrypted
    /// personalization model (set-semantics; idempotent). A deliberate one-time
    /// import, paired with [`import_context`](Self::import_context).
    ///
    /// A negative `freq` clamps to 0 for the same reason as `import_context`.
    pub fn import_frequencies(&self, frequencies: Vec<FfiWordFreq>) {
        self.lock().import_frequencies(
            frequencies
                .into_iter()
                .map(|f| (f.word, u32::try_from(f.freq).unwrap_or(0))),
        );
    }

    /// Fold a tap offset for `key` — unless `field` is sensitive (E-2 / BR-26).
    pub fn observe_tap(
        &self,
        key: String,
        dx: f32,
        dy: f32,
        field: std::sync::Arc<dyn SensitiveField>,
    ) -> Result<(), FfiError> {
        let ch = key.chars().next().ok_or(FfiError::TouchModel)?;
        let mut core = self.lock();
        core.observe_tap(ch, dx, dy, &FieldSource(field.as_ref()))?;
        Ok(())
    }

    /// Add `word` to the user dictionary (deliberate action; not gated).
    pub fn add_to_dictionary(&self, word: String) {
        self.lock().add_to_dictionary(&word);
    }

    /// Train the neural autocorrect gate on the real-world `outcome` of the
    /// last gated correction — unless `field` is sensitive (E-2 / BR-26), in
    /// which case the gate is left untouched. A no-op if no correction has
    /// been decided yet (core-side, mirrored from `observe_strip_pick`).
    pub fn observe_autocorrect_outcome(
        &self,
        outcome: FfiAutocorrectOutcome,
        field: std::sync::Arc<dyn SensitiveField>,
    ) {
        self.lock()
            .observe_autocorrect_outcome(outcome.into(), &FieldSource(field.as_ref()));
    }

    /// Fold a committed word's recogniser languages into momentum. The shell must
    /// only call this when consent is on and the field is not sensitive.
    pub fn observe_language(&self, recognizers: Vec<String>) {
        self.lock().observe_language(recognizers);
    }
}
