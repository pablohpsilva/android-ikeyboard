# iOS parity gap — curation and decomposition

**Date:** 2026-08-12
**Status:** approved 2026-08-12 — proceeding to the plan phase
**Type:** program-level decomposition (not a single-feature design)

This document curates a supplied inventory of iPhone-keyboard features against
what FeatherKey already has, and decomposes the remainder into independently
implementable workstreams. It is deliberately **not** an implementation design
for any one feature: each workstream named in §8 and §9 gets its own
`docs/superpowers/specs/` design and its own `docs/superpowers/plans/` plan,
each with its own `/r-u-sure` gate, per `CLAUDE.md` §1.

The governing constraint is reuse: every capability that is *logic* is built as
a Rust crate behind the UniFFI surface, so Android, iOS, and any future shell
consume one engine. Only genuinely platform-owned concerns — rendering, touch
dispatch, IME lifecycle, accessibility APIs, clipboard system access — live in a
shell.

### 0.1 What "callable from Kotlin, Dart, Java, Swift" actually costs

The requester named Dart and Java alongside Kotlin and Swift. That is not free
today, and the difference is a design constraint on every workstream below
rather than a footnote:

- **Kotlin and Swift** are first-class UniFFI 0.28 bindgen targets. Both ship.
- **Java** has no UniFFI target. It would consume the *Kotlin* bindings over JVM
  interop — which works, except where the generated API uses Kotlin's unsigned
  types. `kotlin.UInt`/`ULong`/`UByte` are inline value classes and are
  effectively uncallable from Java. The current bindings contain **6** such
  occurrences, because `ffi.rs` exposes `u32` (`rank(k: u32)`, `score: u32`).
- **Dart** has no official target either. It needs the third-party `uniffi-dart`
  bindgen, which trails upstream releases and supports a narrower type set.

**Therefore: every FFI signature added by the workstreams below must stay inside
a portable subset** — signed integers (`i32`/`i64`), `f32`/`f64`, `String`,
`bool`, records, enums without associated data where avoidable, and sequences
and maps of those. **No unsigned integers.** No callback interfaces unless a
workstream can justify one, since they are the least portable UniFFI construct.
P0-A2 defines this rule, documents it in `ARCHITECTURE.md`, and converts the
existing `u32` uses so the rule is true of the whole surface rather than only
of new code.

This does not commit the project to shipping Dart or Java shells. It keeps the
option open at near-zero cost, which is what was actually asked for.

---

## 1. Scope decisions taken

These were decided with the requester before this document was written. They
are recorded here because they are the reason large parts of the supplied list
do not appear as tasks.

| Decision | Choice |
|---|---|
| Non-Latin input frontier (CJK, kana, hangul, Indic, handwriting) | **Foundation only.** Build the composing-buffer / candidate-list contract and a transliteration engine. Ship no concrete non-Latin IME this cycle. |
| Ergonomics (one-handed / split / floating) | **In scope.** |
| Clipboard history | **In scope.** |
| Accessibility parity | **In scope.** |
| AI writing tools (proofread / rewrite / tone / summarise / Genmoji) | **Out.** Deferred — see §5. |
| Migration of existing Kotlin logic into Rust | **Full migration first**, as a consolidation phase, before any feature work starts. |
| Definition of done per task | Rust module + FFI surface + Android shell wiring + a Swift binding smoke test. No iOS UI work. |
| Transliteration proof rule set | **Latin → Greek** (script and layout already supported, so it adds no language, lexicon, or binary size). |
| Phase 1 release shape | All thirteen workstreams in parallel after Phase 0. |

### 1.1 Resolved at approval (2026-08-12)

The three questions left open by the audit passes, and their resolutions:

| Question | Resolution |
|---|---|
| Is P0-A too large? | **Yes — split into P0-A1 (seams) → P0-A2 (gates), sequentially.** Not in parallel: an earlier draft claimed they were disjoint, which was wrong (§11). The split buys reviewability and rollback granularity, not wall-clock. Total task count is now **20**. |
| Do W10–W12 belong in a cycle framed around Rust reuse? | **Yes, keep them.** They are shell-only because the capability genuinely is: `AudioManager`, TalkBack announcements and hardware key events have no logic worth sharing. They close BR-15, BR-52 and BR-55/56 — including the four missing off-switches, which is an unmet requirement today, not a nice-to-have. Excluding them would mean shipping a cycle that adds features while autocorrect still cannot be turned off. |
| Are Dart and Java real targets? | **Treated as real; the §0.1 portable subset stands.** The requester named them explicitly. The rule costs one fitness check and a single `u32` → `i32` conversion done once in P0-A2, versus an FFI surface that silently becomes Kotlin-only. If either target is later abandoned, drop the rule — it is cheap to remove and expensive to retrofit. |

---

## 2. Method

The supplied list was checked item by item against `CODEMAP.md`, the Rust
workspace, and the Kotlin shell. Every "already have" claim in §3 is backed by a
named symbol or file. Three items that a surface reading would have called
missing are in fact present, and are recorded as such:

- **Whole-word delete after a swipe** — `FeatherKeyImeService.kt:376`
  (`swipedWordIsSpaced`) plus the atomic-span tracking at lines 383, 546, 774,
  804. Present.
- **Caps Lock via double-tap Shift** — `ShiftKey.kt` → `ShiftMode.LOCKED`,
  consumed at `KeyboardView.kt:106` and `FeatherKeyImeService.kt:425`. Present.
- **Autocorrect alternatives** — `core/crates/featherkey-core/src/correct.rs:131`
  already returns an `alternatives` list across the FFI, with a dedicated test
  that they are distinct across languages (`correct.rs:257`). The *core* of
  BR-45 is done; only the tap-to-revert UI is missing, which makes W8 a
  shell-only task rather than a core one.

---

## 3. Already implemented — cut from the list

