# Device-consistent key sizing, and a legible locale-aware dialpad — design

**Date:** 2026-08-14
**Slug:** `device-consistent-sizing-and-dialpad`
**Closes:** BR-73 (new), BR-74 (new)
**Status:** design phase — gated per `CLAUDE.md` §1.1

---

## 1. The problem

Two defects reported from real use, on two physical devices.

### 1.1 The keyboard is a different size on different phones (BR-73)

> "the keyboard is having different key sizes, depending on the phone it is
> installed. […] On the Pixel 8 device, the keyboard looks a lot smaller."

Measured, not inferred:

| | Galaxy A16 (`SM-A166B`, "looks fine") | Pixel 8 Pro (`husky`, "a lot smaller") |
|---|---|---|
| Physical panel | 6.7″, 1080×2340, declared density 450 | 6.7″, 1008×2244 (FHD+ mode), declared density 360 |
| Canvas in dp | 384 × 832 | 448 × 997 |
| `baseKeyW` | 33.1 dp | 39.5 dp |
| Key height (`rowHeight − rowGap`) | **46.0 dp** | **46.0 dp** |
| Key aspect (h∕w) | **1.39** | **1.16** |
| IME window | 758 px = 269.5 dp = **32.4 %** of screen (measured) | 675 px = 300.0 dp = **30.1 %** of screen (derived — see below) |

Evidence for the A16 row, measured 2026-08-14 with the current `master` build:

```
$ adb -s RZCY51D0T1K shell dumpsys window windows | grep -A40 'u0 InputMethod}' | grep Frames
    Requested w=1080 h=758 mLayoutSeq=13183
    Frames: … frame=[0,1582][1080,2340]
```

**The Pixel row is derived, not measured, and that distinction is load-bearing.**
The only recorded Pixel frame — `[0,1623]..[1008,2244]`, i.e. 621 px — was taken
on 2026-08-13 to *diagnose* the nav-glyph overlap, so it predates the
`bottomBandPx` clearance that fixed it. Using it here would compare a pre-fix
Pixel against a post-fix A16 and overstate the gap. The 675 px above is the
current build's arithmetic: 252 dp of bands + a 48 dp band
(`max(24, 24) + 24`, gesture nav) = 300 dp × 2.25. The phone is not currently
connected; this number is confirmed against hardware in §8 before BR-73 may be
called done.

**Root cause.** The board's horizontal size is a *fraction of the screen* while
its vertical size is *absolute dp*:

```kotlin
// KeyboardView.kt — vertical: constants
internal val stripHeight  get() = dp(42f) * animatedHeightScale
internal val rowHeight    get() = dp(52f) * animatedHeightScale
internal val funcRowHeight get() = dp(54f) * animatedHeightScale

// CellLayout.kt (newGrid) — horizontal: proportional
val baseKeyW = (contentW - keyGap * (cols - 1)) / cols
```

So the wider a device's dp canvas, the flatter its keys: aspect 1.39 → 1.16.

And dp is not physically constant, which is what makes the Pixel look *small*
rather than merely *wide*. Both panels are 6.7″ (≈ 2.75″ of usable width), but
the A16 declares density 450 for a ≈ 393 ppi panel while the Pixel declares 360
for a ≈ 367 ppi panel, so 1 dp is 0.00716″ on the A16 and 0.00613″ on the Pixel
— 14 % smaller. Converting the table above to inches:

| | A16 | Pixel 8 Pro | Δ |
|---|---|---|---|
| Key width | 0.237″ | 0.242″ | **+2 %** |
| **Key height** | **0.329″** | **0.282″** | **−14.4 %** |
| **Board bands** (252 dp on both) | **1.804″** | **1.545″** | **−14.4 %** |

The widths already match physically, because they are derived from the screen.
Only the heights drift, because they are not. That is the whole bug — and the
−14.4 % is exact rather than approximate, because the two boards are *the same
252 dp* and differ only in what a dp is worth on each panel.

(Board height is compared excluding the system nav band, which is 17.5 dp on the
A16's three-button nav and 48 dp on the Pixel's gesture nav. That difference is
correct and deliberate — it is the 2026-08-13 glyph clearance — so folding it in
would mask the defect being measured.)

