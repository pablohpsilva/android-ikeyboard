# Phase 0 — outcome, and what Phase 1 must know

**Date:** 2026-08-13
**Branch:** `ios-parity/integration` (based on `ios-parity-and-gesture-core`, not `master` — see §6)
**Plan executed:** `docs/superpowers/plans/2026-08-12-ios-parity-phase-0.md`
**Design:** `docs/superpowers/specs/2026-08-12-ios-parity-gap-decomposition-design.md`

Phase 0 partitioned the files thirteen parallel workstreams would have collided in, raised the
gates that keep the partition true, and wired five built-but-unreachable Rust crates into the
core — deleting the Kotlin implementations that duplicated three of them.

| | Start | End |
|---|---|---|
| Rust tests | 676 | 772 |
| Line coverage (FFI-inclusive) | 96.52% | 97.03% |
| Coverage floor | 98 (measuring a denominator that excluded the FFI surface) | 97 (honest, ratchet-only-upward) |
| `lib.rs` / `ffi.rs` | 469 / 384 lines | 306 / 73 |
| Kotlin god-files (P0-A3) | 1290 / 1124 / 641 | **430 / 325 / 217** |
| `KOTLIN_GRANDFATHERED` | 3 entries | **empty** |
| Unsigned types in generated Kotlin | 6 | 0 |
| Gates compiling `src/ffi/` | 1 (`bindings_check`) | all |

---

## 1. What shipped

`P0-A1` split `featherkey-core`'s composition root by capability, establishing the
`src/<area>.rs` + `src/ffi/<area>.rs` convention every later task followed. `P0-A2` raised the
gates. `P0-B`…`P0-F` wired `smart-typing`, `editing`, `emoji` (new crate), `keymap` (new crate)
and `diagnostics`, deleting `TypingRules`' pure logic, `EmojiData`, `EmojiRecents` and
`Accents.kt` behind parity tests built from those files' own test cases.

Every task passed an independent review. The final whole-branch review found two Criticals that
no per-task review could have found; both are fixed (§3).

---

## 2. Device-acceptance list — ✅ PASSED 2026-08-13

**Nothing in this list is covered by any automated test**, because they are Kotlin paths behind
an FFI no JVM test can reach (§5, item 3). The compiler and human reading are the only checks
they have had.

**Result: passed on a Samsung SM-A166B (`RZCY51D0T1K`), user verdict "apparently everything
works", corroborated by a 12 MB logcat capture of the session:**

| Signal | Count |
|---|---|
| Touch events delivered to the IME (pid 3700) | **182** |
| `FATAL EXCEPTION` / ANR / process death / IME restart | **0** |
| UniFFI checksum-mismatch or bridge failure | **0** |
| `IndexOutOfBounds` attributable to our pid (the Critical 2 crash) | **0** |
| `Displayed …SettingsActivity` (the split settings screen) | +238 ms |
| Bytes persisted by the IME process | 676 KB |

The same pid survived the whole session, so there was no crash-and-silently-recover.

**One open perf observation, not a defect:** two long main-thread frames, 927 ms and 784 ms,
1.2 s apart at 11:58:38.8 / 11:58:40.0 — at the *end* of a dense typing burst, not at cold
start (process up at 11:58:03, first touch 11:58:04). No further jank appeared across the
remaining ~84 touches, so it is a one-off pair rather than a per-interaction cost. Candidate
causes: a persistence flush, or an emoji-page open plus tab switch (`refreshEmojiState` pulls
the whole catalog across the FFI). The app logs nothing of its own, so the log cannot decide
between them. Worth instrumenting before W-series work lands in those paths.

**Two red herrings, recorded so they are not re-investigated:** the three `IndexOutOfBounds`
in the capture are Samsung's widget `AttributeParser` (pid 2300), and the
`AndroidRuntimeException: Activity could not be started …SettingsActivity` is Samsung's
speculative pre-launch (`doActiveLaunch`) against a force-stopped package — the real launch
succeeded 62 ms later.

**Install note:** the debug APK cannot be installed over the release build (signature
mismatch), and uninstalling would wipe the learned dictionary and emoji recents — destroying
the evidence item 5 exists to check. Build a **release** APK (`:app:assembleRelease`, signed
from `apps/android/keystore.properties`) and `adb install -r` it.

### The list that was exercised

Keep it: a future change to these paths should be re-checked against the same seven items.

1. **Typing basics** — auto-capitalisation, double-space-period, smart quotes still behave.
2. **Auto-caps in a `TYPE_TEXT_FLAG_CAP_WORDS` field.** This had a passing unit test before
   Phase 0 and has none now: the `declaredCapsMode` branch moved inline and is untestable
   off-device.
3. **Long-press accents, per language.** Confirm Portuguese ordering still front-loads `ã`/`õ`
   and that a straight-down slide commits the expected variant. Confirm an English-primary user
   with Portuguese enabled still gets Portuguese ordering.