| Supplied item | Where it lives |
|---|---|
| Tap typing, upper/lowercase, Shift, Caps Lock | `KeyboardView.kt`, `ShiftKey.kt` |
| Numbers page, symbols page, page switching | `featherkey-layout-engine` (`Layout::numeric`, `Layout::symbols`) |
| Long-press alternate characters, accents, diacritics, currency | `Accents.kt`, `AccentSession.kt` |
| Language-specific layouts and key arrangements | `featherkey-layout-engine` (`qwerty`, `qwertz`, `azerty`, `cyrillic`, `greek`), BR-68 |
| QuickPath / swipe typing | `featherkey-gesture` (SHARK²-style), `GestureDecoder.kt` |
| Delete-after-swipe removes the whole word | `FeatherKeyImeService.kt:376` and atomic-span tracking |
| Automatic misspelling correction | `featherkey-autocorrect` (`NoClobberCorrector`) |
| Correction does not clobber intended words | BR-12, `no_clobber.rs` |
| Learning from repeated rejection of a suggestion | `featherkey-corrections` (`note_unwanted`), `featherkey-autocorrect-gate` |
| Alternative correction choices (data) | `correct.rs:131` `alternatives` |
| Next-word suggestions, completions, suggestion strip | `featherkey-prediction`, `featherkey-context`, `featherkey-neural-lm` |
| Predictions improve as the keyboard learns | `featherkey-personalization`, `featherkey-neural-ranker` |
| Context-aware behaviour (field type changes layout and prediction) | `TypingRules.FieldLayout`, `featherkey-sensitive-context` |
| Emoji keyboard with categories and frequently-used | `EmojiData.kt`, `EmojiRecents.kt` |
| Auto-capitalisation at sentence start | `TypingRules.AutoCaps` |
| Double-space inserts a period | `TypingRules.PunctuationRules` |
| Proper-noun capitalisation mid-sentence | `featherkey-propercase`, BR-69 — **exceeds** the iOS behaviour |
| Multiple installed languages, Globe key switching | `featherkey-locale-manager`, `LanguagePrefs.kt`, BR-16/17 |
| Typing in two languages without manual switching | `featherkey-language-momentum`, `featherkey-locale-manager`, BR-19b |
| User-selectable Latin layout independent of language | BR-68, `KeyboardLayoutPrefs.kt` |
| Keyboard haptics, user-configurable | `KeyboardAppearancePrefs.kt`, `KeyboardView.applyAppearance` |
| Key repeat on Delete | `KeyRepeat.kt` |
| Dictation entry point | mic key (`FunctionKey.MIC`) delegating to the platform recogniser |
| RTL / bidirectional readiness | `featherkey-layout-engine` `Direction`, ADR-16, BR-53 |
| Sensitive-context suppression of learning and prediction | `featherkey-sensitive-context`, BR-26 |

---

## 4. Built but unwired — to be rescued, not removed

Three crates are implemented and tested but do not appear in
`featherkey-core`'s dependency list, so nothing calls them. Verified by
searching every `Cargo.toml`, `.rs`, `.kt` and `.swift` in the repository
outside each crate's own directory: **zero consumers**.

> **No Rust crate is deleted by this plan.** All three are sound, tested code
> that was never connected, and each is an asset rather than a liability:
> `smart-typing` already contains the unreachable `smart_quote` / `curl_quote`
> functions that become the W3 smart-punctuation feature; `editing` is the
> foundation W5 builds cursor control on; `diagnostics` closes BR-60/61. P0-B,
> P0-C and P0-F wire them in. The only code deleted anywhere in this plan is the
> **Kotlin duplicates that shadow them** — `TypingRules.AutoCaps`,
> `TypingRules.PunctuationRules`, `EmojiData.kt`, `EmojiRecents.kt`,
> `Accents.kt` — and only after the Rust equivalent is proven wired and passing.

A further reason not to treat them as disposable: **all three are already fully
specified and traceable.** `core/features/smart-typing.feature` (`@BR-48`),
`editing.feature` (`@BR-49`) and `diagnostics.feature` (`@BR-60`) exist and pass
the traceability gate today. The requirement, the Gherkin scenario, the unit
tests and the implementation are all present and agreed — the *only* missing
link is the dependency edge into `featherkey-core`. That makes P0-B, P0-C and
P0-F the cheapest three tasks in this plan, and deleting the crates would mean
throwing away four artifacts to avoid writing one line of `Cargo.toml`.

| Crate | Serves | Consequence today |
|---|---|---|
| `featherkey-smart-typing` | BR-48 | `TypingRules.kt` re-implements auto-capitalisation and double-space-period in Kotlin. Two copies of one rule. `smart_quote` / `curl_quote` are unreachable, so smart punctuation ships nowhere. |
| `featherkey-editing` | BR-49 | Cursor movement and word selection exist as pure functions no shell can reach. |
| `featherkey-diagnostics` | BR-60, BR-61 | The opt-in content-free diagnostics ring buffer is never recorded into. |

This is the concrete justification for the consolidation phase. A second copy of
a rule is a defect per `CLAUDE.md` §2, and an unwired crate is how the first copy
became invisible.

---

## 5. Explicitly deferred — recorded, not dropped

| Item | Why deferred | Revisit when |
|---|---|---|
| Writing Tools: proofread, rewrite, tone, concise, summarise | Requires a genuine on-device language model. Directly opposes BR-4 and BR-40 (tiny install and runtime footprint). A rule-based grammar proofreader is the only version that fits today, and it is not what was asked for. | A quantised small LM fits the footprint budget, or the footprint requirement is renegotiated. |
| Genmoji, Image Playground | Generative image models. Same footprint objection, plus far outside a keyboard's responsibility. | Not planned. |
| Live Translation | Network or large model. Conflicts with BR-23/BR-59 (full function offline). | Not planned. |
| Chinese input (Pinyin, Zhuyin, Cangjie, Shuangpin, Stroke, Sucheng, Cantonese) | Per §1: foundation only. Candidate lexicons are large; each is its own project. | After W13 proves the composing/candidate contract. |
| Japanese input (kana, romaji), Korean (2-set, 10-key), Indic alphabetical layouts, Vietnamese Telex/VNI/VIQR, Arabic layouts | Same. Korean and Vietnamese are the cheapest next candidates — both are self-contained composition automata with no lexicon cost. | After W13. |
| Handwriting input (Chinese, Japanese) | Requires an on-device recogniser model. | Not planned. |
| Dictation engine | BR-43 requires that if dictation is offered it honours the on-device guarantee. The mic key currently delegates to the platform recogniser, which does not. Offering our own means shipping a speech model. | Separate project; until then the delegation must be disclosed in onboarding. |
| Voice Control, Switch Control, Eye Tracking, Head Tracking, Braille Screen Input, Full Keyboard Access | OS-level input systems, not keyboard-owned. The keyboard's obligation is to be *compatible*, which W11 covers. | — |
| Memoji / stickers in the emoji keyboard | Platform content, not keyboard logic. | — |
| Contextual information predictions: location-related, phone-number-related, "information rather than merely another word" | These are iOS data-detector integrations reading contacts, location and system state. Every one of them requires a permission FeatherKey does not request and would not survive BR-27 (minimum permissions) or BR-20/BR-23 without a very deliberate argument. | Only with an explicit product decision to request those permissions. |
| Full-sentence completion | The prediction stack completes a word and predicts the next; whole-sentence completion is a different model class and a different latency budget against BR-1. | After the neural LM roadmap is revisited. |

