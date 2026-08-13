# Engineering debt and shipping gaps — design

**Date:** 2026-08-13
**Status:** design, gated per CLAUDE.md §1
**Scope:** the two categories the user selected — engineering debt (category 3)
first, then the two gaps already shipping in 0.3.0 (category 1). Phase 1's
thirteen workstreams are explicitly *out* of scope.

---

## 1. The problem, stated once per item

Six items. Two are user-visible defects shipping today; four are debt that makes
the next thirteen workstreams slower or less safe.

| # | Item | Why now |
|---|---|---|
| D1 | Kotlin function length is ungated | The fitness gate enforces ≤ 60 lines on Rust only. Seven Kotlin functions already exceed it, one at 154. Phase 1 lands most of its code in Kotlin. |
| D2 | The FFI surface is barely covered | 213 of the workspace's 283 uncovered lines are in `src/ffi/`. `decode.rs` is at 0%. The coverage floor sits at 97 because of it. |
| D3 | No JVM test can reach the native core | The stale-`.so`/stale-bindings failure mode passes every gate and produces a keyboard that cannot type. Nothing catches it before a device. |
| D4 | No currency / dash / quote long-press variants | A genuine iOS-parity gap. `featherkey-keymap` covers letters only. |
| D5 | The mic key sends audio off-device, undisclosed | BR-43. Shipping in 0.3.0 in a product whose pitch is that nothing leaves the device. |
| D6 | Four typing behaviours cannot be turned off | BR-15 requires autocorrect be reducible or disabled. The only switch that exists is `learningEnabled`. |

---

## 2. Requirements closed

| Item | BR | What "closed" means |
|---|---|---|
| D1 | — | No BR. ARCH §6 ("≤ 60 lines per function") currently applies to Rust only; this makes the written rule executable for Kotlin too. |
| D2 | — | No BR. IMPLEMENTATION_PLAN §3.2 DoD: "coverage ≥ 98% line". The floor is 97 today; this is the debt that buys it back. |
| D3 | BR-65 (partial) | The supply-chain/build-integrity posture assumes the shipped binary matches the audited source. Today nothing verifies the *loaded* binary against the *committed* bindings. |
| D4 | BR-72, BR-18 | Slide-to-select alternates extend to the symbol keys, ordered by the active languages exactly as letters are. |
| D5 | **BR-21 (M), BR-22 (M)**, BR-43 (C) | Dictation's off-device delegation is disclosed before it can be used, and is refusable. |
| D6 | BR-15 (C) | Autocorrect is user-disableable; predictions, auto-capitalisation and the period shortcut get the same treatment. |

### A note on priority, because it changes the ordering

BR-43 is a **Could**, and it would be easy to read D5 as optional because of it.
That reading is wrong twice over:

1. BR-43's text is conditional — "**If** dictation is offered, it must honor the
   same privacy/on-device guarantees as typing". MoSCoW governs whether to
   *build* dictation. FeatherKey already built it and ships it. The condition is
   therefore live, and its obligation is not a Could.
2. The obligation is independently carried by two **Musts**. BR-21: "No
   analytics, telemetry, or data collection may occur without the user's
   explicit, informed, opt-in consent." BR-22: "The user must have clear,
   plain-language visibility into what (if anything) is collected." Handing
   microphone audio to a third-party recognizer is collection, by someone, of
   something the user said — with no consent and no visibility today.

D5 is consequently the highest-priority item in this document, and the only one
that is a live breach of a Must. D6's BR-15 really is a Could, and is treated as
one (see §9).

---

## 3. What already exists (CODEMAP §2 query)

Queried before designing anything:

```
grep -n 'Currency\|Dash\|Quote\|Dictation\|Aggressiveness' CODEMAP.md   -> no matches
grep -n 'BR-72' CODEMAP.md   -> featherkey-keymap (domain), keymap.feature
grep -n 'BR-15' CODEMAP.md   -> autocorrect-gate, personalization  (mechanism, no switch)
grep -n 'BR-43' CODEMAP.md   -> no matches
```

The decisions that follow from the table in CLAUDE.md §2:

- **D4 → extend `featherkey-keymap`.** Its one responsibility is already "given a
  base key and the active languages, which variants to offer and in what order".
  A symbol is a base key. A second crate would be two copies of the same
  ordering rule. Its README already records this as its own deferred item.
