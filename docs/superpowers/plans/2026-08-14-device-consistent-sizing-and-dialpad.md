# Device-consistent sizing + locale-aware dialpad — implementation plan

> **For agentic workers:** implement task-by-task, in order. Steps use checkbox
> (`- [ ]`) syntax. Every task is Red → Green → Refactor per
> `IMPLEMENTATION_PLAN.md` §3.

**Design:** `docs/superpowers/specs/2026-08-14-device-consistent-sizing-and-dialpad-design.md`

**Goal:** Make the keyboard render at the same physical size on every device
(BR-73), and make the telephone/numeric page legible with a locale-correct
separator key and long-press alternates (BR-74).

**Architecture:** One pure scale factor in `KeyboardGeometry` multiplied into the
three vertical band getters; the dialpad's separator decided in the Rust core and
carried to the view as cell data, so the existing long-press machinery is reused
unchanged.

**Tech Stack:** Kotlin (`:keyboard-view`, `:ime-service`), Rust
(`featherkey-layout-engine`, `featherkey-core`), UniFFI proc-macro bindings.

## Global Constraints

- **Tests first, seen to fail.** BDD scenario → failing unit test → minimal
  implementation. A test that never failed proves nothing (`CLAUDE.md` §3).
- **≤ 500 lines per file, ≤ 60 lines per function** — `core/tools/fitness/check.py`.
  `KeyboardView.kt` is at **478/500**; see Task 3.
- **No `unwrap` / `expect` / `panic` in Rust library code** — denied lints.
- **The Rust core imports no Android/JNI types.**
- **`metricScale` reference is `REFERENCE_SHORT_SIDE_DP = 384f`**, clamp
  `[0.85f, 1.30f]`, `DIAL_ROW_FACTOR = 1.25f`. Exact values, verbatim.
- **The Galaxy A16 is the control device**: `metricScale` = 1.0 there, so its
  letter page must measure `Requested h=758` before *and* after.
- **Never scale `bottomBand`, `sideMargin`, `keyGap`, `rowGap`, `keyRadius`.**
- **CODEMAP.md is generated** — never hand-edited (`python3 core/tools/codemap.py`).
- **No AI attribution** in any commit, comment or doc.
- Commit per task **on the feature branch created in Task 0**; never on `master`
  (`CLAUDE.md` §8). **Do not push and do not merge** — both are the user's call.

---

### Task 0: Branch off `master`

The session starts on `master` at `9992c97` with a clean tree, and `CLAUDE.md`
§8 forbids feature work there. Nothing below may run until this is done.

**Files:** none (git state only)

- [ ] **Step 1: Confirm the starting point**

Run: `git branch --show-current && git status --short && git log --oneline -1`
Expected: `master`, a clean tree (bar the two untracked design/plan docs), and
`9992c97`. If the tree is dirty with anything else, stop and ask.

- [ ] **Step 2: Create the branch**

```bash
git switch -c sizing-and-dialpad
```

- [ ] **Step 3: Commit the design and the plan**

```bash
git add docs/superpowers/specs/2026-08-14-device-consistent-sizing-and-dialpad-design.md \
        docs/superpowers/plans/2026-08-14-device-consistent-sizing-and-dialpad.md
git commit -m "docs(design): device-consistent sizing and locale-aware dialpad"
```

- [ ] **Step 4: Verify**

Run: `git branch --show-current`
Expected: `sizing-and-dialpad`. Every later task's commit lands here.

---

### Task 1: Requirements — BR-73 and BR-74 in the BRD

Must land first: `bdd_check.py` fails any `@BR-<n>` tag that does not resolve to
a BR in `BUSINESS_REQUIREMENTS.md`, and Task 4 adds `@BR-74` scenarios.

**Files:**
- Modify: `BUSINESS_REQUIREMENTS.md` (requirement table after BR-72; the
  themed roll-up lists near line 575-597)

- [ ] **Step 1: Add the two requirement rows**

After the BR-72 row:

```markdown
| BR-73 | The keyboard must present the same physical key size and proportions on every device, independent of the device's declared display density. A key's shape must not vary with the screen's dp width. |
| BR-74 | The numeric/telephone layout must be legible and locale-correct: keys tall enough to read their E.161 letters, a decimal-separator key whose character follows the user's primary language, and long-press access to the alternate separator and to `+`. |
```

- [ ] **Step 2: Add both to the themed roll-up**

Append to the "Table-stakes typing" line (which today reads `BR-47, BR-48,
BR-49, BR-68`): `, BR-73, BR-74`.

- [ ] **Step 3: Verify the gate still passes with no scenarios yet**

Run: `python3 core/tools/bdd_check.py`
Expected: exit 0. (It requires a tag→BR resolution, not a BR→scenario one; a BR
with no scenario is legal, which is why this passes before Task 4.)

- [ ] **Step 4: Commit**

```bash
git add BUSINESS_REQUIREMENTS.md
git commit -m "docs(brd): add BR-73 device-consistent sizing and BR-74 dialpad legibility"
```

---

### Task 2: `KeyboardGeometry.metricScale` — the pure rule

**Files:**
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/KeyboardGeometry.kt`
- Test: `apps/android/keyboard-view/src/test/kotlin/com/featherkey/keyboard/KeyboardGeometryTest.kt`

**Interfaces:**
- Produces: `KeyboardGeometry.metricScale(shortestSideDp: Float): Float`, and the
  constants `REFERENCE_SHORT_SIDE_DP`, `MIN_METRIC_SCALE`, `MAX_METRIC_SCALE`.
  Task 3 consumes them.

- [ ] **Step 1: Write the failing tests**

Append to `KeyboardGeometryTest`:

```kotlin
    // --- metricScale (BR-73) -------------------------------------------------

    @Test fun the_reference_device_scales_by_exactly_one() {
        // 384dp is the Galaxy A16, the device confirmed correct in use. Exact
        // equality: any drift here silently resizes the control device.
        assertEquals(1f, KeyboardGeometry.metricScale(384f), 0f)
    }

    @Test fun a_wider_canvas_scales_the_bands_up() {
        // Pixel 8 Pro: 448dp shortest side -> 448/384.
        assertEquals(1.1666f, KeyboardGeometry.metricScale(448f), 0.0005f)
    }

    @Test fun a_narrower_canvas_scales_the_bands_down() {
        assertEquals(0.9375f, KeyboardGeometry.metricScale(360f), 0.0005f)
    }

    @Test fun the_scale_is_clamped_at_both_ends() {
        assertEquals(0.85f, KeyboardGeometry.metricScale(200f), 0f)
        assertEquals(1.30f, KeyboardGeometry.metricScale(1200f), 0f)
    }

    @Test fun a_degenerate_configuration_cannot_collapse_the_board() {
        // Some emulators report 0dp mid-rotation; the clamp must floor it.
        assertEquals(0.85f, KeyboardGeometry.metricScale(0f), 0f)
        assertEquals(0.85f, KeyboardGeometry.metricScale(-50f), 0f)
    }

    @Test fun key_aspect_matches_across_devices_within_two_percent() {
        // The BR-73 requirement itself, expressed as geometry rather than pixels.
        fun aspect(shortSideDp: Float): Float {
            val keyW = (shortSideDp - 4f * 2 - 5f * 9) / 10f          // CellLayout.newGrid
            val keyH = 52f * KeyboardGeometry.metricScale(shortSideDp) - 6f // rowHeight - rowGap
            return keyH / keyW
        }
        val a16 = aspect(384f)
        val pixel = aspect(448f)
        // Tolerance, not equality: rowGap is deliberately unscaled, so a shorter
        // row gives the gap a marginally larger share (design §4.1).
        assertEquals(a16, pixel, a16 * 0.02f)
    }

    @Test fun the_bottom_band_is_independent_of_metric_scale() {
        // Scaling the nav-glyph band would re-open the 2026-08-13 overlap bug,
        // so bottomBandPx must take no scale argument at all.
        val band = KeyboardGeometry.bottomBandPx(54f, true, 54f, 54f)
        assertEquals(108f, band, 0f)
    }
