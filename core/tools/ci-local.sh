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

# ---- Gates are read-only (postcondition, checked at the bottom) --------------
#
# A gate's verdict is a statement about the tree as it exists when the gate
# exits. This script once broke that: its last step refreshed Cargo.lock and
# then restored it from HEAD, discarding the lock update of any task that added
# a crate — after the --locked test step had already passed on the good lock. It
# printed ALL GATES PASSED over a tree that would fail on the first CI run.
#
# So fingerprint the TRACKED files before the first step and again after the
# last. --untracked-files=no is deliberate: gates legitimately create untracked
# build output (target/, build/, coverage data); what they may never do is
# change a tracked file. Comparing porcelain status rather than mtimes means a
# write that restores identical bytes is correctly treated as harmless.
#
# The static counterpart, which catches it at authoring time instead, is
# `check_tools_do_not_mutate_the_tree` in tools/fitness/check.py.
tree_fingerprint() { git status --porcelain --untracked-files=no 2>/dev/null; }
tree_before="$(tree_fingerprint)"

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

# The host-target cdylib that :ffi-bridge's NativeCoreSmokeTest loads. This is
# the ONLY gate that checks the committed bindings against a BUILT library
# rather than against the Rust source — the failure it catches (a checksum
# mismatch, swallowed by runCatching, leaving a null bridge and a keyboard that
# cannot type while every function key still works) has shipped twice.
#
# FEATHERKEY_REQUIRE_NATIVE turns that test's "skip when no library is present"
# into a hard failure. Without it the test would quietly never run here, which
# is the same as not having it.
step "host native library (for the JVM <-> core smoke test)"
run cargo build -p featherkey-core $UNIFFI_FEATURE
export FEATHERKEY_REQUIRE_NATIVE=1