- **D2 → extend the existing `ffi/tests.rs` module tree.** The parity-test
  modules landed in P0-B…F are the pattern; new tests join them rather than
  inventing a second harness.
- **D6 → extend `KeyboardAppearancePrefs`'s sibling pattern**, not
  `ConsentStore`. `ConsentStore` is DataStore-backed because consent is a
  privacy decision read asynchronously at onboarding; typing behaviour is a
  display-style preference read synchronously per field, which is exactly what
  `KeyboardAppearancePrefs` (SharedPreferences) exists for. A *new* class rather
  than new fields on that one: "how the keyboard looks" and "what the keyboard
  does to my text" are two reasons to change (CLAUDE.md §4, SOLID).
- **D5 → extend the existing onboarding flow.** `apps/android/onboarding` already
  owns consent copy and its store.
- **D1 → extend `tools/fitness/check.py`.** `check_function_lengths` and
  `_strip_noncode` exist; the change is a Kotlin-aware scanner beside them.
- **D3 → new test source set in `apps/android/ffi-bridge`.** No existing module
  has host-JVM native tests; there is nothing to extend.

---

## 4. D1 — gate Kotlin function length

### The obstacle the current code records

`check.py`'s own docstring explains why Kotlin was skipped: the brace-counting
heuristic depends on `_strip_noncode`'s Rust-specific literal stripping, and
Kotlin's string templates and expression bodies break it. That is a real
obstacle, and the design must answer it rather than ignore it.

### Decision: gate block-bodied functions only

A Kotlin function has either a block body (`fun f() { … }`) or an expression body
(`fun f() = expr`). Only the block body can grow into a god-function; an
expression body that needs 60 lines is a lambda, and its lambda is a block we can
still count. The scanner therefore:

1. finds a `fun` token that is not `fun interface` (Kotlin's SAM-conversion
   keyword — a false positive worth 192 lines in `FeatherKeyBridge.kt`);
2. balances parentheses forward to the end of the parameter list, so
   multi-line signatures are one unit;
3. reads the first `{` or `=` after it. `=` → expression body → **not gated**,
   and that exclusion is documented, not silent;
4. `{` → counts to the matching close using a Kotlin-aware `_strip_noncode`
   that additionally blanks `"""…"""` and `${…}` template expressions.

### The seven violations, measured

Measured with a prototype of the scanner above, run over
`apps/android/**/*.kt` excluding `build/` and `generated/`. It is a prototype,
so **the authoritative list is whatever the implemented gate reports on its
first run** — if that list differs from this table, the table is what was wrong,
and the plan must be corrected rather than the gate loosened.

| Lines | Function | File |
|---:|---|---|
| 154 | `KeyboardView.buildCells` | `keyboard-view/render/CellLayout.kt:59` |
| 114 | `KeyboardView.handleTouch` | `keyboard-view/render/TouchDispatch.kt:41` |
| 81 | `GestureDecoder.decode` | `ime-service/GestureDecoder.kt:123` |
| 79 | `PrivacySection` | `settings-ui/sections/PrivacySection.kt:35` |
| 65 | `TypingSection` | `settings-ui/sections/TypingSection.kt:35` |
| 63 | `KeyboardView.drawBoard` | `keyboard-view/render/KeyPainter.kt:47` |
| 61 | `LanguagesSection` | `settings-ui/sections/LanguagesSection.kt:30` |

### Reuse, not re-globbing

`check.py` already has `kotlin_sources()` — every authored `.kt` under
`apps/android`, with `build/` and `generated/` excluded. The new scanner consumes
it. A second glob with its own exclusion list is exactly the kind of duplicated
knowledge that drifts (CLAUDE.md §4, DRY).

The fitness tooling has its own unit tests (`core/tools/tests/`, run by
`ci-local.sh` via `python3 -m unittest discover`), including
`test_fitness_kotlin.py`. The Kotlin function scanner joins them — with cases for
each thing that made this hard: `fun interface`, an expression body, a
multi-line signature, a string template containing a brace, and a genuinely
oversized function.

### Decision: split all seven; grandfather nothing

`KOTLIN_GRANDFATHERED` was deliberately emptied on 2026-08-13 and the reasoning
recorded there. Re-populating it one day later, for functions in files that task
*just* created, would make the ratchet a formality. The three Compose sections
split into sub-composables, which is the idiomatic Compose decomposition anyway;
`buildCells` and `handleTouch` split by page/gesture-phase; `drawBoard` by band.