---

## 6. Requirements coverage

Existing BRs served by the work below: BR-42 (W1), BR-44 (W4), BR-45 (W8),
BR-48 (P0-B, W3), BR-49 (P0-C, W5), BR-50 (W6), BR-51 (W7), BR-52 (W10),
BR-54 (W13), BR-37/55/56 (W11, W12), BR-60/61 (P0-F), BR-38/39 (P0-A1, P0-A2).

**Two capabilities have no requirement.** They must be added to
`BUSINESS_REQUIREMENTS.md` §8.11 before the workstreams that close them start,
or those workstreams cannot produce a `@BR`-tagged scenario and will fail
`tools/bdd_check.py`:

- **BR-71 (proposed)** — The keyboard must support user-defined text
  replacement: a short shortcut that expands to a longer phrase on word
  boundary, editable by the user, and excluded from autocorrect. Priority S.
  Traces to OBJ-9. Closed by W2.
- **BR-72 (proposed)** — Key interactions must support slide-to-select: holding
  a key and sliding to one of its alternates inserts that alternate on release
  without a second tap, and sliding from Shift capitalises a single character.
  Priority C. Traces to P-10, OBJ-6. Closed by W9.

Adding these two rows is part of P0-A2, not of W2/W9, so that no Phase 1
workstream has to edit the BRD concurrently.

**Adding them early is safe.** `tools/bdd_check.py` enforces one direction only:
every scenario must carry a `@BR-<n>` tag, and every tag must name a BR that
exists in the BRD. It does **not** require every BR to have a scenario. So
BR-71 and BR-72 can sit in the BRD unserved from P0-A2 until W2 and W9 close
them, without failing the gate in between. This was checked because the reverse
rule would have made P0-A2 unable to pass its own gate.

### 6.1 Independent corroboration of the gap analysis

The `@BR` tags currently present across `core/features/` are: 5, 6, 7, 8, 10,
11, 12, 13, 16, 17, 18, 19, 23, 26, 29, 30, 31, 41, 46, 47, 48, 49, 53, 60, 62,
68, 69, 70.

Every requirement this plan targets is absent from that list — **15, 37, 42, 44,
45, 50, 51, 52, 54, 55, 56** — and nothing this plan targets is already tagged.
That is an independent check on §3 and §5: the curation was done by reading
code, and the traceability index agrees with it. BR-15 appearing in the unserved
set also corroborates the pass-2 finding that autocorrect cannot be switched
off, arrived at separately by searching the settings UI.

---

## 7. The parallelism contract

Thirteen concurrent worktrees only work if they do not touch the same files.
Today they would: `lib.rs` is 483 lines against the 500-line fitness cap,
`ffi.rs` is 384, `FeatherKeyImeService.kt` is 1124 and `KeyboardView.kt` is
1290. The Kotlin figures are unbounded because `tools/fitness/check.py:58`
globs `core/crates/**/*.rs` only — Kotlin is ungoverned.

### 7.1 File ownership rule

Each workstream owns, exclusively:

- its own crate directory under `core/crates/<name>/`;
- its own `core/crates/featherkey-core/src/<area>.rs` (domain wiring) and
  `core/crates/featherkey-core/src/ffi/<area>.rs` (FFI types and methods);
- its own Kotlin handler file under the module it belongs to;
- its own `core/features/<area>.feature` — except where one already exists
  (`smart-typing.feature`, `editing.feature`, `diagnostics.feature`), in which
  case the workstream appends scenarios to it. The pairs that share a feature
  file (P0-B/W3, P0-C/W5, P0-D/W4) are already sequenced by dependency, so they
  are never concurrent;
- its own Swift test file under `apps/ios/FeatherKeyKitTests/`.

### 7.2 Shared touch points, and how each is neutralised

