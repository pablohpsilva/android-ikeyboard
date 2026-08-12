//! Decode use cases: turning a raw touch into ranked key candidates, and
//! completing the in-progress word.
//!
//! Split out of the composition façade so each capability owns one file
//! (spec §7.1) — thirteen parallel workstreams cannot share `lib.rs`.

use featherkey_contracts::{Predictor, Suggestions, TypingContext};
use featherkey_diagnostics::DiagnosticCode;
use featherkey_input_decoder::InputDecoder;
use featherkey_kernel::TouchPoint;
use featherkey_prediction::StatisticalPredictor;
use featherkey_tap_sequence::TapDistribution;

use crate::{DecodeResult, FeatherKeyCore, FeatherKeyError, KeyCandidate};

impl FeatherKeyCore {
    /// Decode a touch at surface-local pixel `(x, y)` into ranked candidates
    /// (ARCH §9.1 `DecodeKeystroke`). Biased by the per-user tap model.
    ///
    /// # Errors
    /// [`FeatherKeyError::EmptyLayout`] if the active layout has no keys.
    pub fn decode(&mut self, x: f32, y: f32) -> Result<DecodeResult, FeatherKeyError> {
        let (nx, ny) = self.layout.normalize(x, y);
        let (wdx, wdy) = self.tap_warp.warp(nx, ny);
        let touch = TouchPoint::new(x + wdx, y + wdy);
        let candidates = match self.decoder.decode(touch, &self.layout, &self.touch_model) {
            Ok(c) => c,
            Err(e) => {
                self.record_diagnostic(DiagnosticCode::DecodeError);
                return Err(e.into());
            }
        };
        // Keep the tap as a distribution, not just its winner: that is what lets
        // a slip on this key be reconsidered once the rest of the word arrives
        // (BR-5/BR-6). Bounded and preallocated, so the hot path never grows the
        // buffer (BR-46).
        self.taps.push(TapDistribution::from_ranked(
            candidates
                .ranked()
                .iter()
                .map(|(id, conf)| (id.ch(), conf.value())),
        ));
        let ranked = candidates
            .ranked()
            .iter()
            .map(|(id, conf)| KeyCandidate {
                key: id.ch().to_string(),
                confidence: conf.value(),
            })
            .collect();
        Ok(DecodeResult {
            best: candidates.best().map(|id| id.ch().to_string()),
            candidates: ranked,
        })
    }

    /// Ranked completions for the in-progress `prefix` in its `preceding` context
    /// (ARCH §9.1 `Suggest`). Read-only — never mutates learned state.
    #[must_use]
    pub fn suggest(&self, preceding: &str, prefix: &str) -> Suggestions {
        let predictor = StatisticalPredictor::new(self.lexicon_clones());
        predictor.suggest(&TypingContext {
            preceding: preceding.to_owned(),
            prefix: prefix.to_owned(),
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::Layout;

    fn core() -> FeatherKeyCore {
        FeatherKeyCore::new(vec![("en".to_owned(), vec!["cat".to_owned()])]).unwrap()
    }

    #[test]
    fn a_decode_error_is_recorded_when_diagnostics_are_enabled() {
        let mut fk = core();
        fk.set_layout(Layout::new(Vec::new()));
        fk.set_diagnostics_enabled(true);
        assert_eq!(fk.decode(10.0, 10.0), Err(FeatherKeyError::EmptyLayout));
        let snap = fk.diagnostics_snapshot();
        assert_eq!(snap.len(), 1);
        assert_eq!(snap[0].code(), DiagnosticCode::DecodeError);
    }

    #[test]
    fn a_decode_error_records_nothing_while_diagnostics_are_disabled() {
        let mut fk = core();
        fk.set_layout(Layout::new(Vec::new()));
        assert_eq!(fk.decode(10.0, 10.0), Err(FeatherKeyError::EmptyLayout));
        assert!(fk.diagnostics_snapshot().is_empty());
    }

    #[test]
    fn a_successful_decode_records_nothing() {
        let mut fk = core();
        fk.set_diagnostics_enabled(true);
        fk.decode(50.0, 60.0).unwrap();
        assert!(fk.diagnostics_snapshot().is_empty());
    }
}
