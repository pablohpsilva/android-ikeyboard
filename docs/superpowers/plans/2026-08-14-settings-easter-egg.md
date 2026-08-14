# Plan — seven-tap easter egg on the Voice typing card (BR-75)

Design: `docs/superpowers/specs/2026-08-14-settings-easter-egg-design.md`
Branch: `easter-egg` (cut from `master` @ `c330b3a`)

Four increments, each independently verifiable. Order matters: the BR must
exist before the feature file references it, the crate before the FFI export,
and the FFI export before the shell can call it.

---

## Increment 1 — the requirement and its BDD scenarios

**Files**
- Modify: `BUSINESS_REQUIREMENTS.md` (§8.11 table, add BR-75)
- Create: `core/features/easter-egg.feature`

**Steps**
1. Add the BR-75 row exactly as written in design §2.
2. Write four `@BR-75` scenarios: sixth tap silent; seventh reveals; the count
   restarts (eighth silent); the fourteenth reveals again.
3. Run `python3 core/tools/bdd_check.py` → must pass (tags resolve to a real BR).

**Red first:** write the feature file *before* the BR row, run `bdd_check.py`,
and see it fail with "unknown requirement BR-75". That proves the traceability
gate is actually watching this file rather than passing vacuously. Then add the
BR row and see it pass.

If it does **not** fail, stop: that is a finding about the gate, not a
convenience. It would mean `bdd_check.py` accepts tags for requirements that do
not exist, and every `@BR-` tag in the repo is decorative. Report it before
continuing.

**DoD:** `bdd_check.py` exits 0. No Rust yet.

**Rollback:** delete the feature file, revert the BRD row.

---

## Increment 2 — `featherkey-easter-egg`

**Files**
- Create: `core/crates/easter-egg/Cargo.toml`, `core/crates/easter-egg/src/lib.rs`
- Modify: `core/Cargo.toml` (`members`)

**Steps**
1. Create the crate with `description` and `layer = "domain"`, no dependencies,
   `proptest` as a dev-dependency.
2. **Write the failing tests first**, in `mod tests` at the bottom of `lib.rs`:
   - `six_taps_reveal_nothing`
   - `the_seventh_tap_reveals_the_message`
   - `the_count_restarts_after_a_reveal` (8th → `None`)
   - `every_seventh_tap_reveals_again` (14th, 21st → `Some`)
   - `the_message_is_the_one_that_was_asked_for` — asserts `MESSAGE` equals the
     verbatim string, written out in full in the test as a single literal, so
     the test fails if the constant's line-continuations ever change its spacing
   - `pending_never_reaches_the_threshold`
   - proptest: over 500 taps, `tap().is_some() == (n % 7 == 0)`
3. Run `cargo test -p featherkey-easter-egg` → **expect FAIL to compile**
   (`TapLatch` does not exist). This is the red step; record the output.
4. Implement `TapLatch`, `MESSAGE`, `TAPS_TO_REVEAL`, `Default`.
5. Run again → green.

**DoD:** crate tests green; `cargo clippy -p featherkey-easter-egg -- -D warnings`
clean (no `unwrap`/`expect`/`panic` in the library body).

**Rollback:** delete the crate directory and its `members` line.

---

## Increment 3 — the FFI export

**Files**
- Create: `core/crates/featherkey-core/src/ffi/easter_egg.rs`
- Modify: `core/crates/featherkey-core/src/ffi.rs` (`mod easter_egg;`)
- Modify: `core/crates/featherkey-core/Cargo.toml` (dependency)
- Modify: `core/crates/featherkey-core/src/ffi/tests.rs` (tests)
- Regenerate: `apps/android/ffi-bridge/src/main/kotlin/com/featherkey/ffi/generated/featherkey_core.kt`

**Steps**
1. Add the dependency and `mod easter_egg;`.
2. **Write the failing FFI tests first** in `ffi/tests.rs`:
   - `easter_egg_reveals_on_the_seventh_tap`
   - `easter_egg_reveals_again_on_the_fourteenth`
   - `two_easter_eggs_count_independently` (proves the state is per-object, not
     global — the bug a `static` counter would introduce)
3. Run `cargo test -p featherkey-core --all-features` → **expect FAIL**.
   `--all-features` is mandatory: `src/ffi/` is behind `#[cfg(feature =
   "uniffi")]` and a plain `cargo test -p featherkey-core` compiles none of it
   and passes vacuously.
4. Implement the `EasterEgg` object per design §5. No unsigned type may appear
   in the file.
5. Run again → green.
6. `python3 core/tools/bindings_check.py` (no `--check`) to regenerate the
   committed Kotlin bindings.
7. Rebuild the native libraries — **required**, because fresh bindings against a
   stale `.so` fail the UniFFI checksum at runtime and present as a completely
   dead keyboard:
   ```
   ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 \
     bash apps/android/ffi-bridge/build-jni.sh
   ```