| Shared file | Conflict | Mitigation |
|---|---|---|
| `core/Cargo.toml` (workspace members) | One added line per new crate | Append at the **end** — the list is in implementation order, not alphabetical ("crates are added to this workspace as they are implemented (TDD-first)", per the file's own header). Trivial merge; do not re-sort. |
| `core/crates/featherkey-core/Cargo.toml` | One added dependency line | Same. |
| `core/crates/featherkey-core/src/lib.rs` | One `mod` line and one facade delegation per workstream | P0-A1 reduces `lib.rs` to a facade that delegates; each workstream adds one line. |
| `core/crates/contracts/src/lib.rs` — `Namespace` | New persistence namespaces | **P0-A2 pre-allocates** `TextExpansion` and `EmojiRecents`. `Clipboard` already exists. No Phase 1 task edits `contracts` except W13, which is the only one adding port traits. |
| `CODEMAP.md` | Generated, changes on every crate — **conflicts on every merge after the first** | Never hand-edited and never hand-merged. Discard both sides, regenerate with `codemap.py`, commit that; `--check` is the gate that proves the result. |
| `BUSINESS_REQUIREMENTS.md` | Traceability rows | P0-A2 adds BR-71/BR-72 up front. Per-workstream traceability rows are appended at merge, not during. |
| `FeatherKeyImeService.kt`, `KeyboardView.kt` | Every shell task would edit both | **P0-A1 splits both** into delegated handlers; P0-A2 extends the fitness check to Kotlin so they stay split. |
| `SettingsActivity.kt` (641 lines, one file, one `SettingsScreen` composable) | **Eight of thirteen** workstreams add a settings surface: W1 inline toggle, W2 text-replacement CRUD, W3 smart-punctuation toggle, W6 clipboard controls, W7 ergonomic mode, W10 sound/lowercase/typing toggles, W11 contrast and key size, W12 key repeat and slow keys. All eight would edit the same composable. | **P0-A1 splits it** into one file per section under a `settings/sections/` package, with a registry list that `SettingsScreen` renders. Each workstream adds one section file and one registry line. |

### 7.3 The one dependency the ownership rule does not cover

W1 (inline prediction) and W8 (correction underline and revert) both need to own
the text decoration state of the editor: W1 renders a gray completion, W8 renders
a temporary underline, and neither can exist without `setComposingText` and span
management. Verified: `setComposingText` appears nowhere in `apps/android`
outside the generated bindings, so **neither the composing region nor spans are
used today** — both workstreams would introduce that machinery independently and
collide at runtime, not merely in the diff.

Two of the eight "independent" workstreams therefore are not. The fix:

- **P0-A1 additionally extracts a single `EditorDecoration` owner** in the shell —
  the sole caller of `setComposingText` and the sole holder of span state, with
  an explicit precedence rule between a pending inline prediction and a pending
  correction underline. It must also reconcile with the existing swipe
  atomic-span tracking (`swipedWordIsSpaced`), which is today's only span-like
  state.
- W1 and W8 then each register a decoration *source* against that owner and stay
  disjoint.

This is the only cross-cutting conflict the ownership rule failed to catch, and
it was found by auditing this document rather than by writing it. Each
workstream's own design must repeat the check: *what runtime state, as opposed
to what file, does this task claim?*

### 7.4 Merge protocol

Workstreams merge into a shared integration branch, not into `master`
individually. After each merge: regenerate `CODEMAP.md`, then
`bash core/tools/ci-local.sh` must exit 0 before the next merge lands.

---

### 7.5 Execution model — worktrees and workflows

One workstream, one git worktree, one branch `ios-parity/<id>-<slug>` (e.g.
`ios-parity/w4-emoji-search`), all branched from the integration branch after
Phase 0 lands. Isolation is required, not cosmetic: the tasks run
`cargo test --workspace` and Gradle builds concurrently, and a shared checkout
would have them fighting over `target/` and `build/`.

Each workstream is dispatched with the same brief, and is not complete until
every line is true with pasted evidence:

1. A design document in `docs/superpowers/specs/`, gated clean by `/r-u-sure`.
2. A plan in `docs/superpowers/plans/`, gated clean by `/r-u-sure`.
3. A `@BR`-tagged Gherkin scenario in `core/features/<area>.feature`, **written
   and seen to fail first**.
4. Failing unit tests written before the implementation, per `CLAUDE.md` §3.
5. Implementation, minimally, until green.
6. UniFFI bindings regenerated and the checksum verified — a stale binding is a
   silent dead bridge (`0a52182`).
7. Android shell wired and the behaviour exercised, not merely compiled.
8. One Swift test file added under `apps/ios/FeatherKeyKitTests/` proving the new
   FFI surface round-trips from Swift.
9. `bash core/tools/ci-local.sh` exits 0 — coverage ≥ 98% line, fitness 0,
   BDD traceability 0, `CODEMAP.md` fresh.
10. Build gate `/r-u-sure` clean, with the artifact's audit log appended.

Phase boundaries are barriers; within a phase there are none. P0-A1 and P0-A2
are each phases of one, in that order. Phase 0's remaining five and Phase 1's
thirteen each fan out and rejoin at the integration branch.

**Only the shell-only workstreams (W8–W12) need an Android emulator or device.**
The rest are host-verifiable, which is what makes thirteen concurrent agents
practical.

---

## 8. Phase 0 — consolidation

P0-A1 then P0-A2 each run **alone**, in that order. P0-B…P0-F run in parallel
once P0-A2 lands.

**Deletion discipline.** Where a task says "delete the Kotlin copy", the order is
strict and is part of its Definition of Done: (1) the Rust equivalent is wired
and reachable across the FFI; (2) a parity test asserts the Rust path produces
the same result as the Kotlin path did, using the Kotlin tests' own cases as the
oracle; (3) only then is the Kotlin file removed, in the same commit. Any
behaviour the Kotlin copy has that the Rust crate lacks is a gap to close in the
Rust crate first — never a reason to keep two copies, and never a silent loss.

### P0-A1 — Partition the seams (serialising; nothing else may start)

Behaviour-preserving refactor only. **No test may change**, which is what makes
it safe to do at this size.

- Split `FeatherKeyCore` into per-capability `impl` blocks in separate files;
  `lib.rs` becomes a facade under 200 lines. Split `ffi.rs` into `ffi/` by area.
- Split `FeatherKeyImeService.kt` and `KeyboardView.kt` into delegated handler
  classes, each under 500 lines.
- Split `SettingsActivity.kt` into one file per section plus a registry, so the
  eight workstreams that add settings do not share a file (§7.2).
- Extract an `EditorDecoration` owner: the sole caller of `setComposingText` and
  the sole holder of span state, with an explicit precedence rule between a
  pending inline prediction and a pending correction underline, reconciled with
  the existing swipe atomic-span tracking. Without this, W1 and W8 collide at
  runtime (§7.3). This is the one part of P0-A1 that is not pure movement — it
  introduces a seam that does not exist today, so it carries its own tests.

**Rollback:** revert the commit; the existing suite is the safety net.
**Serves:** BR-38, BR-39.

### P0-A2 — Raise the gates (after P0-A1; nothing else may start)

Sequential after P0-A1, not parallel with it: the Kotlin fitness check fails on
`KeyboardView.kt` until P0-A1's split lands, and the `u32` conversion edits the
`ffi.rs` that P0-A1 restructures.

- Extend `tools/fitness/check.py` to glob `apps/android/**/*.kt` (excluding
  `build/` and `generated/`) under the same 500-line / 60-line caps, so P0-A1's
  split is enforced rather than merely performed.
- **Add a Kotlin gate to `tools/ci-local.sh`.** It currently runs `cargo` and
  `python3` only — no Gradle step exists, so `:ime-service` and
  `:keyboard-view`'s 13 test files run in CI but not in the local gate, and the
  "coverage ≥ 98% line" bar is a Rust-only measure. Without this, the five
  shell-only workstreams (W8–W12) have no automated Definition of Done at all.
  Add `./gradlew test` for the affected modules and state a Kotlin coverage bar
  in `IMPLEMENTATION_PLAN.md` §3.2.
- **Define the portable FFI subset** (§0.1) in `ARCHITECTURE.md`, add a fitness
  check rejecting unsigned integers in `featherkey-core`'s FFI signatures, and
  convert the existing `u32` uses (`rank(k: u32)`, `FfiRanked::score`) to `i32`.
  Without this, "callable from Java and Dart" stays an aspiration and each of
  the remaining eighteen tasks re-decides it.
- Pre-allocate `Namespace::TextExpansion` and `Namespace::EmojiRecents`.
- Add BR-71 and BR-72 to `BUSINESS_REQUIREMENTS.md` §8.11. Safe to add ahead of
  their scenarios — see §6.
- Document the §7.1 ownership convention in `ARCHITECTURE.md`.
- Confirm the existing `apps/ios/FeatherKeyKitTests` target builds against the
  regenerated bindings, and document the one-file-per-workstream convention for
  adding a Swift smoke test.

**Rollback:** revert the commit. Because P0-A1 is a separate commit, a failure
here does not force reverting the refactor.

**Serves:** BR-38, BR-39. **Risk:** the `u32` → `i32` change alters generated
Kotlin signatures; bindings must be rebuilt and the checksum verified in the same
commit — a stale binding is a silent dead bridge (`0a52182`).

### P0-B — Wire `featherkey-smart-typing`, delete the Kotlin twin

Expose `auto_capitalize`, `double_space_period`, `smart_quote`, `curl_quote`
through the FFI. Delete `TypingRules.AutoCaps` and
`TypingRules.PunctuationRules`; move `CaseMatch` into the crate. The Kotlin
side keeps only the `InputType` inspection, which is genuinely platform data.
**Serves:** BR-48. **Depends on:** P0-A2.

### P0-C — Wire `featherkey-editing`

Expose `move_left`, `move_right`, `word_left`, `word_right`, `select_word`
through the FFI. No UI in this task — W5 consumes it. **Serves:** BR-49.

### P0-D — New `featherkey-emoji` crate (domain)

Migrate `EmojiData.kt` and `EmojiRecents.kt` into Rust: categories, ordered
catalog, recents/frequency model persisted under `Namespace::EmojiRecents`.
Delete the Kotlin copies; the view renders from the FFI list. Search, variants,
and word↔emoji are **not** in this task — they are W4.

**Data migration required.** `EmojiRecents.kt` stores a newline-joined capped
list in plain `SharedPreferences` (`featherkey_emoji` / `recents`). Moving it
into the encrypted store must carry the existing list across on first run, or
users silently lose their recents. `LegacyMigration.kt` is the precedent to
follow. This is an acceptance criterion, not an implementation detail.
**Serves:** BR-44.

### P0-E — New `featherkey-keymap` crate (domain)

Migrate `Accents.kt`: per-language long-press alternates, currency variants,
dash and quotation variants. Becomes the single source for both the long-press
popup and W9's slide-to-select. Delete the Kotlin copy.
**Serves:** BR-72 (data), BR-18.

### P0-F — Wire `featherkey-diagnostics`

Record the existing content-free diagnostic codes at the FFI seam and the crash
guard. Opt-in, default off. **Serves:** BR-60, BR-61.

---

## 9. Phase 1 — feature workstreams

All thirteen run in parallel once Phase 0 lands. Each produces its own design,
plan, Gherkin scenarios, and `/r-u-sure` gate. Definition of done for every one:
Rust module tested to the §3.2 bar, FFI surface exposed, Android shell wired and
device-verifiable, and one Swift test file proving the surface round-trips.

| # | Workstream | Crate (layer) | Android surface | BR |
|---|---|---|---|---|
| W1 | **Inline prediction.** Gray inline completion of the current word, accepted with Space, rejected by continuing to type. Policy: when to show, confidence floor, what suffix. Settings toggle. | `featherkey-inline` (domain, → contracts, prediction) | composing-region span rendering; Space intercept | BR-42 |
| W2 | **Text replacement.** User-defined shortcut → phrase, expanded on word boundary. CRUD in settings. Sensitive-field gated. Also covers the list item's second half — a user-managed set of **words that must never be auto-corrected**, which is distinct from shortcut expansion and maps onto the existing `Corrections::note_unwanted` store rather than onto the new crate. | `featherkey-text-expansion` (domain, → contracts); reuses `featherkey-corrections` | settings CRUD screen; boundary hook | BR-71, BR-13 |
| W3 | **Smart punctuation.** Curly quotation marks, apostrophes, dash conversion (`--` → em dash), user-disableable. | extends `featherkey-smart-typing` | settings toggle | BR-48 |
| W4 | **Emoji search, word↔emoji, skin tones.** Keyword index over the catalog; search field on the emoji page; word→emoji suggestion feeding the strip; tap-to-restore the original word; skin-tone and variant selection on long-press. | extends `featherkey-emoji` | emoji page search UI; variant popup | BR-44 |
| W5 | **Cursor control and editing.** Space-bar hold enters trackpad mode; a pure `delta → cursor steps` function in Rust so both shells behave identically. Selection toolbar: select / select-all / cut / copy / paste. | extends `featherkey-editing` | trackpad gesture; toolbar | BR-49 |
| W6 | **Clipboard history.** Bounded encrypted history with TTL expiry and pinning. Sensitive-field content is never captured; entries captured from a sensitive field are dropped. | `featherkey-clipboard` (domain, → contracts) | clipboard panel; `ClipboardManager` listener | BR-50 |
| W7 | **Ergonomic layouts.** One-handed left / centre / right, split, and floating as a pure geometry transform over the existing `Layout`; plus landscape height compaction. | `featherkey-ergonomics` (domain, → layout-engine, kernel) | mode switcher; drag handle | BR-51 |
| W8 | **Correction underline and revert.** Temporarily underline an applied correction; tap it to see the `alternatives` the core already returns; revert restores the original and feeds `observe_autocorrect_outcome`. | shell-only (core already returns alternatives) | underline span; alternatives popup | BR-45 |
| W9 | **Slide-to-select.** Hold a key and slide to an alternate to insert it on release; slide from Shift to capitalise one character. | shell-only, consuming `featherkey-keymap` | pointer-state machine in the key handler | BR-72 |
| W10 | **Feedback, display, and the missing off-switches.** Key-press sound (absent today — no `AudioManager` use anywhere in `apps/android`), haptic granularity, Show-Lowercase-Keys. **Plus the disable toggles the audit found missing entirely:** the only user switch that exists is `learningEnabled`, so auto-correction, predictive text, auto-capitalisation and the period shortcut currently cannot be turned off — four items the supplied list names explicitly, and BR-15 already requires the first ("including the ability to turn it off"). Also Globe long-press → system keyboard picker. | shell-only | settings sections; `KeyboardView` label rendering | BR-52, **BR-15** |
| W11 | **Accessibility, on-screen.** TalkBack typing feedback (letters, words, corrections, capitalisation, predictions), high-contrast theme, adjustable key size. Extends the 37-line `accessibility-adapter`. | shell-only | `:accessibility-adapter`, theme | BR-37, BR-55, BR-56 |
| W12 | **Accessibility, physical keyboard.** Key-repeat delay and rate, disable repeat, Slow Keys, Sticky Keys. Extends `PhysicalKeyboardLayout.kt`. | shell-only | hardware key handling; settings | BR-56 |
| W13 | **Script foundation.** New port traits for a composing buffer and a candidate list in `featherkey-contracts`; a candidate-bar FFI surface and Android candidate-bar view; a rule-based transliteration engine with **Latin → Greek** as the proof rule set. No new language, lexicon, or binary weight. | `featherkey-transliteration` (domain); ports added to `contracts` | candidate bar | BR-54 |

### 9.1 Dependency graph

```
P0-A1 ── P0-A2 ──┬── P0-B ── W3
                  ├── P0-C ── W5
                  ├── P0-D ── W4
                  ├── P0-E ── W9
                  ├── P0-F
                  └── (independent) W1, W2, W6, W7, W8,
                                    W10, W11, W12, W13
```

W1, W2, W6, W7, W8, W10, W11, W12 and W13 depend on P0-A2 only. W1 and W8
additionally depend on P0-A1 having extracted the `EditorDecoration` owner
(§7.3) — without it they are not independent.

---

## 10. Alternatives rejected

**Slice by business requirement.** Rejected: BR-48 spans `smart-typing` and the
Kotlin typing rules, BR-44 spans the emoji crate and the emoji page, BR-56 spans
two unrelated subsystems. Two tasks would edit one file.

**Slice by UI surface** (suggestion strip / emoji page / settings / key handler).
Rejected: the settings screen would become a single task blocking eight others,
and the key handler would collect W9, W5, and W10 at once.

**Slice by crate ownership** (chosen). One task, one crate, one FFI file, one
Kotlin handler. It is the only slicing where §7.1 holds without exception.

**Feature-first, migrate later.** Rejected by the requester in favour of full
migration first. The cost is a serialising phase; the benefit is that W3, W4,
W5 and W9 build on Rust modules rather than on Kotlin they would later have to
unpick, and that iOS never re-implements emoji, accents, or typing rules by hand.

**Skip the Swift smoke test.** Rejected by the requester. An FFI surface that
has only ever been consumed from Kotlin is a surface whose portability is
assumed rather than demonstrated — and `featherkey-smart-typing` is the standing
proof that assumed integration does not happen.

---

## 11. Risks

| Risk | Mitigation |
|---|---|
| P0-A1 is a large mechanical refactor of the three biggest Kotlin files, with no behavioural test coverage on the shell beyond 13 existing test files. | Behaviour-preserving split only, no logic changes, no test may change. P0-A2 follows immediately with the Kotlin fitness check, so the split is enforced structurally rather than remembered. |
| Stale UniFFI bindings silently kill the bridge (previously hit, `0a52182`). | Every task that changes the FFI surface rebuilds bindings and verifies the checksum; add it to the per-task DoD. |
| Thirteen concurrent worktrees produce a heavy merge day even with disjoint files. | Integration branch with `ci-local.sh` green between merges (§7.4), and `CODEMAP.md` regenerated per merge rather than at the end. |
| New crates grow the `.so` against BR-4 / BR-40. | The stripped-profile work (`64ddafa`) already exists. Measure APK size before and after Phase 1 and record it; W13's Greek-only rule set is chosen partly to keep this near zero. |
| Migrating Kotlin logic into Rust silently drops a behaviour the Kotlin copy had (e.g. `AutoCaps.precedingWordStartsSentence`, `GraphemeDeletion`, the `Accents` per-language ordering fixed post-Tier-1). | The §8 deletion discipline: the Kotlin tests become the parity oracle before the Kotlin source is removed. `:ime-service` and `:keyboard-view` already carry 13 test files to draw those cases from. |
| Converting `u32` → `i32` in `ffi.rs` changes the generated Kotlin signatures, and a stale binding is a silent dead bridge. | It lands in P0-A2, alone, before any workstream branches — the one point in the schedule where a surface-wide signature change is cheap. Bindings regenerated and checksum verified in the same commit. |
| Five of thirteen workstreams (W8–W12) are shell-only, and the local gate has no Kotlin step — so "ci-local.sh exits 0" would be a green light that tested none of their work. | P0-A2 adds a Gradle test step to `tools/ci-local.sh` and a stated Kotlin coverage bar. Until that lands, no shell-only workstream may start. |
| The original single P0-A had grown to seven deliverables and blocked everything. A task that large is itself a risk. | **Resolved: split into P0-A1 → P0-A2, sequentially.** An earlier draft of this row claimed the two halves could run *in parallel* because they touch disjoint files. That was wrong: P0-A2's Kotlin fitness check fails on `KeyboardView.kt` (1290 lines) until P0-A1's split lands, and P0-A2's `u32` → `i32` conversion edits the very `ffi.rs` that P0-A1 restructures. The split buys reviewability and rollback granularity — a failure in the gate work no longer forces reverting the whole refactor — not wall-clock. |
| W6 clipboard is the highest-risk surface in a keyboard. | Sensitive-field gating and encrypted-at-rest storage are non-negotiable acceptance criteria, not implementation details; `Namespace::Clipboard` and BR-62 already exist to hang them on. |

---

## 12. What this document does not do

It does not design any individual feature. Each of P0-A1…P0-F and W1…W13 needs
its own design document naming its port traits, invariants, error paths, and
rejected alternatives, gated per `CLAUDE.md` §1 before its plan is written.

---

## Audit log

### Pass 7 — 🚧 Incomplete (found while gating the Phase 0 plan, second time)

**Gap found — a blocking contradiction between the approved Definition of Done
and the branch the work was started on.** §1 records the requester's choice:
every task ships "Rust core + FFI + Android wiring + a Swift binding smoke
test". The Swift test target (`apps/ios/FeatherKeyKitTests`, 9 files, 27 Swift
sources) exists **only** on `ios-parity-and-gesture-core`. The
`ios-parity/integration` branch was cut from `master`, where
`git ls-files apps/ios` returns **0** — so the Definition of Done was
unsatisfiable for all nineteen remaining tasks, and every one of them would
have hit the wall independently.

