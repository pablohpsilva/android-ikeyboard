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
run cargo test --workspace $UNIFFI_FEATURE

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
# here) against a denominator that silently excluded all of src/ffi/.
# Measured honestly, against the whole surface, LINE coverage is 96.52% today
# (2026-08-12) — real, pre-existing gaps in ffi/decode.rs (0%), ffi/layout.rs
# (0%), and ffi/learn.rs (9.91%), never exercised by a pure-Rust unit test.
# 96 is that measurement rounded down, not a relaxed target. Writing FFI
# tests to close the gap and raise this back toward 98 is tracked separately,
# out of this task's scope. This number may only move UP — never lower it to
# make a future drop green.
step "coverage gate (line >= 96%, ratchet toward 98% — see comment above)"
if cargo llvm-cov --version >/dev/null 2>&1; then
    run cargo llvm-cov --workspace $UNIFFI_FEATURE --fail-under-lines 96 --summary-only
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
