# iOS Parity — Phase 0 (Consolidation) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the repository able to absorb thirteen concurrent feature workstreams — by partitioning the files they would all collide in, raising the gates that keep the partition true, and wiring the three built-but-unreachable Rust crates so the Kotlin duplicates that shadow them can be deleted.

**Architecture:** Two serialising tasks first (P0-A1 partitions the seams, P0-A2 raises the gates), then five independent migration tasks in parallel. Every capability that is logic moves into a Rust crate behind the UniFFI surface; only rendering, touch dispatch, IME lifecycle and platform APIs stay in Kotlin.

**Tech Stack:** Rust 2021 (31-crate Cargo workspace under `core/`), UniFFI 0.28, Kotlin/Android (Gradle modules under `apps/android/`), Swift (`apps/ios/FeatherKeyKitTests`), Python 3 tooling under `core/tools/`.

**Spec:** `docs/superpowers/specs/2026-08-12-ios-parity-gap-decomposition-design.md`

---

## Global Constraints

Every task's requirements implicitly include this section.

- **Tests first, always.** BDD scenario → failing unit tests → *see them fail* → minimal implementation → refactor. A test that has never failed has not been shown to test anything (`CLAUDE.md` §3).
- **Consult `CODEMAP.md` before creating anything.** `grep -n '<Symbol>' CODEMAP.md`. Never hand-edit it; regenerate with `python3 core/tools/codemap.py`.
- **Errors are values.** `unwrap`, `expect` and `panic!` are denied lints in library code. Tests may allow them via an explicit allow-header.
- **The Rust core never imports Android or JNI types.** A fitness function fails the build if it does.
- **≤ 500 lines per file, ≤ 60 lines per function.** Enforced by `core/tools/fitness/check.py`, not by taste.
- **Portable FFI subset** (spec §0.1): signed integers (`i32`/`i64`), `f32`/`f64`, `String`, `bool`, records, enums, and sequences/maps of those. **No unsigned integers** — `kotlin.UInt`/`ULong`/`UByte` are inline value classes Java cannot call. No `usize` (UniFFI has no mapping). No callback interfaces without written justification.
- **Editor offsets crossing the FFI are UTF-16 code-unit offsets**, not Rust byte offsets. Kotlin `CharSequence` and Swift `NSRange`/`UITextInput` both speak UTF-16 at the editor boundary; the conversion happens in Rust, once, so neither shell re-implements it.
- **Coverage ≥ 98% line** (`cargo llvm-cov --workspace --fail-under-lines 98`).
- **The gate is one command:** `bash core/tools/ci-local.sh` must exit 0.
- **No AI attribution** in commits, PRs or comments. **Commit only when asked.**

### Branch base — and why it is not `master`

All Phase 0 work lands on `ios-parity/integration`; Phase 1 branches from it. That branch is based on **`ios-parity-and-gesture-core`** (`d8c2e0a` = `master` + the iOS parity commit + the 0.3.0 version bump), **not** on `master`.

This is not incidental. The approved Definition of Done requires every task to add a Swift test file under `apps/ios/FeatherKeyKitTests/` proving its FFI surface round-trips. That target — 9 test files, 27 Swift sources — exists **only** on `ios-parity-and-gesture-core`. An integration branch cut from `master` has zero tracked files under `apps/ios/`, which makes the Definition of Done unsatisfiable. This plan's first draft made exactly that mistake; the branch was rebased once the contradiction surfaced.

Two consequences to be aware of:

1. **Phase 0 sits on top of unmerged iOS work** that has not had a device pass ("live keyboard-enable-and-type" is still outstanding). Phase 0 does not touch the iOS UI, so the exposure is limited to the shared core changes in `fc60245` — which are already covered by the test suite below.
2. **The Rust baseline is 676, not 657.** `fc60245` moved the gesture decoder into the shared core, adding 19 tests. The 657 figure measured against a `master`-based branch is stale and appears nowhere in this plan.

If you would rather not build on unmerged iOS work, the alternative is to cherry-pick only `apps/ios/FeatherKeyKitTests/` and the Xcode project onto a `master`-based branch. That keeps the Definition of Done satisfiable at the cost of a messier merge later, and it is a decision for the requester rather than the implementer.

### Commands

```bash
cd core
cargo test --workspace                        # tests
cargo test -p <crate>                         # one crate
python3 tools/fitness/check.py                # architectural rules
python3 tools/bdd_check.py                    # BDD ↔ requirement traceability
python3 tools/codemap.py                      # regenerate the code index
python3 tools/bindings_check.py --check       # UniFFI binding freshness
bash tools/ci-local.sh                        # all of the above, in CI order
```

```bash
cd apps/android                               # Kotlin tests (sandbox-safe flags)
./gradlew test --no-daemon \
  -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false
```

### Facts established by reading the code (do not re-derive)

- `core/crates/featherkey-core/src/` already contains `ffi/`, `learn/` and `rank/` subdirectories. `ffi.rs` declares `mod ffi_types;` → `src/ffi/ffi_types.rs`. **The partition is already started**; P0-A1 extends the existing convention rather than inventing one.
- `tools/ci-local.sh` already runs `tools/bindings_check.py --check`, which regenerates the Kotlin bindings from a **host** cdylib build and diffs them against the committed file. Signature changes are therefore caught automatically and regeneration does **not** need the Android NDK.
- `ffi.rs::correct()` carries a frozen signature (ADR-21) — an uncalled alias of `choose_correction`. Do not change or remove it in Phase 0.
- `featherkey-editing` uses **byte** indices (`move_left(text: &str, idx: usize)`), which is why the UTF-16 rule above exists.
- `Namespace` currently has: `TouchModel`, `UserDict`, `PersonalLm`, `Clipboard`, `Corrections`, `RankerModel`, `AutocorrectGate`, `TapWarpModel`. `Clipboard` already exists; `TextExpansion` and `EmojiRecents` do not.
- `tools/fitness/check.py:58` is `sorted(CRATES.rglob("*.rs"))` — Rust only. `MAX_FILE_LINES = 500`, `MAX_FN_LINES = 60`.
- `core/features/` holds 26 feature files. `smart-typing.feature` (`@BR-48`), `editing.feature` (`@BR-49`) and `diagnostics.feature` (`@BR-60`) already exist and pass — append scenarios to them, do not create new files.
- `bdd_check.py` validates scenario→BR only, never BR→scenario. Adding BR-71/BR-72 ahead of their scenarios is safe.

---

## File Structure

**Created by this phase**

| File | Responsibility |
|---|---|
| `core/crates/featherkey-core/src/layout_api.rs` | `impl FeatherKeyCore` — layout page switching and `layout_keys` |
| `core/crates/featherkey-core/src/lang_api.rs` | `impl FeatherKeyCore` — active languages, momentum |
| `core/crates/featherkey-core/src/typing.rs` | `impl FeatherKeyCore` — smart-typing delegation (P0-B) |
| `core/crates/featherkey-core/src/editing_api.rs` | `impl FeatherKeyCore` — cursor/selection delegation, UTF-16 conversion (P0-C) |
| `core/crates/featherkey-core/src/emoji_api.rs` | `impl FeatherKeyCore` — emoji catalog/recents delegation (P0-D) |
| `core/crates/featherkey-core/src/keymap_api.rs` | `impl FeatherKeyCore` — long-press alternates delegation (P0-E) |
| `core/crates/featherkey-core/src/diagnostics_api.rs` | `impl FeatherKeyCore` — diagnostics ring buffer (P0-F) |
| `core/crates/featherkey-core/src/ffi/typing.rs` | UniFFI methods + types for smart typing |
| `core/crates/featherkey-core/src/ffi/editing.rs` | UniFFI methods + types for cursor/selection |
| `core/crates/featherkey-core/src/ffi/emoji.rs` | UniFFI methods + types for emoji |
| `core/crates/featherkey-core/src/ffi/keymap.rs` | UniFFI methods + types for alternates |
| `core/crates/featherkey-core/src/ffi/diagnostics.rs` | UniFFI methods + types for diagnostics |
| `core/crates/emoji/` | New crate: emoji catalog, categories, recents/frequency model |
| `core/crates/keymap/` | New crate: per-language long-press alternates, currency, dash/quote variants |
| `apps/android/ime-service/.../EditorDecoration.kt` | Sole owner of `setComposingText` and span state |
| `apps/android/ime-service/.../input/` | Delegated handlers split out of `FeatherKeyImeService` |
| `apps/android/keyboard-view/.../render/` | Delegated renderers split out of `KeyboardView` |
| `apps/android/settings-ui/.../sections/` | One file per settings section + a registry |

**Modified**

| File | Change |
|---|---|
| `core/crates/featherkey-core/src/lib.rs` | 469 → under 200 lines; becomes a façade of `mod` declarations + the struct + `new` |
| `core/crates/featherkey-core/src/ffi.rs` | Split by area; keeps `KeyboardCore`, `SensitiveField`, `lock()` |
| `core/crates/contracts/src/lib.rs` | Two new `Namespace` variants |
| `core/tools/fitness/check.py` | Kotlin globbing; unsigned-integer FFI check |
| `core/tools/ci-local.sh` | Gradle test step |
| `BUSINESS_REQUIREMENTS.md` | BR-71, BR-72 |
| `ARCHITECTURE.md` | File-ownership convention; portable FFI subset |
| `apps/android/ime-service/.../TypingRules.kt` | `AutoCaps`, `PunctuationRules`, `CaseMatch` deleted (P0-B) |
| `apps/android/keyboard-view/.../EmojiData.kt`, `platform-services/.../EmojiRecents.kt` | Deleted (P0-D) |
| `apps/android/keyboard-view/.../Accents.kt` | Deleted (P0-E) |

---

## Task Sequencing

```
P0-A1 ──► P0-A2 ──┬──► P0-B  (smart-typing)
 (Rust)   (gates) ├──► P0-C  (editing)
                  ├──► P0-D  (emoji)
                  ├──► P0-E  (keymap)
                  └──► P0-F  (diagnostics)

P0-A3 (Kotlin seams) ──────────────────────► blocks Phase 1, not Phase 0
```

P0-A1 and P0-A2 are strictly sequential and each runs alone. P0-B…P0-F run in parallel, one git worktree each, branched from `ios-parity/integration` after P0-A2 lands. They merge back one at a time with `ci-local.sh` green between merges.

**P0-A3 (Task 8) is off the Phase 0 critical path.** The requester chose to land the well-guarded Rust split first and defer the Kotlin one, which has no automated coverage. Nothing in P0-B…P0-F touches `FeatherKeyImeService`, `KeyboardView` or `SettingsActivity`, so the deferral costs Phase 0 nothing. It must land **before any Phase 1 workstream branches**: eight of the thirteen add a settings surface, and W1/W8 need `EditorDecoration`.

The one visible consequence inside Phase 0 is that the Kotlin file-size gate cannot pass clean while those three files remain — P0-A2 handles that with an explicit grandfather list rather than by weakening the limit.

### The five merge conflicts to expect, and how to resolve each

P0-B…P0-F own disjoint files *except* for four shared ones. Every conflict here is an additive one-liner — **take both sides**, never pick one:

| File | Each task adds | Resolution |
|---|---|---|
| `core/Cargo.toml` | one `members` entry (P0-D, P0-E only) | Append at the **end** of the list. The list is in *implementation order*, not alphabetical — the file's own header says crates "are added to this workspace as they are implemented (TDD-first)". Do not re-sort it. |
| `core/crates/featherkey-core/Cargo.toml` | one dependency line | Take both. |
| `core/crates/featherkey-core/src/lib.rs` | one `mod <area>;` line | Take both. |
| `core/crates/featherkey-core/src/ffi.rs` | one `mod <area>;` line | Take both. |
| `CODEMAP.md` | a regenerated index | **Never resolve by hand.** Discard both sides (`git checkout --ours CODEMAP.md`), then run `python3 core/tools/codemap.py` and commit the regenerated file. It is generated; merging two generated versions is meaningless and `codemap.py --check` is the gate that proves the result. |

Because `CODEMAP.md` regenerates on every crate change, it will conflict on **every** merge after the first. That is expected and the resolution above is mechanical — do not treat it as a signal that something went wrong.

**Fold-in while you are there:** `core/Cargo.toml`'s header comment is stale — it says "the 17 crates below" (there are 31) and lists `gesture` as "not yet built" when it shipped. P0-D or P0-E, whichever lands first, should correct it in the same commit rather than leaving a comment that misinforms the next reader.

---

