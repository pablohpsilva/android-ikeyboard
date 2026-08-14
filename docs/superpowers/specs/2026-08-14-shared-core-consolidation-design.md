# Shared-core consolidation — moving the last portable typing rules out of Kotlin

**Date:** 2026-08-14
**Requirements closed:** BR-38, BR-39 (single-responsibility modules, independent
evolution), and the portability half of BR-48 (shift/caps), BR-72
(slide-to-select), BR-74 (dialpad).
**Status:** design

---

## 1. The problem

The goal is that a second shell — Swift today, anything later — is *presentational*:
it renders, it routes touches, and it asks `core/` every question that has a
right answer. An audit of `master` @ `e6abd7d` measured how close we are:

| | Lines | Note |
|---|---|---|
| Rust core | 22,293 | 33 crates |
| Kotlin, hand-written | 4,845 | ime-service 2,713 + keyboard-view 2,132 |
| Swift, hand-written | ~1,270 | 5,972 − 3,703 generated − ~1,000 tests |
| FFI surface | 49 use cases | 42 bridge functions, 40 Kotlin call sites |

Broadly the goal is met — a ~1,270-line Swift shell already runs on the real
core. What blocks "purely presentational" is a residue of **portable behaviour
rules that exist only in Kotlin**. Each is a rule with no platform content, so
each is a rule the Swift shell must re-derive, and a second copy of a rule is a
defect by `CLAUDE.md` §2.

### 1.1 Two findings from the initial audit that measurement retracted

Recorded because both looked like defects and neither is:

- **Layout geometry is *not* duplicated.** `bridge.layoutKeys()` returns the
  core's `FfiKey` rectangles, `renderKeys()` maps them to `RenderKey`, and
  `Cell.Letter` carries `lx, ly, lw` in the core's logical space. The shell owns
  only the pixel projection — margins, gaps, band heights — which is
  presentation. iOS solves the same projection differently
  (`LayoutProjection.swift` fits an affine because SwiftUI buttons have no
  logical coordinate); two projections of one shared geometry is correct, not
  drift.
- **`SuggestionStrip.withGuaranteedVariant` is *not* a duplicate of
  `rank.rs::guarantee_fold_variant`.** The core guarantees the **shipped
  lexicon's** fold-group variant; the Kotlin post-step guarantees the **device
  dictionary's**, a source the core cannot see (the OS spell-checker). Same
  algorithm, different knowledge. See §7 for why deduping it is deferred rather
  than free.

---

## 2. What moves, and where — after querying `CODEMAP.md` (§2)

Every destination below **already exists**. This design creates exactly one new
crate, and only where an existing crate's README would have needed an "and".

| Kotlin today | Lines | Destination | Exists? | Why there |
|---|---|---|---|---|
| `CorrectionDetector.kt` (`Outcome`, `CorrectionSignal`, the detector) | 170 | **new** `featherkey-correction-events` | **no** | Not `featherkey-corrections`: that crate's job (its Cargo `description`, since it carries no README) is "on-device correction-signal **model**, persisted encrypted under Corrections". Adding the event→signal derivation makes it "the model **and** the derivation" — two crates by `CLAUDE.md` §4's own test. |
| `ShiftKey.kt` (`ShiftMode`, `onTap`, `afterLetter`, `afterAutoCaps`) | 62 | `featherkey-smart-typing` | **yes** | Its job is "auto-capitalization, double-space-period, smart-quote as pure functions". `ShiftMode` is the *stateful* expression of the same capitalization decision, and `afterAutoCaps` already consumes `auto_capitalize`'s verdict. One responsibility, not two. |
| `Dialpad.kt` (`DialKey`, `rows`) | 32 | `featherkey-layout-engine` | **yes** | Page layout, and locale-dependent. The crate already owns the alpha/numeric/symbol pages *and* `decimal_separator_for`, which the dialpad's last row consumes. |

**236 Kotlin lines of decision logic retired**, one new crate, two crates
extended. `ShiftMode` (13 lines) and `DialKey` (15) **stay in Kotlin**, because
`:keyboard-view` stores them as its own field types and cannot see the FFI types
(§3), so the retirement is 170 (all of `CorrectionDetector.kt`) + 49 (of 62) +
17 (of 32).