**Rejected:** raising `MAX_FN_LINES` for Kotlin (a different number for the same
rule is two rules); a `@Suppress`-style opt-out comment (an opt-out nobody can
see in aggregate is an opt-out everybody takes).

---

## 5. D2 — close the FFI coverage gap

### Measured baseline (`cargo llvm-cov report --summary-only`, 2026-08-13)

| File | Lines | Missed | Cover |
|---|---:|---:|---:|
| `ffi/learn.rs` | 89 | 78 | 12.36% |
| `ffi/decode.rs` | 59 | 59 | 0.00% |
| `ffi/ffi_types.rs` | 53 | 30 | 43.40% |
| `ffi/layout.rs` | 34 | 19 | 44.12% |
| `ffi/correct.rs` | 34 | 19 | 44.12% |
| `ffi/lifecycle.rs` | 28 | 5 | 82.14% |
| `ffi.rs` | 8 | 2 | 75.00% |
| `ffi/diagnostics.rs` | 43 | 1 | 97.67% |
| **ffi total** | | **213** | |
| **workspace** | 9514 | 283 | **97.03%** |

213 of 283 uncovered lines are in one directory. Everything else in the workspace
is already at 99.3%.

### Decision: unit-test the exported methods directly, in-crate

These are thin adapters — lock, map, delegate. What is untested is the *mapping*:
`i32::try_from(...).unwrap_or(i32::MAX)` saturation, the `usize::try_from(k)`
negative-clamp, the `u32::try_from(count).unwrap_or(0)` legacy-import clamp, the
empty-string → `FfiError::TouchModel` path in `observe_tap`, the sensitivity gate
threading through `FieldSource`. Each is a boundary rule from spec §0.1 with a
stated intent and no test.

Tests go in `ffi/tests/` as new file-based modules (one per exported file whose
coverage is being closed) so `tests.rs` stays under the 500-line cap.

### Where this lands, arithmetically — a prediction to check against, not a target

If every `src/ffi/` line becomes covered, missed drops from 283 to 70 against
9,514 lines: **99.26%**. New test code is itself covered, so the real figure
lands at or above that. This is written down so the plan has something to falsify:
a measured result far below ~99% means the work did not do what it claimed, and
the response is to find out why — not to set the floor to whatever came out.

### Decision on the floor: measure, then ratchet — no target picked in advance

The floor moves to the *measured* post-work number rounded down. It is not
chosen first and then engineered toward. This is the rule already recorded in
`ci-local.sh` after a 97.30 figure quoted from a report set the comment wrongly:
**never set this threshold from a number that was not measured on this machine,
in this run.** If the measurement lands below 98, the floor lands below 98 and
the remainder stays tracked — a floor that is not the measurement is a lie in
either direction.

**Rejected:** `#[coverage(off)]` or llvm-cov `--ignore-filename-regex` on
`src/ffi/`. Excluding the least-tested file in the workspace from the coverage
number is how a gate becomes decorative.

### Explicitly not covered

`tools/uniffi-bindgen-tool/src/main.rs` (3 lines, 0%) is a `main()` that calls
`uniffi::uniffi_bindgen_main()`. It stays uncovered and stays counted.

---

## 6. D3 — let a JVM test reach the real native core

### The failure this exists to catch

Recorded twice in this repo's history: the committed UniFFI bindings and the
loaded `.so` can disagree — either because the bindings are stale, or because the
`.so` is. UniFFI detects the mismatch at runtime via a checksum, the bridge's
`runCatching` swallows it, `bridge` stays null, and **the keyboard cannot type at
all while every function key still works.** Every gate in `ci-local.sh` passes,
because `bindings_check.py` compares the committed bindings to the Rust *source*,
never to a built binary.

### Decision: a host-JVM smoke test in `ffi-bridge`, gated on presence, required in CI

- A new `src/test/kotlin` source set in `:ffi-bridge` with a test that opens a
  real `KeyboardCore` against a temp file and calls one method per exported file.
- It loads a **host-target** `cdylib` (`libfeatherkey_core.dylib` / `.so`) built
  by `cargo build -p featherkey-core --features uniffi`, located via
  `jna.library.path`. The Android `.so` files are irrelevant here and stay
  ignored; the host library is a build artifact and is **not** committed
  (`.gitignore` already forbids native binaries).
