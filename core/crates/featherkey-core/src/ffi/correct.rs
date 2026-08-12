//! Correction use cases exported across the FFI boundary: autocorrect and
//! proper-noun casing.

use crate::ffi::ffi_types::*;
use crate::ffi::KeyboardCore;

#[uniffi::export]
impl KeyboardCore {
    /// Uncalled alias of [`choose_correction`](Self::choose_correction), kept
    /// only because the committed UniFFI bindings cannot be regenerated offline
    /// (ADR-21). Signature frozen — argument names included.
    pub fn correct(
        &self,
        text: String,
        preceding: String,
        prefix: String,
    ) -> Result<FfiCorrection, FfiError> {
        let _ = (&preceding, &prefix); // unused; names frozen for the bindings
        let mut core = self.lock();
        let c = core.choose_correction(&text, &[], Vec::new())?;
        Ok(FfiCorrection {
            primary: c.primary,
            alternatives: c.alternatives,
            applied: c.applied,
            withheld: c.withheld,
        })
    }

    /// Multilingual momentum-aware correction (never clobbers a known word).
    pub fn choose_correction(
        &self,
        text: String,
        device_known: Vec<String>,
        device_cands: Vec<FfiRankCandidate>,
    ) -> Result<FfiCorrection, FfiError> {
        let cands = device_cands.into_iter().map(Into::into).collect();
        let c = self.lock().choose_correction(&text, &device_known, cands)?;
        Ok(FfiCorrection {
            primary: c.primary,
            alternatives: c.alternatives,
            applied: c.applied,
            withheld: c.withheld,
        })
    }

    /// The canonical proper-noun spelling to apply for `word` at a word boundary,
    /// or `None` to leave it as typed (BR-69). `is_sentence_start` hands the
    /// position to auto-capitalization.
    pub fn proper_case(&self, word: String, is_sentence_start: bool) -> Option<String> {
        self.lock().proper_case(&word, is_sentence_start)
    }
}