4. **Emoji page** — categories render, recents update on tap, tab switching is stable. Then the
   specific regression the final review caught: sit on a **later category tab** and tap emoji
   repeatedly. Before the fix this could crash the IME.
5. **Emoji recents survive upgrade.** Install a build predating Phase 0, use several emoji,
   upgrade to this branch, confirm the recents list carried across. This is the one silent
   data-loss risk in the phase.
6. **The pre-bridge startup window.** Auto-caps, accents, smart quotes, double-space-period and
   the emoji catalog are now *all* simultaneously inert until `bridgeJob` resolves, where static
   Kotlin worked instantly. Individually sub-second and graceful; they now stack. Confirm the
   first keystrokes after opening the keyboard behave.
7. **The P0-A3 split (added 2026-08-13).** `FeatherKeyImeService`, `KeyboardView` and
   `SettingsActivity` were cut into 21 files with **no test covering a single moved line** — the
   move was verified by compiler, full gate, and a mechanical function-by-function diff, which
   catches a changed body but cannot catch a wiring mistake. Exercise, in one sitting: type a
   sentence (auto-caps, suggestion strip, double-space period), swipe a word then backspace it
   (whole-word atomic delete), switch letters → numbers → symbols → back, long-press an accent
   and slide to a variant, tap the globe and the mic, open the emoji page and switch tabs, then
   open settings and change a language. Every one of those paths crosses a seam that moved.

---

## 3. The two Criticals the final review caught, and why they were invisible earlier

Both are fixed in `f1e21fb`. They are recorded because the *pattern* matters more than the bugs.

**An unguarded bridge call on the touch hot path** (`FeatherKeyImeService.kt:204`). Task 5's
reviewer caught exactly this shape for emoji and we fixed it. Task 6 then landed the same shape
*after* that fix and reviewed clean, because a per-task review only sees its own diff. Eight new
bridge-dependent paths existed by the end of the phase; seven were wrapped, and the one that was
not sat on `ACTION_DOWN`. **Fixing an instance is not fixing a class.**

**Two individually-accepted deferrals compounded into a crash.** Task 5's crash-safety fix
substituted an *empty* emoji catalog on throw; `emojiTab` was never re-clamped and `emojiList()`
indexed unchecked. Tab 3 + a throwing bridge = `IndexOutOfBoundsException` in `onDraw` = IME
crash. **The degrade-don't-crash fix had relocated the crash rather than removing it.** Each half
passed its own review. Only a whole-branch pass could see the pair.

---

## 4. Privacy: two diagnostics recording sites were removed

`SensitiveFieldSuppressed` was being recorded on the BR-26 branches in `learn_word` **and
`observe_tap`**. The second fires **per keystroke**, so a 64-slot millisecond-resolution buffer
became a **keystroke-timing trace of password entry** — and `diagnostics_snapshot()` is exported
to both Kotlin and Swift, so shell code could read it. Inter-keystroke timing is a published
side channel for password length and content.

Content-free by BR-61's letter; against BR-26's intent that a sensitive field is where this
keyboard records nothing. Coarsening the timestamp would still leak keystroke count, hence
password length. Excluding it from the snapshot would leave it in memory behind a rule a future
FFI method could forget. It also flooded the 64-slot ring, evicting the operational events
(`Startup`, `StoreWriteFailed`, `StoreReadFailed`) diagnostics exists to surface.

**Both sites removed.** The enum variant remains (the crate defines it). If the diagnostic value
of "suppression happened at all" is wanted later, a per-session boolean carries it with none of
the timing.

---

## 5. Blocks on Phase 1 — do not branch the thirteen workstreams until these land

1. ~~**P0-A3 — partition the Kotlin seams.**~~ **DONE 2026-08-13** (see the plan's Audit log,
   Pass 9). `FeatherKeyImeService.kt` 1124 → **325** (`input/` × 8 + `Lexicons.kt`),
   `KeyboardView.kt` 1290 → **430** (`render/` × 6), `SettingsActivity.kt` 641 → **217**
   (`sections/` × 7 behind `SettingsRegistry`). `EditorDecoration` shipped with 6 tests, so W1
   and W8 have their seam. `KOTLIN_GRANDFATHERED` is now **empty** — entries deleted rather than
   lowered, since a file under the cap never consults the dict.

   **Device smoke test: ✅ PASSED 2026-08-13** — see §2 for the evidence. 182 touch events,
   zero crashes, zero bridge failures, zero `IndexOutOfBounds` from our process.
2. **Close the FFI coverage gap.** `ffi/decode.rs` and `ffi/layout.rs` were at 0%,
   `ffi/learn.rs` 9.91%, when the FFI surface was first measured. Ratchet toward 99 as it
   closes. Do not reach a number by excluding files.
