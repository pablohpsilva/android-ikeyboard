# Three device defects — implementation plan

**Design:** `docs/superpowers/specs/2026-08-14-three-device-defects-design.md`

**Goal:** Remove one nav-bar of dead space below the keyboard, make Luxembourgish
show `,` on the dialpad, and stop a broken device spell checker from disabling
autocorrect entirely.

**Architecture:** Three independent one-concern fixes, each tests-first, each its
own commit. Two are one-liners in pure code; the third extracts a pure seam so
the decision can be tested at all.

## Global constraints

- **Tests first**, seen to fail, per `CLAUDE.md` §3.
- Run `bash core/tools/ci-local.sh` **per task**, not per phase — the previous
  branch let a clippy failure survive two commits by gating only at the end.
- `:keyboard-view` gains no dependency.
- The `imeNavBarPresent == true` branch of `bottomBandPx` is **not touched**
  (design §1) — no gesture-navigation device is attached to verify it.
- Errors are values; no `unwrap`/`expect`/`panic` in Rust library code.
- ≤ 500 lines/file, ≤ 60 lines/function.
- No AI attribution in commits.
- **Branch `device-defect-fixes`, cut from the `shared-core-consolidation` tip.**
  Not committed onto that branch: it is a pure refactor that is already
  device-verified and ready to merge on its own evidence, and mixing three
  unrelated behaviour fixes into it would make both harder to review and to
  revert. Cut from its tip rather than `master` because the installed, verified
  build is that tip.

---

## Task 1: Luxembourgish decimal separator (BR-74)

**Files:** modify `core/crates/layout-engine/src/separator.rs`.

- [ ] **Step 1** — Add a failing case to the existing test module:

```rust
#[test]
fn luxembourgish_writes_a_comma() {
    // Found on a device whose primary language is Lëtzebuergesch: the dialpad
    // showed "." where Luxembourg writes 1,5.
    assert_eq!(decimal_separator_for("lb"), (',', '.'));
    assert_eq!(decimal_separator_for("lb-LU"), (',', '.'));
}
```

- [ ] **Step 2** — Run `cargo test -p featherkey-layout-engine separator`.
      Expect FAIL: `left: ('.', ','), right: (',', '.')`.
- [ ] **Step 3** — Add `"lb"` to `COMMA_DECIMAL` between `"kk"` and `"lt"`
      (line 16 today). Re-run `cargo fmt` — the array is wrapped and inserting an
      entry reflows it.
- [ ] **Step 4** — Tests pass. `dialpad_rows("lb")` is covered transitively;
      add nothing there — the dialpad reads the separator through this function
      and `only_the_last_row_varies_by_locale` already pins that wiring.
- [ ] **Step 5** — `bash core/tools/ci-local.sh` → ALL GATES PASSED.
- [ ] **Step 6** — Commit: `fix(layout-engine): Luxembourgish writes a comma decimal separator`.

**Rollback:** revert the one table entry.

---

## Task 2: Stop double-reserving the navigation bar (BR-73)

**Files:** modify `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/KeyboardGeometry.kt`
and `.../src/test/kotlin/com/featherkey/keyboard/KeyboardGeometryTest.kt`.

- [ ] **Step 1** — Rewrite the two failing expectations and add one that states
      the measurement:

```kotlin
@Test fun no_band_is_reserved_when_no_ime_nav_bar_is_drawn() {
    // Measured on a Galaxy A16 (3-button nav): the view asked for 758px
    // including a 135px self-imposed band, and the framework made the WINDOW
    // 893px = 758 + 135. The framework already reserves the nav bar outside
    // our view, so reserving it again is exactly one nav bar of dead space.
    val band = KeyboardGeometry.bottomBandPx(
        navInsetPx = 135f, imeNavBarPresent = false, minBandPx = 54f, glyphClearancePx = 22f,
    )
    assertEquals(0f, band, 0.001f)
}
```

      plus updating `bottom_band_does_not_apply_the_floor_when_no_bar_is_drawn`
      (12 → 0) and `bottom_band_is_the_bare_inset_when_no_ime_nav_bar_is_drawn`
      (rename + 120 → 0). Keep `bottom_band_is_zero_when_there_is_no_bar_and_no_inset`.

- [ ] **Step 2** — `./gradlew :keyboard-view:test`. Expect FAIL on the two
      changed expectations (`expected:<0.0> but was:<135.0>`).
- [ ] **Step 3** — Change the branch:

```kotlin
if (!imeNavBarPresent) 0f
else maxOf(navInsetPx, minBandPx, 0f) + glyphClearancePx
```

      and rewrite the doc comment to explain the framework's own reservation,
      including the measured numbers, so the inset is not "restored" later.
- [ ] **Step 4** — `./gradlew :keyboard-view:test` green; check the JUnit XML run
      count, not just the exit code.
- [ ] **Step 5** — `bash core/tools/ci-local.sh` → ALL GATES PASSED.
- [ ] **Step 6** — Commit: `fix(keyboard): stop reserving the nav bar the framework already reserves`.

