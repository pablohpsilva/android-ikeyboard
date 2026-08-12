//! Layout-page use cases: which key page is live, and what the shell draws.
//!
//! Split out of the composition façade so each capability owns one file
//! (spec §7.1) — thirteen parallel workstreams cannot share `lib.rs`.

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

    /// Switch back to the alpha letter page for the primary active language.
    pub fn use_alpha_layout(&mut self) {
        self.layout = Layout::alpha_for(&primary_tag(&self.packs), self.latin_override);
    }

    /// Switch to the numeric page.
    pub fn use_numeric_layout(&mut self) {
        self.layout = Layout::numeric();
    }

    /// Switch to the symbols page.
    pub fn use_symbols_layout(&mut self) {
        self.layout = Layout::symbols();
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