- **Presence handling is the crux.** A test that silently skips when the library
  is missing is a test that silently never runs. So: the test skips (JUnit
  `Assume`) when the library is absent *and* `FEATHERKEY_REQUIRE_NATIVE` is
  unset; when that variable is set — which `ci-local.sh` and CI both do — a
  missing library is a **failure**, not a skip.

This keeps `./gradlew test` working on a machine without cargo while making the
gate real everywhere it matters.

### Who builds the library, and how the test finds it

Under-specifying this is how the gate ends up permanently skipped, so it is
pinned here:

- `featherkey-core`'s manifest already declares
  `crate-type = ["lib", "cdylib", "staticlib"]` — verified, so a host `cdylib`
  needs no manifest change, only a build.
- `ci-local.sh` gains one step **before** the Kotlin gate:
  `cargo build -p featherkey-core --features uniffi`, which writes
  `core/target/debug/libfeatherkey_core.{dylib,so}`. `core/target/` is already
  git-ignored, so the artifact cannot be committed.
- The same step exports `FEATHERKEY_REQUIRE_NATIVE=1`, and `:ffi-bridge`'s
  `test` task sets `systemProperty("jna.library.path", …)` to that directory,
  resolved relative to the Gradle project so it works from any cwd.
- CI mirrors the identical two lines. The variable is what makes a missing
  library fatal rather than a skip.

### Feasibility, verified rather than assumed

Two assumptions would sink this design if wrong, so both were checked against
the code before it was written:

- **The generated bindings must not need Android.** `featherkey_core.kt` (4,459
  lines) imports only `com.sun.jna.*` and `java.*` — no `android.*` anywhere. A
  plain JVM can load and call them. `FeatherKeyBridge.kt` likewise imports only
  its own generated types.
- **JNA must be on the test classpath in its plain form.** `:ffi-bridge`
  currently declares `implementation("net.java.dev.jna:jna:5.15.0@aar")` — the
  `@aar` classifier is the Android dispatcher and is useless on a host JVM. The
  module gains a `testImplementation` on the same version *without* the
  classifier. The two coexist; only the test source set sees the JAR.

### Scope boundary

This closes "no JVM test can reach the native core". It does not migrate the
Rust-side parity tests into Kotlin, and it does not attempt to run the Android
`ime-service` tests against the core. The parity tests stay where they are; their
value is proving core behaviour, which is orthogonal.

**Rejected:** formally adopting "Rust-side + Swift + device acceptance" as the
whole contract (the option the handoff doc left open). It is cheaper, but it
leaves the one failure mode that has actually bitten this project twice
detectable only by a human typing on a phone.

---

## 7. D4 — currency, dash and quote long-press variants

### Decision: extend `featherkey-keymap`, same shape, same ordering rule

`alternates_for(base: char, langs: &[String]) -> Vec<String>` already answers
exactly this question and is already reached from Kotlin via
`FeatherKeyBridge.alternatesFor`. The change is to `inventory()` and
`priority_for()` — data, not structure. No new crate, no new FFI method, no new
Kotlin plumbing on the lookup path.

### The inventory — exactly four base keys

| Base | Where it lives on the board | Variants (default order) |
|---|---|---|
| `$` | NUMBERS row 2, position 7 | `€ £ ¥ ₩ ₹ ₽ ¢ ₪ R$` |
| `-` | NUMBERS row 2, position 1 | `– — •` |
| `'` | punctuation row (both pages) | `' ' ‚` |
| `"` | NUMBERS row 2, position 10 | `" " „ « »` |

Every one of these four is a key that actually exists on the Android board —
verified against `CellLayout.kt`'s `NUMBERS_R2` and `PUNCT_R3`. A variant table
for a key nobody can press is dead data.

`€ £ ¥` also have dedicated keys on the symbols page. The overlap is deliberate
and matches iOS: the dedicated keys are for a user who knows where they are, the
long-press is for a user who does not.

### Deliberately deferred: `.`, `?`, `!`

Their iOS variants (`…`, `¿`, `¡`) are real, but arming a long-press on a key
changes *when that key commits* (see below), and `.` is the single most
timing-sensitive key on the board — it drives double-space-period, sentence
detection and auto-capitalisation. Changing its commit moment as a side effect of
adding an ellipsis is a bad trade. Recorded in the crate README as deferred, with
this reason.