**Rollback:** revert one line and two test expectations.

---

## Task 3: Do not trust an incoherent spell-checker response (BR-12)

**Files:** create `apps/android/platform-services/src/main/kotlin/com/featherkey/platform/SpellVerdict.kt`
and `apps/android/platform-services/src/test/kotlin/com/featherkey/platform/SpellVerdictTest.kt`;
modify `.../platform/DeviceDictionary.kt`.

- [ ] **Step 1** — Write the failing test first:

```kotlin
class SpellVerdictTest {
    private val inDict = SuggestionsInfo.RESULT_ATTR_IN_THE_DICTIONARY      // 0x1
    private val typo = SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO          // 0x2
    private val recommended = SuggestionsInfo.RESULT_ATTR_HAS_RECOMMENDED_SUGGESTIONS // 0x4

    @Test fun a_plain_in_the_dictionary_answer_asserts_the_word_is_known() {
        assertTrue(SpellVerdict.assertsKnown(inDict))
    }

    @Test fun a_typo_answer_does_not() {
        assertFalse(SpellVerdict.assertsKnown(typo or recommended))
        assertFalse(SpellVerdict.assertsKnown(0))
    }

    @Test fun a_checker_claiming_both_in_the_dictionary_and_corrections_is_not_believed() {
        // Measured on a Galaxy A16: Samsung's checker answers 0x5 —
        // IN_THE_DICTIONARY | HAS_RECOMMENDED_SUGGESTIONS — with two EMPTY
        // suggestions, for every word including "teh" and nonsense. Believing
        // it made every word "known", which is exactly the input BR-12's
        // no-clobber policy uses to refuse a correction: autocorrect was dead.
        assertFalse(SpellVerdict.assertsKnown(inDict or recommended))
    }

    @Test fun blank_suggestions_are_not_suggestions() {
        assertEquals(listOf("the"), SpellVerdict.usableSuggestions(listOf("", "the", "  ", "")))
        assertEquals(emptyList<String>(), SpellVerdict.usableSuggestions(listOf("", "")))
    }
}
```

- [ ] **Step 2** — Run `./gradlew :platform-services:test`. Expect FAIL:
      unresolved reference `SpellVerdict`.
- [ ] **Step 3** — Implement `SpellVerdict` — two pure functions, no Android
      types beyond the `SuggestionsInfo` constants (compile-time literals, so the
      test runs on a host JVM).
- [ ] **Step 4** — Rewrite `DeviceDictionary.Listener.onGetSentenceSuggestions`
      to call it: `if (SpellVerdict.assertsKnown(info.suggestionsAttributes)) known.add(queried)`
      and collect `SpellVerdict.usableSuggestions(...)` into `out`.
- [ ] **Step 5** — `./gradlew test` green with the run count checked.
- [ ] **Step 6** — `bash core/tools/ci-local.sh` → ALL GATES PASSED.
- [ ] **Step 7** — Commit: `fix(platform): do not treat an incoherent spell-check answer as a known word`.

**Rollback:** revert the listener's two lines; `SpellVerdict` becomes unused but
harmless.

---

## Task 4: Rebuild and re-index

- [ ] `python3 core/tools/bindings_check.py --check` — no FFI change is expected;
      this proves it.
- [ ] Rebuild the native library (the `lb` change is in the Rust core, so the
      `.so` is stale):
      `ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 bash apps/android/ffi-bridge/build-jni.sh`.
- [ ] `bash apps/ios/build-core.sh` — the core changed. No FFI *signature*
      changed, so the Swift should be identical; if it is not, that is a finding.
- [ ] `python3 core/tools/codemap.py`.
- [ ] `./gradlew assembleRelease`.

---

## Task 5: Device verification (A16 — the machine all three were found on)

Host gates prove nothing about the phone (`CLAUDE.md` §3.1).

- [ ] Install; **re-select the IME** afterwards. Never `am force-stop` it.
- [ ] `bash apps/android/tools/verify-on-device.sh` → PASSED.
- [ ] **Band — falsifiable prediction, written before the run.** Today the A16
      reports `Requested h=893` with content ending at y=2070 and the nav bar
      starting at y=2205 (135px gap). After the fix, with the same Compact
      height setting, the view should ask for **758** (= 893 − 135), the window
      top should move from 1447 to **1582**, and the content bottom should land
      at `1582 + 623 = 2205` — **exactly the nav bar top, gap zero**.
      Verify all three numbers from `dumpsys window windows`, and confirm with a
      screenshot pixel scan that the keyboard background no longer extends past
      the bottom key row. If the numbers differ, the model in design §1 is wrong
      and the fix must be reconsidered, not adjusted to fit.
- [ ] **Separator:** with Lëtzebuergesch primary, the dialpad key shows `,` and
      long-press gives `.`. (Restore the user's primary language afterwards if
      it is changed.)
