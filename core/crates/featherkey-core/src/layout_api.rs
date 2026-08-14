//! Layout-page use cases: which key page is live, and what the shell draws.
//!
//! Split out of the composition façade so each capability owns one file
//! (spec §7.1) — thirteen parallel workstreams cannot share `lib.rs`.

use featherkey_diagnostics::DiagnosticCode;
use featherkey_layout_engine::{LatinLayout, Layout, LayoutKind};

use crate::packs::primary_tag;
use crate::{FeatherKeyCore, LayoutKey};

impl FeatherKeyCore {
    /// Swap the active on-screen layout page (alpha/numeric/symbol, or any
    /// custom [`Layout`]). The composition root owns which page is live.
    pub fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
    }

    /// Choose the Latin key arrangement (`None` = "Auto", the per-language
    /// default). Re-derives the live page immediately **only if** it is the alpha
    /// page, so the change shows without a language switch while a numeric/symbol
    /// page in progress is left alone (design §4.2).
    pub fn set_latin_layout(&mut self, layout: Option<LatinLayout>) {
        self.latin_override = layout;
        if self.layout.kind() == LayoutKind::Alpha {
            self.layout = Layout::alpha_for(&primary_tag(&self.packs), self.latin_override);
        }
    }

    /// The dialpad's separator key for the primary active language: the
    /// character the key shows, and the one behind its long-press (BR-74).
    ///
    /// Reads the core's own active languages rather than taking them as an
    /// argument, so the shell cannot disagree with the core about which language
    /// is primary.
    /// The dialpad's four rows for the primary active language (BR-74). Only the
    /// last row varies by locale; see `featherkey_layout_engine::dialpad_rows`.
    #[must_use]
    pub fn dialpad_rows(&self) -> Vec<Vec<featherkey_layout_engine::DialKey>> {
        featherkey_layout_engine::dialpad_rows(&primary_tag(&self.packs))
    }

    #[must_use]
    pub fn decimal_separator(&self) -> (char, char) {
        featherkey_layout_engine::decimal_separator_for(&primary_tag(&self.packs))
    }

    /// Switch back to the alpha letter page for the primary active language.
    pub fn use_alpha_layout(&mut self) {
        self.layout = Layout::alpha_for(&primary_tag(&self.packs), self.latin_override);
        self.record_diagnostic(DiagnosticCode::LayoutSwitched);
    }

    /// Switch to the numeric page.
    pub fn use_numeric_layout(&mut self) {
        self.layout = Layout::numeric();
        self.record_diagnostic(DiagnosticCode::LayoutSwitched);
    }

    /// Switch to the symbols page.
    pub fn use_symbols_layout(&mut self) {
        self.layout = Layout::symbols();
        self.record_diagnostic(DiagnosticCode::LayoutSwitched);
    }

    /// The keys of the active layout, in the layout's logical coordinate space,
    /// for the shell to render (ARCH §9.1). What the shell draws from this is
    /// exactly what [`Self::decode`] resolves against.
    #[must_use]
    pub fn layout_keys(&self) -> Vec<LayoutKey> {
        self.layout
            .keys()
            .iter()
            .map(|k| LayoutKey {
                label: k.id.ch().to_string(),
                x: k.x,
                y: k.y,
                width: k.width,
                height: k.height,
            })
            .collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn core() -> FeatherKeyCore {
        FeatherKeyCore::new(vec![("en".to_owned(), vec!["cat".to_owned()])]).unwrap()
    }

    fn core_for(tags: &[&str]) -> FeatherKeyCore {
        let packs = tags
            .iter()
            .map(|t| ((*t).to_owned(), vec!["cat".to_owned()]))
            .collect();
        FeatherKeyCore::new(packs).unwrap()
    }

    #[test]
    fn decimal_separator_follows_the_primary_language() {
        assert_eq!(core_for(&["pt", "en"]).decimal_separator(), (',', '.'));
        assert_eq!(core_for(&["en", "pt"]).decimal_separator(), ('.', ','));
    }

    #[test]
    fn decimal_separator_resolves_a_regional_tag_by_its_primary_subtag() {
        assert_eq!(core_for(&["pt-BR"]).decimal_separator(), (',', '.'));
    }

    #[test]
    fn decimal_separator_defaults_to_the_period_form() {
        // packs::primary_tag falls back to "en" when no pack names a language.
        assert_eq!(core().decimal_separator(), ('.', ','));
    }

    #[test]
    fn each_layout_switch_records_one_event_when_diagnostics_are_enabled() {
        let mut fk = core();
        fk.set_diagnostics_enabled(true);
        fk.use_numeric_layout();
        fk.use_symbols_layout();
        fk.use_alpha_layout();
        let snap = fk.diagnostics_snapshot();
        assert_eq!(snap.len(), 3);
        assert!(snap
            .iter()
            .all(|e| e.code() == DiagnosticCode::LayoutSwitched));
    }

    #[test]
    fn a_layout_switch_records_nothing_while_diagnostics_are_disabled() {
        let mut fk = core();
        fk.use_numeric_layout();
        assert!(fk.diagnostics_snapshot().is_empty());
    }
}