The `apps/ios/` directory *appearing* in the working tree is what hid this: it
holds `build-sim/`, `build-device/` and an `.xcframework`, none of which are
tracked. The presence of the directory implied the presence of the target.

**Changed:** `ios-parity/integration` rebased onto `ios-parity-and-gesture-core`
(`master` + iOS parity + the 0.3.0 bump). The Phase 0 plan gains a "Branch base"
section stating why it is not `master`, the two consequences, and the
cherry-pick alternative if building on unmerged iOS work is unwanted.

**Second-order finding:** the rebase changed the test baseline. `fc60245` moves
the gesture decoder into the shared core, so `cargo test --workspace` is now
**676 passed, 0 failed**, not the 657 measured on the `master`-based branch. The
plan's six references were corrected — a stale baseline is worse than none,
because the implementer compares against it at every step.


### Pass 6 — 🚧 Incomplete (found while gating the Phase 0 plan)

Writing the implementation plan against this design exposed two claims in §7.2
that reading the design alone could not have caught, because both are about
files the design named but never opened.

**Gaps found:**
1. §7.2 said the `core/Cargo.toml` members list is appended to "alphabetically".
   It is not: the file's own header states that "crates are added to this
   workspace as they are implemented (TDD-first)", and the 31 entries are in
   implementation order. Following the design's instruction would have
   re-sorted a deliberately ordered list.