- [ ] **Autocorrect:** type `teh ` in a plain text field → becomes `the `;
      backspace reverts it. This is the behaviour that has never worked.
- [ ] **Regressions:** shift one-shot/lock/release, dialpad digits, accent
      long-press — all still correct.
- [ ] If any step is skipped, report "unverified on device" and mean it.

---

## Audit log

### Pass 3 — ⚠️ Two fixed and verified, one only half-fixed

Host: `ci-local.sh` **ALL GATES PASSED** after every task. Android **338 tests,
0 failures** (up 12: the new `SpellVerdictTest`, results written 9 s before
reading). Rust `layout-engine` separator suite 9 passed. `bindings_check --check`
OK — no FFI signature changed, and the regenerated Swift was byte-identical.

Device (Galaxy A16, Android 15, 3-button nav), `verify-on-device.sh` PASSED.

**Task 2 — band: fixed, and the prediction held exactly.** Written before the
fix: requested 893→**758**, window top 1447→**1582**, content bottom **2205** =
nav bar top. Measured after: `Requested h=758`, `frame=[0,1582]`,
`navigationBars` source at `[0,2205]`. A pixel scan of before/after screenshots
puts the dead gap at **142 px → 7 px**, and the residual 7 px is the ordinary
`rowGap/2` key inset, not dead space.

**Task 1 — `lb`: fixed.** With Lëtzebuergesch primary the dialpad separator key
now renders `,`; typing gives `15,` and its long-press gives `.` (the inverse of
the English form). `0` long-press still gives `+`.

**Task 3 — spell verdict: the shell defect is fixed; autocorrect is still not
firing, for a different reason.** Instrumentation before and after:

```
before:  correct word='teh' applied=false alts=[] deviceKnown=[teh]
after:   correct word='teh' applied=false alts=[] deviceKnown=[]  deviceCands=0
```

The false input is gone — the shell no longer tells the core that every word is
a known word. But the core now returns **`alts=[]` for every word tried**
(`teh`, `recieve`, `xat`), so there is nothing to apply.

That is a **second, distinct defect**, and it is characterised rather than
guessed at:

- the bundled lexicons **are** loaded and working — with prefix `ca` the strip
  offers `cabinet`, `çà`, `café`;
- `teh`→`the` and `recieve`→`receive` are *transpositions*, which are two
  substitutions under plain Levenshtein and so out of range of a one-edit fuzzy
  lookup — those two were poor test words;
- but `xat`→`cat` is a **single substitution** and still yields `alts=[]`, which
  the dictionary's stated "exact, prefix, and one-edit fuzzy" should find.

So the remaining fault is in the core's correction path, not the shell, not the
lexicons, and not this branch (master behaved identically before any of this).
It needs its own investigation and is **not** claimed as fixed here.

**Regressions checked:** shift one-shot/lock/release (`ASDF` then lowercase
`a`), dialpad digits, and the accent long-press all still correct.

**Device state restored:** the unsaved contact draft was discarded, scratch files
removed, IME still selected, primary language still Lëtzebuergesch. Test notes
created in Samsung Notes were left in place.

### Pass 1 — 🚧 Incomplete

Gaps found, auditing the plan against the design:

1. **Task 1 Step 3 was self-correcting prose** — "between `ka` and `kk`… no:
   between `kk` and `lt`" — a placeholder masquerading as an instruction. Read
   `separator.rs:16` and stated the real neighbours, plus the `cargo fmt` reflow
   the wrapped array needs.
2. **Task 5's band assertion was wrong.** It said
   `windowTop + requestedH == navBarTop`, but the window top *moves* when the
   requested height changes, so the equation could not be evaluated. Replaced
   with the three concrete numbers the fix predicts — requested 893→**758**,
   window top 1447→**1582**, content bottom **2205** = nav bar top — written
   before the run so the fix is falsifiable rather than confirmable.
3. **The branch was unspecified beyond "the current tip"**, which would have put
   three behaviour fixes inside a refactor branch that is already device-verified
   and ready to merge on its own evidence. Now `device-defect-fixes`, cut from
   that tip, with the reasoning recorded.

Changed: Task 1 Step 3 rewritten; Task 5's band step replaced with the numeric
prediction; global constraints name the branch and why.

### Pass 2 — ✅ Complete and verified

Every design decision maps to a task: §1's band fix is Task 2 (including the two
test rewrites §1 names), §2's `lb` is Task 1, §3's `SpellVerdict` seam is Task 3,
§4.1's rollbacks appear per task, §6's verification is Tasks 4–5.

Checked rather than assumed: `separator.rs:16` really does read
`… "ka", "kk", "lt", "lv" …`, so the insertion point is right; the three
`KeyboardGeometryTest` cases named in Task 2 were read at lines 96–124 and two of
them genuinely assert the values the fix changes.

Not claimed: nothing is implemented. The "expect FAIL" lines are predictions the
build phase must actually observe, and Pass 3 will record what was seen.
