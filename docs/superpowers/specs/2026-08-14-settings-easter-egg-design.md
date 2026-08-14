# Design — a seven-tap easter egg on the Voice typing card

Date: 2026-08-14
Status: approved for planning
Requirement closed: **BR-75** (new)

---

## 1. The problem

The settings screen should carry one hidden, deliberately non-discoverable
reveal: tapping the **"Voice typing"** card in *Privacy & data* seven times
shows a dialog with a fixed message. It repeats — the 7th, 14th, 21st tap each
show it again.

The user's binding constraint on the design:

> "this easter egg MUST be in the core of this application"

So the *decision* — how many taps, what the message is, when it fires — belongs
in the shared Rust core, not in the Kotlin shell. The shell may only forward a
tap and render whatever the core hands back. This is the same rule
`SOFTWARE_ENGINEERING.md` §5.5 rule 2 already applies to typing logic; the
easter egg is not typing logic, but the user has asked for it to be held to the
same standard, and doing so is what makes it reusable by the iOS shell (BR-70)
for free.

## 2. The requirement

Added to `BUSINESS_REQUIREMENTS.md` §8.11:

| ID | Requirement | Priority | Traces to |
|---|---|---|---|
| BR-75 | The settings screen must carry a hidden reveal: seven taps on the "Voice typing" card show a fixed message dialog, repeating on every further seventh tap. The tap threshold and the message text must be owned by the shared core, so that the shell only forwards taps and renders the result. | C | OBJ-7 |

`OBJ-7` (tiny and modular, single-responsibility modules) is the honest trace:
the *value* of this requirement to the codebase is that it is a worked example
of a shell-triggered, core-owned decision with no platform types in it.

## 3. What already exists (CODEMAP query)

```
grep -in 'easter\|tap.*count\|TapCount' CODEMAP.md   → nothing
grep -in 'voice' CODEMAP.md                          → VoiceInput.kt (mic key), DictationGate (consent)
```

| Concern | CODEMAP says | Decision |
|---|---|---|
| A repeating tap-count latch | Nothing exists | New crate — §4 |
| The "Voice typing" card | `settings-ui/sections/PrivacySection.kt` → `DictationDisclosure()` | Extend that composable |
| A UniFFI object the shell can construct cheaply | Only `KeyboardCore`, opened with a db path, device key and language packs | New standalone object — §5 |
| Tap counting elsewhere | `featherkey-tap-sequence` counts *keystrokes*, `featherkey-touch-model` models tap *geometry* | Different responsibility. Neither is extended; no dependency on either. |

`featherkey-correction-events` is the closest structural precedent: a domain
crate with **no dependencies** that owns one small piece of stateful bookkeeping
over shell-reported events. This crate follows its shape.

## 4. The module — `featherkey-easter-egg`

**Its one job:** *Latch a repeating count of user taps and reveal a fixed
message on every seventh.* One sentence, no "and".

- Path: `core/crates/easter-egg/`, package `featherkey-easter-egg`
- Layer: `domain` (`[package.metadata.featherkey] layer = "domain"`)
- Dependencies: **none**. No `contracts`, no `kernel` — it needs no port and no
  shared value object.
- Wiring: added to `core/Cargo.toml` `members`, and added as a dependency of
  `featherkey-core` (the composition root is the only crate that names it).
  `CODEMAP.md` is then regenerated from the Cargo `description` + `layer`.

Public surface:

```rust
/// The message revealed on every seventh tap. Fixed, not localized (§7).
pub const MESSAGE: &str = "Jesus Christ is our Lord, our God, our Savior. \
Jesus is the way, and the truth and the life. No one comes to the Father \
except through Him. The Catholic Church is the Church of Jesus Christ. \
Repent today. Praise Our Lord, Jesus Christ. Hail Mary, Mother of God, \
pray for us sinners.";

/// Taps required for one reveal.
pub const TAPS_TO_REVEAL: u32 = 7;

pub struct TapLatch { /* private */ }

impl TapLatch {
    pub fn new() -> Self;
    /// Count one tap. `Some(MESSAGE)` on every seventh, `None` otherwise.
    pub fn tap(&mut self) -> Option<&'static str>;
    /// Taps counted since the last reveal — 0..TAPS_TO_REVEAL-1.
    pub fn pending(&self) -> u32;
}
```

