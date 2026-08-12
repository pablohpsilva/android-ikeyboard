//! Opt-in diagnostics use case (BR-60, BR-61): recording content-free event
//! codes at the seams that already know something happened.
//!
//! Thin delegation onto `featherkey_diagnostics`: the ring-buffer mechanics
//! (bounded, wrap-on-full, injected clock) are already proven in that crate's
//! own tests. What lives here is the wiring — holding the buffer as
//! `Option<Diagnostics<SystemClock>>` on the core so "disabled" and "empty"
//! are one state rather than two rules that could drift apart: recording is
//! opt-in and default-off (BR-21), and withdrawing consent must clear what
//! was collected, not merely stop adding to it (BR-22). `None` gives both for
//! free.

use std::time::{SystemTime, UNIX_EPOCH};

use featherkey_contracts::Clock;
use featherkey_diagnostics::{DiagnosticCode, DiagnosticEvent, Diagnostics};

use crate::FeatherKeyCore;

/// How many recent events the ring buffer retains once diagnostics are
/// enabled (BR-60: bounded measurement). Generous enough to cover a typing
/// session's worth of seams without ever allocating unboundedly.
const DIAGNOSTICS_CAPACITY: usize = 64;

/// A [`Clock`] reading the real system time — the composition root's own
/// implementation of the port, since nothing else in the core has a reason to
/// touch the wall clock. A clock that has gone backwards (an adjusted system
/// time) is a value, not a panic: [`SystemTime::duration_since`]'s `Err` is
/// mapped to `0` rather than unwrapped.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_millis(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or(0)
    }
}

impl FeatherKeyCore {
    /// Enable or disable diagnostics recording (BR-21: opt-in, default off).
    /// Disabling drops the buffer outright rather than pausing it, so
    /// withdrawing consent (BR-22) removes what was already collected, not
    /// just what would come next — the `Option` is the whole mechanism, not
    /// a flag plus a separate clear step. Re-enabling always starts a fresh,
    /// empty buffer.
    pub fn set_diagnostics_enabled(&mut self, enabled: bool) {
        self.diagnostics = if enabled {
            // `DIAGNOSTICS_CAPACITY` is a nonzero constant, so `ZeroCapacity`
            // can never actually occur here.
            Diagnostics::new(DIAGNOSTICS_CAPACITY, SystemClock).ok()
        } else {
            None
        };
    }

    /// Record `code` at a seam that already knows something happened. A
    /// no-op while diagnostics are disabled: the disabled state is `None`,
    /// so "nothing recorded before consent" is structural rather than a
    /// check that a call site could forget.
    pub(crate) fn record_diagnostic(&mut self, code: DiagnosticCode) {
        if let Some(d) = &mut self.diagnostics {
            d.record(code);
        }
    }

    /// The retained diagnostic events, oldest first; empty while diagnostics
    /// are disabled.
    #[must_use]
    pub fn diagnostics_snapshot(&self) -> Vec<DiagnosticEvent> {
        self.diagnostics
            .as_ref()
            .map(Diagnostics::snapshot)
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use featherkey_diagnostics::DiagnosticCode;

    fn test_core() -> FeatherKeyCore {
        FeatherKeyCore::new(vec![("en".to_owned(), vec!["cat".to_owned()])]).unwrap()
    }

    #[test]
    fn diagnostics_records_nothing_until_enabled() {
        // BR-21: no collection without explicit opt-in. Default off is the
        // requirement, not a preference.
        let mut core = test_core();
        core.record_diagnostic(DiagnosticCode::DecodeError);
        assert!(core.diagnostics_snapshot().is_empty());
    }

    #[test]
    fn enabling_diagnostics_starts_recording() {
        let mut core = test_core();
        core.set_diagnostics_enabled(true);
        core.record_diagnostic(DiagnosticCode::DecodeError);
        assert_eq!(core.diagnostics_snapshot().len(), 1);
    }

    #[test]
    fn disabling_diagnostics_clears_what_was_recorded() {
        // Withdrawing consent must remove the data, not merely stop adding
        // to it (BR-22: withdraw consent at any time).
        let mut core = test_core();
        core.set_diagnostics_enabled(true);
        core.record_diagnostic(DiagnosticCode::DecodeError);
        core.set_diagnostics_enabled(false);
        assert!(core.diagnostics_snapshot().is_empty());
    }

    #[test]
    fn re_enabling_after_a_withdrawal_starts_a_fresh_buffer() {
        let mut core = test_core();
        core.set_diagnostics_enabled(true);
        core.record_diagnostic(DiagnosticCode::Startup);
        core.set_diagnostics_enabled(false);
        core.set_diagnostics_enabled(true);
        assert!(
            core.diagnostics_snapshot().is_empty(),
            "re-enabling must not resurrect events collected before withdrawal"
        );
    }

    #[test]
    fn diagnostics_snapshot_preserves_recording_order() {
        let mut core = test_core();
        core.set_diagnostics_enabled(true);
        core.record_diagnostic(DiagnosticCode::Startup);
        core.record_diagnostic(DiagnosticCode::LayoutSwitched);
        let snap = core.diagnostics_snapshot();
        assert_eq!(
            snap.iter().map(|e| e.code()).collect::<Vec<_>>(),
            [DiagnosticCode::Startup, DiagnosticCode::LayoutSwitched]
        );
    }
}