2. §7.2 treated `CODEMAP.md` as a minor merge concern. It is generated from the
   crate set, so it conflicts on **every** merge after the first — five times in
   Phase 0 alone. The design gave no resolution rule, and the correct one is
   counter-intuitive: discard both sides and regenerate, never merge.

**Changed:** both §7.2 rows corrected. The Phase 0 plan carries the full
conflict table with the resolution for each of the five shared files.

**Also noted for the implementer** (recorded in the plan, not here):
`core/Cargo.toml`'s header comment is stale — "the 17 crates below" when there
are 31, and `gesture` listed as unbuilt when it shipped.


### Pass 1 — 🚧 Incomplete

**Gaps found:**
1. The document claimed thirteen mutually independent Phase 1 workstreams, but
   W1 and W8 both require ownership of the editor's composing region and span
   state. Verified `setComposingText` appears nowhere in `apps/android` outside
   the generated bindings, so both would introduce that machinery independently
   and collide at runtime — a conflict the file-ownership rule cannot see.
2. The request was explicitly for tasks "implemented in parallel via workflows
   and worktrees", and the document specified file ownership and a merge
   protocol but no execution model: no worktree/branch convention, no
   per-workstream brief, no statement of which tasks need a device.
3. The per-task Definition of Done was prose scattered across §9, not a
   checklist an agent could be dispatched against.

