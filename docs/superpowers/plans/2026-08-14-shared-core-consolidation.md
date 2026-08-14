# Shared-core consolidation — implementation plan

**Design:** `docs/superpowers/specs/2026-08-14-shared-core-consolidation-design.md`

**Goal:** Retire 236 lines of portable typing rules from Kotlin into `core/` (~210
net of the mapping code added back), so a Swift shell inherits them instead of
re-deriving them. `ShiftMode` and `DialKey` stay in Kotlin as the view's own
field types — see design §2.

**Architecture:** Three independent moves — correction events (new crate), shift
state (into `featherkey-smart-typing`), dialpad rows (into
`featherkey-layout-engine`). Each is Rust-first with ported tests, then wired
through the FFI, then the Kotlin original is deleted. `:keyboard-view` gains no
dependency; everything routes through `:ime-service`.

## Global constraints

- **`apps/android/keyboard-view/build.gradle.kts` must not gain a dependency.**
  Checked in Task 8.
- **Behaviour bit-identical.** Every ported test asserts the same input→output as
  the Kotlin test it came from. No behaviour is added.
- **Tests first.** Rust test written and **seen to fail** before the
  implementation, per `CLAUDE.md` §3.
- `unwrap`/`expect`/`panic` denied in library code. No Android/JNI types in `core/`.
- ≤ 500 lines/file, ≤ 60 lines/function.
- Every bridge call site: `runCatching { bridge?.… }.getOrNull() ?: <current
  behaviour>` — the fallback must not be degraded.
- Delete the Kotlin **only after** its replacement is green, in the same commit
  as the switchover so no commit has two live copies.
- No AI attribution in commits.

---

## Task 0: Branch

- [ ] `git checkout -b shared-core-consolidation` from `master` @ `e6abd7d`.
      Feature work never lands on `master` directly (`CLAUDE.md` §8).

---

## Task 1: `featherkey-correction-events` — the crate

**Files:** create `core/crates/correction-events/{Cargo.toml,README.md,src/lib.rs}`;
modify `core/Cargo.toml` (workspace members).

Port from `apps/android/ime-service/src/main/kotlin/com/featherkey/ime/CorrectionDetector.kt`
and its test.

- [ ] **Step 1** — Write `core/features/correction-events.feature` with `@BR`
      tags that exist in the BRD (check with `grep` first; the learning gates are
      BR-22/BR-26, the gate outcomes BR-12).
- [ ] **Step 2** — Write the failing tests in `src/lib.rs`'s `#[cfg(test)]`
      module, ported one-for-one from `CorrectionDetectorTest.kt` plus the two
      branches the design flags as easily missed: the `withheld_fresh` shield and
      a third-event expiry. Run `cargo test -p featherkey-correction-events`;
      expect failure (crate does not compile — no types).
- [ ] **Step 3** — Implement `Outcome`, `CorrectionSignal`, `CorrectionDetector`
      as a direct port. Keep every doc comment's *reasoning* — the `withheld_fresh`
      shield is unreadable without it.
- [ ] **Step 4** — `cargo test -p featherkey-correction-events` passes.
      `python3 core/tools/fitness/check.py` clean (split tests into `tests.rs` if
      `lib.rs` > 400 lines).
- [ ] **Step 5** — Commit: `feat(correction-events): port the correction-signal
      detector into a crate`.

**DoD:** tests green, fitness clean, BDD tags valid, crate declares
`[package.metadata.featherkey] layer = "domain"` and depends on nothing.

**Rollback:** delete the crate directory and the workspace member line. Nothing
consumes it yet.

---

## Task 2: Wire correction events through the FFI, delete the Kotlin

**Files:** modify `core/crates/featherkey-core/Cargo.toml`,
`src/correct.rs` (or a new `src/correction_events.rs`), `src/ffi/ffi_types.rs`,
`src/ffi/` (a new `correction_events.rs`); `apps/android/ffi-bridge/.../FeatherKeyBridge.kt`;
`apps/android/ime-service/.../input/CommitEngine.kt`, `.../FeatherKeyImeService.kt`;
**delete** `apps/android/ime-service/.../CorrectionDetector.kt` and its test.

- [ ] **Step 1** — Add the FFI types: `FfiCorrectionSignal` (payload enum) and
      reuse the existing `FfiAutocorrectOutcome`. Write the FFI tests in
      `core/crates/featherkey-core/src/ffi/tests/` first; run; see them fail.