### The ordering rule

Same as letters: the first *active* language that has a preference decides.
Currency is the case that matters — a `pt`-primary user should get `R$` reachable
first, a `de` user `€`, a `en-GB` user `£`. Priority is keyed on the **primary
subtag** exactly as today (`pt-BR` → `pt`), which means region-specific currency
(`en-GB` → `£` vs `en-US` → `$`) is **not** distinguishable under the current
signature.

**Decision: accept that limitation for this task and record it**, rather than
widening `alternates_for` to take a region. Widening the signature changes the
FFI surface, and the committed UniFFI bindings cannot be regenerated offline
(ADR-21) — that is a Phase 1 decision with a bindings-regeneration cost, not a
data change. Currency therefore orders by primary language: `pt` → `R$` first,
`en` → default order, and the full set is always reachable.

### The Kotlin side is not a one-line widening

The obvious reading — "loosen the `page == Page.ALPHA && hit is Cell.Letter`
guard" — is wrong, and checking the code rather than assuming is what caught it.
Two structural facts:

1. **Symbol keys are a different type.** `CellLayout.buildCells` emits
   `Cell.Letter` only when it has decode keys, which is the alpha page alone.
   The numbers and symbols pages emit **`Cell.Char`**. The whole long-press path
   is typed to `Cell.Letter`: `gestureCell: Cell.Letter?`,
   `accentPopupRect(base: Cell.Letter, …)`, `startAccentMode`.
2. **Symbol keys commit on DOWN.** In `handleTouch`, the alpha-letter branch
   defers the commit to UP so a press can become a swipe; every other cell takes
   the `else` branch and calls `fire(hit, …)` immediately. A key that has already
   inserted its character cannot then offer a variant without deleting it again.

So the design is: introduce a **labelled-cell** notion covering `Cell.Letter` and
`Cell.Char`, widen the long-press path to it, and — for a `Cell.Char` **that has
alternates** — defer its commit from DOWN to UP, exactly as letters already
behave.

The deferral is scoped to the four keys with variants. Every other symbol key
keeps firing on DOWN, so the board's feel is unchanged except on the keys that
gained a new behaviour, which is where a changed feel is expected. This is also
why `.`/`?`/`!` are out of scope: they would inherit the deferral for the sake of
one variant each.

`AccentSession` still needs no change — it takes the variant list as data and has
no notion of what a letter is. That was the one part of the original reading that
held up.

**Rejected:** a separate `symbolAlternatesFor` FFI method (a second copy of the
ordering rule, and a bindings change for no behavioural gain).
**Rejected:** fire on DOWN and delete-then-replace on variant selection (a
visible flicker, and it corrupts the undo/composing state the editor tracks).

---

## 8. D5 — disclose that dictation leaves the device (BR-43)

### The facts

`ime-service/input/VoiceInput.kt` uses `android.speech.SpeechRecognizer`. On a
stock device that is a Google service: audio leaves the device. BR-43 permits
dictation only if it "honor[s] the same privacy/on-device guarantees as typing —
no audio or transcript leaves the device without explicit consent." Grepping
`apps/android/onboarding/` for `voice|dictat|microphone|speech` returns nothing.
So the feature ships, the guarantee does not hold, and the user is not told.

### Decision: disclose at the point of use, refusably — and in onboarding

Two places, because they answer different questions:

1. **First use of the mic key** shows a notice naming what happens: audio is sent
   to the device's speech-recognition service (Google on most devices), it is not
   FeatherKey, and it is the one part of the keyboard that is not on-device.
   Buttons: *Use dictation* / *Not now*. Declining does not start the recognizer.
   The choice persists; *Not now* is re-offered on the next press, not
   suppressed forever.
2. **Onboarding privacy copy and the settings Privacy section** gain one honest
   line, so the disclosure is discoverable without pressing the key.

### Decision: the notice is an Activity, not an IME-attached dialog

An `InputMethodService` has no Activity window, so a `Dialog` needs its token
grafted on (`TYPE_APPLICATION_ATTACHED_DIALOG`) — a pattern that is version- and
OEM-sensitive, and this is a consent gate that must not fail open. A transparent
`DictationNoticeActivity` launched with `FLAG_ACTIVITY_NEW_TASK` reuses the
escape-hatch pattern `startVoiceInput` **already** ships for the missing-mic-
permission case, so it is a known-working flow on this codebase's devices.