```

- [ ] **Step 2: Run them and see them fail**

Run: `cd apps/android && ./gradlew :keyboard-view:testDebugUnitTest --tests '*KeyboardGeometryTest*' --no-daemon -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false`
Expected: FAIL — `Unresolved reference: metricScale`. **Record the failure text
in the task report**; a compile error counts as red only if it names the missing
symbol.

- [ ] **Step 3: Implement**

Add to `KeyboardGeometry`, after `bottomBandPx`:

```kotlin
    /**
     * How much to scale the board's vertical bands so a key keeps the same shape
     * — and, because dp is not physically constant, very nearly the same
     * physical size — on every device.
     *
     * Key WIDTH is already a fraction of the screen (`CellLayout`'s `baseKeyW`),
     * so it needs no correction. Key HEIGHT is absolute dp, so on a wider dp
     * canvas the same key grows sideways and not downwards and the board
     * flattens. Measured on two 6.7" phones: a Galaxy A16 (384x832dp, declared
     * density 450 for a ~393ppi panel) renders a 46dp key at 0.329", a Pixel 8
     * Pro (448x997dp, density 360 for ~367ppi) renders the same 46dp key at
     * 0.282" — 14.4% shorter, on the same size of glass.
     *
     * [shortestSideDp], not the width: `screenWidthDp` swaps with the height on
     * rotation, which would make the board 2.2x taller in landscape. The
     * shortest side is the device's "phone width" in both orientations, so the
     * scale is orientation-stable.
     *
     * [REFERENCE_SHORT_SIDE_DP] is the A16 — the device whose rendering was
     * confirmed correct in use — so it scales by exactly 1.0 and its appearance
     * is unchanged by this rule.
     *
     * Clamped at both ends: below [MIN_METRIC_SCALE] a small phone gets unusably
     * short rows, above [MAX_METRIC_SCALE] a tablet gets a comically tall board,
     * and the floor also absorbs the 0dp some emulators report mid-rotation.
     */
    fun metricScale(shortestSideDp: Float): Float =
        (shortestSideDp / REFERENCE_SHORT_SIDE_DP).coerceIn(MIN_METRIC_SCALE, MAX_METRIC_SCALE)

    /** The Galaxy A16's shortest side, in dp: the sizing reference (see [metricScale]). */
    const val REFERENCE_SHORT_SIDE_DP = 384f
    const val MIN_METRIC_SCALE = 0.85f
    const val MAX_METRIC_SCALE = 1.30f
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: the Step 2 command.
Expected: PASS. **Check the run count in
`apps/android/keyboard-view/build/test-results/testDebugUnitTest/*.xml`** — a
Gradle `UP-TO-DATE` skip reports success without executing anything.

- [ ] **Step 5: Commit**

```bash
git add apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/KeyboardGeometry.kt \
        apps/android/keyboard-view/src/test/kotlin/com/featherkey/keyboard/KeyboardGeometryTest.kt
git commit -m "feat(keyboard): add metricScale, the device-consistent band scale (BR-73)"
```

---

### Task 3: Wire `metricScale` into the view's bands

