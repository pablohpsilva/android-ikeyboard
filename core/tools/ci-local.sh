#!/usr/bin/env bash
# Local CI-equivalent: runs the exact gate sequence from .github/workflows/ci.yml
# so the pipeline is reproducible without pushing. Exits non-zero on first
# failure. Tools that may be absent locally (cargo-llvm-cov, cargo-deny) are
# skipped with a clear notice rather than silently passing.
set -uo pipefail
cd "$(dirname "$0")/.."

fail=0
step() { echo; echo "==> $1"; }
run()  { if "$@"; then echo "   OK"; else echo "   FAIL"; fail=1; fi; }

step "rustfmt (formatting)"
run cargo fmt --all --check

# featherkey-core has no `default` feature, so its `uniffi`-gated `src/ffi/`
# module (the whole exported surface, incl. the type-portability rules in
# ARCH §10.1) is invisible to any cargo invocation that omits this flag —
# not just uncounted, entirely uncompiled. Every gate below that touches
# featherkey-core code passes it so a defect confined to src/ffi/ cannot
# slip through the way FfiSuggestion::score's u32/i32 mismatch briefly did.
UNIFFI_FEATURE="--features featherkey-core/uniffi"

step "clippy — library/bins (strict: no-panic invariant)"
run cargo clippy --workspace --lib --bins $UNIFFI_FEATURE -- -D warnings

step "clippy — tests (restriction lints allowed)"
run cargo clippy --workspace --tests $UNIFFI_FEATURE -- -D warnings \
    -A clippy::unwrap_used -A clippy::expect_used -A clippy::panic

step "tests"
# --locked mirrors ci.yml (`cargo test --workspace --all-targets --locked`): it
# fails when the committed Cargo.lock is stale against the manifests. Without it
# a task can add a dependency, pass every local gate, and still fail on the first
# CI run — which is exactly what happened when featherkey-diagnostics was wired
# in P0-F and the regenerated lock was never committed.
run cargo test --workspace $UNIFFI_FEATURE --locked

step "Kotlin shell tests (apps/android)"
gradle_test() {
    # A subshell rather than `env -C`: the latter is a GNU extension and this
    # script runs on developer macOS as well as Linux CI.
    ( cd ../apps/android && ./gradlew test --no-daemon \
        -Pkotlin.compiler.execution.strategy=in-process \
        -Pkotlin.incremental=false )
}
if [ -x ../apps/android/gradlew ]; then
    run gradle_test
else
    echo "   SKIPPED (no gradlew) — CI runs the Android job separately"
fi

step "architectural fitness functions"
run python3 tools/fitness/check.py

step "BDD traceability (features <-> requirements)"
run python3 tools/bdd_check.py

step "tooling unit tests (extraction rules for the code index)"
run python3 -m unittest discover -s tools/tests

step "CODEMAP freshness (generated code index vs. the code)"
run python3 tools/codemap.py --check

step "lexicon frequency order (bundled assets carry rank in their line order)"
run python3 tools/order_lexicons.py --check

step "UniFFI bindings freshness (committed Kotlin bindings vs. the core's FFI surface)"
run python3 tools/bindings_check.py --check

# RATCHET, not a new standard (mirrors the KOTLIN_GRANDFATHERED mechanism in
# tools/fitness/check.py): the target is 98%, same as it has always been. It
# was 98% (actually 99.15% *line* coverage — the 98%/98.76% figures quoted in
# the P0-A2 commit that added UNIFFI_FEATURE above were the Regions column,
# not the Lines column `--fail-under-lines` actually gates on; corrected
# here) against a denominator that silently excluded all of src/ffi/. That
# correction first measured 96.52% (2026-08-12) and set the floor to 96.
# Subsequent Phase 0 work (P0-B..F) raised it; measured honestly, against the
# whole surface, LINE coverage is 97.03% today (2026-08-13, ios-parity Phase
# 0, confirmed by two independent runs). 97 is that measurement rounded down,
# not a relaxed target. This number may only move UP — never lower it to make
# a future drop green.
#
# The margin is 0.03 points — roughly 25 uncovered lines out of ~8,500 — so a
# task that lands a hundred lines at 70% coverage WILL trip this. That is the
# gate working, not the gate being wrong: it has already forced real tests
# twice. (A 97.30% figure appeared in one Phase 0 report and briefly set this
# comment; it was an erroneous reading, not run-to-run variance — coverage
# here is deterministic. Never set this threshold from a number quoted in a
# report without measuring it yourself.)
#
# The specific debt that buys the point(s) back, all in src/ffi/, all
# pre-existing and all real (`cargo llvm-cov --workspace --features
# featherkey-core/uniffi --summary-only`, per-file rows, 2026-08-13):
# decode.rs 0%, layout.rs 44.74%, learn.rs 9.91%, ffi_types.rs 49.02%,
# correct.rs 41.67%. Root cause: most exported methods have no pure-Rust unit
# test at all — only the on-device Kotlin/Swift integration and the tests in
# ffi/tests*.rs exercise them. Specifically untested: every method in
# decode.rs (decode, suggest, decode_gesture, rank_suggestions, rank) —
# entirely 0%; most of layout.rs (layout_keys, use_alpha_layout,
# use_numeric_layout, use_symbols_layout, set_latin_layout, active_languages,
# set_active_languages) and ffi/learn.rs (learn_word, observe_proper_noun,
# learned_frequencies, tap_offsets, observe_strip_pick, observe_delete_retype,
# import_context, import_frequencies, observe_tap, add_to_dictionary); and
# ffi/correct.rs's `correct`/`proper_case`. Writing FFI tests to close this
# and raise the floor back toward 98 is tracked separately (task: "Close the
# FFI coverage gap"), out of this task's scope.
step "coverage gate (line >= 97%, ratchet toward 98% — see comment above)"
if cargo llvm-cov --version >/dev/null 2>&1; then
    run cargo llvm-cov --workspace $UNIFFI_FEATURE --fail-under-lines 97 --summary-only
else
    echo "   SKIPPED (cargo-llvm-cov not installed) — CI installs it"
fi

step "supply-chain (cargo-deny)"
if cargo deny --version >/dev/null 2>&1; then
    cargo generate-lockfile >/dev/null 2>&1
    run cargo deny check
    # Restore the committed lockfile rather than deleting it: `generate-lockfile`
    # above may have refreshed it, and `Cargo.lock` is committed (the supply-chain
    # gate depends on it) — a bare `rm` left the working tree missing a tracked file.
    git checkout -- Cargo.lock 2>/dev/null || true
else
    echo "   SKIPPED (cargo-deny not installed) — CI installs it"
fi

echo
if [ "$fail" -eq 0 ]; then
    echo "ci-local: ALL GATES PASSED"
else
    echo "ci-local: FAILURES ABOVE"
fi
exit "$fail"
