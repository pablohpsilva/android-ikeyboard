//! UniFFI surface for opt-in diagnostics (BR-60, BR-61).
//!
//! `at_millis` crosses as `i64`, not `u64` (spec §0.1 portable subset —
//! unsigned integers become Kotlin inline value classes that Java cannot
//! call). `code` crosses as a plain `String` name rather than a UniFFI enum:
//! `DiagnosticCode` is `#[non_exhaustive]` in the domain crate, so a name
//! string lets the vocabulary grow without an FFI schema change every time.

use featherkey_diagnostics::{DiagnosticCode, DiagnosticEvent};

use crate::ffi::KeyboardCore;

/// One content-free diagnostic event, marshalled across the FFI.
#[derive(Debug, uniffi::Record)]
pub struct FfiDiagnosticEvent {
    pub code: String,
    pub at_millis: i64,
}

/// The event's category as a stable name. `DiagnosticCode` is
/// `#[non_exhaustive]`, so a variant added to `featherkey-diagnostics` in the
/// future falls back to `"Unknown"` here rather than failing to compile.
fn code_name(code: DiagnosticCode) -> &'static str {
    match code {
        DiagnosticCode::Startup => "Startup",
        DiagnosticCode::LayoutSwitched => "LayoutSwitched",
        DiagnosticCode::DecodeError => "DecodeError",
        DiagnosticCode::StoreWriteFailed => "StoreWriteFailed",
        DiagnosticCode::StoreReadFailed => "StoreReadFailed",
        DiagnosticCode::SensitiveFieldSuppressed => "SensitiveFieldSuppressed",
        DiagnosticCode::ClipboardExpired => "ClipboardExpired",
        _ => "Unknown",
    }
}

impl From<DiagnosticEvent> for FfiDiagnosticEvent {
    fn from(e: DiagnosticEvent) -> Self {
        FfiDiagnosticEvent {
            code: code_name(e.code()).to_owned(),
            // A millisecond count that overflows i64 cannot occur on any
            // reachable clock reading; the fallback is a defensive clamp, not
            // a real code path.
            at_millis: i64::try_from(e.at_millis()).unwrap_or(i64::MAX),
        }
    }
}

#[uniffi::export]
impl KeyboardCore {
    /// Enable or disable diagnostics recording (BR-21: opt-in, default off).
    /// Disabling clears whatever was recorded rather than merely pausing —
    /// BR-22 requires consent to be withdrawable, and withdrawing it must
    /// remove the data already collected, not just stop adding to it.
    pub fn set_diagnostics_enabled(&self, enabled: bool) {
        self.lock().set_diagnostics_enabled(enabled);
    }

    /// The retained diagnostic events, oldest first; empty while diagnostics
    /// are disabled.
    pub fn diagnostics_snapshot(&self) -> Vec<FfiDiagnosticEvent> {
        self.lock()
            .diagnostics_snapshot()
            .into_iter()
            .map(FfiDiagnosticEvent::from)
            .collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn code_name_covers_every_known_variant() {
        assert_eq!(code_name(DiagnosticCode::Startup), "Startup");
        assert_eq!(code_name(DiagnosticCode::LayoutSwitched), "LayoutSwitched");
        assert_eq!(code_name(DiagnosticCode::DecodeError), "DecodeError");
        assert_eq!(
            code_name(DiagnosticCode::StoreWriteFailed),
            "StoreWriteFailed"
        );
        assert_eq!(
            code_name(DiagnosticCode::StoreReadFailed),
            "StoreReadFailed"
        );
        assert_eq!(
            code_name(DiagnosticCode::SensitiveFieldSuppressed),
            "SensitiveFieldSuppressed"
        );
        assert_eq!(
            code_name(DiagnosticCode::ClipboardExpired),
            "ClipboardExpired"
        );
    }
}
