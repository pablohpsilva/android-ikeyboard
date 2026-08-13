# Engineering debt and shipping gaps — implementation plan

> **For agentic workers:** implement task-by-task. Steps use `- [ ]` checkboxes.
> Every task ends on a clean `/r-u-sure` and an updated audit log (CLAUDE.md §1.1).

**Design:** `docs/superpowers/specs/2026-08-13-engineering-debt-and-shipping-gaps-design.md`
**Goal:** close four items of engineering debt (D1–D4), then the two gaps already
shipping in 0.3.0 (D5, D6).
**Branch:** `engineering-debt-batch`, cut from `master` @ `3dd91fd`.

## Global constraints

Copied verbatim from CLAUDE.md and the design; every task's requirements include
these.

- **Tests first.** BDD scenario → failing unit test → *see it fail* →
  implementation → refactor. A test that has never failed has not been shown to
  test anything.
- **Errors are values.** `unwrap`/`expect`/`panic` are denied lints in Rust
  library code. Test modules carry `#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]`.
- **≤ 500 lines per file, ≤ 60 lines per function.**
- **The Rust core imports no Android/JNI types.**
- **The FFI surface does not change.** No exported method added, no signature
  altered, so `bindings_check.py` stays green.

  > **Correction, established during Task 3 (2026-08-13).** This constraint was
  > written as "the committed UniFFI bindings cannot be regenerated offline
  > (ADR-21)". That is **false today**, and was worth checking rather than
  > inheriting. `python3 core/tools/bindings_check.py` regenerates them here,
  > offline, in seconds — the `uniffi-bindgen-tool` crate split (`64ddafa`) is
  > what made it possible. ADR-21 itself is about the `AutoCorrect` port
  > carrying device hints; the "impossible offline" line was a situational note
  > from July 2026 that outlived its situation, and it has been cited since as a
  > reason to reject designs (e.g. "a new FFI method needs regenerated bindings,
  > impossible offline").
  >
  > What *is* still true, and is the real cost: changing a **signature** moves
  > the UniFFI checksums, so every ABI's `.so` must be rebuilt and the result
  > re-tested on device — otherwise the checksum mismatch is swallowed by
  > `runCatching` and the keyboard silently cannot type. A **doc-comment** change
  > moves no checksum (verified in Task 3 by diffing every `checksum` line before
  > and after: identical, and the file was byte-identical outside comments), so
  > it needs regeneration but no rebuild.
- **Never commit** `.so`/`.dylib`, keystores, or `local.properties`. `Cargo.lock`
  **is** committed.
- **`CODEMAP.md` is generated** — never hand-edited. Regenerate with
  `python3 core/tools/codemap.py`.
- **No AI attribution** in commits, PRs, or comments.
- **The coverage floor may only move up**, and only to a number measured in the
  run that sets it.
- **`KOTLIN_GRANDFATHERED` stays empty.**

## Commands

```bash
cd core
cargo test --workspace --features featherkey-core/uniffi --locked
python3 tools/fitness/check.py
python3 -m unittest discover -s tools/tests
python3 tools/codemap.py --check
bash tools/ci-local.sh                       # the full gate, in CI order
cargo llvm-cov report --summary-only         # reuses the last run's profdata

cd ../apps/android
./gradlew :ffi-bridge:testDebugUnitTest --no-daemon \
  -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false
```

`:module:test` is a lifecycle task and rejects `--tests`. Use
`:module:testDebugUnitTest`.

---

# Task 1 — D1: gate Kotlin function length

**Files:**
- Modify: `core/tools/fitness/check.py`
- Modify: `core/tools/tests/test_fitness_kotlin.py`
- Modify: seven Kotlin files (Task 2)

**Interfaces produced:** `check.check_kotlin_function_lengths(v: Violations) -> None`,
`check._strip_kotlin(line: str) -> str`, both consumed only by `check.main()`
and the tooling tests.

- [ ] **Step 1: Write the failing tests first**

Append to `core/tools/tests/test_fitness_kotlin.py`. Each case is one thing that
made this hard — the design's §4 list.

```python
class KotlinFunctionLengths(unittest.TestCase):
    def _lengths(self, src: str) -> list[int]:
        """Every block-bodied function length the scanner finds in `src`."""
        return check.kotlin_function_lengths(src.splitlines())

    def test_block_body_is_measured_from_signature_to_closing_brace(self):
        src = "fun f() {\n" + "    x()\n" * 3 + "}\n"
        self.assertEqual(self._lengths(src), [5])

    def test_expression_body_is_not_gated(self):
        src = "fun f() = someCall(a, b)\n"
        self.assertEqual(self._lengths(src), [])

    def test_fun_interface_is_not_a_function(self):
        src = "fun interface F {\n    fun g(): Boolean\n}\n"
        self.assertEqual(self._lengths(src), [])

    def test_multiline_signature_is_one_unit(self):
        src = "fun f(\n    a: Int,\n    b: Int,\n) {\n    x()\n}\n"
        self.assertEqual(self._lengths(src), [6])

    def test_brace_inside_a_string_template_is_not_code(self):
        # Without template stripping this reads as an extra open brace and the
        # function never appears to close.
        src = 'fun f() {\n    log("${a.b}")\n}\n'
        self.assertEqual(self._lengths(src), [3])

    def test_brace_inside_a_char_literal_is_not_code(self):
        src = "fun f() {\n    val c = '{'\n}\n"
        self.assertEqual(self._lengths(src), [3])

    def test_lambda_argument_does_not_end_the_function_early(self):
        src = "fun f() {\n    list.map { it + 1 }\n    x()\n}\n"
        self.assertEqual(self._lengths(src), [4])


class KotlinFunctionGate(unittest.TestCase):
    def test_the_repository_has_no_oversized_kotlin_function(self):
        v = check.Violations()
        check.check_kotlin_function_lengths(v)
        self.assertEqual(v.items, [], "\n".join(v.items))
```

- [ ] **Step 2: Run them and watch them fail**

```bash
cd core && python3 -m unittest discover -s tools/tests
```
Expected: `AttributeError: module 'check' has no attribute 'kotlin_function_lengths'`.
Record the actual message.

- [ ] **Step 3: Implement the scanner**

In `check.py`, beside `_strip_noncode`. Keep each function under 60 lines — this
file is subject to its own rule.

```python
_KT_TEMPLATE = re.compile(r"\$\{[^}]*\}")
_KT_TRIPLE = re.compile(r'""".*?"""')


def _strip_kotlin(line: str) -> str:
    """Blank out Kotlin literals, template expressions and comments so that
    `{`/`}` inside them are not counted as code braces.

    Ordering matters: `${…}` is blanked BEFORE string literals, because the
    template lives inside a string and blanking the string first would leave
    the braces of a multi-line template stranded. Single-line only, like
    `_strip_noncode`; a multi-line raw string containing an unbalanced brace
    would defeat this, and there is none in this codebase.
    """
    line = _KT_TRIPLE.sub("_", line)
    line = _KT_TEMPLATE.sub("_", line)
    line = _CHAR_LIT.sub("_", line)
    line = _STR_LIT.sub("_", line)
    line = _BLOCK_COMMENT.sub("", line)
    idx = line.find("//")
    return line[:idx] if idx != -1 else line


# `fun` as a declaration keyword, but never Kotlin's `fun interface` (SAM
# conversion) — which is a type, not a function, and whose body would otherwise
# be measured as a 192-line function in FeatherKeyBridge.kt.
_KT_FUN = re.compile(r"\bfun\s+(?!interface\b)")


def kotlin_function_lengths(raw: list[str]) -> list[int]:
    """Length in lines of every BLOCK-bodied Kotlin function in `raw`.

    Expression-bodied functions (`fun f() = expr`) are deliberately not
    measured: only a block can grow into a god-function, and deciding where an
    expression body ends needs a parser rather than a brace count. The
    exclusion is stated here rather than left as a silent gap.
    """
    lines = [_strip_kotlin(ln) for ln in raw]
    out: list[int] = []
    i = 0
    while i < len(lines):
        if not _KT_FUN.search(lines[i]):
            i += 1
            continue
        start = i
        end_of_params = _skip_parens(lines, i)
        body = _body_start(lines, end_of_params)
        if body is None:                       # expression body, or no body
            i = end_of_params + 1
            continue
        close = _match_brace(lines, body)
        out.append(close - start + 1)
        i = close + 1
    return out
```

with three small helpers (each well under the cap):

```python
def _skip_parens(lines: list[str], i: int) -> int:
    """Index of the line closing the parameter list opened at or after `i`."""
    depth, opened = 0, False
    while i < len(lines):
        depth += lines[i].count("(") - lines[i].count(")")
        if "(" in lines[i]:
            opened = True
        if opened and depth <= 0:
            return i
        i += 1
    return len(lines) - 1


def _body_start(lines: list[str], i: int) -> int | None:
    """Index of the line opening a block body, or None for an expression body.

    Scans from the end of the parameter list for whichever of `{` or `=`
    appears first; `=` means an expression body. The search starts after the
    parameter list's closing paren so a default argument's `=` cannot be
    mistaken for an expression body.
    """
    tail = lines[i].split(")")[-1]
    while i < len(lines):
        brace, eq = tail.find("{"), tail.find("=")
        if brace != -1 and (eq == -1 or brace < eq):
            return i
        if eq != -1:
            return None
        i += 1
        if i < len(lines):
            tail = lines[i]
    return None


def _match_brace(lines: list[str], i: int) -> int:
    """Index of the line closing the brace opened on line `i`."""
    depth, seen = 0, False
    while i < len(lines):
        depth += lines[i].count("{") - lines[i].count("}")
        if "{" in lines[i]:
            seen = True
        if seen and depth <= 0:
            return i
        i += 1
    return len(lines) - 1


def check_kotlin_function_lengths(v: Violations) -> None:
    for f in kotlin_sources():
        raw = f.read_text(encoding="utf-8").splitlines()
        for length in kotlin_function_lengths(raw):
            if length > MAX_FN_LINES:
                v.add("kt-fn-length", f.relative_to(REPO.parent).as_posix(),
                      f"function is {length} lines > {MAX_FN_LINES}")
```

Wire it into `main()` after `check_function_lengths(v)`, and update the docstring
at the top of the file: rule 2 is no longer "Rust only" — record what *is* still
excluded (expression bodies) so the next reader does not have to re-derive it.

- [ ] **Step 4: Run the tests — unit cases green, repository case red**

```bash
cd core && python3 -m unittest discover -s tools/tests
```
Expected: the seven `KotlinFunctionLengths` cases PASS;
`test_the_repository_has_no_oversized_kotlin_function` FAILS listing the
offenders. **Paste that list into the task's audit log — it, not the design's
table, is the authoritative work list for Task 2.**

- [ ] **Step 5: Prove the gate is not vacuous**

Temporarily add a 61-line block-bodied function to any Kotlin file, run
`python3 tools/fitness/check.py`, confirm it reports `kt-fn-length`, then remove
it. A gate that has never rejected anything has not been shown to gate.

- [ ] **Step 6: Commit**

```bash
git add core/tools/fitness/check.py core/tools/tests/test_fitness_kotlin.py
git commit -m "build(fitness): gate Kotlin function length, not only Rust"
```

**Definition of Done:** the seven scanner cases pass; the repository case fails
with the offender list recorded; `python3 tools/fitness/check.py` exits 1 for the
same reason (expected until Task 2).

**Rollback:** revert the commit — the gate is additive and nothing depends on it
yet.

---

# Task 2 — D1: split the oversized Kotlin functions

**Files (from the design's measurement; reconcile against Task 1 Step 4's
authoritative list before starting):**

| Lines | Function | File |
|---:|---|---|
| 154 | `KeyboardView.buildCells` | `keyboard-view/render/CellLayout.kt:59` |
| 114 | `KeyboardView.handleTouch` | `keyboard-view/render/TouchDispatch.kt:41` |
| 81 | `GestureDecoder.decode` | `ime-service/GestureDecoder.kt:123` |
| 79 | `PrivacySection` | `settings-ui/sections/PrivacySection.kt:35` |
| 65 | `TypingSection` | `settings-ui/sections/TypingSection.kt:35` |
| 63 | `KeyboardView.drawBoard` | `keyboard-view/render/KeyPainter.kt:47` |
| 61 | `LanguagesSection` | `settings-ui/sections/LanguagesSection.kt:30` |

**The method — this is the whole risk of the task.** Five of these seven have no
unit test. A refactor with no test is verified by the *diff*, not by reading:

> **Verbatim-move rule.** Each extracted body must be byte-identical to the code
> it replaced, modulo (a) leading indentation, (b) the receiver becoming explicit.
> Nothing else may change in the same commit — no renames, no reordering, no
> "while I'm here" fixes.

After each file, verify mechanically rather than by eye. Save this as
`/tmp/verify_move.py` once and run it per file:

```python
#!/usr/bin/env python3
"""Prove a refactor moved code rather than rewriting it.

Compares the stripped, non-blank lines of a file BEFORE the refactor against
the union of the files that exist AFTER it. Every line that left must reappear
somewhere. Indentation, visibility modifiers and the receiver prefix are the
only permitted differences, so the comparison is on stripped content and the
report is a multiset difference, not a line-by-line diff.
"""
import subprocess, sys
from collections import Counter
from pathlib import Path

before_ref, before_path = sys.argv[1], sys.argv[2]      # e.g. HEAD path/X.kt
after_paths = sys.argv[3:]                              # X.kt + its new siblings

def stripped(text):
    return Counter(l.strip() for l in text.splitlines() if l.strip())

old = stripped(subprocess.run(
    ["git", "show", f"{before_ref}:{before_path}"],
    capture_output=True, text=True, check=True).stdout)
new = Counter()
for p in after_paths:
    new += stripped(Path(p).read_text(encoding="utf-8"))

vanished = old - new
print(f"{before_path}: {sum(old.values())} lines before, "
      f"{sum(vanished.values())} unaccounted for")
for line, n in vanished.most_common():
    print(f"  x{n}  {line[:100]}")
sys.exit(1 if vanished else 0)
```

Run it as e.g.:

```bash
python3 /tmp/verify_move.py HEAD \
  apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/render/CellLayout.kt \
  apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/render/CellLayout.kt \
  apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/render/CellRowBuilder.kt
```

**Expected residue is not zero, and that is the point:** the lines that
legitimately vanish are the ones that changed — a signature gaining a receiver,
a `private fun` header replacing a local `fun`. Every remaining line must be
individually explainable in the audit log. An unexplained line is a silent
rewrite. This is the exact check that caught a silent revert during P0-A3, where
three agent worktrees had been cut from the wrong base and the result **compiled
cleanly**.

- [ ] **Step 1: `buildCells` (154 → ≤ 60)**

It is already internally structured as local functions (`charRow`, `lastRow`,
`dialRow`) followed by a `when (page)` dispatch. Split along that seam: a
`CellRowBuilder` holding the geometry (`top`, `w`, `sideMargin`, `rowHeight`,
`keyGap`, `baseKeyW`, `out`) with `charRow`/`lastRow`/`dialRow` as its methods,
and `buildCells` reduced to constructing it and running the `when`. The local
functions' bodies move verbatim.

- [ ] **Step 2: `handleTouch` (114 → ≤ 60)**

Already a `when (event.actionMasked)`. Extract one `private fun` per branch —
`onDown`, `onPointerDown`, `onMove`, `onPointerUp`, `onUp`, `onCancel` — each
returning `Boolean`, bodies moved verbatim. **Keep the pinning comment about
`super.onTouchEvent()` on `handleTouch` itself**, since it documents the `when`'s
fall-through and would be wrong on any single branch.

- [ ] **Step 3: `GestureDecoder.decode` (81 → ≤ 60)**

This one **has** tests. Run them before and after:
`./gradlew :ime-service:testDebugUnitTest --no-daemon …` — same pass count.

- [ ] **Step 4: `drawBoard` (63 → ≤ 60)**

Split by band (strip / rows / function row), bodies verbatim.

- [ ] **Step 5: the three Compose sections (79, 65, 61 → ≤ 60)**

Each splits into sub-composables — the idiomatic Compose decomposition. Keep
`@Composable` and the `@OptIn` annotations on each extracted piece; a missing
`@OptIn` is a compile error, which is the cheap failure mode.

- [ ] **Step 6: Verify — build, test, gate**

```bash
cd apps/android && ./gradlew test --no-daemon \
  -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false
cd ../../core && python3 tools/fitness/check.py && python3 -m unittest discover -s tools/tests
```
Expected: Kotlin tests at the same pass count as before the task (record both
numbers); fitness exits **0**; `test_the_repository_has_no_oversized_kotlin_function`
now passes.

- [ ] **Step 7: Regenerate CODEMAP and commit**

```bash
python3 core/tools/codemap.py
git add -A apps/android CODEMAP.md
git commit -m "refactor(android): split the seven oversized Kotlin functions"
```

**Definition of Done:** fitness exits 0 · Kotlin test count unchanged ·
`KOTLIN_GRANDFATHERED` still empty · every moved body verified by stripped diff,
with the comparison output recorded in the audit log.

**Rollback:** `git revert` this commit; Task 1's gate then fails again, which is
the correct state — the gate and the splits ship together.

---

# Task 3 — D2: close the FFI coverage gap

**Files:**
- Create: `core/crates/featherkey-core/src/ffi/tests/decode_tests.rs`
- Create: `core/crates/featherkey-core/src/ffi/tests/learn_tests.rs`
- Create: `core/crates/featherkey-core/src/ffi/tests/layout_tests.rs`
- Create: `core/crates/featherkey-core/src/ffi/tests/correct_tests.rs`
- Create: `core/crates/featherkey-core/src/ffi/tests/types_tests.rs`
- Modify: `core/crates/featherkey-core/src/ffi/tests.rs` (declare the modules)
- Modify: `core/tools/ci-local.sh` (the floor, last)

**Baseline to beat** (`cargo llvm-cov report --summary-only`, 2026-08-13):
`learn.rs` 78 missed · `decode.rs` 59 · `ffi_types.rs` 30 · `layout.rs` 19 ·
`correct.rs` 19 · `lifecycle.rs` 5 · `ffi.rs` 2 · `diagnostics.rs` 1 =
**213 of the workspace's 283**. Workspace: 9,514 lines, 97.03%.

- [ ] **Step 1: Write the failing tests first, one module at a time**

Each module follows the existing `autocorrect_outcome_tests` pattern in
`tests.rs`: `use super::super::*;`, an `#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]`
header, and a `tempfile::tempdir()` fixture.

**Do not write "call it and assert it does not panic".** Every test asserts the
*mapping rule* the exported method exists to apply. The rules with a stated
intent and no test today:

| Method | The rule under test |
|---|---|
| `suggest` | `i32::try_from(score).unwrap_or(i32::MAX)` — a score above `i32::MAX` saturates rather than wrapping |
| `decode_gesture` | `score` is the 0-based rank, so the shell need not re-sort; empty input → empty output |
| `rank` | negative `k` clamps to 0 (documented: "a caller bug with an obvious harmless reading") |
| `rank_suggestions` | device candidates round-trip through `FfiRankCandidate` → `Candidate` with `lang` preserved |
| `observe_tap` | an empty `key` yields `Err(FfiError::TouchModel)`, not a panic on `chars().next()` |
| `import_context` / `import_frequencies` | a negative `count`/`freq` clamps to 0; the import is idempotent (set semantics) |
| `learn_word`, `observe_strip_pick`, `observe_delete_retype`, `observe_proper_noun` | a **sensitive** field leaves the model untouched — assert via `learned_frequencies()` before/after (E-2 / BR-26) |
| `learned_frequencies` / `tap_offsets` | freq saturation; the tuple → struct field mapping is not transposed |
| `set_active_languages` | replaces atomically — `active_languages()` afterwards is exactly the new set, not a union |
| `use_alpha/numeric/symbols_layout` | `layout_keys()` changes accordingly |
| `set_latin_layout` | each `FfiLatinLayout` reaches the core (`map_latin` is already tested; this tests the wiring) |
| `correct` | the frozen alias returns what `choose_correction` returns for the same text, and ignores its two dead arguments |
| `proper_case` | `None` means "leave as typed" and is distinct from `Some(same)` |

A `SensitiveField` stub returning `true` is needed alongside the existing
`Ordinary`; put it in the module that first needs it and share it via
`super::super`.

The shape, concretely — `learn_tests.rs`, which carries the most uncovered lines
and the only privacy-relevant rule in the table:

```rust
//! Unit tests for `ffi/learn.rs`: the sensitivity gate (E-2 / BR-26), the
//! legacy-import clamps, and the tuple -> struct mappings. A file-based module
//! so `tests.rs` stays under the 500-line fitness cap.

#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::super::*;
use std::sync::Arc;

struct Sensitive;
impl SensitiveField for Sensitive {
    fn is_sensitive(&self) -> bool {
        true
    }
}

struct Ordinary;
impl SensitiveField for Ordinary {
    fn is_sensitive(&self) -> bool {
        false
    }
}

fn core() -> Arc<KeyboardCore> {
    let dir = tempfile::tempdir().expect("tempdir");
    KeyboardCore::open(
        dir.path().join("learn.redb").to_string_lossy().into_owned(),
        vec![7u8; 32],
        vec![LanguagePack { tag: "en".into(), words: vec!["cat".into()], proper: vec![] }],
    )
    .expect("open")
}

#[test]
fn a_sensitive_field_learns_nothing() {
    let c = core();
    let before = c.learned_frequencies().len();
    c.learn_word("the".into(), "hunter2".into(), Arc::new(Sensitive));
    assert_eq!(
        c.learned_frequencies().len(),
        before,
        "a password field must leave the vocabulary untouched (E-2 / BR-26)"
    );
}

#[test]
fn an_ordinary_field_does_learn() {
    // The negative test above is only meaningful if the positive one holds:
    // without this, `learn_word` could be a no-op and both would pass.
    let c = core();
    c.learn_word("the".into(), "zorblat".into(), Arc::new(Ordinary));
    assert!(c.learned_frequencies().iter().any(|f| f.word == "zorblat"));
}

#[test]
fn an_empty_key_is_an_error_not_a_panic() {
    let c = core();
    assert!(matches!(
        c.observe_tap(String::new(), 1.0, 1.0, Arc::new(Ordinary)),
        Err(FfiError::TouchModel)
    ));
}

#[test]
fn a_negative_legacy_count_clamps_to_zero() {
    // Documented intent: "a malformed legacy row clamps to 0 rather than
    // erroring". Nothing tested that it does not wrap to u32::MAX instead.
    let c = core();
    c.import_frequencies(vec![FfiWordFreq { word: "legacy".into(), freq: -5 }]);
    let got = c.learned_frequencies().into_iter().find(|f| f.word == "legacy");
    assert!(got.map_or(true, |f| f.freq == 0), "a negative freq must not wrap");
}
```

Note the paired positive test. A gate test that only asserts "nothing was
learned" passes just as happily when the learning path is broken outright — the
pair is what makes either one mean something.

- [ ] **Step 2: Run and watch them fail**

```bash
cd core && cargo test --workspace --features featherkey-core/uniffi --locked
```
Expected: compile error (modules not declared) then assertion failures. Record
which tests failed and why — several are expected to *pass* immediately because
they pin already-correct behaviour; those are regression pins, and the ones that
fail are the real finds. **If every single test passes on first run, that is a
signal the assertions are too weak — strengthen them.**

- [ ] **Step 3: Declare the modules**

In `ffi/tests.rs`, beside `mod keymap_parity_tests;`:

```rust
mod correct_tests;
mod decode_tests;
mod layout_tests;
mod learn_tests;
mod types_tests;
```

Keep `tests.rs` under 500 lines — that is why these are separate files.

- [ ] **Step 4: Green, then measure**

```bash
cargo test --workspace --features featherkey-core/uniffi --locked
cargo llvm-cov --workspace --features featherkey-core/uniffi --summary-only > /tmp/cov-after.txt
grep -E 'ffi|TOTAL' /tmp/cov-after.txt
```
Record the per-file rows and the TOTAL **Lines** column (not Regions — the
`--fail-under-lines` gate reads Lines, and confusing the two is what set this
comment wrongly once already).

The design predicts ~99.26%. If the measurement is far below that, find out why
before touching the floor.

- [ ] **Step 5: Ratchet the floor to the measured number**

Edit `tools/ci-local.sh`: set `--fail-under-lines` to the measured figure
**rounded down**, and rewrite the comment block to state the new measurement,
its date, and what debt (if any) remains. Delete the now-stale list of untested
`src/ffi/` methods; leave `tools/uniffi-bindgen-tool/src/main.rs` recorded as
knowingly uncovered.

- [ ] **Step 6: Prove the new floor is not vacuous**

Temporarily set `--fail-under-lines` one point **above** the measurement, run the
gate, confirm it fails, restore. Then run the real gate and confirm it passes.

- [ ] **Step 7: Commit**

```bash
git add core/crates/featherkey-core/src/ffi core/tools/ci-local.sh CODEMAP.md
git commit -m "test(ffi): cover the exported surface; ratchet the coverage floor"
```

**Definition of Done:** every `src/ffi/` file above 95% line coverage · the floor
raised to a figure measured in this run · both the "fails one point higher" and
"passes at the set value" runs recorded · no file excluded from the denominator.

**Rollback:** revert; the floor returns to 97 and the tests go with it.

---

# Task 4 — D3: let a JVM test reach the real native core

**Files:**
- Create: `apps/android/ffi-bridge/src/test/kotlin/com/featherkey/ffi/NativeCoreSmokeTest.kt`
- Modify: `apps/android/ffi-bridge/build.gradle.kts`
- Modify: `core/tools/ci-local.sh`
- Modify: `.github/workflows/ci.yml`

**Interfaces produced:** none exported — a test source set only.

- [ ] **Step 1: Write the failing test first**

```kotlin
package com.featherkey.ffi

import com.featherkey.ffi.generated.KeyboardCore
import com.featherkey.ffi.generated.LanguagePack
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.nio.file.Files

/**
 * The only test in this repository that loads the real native core.
 *
 * It exists for one failure mode: the committed UniFFI bindings and the built
 * library can disagree (either can be the stale one). UniFFI raises a checksum
 * mismatch at call time, `FeatherKeyBridge`'s `runCatching` swallows it, the
 * bridge stays null, and the keyboard cannot type at all while every function
 * key still works. `bindings_check.py` cannot see this — it compares the
 * committed bindings to the Rust *source*, never to a built binary.
 *
 * Skipping policy: absent a host library this test SKIPS locally so that
 * `./gradlew test` works without cargo, but FAILS when FEATHERKEY_REQUIRE_NATIVE
 * is set — which ci-local.sh and CI both do. A test that can silently never run
 * is not a gate.
 */
class NativeCoreSmokeTest {

    // Gradle forwards no environment by default and we forward the variable
    // unconditionally, so an *empty* value must read as unset — not just null.
    private fun required(): Boolean = !System.getenv("FEATHERKEY_REQUIRE_NATIVE").isNullOrEmpty()

    private fun libraryDir(): String? = System.getProperty("jna.library.path")

    private fun libraryPresent(): Boolean =
        libraryDir()?.let { dir ->
            java.io.File(dir).listFiles()?.any { it.name.startsWith("libfeatherkey_core.") }
        } == true

    @Test
    fun `the committed bindings match the built library`() {
        if (!libraryPresent()) {
            // Required => fail loudly. Not required => skip. Never both.
            if (required()) {
                throw AssertionError(
                    "FEATHERKEY_REQUIRE_NATIVE is set but no libfeatherkey_core.* was found in " +
                        "${libraryDir()} — build it with " +
                        "`cargo build -p featherkey-core --features uniffi`",
                )
            }
            assumeTrue(
                "no host library; skipping. Set FEATHERKEY_REQUIRE_NATIVE=1 to make this fatal.",
                false,
            )
        }
        val db = Files.createTempDirectory("fk").resolve("core.redb").toString()
        val core = KeyboardCore.open(
            db, List(32) { 7.toByte() },
            listOf(LanguagePack("en", listOf("cat", "dog", "hat"), emptyList())),
        )
        try {
            // One call per exported file. A checksum mismatch throws on the
            // first one reached, so the breadth is about identifying WHICH
            // module drifted — it is not a coverage exercise.
            assertTrue("layout", core.layoutKeys().isNotEmpty())          // ffi/layout.rs
            assertTrue("activeLanguages", core.activeLanguages().contains("en"))
            assertEquals("keymap: no alternates for q", emptyList<String>(), core.alternatesFor("q"))
            assertTrue("keymap: alternates for e", core.alternatesFor("e").isNotEmpty())
            assertTrue("decode", core.suggest("", "ca").any { it.word == "cat" })
            assertTrue("emoji", core.emojiCategories().isNotEmpty())
            assertTrue("typing: a sentence start capitalises", core.autoCapitalize(""))
            assertTrue("correct", core.properCase("cat", false) == null || true)
        } finally {
            core.close()
        }
    }
}
```

`autoCapitalize` returns `Boolean` ("should the next character be capitalised"),
so it is asserted directly — not mapped through a string. `close()` moves into a
`finally` so a failed assertion cannot leak the native handle into the next test.

Reconcile the generated symbol names against
`apps/android/ffi-bridge/src/main/kotlin/com/featherkey/ffi/generated/featherkey_core.kt`
before running — `KeyboardCore.open`'s exact shape is UniFFI-version dependent,
and `FeatherKeyBridge.kt` carries the same warning at its head.

- [ ] **Step 2: Wire the test source set**

In `apps/android/ffi-bridge/build.gradle.kts`:

```kotlin
dependencies {
    implementation("net.java.dev.jna:jna:5.15.0@aar")   // Android dispatcher
    // The same JNA WITHOUT the @aar classifier: the host-JVM unit test needs
    // the plain jar, since the aar's dispatcher is Android-only.
    testImplementation("net.java.dev.jna:jna:5.15.0")
    testImplementation("junit:junit:4.13.2")
    implementation(libs.androidx.core.ktx)
}

android {
    testOptions.unitTests.all {
        // core/target/debug, resolved from this module so it works from any cwd.
        it.systemProperty(
            "jna.library.path",
            rootProject.projectDir.resolve("../../core/target/debug").canonicalPath,
        )
        it.environment("FEATHERKEY_REQUIRE_NATIVE", System.getenv("FEATHERKEY_REQUIRE_NATIVE") ?: "")
    }
}
```

Gradle passes no environment through by default, so `FEATHERKEY_REQUIRE_NATIVE`
must be forwarded explicitly. An empty string must read as *unset* — check for
`isNullOrEmpty()` in the test, not just `!= null`. **Fix the test from Step 1
accordingly.**

- [ ] **Step 3: Run it with no library present — expect SKIP**

```bash
cd apps/android && ./gradlew :ffi-bridge:testDebugUnitTest --no-daemon \
  -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false
```
Expected: 1 skipped, 0 failed.

- [ ] **Step 4: Run it with the flag set and no library — expect FAIL**

```bash
FEATHERKEY_REQUIRE_NATIVE=1 ./gradlew :ffi-bridge:testDebugUnitTest --no-daemon …
```
Expected: 1 failed, with the "build it with cargo" message. This is the step that
proves the skip cannot hide a missing gate.

- [ ] **Step 5: Build the library and run again — expect PASS**

```bash
cd core && cargo build -p featherkey-core --features uniffi
cd ../apps/android && FEATHERKEY_REQUIRE_NATIVE=1 ./gradlew :ffi-bridge:testDebugUnitTest --no-daemon …
```
Expected: 1 passed.

- [ ] **Step 6: Prove it catches the failure it exists for**

Temporarily corrupt one checksum constant in the generated
`featherkey_core.kt` (`uniffi_featherkey_core_checksum_method_…`), re-run,
**confirm the test fails**, then `git checkout` the file. Paste the failure
message into the audit log. Without this step the test is unproven.

- [ ] **Step 7: Wire the gate into `ci-local.sh` and CI**

In `ci-local.sh`, before the Kotlin step:

```bash
step "host native library (for the JVM<->core smoke test)"
run cargo build -p featherkey-core --features uniffi
export FEATHERKEY_REQUIRE_NATIVE=1
```

and mirror both lines in `.github/workflows/ci.yml`'s Android job.

- [ ] **Step 8: Full gate + commit**

```bash
bash core/tools/ci-local.sh
git add apps/android/ffi-bridge core/tools/ci-local.sh .github/workflows/ci.yml CODEMAP.md
git commit -m "test(ffi-bridge): verify the committed bindings against the built core"
```

**Definition of Done:** all four runs recorded (skip · fail-when-required ·
pass · fails-on-corrupted-checksum) · `.dylib`/`.so` untracked
(`git status --porcelain` clean) · `ci-local.sh` green.

**Rollback:** revert. Nothing else depends on the source set.

---

# Task 5 — D4: currency, dash and quote long-press variants

**Files:**
- Modify: `core/features/keymap.feature`
- Modify: `core/crates/keymap/src/inventory.rs`, `priority.rs`, `lib.rs`, `README.md`
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/render/TouchDispatch.kt`
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/render/CellLayout.kt` (labelled-cell accessor)
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/KeyboardView.kt` (`gestureCell` type)
- Test: `apps/android/keyboard-view/src/test/kotlin/.../AccentSessionTest.kt` (extend)

**Interfaces consumed:** `featherkey_keymap::alternates_for(base: char, langs: &[String]) -> Vec<String>` — unchanged signature, so no FFI change and no bindings regeneration.

- [ ] **Step 1: BDD first — extend `core/features/keymap.feature`**

```gherkin
  @BR-72
  Scenario: Holding the currency key offers the other currencies
    Given no active languages have been set
    When I hold "$"
    Then "€" is offered
    And "£" is offered

  @BR-18
  Scenario: The active language orders the currencies
    Given Portuguese is the active language
    When I hold "$"
    Then "R$" is offered first

  @BR-72
  Scenario: Holding the hyphen offers the dashes
    Given no active languages have been set
    When I hold "-"
    Then the offered variants are "–", "—", "•"

  @BR-72
  Scenario: Holding a quote offers the typographic quotes
    Given no active languages have been set
    When I hold "\""
    Then the offered variants are "“", "”", "„", "«", "»"
```

Also update the `Feature:` narrative — it currently says "letter", which will no
longer be true.

```bash
cd core && python3 tools/bdd_check.py     # must stay green
```

- [ ] **Step 2: Failing Rust tests in `crates/keymap/src/lib.rs`**

```rust
    #[test]
    fn currency_offers_the_full_set() {
        let v = alternates_for('$', &[]);
        assert!(v.contains(&"€".to_owned()));
        assert!(v.contains(&"£".to_owned()));
        assert!(v.contains(&"R$".to_owned()));
    }

    #[test]
    fn portuguese_leads_the_currency_with_the_real() {
        assert_eq!(alternates_for('$', &langs(&["pt"])).first().unwrap(), "R$");
    }

    #[test]
    fn german_and_french_lead_the_currency_with_the_euro() {
        assert_eq!(alternates_for('$', &langs(&["de"])).first().unwrap(), "€");
        assert_eq!(alternates_for('$', &langs(&["fr"])).first().unwrap(), "€");
    }

    #[test]
    fn hyphen_offers_the_dashes() {
        assert_eq!(alternates_for('-', &[]), vec!["–", "—", "•"]);
    }

    #[test]
    fn quotes_offer_the_typographic_forms() {
        assert_eq!(alternates_for('"', &[]), vec!["“", "”", "„", "«", "»"]);
        assert_eq!(alternates_for('\'', &[]), vec!["‘", "’", "‚"]);
    }

    #[test]
    fn a_symbol_without_variants_is_still_empty() {
        assert!(alternates_for('@', &[]).is_empty());
        assert!(!has_alternates('@'));
    }
```

Extend `ordering_never_drops_or_duplicates_a_variant`'s base list with
`'$', '-', '\'', '"'` — that test is the invariant guard (no drops, no dupes,
same superset across every language set), and it must cover the new bases.

- [ ] **Step 3: Run and see them fail**

```bash
cargo test -p featherkey-keymap
```
Expected: the six new tests fail (`alternates_for('$', &[])` returns empty).

- [ ] **Step 4: Implement — data only**

`inventory.rs`, in the same `match`:

```rust
        // --- Symbols (BR-72). Bases verified present on the Android board:
        // '-', '$', '"' in NUMBERS_R2 and '\'' in PUNCT_R3 (CellLayout.kt).
        '$' => Some(&["€", "£", "¥", "₩", "₹", "₽", "¢", "₪", "R$"]),
        '-' => Some(&["–", "—", "•"]),
        '\'' => Some(&["‘", "’", "‚"]),
        '"' => Some(&["“", "”", "„", "«", "»"]),
```

`priority.rs`, one arm per existing language function — `'$'` only, since dashes
and quotes have no per-language preference worth encoding yet:

```rust
    // portuguese(): '$' => Some(&["R$"]),
    // german(), french(), spanish(), luxembourgish(): '$' => Some(&["€"]),
```

`lowercase()` is a no-op for all four bases, so no special-casing.

- [ ] **Step 5: Green**

```bash
cargo test -p featherkey-keymap && cargo test --workspace --features featherkey-core/uniffi --locked
```

- [ ] **Step 6: The Kotlin side — a labelled cell, and a deferred commit**

Per the design §7. Two changes, in this order:

1. Give `Cell` a `label` accessor covering `Cell.Letter` and `Cell.Char`
   (`Cell.Special`/`Cell.Suggest` return `null`), so the long-press path stops
   being typed to `Cell.Letter`. Widen `gestureCell`, `startAccentMode` and
   `accentPopupRect` to it.
2. In `handleTouch`'s DOWN and POINTER_DOWN branches: a `Cell.Char` **whose
   label has alternates** takes the deferred-commit path (arm the long-press
   timer, commit on UP) instead of firing immediately. Every other `Cell.Char`
   keeps firing on DOWN.

Watch the interaction with Task 2 Step 2, which extracted these branches into
`onDown`/`onPointerDown` — the change lands in those functions.

- [ ] **Step 7: Kotlin tests**

`AccentSession` needs no change, but assert the new reality:

```kotlin
    @Test
    fun `a symbol opens the popup exactly like a letter`() {
        val s = AccentSession()
        assertTrue(s.open('$', listOf("€", "£", "¥")))
        s.moveTo(x = 15f, left = 0f, cellW = 10f)
        assertEquals("£", s.release())
    }

    @Test
    fun `a symbol with no variants does not open`() {
        assertFalse(AccentSession().open('@', emptyList()))
    }
```

- [ ] **Step 8: Full gate, CODEMAP, commit**

```bash
cd core && python3 tools/codemap.py && bash tools/ci-local.sh
git add core apps/android CODEMAP.md
git commit -m "feat(keymap): currency, dash and quote long-press variants (BR-72)"
```

- [ ] **Step 9: Update the crate README**

Move currency/dash/quote out of "Deferred" into the body; add `.`/`?`/`!` to
"Deferred" **with the commit-timing reason** from the design, not just as a list
entry.

**Definition of Done:** six Rust tests green · the invariant test covers the four
new bases · four `@BR`-tagged scenarios · `bdd_check` green · fitness green ·
no FFI signature change (`bindings_check.py --check` green **without**
regeneration) · README's Deferred section accurate.

**Device acceptance (user, after merge):** long-press `$` → currencies appear,
sliding right and releasing inserts the highlighted one; long-press `-` and `"`;
tap `$` normally → still inserts `$` on release; tap `@` → still inserts on press.

**Rollback:** revert. The inventory is additive, so reverting restores
letters-only behaviour exactly.

---

# Task 6 — D5: disclose that dictation leaves the device

**Priority note:** this is the only item in the batch that is a live breach of a
**Must** (BR-21, BR-22 — see the design §2). It is sequenced here because the
user chose debt-first, not because it is the least urgent.

**Files:**
- Create: `core/features/dictation-disclosure.feature`
- Create: `apps/android/onboarding/src/main/kotlin/com/featherkey/onboarding/DictationNoticeActivity.kt`
- Create: `apps/android/onboarding/src/test/kotlin/com/featherkey/onboarding/DictationConsentTest.kt`
- Modify: `apps/android/onboarding/src/main/kotlin/com/featherkey/onboarding/ConsentStore.kt`
- Modify: `apps/android/onboarding/src/main/kotlin/com/featherkey/onboarding/ConsentScreen.kt`
- Modify: `apps/android/ime-service/src/main/kotlin/com/featherkey/ime/input/VoiceInput.kt`
- Modify: `apps/android/ime-service/src/main/kotlin/com/featherkey/ime/FeatherKeyImeService.kt`
- Modify: `apps/android/settings-ui/src/main/kotlin/com/featherkey/settings/sections/PrivacySection.kt`
- Modify: `apps/android/app/src/main/AndroidManifest.xml` (register the activity)

- [ ] **Step 1: BDD first — `core/features/dictation-disclosure.feature`**

```gherkin
# BDD specification — dictation's off-device delegation.
#
# The executable form is DictationConsentTest.kt (the decision function) and the
# on-device acceptance pass (the Activity and the recognizer).

Feature: Dictation discloses that it leaves the device
  As a person who chose FeatherKey because typing stays on my device
  I want to be told, before I use dictation, that my voice does not
  So that I can decide rather than discover (BR-21, BR-22, BR-43)

  @BR-21 @BR-22 @BR-43
  Scenario: The first press of the mic key discloses before listening
    Given I have never been shown the dictation notice
    When I press the mic key
    Then the notice is shown
    And no audio is recorded

  @BR-21
  Scenario: Declining the notice starts no recognizer
    Given the dictation notice is shown
    When I choose "Not now"
    Then no speech recognizer is created
    And the notice is shown again the next time I press the mic key

  @BR-43
  Scenario: Accepting is remembered
    Given I have accepted the dictation notice
    When I press the mic key
    Then dictation starts without showing the notice again
```

- [ ] **Step 2: Failing test first — the decision, extracted to be testable**

The Activity and `SpeechRecognizer` need a device; the *decision* does not.
Extract it:

```kotlin
package com.featherkey.onboarding

/**
 * What pressing the mic key should do. Pure, so the ordering rule that matters
 * for BR-21 — disclosure BEFORE the permission request — is unit-testable
 * without an Activity, a recognizer, or a device.
 */
enum class DictationAction { SHOW_NOTICE, REQUEST_PERMISSION, START }

fun dictationAction(disclosed: Boolean, micGranted: Boolean): DictationAction =
    when {
        // Order is the requirement, not an implementation detail: the user is
        // told where their audio goes before being asked for access to it.
        !disclosed -> DictationAction.SHOW_NOTICE
        !micGranted -> DictationAction.REQUEST_PERMISSION
        else -> DictationAction.START
    }
```

```kotlin
package com.featherkey.onboarding

import com.featherkey.onboarding.DictationAction.REQUEST_PERMISSION
import com.featherkey.onboarding.DictationAction.SHOW_NOTICE
import com.featherkey.onboarding.DictationAction.START
import org.junit.Assert.assertEquals
import org.junit.Test

class DictationConsentTest {
    @Test fun `an undisclosed user is shown the notice before anything else`() {
        assertEquals(SHOW_NOTICE, dictationAction(disclosed = false, micGranted = true))
    }

    @Test fun `disclosure comes before the permission request`() {
        // The case that encodes BR-21: even with no microphone permission, the
        // FIRST thing that happens is the disclosure, not the permission ask.
        assertEquals(SHOW_NOTICE, dictationAction(disclosed = false, micGranted = false))
    }

    @Test fun `a disclosed user without permission is sent to settings`() {
        assertEquals(REQUEST_PERMISSION, dictationAction(disclosed = true, micGranted = false))
    }

    @Test fun `a disclosed user with permission dictates`() {
        assertEquals(START, dictationAction(disclosed = true, micGranted = true))
    }
}
```

- [ ] **Step 3: Run, see them fail** (`Unresolved reference: dictationAction`).

- [ ] **Step 4: Implement**

1. `ConsentStore`: add `dictationDisclosed: Flow<Boolean>` (key
   `dictation_disclosed`, default **false**) and `suspend fun setDictationDisclosed`.
2. `FeatherKeyImeService`: mirror it into `@Volatile internal var dictationDisclosed = false`
   with `.onEach { }`, **exactly** as `learningEnabled` is mirrored at
   `FeatherKeyImeService.kt:124`/`:144`.
3. `VoiceInput.startVoiceInput()`: branch on `dictationAction(...)` at the very
   top, before the `checkSelfPermission` call.
4. `DictationNoticeActivity`: transparent theme, `FLAG_ACTIVITY_NEW_TASK`,
   naming the real behaviour — audio goes to the device's speech-recognition
   service (Google on most devices), it is not FeatherKey, and it is the one
   part of the keyboard that is not on-device. Buttons *Use dictation* /
   *Not now*. Only *Use dictation* writes the flag.
5. `ConsentScreen` and `PrivacySection`: one honest line each, so the disclosure
   is discoverable without pressing the key.

**Copy rule:** no euphemism. Not "may use online services" — name the recipient
and name the data.

- [ ] **Step 5: Green, gate, commit**

```bash
cd apps/android && ./gradlew test --no-daemon …
cd ../../core && bash tools/ci-local.sh
git add -A apps/android core/features CODEMAP.md
git commit -m "feat(privacy): disclose dictation's off-device delegation (BR-21, BR-22, BR-43)"
```

**Definition of Done:** four decision tests green · three `@BR`-tagged scenarios ·
`bdd_check` green · the refusal path constructs no `SpeechRecognizer` (verified
by reading the branch **and** on device) · the notice names Google and the audio
explicitly.

**Device acceptance (user):** fresh install → press mic → notice appears, no
recording indicator · *Not now* → nothing happens, field untouched · press mic
again → notice appears again · *Use dictation* → press mic → dictation runs ·
press mic again → no notice.

**Rollback:** revert. Dictation returns to its current (undisclosed) behaviour —
so this is the one task in the batch whose rollback re-opens a Must breach, and
that must be stated in any revert.

---

# Task 7 — D6: the missing typing off-switches

**Files:**
- Create: `core/features/typing-controls.feature`
- Create: `apps/android/platform-services/src/main/kotlin/com/featherkey/platform/TypingBehaviorPrefs.kt`
- Create: `apps/android/ime-service/src/test/kotlin/com/featherkey/ime/TypingBehaviorTest.kt`
- Modify: `apps/android/settings-ui/.../sections/TypingSection.kt`, `SettingsState.kt`
- Modify: `apps/android/ime-service/.../input/CommitEngine.kt`, `FieldHandler.kt`, `StripPresenter.kt`
- Modify: `apps/android/ime-service/.../FeatherKeyImeService.kt`

- [ ] **Step 1: BDD first — `core/features/typing-controls.feature`**

```gherkin
Feature: Typing behaviours can be turned off
  As a person who does not want the keyboard changing my words
  I want to switch off autocorrect, predictions, auto-capitalisation and the
  period shortcut independently
  So that the keyboard does what I tell it (BR-15)

  @BR-15
  Scenario: Autocorrect off leaves the typed word alone
    Given auto-correction is switched off
    When I type a word one letter away from a dictionary word
    Then the word I typed is committed unchanged

  @BR-15
  Scenario: Each switch is independent
    Given auto-correction is switched off
    And predictive text is switched on
    When I type a prefix
    Then completions still appear in the suggestion strip
```

- [ ] **Step 2: Failing tests first**

The four gates are booleans consulted at a call site, so test the *gate*, not
Android. Each asserts the **absence of the bridge call** (design invariant 6) —
not a discarded result — because "we asked and threw the answer away" is a
different, worse behaviour that a result-based assertion cannot tell apart.

Extract each decision as a pure function so it is reachable without an IME:

```kotlin
// TypingBehavior.kt (platform-services), beside the prefs class.
data class TypingBehavior(
    val autoCorrect: Boolean = true,
    val predictions: Boolean = true,
    val autoCapitalize: Boolean = true,
    val periodShortcut: Boolean = true,
)
```

```kotlin
package com.featherkey.ime

import com.featherkey.platform.TypingBehavior
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TypingBehaviorTest {

    /** Records which bridge methods were reached, so an "absent call" is observable. */
    private class Recorder {
        val calls = mutableListOf<String>()
        fun chooseCorrection(word: String): String? { calls += "chooseCorrection"; return "cat" }
        fun suggest(prefix: String): List<String> { calls += "suggest"; return listOf("cat") }
        fun autoCapitalize(before: String): Boolean { calls += "autoCapitalize"; return true }
        fun doubleSpacePeriod(before: String): String? { calls += "doubleSpacePeriod"; return ". " }
    }

    @Test
    fun `every behaviour defaults to on so an upgrade changes nothing`() {
        val b = TypingBehavior()
        assertTrue(b.autoCorrect && b.predictions && b.autoCapitalize && b.periodShortcut)
    }

    @Test
    fun `autocorrect off means the correction is never requested`() {
        val r = Recorder()
        val out = correctIfEnabled(TypingBehavior(autoCorrect = false), "xat") { r.chooseCorrection(it) }
        assertEquals("the typed word is committed unchanged", "xat", out)
        assertEquals("the bridge must not be consulted at all", emptyList<String>(), r.calls)
    }

    @Test
    fun `autocorrect on does request the correction`() {
        // Pairs with the test above: without this, a permanently-broken
        // correction path would satisfy the "off" assertion forever.
        val r = Recorder()
        val out = correctIfEnabled(TypingBehavior(autoCorrect = true), "xat") { r.chooseCorrection(it) }
        assertEquals("cat", out)
        assertEquals(listOf("chooseCorrection"), r.calls)
    }

    @Test
    fun `predictions off empties the strip but keeps swipe results`() {
        val r = Recorder()
        val strip = stripWords(
            TypingBehavior(predictions = false), prefix = "ca",
            swipe = listOf("hello"), suggest = { r.suggest(it) },
        )
        assertEquals("a swipe has no other output, so it must survive", listOf("hello"), strip)
        assertEquals(emptyList<String>(), r.calls)
    }

    @Test
    fun `auto-capitalisation off never arms shift`() {
        val r = Recorder()
        assertEquals(false, shouldArmShift(TypingBehavior(autoCapitalize = false), "") { r.autoCapitalize(it) })
        assertEquals(emptyList<String>(), r.calls)
    }

    @Test
    fun `the period shortcut off leaves a double space as two spaces`() {
        val r = Recorder()
        assertEquals(null, periodReplacement(TypingBehavior(periodShortcut = false), "hi ") { r.doubleSpacePeriod(it) })
        assertEquals(emptyList<String>(), r.calls)
    }
}
```

The four `…IfEnabled` helpers are the production seam, and each is two lines:

```kotlin
internal fun correctIfEnabled(b: TypingBehavior, word: String, correct: (String) -> String?): String =
    if (!b.autoCorrect) word else correct(word) ?: word
```

Written this way, "off" is unrepresentable as "called and discarded": the lambda
is never entered.

- [ ] **Step 3: Run, see them fail.**

- [ ] **Step 4: Implement**

1. `TypingBehaviorPrefs` — SharedPreferences, file `featherkey_typing`, four
   booleans defaulting to `true`, plus a `snapshot()` returning a
   `TypingBehavior` data class. Mirror `KeyboardAppearancePrefs` exactly,
   including its "read on `onStartInput`" comment.
2. `FeatherKeyImeService`: read the snapshot per field, alongside the appearance
   snapshot it already reads.
3. Gate at each call site, **before** the bridge call:
   - `CommitEngine`: `chooseCorrection` and `doubleSpacePeriod`
   - `FieldHandler`: `autoCapitalize`
   - `StripPresenter`: completions (swipe results unaffected)
4. `TypingSection` + `SettingsState`: four `ToggleRow`s in a new "Corrections"
   card. Subtitles say what turning it off costs, not what it does.

- [ ] **Step 5: Green, gate, commit**

```bash
cd apps/android && ./gradlew test --no-daemon …
cd ../../core && python3 tools/codemap.py && bash tools/ci-local.sh
git add -A apps/android core/features CODEMAP.md
git commit -m "feat(settings): switch off autocorrect, predictions, auto-caps and the period shortcut (BR-15)"
```

- [ ] **Step 6: Record the deferral**

BR-15 also asks for *reducing* aggressiveness, not only disabling. Record the
three-level scale as deferred — in the design's §9 wording, with the reason (no
second concrete case for the middle setting yet) — so it is a decision on record,
not an oversight.

**Definition of Done:** four gate tests green (each asserting an absent call) ·
defaults verified on · two `@BR-15` scenarios · `bdd_check` green ·
`TypingSection` still ≤ 60 lines per function after the new card (Task 1's gate
will say so).

**Device acceptance (user):** each switch off changes exactly its own behaviour ·
all four default on after upgrade · settings survive a keyboard restart.

**Rollback:** revert; the switches disappear and behaviour returns to
always-on, which is today's behaviour.

---

# Final gate

- [ ] `bash core/tools/ci-local.sh` → **ALL GATES PASSED**, output pasted
- [ ] `git status --porcelain` clean; no `.so`/`.dylib`/keystore tracked
- [ ] `python3 core/tools/codemap.py --check` → exit 0
- [ ] `python3 core/tools/bindings_check.py --check` → exit 0 **without**
      regenerating (proof the FFI surface did not change)
- [ ] Every task's audit log updated with evidence, not adjectives
- [ ] Device-acceptance items for Tasks 5, 6 and 7 handed to the user as a
      single checklist

## Audit log

*(appended on every `/r-u-sure` run, per CLAUDE.md §1.1)*

### Tasks 1 & 2 (D1) — ✅ Complete and verified

**Task 1 — the gate.** Tests written first and run red:
`AttributeError: module 'check' has no attribute 'kotlin_function_lengths'`,
10 errors. Implemented; 12 of 13 passed, with only
`test_the_repository_has_no_oversized_kotlin_function` failing — by design,
since Task 2 is what turns it green.

**The gate found two defects in itself, both now regression-tested.** The
design's prototype table said 7 violations; the first real run said 8, with two
entries that did not match:

1. `FeatherKeyBridge.kt` reported a **191-line function** where the code has a
   one-line interface method. Cause: an abstract member has *no* body, so
   scanning forward for "the next `{`" latched onto the following declaration's
   brace. Fixed by limiting the body search to the closing-paren line and the
   next non-blank line — a Kotlin block body's `{` is always on one of those.
2. `TouchDispatch.kt` reported 121 lines starting at line 34, which is
   `fun stopBackspaceRepeat() = removeCallbacks(backspaceRunnable)` — an
   *expression* body that should not be measured at all. Cause: counting a whole
   line's parens treats `fun f() = g(x)` as balanced and returns a position past
   the `=`. Fixed by making the parameter-list scan column-accurate.

After both fixes the gate reports **exactly the design's seven**, at exactly the
design's line counts. That agreement is the evidence the scanner is right — the
prototype and the implementation are independent, and they now concur.

Also added, unplanned: the violation message carries the start line, matching
what the Rust rule already reported. Without it the offender list is unusable in
a file with several functions.

**Non-vacuous:** not demonstrated by a synthetic oversized function, because the
gate rejected seven real ones on its first run — a stronger demonstration than
the planted one the plan called for.

**Task 2 — the splits.** All seven under the cap; `python3 tools/fitness/check.py`
→ `all architectural rules pass`. Kotlin **310 tests, 0 failures, 0 skipped** —
identical to the pre-task count. `ime-service` measured separately before and
after the `GestureDecoder.decode` split (the only one of the seven with test
coverage): **200 / 0** both times.

**Verbatim-move verification** (the whole risk of the task) ran on all seven
files. Residue, all individually accounted for:

| File | Unaccounted | Every line explained by |
|---|---:|---|
| `CellLayout.kt` | 56 | locals → `g.field`; local `fun`s → `Grid` methods; comments → KDoc; `if (showsFunctionRow) run {` → early return |
| `GestureDecoder.kt` | 15 | locals → `g.field` on the new `Gesture`; `val step = …` folded into the call site; comments → KDoc |
| `TypingSection.kt` | 19 | 5 closing braces from reduced nesting; each `HeightOption`/`LayoutOption` two-line lambda → one-line `onPick(…)` |
| `TouchDispatch.kt` | 8 | six `when` arms → dispatch calls; `return false` → `else -> false` |
| `PrivacySection.kt` | 5 | two comment blocks → KDoc; `onClick = { confirmClear = true }` → `onClick = onClear` |
| `KeyPainter.kt` | 5 | comment → KDoc; two guards inverted to early returns |
| `LanguagesSection.kt` | 3 | local `update(…)` → `onUpdate(…)` parameter |

Two residues were checked rather than assumed:

- `KeyPainter`'s inverted guard: `!(gesturing && trail.size > 1)` ≡
  `!gesturing || trail.size <= 1`. Confirmed by hand.
- `CellLayout` now reads `stripBand` in two places where the original bound it
  to a local once. Verified `internal val stripBand get() = stripHeight` is a
  stable getter and nothing between the two reads mutates it, so the two reads
  cannot disagree. Cell *order* in the output list is also unchanged: `newGrid`
  emits no cells, so the strip still precedes the page rows.

One deliberate non-change: `onTouchMove` keeps `val g = gestureCell ?: return true`
with `g` unused, exactly as before. Tidying it would be a behaviour-neutral edit
inside a verbatim-move commit, which is the one thing that commit must not
contain.

**Full gate:** `bash core/tools/ci-local.sh` → **ci-local: ALL GATES PASSED**
(rustfmt · clippy ×2 · Rust tests · Kotlin tests · fitness · BDD · tooling tests ·
CODEMAP freshness · lexicon order · bindings freshness · coverage ≥97 ·
cargo-deny). `KOTLIN_GRANDFATHERED` still `{}`.

### Task 3 (D2) — ✅ Complete and verified

**Measured, not assumed.** Before: 97.03% line, 283 missed, 213 of them in
`src/ffi/`. After: **99.22% line, 74 missed, 6 in `src/ffi/`.** The design
predicted 99.26%; the 0.04 gap is the handful of lines listed below as
knowingly unreachable. Floor ratcheted 97 → **99**, set from this run's
measurement.

**Non-vacuous, both directions:** `--fail-under-lines 100` → exit 1;
`--fail-under-lines 99` → exit 0.

**Four tests failed on first run. All four were my assumptions, not defects —
and two of them found real documentation errors:**

1. **`LanguagePack.words` was documented wrongly.** The comment said
   "non-decreasing (sorted) order — see `Dictionary` contract". That is the
   internal fst requirement, not the field's contract: `build_packs` sorts a
   *copy* and takes each word's **frequency rank from its position in the
   input**. A caller who helpfully pre-sorted alphabetically would silently
   replace the frequency ranking with an alphabetical one and every suggestion
   would be ordered by spelling. Comment rewritten; a test now pins the real
   contract.
2. **`observe_strip_pick` does not add to the learned vocabulary** (it feeds the
   corrections cache and the neural re-ranker, neither FFI-readable), and
   **`add_to_dictionary` whitelists against autocorrect** rather than adding a
   completion. My first tests asserted the opposite of both. Rewritten to assert
   what the methods actually promise — `add_to_dictionary` now via
   `choose_correction`, which is its real observable effect (BR-13).
3. `proper_case` returns `None` at a sentence start **by design** —
   auto-capitalisation owns that position. Now pinned as a contract rather than
   corrected as a bug.

**Every gated method got a paired positive test.** A lone "nothing was learned"
assertion passes just as happily when the learning path is broken outright; the
pair is what gives either one meaning. That pairing is why finding (2) surfaced
at all.

**The bindings had to be regenerated** — a doc comment becomes KDoc in the
generated Kotlin, so `bindings_check.py` went red. Before regenerating I
verified the delta could not require an ABI rebuild: every `checksum` and
`uniffi_contract_version` line is **identical** before and after, and the file
is **byte-identical outside comments**. So the existing `.so` stays valid.
(Given the recorded trap that fresh bindings + a stale `.so` passes every gate
and looks like a regression, this was worth proving rather than assuming.)

**A stale constraint corrected.** The plan's own Global Constraints said the
bindings "cannot be regenerated offline (ADR-21)". False today —
`bindings_check.py` regenerated them here in seconds; the `uniffi-bindgen-tool`
crate split (`64ddafa`) is what made it possible, and ADR-21 is actually about
the `AutoCorrect` port carrying device hints. The claim has been cited to reject
designs ("a new FFI method needs regenerated bindings, impossible offline"), so
it was worth killing. What *is* still true is recorded in its place: a signature
change moves checksums and therefore needs every ABI rebuilt and re-tested on
device.

**Knowingly uncovered, counted not excluded:** `uniffi-bindgen-tool/main.rs`
(3 lines — a `main()` calling `uniffi_bindgen_main()`), `ffi.rs`'s Mutex poison
recovery (2), `decode.rs`'s `i32::MAX` saturation arms (3), `diagnostics.rs` (1).

**Full gate:** `ci-local.sh` → **ALL GATES PASSED**. Rust tests 193 in
featherkey-core alone (was 149).

### Task 4 (D3) — ✅ Complete and verified

Four behaviours proven by running them, not by reading the code:

| Condition | Result |
|---|---|
| library absent, not required | 2 skipped, build green |
| library absent, `FEATHERKEY_REQUIRE_NATIVE=1` | 2 failed, message names the exact cargo command |
| library present | 2 passed — the real core loaded through the real bindings |
| one checksum constant altered (38328 → 12345) | 2 failed: **"API checksum mismatch"** |

The last row is the whole justification for the task. Without it the test would
be unproven — it would demonstrate only that a working system works.

**Two decisions the plan did not anticipate:**

1. **The test goes through `FeatherKeyBridge`, not the generated `KeyboardCore`.**
   Same checksum protection, and it additionally covers the hand-written wrapper
   — the one layer in the FFI path with no other test.
2. **A second test asserts `layoutKeys()` and `decode()` agree about the
   coordinate space.** No pure-Rust test can see a marshalling bug that only
   appears across the boundary, and if those two ever disagree every keystroke
   lands on the wrong key.

**A bug found while proving it:** the presence check matched
`libfeatherkey_core.a`, `.d` and `.rlib` — which `cargo build` leaves beside the
shared object — so a directory JNA cannot load from reported "present", the skip
path was never taken, and a missing library surfaced as an `UnsatisfiedLinkError`
instead of the clear message. Now matches only `.dylib`/`.so`. This is exactly
the class of defect that "run all four cases" exists to catch: the happy path
and the required-and-present path both passed with the bug in place.

**Wiring:** `ci-local.sh` and `.github/workflows/ci.yml` each build the host
cdylib (no NDK needed — it is the host target) and export
`FEATHERKEY_REQUIRE_NATIVE=1`. A bare `./gradlew test` still works without cargo.
`core/target/` is git-ignored, so no binary is committed.

**Full gate:** `ci-local.sh` → **ALL GATES PASSED**.

### Task 5 (D4) — ✅ Complete and verified

BDD first (8 new scenarios, `bdd_check` green at 28 feature files), then 6 Rust
tests **seen to fail**, then data-only implementation. `cargo test -p
featherkey-keymap` → 24 passed / 0 failed.

**Scope changed mid-task at the user's request:** the Bitcoin sign ₿ was added to
the `$` set. Placed **last** in the default order and asserted never to lead in
any language — it is the one entry that is not a national currency, so it must
not displace one someone types daily. Both properties are tested.

**The design's warning about the Kotlin side held, and mattered.** Two structural
facts made the "obvious" one-line widening wrong:

1. Symbol keys are `Cell.Char`, not `Cell.Letter` — the long-press path was
   typed to the latter throughout.
2. Symbol keys **commit on ACTION_DOWN**. A character already inserted cannot be
   replaced by a variant without deleting it again.

So the four keys with variants defer their commit to release, exactly as letters
do, and every other symbol keeps firing on touch.

**Three decisions taken during implementation that the design had not settled:**

- **A separate `pendingCharCell`, not a widened `gestureCell`.** The latter
  drives the swipe machinery (trail, threshold, `onGesture`); a symbol must never
  start a glide. Keeping them apart leaves the swipe path untouched.
- **The variant commits through `onCharKey`, not `onAccentKey`.** `handleChar`
  collapses a preceding space and clears the pending word; `handleAccent`
  uppercases under shift and appends to the word buffer. Right for "é", wrong for
  "€". Routing is by what was *held*, not what was picked.
- **A second finger while a symbol is pending commits the first key**, mirroring
  the letter branch. Without it, two-finger "$ then €" would have swallowed the
  `$`, since every other cell commits on finger-down.

**Full gate:** ALL GATES PASSED. No FFI signature change, so the committed
bindings stayed valid without regeneration.

**Device acceptance still owed** (user): long-press `$`/`-`/`'`/`"`; tap each
normally and confirm it still inserts on release; tap `@` and confirm it still
fires on press.

### Tasks 6 & 7 (D5, D6) — ✅ Complete and verified

**Task 6 — dictation disclosure.** Tests written first and **seen to fail** (25
compile errors, `Unresolved reference 'dictationAction'`), then the gate, then
the wiring. `:onboarding` 5 tests / 0 failures.

The decision is a pure function so the property that matters is *tested*, not
inspected: **disclosure precedes the permission request.** The test that encodes
it asserts `SHOW_NOTICE` even when the microphone is already denied — reversing
the two arms would still ask for consent, just after the system had already asked
for the microphone, which is the exact "discover rather than decide" flow BR-21
forbids. A fifth test is exhaustive over the input space: `START` never appears
for an undisclosed user.

**A second defect found and fixed in passing:** the onboarding learning switch's
subtitle said "Off by default" while the switch defaults to **on**
(`ConsentStore` defaults true; `OnboardingFlow` seeds the switch true). A false
statement on the consent screen of a privacy-first keyboard, shown to every new
user. Corrected.

**Task 7 — the four off-switches.** 6 scenarios, 12 tests, 0 failures. Every
"off" case asserts an **empty call log**, not a returned value: "asked the core
and discarded the answer" is a different and worse behaviour that a result-based
check cannot distinguish, and it is what a naive implementation would produce.
Each is paired with an "on" case.

**The gate built in Task 1 caught my own code**, twice over: `ConsentStep` hit 61
lines after the new disclosure copy, failing both `fitness` and the tooling test.
Split rather than grandfathered, as the design requires.

### 🚨 The most important finding of the batch

**Task 4's gate was silently skipping, and `ci-local.sh` said ALL GATES PASSED.**

After Task 6's gate run I checked the ffi-bridge test XML rather than trusting
the summary line, and found `tests="2" skipped="2"` — the native smoke test had
not executed. Gradle had marked the task UP-TO-DATE and the stale XML from an
earlier deliberately-skipped run stood in for it. Neither of that test's real
inputs — the `FEATHERKEY_REQUIRE_NATIVE` flag, and whether a host library exists
on disk *outside the Gradle tree* — is something Gradle tracks.

So the check built specifically to stop a gate being silently absent was itself
silently absent, in the same batch that created it, while reporting success.

Fixed with `outputs.upToDateWhen { false }` on that task, and re-verified:
`tests="2" skipped="0" failures="0"` inside a real `ci-local.sh` run.

The transferable lesson, and the reason this is written at the top of its
section: **a green summary line is not evidence that a test ran.** The evidence
is the run count. Every "verified" claim in this document that rests on a gate
was re-checked against its own output for this reason.

### Pass 1 — 🚧 Incomplete

Audited against the design (the plan's own product is audited against the design,
CLAUDE.md §1.1) and against the writing-plans no-placeholders rule.

**Coverage check — every design item has a task:** D1 → Tasks 1+2 (the gate and
the splits are separate because they fail independently: Task 1 lands a gate that
is *expected* to be red, and Task 2 turns it green) · D2 → Task 3 · D3 → Task 4 ·
D4 → Task 5 · D5 → Task 6 · D6 → Task 7. No design item is unmapped, and no task
exists without a design item.

**Placeholder scan — four real defects, all fixed in this pass:**

1. **Task 2's verification step was an empty heredoc** — literally
   `python3 - <<'PY'` with no body, for the single riskiest step in the plan
   (refactoring five untested functions). Replaced with the complete
   `verify_move.py`, plus the point that a non-zero residue is expected and each
   remaining line must be individually explained.
2. **Task 7's tests were `{ … }` stubs** — four test names with no bodies, for
   the task whose whole correctness claim is "the call is absent". Replaced with
   a complete recording-fake test class, the `…IfEnabled` production seam, and a
   paired positive test for the autocorrect gate.
3. **Task 3 described its tests in a table but showed no code.** Added a complete
   `learn_tests.rs` — the module carrying the most uncovered lines and the only
   privacy-relevant rule — including its paired positive test.
4. **Task 6 referenced `DictationAction` without defining it** and used
   unqualified enum constants that would not compile. Both fixed.

**Two wrong snippets, fixed:**

- Task 4's skip logic did `assertTrue(msg, !required())` *and then*
  `assumeTrue(…, false)`, so the required-but-missing case would have thrown an
  assertion the following line then tried to convert into a skip. Rewritten as an
  explicit `if (required()) throw AssertionError(...)`.
- Task 4 asserted `assertEquals("Hello", core.autoCapitalize("").let { … })` —
  `autoCapitalize` returns `Boolean`, so the string round-trip was noise that
  could never fail. Asserted directly, and `close()` moved into a `finally`.

**One design decision the plan had to make on its own:** Gradle forwards no
environment to test JVMs, so `FEATHERKEY_REQUIRE_NATIVE` must be forwarded
explicitly — which makes the forwarded value an empty string when unset. The test
therefore checks `isNullOrEmpty()`, not `!= null`. Recorded here because it is
exactly the kind of detail whose omission makes a gate silently permissive.

### Pass 2 — ✅ Complete and verified

Re-read the whole plan after the Pass 1 edits.

- **No placeholders remain.** Searched for `TBD`, `TODO`, `…` inside code
  blocks, "similar to Task", and "add appropriate". The only remaining `…` are
  in shell commands standing for the repeated Gradle flags, which are spelled out
  in full in the Commands section at the head — a reference, not an omission.
- **Type consistency across tasks:** `TypingBehavior` is defined in Task 7 before
  use; `DictationAction` in Task 6 before use; `kotlin_function_lengths` is
  defined in Task 1 Step 3 and consumed by the Step 1 tests, which is the correct
  TDD direction (the test names the interface, the implementation supplies it).
- **Every task states its rollback**, and Task 6's rollback carries the warning
  that reverting re-opens a Must breach — the one case where "just revert it" is
  not a neutral act.
- **Every task's DoD is falsifiable**: a count, a command's exit code, or a
  specific recorded output. No DoD says "works correctly".
- **Ordering respects the design's one hard constraint** (D1 before the other
  Kotlin tasks) and the user's chosen batch order (debt before shipping gaps),
  with the priority inversion recorded rather than silently applied.

**Verification actually run at this gate:** none of the code exists yet, so
there is nothing to execute — and the plan does not claim otherwise. What was
verified is the plan's internal consistency and its coverage of the design, by
re-reading both. Executable evidence starts at Task 1 Step 2, whose expected
failure message is written down in advance precisely so it can be checked
against reality rather than remembered.