### 1.2 The dialpad is cramped and its letters are unreadable (BR-74)

> "the numeric layout needs to be a bit bigger on height, because right now the
> numbers aren't that easy to type and I can barely see the letters below each
> number."

On the A16 a dialpad key is **122 dp wide × 46 dp tall** — a 2.65∶1 letterbox —
because `dialRow` spreads three keys across the full content width while reusing
the letter page's `rowHeight`. Worse, `drawDialKey` sizes both labels off the key
*height*:

```kotlin
labelPaint.textSize = r.height() * 0.32f   // digit → 14.7 dp
labelPaint.textSize = r.height() * 0.16f   // "ABC" →  7.4 dp   ← unreadable
```

7.4 dp is below the ~9 dp floor at which small caps stay legible at arm's length.
The horizontal room is abundant and entirely unused.

### 1.3 The dialpad's last row is the wrong three keys (BR-74)

Requested: last row becomes **`.` `0` `⌫`** (three keys, matching the 3-column
grid above it), with

- long-press `.` → `,`
- `+` shown as the sub-label under `0`, long-press `0` → `+`

and a locale rule:

> "some countries rely on ',' instead of '.' and vice-versa. We can decide which
> key we will show as default based on the context given and also on the primary
> language the user has selected."

Today row 4 is `. , 0` + backspace over a 4-column grid, which both wastes the
`,` key and misaligns with the 3-column rows above it.

---

## 2. Requirements closed

Both are new; `BUSINESS_REQUIREMENTS.md` currently ends at BR-72.

| ID | Requirement |
|---|---|
| **BR-73** | The keyboard must present the same physical key size and proportions on every device, independent of the device's declared display density. A key's shape must not vary with screen dp width. |
| **BR-74** | The numeric/telephone layout must be legible and locale-correct: keys tall enough to read their E.161 letters, a decimal-separator key whose character follows the user's primary language, and long-press access to the alternate separator and to `+`. |

Traceability rows and the §7 "requirement → module" table are updated in the
same pass.

**Where each requirement's scenario lives.** `bdd_check.py` enforces that every
scenario carries a `@BR-<n>` tag resolving to a real BR — it does *not* require
a scenario per BR, and it only scans `core/features/`, which is Rust.

- **BR-74's core half** (`decimal_separator_for`) gets `@BR-74` scenarios in
  `core/features/layout-engine.feature`, written first per `CLAUDE.md` §3.
- **BR-73 is Kotlin-only** — pure view geometry, with no Rust surface to
  describe. It carries JVM unit tests in `KeyboardGeometryTest` instead of
  Gherkin, following the precedent set by BR-68 (selectable layout), which has
  no feature file for the same reason. Writing a `core/features/` scenario for
  code that does not exist in `core/` would make the traceability index lie.

This is recorded explicitly so the build gate is not later read as having
skipped a scenario.

---

## 3. What already exists (`CODEMAP.md` query — §2)

```bash
grep -n 'Dialpad\|dialRow\|drawDialKey'      CODEMAP.md
grep -n -A 8 '^### featherkey-keymap$'        CODEMAP.md
grep -n -A 8 '^### featherkey-layout-engine$' CODEMAP.md
```

| Capability | Verdict | Action |
|---|---|---|
| Pure, host-testable board geometry | **Exists** — `KeyboardGeometry` (`totalHeightPx`, `bottomBandPx`, `contentTopPx`, `stripSubRects`) | Extend: add `metricScale`. Same responsibility, same test class. |
| Dialpad key data | **Exists** — `Dialpad.ROWS` / `DialKey(label, sub)` (Kotlin) | Extend: `DialKey` gains `alt`; row 4 rebuilt. |
| Dialpad row layout | **Exists** — `Grid.dialRow` in `CellLayout.kt` | Extend: 3 columns in row 4, own row height. |
| Dialpad drawing | **Exists** — `KeyPainter.drawDialKey` | Extend: size labels off `min(w, h)`, not `h`. |
| Long-press alternates, popup, slide-to-select | **Exists** — `AccentSession`, `startAccentMode`, `pendingCharCell` in `TouchDispatch.kt` | Reuse **unchanged**. Only the *source* of the variant list changes. |
| Language-ordered key variants | **Exists** — `featherkey-keymap::alternates_for` | **Do not extend.** See §5.1 — the crate deliberately excludes `.`. |
| Which characters a page carries | **Exists** — `featherkey-layout-engine` (`Layout::numeric`, `Layout::symbols`, `Layout::qwerty`…) | Extend: add the free function `decimal_separator_for`. |
| Ordered active languages reaching the IME | **Exists** — `langPrefs.activeTags()` → `applyLanguages` (`FieldHandler.kt:61`) | Reuse; primary = `first()`. |
| Per-page initial layout from `inputType` | **Exists** — `FieldLayout.initialPage` (`TypingRules.kt:51`) | Reuse unchanged — `TYPE_CLASS_NUMBER` **and** `TYPE_CLASS_PHONE` both open the dialpad, which is why one row serves both. |