`Default` is implemented alongside `new` (clippy's `new_without_default`).

### Invariants

1. **`tap()` returns `Some` on exactly the 7th, 14th, 21st … call and `None`
   otherwise.** Stated as a property test over the first few hundred taps.
2. **The latch resets on reveal**, so `pending()` is always `< TAPS_TO_REVEAL`.
   Consequence: the count never grows without bound and cannot overflow — the
   arithmetic on a `u32` that is provably `< 7` before every increment cannot
   wrap, so no `checked_add` is needed and no panic is reachable.
3. **No persistence, no clock.** The count is in-memory only, and taps are never
   required to be fast. Nothing is stored, so nothing needs the `SecureStore`
   port and nothing is subject to BR-22/BR-26 gating: no user content is
   involved at all.
4. **The message is a compile-time constant**, so the reveal cannot fail or
   allocate on the decision path.

## 5. The FFI seam — a standalone object, not a `KeyboardCore` method

`KeyboardCore` is opened with `open(db_path, device_key, languages)`: it needs
an encrypted redb store, a Keystore-provisioned key, and the full lexicon set.
The settings screen has none of those and has no reason to acquire them — it is
not a typing session. Hanging the easter egg off `KeyboardCore` would force
settings to open a database to count a tap.

So the core exports a **second, trivially-constructible UniFFI object**:

```rust
// core/crates/featherkey-core/src/ffi/easter_egg.rs
#[derive(uniffi::Object)]
pub struct EasterEgg { inner: Mutex<TapLatch> }

#[uniffi::export]
impl EasterEgg {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self>;
    /// The message on every seventh tap, else `None`.
    pub fn tap(&self) -> Option<String>;
}
```

- `Mutex` for the same reason `KeyboardCore` uses one: UniFFI objects are
  `Send + Sync`, the latch is not. Poisoning is recovered rather than
  propagated, matching `KeyboardCore::lock`.
- `Option<String>` crosses the boundary — `String`, not `&'static str`, because
  UniFFI owns what it marshals.
- **No unsigned integer may appear anywhere in `src/ffi/`** —
  `check_ffi_portable_types` greps that directory for `\b(u8|u16|u32|…)\b` and
  fails on a bare match. `TAPS_TO_REVEAL: u32` lives in the domain crate, which
  the check does not scan; `pending()` is deliberately *not* exported, so no
  count crosses the boundary at all and the FFI file names no unsigned type.

### The cost this incurs, stated up front

Adding an export changes the UniFFI **checksum**. That means:

1. `apps/android/ffi-bridge/src/main/kotlin/com/featherkey/ffi/generated/featherkey_core.kt`
   must be regenerated (`core/tools/bindings_check.py`), and
2. **every ABI `.so` must be rebuilt** (`apps/android/ffi-bridge/build-jni.sh`),
   because fresh bindings against a stale `.so` fail the checksum check at
   runtime and present as a totally dead keyboard.

This is a known, scripted path, and `ci-local.sh` step "UniFFI bindings
freshness" is the gate that catches it. It is called out here because it is the
one part of this small feature that can break something large.

## 6. The shell — as thin as it can be

`apps/android/settings-ui`:

- gains `implementation(project(":ffi-bridge"))` — the only new dependency.
- `DictationDisclosure()` in `PrivacySection.kt` gains `Modifier.clickable`,
  a `remember`ed `EasterEgg`, and an `AlertDialog` shown when `tap()` returns
  non-null.

No counting, no threshold and no message text in Kotlin. The shell holds
exactly two decisions, and both are platform concerns:

- **The card must not announce itself.** No ripple hint beyond the default, no
  content description change, no visible affordance. It is an easter egg.
- **The composable stays under the 60-line function cap** enforced by
  `core/tools/fitness/check.py` for Kotlin as well as Rust; the dialog is
  therefore its own private composable rather than an inline lambda body.
- **A native failure must never crash settings.** Constructing `EasterEgg` loads
  `libfeatherkey_core.so` through JNA; in the settings process that may be the
  first load. Both the construction and the `tap()` call are wrapped in
  `runCatching`, and a failure degrades to "the card is not clickable" — which
  is exactly today's behaviour. An easter egg may never be the reason the
  privacy screen dies.

Counter lifetime is the composable's `remember`, so it resets if the settings
screen is destroyed (including rotation). Accepted, and not worked around:
`rememberSaveable` cannot carry a native handle, and a partial count surviving
rotation has no value.

## 7. Alternatives rejected

| Alternative | Why not |
|---|---|
| Count taps in Kotlin, ask the core only for the message | Splits one decision across the FFI boundary and puts the threshold in the shell — precisely what the user's constraint forbids. Also unshareable with iOS. |
| A method on `KeyboardCore` | Forces the settings screen to open an encrypted store and load every lexicon in order to count to seven. §5. |
| A module inside `featherkey-core` rather than a crate | `featherkey-core` is the composition root; giving it a second reason to change violates the SRP rule in `ARCHITECTURE.md` §4. The crate has no dependencies, so it costs nothing to isolate. |
| Persist the count across sessions | No requirement asks for it, and it would drag a domain with no user content into the `SecureStore`/BR-22 consent surface for nothing. YAGNI. |
| A time window ("seven *rapid* taps") | Not requested. Adds a clock — and therefore non-determinism — to a crate that is otherwise a pure function of its call count. |
| Put the string in Android `strings.xml` | The message would then be shell-owned and invisible to iOS, breaking the constraint. It is not localized on purpose: it is a fixed quotation. |

## 8. Test plan

| Level | What | Where |
|---|---|---|
| BDD | 4 scenarios tagged `@BR-75` | `core/features/easter-egg.feature` |
| TDD unit | 6th tap silent; 7th reveals; count restarts; 14th reveals; message is exactly the specified text; `pending()` stays `< 7` | `core/crates/easter-egg/src/lib.rs` |
| TDD property | over 500 taps, `Some` iff `n % 7 == 0` | same, `proptest` |
| TDD FFI | the exported object reveals on the 7th and 14th `tap()`, and two instances count independently | `core/crates/featherkey-core/src/ffi/tests.rs` |
| Gate | `bash core/tools/ci-local.sh` — all 14 stages, incl. bindings freshness | — |
| Device | seven taps on the Voice typing card shows the dialog; an eighth does not; seven more do | manual, on the Pixel |

Coverage: the crate is small and fully exercised; the ≥98% line floor is met by
the unit tests without special handling.

## 9. Out of scope

- Any second easter egg, or making the trigger configurable.
- Localizing or theming the message.
- Persisting that the user has seen it.

---

## Audit log

### Pass 1 — 🚧 Incomplete

Gaps found auditing the draft against the user's request and the repo's gates:

1. §4 declared `MESSAGE` as a `"…"` placeholder — the message text *is* the
   requirement, so a placeholder made the design unimplementable without going
   back to the conversation.
2. §4 never said the crate must be added to `core/Cargo.toml` `members` or be
   depended on by `featherkey-core`. A crate that is in neither is invisible to
   the build and to `CODEMAP.md`.
3. §5 asserted `check_ffi_portable_types` "stays green" without stating the rule
   it must obey. Read the check: it greps `src/ffi/**.rs` for a bare unsigned
   type and fails on any match, so "no `u32` in the FFI file" is a hard
   constraint on the implementation, not an observation about it.
4. §6 did not mention the Kotlin 60-line function cap, which
   `DictationDisclosure` is at risk of crossing once a dialog is added to it.
5. §8 claimed "16 stages" for `ci-local.sh` from memory. Counted it:
   `grep -c '^step '` → **14**.

Changed: §4 now carries the verbatim message and a wiring bullet; §5 states the
unsigned-type rule and why `pending()` is not exported; §6 adds the function-cap
constraint; §8 says 14.

### Pass 2 — ✅ Complete and verified

Re-audited the corrected design against the request and the red-flag table.

- Every clause of the request maps to a section: 7 taps → §4 invariant 1;
  "voice typing box" → §3 (`DictationDisclosure` in `PrivacySection.kt`,
  located by grep, not assumed); dialog → §6; verbatim message → §4;
  "every time … 7 times" (repeating) → §4 invariant 2; "MUST be in the core" →
  §4 + §5, with §7 recording the three shell-side shortcuts rejected for
  violating it.
- Every existence claim in the design was checked against the repository rather
  than recalled: `settings-ui` does **not** currently depend on `:ffi-bridge`
  (read `build.gradle.kts`); `KeyboardCore::open` really does require db path +
  device key + language packs (read `ffi/lifecycle.rs`); the highest existing
  requirement really is BR-74 (`grep -o 'BR-[0-9]\+' | sort -n | tail`); the
  bindings-freshness gate really exists (`tools/bindings_check.py`, invoked at
  `ci-local.sh:82`).
- No placeholders remain (`grep -n 'TBD\|TODO\|…'` → the only `…` left is inside
  a prose quotation of a regex, not a specification).
- Layering: the crate depends on nothing and is named only by the composition
  root, so `check_dependency_dag` and `check_layered_dependencies` cannot be
  violated by construction.

Not yet verified, and deliberately deferred to the build gate rather than
claimed here: that the UniFFI export compiles, that the bindings regenerate, and
that seven taps show the dialog on a phone. Those are build-phase evidence.
