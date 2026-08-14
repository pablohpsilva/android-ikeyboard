//! Layout-page and active-language use cases exported across the FFI
//! boundary. `layout_keys` is grouped here rather than with decode: the file
//! that owns the layout page should own the method that reports it.

use crate::ffi::ffi_types::*;
use crate::ffi::KeyboardCore;

use crate::packs::LangInput;

#[uniffi::export]
impl KeyboardCore {
    /// The keys of the active layout, in logical coordinates, for the shell to
    /// render. Fetch again after any page switch below.
    pub fn layout_keys(&self) -> Vec<FfiKey> {
        self.lock()
            .layout_keys()
            .into_iter()
            .map(FfiKey::from)
            .collect()
    }

    /// The dialpad's separator key for the active primary language (BR-74).
    pub fn decimal_separator(&self) -> FfiSeparatorKey {
        let (label, alternate) = self.lock().decimal_separator();
        FfiSeparatorKey {
            label: label.to_string(),
            alternate: alternate.to_string(),
        }
    }

    /// Switch to the QWERTY letter page (the default).
    pub fn use_alpha_layout(&self) {
        self.lock().use_alpha_layout();
    }

    /// Switch to the numeric page.
    pub fn use_numeric_layout(&self) {
        self.lock().use_numeric_layout();
    }

    /// Switch to the symbols page.
    pub fn use_symbols_layout(&self) {
        self.lock().use_symbols_layout();
    }

    /// Choose the Latin key arrangement (`Auto` = per-language default). Latin-only:
    /// a Cyrillic/Greek primary keeps its native block.
    pub fn set_latin_layout(&self, layout: FfiLatinLayout) {
        self.lock().set_latin_layout(map_latin(layout));
    }

    /// Active language tags in preference order.
    pub fn active_languages(&self) -> Vec<String> {
        self.lock().active_languages()
    }

    /// Replace the active language set atomically.
    pub fn set_active_languages(&self, languages: Vec<LanguagePack>) -> Result<(), FfiError> {
        let langs = languages
            .into_iter()
            .map(|p| LangInput {
                tag: p.tag,
                words: p.words,
                proper: p.proper,
            })
            .collect();
        self.lock().set_active_languages_with_proper(langs)?;
        Ok(())
    }
}

#[uniffi::export]
impl KeyboardCore {
    /// The dialpad's rows for the primary active language (BR-74), row-major.
    ///
    /// Nested rather than flattened: the last row has two keys, not three, so a
    /// flat list would only reassemble correctly by relying on the grid being
    /// three columns wide — an invariant the wire format has no business
    /// carrying. The shell adds backspace as the last row's third cell.
    pub fn dialpad_keys(&self) -> Vec<Vec<FfiDialKey>> {
        self.lock()
            .dialpad_rows()
            .into_iter()
            .map(|row| row.into_iter().map(Into::into).collect())
            .collect()
    }
}