**DoD:** `cargo test -p featherkey-core --all-features` green;
`python3 core/tools/bindings_check.py --check` exits 0;
`python3 core/tools/fitness/check.py` exits 0 (no unsigned FFI types, no file
over 500 lines).

**Rollback:** delete `ffi/easter_egg.rs`, revert `ffi.rs`, `Cargo.toml` and the
generated bindings (`git checkout` the generated file), rebuild the `.so`.

---

## Increment 4 — the shell

**Files**
- Modify: `apps/android/settings-ui/build.gradle.kts` (add `:ffi-bridge`)
- Modify: `apps/android/settings-ui/src/main/kotlin/com/featherkey/settings/sections/PrivacySection.kt`

**Steps**
1. Add `implementation(project(":ffi-bridge"))`.
2. Import `com.featherkey.ffi.generated.EasterEgg` — the generated bindings'
   package, confirmed by reading the `package` line of the committed
   `featherkey_core.kt` and how `FeatherKeyBridge.kt` imports `KeyboardCore`.
3. In `DictationDisclosure()`:
   - `val egg = remember { runCatching { EasterEgg() }.getOrNull() }`
   - `var revealed by remember { mutableStateOf<String?>(null) }`
   - `Card(modifier = Modifier.fillMaxWidth().clickable(enabled = egg != null) {
     revealed = runCatching { egg?.tap() }.getOrNull() })`
   - `revealed?.let { BlessingDialog(it) { revealed = null } }`
4. Extract `BlessingDialog` as a private composable so `DictationDisclosure`
   stays under the 60-line cap.
5. Build: `cd apps/android && ./gradlew :settings-ui:assembleDebug --no-daemon
   -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false`

**DoD:** module compiles; `python3 core/tools/fitness/check.py` exits 0
(Kotlin function lengths included).

**Rollback:** revert both files.

---

## Final gate

1. `python3 core/tools/codemap.py` (regenerate — never hand-edit).
2. `bash core/tools/ci-local.sh` → all 14 stages pass.
3. Build and install the release APK on the Pixel, then
   `bash apps/android/tools/verify-on-device.sh` — the keyboard itself must
   still work, since increment 3 replaced every `.so` in the app.
4. **Device acceptance of the feature itself** (the user's step, or mine with
   `adb`): open settings → Privacy & data → tap the Voice typing card seven
   times → the dialog appears; an eighth tap does nothing; seven more show it
   again.

Per `CLAUDE.md` §3.1, nothing here is reported as working on a phone until step
3 passes *and* the taps in step 4 were actually performed. A build that compiles
is not evidence the dialog opens.

---

Nothing is committed by this plan. `CLAUDE.md` §8 — "commit only when asked" —
and the user asked for the feature, not for a commit. The branch is left with
the work in the tree for the user to review.

---

## Audit log

### Pass 1 — 🚧 Incomplete

Audited the plan against the design. Three of the plan's steps rested on
assumptions rather than on something read:

1. Increment 3 step 6 assumed `bindings_check.py` regenerates when run without
   `--check`. **Verified** by reading `main()`: `return check() if args.check
   else write()`. The step is correct as written; recording the check because an
   unverified regeneration command is how a stale-bindings dead keyboard starts.
2. Increment 4 gave no import for `EasterEgg`. **Verified** the generated
   bindings' package is `com.featherkey.ffi.generated` (the `package` line of
   `featherkey_core.kt`, and how `FeatherKeyBridge.kt` imports `KeyboardCore`).
   Added as an explicit step.
3. Increment 3 step 3 uses `--all-features`. **Verified** `featherkey-core`
   declares exactly one feature, `uniffi`, so `--all-features` is equivalent to
   `--features featherkey-core/uniffi` and cannot silently miss the FFI module.
4. Increment 1's red step asserted `bdd_check.py` would fail on an unknown BR
   without saying what to do if it did not. Added: a passing run there is a
   finding about the gate and stops the plan.

Changed: increments 1, 3 and 4 as above; added the no-commit note.

### Pass 2 — ✅ Complete and verified

- Every design section maps to an increment: §2→1, §4→2, §5→3, §6→4, §8→the
  per-increment DoDs plus the final gate, and the CODEMAP regeneration the
  design's §4 wiring bullet requires is the final gate's step 1.
- Every increment is independently verifiable and independently revertible: each
  names a DoD that is a command with an exit code, and a rollback that touches
  only its own files.
- Each increment's red step is a *compile or gate failure that cannot pass
  vacuously*: increment 1 fails the traceability gate, increment 2 fails to
  compile (`TapLatch` undefined), increment 3 fails to compile under the feature
  flag that actually builds `src/ffi/`.