step "Kotlin shell tests (apps/android)"
gradle_test() {
    # A subshell rather than `env -C`: the latter is a GNU extension and this
    # script runs on developer macOS as well as Linux CI.
    #
    # `testDebugUnitTest lint`, verbatim from the Assemble & test step of
    # ci.yml's android-shell job. This used to run bare `./gradlew test`, so
    # LINT NEVER RAN LOCALLY — and because the CI job that would have caught it
    # was itself disabled by an invalid `if:`, five lint errors accumulated
    # unseen, two of them a real API-28-on-minSdk-26 crash path in
    # KeystoreKeyProvider. When this script and ci.yml disagree about what they
    # run, this script's green verdict means nothing; keep the two identical.
    ( cd ../apps/android && ./gradlew testDebugUnitTest lint --no-daemon \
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

# An invalid workflow file is the quietest failure there is: GitHub rejects it
# and NO CI runs at all, with no red X to notice. `ci.yml` sat invalid with a
# job-level hashFiles() call, so pushes went unverified while every local gate
# was green. This is the only check that would have caught it before pushing.
step "GitHub workflow validity (an invalid file means no CI runs at all)"
run python3 tools/workflow_check.py

step "CODEMAP freshness (generated code index vs. the code)"
run python3 tools/codemap.py --check

step "lexicon frequency order (bundled assets carry rank in their line order)"
run python3 tools/order_lexicons.py --check

step "lexicon apostrophe admission rule (a stem the lexicon itself vouches for)"
run python3 tools/apostrophe_forms.py --check

step "UniFFI bindings freshness (committed Kotlin bindings vs. the core's FFI surface)"
run python3 tools/bindings_check.py --check

# RATCHET, not a target chosen in advance. The rule: this number is whatever
# was MEASURED on the run that set it, rounded down. It may only move UP —
# never lower it to make a future drop green, and never set it from a figure
# quoted in a report without measuring it yourself. (A 97.30% figure once
# appeared in a Phase 0 report and briefly set this comment; it was an
# erroneous reading, not run-to-run variance — coverage here is deterministic.)
#
# History, so the direction is legible:
#   98      nominal, but against a denominator that silently EXCLUDED all of
#           src/ffi/ — the uniffi feature was not passed, so the whole exported
#           surface was uncompiled rather than merely uncounted. (The 98%/98.76%
#           figures quoted alongside it were the Regions column; this gate reads
#           Lines. Confusing the two is how the number drifted.)
#   96      2026-08-12, the first honest measurement once UNIFFI_FEATURE above
#           put src/ffi/ into the denominator: 96.52%.
#   97      2026-08-13, after Phase 0 (P0-B..F): 97.03%.
#   99      2026-08-13, after D2 closed the FFI gap: measured 99.22%
#           (`cargo llvm-cov --workspace --features featherkey-core/uniffi
#           --summary-only`). Missed lines fell 283 -> 74 workspace-wide and
#           213 -> 6 within src/ffi/, which had held three quarters of all
#           uncovered lines in the repository.
#
# The DoD in IMPLEMENTATION_PLAN.md §3.2 asks for >= 98%. That is now met with
# room; the floor sits at 99 because that is what the code actually measures.
#
# The margin is 0.22 points — about 21 lines out of 9,514 — so a task landing a
# hundred lines at 70% coverage WILL trip this. That is the gate working.
#
# What remains uncovered, deliberately and in full:
#   tools/uniffi-bindgen-tool/src/main.rs  3 lines, 0%  — a main() that calls
#       uniffi::uniffi_bindgen_main(). Counted, not excluded: excluding a file
#       to flatter the number is how a coverage gate becomes decorative.
#   src/ffi.rs                             2 lines      — the Mutex poison
#       recovery in lock(), unreachable while the core stays panic-free.
#   src/ffi/decode.rs                      3 lines      — the i32::MAX
#       saturation arms, which need a score above 2^31 to reach.
#   src/ffi/diagnostics.rs                 1 line
step "coverage gate (line >= 99%, measured — see comment above)"
if cargo llvm-cov --version >/dev/null 2>&1; then
    run cargo llvm-cov --workspace $UNIFFI_FEATURE --fail-under-lines 99 --summary-only
else
    echo "   SKIPPED (cargo-llvm-cov not installed) — CI installs it"
fi

step "supply-chain (cargo-deny)"
if cargo deny --version >/dev/null 2>&1; then
    # Exactly what .github/workflows/ci.yml runs — no more. This step used to
    # call `cargo generate-lockfile` first and then "restore" the lock with
    # `git checkout -- Cargo.lock`, which restored the COMMITTED lock rather than
    # the working tree's, silently discarding the lock update of any task that
    # added a crate. It ran last, after the --locked test step had already passed,
    # so the script printed ALL GATES PASSED over a tree that would fail
    # `cargo test --locked` on the first CI run.
    #
    # cargo-deny needs no generated lockfile: Cargo.lock is committed, and CI has
    # always invoked it bare. A gate does not write to the tree it is judging —
    # see the "Gates are read-only" rule in CLAUDE.md §6, enforced by
    # `check_tools_do_not_mutate_the_tree` (authoring time) and by this script's
    # own tree-fingerprint postcondition (run time).
    run cargo deny check
else
    echo "   SKIPPED (cargo-deny not installed) — CI installs it"
fi

# ci.yml's supply-chain job runs deny AND audit; this script ran only deny, so
# the audit step's `cargo audit --locked` sat broken and unrunnable locally.
# cargo-audit has no --locked option (that is cargo's flag) and exits 2 on it.
# It reads the committed Cargo.lock and never re-resolves, so bare is correct.
step "supply-chain (cargo-audit, RustSec advisory DB)"
if cargo audit --version >/dev/null 2>&1; then
    run cargo audit
else
    echo "   SKIPPED (cargo-audit not installed) — CI installs it"
fi

step "lockfile consistency (Cargo.lock vs. the manifests, at exit)"
# The tests step already passes --locked, but that describes the tree at THAT
# moment. This one describes the tree that is about to be committed. The whole
# incident this guardrail exists for lived in the gap between the two: the lock
# was valid when the tests ran and stale by the time the verdict printed.
# `cargo metadata` resolves without building, so this costs seconds.
#
# Wrapped in a function rather than written as `run cargo metadata ... >/dev/null`:
# that redirect applies to the whole `run` invocation, so it swallowed run()'s own
# "OK"/"FAIL" line and this step reported nothing at all. Caught by the
# behavioural proof below — a gate whose result is invisible is the exact defect
# this whole change is about, and it very nearly shipped inside the fix for it.
lock_consistent() { cargo metadata --locked --format-version 1 >/dev/null; }
run lock_consistent

step "the gates did not modify the tree (postcondition)"
tree_after="$(tree_fingerprint)"
if [ "$tree_before" = "$tree_after" ]; then
    echo "   OK"
else
    echo "   FAIL"
    echo
    echo "   A gate wrote to a TRACKED file. A gate's verdict is a statement"
    echo "   about the tree as it exists when it exits, so this run's result"
    echo "   cannot be trusted and is reported as a failure regardless of how"
    echo "   the individual steps fared. See CLAUDE.md §6 'Gates are read-only'."
    echo
    echo "   before -> after:"
    diff <(printf '%s\n' "$tree_before") <(printf '%s\n' "$tree_after") \
        | sed 's/^/     /'
    fail=1
fi

echo
if [ "$fail" -eq 0 ]; then
    echo "ci-local: ALL GATES PASSED"
else
    echo "ci-local: FAILURES ABOVE"
fi
exit "$fail"