## Task 1 (P0-A1): Partition the Rust seams

**Scope decision (requester, 2026-08-12): Rust only.** An earlier draft split the
Kotlin shell in this same task. It does not any more — the Kotlin half has no
automated coverage (no test exists for `FeatherKeyImeService`, `KeyboardView` or
`SettingsActivity`), so it was separated into **Task 8 (P0-A3)**, which blocks
Phase 1 rather than Phase 0. This task is therefore guarded end to end by 676
passing tests.

**This is a behaviour-preserving refactor. No existing test may change.** That
constraint is what makes a change this size safe: if a test needed editing, the
refactor altered behaviour and is wrong.

**Files:**
- Modify: `core/crates/featherkey-core/src/lib.rs` (469 lines → under 200)
- Create: `core/crates/featherkey-core/src/layout_api.rs`, `core/crates/featherkey-core/src/lang_api.rs`
- Modify: `core/crates/featherkey-core/src/ffi.rs` (384 lines)

**Interfaces:**
- Consumes: nothing (first task).
- Produces: the file-ownership convention every later task follows — one
  `impl FeatherKeyCore` block per capability in `src/<area>.rs`, and one UniFFI
  block per capability in `src/ffi/<area>.rs`.

- [ ] **Step 1: Establish the baseline**

Record what green looks like before touching anything. Every later step compares against this.

```bash
cd core && cargo test --workspace 2>&1 | grep -oE '[0-9]+ passed' | awk '{s+=$1} END {print s" passed"}'
```

**Expected: `676 passed`, 0 failed.** That number was measured on `ios-parity/integration` while writing this plan — it is the baseline every later step compares against, not an estimate. If you see fewer, something is already broken; stop and report rather than refactoring on top of a red suite. If you see more, someone landed work after this plan was written — re-baseline and note it.

- [ ] **Step 2: Split `lib.rs` — move layout methods to `layout_api.rs`**

Create `core/crates/featherkey-core/src/layout_api.rs` and move `set_layout`, `set_latin_layout`, `use_alpha_layout`, `use_numeric_layout`, `use_symbols_layout`, `layout_keys` verbatim out of `lib.rs`:

```rust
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
    /// page in progress is left alone.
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
    /// for the shell to render. What the shell draws from this is exactly what
    /// [`FeatherKeyCore::decode`] resolves against.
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
```

The struct fields (`layout`, `latin_override`, `packs`) are private to the crate, so a sibling module reaches them without any visibility change. Add `mod layout_api;` to `lib.rs` and delete the moved methods from it.

- [ ] **Step 3: Verify the move changed nothing**

```bash
cd core && cargo test --workspace 2>&1 | tail -5
```

Expected: identical pass/fail counts to Step 1. If a test now fails, the move was not verbatim — revert and redo it.

- [ ] **Step 4: Split `lib.rs` — move language methods to `lang_api.rs`**

Move `set_active_languages`, `set_active_languages_with_proper`, `active_languages`, `observe_language`, `language_weight`, `lexicon_clones` and `locale_packs` into `core/crates/featherkey-core/src/lang_api.rs`, following the same pattern as Step 2. Keep every doc comment. Add `mod lang_api;` to `lib.rs`.

After this move `lib.rs` retains: the crate docs, the `mod` declarations, the `pub use` re-exports, the two `CORRECTION_*` weight constants, the `KeyCandidate`/`DecodeResult`/`LayoutKey` structs, the `FeatherKeyCore` struct, `new`/`new_with_proper`, `decode`, `suggest`, `rank_candidates`, and the `#[cfg(test)]` accessors.

- [ ] **Step 5: Verify, then check the size gate**

```bash
cd core && cargo test --workspace 2>&1 | tail -5 && python3 tools/fitness/check.py
```

Expected: same counts as Step 1; fitness exits 0. Confirm `lib.rs` is now under 200 lines:

```bash
wc -l core/crates/featherkey-core/src/lib.rs
```

If it is still over 200, move `decode` and `suggest` into a new `src/decode_api.rs` the same way and re-verify.

- [ ] **Step 6: Split `ffi.rs` by area**

`ffi.rs` is 384 lines and already has `src/ffi/ffi_types.rs`. Keep in `ffi.rs` only: the module docs, `SensitiveField`, `FieldSource`, the `KeyboardCore` struct, the `lock()` helper, and the `mod` declarations. Move the `#[uniffi::export] impl KeyboardCore` methods into area files under `src/ffi/`:

- `src/ffi/lifecycle.rs` — `open`, `persist`
- `src/ffi/decode.rs` — `decode`, `suggest`, `rank`, `rank_suggestions`
- `src/ffi/correct.rs` — `correct` (frozen, ADR-21), `choose_correction`, `proper_case`
- `src/ffi/learn.rs` — `learn_word`, `observe_*`, `import_*`, `add_to_dictionary`, `learned_frequencies`, `tap_offsets`
- `src/ffi/layout.rs` — `layout_keys`, `use_*_layout`, `set_latin_layout`, `active_languages`, `set_active_languages`

(`layout_keys` goes with the layout methods, not with `decode`. The two are related — what the shell draws is what `decode` resolves against — but the file that owns the layout page should own the method that reports it.)

UniFFI 0.28 permits multiple `#[uniffi::export] impl` blocks for one object across modules. **This was verified empirically, not assumed** — a probe module with a second `#[uniffi::export] impl KeyboardCore` block compiled clean under `cargo build -p featherkey-core --features uniffi`. The whole partitioning approach rests on it, so it was checked before being written down.

Each area file opens with:

```rust
use crate::ffi::ffi_types::*;
use crate::ffi::KeyboardCore;
```

`lock()` is defined in the plain (non-exported) `impl KeyboardCore` block in `ffi.rs` and is crate-visible, so area files call `self.lock()` without any visibility change.

- [ ] **Step 7: Verify the whole Rust suite**

```bash
cd core && cargo test --workspace 2>&1 | grep -oE '[0-9]+ passed' | awk '{s+=$1} END {print s" passed"}'
```

Expected: `676 passed`, identical to Step 1. A different number means the move
was not verbatim.

- [ ] **Step 8: Regenerate the code index and run the full gate**

```bash
cd core && python3 tools/codemap.py && bash tools/ci-local.sh
```

Expected: exit 0. `bindings_check.py` should report no drift — this task moves
code between files but changes no exported signature. If it *does* report drift,
something was renamed rather than moved; find it before continuing.

- [ ] **Step 9: Commit**

```bash
git add core/
git commit -m "refactor(core): split lib.rs and ffi.rs by capability

featherkey-core's lib.rs (469 lines, against a 500-line cap) and ffi.rs (384)
were single files every one of thirteen planned workstreams would have edited.
Splits both by capability so each workstream owns its own file, establishing
the src/<area>.rs and src/ffi/<area>.rs convention the rest of the phase uses.

Behaviour-preserving: 676 tests pass before and after, none changed. No
exported signature changed, so the committed UniFFI bindings are untouched."
```

---

## Task 2 (P0-A2): Raise the gates

Sequential after P0-A1, never parallel with it: the Kotlin fitness check fails on `KeyboardView.kt` until P0-A1's split lands, and the `u32` conversion edits the `ffi.rs` P0-A1 restructures.

**Files:**
- Modify: `core/tools/fitness/check.py`
- Modify: `core/tools/ci-local.sh`
- Modify: `core/crates/featherkey-core/src/ffi/decode.rs` (post-split location of `rank`)
- Modify: `core/crates/featherkey-core/src/ffi/ffi_types.rs`
- Modify: `core/crates/contracts/src/lib.rs`
- Modify: `BUSINESS_REQUIREMENTS.md`, `ARCHITECTURE.md`, `IMPLEMENTATION_PLAN.md`
- Test: `core/tools/tests/test_fitness_kotlin.py`

**Interfaces:**
- Consumes: P0-A1's split files and the `src/ffi/<area>.rs` convention.
- Produces: `Namespace::TextExpansion` and `Namespace::EmojiRecents` (consumed by W2 and P0-D); a Kotlin file-size gate; an unsigned-integer FFI gate; BR-71 and BR-72 in the BRD.

- [ ] **Step 1: Write the failing test for the Kotlin fitness check**

Create `core/tools/tests/test_fitness_kotlin.py`:

```python
"""The fitness gate must govern Kotlin, not only Rust.

apps/android reached 1290-line files precisely because check.py globbed
core/crates/**/*.rs and nothing else.
"""
import unittest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "fitness"))
import check  # noqa: E402


class KotlinSourceDiscovery(unittest.TestCase):
    def test_kotlin_sources_are_discovered(self):
        files = check.kotlin_sources()
        self.assertTrue(files, "no Kotlin sources found — the glob is wrong")

    def test_generated_bindings_are_excluded(self):
        # featherkey_core.kt is 3671 generated lines; gating it is meaningless.
        offenders = [f for f in check.kotlin_sources() if "generated" in f.parts]
        self.assertEqual(offenders, [])

    def test_build_output_is_excluded(self):
        offenders = [f for f in check.kotlin_sources() if "build" in f.parts]
        self.assertEqual(offenders, [])


if __name__ == "__main__":
    unittest.main()
```

- [ ] **Step 2: Run it to verify it fails**

```bash
cd core && python3 -m unittest tools.tests.test_fitness_kotlin -v
```

Expected: FAIL — `AttributeError: module 'check' has no attribute 'kotlin_sources'`.

- [ ] **Step 3: Implement `kotlin_sources` and extend the size checks**

In `core/tools/fitness/check.py`, beside the existing `rust_files()` helper (note `REPO` is `core/`, so the shell lives at `REPO.parent`):

```python
ANDROID = REPO.parent / "apps" / "android"

# Generated UniFFI bindings and Gradle build output are not authored code; a
# line limit on them measures the generator, not the engineer.
KOTLIN_EXCLUDED_PARTS = ("build", "generated")


def kotlin_sources() -> list[Path]:
    """Every authored Kotlin source under apps/android."""
    if not ANDROID.exists():
        return []
    return sorted(
        p
        for p in ANDROID.rglob("*.kt")
        if not any(part in KOTLIN_EXCLUDED_PARTS for part in p.parts)
    )
```

Then extend `check_file_sizes` to iterate `rust_files() + kotlin_sources()` under the same `MAX_FILE_LINES`. Note `Violations.add` takes **three** arguments — `add(rule, where, detail)` — so the existing call shape is `v.add("file-size", path, f"{n} lines > {MAX_FILE_LINES}")`.

**⚠️ The gate cannot pass clean today, and must not be written as if it can.** Because the Kotlin split was deferred to Task 8, three files are still over the cap: `KeyboardView.kt` (1290), `FeatherKeyImeService.kt` (1124) and `SettingsActivity.kt` (641). Enabling a gate that fails immediately would either block the phase or, worse, invite someone to raise `MAX_FILE_LINES`.

Grandfather exactly those three, by name and with their current size recorded, so **new** code is gated from today while the known debt stays visible and shrinking:

```python
# Files that predate the Kotlin size gate. Each is split by Task 8 (P0-A3);
# the recorded size is a ratchet, not a permission — a grandfathered file that
# GROWS is still a violation, and removing an entry here is the point.
KOTLIN_GRANDFATHERED = {
    "apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/KeyboardView.kt": 1290,
    "apps/android/ime-service/src/main/kotlin/com/featherkey/ime/FeatherKeyImeService.kt": 1124,
    "apps/android/settings-ui/src/main/kotlin/com/featherkey/settings/SettingsActivity.kt": 641,
}
```

In `check_file_sizes`, a Kotlin file over `MAX_FILE_LINES` is a violation *unless* it is in that dict **and** has not grown past its recorded size. Emit a distinct `file-size-debt` violation when a grandfathered file grows, so the message says why it is being rejected. Task 8 deletes entries from this dict as it splits each file; the dict being empty is that task's completion signal.

Leave `check_function_lengths` on Rust only for now — the Kotlin brace-counting heuristic is a separate problem, and claiming a function gate that does not work is worse than not having one. Note that limitation in the module docstring.

- [ ] **Step 4: Run the tests and the gate**

```bash
cd core && python3 -m unittest tools.tests.test_fitness_kotlin -v && python3 tools/fitness/check.py
```

Expected: unittest PASS; `check.py` exits 0 — which is only true because P0-A1 split the three large Kotlin files. If it fails, P0-A1 is incomplete; finish it before continuing.

- [ ] **Step 5: Add the unsigned-integer FFI check**

Still in `check.py`:

```python
FFI_DIR = CRATES / "featherkey-core" / "src" / "ffi"
UNSIGNED = re.compile(r"\b(u8|u16|u32|u64|u128|usize)\b")
# Vec<u8> is the byte-buffer idiom UniFFI maps to ByteArray/Data on every
# target; it is portable and therefore exempt.
BYTE_VEC = re.compile(r"Vec\s*<\s*u8\s*>")


def check_ffi_portable_types(v: Violations) -> None:
    """No unsigned integers on the FFI surface (spec §0.1).

    kotlin.UInt/ULong/UByte are inline value classes, effectively uncallable
    from Java, and uniffi-dart handles them poorly. Signed types cost nothing
    and keep Java and Dart shells possible.
    """
    if not FFI_DIR.exists():
        return
    for path in sorted(FFI_DIR.rglob("*.rs")):
        for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            stripped = BYTE_VEC.sub("", line)
            if UNSIGNED.search(stripped):
                v.add("ffi-portable-types",
                      f"{path.relative_to(REPO).as_posix()}:{n}",
                      "unsigned integer on the FFI surface — use i32/i64 "
                      "(spec §0.1 portable subset)")
```

Register it in `main()` alongside the other checks.

- [ ] **Step 6: Run it and watch it catch the real violation**

```bash
cd core && python3 tools/fitness/check.py
```

Expected: FAIL, flagging `rank(&self, candidates: Vec<FfiRankCandidate>, k: u32)` and `score: u32` in `ffi_types.rs`. This is the gate proving itself on a real defect before we fix it.

- [ ] **Step 7: Convert the `u32` uses to `i32`**

In the post-split `src/ffi/decode.rs`:

```rust
    /// Rank shell-gathered candidates with current language momentum.
    ///
    /// `k` is `i32` rather than `u32` deliberately: unsigned integers become
    /// Kotlin inline value classes that Java cannot call (spec §0.1). A
    /// negative `k` is clamped to zero rather than rejected — asking for a
    /// negative number of results is a caller bug with an obvious harmless
    /// reading, not a condition worth an error path across the FFI.
    pub fn rank(&self, candidates: Vec<FfiRankCandidate>, k: i32) -> Vec<FfiRanked> {
        let cands = candidates.into_iter().map(Into::into).collect();
        let k = usize::try_from(k).unwrap_or(0);
        self.lock()
            .rank_candidates(cands, k)
            .into_iter()
            .map(|r| FfiRanked {
                word: r.word,
                lang: r.lang,
            })
            .collect()
    }
```

`unwrap_or` is not `unwrap` — it is total and allowed under the no-panic lint. In `ffi_types.rs`, change `score: u32` to `score: i32` and its construction site from `score: i as u32` to `score: i32::try_from(i).unwrap_or(i32::MAX)`.

- [ ] **Step 8: Verify, regenerate bindings, verify again**

```bash
cd core && python3 tools/fitness/check.py && cargo test --workspace 2>&1 | tail -5
python3 tools/bindings_check.py --check
```

Expected: fitness 0; tests pass; `bindings_check` **FAILS** with a diff — the exported signature changed, which is exactly what it exists to catch. Regenerate and re-verify:

```bash
python3 tools/bindings_check.py && python3 tools/bindings_check.py --check
```

Expected: second run exits 0. Confirm the unsigned types are gone from the generated Kotlin:

```bash
grep -c 'kotlin\.U\(Byte\|Short\|Int\|Long\)' \
  ../apps/android/ffi-bridge/src/main/kotlin/com/featherkey/ffi/generated/featherkey_core.kt
```

Expected: `0` (was 6). Then fix the Kotlin call sites that passed a `UInt` to `rank`.

- [ ] **Step 9: Add the Gradle step to `ci-local.sh`**

Insert after the `tests` step, using the file's existing `step`/`run` helpers:

```bash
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
```

The `--no-daemon` and in-process flags are required: Gradle daemons hit `EPERM` in the sandbox.

- [ ] **Step 10: Pre-allocate the persistence namespaces**

In `core/crates/contracts/src/lib.rs`, add to `Namespace`:

```rust
    /// User-defined text-replacement rules — shortcut → phrase (sole writer:
    /// `featherkey-text-expansion`, W2/BR-71).
    TextExpansion,
    /// Recently- and frequently-used emoji (sole writer: `featherkey-emoji`,
    /// P0-D/BR-44). Migrated out of the Kotlin SharedPreferences file
    /// `featherkey_emoji`.
    EmojiRecents,
```

and to `as_str`:

```rust
            Namespace::TextExpansion => "text_expansion",
            Namespace::EmojiRecents => "emoji_recents",
```

Add both to the round-trip test list already in that file (near line 247).

- [ ] **Step 11: Add BR-71 and BR-72 to the BRD**

In `BUSINESS_REQUIREMENTS.md` §8.11, append:

```markdown
| BR-71 | The keyboard must support user-defined text replacement: a short shortcut that expands to a longer phrase at a word boundary, editable by the user, and excluded from autocorrect. | S | OBJ-9 |
| BR-72 | Key interactions must support slide-to-select: holding a key and sliding to one of its alternates inserts that alternate on release without a second tap, and sliding from Shift capitalizes a single character. | C | P-10, OBJ-6 |
```

Safe to add ahead of their scenarios: `bdd_check.py` validates scenario→BR only.

- [ ] **Step 12: Document the conventions**

In `ARCHITECTURE.md`, add a section recording (a) the file-ownership rule from spec §7.1, (b) the portable FFI subset from spec §0.1 with the reason, and (c) the UTF-16 offset rule. In `IMPLEMENTATION_PLAN.md` §3.2, add the Kotlin test requirement to the Definition of Done.

- [ ] **Step 13: Run the full gate**

```bash
cd core && python3 tools/codemap.py && bash tools/ci-local.sh
```

Expected: exit 0, now including the Kotlin step.

- [ ] **Step 14: Commit**

```bash
git add -A
git commit -m "build: gate Kotlin file sizes, FFI portability, and the shell tests

Extends the fitness check to apps/android (previously Rust-only, which is how
KeyboardView reached 1290 lines) and adds an unsigned-integer check on the FFI
surface. Converts rank(k) and FfiRanked::score from u32 to i32 — Kotlin's
unsigned inline value classes are effectively uncallable from Java and poorly
supported by uniffi-dart, so the surface was Kotlin-only in practice.

Adds a Gradle test step to ci-local.sh: the local gate ran no Kotlin tests, so
shell-only work had no automated definition of done. Pre-allocates the
TextExpansion and EmojiRecents namespaces and adds BR-71 and BR-72."
```

---

## Task 3 (P0-B): Wire `featherkey-smart-typing`, delete the Kotlin twin

**Parallel with P0-C…P0-F.** Worktree: `ios-parity/p0b-smart-typing`.

The crate is complete, tested, and carries `core/features/smart-typing.feature` (`@BR-48`) — it has simply never been added to `featherkey-core`'s dependencies, so nothing can call it. Meanwhile `TypingRules.AutoCaps` and `TypingRules.PunctuationRules` do the same job in Kotlin.

**⚠ A real behavioural divergence exists between the two implementations.** Resolve it deliberately in Step 1, do not paper over it:

| Input | Kotlin `AutoCaps.shouldCapitalize` | Rust `auto_capitalize` |
|---|---|---|
| `"hello\n"` | `true` (any newline starts a sentence) | `false` (no terminator before the whitespace) |
| `"Hello. "` | `true` | `true` |
| `"hello world "` | `false` | `false` |

The Kotlin behaviour is correct for a text editor — a newline does start a new sentence. The Rust crate is wrong here, and this is a gap to close **in the Rust crate**, per the spec's deletion discipline.

**Files:**
- Modify: `core/crates/smart-typing/src/lib.rs`, `core/crates/featherkey-core/Cargo.toml`
- Create: `core/crates/featherkey-core/src/typing.rs`, `core/crates/featherkey-core/src/ffi/typing.rs`
- Modify: `core/features/smart-typing.feature` (append scenarios)
- Modify: `apps/android/ime-service/.../TypingRules.kt` (delete three objects)
- Create: `apps/ios/FeatherKeyKitTests/SmartTypingTests.swift`

**Interfaces:**
- Consumes: P0-A2's `src/ffi/<area>.rs` convention and portable-type rule.
- Produces on `KeyboardCore`:
  - `fn auto_capitalize(&self, preceding: String) -> bool`
  - `fn double_space_period(&self, preceding: String, typed: String) -> Option<String>`
  - `fn smart_quote(&self, preceding: String, typed: String) -> String`
  - `fn match_case(&self, source: String, target: String) -> String`

  `typed` is `String` not `char`: UniFFI has no `char` type. Take the first character in Rust; an empty string returns the input unchanged.

- [ ] **Step 1: Write the failing test for the newline divergence**

Add to the `tests` module in `core/crates/smart-typing/src/lib.rs`:

```rust
    #[test]
    fn capitalizes_after_a_bare_newline() {
        // A newline ends a sentence in any editor, terminator or not. The
        // Kotlin implementation this crate replaces has always done this;
        // matching it is a precondition for deleting the Kotlin copy.
        assert!(auto_capitalize("hello\n"));
        assert!(auto_capitalize("hello\n\n"));
        assert!(auto_capitalize("hello \n "));
    }

    #[test]
    fn a_space_after_a_word_is_still_mid_sentence() {
        // Guard against over-correcting: only newlines gained this behaviour.
        assert!(!auto_capitalize("hello world "));
    }
```

- [ ] **Step 2: Run to verify it fails**

```bash
cd core && cargo test -p featherkey-smart-typing capitalizes_after_a_bare_newline
```

Expected: FAIL — `assertion failed: auto_capitalize("hello\n")`.

- [ ] **Step 3: Close the gap in `auto_capitalize`**

```rust
#[must_use]
pub fn auto_capitalize(preceding: &str) -> bool {
    let trimmed = preceding.trim_end();
    if trimmed.is_empty() {
        // Start of the field, or nothing but whitespace so far.
        return true;
    }
    // A newline ends a sentence regardless of punctuation: the next line
    // starts fresh. Checked before the terminator rule because the trimmed
    // text hides the newline that was trimmed away.
    if preceding
        .chars()
        .skip(trimmed.chars().count())
        .any(|c| c == '\n')
    {
        return true;
    }
    if trimmed.len() == preceding.len() {
        // No trailing whitespace was trimmed: the caret sits right after a
        // non-space character, so we are still inside a word/sentence.
        return false;
    }
    matches!(
        trimmed.chars().next_back(),
        Some(c) if SENTENCE_TERMINATORS.contains(&c)
    )
}
```

- [ ] **Step 4: Run to verify it passes, and that nothing regressed**

```bash
cd core && cargo test -p featherkey-smart-typing
```

Expected: PASS — the pre-existing `capitalizes_after_a_terminator_and_newline` ("Done.\n") and `does_not_capitalize_after_a_non_terminator_and_space` must both still pass.

- [ ] **Step 5: Add `match_case` to the crate**

`CaseMatch.matchCase`/`matchLeading` are pure string logic and belong beside the other typing rules rather than in the shell. Write the failing tests first:

```rust
    #[test]
    fn match_case_capitalizes_from_a_leading_capital() {
        assert_eq!(match_case("Hel", "hello"), "Hello");
    }

    #[test]
    fn match_case_uppercases_from_an_all_caps_source() {
        assert_eq!(match_case("HELL", "hello"), "HELLO");
    }

    #[test]
    fn match_case_needs_two_cased_chars_before_inferring_all_caps() {
        // A lone sentence-start "I" must complete to "I'm", never "I'M".
        assert_eq!(match_case("I", "i'm"), "I'm");
    }

    #[test]
    fn match_case_leaves_a_lowercase_source_alone() {
        assert_eq!(match_case("hel", "hello"), "hello");
    }

    #[test]
    fn match_case_restores_accents_with_the_leading_capital() {
        assert_eq!(match_case("Tambem", "também"), "Também");
    }
```

Run them (expect FAIL: `cannot find function match_case`), then implement:

```rust
/// `target` recased to match `source`'s casing.
///
/// An all-caps `source` (what caps lock produces — "HELL") gives an all-caps
/// result; otherwise only the leading character follows `source`. Two cased
/// characters are required before all-caps is inferred, so a lone
/// sentence-start "I" still completes to "I'm" rather than "I'M".
#[must_use]
pub fn match_case(source: &str, target: &str) -> String {
    let cased: Vec<char> = source.chars().filter(|c| c.is_alphabetic()).collect();
    if cased.len() >= 2 && cased.iter().all(|c| c.is_uppercase()) {
        return target.to_uppercase();
    }
    match source.chars().next() {
        Some(c) if c.is_uppercase() => {
            let mut out = String::with_capacity(target.len());
            let mut chars = target.chars();
            if let Some(first) = chars.next() {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            }
            out
        }
        _ => target.to_owned(),
    }
}
```

