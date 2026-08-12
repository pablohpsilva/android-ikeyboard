//! Decode use cases exported across the FFI boundary: touch decode, swipe
//! decode, completions, and candidate ranking.

use crate::ffi::ffi_types::*;
use crate::ffi::KeyboardCore;

#[uniffi::export]
impl KeyboardCore {
    /// Decode a touch at surface-local pixel `(x, y)`.
    pub fn decode(&self, x: f32, y: f32) -> Result<FfiDecode, FfiError> {
        let mut core = self.lock();
        Ok(core.decode(x, y)?.into())
    }

    /// Ranked completions for `prefix` in `preceding` context.
    pub fn suggest(&self, preceding: String, prefix: String) -> Vec<FfiSuggestion> {
        let core = self.lock();
        core.suggest(&preceding, &prefix)
            .items
            .into_iter()
            .map(|s| FfiSuggestion {
                word: s.word,
                score: s.score,
            })
            .collect()
    }

    /// Decode a swipe/glide path into ranked words, best first. `points` are in the
    /// layout's logical frame (like [`decode`](Self::decode)). An empty return means
    /// "not a gesture" (too few points, or no vocabulary word matched). The `score`
    /// on each suggestion is its 0-based rank (0 = best), so the shell renders in
    /// order without re-sorting.
    pub fn decode_gesture(&self, points: Vec<FfiPoint>) -> Vec<FfiSuggestion> {
        let core = self.lock();
        let pts: Vec<featherkey_gesture::Point> = points
            .into_iter()
            .map(|p| featherkey_gesture::Point { x: p.x, y: p.y })
            .collect();
        core.decode_gesture(&pts)
            .into_iter()
            .enumerate()
            .map(|(i, word)| FfiSuggestion {
                word,
                score: i as u32,
            })
            .collect()
    }

    /// The whole suggestion-strip blend, core-owned: predictor completions +
    /// `device` candidates → momentum ranking → dictionary fold-group variant
    /// guarantee. The shell renders the returned words in order.
    pub fn rank_suggestions(
        &self,
        preceding: String,
        prefix: String,
        device: Vec<FfiRankCandidate>,
    ) -> Vec<FfiRanked> {
        let cands = device.into_iter().map(Into::into).collect();
        self.lock()
            .rank_suggestions(&preceding, &prefix, cands)
            .into_iter()
            .map(|r| FfiRanked {
                word: r.word,
                lang: r.lang,
            })
            .collect()
    }

    /// Rank shell-gathered candidates with current language momentum.
    pub fn rank(&self, candidates: Vec<FfiRankCandidate>, k: u32) -> Vec<FfiRanked> {
        let cands = candidates.into_iter().map(Into::into).collect();
        self.lock()
            .rank_candidates(cands, k as usize)
            .into_iter()
            .map(|r| FfiRanked {
                word: r.word,
                lang: r.lang,
            })
            .collect()
    }
}