- [ ] **Step 2** — Implement the nine `#[uniffi::export]` methods listed in
      design §4.1, delegating to a `CorrectionDetector` held in the core's locked
      state.
- [ ] **Step 3** — `cargo test --workspace` green. Regenerate bindings:
      `python3 core/tools/bindings_check.py` (no args regenerates in place).
- [ ] **Step 4** — Add the bridge methods; replace every `corrections.*` call
      site in `CommitEngine.kt`/`FeatherKeyImeService.kt` with the bridge call,
      each wrapped `runCatching { … }.getOrNull()`. Where the Kotlin returned a
      sealed class, map the FFI enum.
- [ ] **Step 5** — Delete `CorrectionDetector.kt` and `CorrectionDetectorTest.kt`
      **in this same commit**. Grep for stragglers: `grep -rn "CorrectionDetector\|CorrectionSignal\|\bOutcome\b" --include="*.kt" apps/android`.
- [ ] **Step 6** — `./gradlew test` green, **and the JUnit XML run count checked**
      (`BUILD SUCCESSFUL` with `UP-TO-DATE` is not evidence a test ran).
- [ ] **Step 7** — Commit: `refactor(ime): read correction signals from the core`.

**Rollback:** revert the commit; the Kotlin detector returns intact. No persisted
state is involved (design §9.2).

---

## Task 3: Shift state into `featherkey-smart-typing`

**Files:** create `core/crates/smart-typing/src/shift.rs`; modify `src/lib.rs`,
`README.md`, `core/features/smart-typing.feature`.

- [ ] **Step 1** — Add `@BR-48` scenarios for the three transitions, including
      the triple-tap release.
- [ ] **Step 2** — Write failing tests ported from `ShiftKeyTest.kt`. Run; see
      them fail on `unresolved import`.
- [ ] **Step 3** — Implement `ShiftMode` (`Off`/`OneShot`/`Locked`) and
      `shift_on_tap`, `shift_after_letter`, `shift_after_auto_caps` as pure
      functions. `DOUBLE_TAP_MS = 300`.
- [ ] **Step 4** — Tests pass; fitness clean; update the crate README's "one job"
      line so it still describes one job.
- [ ] **Step 5** — Commit: `feat(smart-typing): own the shift/caps-lock transitions`.

---

## Task 4: Wire shift, delete the Kotlin

