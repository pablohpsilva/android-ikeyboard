# Three device defects — dead bottom band, Luxembourgish separator, autocorrect never firing

**Date:** 2026-08-14
**Requirements:** BR-73 (device-consistent sizing), BR-74 (locale-correct dialpad),
BR-12 (autocorrect must not clobber an intended word).
**Status:** design

All three were found on a Galaxy A16 (SM-A166B, Android 15, density 450,
3-button navigation). Each root cause below was **measured on that device**, not
inferred; the measurements are quoted so a reviewer can re-run them.

---

## 1. Dead band below the bottom row (BR-73)

### Symptom
A visible empty strip between the bottom key row and the system navigation bar.

### Measurement
With the keyboard shown in Samsung Notes, an instrumented build logged from
`onMeasure`:

```
measure h=758 band=135.0 inset=135 imeNav=false metric=1.0 hscale=0.88
        strip=103.95 row=128.7 func=133.65 dens=2.8125
```

and `dumpsys window windows` reported for the same window:

```
Requested w=1080 h=893
InsetsSource type=navigationBars frame=[0,2205][1080,2340]  (bottom=135)
```

- Our view asks for **758 px**, of which **135 px** is the band we add ourselves.
- The IME **window** is **893 px** = 758 + 135.
- Content therefore ends at `1447 + (758 − 135) = 2070`; the nav bar starts at
  **2205**. The 135 px between them is empty keyboard background.

A pixel scan of a screenshot agrees independently: keys end at y≈2063, keyboard
background runs to y≈2205, pure black (the nav bar) from 2206.

### Root cause
**The framework already reserves the navigation bar outside our view.** It grows
the IME window by the nav-bar inset so the input view keeps the height it asked
for *above* the bar. `totalHeightPx` then adds the same inset again as
`insetPx`, so exactly one nav bar's worth of dead space appears.

`imeNavBarPresent` detection is **not** at fault — it correctly reported `false`
for 3-button navigation. The defect is in what the `false` branch does:

```kotlin
if (!imeNavBarPresent) navInsetPx.coerceAtLeast(0f)   // ← double-counts
```

### Fix
When the system draws **no** IME navigation bar inside our window, reserve
**nothing** — the framework's own inset already holds the space:

```kotlin
if (!imeNavBarPresent) 0f
else maxOf(navInsetPx, minBandPx, 0f) + glyphClearancePx
```

### The tests that encode the old belief

Three cases in `KeyboardGeometryTest` assert the current behaviour and must
change with it — they are the specification, so changing them is part of the fix,
not an accommodation of it:

- `bottom_band_is_the_bare_inset_when_no_ime_nav_bar_is_drawn` (120 → 0)
- `bottom_band_does_not_apply_the_floor_when_no_bar_is_drawn` (12 → 0)
- `bottom_band_is_zero_when_there_is_no_bar_and_no_inset` — unchanged, still 0

Each is rewritten to state *why* zero is right (the framework already reserves
it), so the next reader does not "restore" the inset.

### The risk this fix carries

The evidence that the framework adds the inset outside our view is **one
device**. If some device does not, its bottom row would sit under the nav bar —
a worse symptom than the dead band being fixed.

Two things bound that risk. First, an IME window that did *not* get the inset
added would have had the nav bar painted over its bottom row already today,
because our band is inside the requested height either way — so the failure mode
is not new, it is merely no longer masked by an accidental doubling. Second, the
change is one line in a pure function and trivially revertable.

It is still a real risk and is stated here rather than discovered later.

### What is deliberately NOT changed, and why

The `imeNavBarPresent == true` branch (gesture navigation) is left exactly as
shipped. It almost certainly over-reserves by the same one inset — the framework
addition is unlikely to be conditional — but that branch was tuned and
device-accepted on a Pixel 8 Pro which is **not attached now**. Changing it blind
would risk re-opening the nav-glyph overlap that was misreported as fixed three
times (`CLAUDE.md` §3.1).

So: fix what is measured, leave what is not, and record the suspicion. Recorded
in §7 as the follow-up, to be verified the next time a gesture-navigation device
is available.