3. **JVM tests cannot reach the native core.** `ffi-bridge` pulls `jna:5.15.0@aar` (Android
   dispatcher only), no `testImplementation`, no `java.library.path` wiring, no host dylib.
   Either build that infrastructure or formally adopt "Rust-side `ffi/tests.rs` + Swift +
   device acceptance" as the standard. **Note the asymmetry: Swift genuinely runs against the
   real core** (iOS links the xcframework statically), so the Swift smoke test is currently the
   *only* executable cross-language proof and must be treated as load-bearing, not a formality.
4. **Currency / dash / quote long-press variants** are a genuine unmet iOS-parity gap. The design
   doc §3 wrongly lists "currency" as already implemented — `Accents.kt` had letter accents only.
   Needs a real spec (symbol sets, order, whether language-ordered) and device acceptance.

---

## 5a. Two things found *after* the whole-branch review — read before merging

**The committed `Cargo.lock` was stale, and CI would have failed on the first push.** P0-F added
`featherkey-diagnostics` to `featherkey-core`'s manifest without committing the regenerated lock.
`ci.yml` runs `cargo test --workspace --all-targets --locked`, which fails on a stale lock;
`ci-local.sh` omitted `--locked`, so every local gate passed. Verified: with the old lock,
`cargo metadata --locked` exits 101. Fixed in `ddbd77c` (lock) and `8d21d12` (`--locked` added
locally so the two cannot diverge again). **This is the second time in this phase a stale lock
slipped through** — the first was `featherkey-gesture`, fixed in `ee3d006`. The pattern: adding a
crate dependency and not committing the lock. The gate now catches it.

**The coverage floor is tight but sound — and the figure it was set from was wrong.** The floor
was ratcheted to 97 on a reported 97.30%. Two independent measurements since (the full
`ci-local.sh` gate, and a direct `cargo llvm-cov` run on a quiet tree) both return **97.03%**,
so 97.30% was simply an erroneous reading, not run-to-run variance. Coverage here is
deterministic.

**Ruling: the floor stays at 97.** It leaves 0.03 points of headroom — roughly 25 uncovered lines
out of ~8,500 — which is thin by design rather than by accident. A Phase 1 task that adds a
hundred lines at 70% coverage will breach it, and that is the gate doing its job: it already
forced real tests twice in this phase (P0-C's delegating methods, which were at 0%, and
`ffi/editing.rs`). Task #15 will lift actual coverage well clear of 97, and the floor should be
ratcheted again then — **with a real margin measured from the new actual, not from a number
quoted in a report.**

Two rules that follow from how this went wrong: never set a threshold from a figure in a report
without measuring it yourself, and never re-lower a floor to make a failing build pass. Lowering
whenever it fails is how the original 98% came to be measured against a denominator that excluded
the entire FFI surface.

---

## 6. Facts that will otherwise be rediscovered the hard way

- **Branch base.** `ios-parity/integration` sits on `ios-parity-and-gesture-core`, not `master`,
  because the Swift test target the Definition of Done requires exists only there. A
  `master`-based branch has zero tracked files under `apps/ios/`.
- **`core/Cargo.toml`'s `members` list is implementation-ordered, not alphabetical.** Append.
- **`CODEMAP.md` conflicts on every merge** — regenerate, never hand-merge.
- **Never run two agents in one checkout.** Concurrent cargo invocations corrupt `llvm-cov`
  profile data and produce an implausible figure (we saw 54.62%) that reads like catastrophic
  regression. Phase 1's worktrees are immune; Phase 0's shared checkout was not.
- **Two gate loopholes.** There is no line-*length* gate and `MAX_FN_LINES` is Rust-only, so the
  Kotlin cap is a pure line count and can be met by lengthening lines — done legitimately twice
  in this phase, but P0-A3 will be under exactly that pressure. And the grandfather list never
  tightens on shrink.
- **`ffi.rs::correct()` has a frozen signature** (ADR-21). Do not rename or remove it.
- **`bindings_check.py` regenerates from a host build**, so a signature change needs no NDK.

---

## 7. Deferred minors, triaged at the final review

None blocks merge individually, and the only compounding pair became Critical 2 and is fixed.

- `lib.rs` is 306 lines against the plan's 200 target. Not the floor: the two `CORRECTION_*`
  constants belong in `rank.rs`, the three DTOs in a `types.rs`, and the five `#[cfg(test)]`
  accessors in `tests.rs` — ~90 lines. Cheap, if `lib.rs` ever nears the cap.
- `lexicon_clones`/`locale_packs` widened to `pub(crate)` — required by the split, crate-internal.
- `FfiError::InvalidOffset` funnels negative, out-of-range and surrogate-split into one variant.
  No *recoverable* distinction is lost. Revisit if W5 (trackpad) needs to distinguish "stale
  offset, re-fetch" from "programmer bug".
- `accentUpgrade`'s `matchCase` call is behaviour-preserving **only** because its own
  `if (!allLower && !titleCase) return null` guard filters all-caps words first. Now commented;
  moving that guard changes behaviour silently.