- [ ] **Step 6: Add the BDD scenarios**

Append to `core/features/smart-typing.feature` (do not create a new file):

```gherkin
  @BR-48
  Scenario: A newline starts a new sentence
    Given the text before the caret is "hello\n"
    When the keyboard decides the next letter's case
    Then it capitalizes

  @BR-48
  Scenario: A picked suggestion keeps the word's leading capital
    Given the user typed "Hel"
    When the suggestion "hello" is committed
    Then the committed text is "Hello"
```

- [ ] **Step 7: Wire the crate into the composition root**

Add to `core/crates/featherkey-core/Cargo.toml`:

```toml
featherkey-smart-typing = { path = "../smart-typing" }
```

Create `core/crates/featherkey-core/src/typing.rs`:

```rust
//! Smart-typing use cases: auto-capitalization, the double-space period, smart
//! quotes and case matching.
//!
//! Pure delegation to `featherkey-smart-typing`. The composition root exposes
//! it so both shells share one implementation instead of each carrying its own
//! (the Kotlin `TypingRules` copy this replaces had already drifted on the
//! newline case).

use crate::FeatherKeyCore;

impl FeatherKeyCore {
    /// Should the next character begin a capitalized word?
    #[must_use]
    pub fn auto_capitalize(&self, preceding: &str) -> bool {
        featherkey_smart_typing::auto_capitalize(preceding)
    }

    /// The `". "` replacement for the double-space shortcut, or `None`.
    #[must_use]
    pub fn double_space_period(&self, preceding: &str, typed: char) -> Option<String> {
        featherkey_smart_typing::double_space_period(preceding, typed)
    }

    /// `typed` curled to its typographic form, or returned unchanged.
    #[must_use]
    pub fn smart_quote(&self, preceding: &str, typed: char) -> char {
        featherkey_smart_typing::smart_quote(preceding, typed)
    }

    /// `target` recased to match `source`.
    #[must_use]
    pub fn match_case(&self, source: &str, target: &str) -> String {
        featherkey_smart_typing::match_case(source, target)
    }
}
```

Add `mod typing;` to `lib.rs`.

- [ ] **Step 8: Add the FFI surface**

Create `core/crates/featherkey-core/src/ffi/typing.rs`:

```rust
//! UniFFI surface for the smart-typing rules.
//!
//! `typed` crosses as `String`, not `char`: UniFFI has no char type. An empty
//! string is treated as "no character typed" and yields the identity result,
//! so a shell bug cannot panic the core.

use crate::ffi::KeyboardCore;

#[uniffi::export]
impl KeyboardCore {
    /// Should the next character begin a capitalized word?
    pub fn auto_capitalize(&self, preceding: String) -> bool {
        self.lock().auto_capitalize(&preceding)
    }

    /// The `". "` replacement for the double-space shortcut, or `None`.
    pub fn double_space_period(&self, preceding: String, typed: String) -> Option<String> {
        let ch = typed.chars().next()?;
        self.lock().double_space_period(&preceding, ch)
    }

    /// `typed` curled to its typographic form, or returned unchanged.
    pub fn smart_quote(&self, preceding: String, typed: String) -> String {
        match typed.chars().next() {
            Some(ch) => self.lock().smart_quote(&preceding, ch).to_string(),
            None => typed,
        }
    }

    /// `target` recased to match `source`'s casing.
    pub fn match_case(&self, source: String, target: String) -> String {
        self.lock().match_case(&source, &target)
    }
}
```

Add `mod typing;` to `src/ffi.rs`.

- [ ] **Step 9: Regenerate bindings and verify**

```bash
cd core && cargo test --workspace 2>&1 | tail -5
python3 tools/bindings_check.py && python3 tools/bindings_check.py --check
python3 tools/fitness/check.py
```

Expected: tests pass; bindings regenerate then verify clean; fitness 0 (no unsigned types were introduced).

- [ ] **Step 10: Write the parity test before deleting any Kotlin**

Create `apps/android/ime-service/src/test/kotlin/com/featherkey/ime/SmartTypingParityTest.kt`. Use the **existing Kotlin tests' own cases as the oracle** — copy the assertions from the current `TypingRules` test file and re-point them at the bridge. Every case the Kotlin implementation passed, the Rust path must pass.

Where the two genuinely differ (the newline case), assert the **Rust** behaviour and note in a comment that it was the divergence resolved in Step 3.

- [ ] **Step 11: Delete the Kotlin duplicates**

Only now. Remove `object AutoCaps`, `object PunctuationRules` and `object CaseMatch` from `TypingRules.kt`, and re-point their call sites at the bridge.

**Keep `AutoCaps.isCapitalizableTextField` and the `declaredCapsMode` handling in Kotlin** — they read Android `InputType` constants and `getCursorCapsMode`, which are genuinely platform data. The Kotlin side becomes: *is this a capitalizable field, and does the editor already ask for caps?* → if undecided, ask the core. `FieldLayout`, `EnterKey`, `TapDisambiguator`, `SuggestionStrip` and `GraphemeDeletion` stay in Kotlin for now; they are not part of BR-48.

- [ ] **Step 12: Add the Swift smoke test**

Create `apps/ios/FeatherKeyKitTests/SmartTypingTests.swift`:

```swift
import XCTest
@testable import FeatherKeyKit

/// Proves the smart-typing FFI surface round-trips from Swift.
/// The iOS keyboard UI is deliberately untouched this cycle; this test exists
/// so the surface cannot quietly become Kotlin-only.
final class SmartTypingTests: XCTestCase {

    func testAutoCapitalizeAtSentenceStart() throws {
        let core = try makeTestCore()
        XCTAssertTrue(core.autoCapitalize(preceding: ""))
        XCTAssertTrue(core.autoCapitalize(preceding: "Hello. "))
        XCTAssertTrue(core.autoCapitalize(preceding: "hello\n"))
        XCTAssertFalse(core.autoCapitalize(preceding: "hello wor"))
    }

    func testDoubleSpacePeriod() throws {
        let core = try makeTestCore()
        XCTAssertEqual(core.doubleSpacePeriod(preceding: "hello ", typed: " "), ". ")
        XCTAssertNil(core.doubleSpacePeriod(preceding: "hello", typed: " "))
    }

    func testSmartQuoteCurlsByContext() throws {
        let core = try makeTestCore()
        XCTAssertEqual(core.smartQuote(preceding: "", typed: "\""), "\u{201C}")
        XCTAssertEqual(core.smartQuote(preceding: "bye", typed: "\""), "\u{201D}")
    }

    func testMatchCase() throws {
        let core = try makeTestCore()
        XCTAssertEqual(core.matchCase(source: "Hel", target: "hello"), "Hello")
        XCTAssertEqual(core.matchCase(source: "HELL", target: "hello"), "HELLO")
    }
}
```

Reuse the existing `makeTestCore()` helper from `CoreKeyboardEngineTests.swift`; if it is private there, lift it into a shared `TestCore.swift` in the same target.

- [ ] **Step 13: Run the full gate**

```bash
cd core && python3 tools/codemap.py && bash tools/ci-local.sh
```

Expected: exit 0, including the Kotlin step from P0-A2.

- [ ] **Step 14: Commit**

```bash
git add -A
git commit -m "feat(core): wire smart-typing into the core, drop the Kotlin twin

featherkey-smart-typing was complete, tested and BR-48-traced but absent from
featherkey-core's dependencies, so nothing could call it — while TypingRules
did the same job in Kotlin. The two had already drifted: Kotlin capitalized
after any newline, Rust did not. Closes that gap in Rust, adds match_case,
exposes all four rules over the FFI, and deletes the Kotlin copies behind a
parity test built from their own cases.

InputType inspection and getCursorCapsMode stay in Kotlin — genuinely
platform data."
```

---

## Task 4 (P0-C): Wire `featherkey-editing`

**Parallel with P0-B, P0-D…P0-F.** Worktree: `ios-parity/p0c-editing`.

No UI in this task — W5 builds the trackpad and selection toolbar on top. This task makes the crate reachable and, critically, decides the offset contract.

**The offset contract is the whole design problem.** `featherkey-editing` takes byte offsets into a Rust `&str`. Kotlin `CharSequence` and Swift `NSRange` are UTF-16. Passing byte offsets across would make every shell convert, differently, and get emoji wrong. So the FFI speaks UTF-16 code units and converts inside Rust — once.

**Files:**
- Create: `core/crates/featherkey-core/src/editing_api.rs`, `core/crates/featherkey-core/src/ffi/editing.rs`
- Modify: `core/crates/featherkey-core/Cargo.toml`, `src/lib.rs`, `src/ffi.rs`
- Modify: `core/features/editing.feature` (append)
- Create: `apps/ios/FeatherKeyKitTests/EditingTests.swift`

**Interfaces:**
- Produces on `KeyboardCore`, all offsets in **UTF-16 code units**:
  - `fn cursor_left(&self, text: String, idx: i32) -> Result<i32, FfiError>`
  - `fn cursor_right(&self, text: String, idx: i32) -> Result<i32, FfiError>`
  - `fn cursor_word_left(&self, text: String, idx: i32) -> Result<i32, FfiError>`
  - `fn cursor_word_right(&self, text: String, idx: i32) -> Result<i32, FfiError>`
  - `fn select_word_at(&self, text: String, idx: i32) -> Result<FfiSelection, FfiError>`
  - `record FfiSelection { start: i32, end: i32 }`

- [ ] **Step 1: Write the failing test for UTF-16 ↔ byte conversion**

Create `core/crates/featherkey-core/src/editing_api.rs` with its test module first:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_offsets_are_identical_in_both_encodings() {
        assert_eq!(utf16_to_byte("hello", 3), Some(3));
        assert_eq!(byte_to_utf16("hello", 3), Some(3));
    }

    #[test]
    fn a_multibyte_char_shifts_byte_offsets_but_not_utf16_ones() {
        // "café" — é is 2 bytes in UTF-8, 1 UTF-16 code unit.
        assert_eq!(utf16_to_byte("café", 4), Some(5));
        assert_eq!(byte_to_utf16("café", 5), Some(4));
    }

    #[test]
    fn an_emoji_is_two_utf16_units_and_four_bytes() {
        // "a🎹b" — the piano is a surrogate pair in UTF-16, 4 bytes in UTF-8.
        assert_eq!(utf16_to_byte("a🎹b", 3), Some(5));
        assert_eq!(byte_to_utf16("a🎹b", 5), Some(3));
    }

    #[test]
    fn an_offset_inside_a_surrogate_pair_is_rejected() {
        // Index 2 splits the piano's surrogate pair — there is no byte offset
        // that means it, so return None rather than guess.
        assert_eq!(utf16_to_byte("a🎹b", 2), None);
    }

    #[test]
    fn an_out_of_range_offset_is_rejected() {
        assert_eq!(utf16_to_byte("hi", 99), None);
        assert_eq!(byte_to_utf16("hi", 99), None);
    }

    #[test]
    fn the_end_offset_is_valid() {
        assert_eq!(utf16_to_byte("hi", 2), Some(2));
        assert_eq!(byte_to_utf16("hi", 2), Some(2));
    }
}
```

- [ ] **Step 2: Run to verify it fails**

```bash
cd core && cargo test -p featherkey-core editing_api
```

Expected: FAIL — `cannot find function utf16_to_byte`.

- [ ] **Step 3: Implement the conversion and the delegating methods**

At the top of `editing_api.rs`:

```rust
//! Cursor-movement and selection use cases.
//!
//! # The offset contract
//! `featherkey-editing` works in **byte** offsets into a Rust `&str`. Both
//! shells work in **UTF-16 code units** — Kotlin's `CharSequence` and Swift's
//! `NSRange`/`UITextInput` are UTF-16 at the editor boundary. Converting in
//! each shell would mean two implementations of the same fiddly rule, and the
//! one that drifts would corrupt emoji. So the FFI speaks UTF-16 and converts
//! here, once, for every shell.
//!
//! An offset that falls inside a surrogate pair has no byte equivalent and is
//! rejected as a value rather than guessed at.

use crate::FeatherKeyCore;