> **Measured after the build — the line count is not the win.** Hand-written
> Kotlin across `:ime-service`, `:keyboard-view` and `:ffi-bridge` went
> **5,095 → 5,115 lines: +20**. The two IME modules dropped 105 lines; the
> bridge gained 125 of forwarding and enum mapping. This design originally
> predicted "~210 net" removed, and that was wrong: it counted the rules leaving
> and under-counted the seam they leave through.
>
> The value is real but it is **not** fewer lines. It is that the *rules* — the
> one-slot revert lookback, the withheld-note shield, double-tap-to-lock, the
> E.161 rows and their locale separator — now exist once, in `core/`, where a
> second shell inherits them instead of re-deriving them. What remains in Kotlin
> is forwarding and `when`-mapping: code a reviewer can check by eye, with no
> behaviour to get subtly wrong. Anyone judging this work by diff size will
> conclude it did nothing.

`AccentSession.kt` (61) and `Alternates.kt` (19) were in this table in pass 1 and
have moved to §7. They are driven from inside the view's touch dispatch — see
§3.2 — so moving them violates this design's own constraint. That disqualification
is a finding, not a scope cut: it is recorded in §7 with what would have to change
first.

### 2.1 The `Outcome` enum is already duplicated three times

`Outcome` (Kotlin, `:ime-service`) mirrors `AutocorrectOutcome`
(`featherkey-core::correct`) which is mirrored again as `FfiAutocorrectOutcome`
and `AutocorrectOutcome` (`:ffi-bridge`). Moving the detector collapses the
Kotlin twin: the shell will hold the FFI enum only.

---

## 3. The hard constraint: `keyboard-view` must stay FFI-free

`apps/android/keyboard-view/build.gradle.kts` declares exactly two
dependencies — `androidx.core.ktx` and JUnit. It has **no** edge to
`:ffi-bridge`, and it must not gain one. Three of the five items above
(`ShiftKey`, `AccentSession`, `Alternates`, `Dialpad`) live in that module.

Putting the bridge behind the view would place a native call on `onTouchEvent`
and `onMeasure`. `CLAUDE.md` §3.1 records what synchronous work on an IME path
costs: a `ContentResolver` read there deadlocked system_server with no crash and
no log. A UniFFI call is not a `ContentResolver` call and would not deadlock —
but the direction of travel is wrong, and it would make the view untestable
without a native library.

**Rule adopted:** every moved rule is reached through `:ime-service`, which
already owns the bridge, and the answer is *pushed into* the view as plain data.
This is the pattern `setDecimalSeparator` already established for BR-74. The
view keeps its state fields; it loses the decision logic behind them.

The direction of dependency is therefore unchanged:
`:ime-service → :keyboard-view` and `:ime-service → :ffi-bridge`, never
`:keyboard-view → :ffi-bridge`.

### 3.1 The two seams this needs, concretely

The rule above is only credible if each moved call site has a route. Both do:

- **Shift.** `ShiftKey.onTap` is called at `render/TouchDispatch.kt:27`, *inside*
  the view. It therefore needs a new view callback — `onShiftTap: (Long) -> Unit`,
  alongside the existing `onCharKey`/`onFunctionKey` — which the service answers
  by calling the core and assigning `kb.shiftMode`. The callback is invoked
  **synchronously** from `onTouchEvent`, exactly as `onFunctionKey` already is,
  so the shift key still repaints in the same frame. `armShift`/`consumeShift`
  need no new seam: they are already called from the service
  (`FieldHandler.kt:60`, `TouchHandler.kt:46,89`, `GestureHandler.kt:77`) and
  simply forward to the core instead of to `ShiftKey`.