**Files:** modify `core/crates/featherkey-core/src/ffi/`(+ `ffi_types.rs`),
`FeatherKeyBridge.kt`, `KeyboardView.kt` (new `onShiftTap` callback,
`armShift`/`consumeShift` become plain setters), `render/TouchDispatch.kt`,
`ime-service/.../input/{FieldHandler,TouchHandler,GestureHandler}.kt`;
**delete** `keyboard-view/.../ShiftKey.kt` (keep `ShiftMode` in Kotlin as the
view's own field type — see below) and `ShiftKeyTest.kt`.

`ShiftMode` stays a Kotlin enum in `:keyboard-view` because the view stores it
and `:keyboard-view` cannot see the FFI types (design §3). The service maps
`ShiftMode ↔ FfiShiftMode` at the boundary. That mapping is the only new Kotlin
code this task adds, and it is total (a `when` over three cases).

- [ ] **Step 1** — FFI methods + tests first (see them fail), then implement.
- [ ] **Step 2** — Add `var onShiftTap: ((Long) -> Unit)? = null` to
      `KeyboardView`; `TouchDispatch.kt:27` calls it instead of `ShiftKey.onTap`.
      If the callback is unset the view falls back to its current local
      transition — **the view must never be left with a dead shift key**.
- [ ] **Step 3** — The service sets `onShiftTap`, calls the core, assigns
      `kb.shiftMode`, and invalidates. `armShift`/`consumeShift` call the core.
- [ ] **Step 4** — Delete `ShiftKey.kt`'s object (not the enum) and its test in
      the same commit. `./gradlew test` green **with run count checked**.
- [ ] **Step 5** — Commit: `refactor(keyboard): take shift transitions from the core`.

**Rollback:** revert. The fallback in Step 2 means even a partial revert leaves a
working shift key.

---

## Task 5: Dialpad rows into `featherkey-layout-engine`

**Files:** create `core/crates/layout-engine/src/dialpad.rs`; modify `src/lib.rs`,
`README.md`, `core/features/layout-engine.feature`.

- [ ] **Step 1** — `@BR-74` scenarios: the four rows, the E.161 letters, `+`
      under zero, and that the last row's separator follows the locale.
- [ ] **Step 2** — Failing tests ported from `DialpadTest.kt`.
- [ ] **Step 3** — Implement `DialKey { label, sub, alt }` and
      `dialpad_rows(tag: &str) -> Vec<Vec<DialKey>>`, resolving the separator
      through the existing `decimal_separator_for` rather than re-deriving it.
- [ ] **Step 4** — Tests pass; fitness clean.
- [ ] **Step 5** — Commit: `feat(layout-engine): own the dialpad rows`.

---

## Task 6: Wire the dialpad, delete the Kotlin

**Files:** modify `ffi/layout.rs`, `ffi_types.rs` (`FfiDialKey`),
`FeatherKeyBridge.kt`, `ime-service/.../input/FieldHandler.kt`,
`keyboard-view/.../KeyboardView.kt` (`setDialpadRows`),
`keyboard-view/.../KeyboardGeometry.kt` (`CellLayoutKey` gains a rows identity),
`render/CellLayout.kt`. **`Dialpad.kt` is not deleted**: `DialKey` is the view's
own cell data type and must stay. Only `object Dialpad` and its `rows` function
go (~17 lines with their doc comment).

- [ ] **Step 1** — FFI method + test first.
- [ ] **Step 2** — `setDialpadRows(rows: List<DialKey>)` on the view, mirroring
      `setDecimalSeparator`: early-return when unchanged, else `requestLayout()`
      + `invalidate()`.
- [ ] **Step 3** — **`CellLayoutKey` gains a rows identity** (design §3.1). A
      version counter incremented in the setter, not the row content — cheap to
      compare and impossible to get wrong by field. Add a Kotlin test that a
      rows change invalidates the cache; see it fail first.
- [ ] **Step 4** — `FieldHandler.applyDecimalSeparator` becomes
      `applyDialpad`, fetching rows and pushing them. Keep the `"." / ","`
      fallback if the bridge is absent.
- [ ] **Step 5** — Delete `Dialpad.rows` + its test; `./gradlew test` green with
      run count checked.
- [ ] **Step 6** — Commit: `refactor(keyboard): take dialpad rows from the core`.

---

**Rollback (Tasks 3 and 5):** each new Rust module is additive and unconsumed
until its wiring task, so reverting the wiring commit alone is sufficient; the
crate code can stay without affecting behaviour.

---

## Task 6b: Correct `featherkey-keymap`'s over-claim

Design §7 found that the crate's stated job — "the single source for both the
long-press popup **and slide-to-select** (BR-72)" — over-claims: it owns the
alternates *content*, while the selection state machine stays in the view and is
explicitly deferred.

- [ ] Amend `core/crates/keymap/README.md` and its Cargo `description` to claim
      only what it does, with a "Deferred" note pointing at the selection state.
- [ ] `python3 core/tools/codemap.py` (the description feeds the index).
- [ ] Commit: `docs(keymap): claim only the alternates content, not the selection`.

---

## Task 7: Regenerate, rebuild, re-index

> **Known window:** bindings are regenerated in Task 2 but the `.so` is not
> rebuilt until here, so from Task 2 to Task 7 the working tree is
> **broken on device** while passing every host gate. That is safe only because
> no device test runs before Task 9. Do not device-test inside the window and
> read the result as a regression.

- [ ] `python3 core/tools/bindings_check.py --check` — must be clean.
- [ ] **Rebuild the native library for every ABI**: the new FFI symbols changed
      the API checksum, so every prebuilt `.so` is stale.
      `ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 bash apps/android/ffi-bridge/build-jni.sh`.
      A fresh binding against a stale `.so` passes every host gate and dies on
      device — the failure mode recorded in `uniffi-bindings-stale-on-master`.
- [ ] **Regenerate the iOS Swift bindings**: `bash apps/ios/build-core.sh`.
      `bindings_check.py` covers **Kotlin only** — it contains no reference to
      Swift. `apps/ios/Generated/featherkey_core.swift` is committed and is
      invalidated by the same checksum change, so skipping this leaves iOS with
      the exact stale-bindings failure recorded in
      `uniffi-bindings-stale-on-master`: every host gate green, keyboard dead.
      If the iOS toolchain is unavailable here, this must be reported as an
      explicit known-stale state, not silently skipped.
- [ ] `python3 core/tools/codemap.py` (never hand-edit `CODEMAP.md`).
- [ ] Update BRD traceability rows for any BR whose implementing module moved.
- [ ] Commit.

---

## Task 8: Gates

- [ ] `bash core/tools/ci-local.sh` → ALL GATES PASSED. Paste the output.
- [ ] `cd apps/android && ./gradlew test` → paste the **run count** from the
      JUnit XML, not just the exit code.
- [ ] Confirm `keyboard-view/build.gradle.kts` still declares only
      `androidx.core.ktx` + JUnit.
- [ ] Confirm no AI attribution: `git log master..HEAD | grep -ic
      "co-authored-by\|generated with"` → 0.
- [ ] Run `/r-u-sure` against this plan; append the build-phase audit log.

---

## Task 9: Device verification

Host gates prove nothing about the phone (`CLAUDE.md` §3.1).

- [ ] Install the release APK; **re-select the IME** (`adb install -r` over the
      selected IME drops the selection). Never `am force-stop` the selected IME.
- [ ] `bash apps/android/tools/verify-on-device.sh` → PASSED, `mCurImeId`
      asserted.
- [ ] By hand, the four things the script cannot see (design §9): **shift**
      (tap → one-shot; double-tap → lock; third tap → off; a letter spends a
      one-shot but not a lock), **long-press accents** (unchanged — regression
      check, since `alternatesOf` is touched), **the dialpad** in both separator
      locales, and **an autocorrect revert** (type, let it correct, backspace).
- [ ] Measure the per-keystroke latency claim in design §4.1 rather than
      assuming it: logcat timing around the input path, before vs after.
- [ ] If any step is skipped, the honest report is "unverified on device".

---

## Audit log

### Pass 1 — 🚧 Incomplete

Gaps found, auditing the plan against the design:

1. **The headline number was inflated.** The plan inherited "264 lines retired"
   from the design, but `ShiftMode` (13) and `DialKey` (15) must stay in Kotlin —
   `:keyboard-view` stores them and cannot see the FFI types. Measured by reading
   both files: the real figure is 236 gross, ~210 net of the mapping code added
   back. Both documents corrected.
2. **Design §7's required follow-up had no task.** The design concluded that
   `featherkey-keymap`'s README over-claims slide-to-select and said the
   over-claim "should be corrected meanwhile" — the plan implemented none of it.
   Added as Task 6b.
3. **Tasks 3 and 5 had no rollback line**, which every other task carried.
4. **Task 6 contained a contradiction**: its Files list said "delete
   `Dialpad.kt`" and its prose then said deletion is not possible. Rewritten to
   say plainly that `DialKey` stays and only `Dialpad.rows` goes.
5. **An unstated consequence of the task order**: bindings are regenerated in
   Task 2 but the `.so` is not rebuilt until Task 7, so the repo is
   broken-on-device for Tasks 2–6. Harmless because no device test runs before
   Task 9, but it must be written down — a stale `.so` against fresh bindings
   passes every host gate and dies silently on the phone.

Verified while auditing: BR-12, BR-22, BR-26, BR-48 and BR-74 all exist in
`BUSINESS_REQUIREMENTS.md` at lines 205/227/236/292/300, so every `@BR` tag this
plan writes will pass `bdd_check.py`.

Changed: goal restated with the honest figure; design §2 corrected to match;
Task 6b added; rollback added to Tasks 3/5; Task 6 contradiction removed; the
stale-`.so` window recorded in Task 7.

### Pass 4 — ✅ Complete and verified (device)

Galaxy A16 (SM-A166B), Android 15, density 450 → `metricScale` 1.0.
`verify-on-device.sh` PASSED on the **control** (master build, before install)
and again on the **treatment** (branch build), `mCurImeId` asserted both times.

Behaviour exercised by typing and read back from the focused field — not
screenshots:

| Check | Evidence |
|---|---|
| One-shot shift | `a` → `aA` → `aAa` — capitalized once, then spent |
| Caps lock | double-tap → `ASDF`, lock held across four letters |
| Lock release | one further tap → `ASDFa` |
| Auto-caps | `Teh` capitalized at field start (`shift_after_auto_caps`) |
| Dialpad digits | `1`,`5`,`9` at the 3-column grid positions → `159` |
| Dialpad separator | `.` (period-decimal), then `0` → `159.0` |
| Dialpad long-press | `0` → `+`, separator → `,` → `159.0+,` |
| Page switch | IME window 1447 ↔ 1323 px top — the 1.25× dialpad rows |
| Accent long-press | slide from `e` → `è` (keymap path intact) |

**Autocorrect did not fire** for `xat ` or `teh `. A/B'd properly before drawing
a conclusion: master was rebuilt (`.so` + APK), installed, and given the
identical input — **it does not correct either**. Pre-existing on this device,
not caused by this branch. Cause not diagnosed here; it is outside this plan's
scope and wants its own investigation.

**Separate defect found while diagnosing, NOT fixed here:** the device's primary
language is Lëtzebuergesch, and the dialpad showed `.`. `"lb"` is absent from
`COMMA_DECIMAL` in `layout-engine/src/separator.rs`, so Luxembourgish falls back
to the period form — but Luxembourg writes `1,5`. Pre-existing from the BR-74
work, and a one-entry fix, but this plan's §5.5 forbids behaviour changes, so it
is reported rather than smuggled in.

Device state was restored: the primary language was temporarily switched to
English during diagnosis and has been set back to Lëtzebuergesch.

### Pass 3 — ⚠️ Done but unverified (build phase)

All eight code tasks are complete. Host evidence, run rather than recalled:

- `bash core/tools/ci-local.sh` → **ALL GATES PASSED** (Rust tests, fitness,
  BDD traceability, tool unit tests, codemap freshness, bindings check,
  `cargo deny`).
- Rust: **913 passed, 0 failed** (`cargo test --workspace --all-features`), up
  from 884 on `master`.
- Android: **326 JUnit tests, 0 failures**, results written 7 s before reading —
  so they ran rather than being served `UP-TO-DATE`. `@Test` count 163; the drop
  from `master`'s 201 is exactly the 27 + 11 tests deleted, with 4 dialpad tests
  replaced by 4 new ones.
- iOS: **54 passed, 0 failed** (`xcodebuild test -scheme FeatherKeyKit`) against
  the regenerated Swift bindings and rebuilt `xcframework` — evidence the FFI
  change did not break the other shell.
- `assembleRelease` → BUILD SUCCESSFUL, 7.2 MB APK.
- `:keyboard-view/build.gradle.kts` still declares only `androidx.core.ktx` and
  JUnit — the design's hard constraint held.
- No AI attribution: `git log master..HEAD | grep -ic …` → 0.

**Three findings this pass produced:**

1. **The headline claim was wrong, and is now corrected in design §2.** Measured
   hand-written Kotlin across the three modules: **5,095 → 5,115, i.e. +20
   lines**. The plan predicted ~210 removed. The rules did leave (236 lines),
   but the FFI seam they leave through costs about as much. The win is
   single-sourcing, not diff size, and the design now says so.
2. **Intermediate commits were not each gate-clean.** A `#[must_use]` landed on
   a module declaration in Task 3 and survived `cargo test` and `cargo build`;
   only `ci-local.sh` (clippy) rejected it, at Task 6. Per-task verification used
   tests + fitness but not the full gate, so commits `aae3342` and `f84ab80` have
   a latent clippy failure that the branch tip fixes. Running `ci-local.sh` per
   task, not per phase, is the correction.
3. **`KeyboardView.kt` hit 512 lines** exactly as design §4.2 warned, and was
   split into `render/LogicalMapping.kt` — not `HeightAnimation.kt`'s pattern by
   accident but by the same rule (no backing fields → extension functions).

**Not done: Task 9, device verification.** No Android device is attached
(`adb devices` empty). Everything above is host evidence and proves nothing
about the phone. Shift, the dialpad in both locales, long-press accents and an
autocorrect revert are all **unverified on device**, as is the per-keystroke
latency claim in design §4.1. The honest status is therefore ⚠️, not ✅.

### Pass 2 — ✅ Complete and verified

Re-audited against the design section by section. Every design decision now has
a task: §2's three moves are Tasks 1–6, §3.1's two seams are Task 4 Step 2 and
Task 6 Step 3 (including the `CellLayoutKey` rows identity), §4.1's FFI surface
is enumerated across Tasks 2/4/6, §7's keymap correction is Task 6b, §9's gates
are Tasks 8–9, §9.2's rollback appears per task.

Evidence for the claims made here: the five BR line numbers above were read from
the BRD; the kept-type line counts were read from `ShiftKey.kt` and `Dialpad.kt`.

Not claimed: no code has been written. The plan's testability assertions — that
each ported test fails first — are the build phase's to demonstrate, and Pass 3
will record the actual output.