/// The byte offset corresponding to UTF-16 code-unit offset `u16_idx`, or
/// `None` if it is out of range or splits a surrogate pair.
pub(crate) fn utf16_to_byte(text: &str, u16_idx: usize) -> Option<usize> {
    if u16_idx == 0 {
        return Some(0);
    }
    let mut units = 0usize;
    for (byte_idx, ch) in text.char_indices() {
        if units == u16_idx {
            return Some(byte_idx);
        }
        units += ch.len_utf16();
    }
    (units == u16_idx).then_some(text.len())
}

/// The UTF-16 code-unit offset corresponding to byte offset `byte_idx`, or
/// `None` if it is out of range or not a character boundary.
pub(crate) fn byte_to_utf16(text: &str, byte_idx: usize) -> Option<usize> {
    if byte_idx > text.len() || !text.is_char_boundary(byte_idx) {
        return None;
    }
    Some(text[..byte_idx].chars().map(char::len_utf16).sum())
}

impl FeatherKeyCore {
    /// One grapheme left of `idx`, in UTF-16 offsets.
    ///
    /// # Errors
    /// [`featherkey_editing::EditError`] if `idx` is not a valid position.
    pub fn cursor_left(
        &self,
        text: &str,
        idx: usize,
    ) -> Result<usize, featherkey_editing::EditError> {
        let b = utf16_to_byte(text, idx).ok_or(featherkey_editing::EditError::OutOfBounds)?;
        let moved = featherkey_editing::move_left(text, b)?;
        byte_to_utf16(text, moved).ok_or(featherkey_editing::EditError::OutOfBounds)
    }
}
```

Repeat the same three-line shape for `cursor_right` (`move_right`), `cursor_word_left` (`word_left`), `cursor_word_right` (`word_right`), and `select_word_at` (`select_word`, returning a converted `(usize, usize)`).

Check the actual `EditError` variant name first — `grep -n 'pub enum EditError' -A 8 core/crates/editing/src/error.rs` — and use whatever it is rather than the `OutOfBounds` assumed here.

- [ ] **Step 4: Run to verify it passes**

```bash
cd core && cargo test -p featherkey-core editing_api
```

Expected: PASS, 6 tests.

- [ ] **Step 5: Add the FFI surface with `i32` offsets**

Create `core/crates/featherkey-core/src/ffi/editing.rs`. Every offset is `i32` per the portable subset; convert with `usize::try_from(idx).map_err(|_| FfiError::…)` so a negative offset is an error value, never a panic. Define:

```rust
/// A text selection in UTF-16 code-unit offsets, half-open `[start, end)`.
#[derive(uniffi::Record)]
pub struct FfiSelection {
    pub start: i32,
    pub end: i32,
}
```

- [ ] **Step 6: Add the BDD scenarios**

Append to `core/features/editing.feature`:

```gherkin
  @BR-49
  Scenario: Moving left over an emoji clears the whole character
    Given the text is "a🎹b" and the caret is at UTF-16 offset 3
    When the cursor moves one position left
    Then the caret is at UTF-16 offset 1

  @BR-49
  Scenario: Selecting a word from inside it takes the whole word
    Given the text is "hello world" and the caret is at UTF-16 offset 8
    When the word at the caret is selected
    Then the selection is UTF-16 offsets 6 to 11
```

- [ ] **Step 7: Regenerate bindings, add the Swift smoke test, run the gate**

Create `apps/ios/FeatherKeyKitTests/EditingTests.swift` asserting the emoji case specifically — it is the one that proves the offset contract rather than merely exercising it.

```bash
cd core && python3 tools/bindings_check.py && python3 tools/codemap.py && bash tools/ci-local.sh
```

Expected: exit 0.

- [ ] **Step 8: Commit**

```bash
git add -A
git commit -m "feat(core): expose cursor movement and word selection over the FFI

featherkey-editing was complete and BR-49-traced but unreachable from any
shell. Exposes move/word/select behind a UTF-16 code-unit offset contract:
the crate works in Rust byte offsets, both shells work in UTF-16, and
converting once in Rust avoids two drifting implementations that would
corrupt emoji. Offsets splitting a surrogate pair are rejected as values.

No UI — W5 builds the trackpad and selection toolbar on this."
```

---

## Task 5 (P0-D): New `featherkey-emoji` crate

**Parallel.** Worktree: `ios-parity/p0d-emoji`.

Migrates `EmojiData.kt` (135 lines, categories + catalog) and `EmojiRecents.kt` (40 lines) into Rust. Search, skin-tone variants and word↔emoji are **not** in this task — they are W4.

**⚠ Data migration is an acceptance criterion, not an implementation detail.** `EmojiRecents.kt` stores a newline-joined, deduped, 30-capped list in plain `SharedPreferences` under file `featherkey_emoji`, key `recents`. Moving the model into the encrypted store without carrying that list across silently destroys every user's recents on upgrade. `LegacyMigration.kt` is the precedent to follow.

**Files:**
- Create: `core/crates/emoji/` (`Cargo.toml`, `README.md`, `src/lib.rs`, `src/catalog.rs`, `src/recents.rs`)
- Create: `core/crates/featherkey-core/src/emoji_api.rs`, `src/ffi/emoji.rs`
- Create: `core/features/emoji.feature`
- Modify: `core/Cargo.toml` (workspace members), `featherkey-core/Cargo.toml`
- Delete: `apps/android/keyboard-view/.../EmojiData.kt`, `apps/android/platform-services/.../EmojiRecents.kt`
- Create: `apps/android/ime-service/.../EmojiRecentsMigration.kt`
- Create: `apps/ios/FeatherKeyKitTests/EmojiTests.swift`

**Interfaces:**
- Consumes: `Namespace::EmojiRecents` from P0-A2.
- Produces on `KeyboardCore`:
  - `fn emoji_categories(&self) -> Vec<FfiEmojiCategory>` where `record FfiEmojiCategory { tab_glyph: String, emojis: Vec<String> }`
  - `fn emoji_recents(&self) -> Vec<String>`
  - `fn record_emoji_use(&self, emoji: String)`
  - `fn import_emoji_recents(&self, recents: Vec<String>)` — the one-time migration, set-semantics, idempotent

- [ ] **Step 1: Consult CODEMAP before creating the crate**

```bash
grep -n 'Emoji' CODEMAP.md
```

Expected: no Rust hits (the only emoji code today is Kotlin). If something exists, extend it rather than creating a crate.

- [ ] **Step 2: Write the failing tests for the recents model**

The recents model is the part with real behaviour. Create `core/crates/emoji/src/recents.rs` with its tests first:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_model_is_empty() {
        assert!(Recents::new().list().is_empty());
    }

    #[test]
    fn the_most_recent_emoji_leads() {
        let mut r = Recents::new();
        r.record("😀");
        r.record("🎹");
        assert_eq!(r.list(), vec!["🎹", "😀"]);
    }

    #[test]
    fn recording_an_existing_emoji_moves_it_to_the_front_without_duplicating() {
        let mut r = Recents::new();
        r.record("😀");
        r.record("🎹");
        r.record("😀");
        assert_eq!(r.list(), vec!["😀", "🎹"]);
    }

    #[test]
    fn the_list_is_capped() {
        let mut r = Recents::new();
        for i in 0..(MAX_RECENTS + 10) {
            r.record(&format!("e{i}"));
        }
        assert_eq!(r.list().len(), MAX_RECENTS);
    }

    #[test]
    fn an_empty_emoji_is_ignored() {
        let mut r = Recents::new();
        r.record("");
        assert!(r.list().is_empty());
    }

    #[test]
    fn import_is_idempotent_and_preserves_order() {
        // The migration from SharedPreferences must be safe to run twice —
        // an interrupted upgrade must not double the list.
        let mut r = Recents::new();
        r.import(vec!["😀".into(), "🎹".into()]);
        r.import(vec!["😀".into(), "🎹".into()]);
        assert_eq!(r.list(), vec!["😀", "🎹"]);
    }

    #[test]
    fn import_does_not_clobber_newer_local_use() {
        let mut r = Recents::new();
        r.record("🎹");
        r.import(vec!["😀".into()]);
        assert_eq!(r.list(), vec!["🎹", "😀"]);
    }
}
```

- [ ] **Step 3: Run to verify they fail, then implement**

```bash
cd core && cargo test -p featherkey-emoji
```

Expected: FAIL to compile — the crate does not exist yet. Create it (`layer = "domain"` in `[package.metadata.featherkey]`, a `README.md` stating its one job, `MAX_RECENTS = 30` matching the Kotlin cap), implement `Recents`, and re-run until green.

Persist via the `SecureStore` port under `Namespace::EmojiRecents`, following the `Corrections::load`/`persist` shape already in `core/crates/corrections/src/lib.rs`.

- [ ] **Step 4: Port the catalog**

Move the category and emoji lists from `EmojiData.kt` into `core/crates/emoji/src/catalog.rs` verbatim — same categories, same order, same tab glyphs. This is data movement; a test asserting each category is non-empty and the total count matches the Kotlin file is sufficient.

- [ ] **Step 5: Wire into the core and add the FFI surface**

Follow the P0-B pattern: `emoji_api.rs` for the `impl FeatherKeyCore` block, `ffi/emoji.rs` for the UniFFI block, `mod` lines in `lib.rs` and `ffi.rs`, dependency lines in both `Cargo.toml` files.

- [ ] **Step 6: Write the migration, and test it against the real preferences format**

Create `apps/android/ime-service/src/main/kotlin/com/featherkey/ime/EmojiRecentsMigration.kt`. It reads the `featherkey_emoji` SharedPreferences file, key `recents`, splits on `\n`, filters empties (exactly the format `EmojiRecents.list()` wrote), calls `importEmojiRecents`, and then marks itself done so it runs once.

Write its test first, asserting that a preferences file containing `"😀\n🎹"` results in those two emoji in that order on the Rust side, and that running the migration twice does not duplicate them.

- [ ] **Step 7: Delete the Kotlin copies**

Only after Step 6 passes. Delete `EmojiData.kt` and `EmojiRecents.kt`; re-point the emoji page at `emojiCategories()` and `emojiRecents()`.

- [ ] **Step 8: BDD, Swift smoke test, full gate, commit**

Create `core/features/emoji.feature` with `@BR-44` scenarios for recents ordering and the migration. Create `apps/ios/FeatherKeyKitTests/EmojiTests.swift`. Then:

```bash
cd core && python3 tools/bindings_check.py && python3 tools/codemap.py && bash tools/ci-local.sh
```

```bash
git add -A
git commit -m "feat(emoji): move the emoji catalog and recents into a Rust crate

EmojiData and EmojiRecents were Kotlin-only, so an iOS emoji page would have
re-implemented both by hand. Moves the catalog, categories and the
recents/frequency model into featherkey-emoji, persisted encrypted under
Namespace::EmojiRecents.

Carries the existing SharedPreferences recents across on first run — the
list lived in plain prefs (featherkey_emoji/recents, newline-joined, capped
at 30) and would otherwise have been silently destroyed on upgrade. The
import is idempotent, so an interrupted migration cannot double it.

Search, skin-tone variants and word-to-emoji are W4, not this task."
```

---

## Task 6 (P0-E): New `featherkey-keymap` crate

**Parallel.** Worktree: `ios-parity/p0e-keymap`.

Migrates `Accents.kt` (115 lines) into Rust: per-language long-press alternates, currency variants, dash and quotation variants. Becomes the single source for both the long-press popup and W9's slide-to-select.

**⚠ Preserve the per-language ordering.** `Accents.variantsFor(base, langs)` orders variants by the active languages — a fix made after Tier 1 and verified on-device. The Kotlin tests encode that ordering; they are the parity oracle.

**Files:**
- Create: `core/crates/keymap/` (`Cargo.toml`, `README.md`, `src/lib.rs`)
- Create: `core/crates/featherkey-core/src/keymap_api.rs`, `src/ffi/keymap.rs`
- Modify: `core/Cargo.toml` (workspace members), `core/crates/featherkey-core/Cargo.toml` (dependency), `src/lib.rs` + `src/ffi.rs` (`mod` lines)
- Create: `core/features/keymap.feature`
- Delete: `apps/android/keyboard-view/.../Accents.kt`
- Create: `apps/ios/FeatherKeyKitTests/KeymapTests.swift`

**Interfaces:**
- Produces on `KeyboardCore`: `fn alternates_for(&self, base: String) -> Vec<String>` — ordered by the core's *active languages*, which the core already knows, so the shell no longer passes them in.