> **RESOLVED 2026-08-14 — the suspicion above was WRONG, and this paragraph is
> kept as written so the correction is legible.**
>
> Measured twice — first on an API 35 emulator (Android 15, density 2.625,
> gesture navigation), which needed no physical device, and then confirmed on the
> **real Pixel 8 Pro** the original suspicion was about:
>
> | | requested | IME window | grown? |
> |---|---|---|---|
> | Emulator, API 35, gesture | 749px | `[0,1651][1080,2400]` = 749px | **no** |
> | Pixel 8 Pro, Android 17, gesture | 769px | `[0,1475][1008,2244]` = 769px | **no** |
> | Galaxy A16, Android 15, 3-button | 758px | 893px | **yes, +135** |
>
> The framework did **not** grow the window in either gesture-nav case, so there
> is nothing double-counted and the gesture branch is correct as shipped. On the
> Pixel, with `mInputShown=true`, the bottom key row ends at y≈2128 while the
> system chevron, IME-switcher globe and gesture pill render at y≈2190..2218 —
> inside the reserved band, clear of the keys.
>
> The framework addition *is* conditional: it grows the IME window only when it
> draws no IME navigation bar into it. When it does draw one (gesture nav), the
> window spans through the navigation region — `navigationBars` inset source
> `[0,2337][1080,2400]` — and the keyboard must reserve that room itself.
> Confirmed on screen: the system's chevron, switcher and gesture pill render at
> y≈2320..2380, inside the band our content ends above at y=2274.
>
> A "self-measuring" replacement for the `imeNavBarPresent` branch was considered
> and **rejected**: both branches are now measured correct, and deriving the
> answer by comparing requested-to-actual window height is inherently a
> measure→observe→re-layout feedback loop on the synchronous IME path — the exact
> path whose layout requests broke the IME show handshake twice before. The
> branch stays.

---

## 2. Luxembourgish shows the wrong decimal separator (BR-74)

### Symptom
The device's primary language is Lëtzebuergesch; the dialpad's separator key
shows `.`. Luxembourg writes `1,5`.

### Root cause
`"lb"` is absent from `COMMA_DECIMAL` in `layout-engine/src/separator.rs`, so it
falls through to the period default.

### Fix
Add `"lb"`. One entry, alphabetically placed. The existing test
`the_table_is_lowercase_and_has_no_region_subtags` already guards the table's
shape; a new case pins the language.

### Scope note
The table is a hand-maintained CLDR subset and other languages may be missing
too. Auditing all of CLDR is a separate piece of work, not this fix — §7.

---

## 3. Autocorrect never fires (BR-12)

### Symptom
No typo is ever corrected. Reproduced with `xat`, `teh`, `recieve`, with
Auto-correction enabled in settings. **A/B-verified against a freshly rebuilt
`master`, which behaves identically** — this predates the current branch.

### Measurement
Instrumented `DeviceDictionary`'s spell-checker callback:

```
spell lang=en q='teh' attrs=0x5 n=2 sugg=[, ]
spell lang=pt q='teh' attrs=0x5 n=2 sugg=[, ]
spell lang=de q='teh' attrs=0x5 n=2 sugg=[, ]
spell lang=fr q='teh' attrs=0x5 n=2 sugg=[, ]
correct word='teh' primary='teh' applied=false withheld='null' alts=[] deviceKnown=[teh]
```

`0x5` = `RESULT_ATTR_IN_THE_DICTIONARY (0x1) | RESULT_ATTR_HAS_RECOMMENDED_SUGGESTIONS (0x4)`,
with **two empty-string suggestions**, for every word tried including nonsense.

### Root cause
Samsung's spell checker on this device answers *every* query with "this word is
in the dictionary, and I have recommended suggestions" — then supplies none.
`DeviceDictionary.knownLanguages(word)` therefore always contains the word, and
`chooseCorrectionFor` passes it as `deviceKnown`, which is exactly the input that
BR-12's no-clobber policy uses to refuse a correction. **The core is behaving
correctly on a false input.**

Two defects, one visible:

1. **The response is incoherent and must not be trusted.** A word cannot both be
   in the dictionary and have recommended corrections; a checker asserting both
   is not answering the question.