Consequence, accepted deliberately: accepting the notice returns focus to the
field but does **not** start dictation — the user presses the mic key again.
No auto-resume-after-consent flag: a keyboard that starts listening on its own
after an Activity closes is a worse failure than one extra tap (KISS, and the
conservative default for a microphone).

Interception is at the **top** of `startVoiceInput()`, before the RECORD_AUDIO
check — the user is told where their audio goes before being asked to grant
access to it, not after.

### Storage, and how a coroutine-backed store is read from a touch handler

The choice lives in `ConsentStore` (DataStore), not `TypingBehaviorPrefs`: it is
a privacy consent decision, which is precisely what that store owns. New key
`dictation_disclosed`, default **false** — an existing 0.3.0 install has never
seen the notice, so it must see it on the next mic press.

`ConsentStore` exposes `Flow<Boolean>`, and `startVoiceInput()` is a synchronous
touch handler, so the value cannot be read where it is needed. The service
**already solves this** for `learningEnabled`: a `@Volatile internal var` on
`FeatherKeyImeService` mirrored from the flow with `.onEach { … }` in the
service's scope (`FeatherKeyImeService.kt:124` and `:144`). D5 follows that
pattern exactly rather than inventing a second one — no `runBlocking` on a touch
path.

Default-false plus asynchronous mirroring means the flag reads `false` for the
first moments of a session. That fails **safe**: the worst case is the notice
shown once more than strictly necessary, never dictation starting undisclosed.

### Decision: do not hide the key, do not remove the feature

Both were considered. Removing a working feature to satisfy a disclosure
requirement is over-correction; hiding it makes the product dishonest in the
other direction. BR-43's condition is *consent*, and a refusable first-use
dialog is consent.

**Rejected:** a settings-only toggle with no first-use interception — the user
who never opens settings is exactly the user the requirement protects.

---

## 9. D6 — the missing typing off-switches (BR-15)

### Decision: one new preference store, four switches, default all on

New `TypingBehaviorPrefs` in `platform-services`, SharedPreferences-backed,
sibling to `KeyboardAppearancePrefs`, read per field like it:

| Switch | Default | What it gates |
|---|---|---|
| Auto-correction | on | `CommitEngine`'s `chooseCorrection` call — skipped entirely when off, so no correction is applied *or* withheld |
| Predictive text | on | The suggestion strip's completions. Swipe results still show: a swipe has no other output |
| Auto-capitalisation | on | `FieldHandler`'s `autoCapitalize` shift-arm |
| "." shortcut | on | `CommitEngine`'s `doubleSpacePeriod` |

BR-15's letter asks for *aggressiveness* adjustment "including the ability to
reduce or disable". This design delivers the disable. A three-level
aggressiveness scale is deliberately **not** built: there is no second concrete
case for the middle setting yet (CLAUDE.md §4, KISS), and the core's autocorrect
gate already has a confidence floor that a future scale would tune rather than
replace. Recorded as deferred in the crate README, not built early.

### Decision: gate at the call site, not in the core

The core's `choose_correction` stays unconditional. A preference is a shell
concern; pushing it across the FFI would add a state-setter to a frozen binding
surface (ADR-21) to express something the caller can express by not calling.

**Rejected:** a "smart typing off" master switch (one switch that turns off four
unrelated things is the setting users cannot predict).

---

## 10. Port traits

**None of the six items introduces or changes a port trait**, and that is worth
stating rather than leaving to inference (CLAUDE.md §1.2 asks for the port traits
a design involves).

D1 and D2 are tooling and tests — no production code at all. D3 is a test source
set that consumes the existing generated bindings. D4 is data behind an already-
exported function (`alternates_for`). D5 and D6 are shell-local preferences read
at the call site; both deliberately gate *before* the FFI rather than pushing a
new setter across it (§8, §9).

The one place a port trait was considered and rejected: D6's off-switches could
have been modelled as a `TypingPolicy` port injected into `CommitEngine`. That is
an abstraction ahead of its second concrete case (CLAUDE.md §4, KISS) — there is
one implementation, reading four booleans, and a port would exist only to be
mocked in a test that a plain boolean makes unnecessary.