- [ ] **Step 1: Read the oracle before writing anything**

```bash
cat apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/Accents.kt
ls apps/android/keyboard-view/src/test/kotlin/com/featherkey/keyboard/
```

Every case in the existing Accents test file must appear in the Rust tests.

- [ ] **Step 2: Write the failing tests**

In `core/crates/keymap/src/lib.rs`, covering at minimum: `e` → the é/è/ê/ë set; `a` → à/á/â/ä/å; `n` → ñ/ń; `o` → ò/ó/ô/ö/ø; `$` → €/£/¥; `-` → the dash variants; `'` → the typographic quotes; a base with no alternates → empty; and **the ordering test** — that a French-primary active set puts é before ë, and a German-primary set puts ä before â.

- [ ] **Step 3: Run to verify they fail, then implement**

```bash
cd core && cargo test -p featherkey-keymap
```

Expected: FAIL to compile. Create the crate (`layer = "domain"`, README stating its one job), port the tables from `Accents.kt`, implement the language-ordered lookup, re-run until green.

- [ ] **Step 4: Wire into the core, add the FFI surface, add BDD**

Follow the P0-B pattern. `core/features/keymap.feature` with `@BR-72` and `@BR-18` scenarios.

- [ ] **Step 5: Parity test, then delete `Accents.kt`**

Port the existing Kotlin Accents test cases against the bridge; only when they pass, delete `Accents.kt` and re-point `AccentSession` at `alternatesFor()`. `AccentSession.kt` itself stays — it is popup UI state, genuinely platform.

- [ ] **Step 6: Swift smoke test, full gate, commit**

```bash
cd core && python3 tools/bindings_check.py && python3 tools/codemap.py && bash tools/ci-local.sh
```

```bash
git add -A
git commit -m "feat(keymap): move long-press alternates into a Rust crate

Accents.kt held the per-language accent, currency, dash and quote variants in
Kotlin, so iOS would have re-typed the same tables. Moves them into
featherkey-keymap, which orders variants by the core's active languages —
preserving the post-Tier-1 ordering fix, asserted from the Kotlin tests'
own cases before the Kotlin file was deleted.

Becomes the single source for both the long-press popup and W9's
slide-to-select. AccentSession stays in Kotlin: it is popup UI state."
```

---

## Task 7 (P0-F): Wire `featherkey-diagnostics`

**Parallel.** Worktree: `ios-parity/p0f-diagnostics`.

The smallest task. `featherkey-diagnostics` is complete, tested and traced by `core/features/diagnostics.feature` (`@BR-60`), but unreachable. Opt-in, default **off** — BR-21 and BR-61 require that recording is content-free and consented.

**Files:**
- Create: `core/crates/featherkey-core/src/diagnostics_api.rs`, `src/ffi/diagnostics.rs`
- Modify: `core/crates/featherkey-core/Cargo.toml`, `src/lib.rs`, `src/ffi.rs`
- Modify: `core/features/diagnostics.feature` (append)
- Create: `apps/ios/FeatherKeyKitTests/DiagnosticsTests.swift`

**Interfaces:**
- `Diagnostics<C: Clock>` needs a `Clock`. The core has no clock today — use the `Clock` port already in `featherkey-contracts` and supply a simple system-time implementation in the composition root. Do **not** add a `chrono` dependency; BR-65 limits third-party dependencies.
- Produces on `KeyboardCore`:
  - `fn set_diagnostics_enabled(&self, enabled: bool)` — default `false`
  - `fn diagnostics_snapshot(&self) -> Vec<FfiDiagnosticEvent>` where `record FfiDiagnosticEvent { code: String, at_millis: i64 }`

  `at_millis` is `i64`, not `u64` — portable subset.

- [ ] **Step 1: Write the failing test for the default-off invariant**

```rust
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
```

- [ ] **Step 2: Run to verify it fails, then implement**

```bash
cd core && cargo test -p featherkey-core diagnostics
```

Expected: FAIL — `no method named set_diagnostics_enabled`. Implement `diagnostics_api.rs`, holding `Option<Diagnostics<SystemClock>>` on the core (`None` = disabled, which makes "disabling clears the buffer" fall out of the type rather than needing a separate rule).

- [ ] **Step 3: Add recording sites**

The crate already defines exactly the vocabulary needed — do not invent codes. The variants are `Startup`, `LayoutSwitched`, `DecodeError`, `StoreWriteFailed`, `StoreReadFailed`, `SensitiveFieldSuppressed`, `ClipboardExpired`. Map them to the seams that already know the event happened:

| Code | Recording site |
|---|---|
| `Startup` | `KeyboardCore::open`, after `restore` |
| `DecodeError` | `FeatherKeyCore::decode`, on the error branch |
| `StoreWriteFailed` | `persist`, on a `StoreError` |
| `StoreReadFailed` | `restore`, on a `StoreError` |
| `LayoutSwitched` | `use_alpha_layout` / `use_numeric_layout` / `use_symbols_layout` |
| `SensitiveFieldSuppressed` | the BR-26 gate in `learn_word` / `observe_tap`, when it suppresses |
| `ClipboardExpired` | left unused this phase — W6 owns the clipboard |

The type is the proof of content-freedom: `DiagnosticEvent` is `#[derive(Copy)]` and holds only a code and a millisecond timestamp, so no owned text *can* live in it. Never add a variant carrying a word, a character, or a coordinate.

- [ ] **Step 4: FFI surface, BDD, Swift smoke test, full gate, commit**

Append `@BR-60`/`@BR-61` scenarios to `core/features/diagnostics.feature` covering default-off and clear-on-withdraw.

```bash
cd core && python3 tools/bindings_check.py && python3 tools/codemap.py && bash tools/ci-local.sh
```

```bash
git add -A
git commit -m "feat(core): wire the diagnostics ring buffer, opt-in and default off

featherkey-diagnostics was complete and BR-60-traced but unreachable.
Records content-free codes at the three seams that already know something
failed. Default off per BR-21; disabling clears the buffer rather than
merely stopping recording, since BR-22 requires consent to be withdrawable."
```

---

---

## Task 8 (P0-A3): Partition the Kotlin seams

**Deferred out of Task 1 by the requester.** This task blocks **Phase 1**, not
Phase 0 — P0-B…P0-F touch none of these files. Schedule it after Phase 0 merges
and before any Phase 1 workstream branches, because eight of the thirteen add a
settings surface and several add input handling.

### ⚠️ Read this before starting: this task is not covered by tests

The Rust split in Task 1 was guarded by 676 tests. **This one is not.** The 13
existing Kotlin test files are:

- `:ime-service` — `CorrectionDetectorTest`, `DiacriticsTest`, `GestureDecoderTest`, `GestureGeometryTest`, `LegacyMigrationTest`, `TypingRulesTest`, `VocabularyAccentTest`
- `:keyboard-view` — `AccentSessionTest`, `AccentsTest`, `DialpadTest`, `KeyRepeatTest`, `KeyboardGeometryTest`, `ShiftKeyTest`
- `:settings-ui` — **no test directory exists at all**

Every one covers a small pure helper *previously extracted* from the god-files.
**None covers `FeatherKeyImeService`, `KeyboardView` or `SettingsActivity` —
precisely the three files this task splits.** They cannot be unit-tested as they
stand: they extend `InputMethodService`, `View` and `ComponentActivity`, and this
project uses neither Robolectric nor instrumented tests.

Three consequences:

1. **The compiler is the only automatic check.** Treat a successful build as
   necessary, not sufficient.
2. **A device smoke test is a required exit criterion**, not a nicety: install
   the debug APK, type a sentence, swipe a word, switch to the numbers page,
   long-press an accent, open settings and change a language.
3. **Prefer extraction that produces testable units.** The 13 tests above exist
   because someone previously pulled pure logic out of these same files. Do the
   same: where a handler's logic can be a pure function of its inputs, make it
   one and write a test in the same step — turning an unguarded refactor into a
   net coverage gain. Where it genuinely cannot (anything touching
   `InputConnection`, `Canvas` or the `View` lifecycle), move it verbatim and
   lean on the smoke test.

`EditorDecoration` (Steps 1–4 below) is the worked example of consequence 3: it
is pure by construction, so it ships with six tests. It is also the only part of
this task Phase 1 strictly requires — if you need to land something early, land
that, since it is additive and fully tested rather than a refactor.

**Files:**
- Create: `apps/android/ime-service/.../EditorDecoration.kt` + its test
- Create: `apps/android/ime-service/.../input/` (handlers)
- Create: `apps/android/keyboard-view/.../render/` (renderers)
- Create: `apps/android/settings-ui/.../sections/` + `SettingsRegistry.kt`

**Interfaces:**
- Consumes: nothing from Phase 0 — this task is independent of P0-A1…P0-F.
- Produces: `EditorDecoration` (API in Step 3), consumed by W1 and W8; the
  settings registry, consumed by eight Phase 1 workstreams.

- [ ] **Step 1: Write the failing test for `EditorDecoration`**

This is the one genuinely new seam. Without it, W1 (inline prediction) and W8 (correction underline) both introduce `setComposingText` independently and fight at runtime — `setComposingText` appears nowhere in `apps/android` today.

Create `apps/android/ime-service/src/test/kotlin/com/featherkey/ime/EditorDecorationTest.kt`:

```kotlin
package com.featherkey.ime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class EditorDecorationTest {

    @Test
    fun `no decoration yields no composing text`() {
        val d = EditorDecoration()
        assertNull(d.resolve())
    }

    @Test
    fun `an inline prediction composes the completion suffix`() {
        val d = EditorDecoration()
        d.setInlinePrediction("hello", "hel")
        assertEquals(Decoration.Inline("lo"), d.resolve())
    }

    @Test
    fun `a correction underline wins over an inline prediction`() {
        // Precedence is not arbitrary: a correction has already changed the
        // user's text, so it must stay visible. A prediction is only an offer.
        val d = EditorDecoration()
        d.setInlinePrediction("hello", "hel")
        d.setCorrectionUnderline("teh", "the")
        assertEquals(Decoration.Underline("the", "teh"), d.resolve())
    }

    @Test
    fun `clearing the correction restores the pending prediction`() {
        val d = EditorDecoration()
        d.setInlinePrediction("hello", "hel")
        d.setCorrectionUnderline("teh", "the")
        d.clearCorrection()
        assertEquals(Decoration.Inline("lo"), d.resolve())
    }

    @Test
    fun `a prediction that does not extend the prefix is rejected`() {
        val d = EditorDecoration()
        d.setInlinePrediction("world", "hel")
        assertNull(d.resolve())
    }

    @Test
    fun `an active swipe span suppresses all decoration`() {
        // A swiped word is already an atomic span; layering a composing region
        // over it is what produced the double-delete bug the atomic-span
        // tracking exists to prevent.
        val d = EditorDecoration()
        d.setInlinePrediction("hello", "hel")
        d.setSwipeSpanActive(true)
        assertNull(d.resolve())
    }
}
```

- [ ] **Step 2: Run the test to verify it fails**

```bash
# NOTE: `:ime-service:test` is an Android *lifecycle* task and rejects
# `--tests` ("Unknown command-line option"). The runnable task is the variant
# one. Verified 2026-08-13.
cd apps/android && ./gradlew :ime-service:testDebugUnitTest --no-daemon \
  -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false \
  --tests '*EditorDecorationTest*'
```

Expected: FAIL — `Unresolved reference: EditorDecoration`.

- [ ] **Step 3: Implement `EditorDecoration`**

Create `apps/android/ime-service/src/main/kotlin/com/featherkey/ime/EditorDecoration.kt`:

```kotlin
package com.featherkey.ime

/*
 * The sole owner of the editor's decoration state — composing region and spans.
 *
 * Two features want to decorate the text at once: an inline prediction (gray
 * completion, W1) and a correction underline (W8). Both are implemented with
 * setComposingText and both would otherwise call it directly, so the last
 * writer would silently win. This class centralises the decision and states
 * the precedence explicitly, so the IME service has exactly one place that
 * touches the composing region.
 *
 * Pure: it decides *what* the decoration should be. Applying it to the live
 * InputConnection is the service's job, so this stays unit-testable off-device.
 */

/** What the editor should currently be showing beyond committed text. */
sealed interface Decoration {
    /** A gray completion [suffix] appended after the caret, accepted with Space. */
    data class Inline(val suffix: String) : Decoration

    /** [corrected] is shown underlined; [original] is what a revert restores. */
    data class Underline(val corrected: String, val original: String) : Decoration
}

class EditorDecoration {

    private var inlineWord: String? = null
    private var inlinePrefix: String = ""
    private var correction: Decoration.Underline? = null
    private var swipeSpanActive: Boolean = false

    /** Offer [word] as the completion of the typed [prefix]. */
    fun setInlinePrediction(word: String, prefix: String) {
        inlineWord = word
        inlinePrefix = prefix
    }

    /** Drop any pending inline prediction (the user typed on, or accepted it). */
    fun clearInlinePrediction() {
        inlineWord = null
        inlinePrefix = ""
    }

    /** Show [corrected] underlined, remembering [original] for a revert. */
    fun setCorrectionUnderline(original: String, corrected: String) {
        correction = Decoration.Underline(corrected = corrected, original = original)
    }

    /** Drop the correction underline (reverted, or the user moved on). */
    fun clearCorrection() {
        correction = null
    }

    /** Whether a swiped word currently occupies an atomic span. */
    fun setSwipeSpanActive(active: Boolean) {
        swipeSpanActive = active
    }

    /**
     * The decoration to apply right now, or null for none.
     *
     * Precedence, highest first:
     *  1. A live swipe span suppresses everything — the swiped word is already
     *     an atomic unit and a composing region over it breaks whole-word delete.
     *  2. A correction underline — it has already changed the user's text, so it
     *     must remain visible and revertible.
     *  3. An inline prediction — only an offer, so it yields to anything real.
     */
    fun resolve(): Decoration? {
        if (swipeSpanActive) return null
        correction?.let { return it }
        val word = inlineWord ?: return null
        if (!word.startsWith(inlinePrefix) || word.length == inlinePrefix.length) return null
        return Decoration.Inline(word.substring(inlinePrefix.length))
    }
}
```

- [ ] **Step 4: Run the test to verify it passes**

```bash
# NOTE: `:ime-service:test` is an Android *lifecycle* task and rejects
# `--tests` ("Unknown command-line option"). The runnable task is the variant
# one. Verified 2026-08-13.
cd apps/android && ./gradlew :ime-service:testDebugUnitTest --no-daemon \
  -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false \
  --tests '*EditorDecorationTest*'
```

Expected: PASS, 6 tests.

- [ ] **Step 5: Split `FeatherKeyImeService.kt` (1124 lines)**

> **Revised 2026-08-13, before dispatch.** The four handlers this step originally
> named extract **263 lines** (measured, not estimated: GestureHandler 135,
> LearningHandler 51, FieldHandler 42, TouchHandler 35). That leaves the service
> at **861 lines — still 361 over `MAX_FILE_LINES`**, so the original step could
> only *lower* the grandfathered ceiling, never remove it, and Phase 1 would
> inherit a file it still cannot safely share. The step below extracts the four
> seams the original missed, the largest of which is the text-commit engine —
> which is also precisely where W8's correction underline has to land.

Extract into `apps/android/ime-service/src/main/kotlin/com/featherkey/ime/input/`, moving methods verbatim. Every symbol named here was verified present in the file before this step was written:

| File | Methods | ~lines |
|---|---|---|
| `GestureHandler.kt` | `handleGesture`, `swipedWordIsSpaced`, `shiftedCenters`, `spaceHint` | 135 |
| `CommitEngine.kt` | `boundary`, `maybeDoubleSpacePeriod`, `accentUpgrade`, `properCase`, `precedingIsSentenceStart`, `correctedWord`, `backspace`, `flushWord`, `commitSuggestion` | ~280 |
| `KeyHandler.kt` | `handleFunction`, `handleChar`, `handleEmoji`, `refreshEmojiState` | ~80 |
| `TouchHandler.kt` | `handleTouch`, `chooseKey`, `renderKeys`, `handleAccent`, `observeTap` | ~90 |
| `StripPresenter.kt` | `updateSuggestions`, `rankForStrip`, `accentVariants` | ~65 |
| `LearningHandler.kt` | `learnWord`, `observeGate`, `emitOutcome`, `clearCorrectionLookback` | 51 |
| `VoiceInput.kt` | `startVoiceInput`, `voiceListener`, `openKeyboardPreferences` | ~50 |
| `FieldHandler.kt` | `applyFieldLayout`, `applyAutoCaps`, `applyLanguages`, `loadVocab`, `ensureVocabReady` | 42 |

Also move the top-level `object Lexicons` (currently at the foot of the file) to its own `Lexicons.kt`. `FeatherKeyImeService` keeps the `InputMethodService` lifecycle overrides, the service-owned state, and delegation — it should land near 350–400 lines.

**The mechanism is the implementer's choice per seam, subject to one hard rule.**
Two are available, and neither is universally right:

- **`internal` extension functions on the service**, in a separate file in the
  same package. The moved body is byte-identical; the only change is `private`
  → `internal` on the members it reaches. Prefer this where a handler reads and
  writes a lot of service state (`CommitEngine`, `KeyHandler`, `TouchHandler`,
  `StripPresenter`), because the diff stays reviewable line-by-line.
- **A class taking its collaborators as constructor parameters.** Prefer this
  where the handler owns its state outright (`VoiceInput` owns `recognizer`;
  `Lexicons` is already standalone).

**The hard rule: the moved code must be identical to the code removed, modulo
the receiver and visibility change.** No renaming, no reordering, no "while I'm
here" cleanup, no signature changes. This refactor has no test behind it (see
the warning at the top of this task), so a reviewer's only real check is
diffing moved-out against moved-in. Any edit that defeats that check costs more
than it saves — if a genuine improvement suggests itself, note it in the report
for a follow-up rather than folding it in.

**Do not edit `core/tools/fitness/check.py`.** All three splits would collide in
`KOTLIN_GRANDFATHERED`; the controller updates that file once, after the splits
land (Step 8a).

- [ ] **Step 6: Split `KeyboardView.kt` (1290 lines) and `SettingsActivity.kt` (641 lines)**

`KeyboardView` → `render/` package. The same hard rule as Step 5 applies: move code, change none of it, and leave `check.py` alone.

| File | Contents | ~lines |
|---|---|---|
| `CellLayout.kt` | `layoutCells`, `buildCells`, `charRow`, `lastRow`, `rowStart`, `rf` | ~160 |
| `KeyPainter.kt` | `onDraw`'s body, `keyBg`, `drawTextKey`, `drawDialKey`, `drawAccentPopup`, `drawSpecial`, and the paints they own | ~180 |
| `KeyIcons.kt` | `drawIcon`, `drawShift`, `drawBackspace`, `drawReturn`, `drawGlobe`, `drawMic` | ~63 |
| `TouchDispatch.kt` | `onTouchEvent`'s body, `finalizeGestureOrTap`, `nearestCell`, `distanceToRect`, `resetGesture`, `startAccentMode`, `accentPopupRect`, `updateAccentSelection`, `resetAccent`, `onShiftTap`, backspace repeat | ~200 |
| `EmojiPage.kt` | `EmojiLayout`, `emojiList`, `emojiTabGlyph`, `emojiLayout`, `drawEmojiPage`, `onEmojiTouch`, `onEmojiTap`, and the `emoji*` scroll state | ~180 |
| `Palette.kt` | the `Palette` class and theme resolution | ~84 |

`KeyPainter` and `KeyIcons` are the two seams where a **class owning its own state** is clearly right: the ~14 `Paint` objects belong with the drawing code rather than being widened to `internal`.

> **Corrected 2026-08-13 after execution.** This step originally justified that
> by claiming the paints "are used by nothing else". That is **false** —
> `drawEmojiPage` uses four of them. The real shape is `KeyPainter : KeyIcons`,
> with `drawEmojiPage` wrapped in `with(painter)` to reach them. The conclusion
> stands; the stated reason did not. That should leave `KeyboardView` near 440 lines — under the cap.

Two hazards specific to this file, both already paid for once in Phase 0:

- `emojiTab` **must stay clamped against the live category count.** An unclamped
  index against an empty catalog was Critical 2 of the Phase 0 whole-branch
  review: `IndexOutOfBoundsException` inside `onDraw`, which crashes the IME.
  Whichever file ends up owning `emojiTab`, the clamp moves with it.
- `onAccentAlternates` is invoked on the touch hot path and its call site is
  wrapped in `runCatching` for exactly that reason (Critical 1). Keep the guard
  attached to the call when the call moves.

`SettingsActivity` → `sections/` package, one file per section plus a registry.

> **Corrected 2026-08-13 after execution.** This step named three sections
> illustratively and got both facts wrong: the file contains **four** —
> `SetupSection`, `LanguagesSection`, `TypingSection` (keyboard height, layout,
> outlines, haptics) and `PrivacySection` ("Privacy & data") — and there is no
> `LearningSection`; that was this plan's invention for what the code calls
> `PrivacySection`. **Split by what the file contains, not by this list**, and
> keep the code's own names. Shared helpers (`Section`, and the other small
> composables the sections share) go in `sections/SettingsComponents.kt`.

Plus:

```kotlin
package com.featherkey.settings.sections

import androidx.compose.runtime.Composable

/**
 * The ordered list of settings sections the screen renders.
 *
 * Eight of the thirteen Phase 1 workstreams add a settings surface. Without
 * this registry all eight would edit one SettingsScreen composable; with it,
 * each adds one file here and one line below.
 */
object SettingsRegistry {
    val sections: List<@Composable (SettingsState) -> Unit> = listOf(
        { state -> SetupSection(state) },
        { state -> LanguagesSection(state) },
        { state -> LearningSection(state) },
    )
}
```

`SettingsState` is a data class holding what the sections read (`isDefaultKeyboard`, `learningEnabled`, `languages`) plus the callbacks they invoke. Define it in `sections/SettingsState.kt`.

- [ ] **Step 7: Verify the whole suite, both languages**

```bash
cd core && cargo test --workspace 2>&1 | tail -5
cd ../apps/android && ./gradlew test --no-daemon \
  -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false 2>&1 | tail -15
```

Expected: Rust **`772 passed`, unchanged** — this task touches no Rust at all, so any movement here is a stale build tree, not a result. (The `676` this step used to quote was the count when the plan was written; Tasks 1–7 raised it to 772.) Kotlin: the pre-existing test files still pass, plus the 6 new `EditorDecorationTest` cases. Gradle was verified to run in this environment while writing this plan (`./gradlew :keyboard-view:test --no-daemon …` → `BUILD SUCCESSFUL in 10s`), so a failure here is a real regression, not a toolchain problem.

**Then the part no test covers.** Build and install the debug APK and manually exercise: type a sentence (auto-caps + suggestions), swipe a word (atomic span + whole-word delete), switch to numbers and symbols and back, long-press an accent key, open settings and change a language. This is the only check on Steps 5–6; treat it as a required step, not an optional one.

- [ ] **Step 8: Regenerate the code index and run the full gate**

```bash
cd core && python3 tools/codemap.py && bash tools/ci-local.sh
```

Expected: exit 0. `bindings_check.py` should report no drift — this task moves Kotlin shell code only and touches neither the Rust FFI surface nor the generated bindings. (This line previously credited the no-drift expectation to P0-A1; that was a copy-paste error. P0-A3 has an even stronger reason: it changes no Rust.)

Note that `fitness/check.py` will still report `file-size` violations at this point for any split file not yet under 500 lines — that is expected until Step 8a.

- [ ] **Step 8a: Retire the grandfather entries (controller, not the implementer)**

`KOTLIN_GRANDFATHERED` in `core/tools/fitness/check.py` is a ratchet that rejects
growth but never tightens on shrink, so a split that is not followed by an edit
here locks in nothing — the next task may grow the file straight back to 1290.

For each of the three files: **delete its entry** if it is now under
`MAX_FILE_LINES`, otherwise **lower it to the new actual count**. Deleting the
last entry should leave `KOTLIN_GRANDFATHERED` an empty dict rather than removing
the mechanism — Phase 1 may need it again, and the comment above it records why
it exists.

This is one file all three splits would have collided in, which is why the
implementers were told not to touch it.

- [ ] **Step 9: Commit — in two commits, not one**

`EditorDecoration` is additive and covered by six tests; the three file splits are covered only by a manual smoke test. Those are very different levels of confidence, so they get separate commits and can be reverted independently. Do not squash them.