- **Dialpad.** `Dialpad.rows` is consumed by `layoutCells` → `buildCells`, which
  runs on the `onMeasure`/`onDraw` path. It is therefore **never** called live:
  the service fetches the rows when the language or field changes and pushes them
  with `setDialpadRows(rows)`, precisely as `setDecimalSeparator` does today.
  **`CellLayoutKey` must gain a rows identity** — otherwise a language change
  with a dialpad open serves cached cells built from the old rows. That is the
  same stale-cache defect the BR-74 design gate caught, and `sepLabel` alone no
  longer covers it once the whole row set is pushed rather than derived.

### 3.2 Why `AccentSession` and `Alternates` cannot follow

`accentSession.moveTo(x, …)` is called at `render/TouchDispatch.kt:316`, on
`ACTION_MOVE` — 60–120 times per second for the duration of a slide. Routing that
through the service and across the FFI would put a native call on the drag path
to compute `((x − left) / cellW)`, which is pixel arithmetic, not typing policy.
`Alternates.of` is the same story one level up: 19 lines choosing between two
lists, where the list that matters — the keymap's variants — **already comes from
the core** via `onAccentAlternates` → `bridge.alternatesFor`.

So the portable knowledge in both is already core-side. What is left in Kotlin is
popup interaction state, the same category as `EmojiPage`'s scroll model. Moving
it would trade a real hot path for no shared knowledge. See §7.

---

## 4. Port traits

None. Every crate here is pure — `smart-typing`, `keymap` and `layout-engine`
already declare no `contracts` dependency, and `featherkey-correction-events`
must not acquire one: it derives signals, it does not persist them. Persistence
stays with `featherkey-corrections` behind the existing `SecureStore` port.

This keeps all three destinations in the `domain` layer with no new inward edges,
so `tools/fitness/check.py`'s layer rule is satisfied by construction.

### 4.1 FFI shape, and who owns the state afterwards

The surface grows from 49 use cases to 60. That is a large jump for a refactor
and is justified per group rather than in bulk:

| Group | New FFI methods | Per keystroke? | State owner afterwards |
|---|---|---|---|
| Shift | `shift_on_tap(current, gap_ms)`, `shift_after_letter(current)`, `shift_after_auto_caps(current, wants_caps)` — plus an `FfiShiftMode` enum | `shift_after_letter` — **yes**, once per committed letter | **The view.** All three are *pure transitions*: `(state, input) → state`. `KeyboardView.shiftMode` stays the single copy, so there is no cross-boundary state to desynchronise. |
| Dialpad | `dialpad_rows() -> Vec<FfiDialKey>` | no — on language/field change | The view, as pushed data. |
| Correction events | `correction_on_autocorrect`, `_reset`, `_on_backspace_undo`, `_on_suggestion_picked`, `_on_delete_retype`, `_note_withheld`, `_on_manual_word`, `_clear`, `_expire_withheld` — plus an `FfiCorrectionSignal` payload enum | `_reset` — **yes**, via `clearCorrectionLookback()` on every typed character | **The core**, behind the existing `Mutex`. This is the one item whose state crosses the boundary, and it should: the detector's state is a *learning* concern and its consumer (`featherkey-corrections`) is already core-side. The Kotlin class disappears entirely rather than becoming a proxy. |

Two new calls land on the per-keystroke path (`shift_after_letter`,
`correction _reset`). The service already makes several per keystroke and the
budget is 3–4 ms (BR-1); these are in-process calls over primitives. §9 measures
rather than assumes.

`CorrectionDetector` documents itself as "not thread-safe: intended to be driven
from the single input thread". Core-side it acquires the same `Mutex` as every
other use case, which strengthens that guarantee rather than weakening it.

### 4.2 File-size budget

`core/tools/fitness/check.py` enforces ≤ 500 lines per file and ≤ 60 per
function. The Rust port of `CorrectionDetector` is ~170 Kotlin lines plus
doc comments and tests; tests live in `#[cfg(test)]` modules that count toward
the file. It is therefore planned as `lib.rs` (types + detector) with the test
module split into `tests.rs` if `lib.rs` passes 400 lines — decided by
measurement during the build, not guessed here. `smart-typing` and
`layout-engine` each gain a new module file rather than growing an existing one.

---

## 5. Invariants