**Changed:** added §7.3 (the cross-cutting `EditorDecoration` conflict) and
renumbered the merge protocol to §7.4; added §7A (execution model — worktree
convention, ten-point per-workstream brief, phase barriers, device
requirements); added the `EditorDecoration` extraction to P0-A's scope; amended
the §9.1 dependency graph so W1/W8 no longer claim false independence.

**Also changed this pass**, from the requester's mid-flight instruction: §4
rewritten to state that no Rust crate is deleted — `smart-typing`, `editing` and
`diagnostics` are wired in, not removed — with the zero-consumer search recorded
as evidence; a deletion-discipline rule added to §8 requiring a Rust/Kotlin
parity test before any Kotlin duplicate is removed; a corresponding risk row
added to §11; and a contradictory `diagnostics` row removed from the §5 deferred
table, where it sat while also being scheduled as P0-F.

**Evidence for the factual claims in §2–§4:** `featherkey-smart-typing`,
`featherkey-editing`, `featherkey-diagnostics` — zero consumers across every
`Cargo.toml`, `.rs`, `.kt`, `.swift` outside their own directories.
`swipedWordIsSpaced` at `FeatherKeyImeService.kt:376`. `alternatives` at
`correct.rs:131`. `ShiftMode.LOCKED` at `KeyboardView.kt:106`. `check.py:58`
globs `core/crates/**/*.rs` only. No `AudioManager`, `setSelection`,
`performContextMenuAction`, `oneHanded`, `Clipboard`, or `textReplacement` in
`apps/android`. `Namespace` has `Clipboard` but not `TextExpansion` or
`EmojiRecents`. `Layout::greek` exists. Highest existing requirement is BR-70.
`apps/ios/FeatherKeyKitTests` has 9 Swift test files. Commit `0a52182` is
"fix(ffi): regenerate UniFFI bindings to match the current core".

**Not verified:** nothing was built, tested, or run — this is a decomposition
document, and there is no code to exercise. Every downstream workstream carries
its own build gate.

### Pass 2 — 🚧 Incomplete

The three gaps from pass 1 were closed, then a second audit against the supplied
list — item by item rather than bucket by bucket — found four more.

**Gaps found:**
1. **`SettingsActivity.kt` was missing from the shared-touch-point table.** It is
   641 lines behind a single `SettingsScreen` composable, and eight of the
   thirteen workstreams must add a settings surface to it. The same defect as
   the `ImeService`/`KeyboardView` one, in a file the first pass never looked at.
2. **The local gate has no Kotlin step.** `tools/ci-local.sh` runs `cargo` and
   `python3` only. The Definition of Done said "ci-local.sh exits 0, coverage
   ≥ 98% line" — a Rust-only measure — which would have given the five
   shell-only workstreams (W8–W12) a green light having tested nothing.
3. **Four off-switches the supplied list names are absent and were never
   tasked.** `learningEnabled` is the only user-facing switch in the entire app;
   auto-correction, predictive text, auto-capitalisation and the period shortcut
   cannot be turned off. BR-15 already requires the first of these, so this was
   an unmet existing requirement, not a new one.
4. **P0-D would have silently destroyed user data.** `EmojiRecents.kt` stores its
   list in plain `SharedPreferences` (`featherkey_emoji` / `recents`); migrating
   the model into the encrypted store without carrying that list across loses
   every user's recents on upgrade.

Two smaller items also went unrecorded and are now in §5 or folded into W10:
contextual/location/phone-number predictions (they need permissions BR-27 would
refuse), full-sentence completion, and Globe long-press → system keyboard
picker. W2 now also covers the "words you don't want auto-corrected" list, which
is a different mechanism from shortcut expansion and belongs to
`Corrections::note_unwanted`.

**Changed:** §7.2 gains the `SettingsActivity.kt` row and its mitigation; P0-A
gains the settings split and the `ci-local.sh` Kotlin gate; P0-D gains the
emoji-recents data migration as an acceptance criterion; W2 gains the
never-autocorrect list and BR-13; W10 is reframed around the missing
off-switches and gains BR-15; §5 gains three deferral rows; §11 gains two risk
rows, one of which flags that P0-A is now arguably two tasks.

