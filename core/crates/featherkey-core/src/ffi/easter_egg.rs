//! UniFFI surface for the hidden seven-tap reveal (BR-75).
//!
//! A **standalone** exported object rather than a method on [`KeyboardCore`].
//! `KeyboardCore::open` needs a database path, a Keystore-provisioned device key
//! and the full lexicon set; the settings screen has none of those and no reason
//! to acquire them. Hanging this off `KeyboardCore` would make a settings screen
//! open an encrypted store in order to count to seven.
//!
//! The count deliberately does not cross the boundary — only the revealed
//! message does. That keeps every unsigned integer inside the domain crate,
//! where `check_ffi_portable_types` does not look and Kotlin never sees a
//! `UInt` (see the same rule in `ffi/ffi_types.rs`).

use std::sync::{Arc, Mutex};

use featherkey_easter_egg::TapLatch;

/// The shell's handle on the reveal. Hold one per settings screen and call
/// [`EasterEgg::tap`] on each tap of the Voice typing card; show a dialog with
/// whatever it returns.
///
/// State is per-object, never global: two screens counting into one another
/// would fire the reveal early and unpredictably.
#[derive(Debug, uniffi::Object)]
pub struct EasterEgg {
    inner: Mutex<TapLatch>,
}

#[uniffi::export]
impl EasterEgg {
    /// A handle with nothing counted yet.
    #[uniffi::constructor]
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(TapLatch::new()),
        })
    }

    /// Count one tap. The message on every seventh, `None` otherwise.
    ///
    /// Lock poisoning is recovered rather than propagated, exactly as
    /// [`KeyboardCore::lock`] does: the latch is panic-free by construction, so
    /// a poisoned lock cannot mean corrupt state here — and an easter egg must
    /// never be the reason a settings screen dies.
    pub fn tap(&self) -> Option<String> {
        let mut latch = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        latch.tap().map(str::to_owned)
    }
}