2. **Empty suggestion strings are added to the candidate buckets**
   (`out.add(info.getSuggestionAt(j))` filters nothing), so `""` is fed to the
   core's ranker as a device candidate. Independent, and wrong regardless.

### Fix
In `DeviceDictionary.Listener.onGetSentenceSuggestions`:

- Count the word as known only when `IN_THE_DICTIONARY` is set **and**
  `HAS_RECOMMENDED_SUGGESTIONS` is not. On a working checker `the` → `0x1`
  (known) and `teh` → `0x6` (not known), so correct behaviour is unchanged; on
  this device every word reports `0x5` and is correctly no longer treated as
  known.
- Drop blank suggestions before they reach the buckets.

### The testability seam this needs

`DeviceDictionary` has **no unit test** — it is built entirely from
`SpellCheckerSession` types that cannot be constructed on a host JVM. Its
siblings in `:platform-services` (`LanguageBundle`, `SessionPlan`,
`KeyboardLayoutChoice`) are all pure and all tested, so the pattern is
established: extract the decision, test the decision.

This design therefore adds a pure `SpellVerdict` to `:platform-services`:

```kotlin
object SpellVerdict {
    /** Does this response actually assert the queried word is a real word? */
    fun assertsKnown(attributes: Int): Boolean

    /** The usable suggestions in a response: blanks are not suggestions. */
    fun usableSuggestions(raw: List<String>): List<String>
}
```

Both take plain `Int`/`List<String>`, so they run under JUnit with no Android
framework. `SuggestionsInfo`'s attribute constants are compile-time literals, so
the test can reference the real flag values rather than re-declaring them.
`DeviceDictionary.Listener` keeps only the plumbing: read attributes, ask
`SpellVerdict`, fill the buckets.

### Why not "distrust a checker that returns empty suggestions"
That rule would still treat `0x5`-with-no-suggestions as *known* (the flag is
set and nothing better is offered), so it does not fix this device. The flag
combination is the signal that actually discriminates.

### Risk
If some real checker legitimately sets both flags for a word it knows, that word
loses its device-dictionary protection. The exposure is small: the core still
applies its own no-clobber policy against the bundled lexicons and the neural
gate before any correction is applied. Weighed against autocorrect being
**entirely dead** on this device, the trade is clearly worth it.

---

## 4. Invariants

1. `KeyboardGeometry.bottomBandPx` stays pure and Android-free; only its
   `false` branch changes.
2. No change to the gesture-navigation branch (§1).
3. `DeviceDictionary` keeps its existing async/listener contract — only the
   parsing of one callback changes.
4. Each fix is independently revertable and lands as its own commit.

## 4.1 Traceability and rollback

**BDD.** All three defects are failures of requirements that already carry
`@BR`-tagged scenarios — BR-73/BR-74 in `core/features/layout-engine.feature`,
BR-12 in the autocorrect features. No new requirement is created, so no new
scenario is required; `bdd_check.py` demands a real BR per scenario, not a
scenario per fix. The `lb` case is pinned by a Rust unit test, the band by
Kotlin unit tests, the spell-checker parsing by new `SpellVerdict` tests.

**Rollback**, per fix, all independent:

| Fix | Revert cost | Persisted state? |
|---|---|---|
| Bottom band | one line in a pure function + 2 test expectations | none |
| `lb` | one table entry | none |
| Spell verdict | one new pure file + the listener's two lines | none — the buckets are rebuilt on the next query |

None of the three touches a persisted format, so any can be reverted in
isolation without migration.

## 5. Alternatives rejected

1. **Have the view stop reserving any band and rely on the framework in both
   branches.** Probably correct, and simpler. Rejected for now: unverifiable
   without a gesture-navigation device, and the failure mode is the one this
   repo has already reported as fixed-when-it-wasn't three times.
2. **Detect the framework's addition at runtime** (compare requested height to
   the final window height and self-correct). Rejected: a feedback loop between
   measure passes, and `onMeasure` cannot see the final window height without a
   relayout — exactly the kind of layout-pass trickery that broke the IME show
   handshake twice (`KeyboardView.onMeasure` note).