Nothing here is new code that duplicates old code. The one genuinely new symbol
is `decimal_separator_for`, and §5.2 records why it lives where it does.

---

## 4. The design

### 4.1 `metricScale` — one factor, applied to every vertical band (BR-73)

A new pure function beside its siblings in `KeyboardGeometry`:

```kotlin
/**
 * How much to scale the board's vertical bands so a key keeps the same shape —
 * and, because dp is not physically constant, very nearly the same physical
 * size — on every device.
 *
 * Key WIDTH is already a fraction of the screen ([CellLayout]'s `baseKeyW`), so
 * it needs no correction. Key HEIGHT is absolute dp, so on a wider dp canvas the
 * same key grows sideways and not downwards, and the board flattens. Scaling the
 * bands by the canvas's width relative to a reference restores the aspect.
 *
 * [shortestSideDp], not the width: `screenWidthDp` swaps with the height on
 * rotation, which would make the board 2.2x taller in landscape. The shortest
 * side is the device's "phone width" in both orientations, so the scale is
 * orientation-stable.
 *
 * Reference [REFERENCE_SHORT_SIDE_DP] = 384dp — the Galaxy A16, the device whose
 * rendering was confirmed correct in use. It therefore scales by exactly 1.0 and
 * its appearance is unchanged by this work.
 *
 * Clamped: below [MIN] a small phone would get unusably short rows, and above
 * [MAX] a tablet or foldable would get a comically tall board.
 */
fun metricScale(shortestSideDp: Float): Float =
    (shortestSideDp / REFERENCE_SHORT_SIDE_DP).coerceIn(MIN_METRIC_SCALE, MAX_METRIC_SCALE)

const val REFERENCE_SHORT_SIDE_DP = 384f
const val MIN_METRIC_SCALE = 0.85f
const val MAX_METRIC_SCALE = 1.30f
```

Applied in `KeyboardView` at exactly three places, alongside the existing
`animatedHeightScale`:

```kotlin
// Cached, not a `get()`: the band getters below are read many times per layout
// and per draw, and each read would otherwise walk Resources → Configuration.
// Recomputed on configuration change, which is the only thing that moves it.
private var metricScale = computeMetricScale()

private fun computeMetricScale(): Float = KeyboardGeometry.metricScale(
    minOf(resources.configuration.screenWidthDp, resources.configuration.screenHeightDp).toFloat()
)

override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    val s = computeMetricScale()
    if (s != metricScale) { metricScale = s; requestLayout(); invalidate() }
}

internal val stripHeight   get() = dp(42f) * animatedHeightScale * metricScale
internal val rowHeight     get() = dp(52f) * animatedHeightScale * metricScale
internal val funcRowHeight get() = dp(54f) * animatedHeightScale * metricScale
```

`resources.configuration` is a plain in-process field read, **not** a
`ContentResolver` call, so unlike the `Settings.Secure` lookup that caused the
2026-08-13 deadlock (`CLAUDE.md` §3.1) it is safe on the synchronous IME layout
path. This is called out because the shape of the code — "read a device property
during layout" — is superficially the same as the one that must never be done.

**Deliberately NOT scaled:**

- `sideMargin`, `keyGap`, `rowGap`, `keyRadius` — the existing comment states
  horizontal spacing is fixed so the board grows in height without the keys
  drifting apart. That intent is preserved.