1. **Behaviour is bit-identical.** Every moved rule keeps its current output for
   every input. The Kotlin tests that exist today (`ShiftKeyTest`,
   `AccentSessionTest`, `AlternatesTest`, `DialpadTest`,
   `CorrectionDetectorTest`) are the specification; each is ported to Rust
   **before** the Kotlin is deleted, and the Kotlin test stays green against the
   Kotlin implementation until the switchover commit.
2. **`keyboard-view` gains no dependency.** Enforced by reading its
   `build.gradle.kts` in the build-phase gate.
3. **No new panic path.** `unwrap`/`expect`/`panic` stay denied; every FFI entry
   returns a total value.
4. **The bridge may be absent.** Every new bridge call site uses the established
   `runCatching { bridge?.… }.getOrNull() ?: <fallback>` shape, and the fallback
   must be the *current* behaviour, not a degraded one. A cold start or a failed
   core must not strand shift in caps or break a long-press.
5. **No behaviour is added.** This is a move, not a feature. Anything that would
   change what the user sees belongs to a different design.

---

## 6. Cost that must be paid explicitly

New FFI symbols change the UniFFI API checksum, which invalidates **every**
prebuilt `.so`. The plan therefore ends with a full `build-jni.sh` for all ABIs
and a device run, not a host-only gate. This is known and cheap —
`uniffi-bindings-can-regenerate-offline` — but it is a required step, not an
afterthought.

Hot-path cost: `shift_after_letter` runs once per committed letter. The service
already makes several FFI calls per keystroke and the keystroke budget is 3–4 ms
(BR-1); one more in-process call is microseconds. The build gate measures rather
than assumes.

---

## 7. Deferred — recorded, not dropped

| Item | Why not now | Revisit |
|---|---|---|
| **Gesture switchover** (retire `GestureDecoder.kt`, 304 lines, in favour of `featherkey-gesture` over `decode_gesture`) | The single biggest dedup, and the single biggest risk: swipe is the feature most recently tuned for latency (430–780 ms → ~30–50 ms) and most recently device-accepted. It is already scheduled as its own gated wave in `2026-08-04-ios-gesture-into-core-design.md` §5–§6.5, and the twin is pinned by verbatim-ported test fixtures so it cannot silently drift meanwhile. Folding it into a refactor whose stated constraint is "don't break the app" would be the wrong bundle. | Its own design → plan → build cycle, with an A/B swipe-quality comparison on device. |
| **`AccentSession.kt` (61) and `Alternates.kt` (19)** | Disqualified by this design's own §3 rule, not by scope appetite. `moveTo` runs on `ACTION_MOVE` inside the view (`TouchDispatch.kt:316`), and what it computes is pixel arithmetic; the portable part — *which* variants a character offers — already comes from the core via `bridge.alternatesFor`. Moving them would put a native call on the drag path in exchange for no shared knowledge. Note this means `featherkey-keymap`'s stated job, "the single source for the long-press popup **and slide-to-select** (BR-72)", currently over-claims: it owns the content, not the selection. | When the view gains a legitimate non-FFI seam for drag state, or if a second shell shows the selection rule actually diverging. The over-claim should be corrected in the crate's README meanwhile. |
| `KeyRepeat.kt` (22 lines) | Four constants and a subtraction. An FFI round trip per repeat tick to share `(current − 8).coerceAtLeast(28)` is exactly the speculative generality `CLAUDE.md` §4 forbids. The knowledge is one line; a Swift copy is cheaper than the seam. | If a third shell appears, or if the curve ever becomes user-configurable. |
| `GestureGeometry.kt` (33 lines) | Applies per-key tap offsets to key centres before the *Kotlin* decoder. It is dead code the moment the gesture switchover lands, so moving it now is churn that must then be moved again. | With the gesture wave. |
| Device-variant strip post-step (`SuggestionStrip.withGuaranteedVariant`) | Deduping means passing device candidates' variants into `rank_suggestions` so the core guarantees both sources. That changes *ranking behaviour*, not just code location — it is a feature change wearing a refactor's clothes, and §5.5 forbids it here. | Its own design; the ranking change needs its own device acceptance. |
| `TypingRules.kt` remainder (`AutoCaps.isCapitalizableTextField`, `FieldLayout`, `EnterKey`, `GraphemeDeletion`) | Correctly platform-side. The first three read Android `InputType`/`EditorInfo` constants; `GraphemeDeletion` needs ICU `BreakIterator`. Moving them would push Android knowledge into a core that a fitness function forbids from importing it. | Never — this is the intended end state. iOS supplies its own equivalents from `UITextInputTraits`. |