---

## 11. Invariants

1. **The coverage floor never moves down.** D2 may only raise it.
2. **`KOTLIN_GRANDFATHERED` stays empty.** D1 splits rather than grandfathers.
3. **No committed binaries.** D3's host library is built, never checked in.
4. **The FFI surface does not change.** D4 and D6 add no exported method and
   change no signature, so the committed UniFFI bindings stay valid (ADR-21) and
   `bindings_check.py` stays green without regeneration.
5. **Declining dictation starts no recognizer.** D5's refusal path must not
   construct `SpeechRecognizer` at all.
6. **A switched-off behaviour is not called.** D6 gates before the bridge call,
   so an off switch is observable as the absence of the call, not as a discarded
   result.

---

## 12. Order and independence

The user chose the batch order explicitly: engineering debt (D1–D4) first, then
the two shipping gaps (D5, D6). That is the order built. Recorded so it is not
mistaken for a technical judgement: **on requirement priority alone D5 would go
first** (§2 — it is the only live Must breach). Nothing in D1–D4 blocks it, so
the cost of the chosen order is calendar time on D5, not rework.

Within the batches, one hard technical constraint: **D1 first.** It changes the
gate every later task's Kotlin must pass, and landing it after D3/D4/D6 would
mean fixing their code twice.

```
D1 (gate + 7 splits)
 └─> D3 (host-JVM harness)      ─┐
 └─> D4 (symbol variants)        ├─> D5 (dictation disclosure)
 └─> D6 (typing off-switches)   ─┘
D2 (FFI coverage) — independent of all of the above (Rust only)
```

D2 touches no Kotlin and no file any other task touches; it can land at any
point. D5 and D6 both touch the settings Privacy section, so they are sequenced
rather than parallel.

---

## 13. BDD artifacts

CLAUDE.md §3 requires a `@BR`-tagged scenario per closed requirement, written
first. Three of the six items close a BR, so three get scenarios:

| Item | File | Tags |
|---|---|---|
| D4 | `core/features/keymap.feature` (extend) | `@BR-72`, `@BR-18` |
| D5 | `core/features/dictation-disclosure.feature` (new) | `@BR-21`, `@BR-22`, `@BR-43` |
| D6 | `core/features/typing-controls.feature` (new) | `@BR-15` |

D1, D2 and D3 close no BR — they are gate and tooling work — so they get no
scenario, and the traceability gate does not want one.

D5's and D6's behaviour lives in Kotlin, not in the Rust core. That is already
precedented: `core/features/ios_keyboard.feature` describes shell behaviour from
the same directory. `features/` is the repository's specification directory, not
the Rust crate's — `bdd_check.py` only requires that every scenario cite a real
BR. The executable form is the Kotlin unit tests, named in each file's header
comment exactly as `keymap.feature` names its Rust ones.

---

## 14. Verification

Every item exits on `bash core/tools/ci-local.sh` reporting ALL GATES PASSED,
plus its own specific evidence:

| Item | Specific evidence required |
|---|---|
| D1 | The gate rejects a deliberately-oversized Kotlin function (proof it is not vacuous); all seven splits verified by moved-line diff, not by reading |
| D2 | `cargo llvm-cov report --summary-only` per-file rows before and after; the floor set to the measured number |
| D3 | The new test **fails** when run against a deliberately-stale binding checksum; passes against a fresh build |
| D4 | Rust unit tests per base key; `keymap.feature` scenario tagged `@BR-72`; on-device long-press on `$`, `-`, `'` |
| D5 | The dialog is shown, *Not now* leaves the field untouched and starts no recognizer |
| D6 | Each switch off is observable as the absent bridge call |

D4, D5 and D6 are user-visible and end in a device-acceptance pass. D1, D2 and D3
are gate-verifiable and do not.

---

## Audit log

*(appended on every `/r-u-sure` run, per CLAUDE.md §1.1)*

### Pass 1 — 🚧 Incomplete

Audited against BUSINESS_REQUIREMENTS.md and CLAUDE.md §1.2 (what a design must
contain), §2 (consult CODEMAP first) and §4 (SOLID/DRY/KISS).

**Gaps found — seven, four of them load-bearing:**