- `bottomBand` and its `MIN_IME_NAV_BAND_DP` / `IME_NAV_GLYPH_CLEARANCE_DP` —
  these clear the *system's* IME nav glyphs, which are drawn at the system's own
  size. Scaling them would re-open the 2026-08-13 overlap bug on wide devices.

**Resulting numbers** (`heightScale` = 1.0, i.e. "standard"):

| | A16 (ref) | Pixel 8 Pro | was (Pixel) |
|---|---|---|---|
| `metricScale` | 1.000 | 1.167 | — |
| Row height | 52.0 dp | 60.7 dp | 52.0 dp |
| Key height | 46.0 dp | 54.7 dp | 46.0 dp |
| **Key aspect** | **1.390** | **1.384** | 1.165 |
| **Key height, physical** | **0.329″** | **0.335″** | 0.282″ |
| Board bands (excl. nav) | 252 dp = 1.804″ | 294 dp = 1.803″ | 1.545″ |
| IME window | 758 px (32.4 %) | 770 px (34.3 %) | 675 px (30.1 %) |

Physical parity in both axes, which is the requirement: 1.804″ vs 1.803″ of
bands, and key heights within 2 %.

Two honest imprecisions, both accepted:

- **Aspect lands at 1.384, not 1.390.** `rowGap` is deliberately unscaled
  (above), so it is a slightly larger share of a shorter row. 0.4 % — below
  perceptibility, and scaling the gap to chase it would undo the fixed-spacing
  intent. The §6 invariant therefore tests a ±2 % tolerance, not equality.
- **Board share of screen is *not* equalized** (32.4 % vs 34.3 %), and should not
  be. The Pixel carries a 48 dp nav-glyph band against the A16's 17.5 dp, because
  gesture navigation genuinely needs it. Equalizing the share would mean stealing
  that clearance back and re-opening the 2026-08-13 overlap.

**Landscape is explicitly out of scope and explicitly not made worse.** The
shortest-side rule holds `metricScale` constant across rotation, so a rotated
board is exactly the height it is today. The board already occupies ~70 % of a
landscape A16 screen; that is a pre-existing condition, recorded here so it is
not mistaken for a regression, and deferred to its own task.

### 4.2 A taller, legible dialpad (BR-74)

Two independent changes, both contained.

**Row height.** The dialpad gets its own band, because its four rows carry no
function row and its keys are three-across rather than ten:

```kotlin
/** The dialpad's rows are taller than the letter page's: three keys across a
 *  full-width grid make each key 2.6x wider than tall at the shared height, and
 *  its E.161 letters have nowhere to sit. */
internal val dialRowHeight get() = rowHeight * DIAL_ROW_FACTOR   // 1.25f
```

A16: 52 → 65 dp row, key 59 dp tall × 122 dp wide (aspect 2.07, from 2.65).
Board: 42 + 4×65 + band = 320 dp = 38.4 % of screen, up from 32.4 %.

**Label sizing.** `drawDialKey` currently derives both text sizes from the key's
height alone, which is the narrow dimension's job. Size them from the *smaller*
side so a very wide key stops shrinking its own text:

```kotlin
val u = minOf(r.width(), r.height())
labelPaint.textSize = u * 0.34f   // digit
labelPaint.textSize = u * 0.20f   // E.161 letters / "+"
```

A16 result: digit 14.7 → 20.1 dp, letters 7.4 → **11.8 dp** — above the
legibility floor, which is the reported defect.

### 4.3 The last row: `.` `0` `⌫`, locale-aware, with alternates (BR-74)

**Data, not a special case.** `DialKey` gains a third field and row 4 is rebuilt:

```kotlin
/** One dialpad key: the digit/char it types, its E.161 telephone letters or
 *  sub-label ("" when it has none), and its long-press alternate ("" = none). */
data class DialKey(val label: String, val sub: String, val alt: String = "")

fun rows(separator: String, alternate: String): List<List<DialKey>> = listOf(
    listOf(DialKey("1", ""),     DialKey("2", "ABC"), DialKey("3", "DEF")),
    listOf(DialKey("4", "GHI"),  DialKey("5", "JKL"), DialKey("6", "MNO")),
    listOf(DialKey("7", "PQRS"), DialKey("8", "TUV"), DialKey("9", "WXYZ")),
    listOf(DialKey(separator, "", alternate), DialKey("0", "+", "+")),  // + ⌫
)
```