3. **Drop the device dictionary entirely.** It is genuinely useful for scripts we
   ship no lexicon for. The defect is in trusting an incoherent answer, not in
   asking the question.
4. **Special-case Samsung by package name.** Brittle and untestable; the flag
   incoherence is the real signal and is vendor-neutral.

## 6. Verification

Host: `bash core/tools/ci-local.sh`, plus `./gradlew test` with the JUnit run
count checked.

Device (A16, the machine all three were found on):
- band: the keyboard's bottom row must sit directly above the nav bar —
  re-measure `Requested h` and the `navigationBars` `InsetsSource` frame, and
  confirm content bottom == nav bar top;
- separator: with Lëtzebuergesch primary, the dialpad key must show `,` and
  long-press `.`;
- autocorrect: `teh ` must become `the `, and a backspace must revert it;
- regression: `verify-on-device.sh` PASSED, and shift/dialpad/accents still work.

## 7. Deferred

| Item | Why | Revisit |
|---|---|---|
| ~~The gesture-navigation branch of `bottomBandPx` likely over-reserves by one nav inset too~~ | **CLOSED 2026-08-14 — the suspicion was wrong.** Measured on an API 35 emulator in gesture nav: requested 749px, IME window 749px — not grown, so nothing is double-counted and the branch is correct as shipped. See §"What is deliberately NOT changed" | Done. No physical gesture-nav device was needed; the emulator settled it |
| Auditing `COMMA_DECIMAL` against full CLDR | `lb` was found by chance; others are likely missing | A dedicated pass, ideally generated from CLDR rather than hand-listed |
| The device dictionary contributes nothing useful on this device | Its suggestions are all empty, so it is dead weight here | If a broader survey shows this is common, consider a health check that disables the source entirely |

---

## Audit log

### Pass 1 — 🚧 Incomplete

Gaps found:

1. **The tests that encode the current behaviour were not mentioned.** Three
   cases in `KeyboardGeometryTest` assert the `false` branch returns
   `navInsetPx`; the fix cannot land without rewriting two of them, and a design
   that omits that reads as if the change were free. Added §1's "tests that
   encode the old belief".
2. **`DeviceDictionary` has no unit test and cannot easily have one** — it is
   built from `SpellCheckerSession` types with no host-JVM constructor. The
   design prescribed a behaviour change with no way to test it first, which
   violates `CLAUDE.md` §3. Added the `SpellVerdict` pure seam, matching the
   pattern its already-tested siblings in `:platform-services` follow.
3. **The one-device risk was unstated.** The evidence that the framework adds
   the inset outside our view comes from a single handset; if another does not,
   the bottom row lands under the nav bar. Now stated explicitly, with the
   argument that bounds it.
4. Missing: traceability note (no new BR, existing scenarios cover), and a
   per-fix rollback table.

Changed: §1 gained the test-update list and the risk section; §3 gained the
`SpellVerdict` seam; §4.1 added (traceability + rollback).

### Pass 2 — ✅ Complete and verified

Verified against the code and the device, not recalled:

- The three `KeyboardGeometryTest` cases were read at lines 96–124; the two that
  change and the one that does not are named correctly.
- `ls apps/android/platform-services/src/test/…` confirms `DeviceDictionary` has
  no test while `LanguageBundle`, `SessionPlan`, `KeyboardLayoutChoice` and
  others do — so the seam follows an established pattern rather than inventing
  one.
- Every measurement quoted in §1 and §3 came from an instrumented build run on
  the A16 in this session; the instrumentation has since been reverted (`grep -c
  FKDIAG` → 0 in all three files, working tree clean).
- The autocorrect defect was A/B'd against a freshly rebuilt `master` before
  being attributed to anything, per `CLAUDE.md` §3.1 rule 4.
- `0x5 = RESULT_ATTR_IN_THE_DICTIONARY | RESULT_ATTR_HAS_RECOMMENDED_SUGGESTIONS`
  was checked against the framework's documented constant values (0x1 and 0x4),
  not assumed from the number.

Not claimed: nothing is implemented yet, and the fixes are unverified on device.
That is the build phase's job, and §6 says how.