- The riskiest step is called out where it happens rather than in a summary:
  increment 3 rebuilds every `.so`, and the final gate re-verifies the keyboard
  itself on device for exactly that reason.
- No step says "add appropriate X" or defers a decision to the implementer.

Not verified here, by design: that the red steps actually go red, and that the
dialog opens on a phone. Those are the build phase's evidence, and the build
gate is where they get pasted.

### Pass 3 — build — 🚧 Incomplete

Two gates the build tripped, both caught by running them rather than by reading
the code:

1. **rustfmt.** `mod easter_egg_tests;` was appended after `mod types_tests;`;
   rustfmt sorts module declarations and failed with a diff. Note the shape of
   this failure: `ci-local.sh` does **not** stop at the first failing stage, so
   the run showed `FAIL` at stage 1 and then thirteen apparently-fine stages.
   The verdict is the exit code, not the absence of the word FAIL further down —
   the real exit was `1`. Moved the declaration into sorted position; `cargo fmt
   --all --check` now exits 0, and `ffi/tests.rs` is 499 of its 500 allowed
   lines.
2. **`check_ffi_portable_types`.** The test helper `fn tap_n(egg: &EasterEgg, n:
   u32)` put an unsigned integer under `src/ffi/`. The check scans that
   directory's `.rs` files including tests, so it failed. Changed to `i32`.

Also corrected during the build: a `pub use easter_egg::EasterEgg;` added to
`ffi.rs` so the tests' glob import would resolve. `mod ffi` is private
(`lib.rs:49`), which makes that re-export dead — clippy flagged it as an unused
import. Removed; the test now names `super::super::easter_egg::EasterEgg`
directly. UniFFI does not need the re-export: the `#[uniffi::export]` macro
registers the object regardless of module visibility, which the regenerated
bindings confirm.

### Pass 4 — build — ✅ Complete and verified

**Red was observed before green at every increment**, not assumed:

| Increment | Red | Green |
|---|---|---|
| 1 BR + BDD | `bdd_check.py` → `tag @BR-75 is not a requirement in the BRD`, exit 1 | `32 feature files traceable`, exit 0 |
| 2 crate | `cargo test -p featherkey-easter-egg` → `E0433: use of undeclared type TapLatch` | `8 passed` |
| 3 FFI | `cargo test -p featherkey-core --all-features` → `E0433: use of undeclared type EasterEgg` | `271 passed` |

The FFI tests were confirmed to have actually *run*, by name, rather than being
silently filtered out:

```
test ffi::tests::easter_egg_tests::six_taps_reveal_nothing ... ok
test ffi::tests::easter_egg_tests::easter_egg_reveals_on_the_seventh_tap ... ok
test ffi::tests::easter_egg_tests::easter_egg_reveals_again_on_the_fourteenth ... ok
test ffi::tests::easter_egg_tests::two_easter_eggs_count_independently ... ok
test ffi::tests::easter_egg_tests::the_revealed_message_crosses_the_boundary_verbatim ... ok
test result: ok. 5 passed; 0 failed
```

**Gates:** `bash core/tools/ci-local.sh` → `ci-local: ALL GATES PASSED`
(all 14 stages, including the ≥99% coverage gate, CODEMAP freshness and UniFFI
bindings freshness).

**Bindings and native libraries:** `bindings_check.py` regenerated
`featherkey_core.kt` (+301 lines; `class EasterEgg` with `fun tap():
kotlin.String?` and a no-argument constructor). All three ABIs rebuilt at
16:14–16:15; the release APK is 16:19, so it cannot contain a stale `.so`.

**On device** — Galaxy A16 (SM_A166B), release APK installed with `adb install
-r`; the IME selection survived and was re-checked afterwards.

- `verify-on-device.sh` → **PASSED**: current IME *is* FeatherKey, window shown,
  and *a key tap changed the focused field*. This is the load-bearing check —
  increment 3 replaced every `.so` in the app, so the keyboard had to be proven
  still alive, by typing, not by a screenshot.
- The feature itself, driven through `uiautomator`, reading back the rendered
  text rather than judging by eye:
  - taps 1–6 → no dialog (`grep -c Amen` → 0)
  - tap 7 → dialog present, text read back from the view hierarchy matching the
    message **verbatim**, confirm button `Amen`
  - dismissed, taps 8–13 → no dialog (0)
  - tap 14 → dialog again (1) — the repeat requirement, verified on hardware
- Screenshot captured of the rendered dialog.

**Not done, and deliberately:** nothing is committed (see the note above §Audit
log). Verified on the Galaxy A16 only — the Pixel 8 Pro was not connected. The
core logic is device-independent and the shell code is a single `clickable`, so
the risk of a Pixel-specific difference is low, but it is untested there and is
stated as untested rather than implied.