`Dialpad.ROWS` becomes `Dialpad.rows(sep, alt)`; `dialRow` for row 4 changes from
`cols = 4` to `cols = 3, backspace = true`, so all four rows share one column
grid. The `+` reuses the existing `sub` slot — `drawDialKey` already renders it,
so no new drawing path exists.

**Long-press carried on the cell.** `Cell.Char` gains `alt: String = ""`, and
`TouchDispatch.hasAlternates` prefers it:

```kotlin
internal fun KeyboardView.alternatesOf(cell: Cell): List<String> = when (cell) {
    is Cell.Char   -> if (cell.alt.isNotEmpty()) listOf(cell.alt)
                      else onAccentAlternates(cell.label.firstOrNull() ?: ' ')
    is Cell.Letter -> onAccentAlternates(cell.label.firstOrNull() ?: ' ')
    else -> emptyList()
}
```

`hasAlternates` and `startAccentMode` both route through this one function, so
the popup, the slide-to-select and the "commit on release" deferral are reused
verbatim. Everything downstream is unchanged.

This is what implements the "**dialpad only**" scoping decision: `.` on the
`123` and `#+=` pages and the email/URL affix keys is built as a plain
`Cell.Char` with `alt = ""`, so it keeps firing on finger-down exactly as today.
No page check anywhere.

**Accepted consequence:** on the dialpad, `.` and `0` now commit on finger-*up*
rather than finger-down, because that is what arming a long-press means (the
`inventory.rs` note quoted in §5.1). Digits `1`–`9` are untouched and keep
firing on contact. This is the right trade here and the wrong one on the symbol
pages — which is precisely why the alternate is cell data and not a keymap
entry. It is called out because "the 0 key feels laggy now" is the shape of
report this would produce, and it would be a design decision, not a bug.

`DialpadTest.rows_are_the_e161_telephone_keypad` asserts the current 4×3 grid
including the `,` key, so it changes with this work rather than being left to
fail.

**The locale rule, in the core.** A free function in `featherkey-layout-engine`:

```rust
/// The decimal-separator key for `langs` (primary first): the character the key
/// shows, and the one behind its long-press.
///
/// Returns `('.', ',')` for languages that write 1.5, and `(',', '.')` for
/// those that write 1,5 (CLDR `decimal` symbol). Unknown or empty → `('.', ',')`.
#[must_use]
pub fn decimal_separator_for(langs: &[String]) -> (char, char) { … }
```

Comma-decimal primary subtags (CLDR): `pt es fr de it nl pl ru uk tr id vi cs
sv da fi nb no ro hu el bg hr sk sl lt lv et ca af sq is sr be ka az`. Everything
else, and the empty list, takes `('.', ',')`. Matched on the **primary subtag**
(`pt-BR` → `pt`), reusing keymap's existing normalization rule.

Exposed on `FeatherKeyCore` as a **record**, not a packed string:

```rust
/// The dialpad's separator key: the character it shows, and the one behind its
/// long-press. A record rather than a 2-char String — a caller cannot index the
/// wrong half of a record, and UniFFI generates a named Kotlin/Swift type.
pub struct SeparatorKey { pub label: String, pub alternate: String }

impl FeatherKeyCore { pub fn decimal_separator(&self) -> SeparatorKey { … } }
```

It reads the core's already-set active languages rather than taking them as an
argument, so the Kotlin shell passes nothing and cannot disagree with the core
about which language is primary. `FieldHandler` reads it where it already calls
`resetPage`.

**Cache invalidation.** `layoutCells()` memoizes on
`CellLayoutKey(width, height, pageOrdinal, keysVersion, affixKeys)`. The
separator is a new input to the built cells and is absent from that key, so a
language change while a dialpad field is open would redraw stale cells — the
comma would silently keep showing a period. `CellLayoutKey` gains
`separator: String` (empty off the dialpad). Caught at design review; it is
invisible until you change language mid-field, which is exactly the path a
device smoke test would miss.

**"Based on the context given"** is satisfied by existing code, not new code:
`FieldLayout.initialPage` already routes `TYPE_CLASS_NUMBER` and
`TYPE_CLASS_PHONE` to the dialpad and `TYPE_CLASS_DATETIME` elsewhere. Per the
decision recorded on 2026-08-14, one last row serves both classes — a phone
field rarely needs either separator, and a second row variant would double the
layout surface for no reported need.

