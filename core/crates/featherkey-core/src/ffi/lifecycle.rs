//! Session lifecycle: opening a `KeyboardCore` over an encrypted store, and
//! persisting learned state back to it.

use crate::ffi::ffi_types::*;
use crate::ffi::KeyboardCore;

use std::sync::Mutex;

use featherkey_secure_store::RedbSecureStore;

use crate::packs::LangInput;
use crate::FeatherKeyCore;

#[uniffi::export]
impl KeyboardCore {
    /// Open the core over `languages`, backed by an encrypted store at
    /// `db_path`, keyed by the 32-byte `device_key` the shell provisioned from
    /// the Android Keystore (BR-62). Learned vocabulary from a previous session
    /// is reloaded immediately.
    #[uniffi::constructor]
    pub fn open(
        db_path: String,
        device_key: Vec<u8>,
        languages: Vec<LanguagePack>,
    ) -> Result<std::sync::Arc<Self>, FfiError> {
        let key: [u8; 32] = device_key.try_into().map_err(|_| FfiError::BadKeyLength)?;
        let store = RedbSecureStore::open(&db_path, key).map_err(|_| FfiError::StoreOpen)?;
        let langs = languages
            .into_iter()
            .map(|p| LangInput {
                tag: p.tag,
                words: p.words,
                proper: p.proper,
            })
            .collect();
        let mut core = FeatherKeyCore::new_with_proper(langs)?;
        // Best-effort reload; an absent blob is a clean first run (returns Ok).
        core.restore(&store)?;
        core.record_diagnostic(featherkey_diagnostics::DiagnosticCode::Startup);
        Ok(std::sync::Arc::new(Self {
            inner: Mutex::new(core),
            store,
        }))
    }

    /// Encrypt and persist learned vocabulary. Call from a background thread on
    /// a debounce; it is off the input path.
    pub fn persist(&self) -> Result<(), FfiError> {
        let mut core = self.lock();
        core.persist(&self.store)?;
        Ok(())
    }
}
