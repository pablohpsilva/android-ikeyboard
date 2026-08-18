//! Fixtures shared by the integration suites that load the **real** bundled
//! lexicons. Lives in `tests/common/` so both `real_lexicons.rs` (autocorrect
//! and BR-80 data guards) and `strip_acceptance.rs` (the ranking table) build on
//! one definition of "the assets the app actually ships".

#![allow(dead_code)]

use featherkey_core::FeatherKeyCore;

/// The bundled lexicons, relative to this crate's manifest. Resolved from
/// `CARGO_MANIFEST_DIR` rather than the process working directory so the path
/// cannot silently resolve somewhere else depending on how the test is invoked.
const LEX_REL: &str = "../../../apps/android/ime-service/src/main/assets/lexicons";

/// One shipped lexicon as `(tag, words)` in bundled (frequency) order.
///
/// A missing file **fails** rather than skips: a regression test that quietly
/// skips when its fixture disappears is the exact failure mode this suite exists
/// to prevent.
pub fn lexicon(tag: &str) -> (String, Vec<String>) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(LEX_REL)
        .join(format!("{tag}.txt"));
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("bundled lexicon {} is required: {e}", path.display()));
    let words = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    (tag.to_owned(), words)
}

/// The reporting device: five concurrently active languages, `lb` primary.
pub fn device_core() -> FeatherKeyCore {
    FeatherKeyCore::new(
        ["lb", "en", "pt", "de", "fr"]
            .iter()
            .map(|t| lexicon(t))
            .collect(),
    )
    .expect("core")
}