---

## 5. Alternatives rejected

### 5.1 Put `.` → `,` in `featherkey-keymap`

The obvious DRY move, and wrong. `inventory.rs:24-29` records an explicit,
reasoned exclusion:

> Keep this set tight. Giving a key alternates arms a long-press on it, which
> defers its commit from finger-down to release; that is the right trade for a
> key whose variants people actually want, and the wrong one for a key they only
> ever tap. `'.'`, `'?'` and `'!'` are deliberately absent for exactly that
> reason.

Adding `.` there would arm the long-press on every `.` on the board — the
punctuation row of both symbol pages and the URL/email affix keys — slowing the
most-tapped punctuation key on the keyboard. Carrying the alternate as **cell
data** confines it to the dialpad, which is what was asked for, and leaves the
documented rule intact.

### 5.2 A new crate for the separator rule

Rejected as speculative generality (§4 KISS): one 20-line pure function does not
justify a 34th crate with its own README, Cargo manifest and layer declaration.
`featherkey-layout-engine` already owns *which characters a page carries*
(`Layout::numeric`, `Layout::symbols`, `Layout::qwerty`), so "which separator
does the dialpad show" is that crate's existing question with a new argument, not
a new responsibility. Its README gains a line; its "one job" sentence needs no
"and".

### 5.3 Compute the separator in Kotlin