---

## 8. Alternatives rejected

1. **Give `keyboard-view` the bridge and call the core directly.** Fewest lines
   changed, and the moved rules would sit where they already sit. Rejected: it
   puts a native call on `onTouchEvent`/`onMeasure`, makes a pure view module
   need a native library to unit-test, and reverses the layering the whole
   program exists to establish (§3).
2. **One new crate for everything** (`featherkey-key-behavior`). Tidy on paper.
   Rejected: shift changes for capitalization reasons, the dialpad for layout
   reasons, correction signals for learning reasons. Three reasons to change is
   three responsibilities (`CLAUDE.md` §4), and it would orphan the destinations
   that already claim two of those jobs.
3. **A new crate per item.** Rejected for the opposite reason: fragmentation,
   and two of the three have an existing owner whose stated job already covers
   them. Only `correction-events` earns a crate, because no existing crate's job
   covers it without an "and".
3b. **Put the correction detector in `featherkey-corrections`.** One fewer crate,
   and its consumer is right there. Rejected on the README-"and" test (§2), but
   it is the closest call in this design: if the detector turns out to need the
   model's state to decide anything, the split is wrong and they should merge.
   It does not today — the detector reads none of the model's data.
4. **Do the gesture switchover in the same wave.** It is the largest single win
   (304 lines) and would make the headline number look much better. Rejected on
   risk: see §7. A refactor that regresses swipe quality has cost more than it
   saved.
5. **Delete the Kotlin and call the core, without porting the tests first.**
   Faster. Rejected: the Kotlin tests are the only written specification of
   rules like `CorrectionDetector`'s `withheldFresh` shield, whose subtlety is
   entirely in its edge cases. Porting them first is what makes "bit-identical"
   checkable rather than hoped for.

---

## 9. Verification plan

Host gates, in CI order (`bash core/tools/ci-local.sh`): Rust tests, fitness
functions, BDD traceability, codemap freshness, `cargo deny`. Plus the Android
unit tests (`./gradlew test`) — with the **run count** checked in the JUnit XML,
because `UP-TO-DATE` makes `BUILD SUCCESSFUL` no evidence a test executed.

Device gate: `bash apps/android/tools/verify-on-device.sh` must pass — it asserts
`mCurImeId` is FeatherKey *and* that a key tap changes the field. Beyond the
script, this design touches four things a script cannot see, so each is exercised
by hand on device: **shift** (tap → one-shot, double-tap → lock, third tap →
off), **long-press accents** (open, slide, release), **the dialpad** (both
separator locales), and **an autocorrect revert** (type, let it correct,
backspace — the signal must still be recorded).

No claim of device success without that run; "unverified on device" is the
honest phrase otherwise (`CLAUDE.md` §3.1).

### 9.1 Traceability artifacts

- **BDD.** `bdd_check.py` requires that every scenario carries a real `@BR` tag,
  **not** that every BR has a scenario — BR-38 and BR-39 have none today and
  this design adds none, because "the code is modular" is not observable
  behaviour. The behavioural rules that move do get scenarios in their new home:
  `@BR-48` shift transitions in `core/features/smart-typing.feature`, `@BR-74`
  dialpad rows in `core/features/layout-engine.feature`, and a new
  `core/features/correction-events.feature` tagged with the BRs the learning
  signals already serve (`@BR-22`, `@BR-26` gating; `@BR-12` gate outcomes).
  Whether an existing tag fits or a new BR is needed is settled in the plan
  against the BRD, not assumed here.
- **Coverage.** The Definition of Done requires ≥ 98% line coverage. The ported
  Kotlin tests are the floor, not the target: `CorrectionDetector`'s
  `withheldFresh` shield and the triple-tap shift release are the branches most
  likely to be missed.