1. **§7's Kotlin premise was factually wrong.** The design said the long-press
   gate widens to "any `Cell.Letter` on any page". Reading `CellLayout.kt`
   showed symbol keys are `Cell.Char`, not `Cell.Letter` (`Cell.Letter` is
   emitted only where decode keys exist — the alpha page), and that non-alpha
   cells **commit on ACTION_DOWN** via `fire(hit, …)`, so a long-press variant
   would arrive after the character was already inserted.
2. **§7's inventory listed keys that may not exist on the board**, and one row
   (`.` → "`… . `") was malformed.
3. **D5's priority was understated.** BR-43 is a Could, which invited reading
   the item as optional. Its text is conditional on dictation being offered — it
   is — and the obligation is independently carried by BR-21 and BR-22, both
   **Musts**.
4. **D5 had no answer for reading a `Flow`-backed store from a touch handler.**
   `ConsentStore` is DataStore/coroutines; `startVoiceInput()` is synchronous.
5. **D3 did not say who builds the host library or how the test locates it** —
   the exact under-specification that leaves a skip-capable gate permanently
   skipped.
6. **No port-traits section**, which CLAUDE.md §1.2 asks for explicitly.
7. **D1 named no tests for its own scanner**, though `core/tools/tests/` is a
   gate in `ci-local.sh` and already contains `test_fitness_kotlin.py`.

**Assumptions checked rather than trusted** (all four held, so the design stands
on them rather than on hope):

| Assumption | Verified by | Result |
|---|---|---|
| A host `cdylib` can be built | `crates/featherkey-core/Cargo.toml:13-14` | ✓ `crate-type = ["lib", "cdylib", "staticlib"]` |
| The generated bindings need no Android | grep for `android.` in `featherkey_core.kt` (4,459 lines) | ✓ only `com.sun.jna.*` and `java.*` |
| A Kotlin source enumerator exists to reuse | `check.py:93` | ✓ `kotlin_sources()` |
| The four target keys exist on the board | `CellLayout.kt:37-41` | ✓ `-`, `$`, `"` in `NUMBERS_R2`; `'` in `PUNCT_R3` |

**Changed in this pass:** §7 rewritten around `Cell.Char` and the DOWN-commit
problem, with the commit deferral as an explicit decision and `.`/`?`/`!` cut
from scope with the reason; §7's inventory reduced to four verified keys; §2
gained the MoSCoW note promoting D5; §8 gained the Activity-vs-dialog decision
and the `@Volatile`-mirror pattern; §6 gained the build/locate wiring; §5 gained
the 99.26% arithmetic prediction; new §10 (port traits) and §13 (BDD artifacts);
§4 gained the `kotlin_sources()` reuse and tooling-test requirement.

### Pass 2 — ✅ Complete and verified

Re-audited the same three axes after the Pass 1 edits.

- **CLAUDE.md §1.2 contents:** problem (§1) · BR IDs (§2) · modules *and whether
  they already exist* (§3, from four CODEMAP greps) · port traits (§10, "none,
  and why") · invariants (§11) · alternatives rejected with reasons (nine, one
  or more in every item section). All present.
- **§2 consult-before-create:** CODEMAP showed no currency/dash/quote/dictation
  capability anywhere, and `featherkey-keymap` already owning the identical
  question. D4 therefore extends that crate; no new crate is proposed by any of
  the six items.
- **§4 SOLID/DRY/KISS:** DRY — D4 reuses `alternates_for` rather than adding a
  `symbolAlternatesFor` twin; D1 reuses `kotlin_sources()` rather than
  re-globbing. SOLID — D6 gets its own prefs class because appearance and
  behaviour are two reasons to change. KISS — the BR-15 aggressiveness *scale*,
  a `TypingPolicy` port, and auto-resume-after-consent are each rejected with a
  stated reason and recorded as deferred rather than built early.
- **Evidence for the factual claims:** every number in the document is a
  measurement pasted from a command run in this session — the coverage table
  from `cargo llvm-cov report --summary-only`, the function-length table from a
  prototype scanner (flagged as such), the key inventory from `CellLayout.kt`.
  No figure is quoted from a report, per the rule already recorded in
  `ci-local.sh`.

**No verification was claimed that was not run.** No code exists yet, so there
are no tests to run at this gate; the design's own claims were checked against
the source, and the four that were load-bearing are tabulated above with file
and line. The next gate (plan) is where executable evidence begins.