A six-line Kotlin `Set<String>` would avoid a UniFFI checksum change and the
all-ABI `.so` rebuild it forces. Rejected: `CLAUDE.md` §5 is explicit that typing
logic in Kotlin is a design smell, and iOS parity is the next program — a Kotlin
copy is a guaranteed future duplicate of exactly the kind §2 exists to prevent.
The cost is real and is recorded in the plan as a step, not discovered at build
time (see `uniffi-bindings-can-regenerate-offline`: bindgen works offline; the
cost is rebuilding every ABI's `.so`).

### 5.4 Scale by fraction-of-screen-height instead of width

Rejected at the decision gate on 2026-08-14. It fixes the board's share of the
screen but not key shape — aspect would still drift 1.39 → 1.49 between these two
devices — and it inflates without bound on tall screens. Width-scaling fixes both
axes because width is the axis that is already physically correct.

### 5.5 Scale by `screenWidthDp` rather than the shortest side

Rejected during design, not at the gate: `screenWidthDp` swaps with the height on
rotation, so a landscape A16 (832 × 384) would clamp to 1.30 and render a 327 dp
board on a 384 dp-tall screen. The shortest side is invariant under rotation.

---

## 6. Invariants and failure modes

| Invariant | Why it matters | Enforced by |
|---|---|---|
| `metricScale(384f) == 1.0f` exactly | The reference device's appearance must not change at all | Unit test, exact equality |
| `metricScale` ∈ [0.85, 1.30] for any finite input | A garbage `Configuration` cannot produce a zero-height or screen-filling board | Unit test at 0, 1, 10 000 dp |
| `metricScale` is equal in portrait and landscape | Rotation must not resize the board | Unit test: `(384, 832)` and `(832, 384)` agree |
| Key aspect matches across devices within ±2 % | The BR-73 requirement itself | Unit test comparing A16 and Pixel canvases (tolerance, not equality — `rowGap` is unscaled, §4.1) |
| A dialpad language change rebuilds its cells | A stale cache shows the wrong separator | Unit test: `CellLayoutKey` differs when only the separator differs |
| `bottomBand` is unscaled | Scaling it re-opens the 2026-08-13 nav-glyph overlap | Unit test: `bottomBandPx` output is independent of `metricScale` |
| Dialpad rows are all one column grid | Row 4 misaligning is the reported defect | Unit test on built cell rects |
| A `Cell.Char` with `alt = ""` still fires on finger-down | Regressing `.` on the symbol pages is the risk §5.1 exists to avoid | Unit test on `alternatesOf` |
| `decimal_separator_for(&[])` is `('.', ',')` | A user with no configured language must still get a working key | Rust unit test |
| The two returned chars are never equal | A long-press that types the character already on the key is a dead gesture | Rust unit test over every listed tag |

**Failure modes considered:**

- *`Configuration` reports 0 dp* (seen on some emulators mid-rotation) → clamp
  floors it at 0.85; the board renders short but usable, never zero-height.
- *A language tag not in either list* → `('.', ',')`, the majority default.
- *`activeTags()` empty* → same path as above; no crash, no empty key.
- *The core is unavailable* (crash-guard safe mode) → `FieldHandler` already
  wraps bridge calls in `runCatching`; the separator falls back to `('.', ',')`.

---

### 6.1 A constraint the plan must honour: `KeyboardView.kt` is nearly full

`KeyboardView.kt` is **478 lines** against the 500-line fitness limit
(`core/tools/fitness/check.py`). The cached `metricScale` needs a backing field,
which an extension property cannot have, so it must live in the class — roughly
14 lines, landing at ≈ 492. That is under the gate but leaves no margin, and the
same file was already split once for this reason (`render/SystemBars.kt`,
2026-08-13).

The plan must therefore put `computeMetricScale()` and `onConfigurationChanged`
in `render/SystemBars.kt` (which already owns "what the device tells us about
its screen"), leaving only the `private var metricScale` field in the class. If
that still exceeds 500, the split — not a shortened comment — is the fix.

---

## 7. Deferred (recorded, not built)

- **Landscape board proportions** (§4.1). Pre-existing; unchanged by this work.
- **`NUMBERS_R1/R2` and `SYMBOLS_R1/R2` are duplicated** between
  `CellLayout.kt` and `featherkey-layout-engine`'s `Layout::numeric`/`symbols`.
  Pre-existing DRY debt, out of scope here, but it is the reason §5.2 chose
  layout-engine — the separator must not become a second instance of it.
- **A per-device height calibration setting.** The existing compact/standard/tall
  `heightScale` composes with `metricScale` multiplicatively and is sufficient;
  no second control point until there is a second caller (§4 KISS).

---

## 8. Verification plan

Host gates (`bash core/tools/ci-local.sh`) cover every pure function above.
Per `CLAUDE.md` §3.1 they prove nothing about the phone, so:

1. `bash apps/android/tools/verify-on-device.sh` on the A16 — must pass 3/3 with
   `mCurImeId` asserted as FeatherKey.
2. **A16 is the control:** on the letter page its rendered board must be
   unchanged from `master`, because `metricScale` = 1.0 there by construction.
   Measured by `dumpsys window windows` → `Requested h=758`. Any other number on
   the letter page is a regression in the reference device. (Its *dialpad* does
   change — §4.2 — to `42 + 4×65 + 17.5` = 319.5 dp ≈ 899 px.)
3. Pixel 8 Pro: `Requested h` must rise from 675 px to ≈ **770 px**
   (294 dp bands + 48 dp nav band, × 2.25). Two things must be confirmed
   together, since step 2 cannot distinguish them: that 675 px is what the
   current build actually renders (validating the derived figure in §1.1), and
   that 770 px is what the new build renders.
4. Dialpad: open a `TYPE_CLASS_PHONE` field, confirm 3-column row 4, readable
   E.161 letters, long-press `.` → `,` and `0` → `+`.
5. Locale: switch primary language to `pt` and confirm the key shows `,` with `.`
   behind the long-press.

**Steps 3 and 5 cannot be run until the Pixel is reconnected.** Until then the
honest status of BR-73 on that device is "unverified on device" — the gate
verdict must say so rather than infer it from the A16.

---

## Audit log

_(appended on every `/r-u-sure` run — see `CLAUDE.md` §1.1)_

### Pass 1 — 🚧 Incomplete

**Gaps found:**

1. **The headline comparison mixed a pre-fix and a post-fix measurement.** §1.1
   quoted the Pixel at 621 px against the A16 at 758 px. The 621 px frame was
   recorded on 2026-08-13 to diagnose the nav-glyph overlap, i.e. *before* the
   `bottomBandPx` clearance shipped, so it understated the Pixel by 54 px and
   the derived "27.7 % of screen" was wrong. The same error propagated into the
   §8 acceptance number (683 px).
2. **The §4.1 results table was arithmetically wrong** — "board share 29.8 %" and
   "key aspect 1.39 on both" were asserted, not computed. The real figures are
   34.3 % and 1.384-vs-1.390.
3. **A cache-invalidation defect.** `layoutCells()` memoizes on `CellLayoutKey`,
   which has no separator field. Changing primary language with a dialpad field
   open would have kept drawing the old separator, silently.
4. **`decimal_separator() -> String` returning two packed chars** — an untyped
   API where the caller can index the wrong half.
5. **`metricScale` as a `get()`** would walk `Resources → Configuration` on every
   band read, many times per frame.
6. **The BDD position was unstated**, leaving it ambiguous whether BR-73 needed a
   `core/features/` scenario for code that has no Rust surface.
7. **The fire-on-release consequence for `.` and `0` was unstated** — the exact
   trade-off §5.1 rejects elsewhere, accepted here without saying so.
8. **`KeyboardView.kt` is 478/500 lines**; the change lands it at ≈ 492 with no
   margin, and the plan had no instruction about where the code goes.

**Changed:** §1.1 now labels the Pixel row *derived*, states why the recorded
frame is unusable, and recomputes it (675 px); the physical table is exact
(−14.4 %) and compares bands excluding the nav band, with the reason. §4.1 gains
a corrected results table with a `was` column and two explicitly-accepted
imprecisions (aspect 1.384 within ±2 %, screen share deliberately unequal), plus
the cached-field form of `metricScale`, `onConfigurationChanged`, and a note that
`Configuration` is not a `ContentResolver` call. §4.3 replaces the packed string
with a `SeparatorKey` record, adds `CellLayoutKey.separator`, states the
fire-on-release consequence, and names `DialpadTest` as changing. §2 gains the
per-BR scenario placement and the BR-68 precedent. §6 loosens the aspect
invariant to a tolerance and adds a cache-key invariant. New §6.1 constrains
where the plan may put the code. §8 corrects the acceptance number to 770 px and
requires 675 px to be confirmed on the same visit.

**Verification run:** none — this is the design phase and there is no code to
run. `bdd_check.py` behaviour was read from source (`core/tools/bdd_check.py`)
rather than assumed, and the BR-68 precedent confirmed by `grep`. The A16
measurement in §1.1 is a live `dumpsys` read from 2026-08-14. The Pixel figures
are arithmetic, labelled as such, and gated in §8.

### Pass 2 — ✅ Complete and verified (design phase)

**Re-audited against `CLAUDE.md` §1.2, §2 and §4.**

- *Requirements closed (§1.2):* BR-73 and BR-74 stated in §2, both new, both to
  be added to the BRD before the build gate can pass.
- *Existing code consulted (§2):* §3 records nine CODEMAP queries with a
  use/extend/reject verdict each. Eight of nine capabilities are reused or
  extended; one symbol is new. A design that named no existing code would have
  failed this clause — this one names `KeyboardGeometry`, `Dialpad`,
  `Grid.dialRow`, `drawDialKey`, `AccentSession`, `featherkey-keymap`,
  `featherkey-layout-engine`, `langPrefs.activeTags` and `FieldLayout`.
- *DRY (§4):* the one tempting duplication — a Kotlin copy of the separator
  table — is rejected in §5.3 with the iOS-parity reason. The one tempting
  *wrong* reuse — putting `.` in `featherkey-keymap` — is rejected in §5.1
  against that crate's own written rule.
- *KISS (§4):* a 34th crate rejected in §5.2; a second height control point
  deferred in §7.
- *SOLID:* no crate's "one job" sentence gains an "and";
  `featherkey-layout-engine` already owns which characters a page carries.
- *Ports:* none needed — every new function is pure, with no I/O and no new
  dependency edge.
- *Alternatives rejected:* five, each with the reason and, for §5.4, the date it
  was decided.

**Evidence:** `python3 core/tools/fitness/check.py` and the rest of
`ci-local.sh` are build-phase gates and are not run here; §8 states the exact
device numbers that must be produced before either BR may be called done, and
records that BR-73 on the Pixel is **unverified on device** until that phone is
reconnected. No completion is claimed for anything beyond the design artifact
itself.

**Verdict:** the design is complete and internally consistent. Proceeding to the
plan phase, which is gated separately.