- **`CODEMAP.md`** is regenerated (`python3 core/tools/codemap.py`), never
  hand-edited; `--check` is in the CI gate.
- **BRD traceability rows** are updated for any BR whose implementing module
  changes.

### 9.2 Rollback

Each of the three moves is independent and lands as its own commit sequence, so
any one can be reverted without the others. The riskiest —
`featherkey-correction-events` — touches learning only: reverting it restores the
Kotlin detector with no persisted-data migration, because the detector holds
*transient* lookback state and writes nothing. The shift and dialpad moves are
likewise stateless at rest. **No schema or persisted format changes anywhere in
this design**, which is what makes rollback cheap.

---

## Audit log

### Pass 1 — 🚧 Incomplete

Gaps found:

1. **Two of the five proposed moves violate this design's own §3 rule.**
   `AccentSession.moveTo` is called from `render/TouchDispatch.kt:316` on
   `ACTION_MOVE`, and `Alternates.of` from the same file — both inside the view.
   §3 forbids the view reaching the bridge, so neither can move as written. The
   design asserted the routing without checking the call sites.
2. **`ShiftKey.onTap` was assumed service-driven; it is not.** It is called at
   `render/TouchDispatch.kt:27`, inside the view. Without a new callback the
   shift move is impossible, and the design named no such seam.
3. **The dialpad's stale-cache defect was not addressed.** `Dialpad.rows` feeds
   `layoutCells`, whose `CellLayoutKey` currently keys on `sepLabel`. Pushing
   whole rows instead of deriving them makes that key insufficient — the exact
   defect the BR-74 design gate caught, reintroduced.
4. **No FFI cost stated.** 49 → 60 use cases, two of them on the per-keystroke
   path, was neither counted nor justified.
5. Missing: state ownership after each move, file-size budget (§4.2), BDD
   scenario plan, coverage target, `CODEMAP`/BRD updates, rollback.

Changed: §2 table cut from five items to three (264 lines, not 344) with the
disqualification recorded as a finding; §3.1 added naming both seams concretely,
including the `CellLayoutKey` rows identity; §3.2 added explaining why the two
disqualified items stay, and noting that `featherkey-keymap`'s README over-claims
slide-to-select as a result; §4.1 added (FFI table, per-keystroke marking, state
owner per group); §4.2 added (file-size budget); §7 gained the
`AccentSession`/`Alternates` row; §8 alternatives 2/3 corrected to the real scope
and 3b added for the closest call; §9.1 and §9.2 added (traceability, rollback).

### Pass 2 — ✅ Complete and verified

Verified against the code rather than recalled:

- Every call site named in §3.1 and §3.2 was read: `TouchDispatch.kt:27`
  (`ShiftKey.onTap`), `:316` (`accentSession.moveTo`), `KeyboardView.kt:131,134`
  (`armShift`/`consumeShift`), `FieldHandler.kt:60`, `TouchHandler.kt:46,89`,
  `GestureHandler.kt:77`.
- `apps/android/keyboard-view/build.gradle.kts` declares only
  `androidx.core.ktx` and JUnit — the §3 constraint is real, not assumed.
- Every destination crate exists and its stated job was read from its README or
  Cargo `description` (`corrections` has no README; its description is the
  source of truth for the §2 "and" test).
- `bdd_check.py` was read: it requires a real `@BR` per scenario, not a scenario
  per BR. §9.1's claim about BR-38/39 is therefore correct, and `grep -rn
  'BR-38\|BR-39' core/features/` returns nothing, confirming it.
- The two retracted findings in §1.1 were each verified by reading the code that
  disproves them (`TouchHandler.renderKeys`, `CellLayout.Cell.Letter`,
  `rank.rs::guarantee_fold_variant`, `StripPresenter.rankedCompletions`).

Not verified, and not claimed: nothing is built yet. This is a design; its
evidence is that the code it describes says what it says. The behavioural claims
(bit-identical output, latency) are the build phase's to prove, per §9.
