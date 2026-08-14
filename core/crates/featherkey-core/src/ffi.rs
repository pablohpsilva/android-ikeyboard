//! UniFFI export layer for `featherkey-core` — the Wave 5 activation of ADR-18.
//!
//! ⚠️ AUTHORED, NOT COMPILED. This file was written without an Android
//! NDK/UniFFI toolchain in reach. Treat every macro path and generated-binding
//! name as *intended* until `cargo build --features uniffi` and
//! `cargo run --bin uniffi-bindgen generate` succeed on your machine. See
//! `android/BUILD_AND_RUN.md` §3 for the exact steps and the small edits this
//! overlay requires in `crates/featherkey-core/{Cargo.toml,src/lib.rs}`.
//!
//! Design: a single UniFFI **object** `KeyboardCore` wraps the (non-Sync) core
//! behind a `Mutex`, and owns the `RedbSecureStore` adapter opened from the key
//! the shell provisions via the Android Keystore (BR-62). The Kotlin side never
//! sees the raw key beyond handing us its bytes; the key lives in Rust in a
//! zeroizing buffer inside `secure-store`.

use std::sync::Mutex;

use featherkey_secure_store::RedbSecureStore;

use crate::FeatherKeyCore;

mod correct;
mod correction_events;
mod decode;
mod diagnostics;
mod easter_egg;
mod editing;
mod emoji;
mod ffi_types;
mod keymap;
mod layout;
mod learn;
mod lifecycle;
mod shift;
mod typing;

// Only `tests` (`use super::*;`) still needs these names in this file's own
// scope — the exported methods that used them directly now live in the area
// modules, each importing `ffi_types` by its own path.
#[allow(unused_imports)]
use ffi_types::*;

// ---- Foreign trait: the current field's sensitivity (BR-26 gate input) -----

/// Implemented in Kotlin from `EditorInfo`; Rust consults it to decide whether a
/// field is sensitive. Marshalled as a UniFFI foreign (callback) trait.
#[uniffi::export(with_foreign)]
pub trait SensitiveField: Send + Sync {
    fn is_sensitive(&self) -> bool;
}

/// Adapt the foreign trait object to the core's `SensitiveContextSource` port.
struct FieldSource<'a>(&'a dyn SensitiveField);
impl featherkey_contracts::SensitiveContextSource for FieldSource<'_> {
    fn is_sensitive(&self) -> bool {
        self.0.is_sensitive()
    }
}

// ---- The exported object ---------------------------------------------------

/// The one handle the shell holds for the whole Rust core. Thread-safe: the
/// non-`Sync` core sits behind a `Mutex`; the input path is single-threaded on
/// the IME side, so contention is nil in practice.
#[derive(uniffi::Object)]
pub struct KeyboardCore {
    inner: Mutex<FeatherKeyCore>,
    store: RedbSecureStore,
}

impl KeyboardCore {
    /// Lock the core. `Mutex` poisoning can only happen if a prior holder
    /// panicked while holding it; the core is panic-free by construction
    /// (SEDD §5.5), so we recover the guard rather than propagate poisoning.
    fn lock(&self) -> std::sync::MutexGuard<'_, FeatherKeyCore> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }
}

#[cfg(test)]
mod tests;