```bash
# Commit 1 — additive and fully tested. Safe to land on its own, and the only
# part of this task Phase 1 strictly requires.
git add apps/android/ime-service/src/main/kotlin/com/featherkey/ime/EditorDecoration.kt \
        apps/android/ime-service/src/test/kotlin/com/featherkey/ime/EditorDecorationTest.kt
git commit -m "feat(ime): add EditorDecoration, sole owner of the composing region

setComposingText appears nowhere in apps/android today, so inline prediction
(W1) and correction underlines (W8) would each introduce span handling and
fight at runtime. Centralises the decision behind one explicit precedence
rule: a live swipe span suppresses everything, a correction outranks a
prediction. Pure by construction, so it ships with six tests."

# Commit 2 — the refactor only a device check covers. Land after the smoke test.
git add apps/android/
git commit -m "refactor(shell): split the IME service, keyboard view and settings

FeatherKeyImeService (1124 lines), KeyboardView (1290) and SettingsActivity
(641) into delegated handlers, renderers and per-section files behind a
registry, so parallel workstreams no longer share them.

No unit test covers these three classes — they extend InputMethodService,
View and ComponentActivity, and the project uses neither Robolectric nor
instrumented tests. Verified by compilation plus a manual device pass:
typing, swipe, page switching, accent long-press, settings language change."
```

---


---

## Phase 0 exit criteria

**Phase 0 proper — Tasks 1–7:**

- [ ] All seven tasks merged to `ios-parity/integration`, one at a time, with `ci-local.sh` green between merges.
- [ ] `bash core/tools/ci-local.sh` exits 0 on the integration branch, including the Kotlin test step.
- [ ] `python3 core/tools/fitness/check.py` exits 0 — every **Rust** file under 500 lines, no unsigned integers on the FFI surface, and no grandfathered Kotlin file has grown.
- [ ] `cargo test --workspace` ≥ 676 passed, 0 failed.
- [ ] `grep -c 'kotlin\.U\(Byte\|Short\|Int\|Long\)' apps/android/ffi-bridge/.../featherkey_core.kt` returns `0`.
- [ ] `TypingRules.kt` no longer contains `AutoCaps`, `PunctuationRules` or `CaseMatch`; `EmojiData.kt`, `EmojiRecents.kt` and `Accents.kt` are gone.
- [ ] `featherkey-core`'s dependency list includes `smart-typing`, `editing`, `diagnostics`, `emoji` and `keymap`.
- [ ] `apps/ios/FeatherKeyKitTests` contains a test file per new FFI area and the target builds.
- [ ] An APK size measurement is recorded against BR-4/BR-40, before and after.
- [ ] A `/r-u-sure` build gate is clean for each task, with its audit log appended.

**Additionally, before any Phase 1 workstream branches — Task 8:**

- [ ] `KOTLIN_GRANDFATHERED` in `check.py` is **empty**, and every Kotlin file is under 500 lines.
- [ ] `EditorDecoration` exists and is the only caller of `setComposingText` in `apps/android`.
- [ ] `SettingsRegistry` exists, so eight Phase 1 workstreams can each add one section file.
- [ ] A device smoke test has passed: typing, swipe, page switching, accent long-press, settings language change.

---

## Self-review

**Spec coverage.** Spec §8 lists P0-A1, P0-A2 and P0-B…P0-F — all seven are tasks here. Every P0-A1 bullet (Rust split, Kotlin handler split, settings split, `EditorDecoration`) maps to Steps 2–12. Every P0-A2 bullet (Kotlin fitness, `ci-local.sh` Gradle step, portable FFI subset + `u32` conversion, namespaces, BR rows, conventions, iOS target check) maps to Steps 1–12. The P0-D data migration from spec §8 is Task 5 Step 6. The deletion discipline from spec §8 appears as an explicit "parity test before deletion" step in Tasks 3, 5 and 6. Phase 1's thirteen workstreams are deliberately out of scope — each writes its own design and plan in its own worktree, per spec §7.5.

**Known gaps handed forward, not hidden.** Two things this plan does not resolve: the Kotlin *function*-length gate (Task 2 Step 3 ships file-length only and says so — a brace-counting heuristic for Kotlin is its own problem, and a gate that silently fails to fire is worse than no gate), and the Kotlin coverage bar, which Task 2 Step 12 records in `IMPLEMENTATION_PLAN.md` but does not enforce numerically. Both are noted in the code rather than left for someone to discover.

**Assumptions flagged in-line for the implementer to verify:** `EditError`'s variant name (Task 4 Step 3 says to grep for it rather than trust the name used), and whether `makeTestCore()` in the Swift tests is private (Task 3 Step 12).

**Verified while writing this plan, so the implementer need not re-derive:**

| Claim | Evidence |
|---|---|
| Multiple `#[uniffi::export] impl` blocks per object compile | Probe module built clean under `cargo build -p featherkey-core --features uniffi`. The entire partition depends on this. |
| `Violations.add` takes three arguments | `check.py:50` — `add(rule, where, detail)`. An earlier draft of Task 2 called it with one. |
| The Rust source helper is `rust_files()`, not `sources()` | `check.py:56`. |
| `REPO` in `check.py` is `core/`, so the shell is at `REPO.parent` | `check.py:26` — `parents[2]`. |
| `DiagnosticCode` variants | `Startup`, `LayoutSwitched`, `DecodeError`, `StoreWriteFailed`, `StoreReadFailed`, `SensitiveFieldSuppressed`, `ClipboardExpired`. An earlier draft invented `DecodeFailed`, which does not exist. |
| `DiagnosticEvent` is `Copy` and holds only scalars | `diagnostics/src/lib.rs:48` — the compile-time proof of content-freedom. |
| `Clock` is already a port in `featherkey-contracts` | No new dependency needed for diagnostics timestamps. |
| `bindings_check.py` regenerates from a **host** build | No Android NDK needed to regenerate bindings after a signature change. |
| `env -C` is a GNU extension | Task 2 Step 9 uses a subshell instead, so `ci-local.sh` keeps working on developer macOS. |
| The Rust baseline is **676 passed, 0 failed** | `cargo test --workspace` run on the rebased `ios-parity/integration`. Not an estimate. It was 657 on a `master`-based branch; `fc60245` adds 19. |
| The Swift test target exists on the branch | `git ls-files apps/ios/FeatherKeyKitTests` → 9 files; 27 Swift sources in the tree. On a `master`-based branch this is **0**, which would make the Definition of Done unsatisfiable. |
| `./gradlew test` works in this environment | `./gradlew :keyboard-view:test --no-daemon -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false` → `BUILD SUCCESSFUL in 10s`. P0-A2's `ci-local.sh` step is therefore viable. |
| **No test covers `FeatherKeyImeService`, `KeyboardView` or `SettingsActivity`** | All 13 Kotlin test files cover previously-extracted pure helpers; `:settings-ui` has no test directory. The Kotlin half of P0-A1 is guarded by the compiler and a device smoke test only. |

---

## Audit log

### Pass 8 — 🚧 Incomplete (Task 8 / P0-A3 only; Tasks 1–7 are merged and closed)

Audited Task 8 against the code it claims to split, before dispatching it.

Gaps found:

1. **Step 5 could not meet its own goal.** Its four handlers extract 263 measured
   lines (135/51/42/35), leaving `FeatherKeyImeService` at **861 — still 361 over
   `MAX_FILE_LINES`**. The step would have lowered the grandfathered ceiling and
   left Phase 1 sharing the file anyway. The largest seam in the file, the
   ~280-line text-commit engine (`boundary`, `correctedWord`, `accentUpgrade`,
   `properCase`, `backspace`, `flushWord`, `commitSuggestion`), was not named at
   all — and it is where W8's correction underline must land.
2. **Step 6 named three target files for a 1290-line class** without accounting
   for the emoji page (~180), the vector icons (~63) or the palette (~84).
3. **Step 7 expected `676 passed`** — the count when the plan was written. Tasks
   1–7 raised it to 772, so an implementer would have read a green run as a
   regression.
4. **Step 8 credited the no-drift bindings expectation to P0-A1** (copy-paste).
5. **No step retired `KOTLIN_GRANDFATHERED`.** The ratchet rejects growth but
   never tightens on shrink, so the whole split would have locked in nothing.
6. **The extraction mechanism was under-specified** — "a class taking the
   service's collaborators as constructor parameters" is the wrong default for
   handlers that read and write service state heavily, and re-plumbing that
   state is precisely where an untested refactor breaks silently.

Changed: Step 5 rewritten with 8 measured seams + `Lexicons.kt`, a per-seam
mechanism choice, and the verbatim-move rule that makes the diff reviewable.
Step 6 rewritten with 6 measured seams, plus the two Phase-0 Criticals that
must survive the move (the `emojiTab` clamp, the `runCatching` around
`onAccentAlternates`). Steps 7 and 8 corrected. Step 8a added, assigning the
grandfather retirement to the controller so three parallel splits cannot
collide in `check.py`.

Verified before writing: all 23 method names the task names exist in the files
it names (checked by grep, not assumed) — this was the failure mode that cost
Phase 0 three separate corrections.

Evidence: measured with a brace-matching span count over
`FeatherKeyImeService.kt`; `wc -l` for the file totals (1290 / 1124 / 641);
`grep -c "fun <name>"` for symbol existence.

Not yet verified: nothing in Task 8 has been executed. This pass audits the
task's text, not its product. The task remains 🚧 until its own build,
gate run and device smoke test are done.

### Pass 9 — ⚠️ Done but unverified on hardware (Task 8 / P0-A3)

Executed. `EditorDecoration` landed first (additive, 6 tests), then the three
splits in parallel worktrees, then the grandfather retirement.

| File | Before | After | Seams |
|---|---|---|---|
| `KeyboardView.kt` | 1290 | **430** | `render/` × 6 |
| `FeatherKeyImeService.kt` | 1124 | **325** | `input/` × 8 + `Lexicons.kt` |
| `SettingsActivity.kt` | 641 | **217** | `sections/` × 7 |

`KOTLIN_GRANDFATHERED` is now **empty** — every entry deleted, not lowered,
because a file under the cap is skipped before the dict is consulted.

**Evidence:** `bash core/tools/ci-local.sh` → **ALL GATES PASSED**. Rust
`772 passed, 0 failed` (unchanged — this task touches no Rust). Kotlin 310
tests, 0 failures; `assembleDebug` succeeds. Coverage **97.03%** lines, a third
independent measurement agreeing with the other two. `fitness/check.py` exit 0.
`codemap.py --check` up to date.

**The verbatim rule was verified mechanically, not by eye** — each moved
function extracted from the pre-split file and diffed against the new one:
37/37 identical for the IME service, 31/32 for the view (the exception,
`drawEmojiPage`, gains a `with(painter)` receiver to reach the relocated
`Paint`s; body unchanged), 4/4 for settings. Modulo indentation, visibility and
receiver in every case.

**Two gate checks were proven non-vacuous rather than assumed.**
`EditorDecoration`'s tests were written alongside the implementation, so they
never failed naturally — mutating `resolve()` fails 5 of 6, the survivor being
the null case the mutation preserves. And the Kotlin file-size path was
confirmed live by temporarily setting `MAX_FILE_LINES` to 400, which reports
`KeyboardView.kt`.

**A near-miss worth recording.** The first dispatch of all three splits used
worktrees cut from **`origin/master`**, not the working branch — 20 commits
stale. The settings split was unaffected (Phase 0 touched no `settings-ui`
file) and stands; the IME split was discarded and redone; the view split was
killed mid-flight. Had it finished it would have reintroduced `Accents.`,
`EmojiData.` and `accentLangs` — all deleted in Phase 0 — and dropped the
`emojiTab` clamp, silently reverting both Criticals from the whole-branch
review. **It would have compiled, and no gate in this repo would have caught
it.** The tell was an agent reporting that `refreshEmojiState` "does not
exist", a symbol verified present an hour earlier. Re-dispatches carried an
explicit base check (commit SHA plus a grep for a symbol that exists only on
the right code, BLOCKED on mismatch), and every merged branch was checked with
`git merge-base --is-ancestor`.

**Why ⚠️ and not ✅:** nothing in the three splits has a unit test — the classes
extend `InputMethodService`, `View` and `ComponentActivity`, and the project has
neither Robolectric nor instrumented tests. The device smoke test in Step 7 is
the only remaining check and **has not been run**. Until it passes, this task is
verified by compiler, gate and mechanical diff only.

**New follow-up raised by this task:** Kotlin function length is enforced by
nothing (`check_function_lengths` is Rust-only), and the split left
`handleGesture` at 59 lines and `boundary` at 57 against an unenforced ARCH §6
limit of 60 — with Phase 1 due to add code to exactly those handlers.