**Evidence for this pass:** `SettingsActivity.kt` — one `SettingsScreen`
composable at line 183, `learningEnabled` the only switch (line 521).
`ci-local.sh` — no `gradle`/`gradlew` line anywhere. `EmojiRecents.kt` —
`getSharedPreferences("featherkey_emoji")`, key `recents`, newline-joined,
capped at 30.

### Pass 3 — 🚧 Incomplete

The four gaps from pass 2 are closed. This pass audited the document's own
framing rather than its task list, and found that its opening premise was an
unverified claim.

**Gap found:** the document asserted that "any future shell (Flutter/Dart,
JNI/Java, Swift)" consumes one engine. The requester named exactly those
languages, so this was the load-bearing claim of the whole plan — and it was
false as stated. UniFFI 0.28 has first-class bindgens for Kotlin and Swift
only. Java has none and would consume the Kotlin bindings, which breaks on
Kotlin's unsigned inline value classes; Dart has none and needs a third-party
bindgen with a narrower type set. The current surface already trips this:
`ffi.rs` exposes `u32` at `rank(k: u32)` and `FfiRanked::score`, and the
generated Kotlin contains 6 `kotlin.U*` occurrences that Java cannot call.

Searching the repository for "Dart" returns exactly one hit — this document.
The claim was introduced by me and supported by nothing.

**Changed:** added §0.1 stating precisely what each target costs and imposing a
portable FFI subset (signed integers, `f32`/`f64`, `String`, `bool`, records,
enums, sequences and maps; no unsigned integers; callback interfaces only with
justification) binding on all nineteen tasks; added the subset definition, a
fitness check enforcing it, and the `u32` → `i32` conversion to P0-A; added a
risk row covering the signature change; renumbered the misnumbered §7A to §7.5.

**Evidence:** `featherkey-core/Cargo.toml:20` → `uniffi = { version = "0.28" }`.
`ffi.rs:120` `score: i as u32`, `ffi.rs:325` `rank(&self, …, k: u32)`.
`featherkey_core.kt` → 6 matches for `kotlin.U(Byte|Short|Int|Long)`.
Repository-wide search for `Dart`/`Flutter` → one hit, in this file.

### Pass 4 — 🚧 Incomplete

This pass audited the document's internal consistency after fifteen edits, and
its interaction with the BDD traceability gate.

**Gaps found:**
1. **Two stale cross-references.** The preamble pointed at "§7 and §8" for the
   workstreams, which live in §8 and §9; and the merge-protocol risk row still
   pointed at §7.3, which pass 1 had renumbered to §7.4 when the
   `EditorDecoration` section took that number.
2. **Feature-file ownership was overstated.** §7.1 gave each workstream "its own
   `core/features/<area>.feature`", but `smart-typing.feature`,
   `editing.feature` and `diagnostics.feature` already exist, so P0-B, P0-C and
   P0-F append rather than create — as do W3, W4 and W5 over their P0
   counterparts.
3. **A sequencing hazard was assumed rather than checked.** P0-A adds BR-71 and
   BR-72 to the BRD while the scenarios closing them do not land until W2 and
   W9. Had `bdd_check.py` required a scenario per BR, P0-A would have been
   unable to pass its own gate and the whole schedule would have deadlocked at
   task one.

**Checked and found sound:** `bdd_check.py` enforces scenario→BR only, never
BR→scenario, so the hazard in (3) does not exist. Recorded in §6 so the next
reader does not have to re-derive it.

**Changed:** fixed both cross-references; qualified the feature-file ownership
rule in §7.1; added the `bdd_check` direction note and a new §6.1 recording the
`@BR` tag inventory as independent corroboration of the curation; added to §4
that all three unwired crates already carry passing feature files and BR tags,
which strengthens the case for wiring rather than deleting them.

**Evidence:** `bdd_check.py` docstring and `main()` — tags validated against
`known_brs()`, no reverse check. `core/features/` contains 26 feature files;
`@BR` tags present are 5, 6, 7, 8, 10, 11, 12, 13, 16, 17, 18, 19, 23, 26, 29,
30, 31, 41, 46, 47, 48, 49, 53, 60, 62, 68, 69, 70 — disjoint from every
requirement this plan targets.

### Pass 5 — ✅ Complete and verified (as a design artifact)

The gaps from pass 4 are closed, and the three questions the earlier passes
handed to the requester were resolved at approval and recorded in §1.1.

One of the three resolutions **contradicts my own earlier recommendation**, and
the contradiction is the finding: pass 2 proposed splitting P0-A into two
*parallel* tasks "since they touch disjoint files". They do not. P0-A2's Kotlin
fitness check fails on `KeyboardView.kt` (1290 lines) until P0-A1's split lands,
and P0-A2's `u32` → `i32` conversion edits the same `ffi.rs` P0-A1 restructures.
The split is real but strictly sequential. §11's row and §1.1 both now say so.

**Changed:** P0-A became P0-A1 (seams: three file splits + `EditorDecoration`)
and P0-A2 (gates: Kotlin fitness, `ci-local.sh` Gradle step, portable FFI subset
+ `u32` conversion, namespaces, BR rows, conventions); 22 cross-references
updated across §0.1, §6, §7.1–7.5, §8, §9.1, §11 and §12; §1.1 added recording
all three resolutions; status header changed to approved. Audit-log entries were
left as originally written — they record what was true at each pass, and
rewriting them would destroy the trail.

**Verification:** `python3 tools/bdd_check.py` → *"26 feature files traceable —
all scenarios @BR-tagged, all tags reference real requirements"*, exit 0.
`python3 tools/codemap.py --check` → exit 0. `git status --porcelain` → only
this untracked spec; **no source file touched across all five passes**, which is
the correct state for a design phase.

**Not verified, and cannot be at this stage:** that P0-A1's refactor is
achievable without behaviour change, and that each workstream's file ownership
survives contact with its implementation. Both are claims only the tasks
themselves can settle, and each carries its own gate. No code exists yet, so there is nothing to build
or run; every downstream workstream carries its own build gate. Three open
questions are handed to the requester rather than decided unilaterally: whether
P0-A should split into P0-A1/P0-A2, whether the shell-only workstreams W10–W12
belong in a cycle framed around Rust reuse, and whether Dart and Java are real
targets or merely aspirational — §0.1 keeps the option open cheaply, but if
neither will ever ship, the unsigned-integer ban is unnecessary ceremony. Not
committed — `CLAUDE.md` §8 says commit only when asked.