Design §6.1 constrains where this code goes: `KeyboardView.kt` is 478/500 lines,
so the *function* lives in `render/SystemBars.kt` (which already owns "what the
device tells us about its screen") and only the cached field lives in the class.

**Files:**
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/render/SystemBars.kt`
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/KeyboardView.kt`

**Interfaces:**
- Consumes: `KeyboardGeometry.metricScale` (Task 2).
- Produces: `KeyboardView.metricScale` (internal field), read by `stripHeight`,
  `rowHeight`, `funcRowHeight`, and by `dialRowHeight` in Task 8.

- [ ] **Step 1: Add the extension in `render/SystemBars.kt`**

Append (and add `import android.content.res.Configuration` is *not* needed here —
the extension reads `resources.configuration` off the view):

```kotlin
/**
 * The board's vertical band scale for this device — see
 * [KeyboardGeometry.metricScale] for the rule and why it uses the shortest side.
 *
 * `resources.configuration` is a plain in-process field read, NOT a
 * ContentResolver call. That distinction matters here: the superficially
 * identical-looking `Settings.Secure` lookup deadlocks against system_server on
 * the synchronous IME path (`CLAUDE.md` §3.1), and this must not be mistaken for
 * the same thing and "fixed" by deferring it.
 */
internal fun KeyboardView.computeMetricScale(): Float = KeyboardGeometry.metricScale(
    minOf(resources.configuration.screenWidthDp, resources.configuration.screenHeightDp).toFloat(),
)
```

- [ ] **Step 2: Add the cached field and the config hook in `KeyboardView.kt`**

An extension property cannot have a backing field, so the cache is a member. Add
`import android.content.res.Configuration`, then, in the `--- Geometry ---`
block, immediately above `stripHeight`:

```kotlin
    // Cached rather than a `get()`: the three band getters below are read many
    // times per measure and per draw, and each read would otherwise walk
    // Resources -> Configuration. Only a configuration change moves it.
    internal var metricScale = computeMetricScale()
```

and, next to the other lifecycle overrides:

```kotlin
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        val s = computeMetricScale()
        if (s != metricScale) { metricScale = s; requestLayout(); invalidate() }
    }
```

- [ ] **Step 3: Multiply it into the three band getters**

```kotlin
    internal val stripHeight get() = dp(42f) * animatedHeightScale * metricScale
    internal val rowHeight get() = dp(52f) * animatedHeightScale * metricScale
    internal val funcRowHeight get() = dp(54f) * animatedHeightScale * metricScale
```

Leave `sideMargin`, `keyGap`, `rowGap`, `keyRadius` and `bottomBand` untouched.

- [ ] **Step 4: Verify the file-size gate**

Run: `python3 core/tools/fitness/check.py`
Expected: exit 0. If `KeyboardView.kt` now exceeds 500 lines, **split it** — move
the height-animation block to a new `render/HeightAnimation.kt`. Do not shorten a
comment to fit.

- [ ] **Step 5: Build and run the full view test suite**

Run: `cd apps/android && ./gradlew :keyboard-view:testDebugUnitTest --no-daemon -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false`
Expected: PASS, with a non-zero run count in the XML.

- [ ] **Step 6: Commit**

```bash
git add apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/
git commit -m "feat(keyboard): scale the vertical bands per device (BR-73)"
```

---

### Task 4: `decimal_separator_for` in `featherkey-layout-engine`

**Files:**
- Create: `core/crates/layout-engine/src/separator.rs`
- Modify: `core/crates/layout-engine/src/lib.rs` (module + re-export)
- Modify: `core/crates/layout-engine/README.md` ("Deferred"/surface section)
- Modify: `core/features/layout-engine.feature`

**Interfaces:**
- Produces: `featherkey_layout_engine::decimal_separator_for(primary_tag: &str) -> (char, char)`.
  Task 5 consumes it.

**Note — deviation from design §4.3, deliberate:** the design showed
`decimal_separator_for(langs: &[String])`, which would need its own
language-tag normalization. `featherkey-core::packs::primary_tag` already does
exactly that and `featherkey-keymap` has a private copy; a third would be the
duplication `CLAUDE.md` §4 forbids. Taking an **already-normalized primary tag**
means this function adds no copy at all, and the caller in Task 5 reuses
`packs::primary_tag`.

- [ ] **Step 1: Write the BDD scenarios**

Append to `core/features/layout-engine.feature`:

```gherkin
  @BR-74
  Scenario: A comma-decimal language gets a comma on the separator key
    Given the user's primary language is "pt"
    When the dialpad's separator key is chosen
    Then the key shows ","
    And its long-press offers "."

  @BR-74
  Scenario: A period-decimal language gets a period on the separator key
    Given the user's primary language is "en"
    When the dialpad's separator key is chosen
    Then the key shows "."
    And its long-press offers ","

  @BR-74
  Scenario: A regional tag resolves by its primary subtag
    Given the user's primary language is "pt-BR"
    When the dialpad's separator key is chosen
    Then the key shows ","

  @BR-74
  Scenario: An unknown language falls back to the period form
    Given the user's primary language is "xx"
    When the dialpad's separator key is chosen
    Then the key shows "."
    And its long-press offers ","
```

- [ ] **Step 2: Write the failing unit tests**

Create `core/crates/layout-engine/src/separator.rs` containing **only** the test
module at first, so the failure is the missing function:

```rust
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::decimal_separator_for;

    #[test]
    fn comma_decimal_languages_show_a_comma() {
        for tag in ["pt", "de", "fr", "es", "it", "nl", "ru", "tr", "sv", "pl"] {
            assert_eq!(decimal_separator_for(tag), (',', '.'), "tag {tag}");
        }
    }

    #[test]
    fn period_decimal_languages_show_a_period() {
        for tag in ["en", "ja", "zh", "ko", "th", "he", "hi"] {
            assert_eq!(decimal_separator_for(tag), ('.', ','), "tag {tag}");
        }
    }

    #[test]
    fn an_unknown_or_empty_tag_falls_back_to_the_period_form() {
        assert_eq!(decimal_separator_for("xx"), ('.', ','));
        assert_eq!(decimal_separator_for(""), ('.', ','));
    }

    #[test]
    fn the_label_and_its_alternate_are_never_the_same_character() {
        // A long-press that types the character already on the key is a dead
        // gesture; this guards the table against a copy-paste slip.
        for tag in ["en", "pt", "de", "xx", "", "ja"] {
            let (label, alt) = decimal_separator_for(tag);
            assert_ne!(label, alt, "tag {tag}");
        }
    }

    #[test]
    fn the_table_is_lowercase_and_has_no_region_subtags() {
        // The caller normalizes; entries with a region or capital would be dead.
        for entry in super::COMMA_DECIMAL {
            assert!(!entry.contains('-') && !entry.contains('_'), "{entry}");
            assert_eq!(*entry, entry.to_lowercase(), "{entry}");
        }
    }
}
```

- [ ] **Step 3: Run and see them fail**

Run: `cd core && cargo test -p featherkey-layout-engine separator`
Expected: FAIL to compile — `cannot find function decimal_separator_for`. Record it.

- [ ] **Step 4: Implement**

Prepend to `separator.rs`:

```rust
//! The dialpad's decimal-separator key (BR-74).
//!
//! Which character the telephone/numeric page shows between the digits, and
//! which one sits behind its long-press, is locale policy: roughly half the
//! world writes 1.5 and the other half 1,5. This is the one place that decides,
//! so the Android and iOS shells cannot disagree.

/// Primary language subtags that write the decimal separator as a comma (the
/// CLDR `decimal` symbol). Lowercase, primary subtag only — the caller
/// normalizes (see [`decimal_separator_for`]).
const COMMA_DECIMAL: &[&str] = &[
    "af", "az", "be", "bg", "ca", "cs", "da", "de", "el", "es", "et", "eu",
    "fi", "fr", "hr", "hu", "hy", "id", "is", "it", "ka", "kk", "lt", "lv",
    "mk", "nb", "nl", "nn", "no", "pl", "pt", "ro", "ru", "sk", "sl", "sq",
    "sr", "sv", "tr", "uk", "uz", "vi",
];

/// The dialpad's separator key for `primary_tag`: the character the key shows,
/// and the one behind its long-press.
///
/// `primary_tag` must already be normalized to a lowercase primary subtag
/// ("pt-BR" -> "pt"). It is taken pre-normalized rather than as a language list
/// because the composition root already computes exactly that
/// (`featherkey-core::packs::primary_tag`), and a second copy of the
/// normalization rule here would be a duplication of knowledge (ARCH §4, DRY).
///
/// Unknown and empty tags take the period form: it is the safer default, since
/// a comma in a numeric field is rejected by more parsers than a period is.
#[must_use]
pub fn decimal_separator_for(primary_tag: &str) -> (char, char) {
    if COMMA_DECIMAL.contains(&primary_tag) {
        (',', '.')
    } else {
        ('.', ',')
    }
}
```

In `lib.rs`, beside the other `mod`/`pub use` lines:

```rust
mod separator;
pub use separator::decimal_separator_for;
```

- [ ] **Step 5: Run the tests to verify they pass**

Run: `cd core && cargo test -p featherkey-layout-engine`
Expected: PASS, all tests in the crate.

- [ ] **Step 6: Run the traceability and lint gates**

Run: `python3 core/tools/bdd_check.py && cd core && cargo clippy -p featherkey-layout-engine -- -D warnings`
Expected: both exit 0.

- [ ] **Step 7: Update the crate README**

Add `decimal_separator_for` to the crate's public-surface list, one line, in the
existing style. The crate's "one job" sentence is unchanged — it already reads
"provide keyboard-key layout geometry (alpha/numeric/symbol pages …)".

- [ ] **Step 8: Commit**

```bash
git add core/crates/layout-engine core/features/layout-engine.feature
git commit -m "feat(layout-engine): decide the dialpad separator by primary language (BR-74)"
```

---

### Task 5: Expose the separator across the FFI

**This task changes the UniFFI checksum**, which invalidates every prebuilt
`.so`. Regenerating the bindings without rebuilding the natives produces a
keyboard that passes every host gate and does nothing on device — the exact
failure recorded in `uniffi-bindings-stale-on-master`. Steps 5 and 6 are not
optional.

**Files:**
- Modify: `core/crates/featherkey-core/src/layout_api.rs`
- Modify: `core/crates/featherkey-core/src/ffi/ffi_types.rs`
- Modify: `core/crates/featherkey-core/src/ffi/layout.rs`
- Modify: `apps/android/ffi-bridge/src/main/kotlin/com/featherkey/ffi/FeatherKeyBridge.kt`
- Regenerate: `apps/android/ffi-bridge/src/main/kotlin/com/featherkey/ffi/generated/featherkey_core.kt`

**Interfaces:**
- Consumes: `featherkey_layout_engine::decimal_separator_for` (Task 4),
  `crate::packs::primary_tag`.
- Produces: `FfiSeparatorKey { label: String, alternate: String }` and
  `KeyboardCore::decimal_separator()`; the Kotlin bridge method
  `FeatherKeyBridge.decimalSeparator()`. Task 9 consumes the bridge method.

- [ ] **Step 1: Write the failing core-API test**

In `core/crates/featherkey-core/src/layout_api.rs`'s test module:

```rust
    #[test]
    fn decimal_separator_follows_the_primary_language() {
        let mut c = core();
        c.set_active_languages(vec![pack("pt"), pack("en")]);
        assert_eq!(c.decimal_separator(), (',', '.'));
        c.set_active_languages(vec![pack("en"), pack("pt")]);
        assert_eq!(c.decimal_separator(), ('.', ','));
    }

    #[test]
    fn decimal_separator_defaults_to_the_period_form_with_no_languages() {
        // packs::primary_tag falls back to "en" on an empty set.
        assert_eq!(core().decimal_separator(), ('.', ','));
    }
```

Match the existing helpers in that module for `core()` / `pack()`; if they are
named differently, use the module's own names rather than introducing new ones.

- [ ] **Step 2: Run and see it fail**

Run: `cd core && cargo test -p featherkey-core decimal_separator`
Expected: FAIL — no method `decimal_separator`.

- [ ] **Step 3: Implement the core API**

In `layout_api.rs`, inside `impl FeatherKeyCore`:

```rust
    /// The dialpad's separator key for the primary active language: the
    /// character shown, and the one behind its long-press (BR-74).
    #[must_use]
    pub fn decimal_separator(&self) -> (char, char) {
        featherkey_layout_engine::decimal_separator_for(&primary_tag(&self.packs))
    }
```

`primary_tag` is already imported in this file.

- [ ] **Step 4: Add the FFI record and export**

In `ffi/ffi_types.rs`, beside the other records:

```rust
/// The dialpad's separator key: the character it shows, and the one behind its
/// long-press. A record rather than a two-character string — a caller cannot
/// index the wrong half of a record, and UniFFI generates a named type for it
/// on both Kotlin and Swift.
#[derive(uniffi::Record)]
pub struct FfiSeparatorKey {
    pub label: String,
    pub alternate: String,
}
```

In `ffi/layout.rs`, inside the `#[uniffi::export] impl KeyboardCore` block:

```rust
    /// The dialpad's separator key for the active primary language (BR-74).
    pub fn decimal_separator(&self) -> FfiSeparatorKey {
        let (label, alternate) = self.lock().decimal_separator();
        FfiSeparatorKey {
            label: label.to_string(),
            alternate: alternate.to_string(),
        }
    }
```

- [ ] **Step 5: Regenerate the Kotlin bindings**

Run: `python3 core/tools/bindings_check.py`

With no arguments this builds the host cdylib and rewrites the committed
`apps/android/ffi-bridge/src/main/kotlin/com/featherkey/ffi/generated/featherkey_core.kt`
in place. (`--check` is the CI gate form: exit 1 plus a diff when stale.) Never
hand-edit the generated file.

Then confirm the new surface arrived:
`grep -c 'FfiSeparatorKey\|decimalSeparator' apps/android/ffi-bridge/src/main/kotlin/com/featherkey/ffi/generated/featherkey_core.kt`
Expected: non-zero.

- [ ] **Step 6: Rebuild every ABI's native library**

Run:
```bash
ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 bash apps/android/ffi-bridge/build-jni.sh
```
Expected: fresh `libfeatherkey_core.so` for arm64-v8a, armeabi-v7a and x86_64.
**Do not commit the `.so` files** — they are gitignored and must stay so.

- [ ] **Step 7: Add the bridge wrapper and its smoke assertion**

In `FeatherKeyBridge.kt`, matching the style of the neighbouring wrappers:

```kotlin
    /** The dialpad's separator key: [label] shown, [alternate] on long-press. */
    fun decimalSeparator(): Pair<String, String> =
        core.decimalSeparator().let { it.label to it.alternate }
```

Extend `NativeCoreSmokeTest` with a JVM↔native assertion, so a stale `.so` is
caught by a gate rather than on the phone:

```kotlin
    @Test fun decimal_separator_crosses_the_ffi_boundary() {
        // Asserts the BOUNDARY, not the locale table (that is Task 4's job):
        // both halves present, and never the same character. Pinning a specific
        // pair here would couple this test to whatever languages the smoke
        // fixture happens to have loaded.
        val (label, alternate) = bridge.decimalSeparator()
        assertTrue(label.isNotEmpty() && alternate.isNotEmpty())
        assertNotEquals(label, alternate)
    }
```

- [ ] **Step 8: Run the Rust and JVM gates**

Run: `cd core && cargo test --workspace`
Then: `cd apps/android && ./gradlew :ffi-bridge:test --no-daemon -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false`
Expected: both PASS. The smoke test failing with a checksum error means Step 6
did not actually run.

- [ ] **Step 9: Commit**

```bash
git add core/crates/featherkey-core apps/android/ffi-bridge/src
git commit -m "feat(core): expose the locale decimal separator over the FFI (BR-74)"
```

---

### Task 6: Dialpad data model — `alt`, the new last row, cache identity

**Files:**
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/Dialpad.kt`
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/KeyboardGeometry.kt` (`CellLayoutKey`)
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/KeyboardView.kt` (separator state)
- Test: `apps/android/keyboard-view/src/test/kotlin/com/featherkey/keyboard/DialpadTest.kt`

**Interfaces:**
- Produces: `DialKey(label, sub, alt)`, `Dialpad.rows(separator, alternate)`,
  `CellLayoutKey.separator`, `KeyboardView.setDecimalSeparator(label, alternate)`
  and the internal `sepLabel` / `sepAlt`. Tasks 7-9 consume them.

- [ ] **Step 1: Rewrite `DialpadTest` for the new grid**

Replace the body of `rows_are_the_e161_telephone_keypad` and add three tests:

```kotlin
    @Test fun rows_are_the_e161_telephone_keypad() {
        val rows = Dialpad.rows(".", ",")
        assertEquals(4, rows.size)
        // Row 4 is two character keys; the view adds backspace as the third
        // cell, so all four rows share one 3-column grid.
        assertEquals(listOf(3, 3, 3, 2), rows.map { it.size })
        assertEquals(
            listOf("1","2","3","4","5","6","7","8","9",".","0"),
            rows.flatten().map { it.label },
        )
        assertEquals(
            listOf("","ABC","DEF","GHI","JKL","MNO","PQRS","TUV","WXYZ","","+"),
            rows.flatten().map { it.sub },
        )
    }

    @Test fun the_separator_key_carries_the_other_separator_as_its_alternate() {
        assertEquals(",", Dialpad.rows(".", ",").last()[0].alt)
        assertEquals(".", Dialpad.rows(",", ".").last()[0].alt)
        assertEquals(",", Dialpad.rows(",", ".").last()[0].label)
    }

    @Test fun zero_offers_plus_on_long_press() {
        val zero = Dialpad.rows(".", ",").last()[1]
        assertEquals("0", zero.label)
        assertEquals("+", zero.sub)
        assertEquals("+", zero.alt)
    }

    @Test fun the_digits_have_no_alternates_so_they_still_fire_on_contact() {
        val digits = Dialpad.rows(".", ",").flatten().filter { it.label.toIntOrNull() != null && it.label != "0" }
        assertEquals(9, digits.size)
        assertTrue(digits.all { it.alt.isEmpty() })
    }
```

- [ ] **Step 2: Run and see them fail**

Run: `cd apps/android && ./gradlew :keyboard-view:testDebugUnitTest --tests '*DialpadTest*' --no-daemon -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false`
Expected: FAIL — `Dialpad.rows` unresolved, `DialKey` has no `alt`.

- [ ] **Step 3: Rewrite `Dialpad.kt`**

```kotlin
package com.featherkey.keyboard

/** One dialpad key: the digit/char it types, its E.161 telephone letters or
 *  sub-label ("" when it has none), and its long-press alternate ("" = none).
 *
 *  [alt] is carried as data rather than looked up in the core's keymap on
 *  purpose. Arming a long-press defers a key's commit from finger-down to
 *  release, and `featherkey-keymap` deliberately excludes '.', '?' and '!' for
 *  exactly that reason — a key people only ever tap should not pay for a popup
 *  nobody opens. Keeping the alternate here confines the cost to the dialpad's
 *  separator and '0', and leaves '.' on the symbol pages firing on contact. */
data class DialKey(val label: String, val sub: String, val alt: String = "")

/** Telephone keypad (E.161) for numeric and phone fields. Row-major.
 *
 *  Row 4 is the separator and '0'; the trailing backspace is a function key
 *  added by the view, not a DialKey, so all four rows lay out on one 3-column
 *  grid. Which character the separator shows is locale policy and is decided in
 *  the core (`featherkey-layout-engine::decimal_separator_for`) — this takes it
 *  as an argument rather than knowing anything about languages. */
object Dialpad {
    fun rows(separator: String, alternate: String): List<List<DialKey>> = listOf(
        listOf(DialKey("1", ""),     DialKey("2", "ABC"), DialKey("3", "DEF")),
        listOf(DialKey("4", "GHI"),  DialKey("5", "JKL"), DialKey("6", "MNO")),
        listOf(DialKey("7", "PQRS"), DialKey("8", "TUV"), DialKey("9", "WXYZ")),
        listOf(DialKey(separator, "", alternate), DialKey("0", "+", "+")),
    )
}
```

- [ ] **Step 4: Add the separator to the cache identity**

In `KeyboardGeometry.kt`, `CellLayoutKey` gains a field, and its doc comment
gains the reason:

```kotlin
data class CellLayoutKey(
    val width: Int,
    val height: Int,
    val pageOrdinal: Int,
    val keysVersion: Int,
    val affixKeys: List<String> = emptyList(),
    /** The dialpad's separator character. An input to `buildCells`, so it must
     *  be part of the identity: without it, changing primary language while a
     *  numeric field is open would redraw the cached cells and silently keep
     *  showing the old separator. */
    val separator: String = "",
)
```

- [ ] **Step 5: Hold the separator on the view**

In `KeyboardView.kt`, beside the other per-field state:

```kotlin
    internal var sepLabel = "."
    internal var sepAlt = ","

    /** Set the dialpad's separator key and its long-press alternate (from the
     *  core's locale rule). One call rather than two properties, so a change
     *  costs a single relayout. */
    fun setDecimalSeparator(label: String, alternate: String) {
        if (label == sepLabel && alternate == sepAlt) return
        sepLabel = label; sepAlt = alternate
        requestLayout(); invalidate()
    }
```

In `render/CellLayout.kt`'s `layoutCells()`, include it in the key:

```kotlin
    val key = CellLayoutKey(width, height, page.ordinal, keysVersion, affixKeys, sepLabel)
```

The separator is included on every page, not only the dialpad: a language change
is rare and rebuilding the alpha cells costs one layout pass, whereas a
conditional here is a second place that has to know which page uses it.

- [ ] **Step 6: Point `addPageRows` at the new row data**

`Dialpad.ROWS` no longer exists, so this must change in the same task or nothing
compiles. Replace the `Page.PHONE` branch in `CellLayout.kt`:

```kotlin
        Page.PHONE -> {
            // Row 4 is two DialKeys plus the view's backspace = three cells, so
            // all four rows share one 3-column grid.
            Dialpad.rows(sepLabel, sepAlt).forEachIndexed { i, r ->
                g.dialRow(r, cols = 3, backspace = i == 3)
            }
        }
```

`dialRow` keeps its current `(keys, cols, backspace)` signature here; Task 8 adds
the row-height parameter, and Task 7 adds the `alt` pass-through. Each task
therefore compiles and tests green on its own.

- [ ] **Step 7: Run the tests to verify they pass**

Run: the Step 2 command, then the whole `:keyboard-view` suite.
Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add apps/android/keyboard-view/src
git commit -m "feat(keyboard): dialpad last row becomes separator/0/backspace (BR-74)"
```

---

### Task 7: Cell-carried long-press alternates

**Files:**
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/render/CellLayout.kt` (`Cell.Char`)
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/render/TouchDispatch.kt`
- Test: `apps/android/keyboard-view/src/test/kotlin/com/featherkey/keyboard/AccentSessionTest.kt` (or a new `AlternatesTest.kt`)

**Interfaces:**
- Consumes: `DialKey.alt` (Task 6).
- Produces: `Cell.Char.alt`, `KeyboardView.alternatesOf(cell): List<String>`.

- [ ] **Step 1: Write the failing tests**

New file `apps/android/keyboard-view/src/test/kotlin/com/featherkey/keyboard/AlternatesTest.kt`.
`alternatesOf` must be reachable without an Android `Context`; if it is not,
extract the decision into a pure helper `Alternates.of(label, alt, fromKeymap)`
and test that, with `alternatesOf` a one-line caller.

```kotlin
class AlternatesTest {
    @Test fun a_cell_carried_alternate_wins_over_the_keymap() {
        assertEquals(listOf(","), Alternates.of(label = ".", alt = ",", fromKeymap = emptyList()))
    }

    @Test fun a_cell_with_no_alternate_falls_back_to_the_keymap() {
        assertEquals(listOf("€", "£"), Alternates.of(label = "$", alt = "", fromKeymap = listOf("€", "£")))
    }

    @Test fun a_plain_char_key_has_no_alternates_and_so_still_fires_on_contact() {
        // This is the regression guard for '.' on the 123 and #+= pages: the
        // whole reason the alternate is cell data (design 5.1).
        assertTrue(Alternates.of(label = ".", alt = "", fromKeymap = emptyList()).isEmpty())
    }
}
```

- [ ] **Step 2: Run and see them fail**

Run: `cd apps/android && ./gradlew :keyboard-view:testDebugUnitTest --tests '*AlternatesTest*' --no-daemon -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false`
Expected: FAIL — `Alternates` unresolved.

- [ ] **Step 3: Add `alt` to `Cell.Char` and implement the rule**

In `CellLayout.kt`:

```kotlin
    class Char(rect: RectF, val label: String, val sub: String = "", val alt: String = "") : Cell(rect)
```

and, in `Grid.dialRow`, carry the DialKey's alternate onto the cell — without
this the field exists but is always empty on the dialpad, which is the only page
that sets it:

```kotlin
            out += Cell.Char(RectF(x, kt, x + kw, kb), k.label, k.sub, k.alt); x += kw + keyGap
```

Every other `Cell.Char` construction site is left alone, so `alt` defaults to
`""` there and those keys keep firing on contact.

New `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/Alternates.kt`:

```kotlin
package com.featherkey.keyboard

/** Which long-press variants a key offers: the ones the cell carries itself, or
 *  failing that the core keymap's. Pure, so it unit-tests off-device. */
object Alternates {
    fun of(label: String, alt: String, fromKeymap: List<String>): List<String> =
        if (alt.isNotEmpty()) listOf(alt) else fromKeymap
}
```

In `TouchDispatch.kt`, replace the body of `hasAlternates` and add the shared
accessor both it and `startAccentMode` use:

```kotlin
internal fun KeyboardView.alternatesOf(cell: Cell): List<String> = when (cell) {
    is Cell.Char -> Alternates.of(cell.label, cell.alt, onAccentAlternates(cell.label.firstOrNull() ?: ' '))
    is Cell.Letter -> onAccentAlternates(cell.label.firstOrNull() ?: ' ')
    else -> emptyList()
}

internal fun KeyboardView.hasAlternates(cell: Cell): Boolean = alternatesOf(cell).isNotEmpty()
```

- [ ] **Step 4: Route `startAccentMode` through the same accessor**

In `startAccentMode`, replace `accentSession.open(ch, onAccentAlternates(ch))`
with the cell-aware form so a dialpad key opens on its own alternate:

```kotlin
    if (!accentSession.open(ch, alternatesOf(base))) return
```

`base` is the existing `gestureCell ?: pendingCharCell` local. Keep the existing
`onCharKey` vs `onAccentKey` routing on release **unchanged** — a dialpad
separator must take the `Cell.Char` path, which `pendingCharCell != null`
already selects.

- [ ] **Step 5: Run the tests to verify they pass**

Run: the Step 2 command, then the whole `:keyboard-view` suite.
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add apps/android/keyboard-view/src
git commit -m "feat(keyboard): let a key carry its own long-press alternate (BR-74)"
```

---

### Task 8: A taller, legible dialpad

**Files:**
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/KeyboardView.kt` (`dialRowHeight`, `onMeasure`)
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/render/CellLayout.kt` (`Grid.dialRow`, `addPageRows`)
- Modify: `apps/android/keyboard-view/src/main/kotlin/com/featherkey/keyboard/render/KeyPainter.kt` (`drawDialKey`)
- Test: `KeyboardGeometryTest`

**Interfaces:**
- Consumes: `metricScale` (Task 3), `Dialpad.rows` (Task 6), `Cell.Char.alt` (Task 7).

- [ ] **Step 1: Write the failing height test**

```kotlin
    @Test fun the_dialpad_is_taller_than_the_letter_page() {
        // Four rows of a taller band, no function row. On the A16 reference:
        // 42 + 4*65 + 17.5 = 319.5dp against the letter page's 269.5dp.
        val strip = 42f; val row = 52f * 1.25f; val band = 17.5f
        val dial = KeyboardGeometry.totalHeightPx(
            stripReserved = true, rowPx = row, funcPx = 0f,
            insetPx = band, stripPx = strip, contentRows = 4,
        )
        assertEquals(319.5f, dial, 0.01f)
        assertTrue(dial > KeyboardGeometry.totalHeightPx(true, 52f, 54f, band, strip, 3))
    }
```

- [ ] **Step 2: Run and see it fail**

Run: `./gradlew :keyboard-view:testDebugUnitTest --tests '*KeyboardGeometryTest*' …`
Expected: FAIL on the assertion (not on compilation) — `totalHeightPx` already
takes these arguments, so this one goes red on the number.

- [ ] **Step 3: Add the dialpad's own row height**

In `KeyboardView.kt`, beside `rowHeight`:

```kotlin
    /** The dialpad's rows are taller than the letter page's. Three keys across a
     *  full-width grid makes each key 2.65x wider than tall at the shared row
     *  height, which both wastes the width and leaves its E.161 letters nowhere
     *  to sit — the reported defect. */
    internal val dialRowHeight get() = rowHeight * DIAL_ROW_FACTOR
```

and in the private companion: `const val DIAL_ROW_FACTOR = 1.25f`.

In `onMeasure`, use it for the dialpad:

```kotlin
        val h = KeyboardGeometry.totalHeightPx(
            stripReserved = stripReserved,
            rowPx = if (page == Page.PHONE) dialRowHeight else rowHeight,
            funcPx = if (showsFunctionRow) funcRowHeight else 0f,
            insetPx = bottomBand, stripPx = stripBand,
            contentRows = if (page == Page.PHONE) 4 else 3,
        )
```

- [ ] **Step 4: Lay the four rows out on one 3-column grid**

In `CellLayout.kt`, `Grid.dialRow` takes a row height (the `Grid`'s `rowHeight`
is the letter page's) and passes `alt` through:

```kotlin
    fun dialRow(keys: List<DialKey>, cols: Int, rowH: Float, backspace: Boolean) {
        val kt = top + rowGap / 2f; val kb = top + rowH - rowGap / 2f
        val kw = (contentW - keyGap * (cols - 1)) / cols
        var x = sideMargin
        for (k in keys) {
            out += Cell.Char(RectF(x, kt, x + kw, kb), k.label, k.sub, k.alt); x += kw + keyGap
        }
        if (backspace) { out += Cell.Special(RectF(x, kt, x + kw, kb), Sp.BACKSPACE) }
        top += rowH
    }
```

and `addPageRows`'s `Page.PHONE` branch becomes:

```kotlin
        Page.PHONE -> {
            val rows = Dialpad.rows(sepLabel, sepAlt)
            val h = dialRowHeight
            rows.forEachIndexed { i, r -> g.dialRow(r, cols = 3, rowH = h, backspace = i == 3) }
        }
```

Row 4 now holds two `DialKey`s plus backspace = three cells, matching `cols = 3`.

- [ ] **Step 5: Size the dialpad labels off the key's short side**

In `KeyPainter.drawDialKey`:

```kotlin
        // Both labels size off the SHORT side, not the height. A dialpad key is
        // three-across and therefore very wide; deriving text size from height
        // alone made the E.161 letters 7.4dp on the reference device, which is
        // below the size small caps stay readable at.
        val u = minOf(r.width(), r.height())
        labelPaint.color = c.label
        labelPaint.textSize = u * 0.34f
        canvas.drawText(digit, r.centerX(), r.centerY() - r.height() * 0.04f, labelPaint)
        labelPaint.color = c.hint
        labelPaint.textSize = u * 0.20f
        canvas.drawText(sub, r.centerX(), r.centerY() + r.height() * 0.28f, labelPaint)
        labelPaint.color = c.label
```

- [ ] **Step 6: Run the whole view suite**

Run: `cd apps/android && ./gradlew :keyboard-view:testDebugUnitTest --no-daemon -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false`
Expected: PASS, non-zero run count in the XML.

- [ ] **Step 7: Commit**

```bash
git add apps/android/keyboard-view/src
git commit -m "feat(keyboard): taller dialpad with legible E.161 letters (BR-74)"
```

---

### Task 9: Wire the separator through the IME

**Files:**
- Modify: `apps/android/ime-service/src/main/kotlin/com/featherkey/ime/input/FieldHandler.kt`

**Interfaces:**
- Consumes: `FeatherKeyBridge.decimalSeparator()` (Task 5),
  `KeyboardView.setDecimalSeparator` (Task 6).

- [ ] **Step 1: Apply it where the field layout is already applied**

`applyFieldLayout` runs on every new field, from both `onStartInput` and
`onStartInputView`, which is exactly the cadence the separator needs:

```kotlin
internal fun FeatherKeyImeService.applyFieldLayout() {
    keyboard?.resetPage(FieldLayout.initialPage(editorInputType))
    keyboard?.affixKeys = FieldLayout.affixKeys(editorInputType)
    // The dialpad's separator follows the primary active language (BR-74). Read
    // through runCatching like every other bridge call: in crash-guard safe mode
    // the core is absent, and a numeric field must still get a working key.
    val sep = runCatching { bridge?.decimalSeparator() }.getOrNull() ?: ("." to ",")
    keyboard?.setDecimalSeparator(sep.first, sep.second)
}
```

- [ ] **Step 2: Refresh it when the language changes mid-session**

In `applyLanguages`, inside the `if (tags != currentTags)` block, after
`keyboard?.keys = renderKeys()`:

```kotlin
        // The primary language may have flipped the decimal separator, and a
        // numeric field can be open right now.
        runCatching { bridge?.decimalSeparator() }.getOrNull()
            ?.let { keyboard?.setDecimalSeparator(it.first, it.second) }
```

- [ ] **Step 3: Build the app**

Run: `cd apps/android && ./gradlew :ime-service:assembleDebug --no-daemon -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false`
Expected: BUILD SUCCESSFUL.

- [ ] **Step 4: Commit**

```bash
git add apps/android/ime-service/src
git commit -m "feat(ime): apply the locale decimal separator per field (BR-74)"
```

---

### Task 10: Gates, index, and device acceptance

- [ ] **Step 1: Regenerate the code index**

Run: `python3 core/tools/codemap.py`
Then: `python3 core/tools/codemap.py --check` — expected exit 0.

- [ ] **Step 2: Run the full CI gate sequence**

Run: `bash core/tools/ci-local.sh`
Expected: ALL GATES PASSED. Paste the output into the audit log — a claim
without it is a 🚧 per `CLAUDE.md` §1.1.

- [ ] **Step 3: Run the Android test suites and check they actually ran**

Run: `cd apps/android && ./gradlew test --no-daemon -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false`
Then confirm non-zero `tests=` counts:
`grep -h -o 'tests="[0-9]*"' apps/android/*/build/test-results/*/*.xml | sort | uniq -c`
A Gradle `UP-TO-DATE` skip reports success without running anything.

- [ ] **Step 4: Install on the A16 and verify behaviourally**

```bash
cd apps/android && ./gradlew :app:assembleRelease --no-daemon …
adb -s RZCY51D0T1K install -r apps/android/app/build/outputs/apk/release/app-release.apk
adb -s RZCY51D0T1K shell ime set com.featherkey/.ime.FeatherKeyImeService
bash apps/android/tools/verify-on-device.sh RZCY51D0T1K
```
Expected: **PASSED**, with `mCurImeId` asserted as FeatherKey. `adb install -r`
over the selected IME drops the selection, which is why it is re-set above.

- [ ] **Step 5: Confirm the control device did not move**

```bash
adb -s RZCY51D0T1K shell dumpsys window windows | grep -A40 'u0 InputMethod}' | grep Requested
```
Expected on a **letter** field: `h=758` — unchanged, because `metricScale` = 1.0
at 384dp. **Any other number on the letter page is a BR-73 regression on the
reference device and blocks the task.**
Expected on a **numeric** field: `h≈899` (319.5dp × 2.8125).

- [ ] **Step 6: Hand the behavioural checks to the user**

These need a human typing, not adb (blind taps and straight-line swipes are
unreliable — `device-adb-input-gotchas`):
1. Dialpad shows three columns in the last row: `.` `0` `⌫`.
2. The E.161 letters under 2-9 are readable.
3. Long-press `.` → `,` commits; long-press `0` → `+` commits.
4. `1`-`9` still feel instant; `.` on the `123` page still commits on contact.
5. Switch primary language to Portuguese → the key shows `,` with `.` behind it.

- [ ] **Step 7: Record the Pixel 8 Pro as unverified**

The Pixel is not connected. BR-73's cross-device claim is **unverified on
device** until it is, and the audit log must say so rather than infer it from
the A16. When it is available, run design §8 steps 3 and confirm
`Requested h` moves 675 → ≈770 px.

- [ ] **Step 8: Commit the index and append the audit log**

```bash
git add CODEMAP.md docs/superpowers/plans/2026-08-14-device-consistent-sizing-and-dialpad.md
git commit -m "chore(codemap): regenerate for the sizing and dialpad work"
```

---

## Audit log

_(appended on every `/r-u-sure` run — see `CLAUDE.md` §1.1)_

### Pass 1 — 🚧 Incomplete

Audited against the design and against `writing-plans`' "No Placeholders" rule.

**Gaps found:**

1. **A literal placeholder in Task 5** — `--library <path to the built cdylib>`,
   plus a pointer to a `README.md` that does not exist. The plan's own rule bans
   this. The repo already has the command: `core/tools/bindings_check.py` builds
   the host cdylib and rewrites the committed bindings in place, and `--check` is
   the CI gate form.
2. **The plan never left `master`.** The session is on `master` at `9992c97`, and
   `CLAUDE.md` §8 forbids feature work there. Ten tasks of commits would have
   landed on the trunk. This was the most serious finding and is now Task 0.
3. **Task 6 could not compile.** It deleted `Dialpad.ROWS` while `addPageRows`
   still called it, and papered over this with "if so, make that change here" —
   a conditional instruction, which is a placeholder wearing a disguise. Task 6
   now updates the call site explicitly.
4. **`Cell.Char.alt` was added in Task 7 but never passed anywhere**, so the
   long-press would have stayed dead until Task 8 quietly wired it in a snippet
   about row heights. The pass-through now sits in Task 7 with the field.
5. **The FFI smoke test asserted `"." to ","`**, coupling a boundary test to
   whatever languages the fixture loads. It now asserts what it is actually for:
   both halves present, and distinct.

**Changed:** new Task 0 (branch, and commit the two docs); Task 5 Step 5 carries
the real command plus a `grep` that proves the new surface landed; Task 5 Step 7
asserts the boundary rather than the locale table; Task 6 gains an explicit
`addPageRows` step and its steps renumber to 8; Task 7 Step 3 carries the
`dialRow` pass-through and states that every other `Cell.Char` site is untouched.

### Pass 2 — ✅ Complete and verified (plan phase)

**Re-audited against the design and `CLAUDE.md` §1.2.**

- *Every design section has a task.* §4.1 `metricScale` → Tasks 2-3; §4.2 dialpad
  height and label sizing → Task 8; §4.3 last row, cell-carried alternates and
  the locale rule → Tasks 4-7, 9; §2 requirements → Task 1; §6.1 file-size
  constraint → Task 3 Step 4 with a named split target; §8 verification → Task 10.
- *Each task is independently verifiable* and ends green: Task 0 git state,
  Tasks 1-9 a named command with an expected result, Task 10 the full gate plus
  device acceptance.
- *Red before green everywhere.* Tasks 2, 4, 5, 6, 7 and 8 each have an explicit
  "run it and see it fail" step naming the expected failure text. Tasks 1, 3, 9
  and 10 are wiring, gate and index work with no new behaviour to test — stated
  rather than faked with a hollow test.
- *Ordering is forced by real dependencies:* the BRD precedes the `@BR-74`
  scenarios that reference it; `decimal_separator_for` precedes its FFI export,
  which precedes the IME wiring; the data model precedes the touch routing, which
  precedes the geometry.
- *No placeholders remain.* Every code step carries the code; every command step
  carries the command and its expected output.
- *One deliberate deviation from the design is recorded in place* — Task 4's
  `decimal_separator_for` takes a normalized primary tag rather than a language
  list, so it adds no third copy of the tag-normalization rule.

**Two known-and-stated residual risks**, neither blocking:

- Task 10 Step 4 assumes `:app:assembleRelease` signs successfully, as it did on
  2026-08-13. If the keystore is unavailable, `assembleDebug` is the fallback and
  the device numbers in Step 5 are unaffected by which variant is installed.
- Task 2's aspect test restates `CellLayout`'s margin/gap constants (4, 5, 52, 6)
  rather than importing them, since they are `KeyboardView` members needing a
  `Context`. If those constants change, this test drifts silently. Accepted:
  extracting them purely is a larger refactor than this work justifies (§4 KISS).

**Evidence:** the bindgen command, its `--check` flag and the generated-file path
were read from `core/tools/bindings_check.py` (lines 51-70, 116-180), not
assumed. Module names were read from `apps/android/settings.gradle.kts`. Branch
state was read from `git`. No build or test has been run — this is the plan
phase, and Task 10 is where evidence is produced.

**Verdict:** the plan is complete and executable. Proceeding to the build phase,
which is gated separately.

### Pass 3 — ⚠️ Done but unverified (build phase)

All eleven tasks implemented. Host verification is complete and passing; one
device claim is confirmed on hardware and two are not.

**Host evidence, run 2026-08-14:**

```
bash core/tools/ci-local.sh
==> rustfmt                                            OK
==> clippy — library/bins (strict: no-panic invariant)  OK
==> clippy — tests                                      OK
==> tests                                               OK      (760 Rust tests)
==> host native library (JVM <-> core smoke test)       OK
==> Kotlin shell tests (apps/android)                   OK
==> architectural fitness functions                     OK
==> BDD traceability                                    OK      (30 feature files)
==> tooling unit tests                                  OK
==> CODEMAP freshness                                   OK
==> lexicon frequency order                             OK
==> UniFFI bindings freshness                           OK
==> coverage gate (line >= 99%)                         OK
==> supply-chain (cargo-deny)                           OK
ci-local: ALL GATES PASSED
```

Run counts were read from the JUnit XML, not inferred from `BUILD SUCCESSFUL`:
`KeyboardGeometryTest` 25, `DialpadTest` 4, `AlternatesTest` 4,
`AccentSessionTest` 12, `ShiftKeyTest` 11, `KeyRepeatTest` 4, and
`NativeCoreSmokeTest` 2 with **skipped=0** under `FEATHERKEY_REQUIRE_NATIVE=1`,
which is what proves the rebuilt `.so` and the regenerated bindings agree.

**Device evidence (Galaxy A16, `RZCY51D0T1K`, release APK):**

```
bash apps/android/tools/verify-on-device.sh RZCY51D0T1K
  ok   current IME is the one under test
  ok   IME window is shown
  ok   a key tap changed the focused field
verify-on-device: PASSED

adb shell dumpsys window windows | grep -A40 'u0 InputMethod}' | grep Requested
    Requested w=1080 h=758        # letter page — identical to master
```

**BR-73 is confirmed on the reference device**: 758 px before and after, so
`metricScale` = 1.0 at 384 dp holds on real hardware and the A16's appearance is
untouched, which was the whole point of choosing it as the reference.

**Three problems found during the build, each fixed rather than worked around:**

1. **The plan's DRY premise for Task 4 was false.** It claimed
   `featherkey-core::packs::primary_tag` normalizes "pt-BR" to "pt"; reading the
   source showed it returns the first pack's tag verbatim. The regional-tag test
   went red and exposed it. Fixed by resolving through
   `layout-engine`'s own `primary_subtag` — which `script_of` and
   `default_latin_for` already use — so the crate still gains no second copy of
   the rule, and by adding regional-tag and tag-case tests that did not exist.
   The crate README's rationale was corrected to match.
2. **The first dialpad-height test could not fail.** It only did arithmetic over
   the existing `totalHeightPx`, so it would have passed with no implementation
   at all — a test that has never failed proves nothing (`CLAUDE.md` §3).
   Rewritten against a new `KeyboardGeometry.dialRowPx`, which then went
   genuinely red on `Unresolved reference`. `DIAL_ROW_FACTOR` consequently lives
   in the pure, testable layer rather than the view's companion.
3. **`KeyboardView.kt` hit 511/500 lines** and the fitness gate failed — as §6.1
   predicted, at the size it predicted. Resolved by the split §6.1 named, moving
   the height-animation ease to `render/HeightAnimation.kt`; the file is now 486.
   The commit that had already been made with the gate failing was amended rather
   than left in history as a green-looking failure.

**What is NOT verified, stated plainly:**

- **The dialpad has no device evidence at all.** Every attempt to reach a
  `TYPE_CLASS_PHONE`/`NUMBER` field by adb failed: the Messages recipient field
  is a *text* field ("Type name, phone number, or email"), `file://` is blocked
  by scoped storage, and Chrome would not foreground for a `data:` or `https:`
  form. So the taller rows, the 3-column last row, the `+` under `0`, the
  long-press alternates and the locale rule are **host-verified only**. A
  screenshot of the letter page is not evidence for the dialpad, and none is
  offered as such.
- **BR-73's cross-device claim is unverified.** The Pixel 8 Pro is not connected.
  The A16 proves only that the reference device did not move — which is the
  control, not the treatment. Confirming the fix requires the Pixel's
  `Requested h` moving 675 → ≈770 px.

**Verdict:** ⚠️ **Done but unverified.** The work is complete and every host gate
passes, but two of the three device claims have no hardware evidence and must not
be reported as working until they do.

### Pass 4 — ✅ Complete and verified

Both outstanding device claims closed on hardware 2026-08-14.

**BR-74 — dialpad.** Accepted by the user on the Galaxy A16 by using it
("numeric keypad is awesome"). This is behavioural acceptance of the taller rows,
the legible E.161 letters and the rebuilt last row, from the person who reported
the defect.

**BR-73 — device-consistent sizing.** Measured on both devices, both arms:

```
Galaxy A16 (control, metricScale = 1.0)
  before 758 px   after 758 px    unchanged, as required

Pixel 8 Pro (treatment, metricScale = 1.167)
  before 675 px   after 769 px    predicted ~770 px
  Requested w=1008 h=675  ->  Requested w=1008 h=769
  verify-on-device.sh PASSED on BOTH builds, mCurImeId asserted each time
```

The 675 px "before" matters as much as the 769 px "after": design §1.1 carried it
as a *derived* figure after the audit found the recorded 621 px was pre-fix, and
§8 required confirming it on the same visit rather than trusting the arithmetic.
It came back at exactly 675.

Physical parity, the actual BR-73 requirement:

| | bands excl. nav | inches |
|---|---|---|
| A16 | 252.0 dp | **1.804″** |
| Pixel 8 Pro | 293.8 dp | **1.801″** |

0.2% apart, from 14.4% apart before. Key aspect 1.390 vs 1.384, inside the ±2%
the §6 invariant allows.

**A harness bug found and fixed during this pass.**
`verify-on-device.sh` matched the IME window with `'Window #.*u0 InputMethod}'`.
The Pixel is a multi-user device and runs the IME as the **foreground** user, so
its window is `Window{... u11 InputMethod}` and the lookup found nothing. The
script reported

```
FAIL: could not locate the IME window — typing is UNVERIFIED (do not report success)
```

on a build that was fine. That is the correct failure mode — it refused to pass
rather than guess a coordinate — but the pattern is now `u[0-9]+`, and the run
passes on both devices. Worth noting the design of the script held up under the
exact condition it was written for: a check that could not measure did not go
green.

**Verdict:** ✅ **Complete and verified.** BR-73 and BR-74 are both closed with
host gates green, behavioural device verification on two devices with the IME's
identity asserted, and the predicted measurement confirmed on hardware. Remaining
deferred items are recorded in design §7 and are unchanged by this work.
