# Swipe word standing — implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make correcting a swiped word stick, by ranking gesture candidates
through BR-77's existing word standing and recording a replacement against the
word it displaced.

**Design:** [`2026-08-16-swipe-word-standing-design.md`](../specs/2026-08-16-swipe-word-standing-design.md)

**Architecture:** No new crate. `featherkey-personalization` gains the
counters→`WordEvidence` join; `featherkey-gesture` gains the standing→discount
policy and takes a discount map instead of a learned-presence map; the core
exports that map and a swipe-replacement signal; the Kotlin shell stops owning
learned policy and stops echoing the committed word in the strip.

**Tech Stack:** Rust (core, `cargo test --workspace`), Kotlin (Android shell,
`./gradlew testDebugUnitTest lint`), UniFFI (checksum-changing — see Global
Constraints).

## Global Constraints

- **Errors are values.** `unwrap`/`expect`/`panic!` are denied lints in Rust
  library code. Test modules carry the existing allow-header.
- **The Rust core never imports Android/JNI types** — a fitness function fails
  the build if it does.
- **≤ 500 lines per file, ≤ 60 lines per function** — `core/tools/fitness/check.py`.
- **BDD before TDD before code.** A `@BR`-tagged scenario in
  `core/features/*.feature` first, then a failing unit test *seen to fail*, then
  the minimal implementation.
- **`CODEMAP.md` is generated.** Never hand-edit. Regenerate with
  `python3 core/tools/codemap.py`.
- **This is a checksum-changing FFI change.** Every ABI's `.so` must be rebuilt
  before any device test, or the bridge is dead on-device while every host gate
  stays green. Build with:
  `ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 bash apps/android/ffi-bridge/build-jni.sh`
- **Gradle in this sandbox** needs
  `--no-daemon -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false`.
- **Do not bump `versionCode`/`versionName`.** The user decides release timing.
- **Do not commit to `master`.** Work lands on `swipe-word-standing`.
- **Never commit** `.so` files, keystores, or `local.properties`.

## Definition of Done (IMPLEMENTATION_PLAN.md §3.2)

Tests green · coverage ≥ 98% line · `bash core/tools/ci-local.sh` exits 0 ·
public API matches the design · a `@BR`-tagged scenario per closed requirement ·
traceability rows updated · no panics on the hot path.

---

## Task 1: The evidence join moves to the store (pure refactor)

Design §4.1. No behaviour change — this exists so Task 3 does not copy the join.

**Files:**
- Modify: `core/crates/personalization/Cargo.toml` (add `featherkey-word-standing`)
- Modify: `core/crates/personalization/src/lib.rs`
- Modify: `core/crates/autocorrect/src/lib.rs` (delete private `evidence`, lines ~150-157)
- Test: `core/crates/personalization/src/lib.rs` (`mod tests`)

**Interfaces:**
- Produces: `Personalization::evidence(&self, word: &str) -> WordEvidence`
- Consumes: nothing new.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn evidence_joins_the_four_counters_the_policy_needs() {
    let mut p = Personalization::new();
    p.observe("cat");
    p.observe("cat");
    p.note_kept("cat");
    p.note_rejected("cat");
    p.whitelist("dog");
    assert_eq!(
        p.evidence("cat"),
        WordEvidence { typed: 2, kept: 1, rejected: 1, whitelisted: false }
    );
    assert_eq!(
        p.evidence("dog"),
        WordEvidence { typed: 0, kept: 0, rejected: 0, whitelisted: true }
    );
    // A word with no history at all is the zero value, not an error.
    assert_eq!(p.evidence("zzz"), WordEvidence::default());
}
```

- [ ] **Step 2: Run it and see it fail**

`cd core && cargo test -p featherkey-personalization evidence_joins`
Expected: FAIL — `no method named 'evidence'`.

- [ ] **Step 3: Implement**

```rust
/// The user's own evidence about `word`, as the standing policy needs it.
/// Lives here rather than at each call site so the join has one definition;
/// the *policy* over it stays in `featherkey-word-standing`.
#[must_use]
pub fn evidence(&self, word: &str) -> WordEvidence {
    WordEvidence {
        typed: self.frequency(word),
        kept: self.kept(word),
        rejected: self.rejected(word),
        whitelisted: self.is_whitelisted(word),
    }
}
```

- [ ] **Step 4: Delete the copy in `autocorrect`**

Remove `NoClobberCorrector::evidence`; its one call site becomes
`standing(&self.personalization.evidence(word))`.

- [ ] **Step 5: Run the full workspace — the real assertion of "no behaviour change"**

`cargo test --workspace`
Expected: PASS, with the **same** count as before this task. Record both numbers
in the commit message; a changed count means this was not a refactor.

- [ ] **Step 6: Commit**

```bash
git add -A && git commit -m "refactor(core): one definition of the counters->WordEvidence join"
```

---

## Task 2: Standing decides the gesture discount

Design §4.2. The policy, and the decoder's new input shape.

**Files:**
- Modify: `core/crates/gesture/Cargo.toml` (add `featherkey-word-standing`)
- Modify: `core/crates/gesture/src/lib.rs` (export `standing_discount`)
- Modify: `core/crates/gesture/src/score.rs` (`decode` signature + discount lookup)
- Test: `core/crates/gesture/src/score.rs` (`mod tests`)
- BDD: `core/features/gesture.feature`

**Interfaces:**
- Produces: `standing_discount(Standing) -> Option<f32>`; `decode(path, centers,
  index, rank_of, bias: &HashMap<String, f32>, limit) -> Vec<String>`
- Consumes: `featherkey_word_standing::Standing`.

- [ ] **Step 1: Write the BDD scenario first**

```gherkin
@BR-78
Scenario: A word the user has earned beats a commoner word of the same shape
  Given two words whose key paths trace the same polyline
  And the commoner one carries no user evidence
  And the rarer one has been defended by the user
  When the gesture is decoded
  Then the rarer, defended word ranks first

@BR-78
Scenario: A profile with no learned data decodes by bundled frequency alone
  Given no word carries any user evidence
  When a gesture is decoded
  Then the ranking is exactly the bundled-frequency ranking
```

- [ ] **Step 2: Write the failing unit tests**

The fixture both tie tests share — two words whose key paths trace the **same**
polyline, which is the reported bug reduced to two letters (`ba` = b→a, `be` =
b→e, with the finger going b→a and b→e respectively; use a doubled-letter pair
such as `bee`/`bet` if a truer analogue of `geet`/`gëtt` is wanted):

```rust
/// `(centers, index, path)` where "ba" is rank 0 and "be" rank 500, and the
/// gesture is the ideal path of "be" — so geometry favours neither decisively
/// and the discount decides.
fn tie_fixture() -> (HashMap<char, Point>, GestureIndex, Vec<Point>) {
    let centers = HashMap::from([
        ('b', Point { x: 0.0,   y: 0.0 }),
        ('a', Point { x: 100.0, y: 0.0 }),
        ('e', Point { x: 100.0, y: 0.0 }),   // co-located: an exact geometric tie
    ]);
    let index = GestureIndex::build(&["ba", "be"]);
    let path = (0..16)
        .map(|i| Point { x: i as f32 * 100.0 / 15.0, y: 0.0 })
        .collect();
    (centers, index, path)
}

fn rank(w: &str) -> u32 { if w == "ba" { 0 } else { 500 } }
```

```rust
#[test]
fn standing_orders_the_discount_mine_then_seen_then_unlearned() {
    // The ORDER is the contract; the constants are guesses (design §9.1).
    let mine = standing_discount(Standing::Mine).expect("Mine has an opinion");
    let seen = standing_discount(Standing::Seen).expect("Seen has an opinion");
    assert!(mine < seen, "an earned word must beat a merely-seen one");
    assert!(seen < freq_discount(0), "any evidence must beat the commonest unlearned word");
    assert_eq!(standing_discount(Standing::Unknown), None, "no opinion is absence");
}

#[test]
fn a_defended_word_wins_a_geometric_tie_against_a_commoner_one() {
    // The reported bug, reduced: identical polylines, frequency favours "ba".
    let (centers, idx, path) = tie_fixture();          // "ba" rank 0, "be" rank 500
    assert_eq!(decode(&path, &centers, &idx, rank, &HashMap::new(), 1), ["ba"]);
    let bias = HashMap::from([("be".to_string(), 0.45_f32)]);
    assert_eq!(decode(&path, &centers, &idx, rank, &bias, 1), ["be"]);
}

#[test]
fn an_empty_bias_map_reproduces_the_bundled_frequency_ranking() {
    let (centers, idx, path) = tie_fixture();
    assert_eq!(decode(&path, &centers, &idx, rank, &HashMap::new(), 2), ["ba", "be"]);
}
```

- [ ] **Step 3: Run them and see them fail**

`cargo test -p featherkey-gesture`
Expected: FAIL — `standing_discount` not found, and `decode` still takes `u32`.

- [ ] **Step 4: Implement**

```rust
/// Discounts for words the user has an opinion about. Guesses, like `EARN`:
/// the tests pin the ORDER, never these numbers (design §9.1).
const MINE_DISCOUNT: f32 = 0.45;
const SEEN_DISCOUNT: f32 = 0.62;

#[must_use]
pub fn standing_discount(standing: Standing) -> Option<f32> {
    match standing {
        Standing::Mine => Some(MINE_DISCOUNT),
        Standing::Seen => Some(SEEN_DISCOUNT),
        Standing::Unknown => None,
    }
}
```

and in `score.rs`, replacing the `learned.contains_key` branch:

```rust
let discount = bias
    .get(&entry.word)
    .copied()
    .unwrap_or_else(|| freq_discount(rank_of(&entry.word)));
```

- [ ] **Step 5: Run to green, then `cargo clippy --workspace --all-targets`**

- [ ] **Step 6: Commit**

---

## Task 3: The core exports the bias map

Design §4.2. Replaces `learned_frequencies` on the swipe path.

**Files:**
- Modify: `core/crates/featherkey-core/src/learn.rs` (add `swipe_bias`)
- Modify: `core/crates/featherkey-core/src/ffi/learn.rs` (FFI export + `FfiSwipeBias`)
- Modify: `core/crates/featherkey-core/src/gesture.rs` (internal decode call site, line ~54)
- Test: `core/crates/featherkey-core/src/ffi/tests/learn_tests.rs`

**Interfaces:**
- Produces: `swipe_bias() -> Vec<(String, f32)>`; FFI `swipeBias(): List<FfiSwipeBias>`
- **Keeps** `learned_frequencies()`. Do **not** delete it: `freq_of`
  (`learn_tests.rs:53`) is built on it and eight call sites assert the BR-22 and
  BR-26 gates through it. It reports raw counts; `swipe_bias` reports a derived
  policy verdict. Different questions, so not duplication.

- [ ] **Step 1: Failing tests**

```rust
#[test]
fn swipe_bias_carries_only_words_the_user_has_an_opinion_about() {
    let c = core();
    c.learn_word("the".into(), "zorblat".into(), ordinary());   // typed once -> Seen
    let bias: HashMap<String, f32> = c.swipe_bias().into_iter()
        .map(|b| (b.word, b.discount)).collect();
    assert!(bias.contains_key("zorblat"));
    assert!(!bias.contains_key("cat"), "an untouched lexicon word has no entry");
}

#[test]
fn a_rejected_but_never_typed_word_is_omitted_rather_than_boosted() {
    // standing() grades this Unknown; an entry would beat the frequency curve.
    let c = core();
    c.observe_delete_retype("neverTyped".into(), ordinary());
    assert!(c.swipe_bias().iter().all(|b| b.word != "neverTyped"));
}

#[test]
fn a_defended_word_outranks_a_merely_typed_one_in_the_bias_map() {
    let c = core();
    c.learn_word("".into(), "seen".into(), ordinary());
    c.observe_strip_pick("mi".into(), "mine".into(), ordinary());
    let bias: HashMap<String, f32> = c.swipe_bias().into_iter()
        .map(|b| (b.word, b.discount)).collect();
    assert!(bias["mine"] < bias["seen"]);
}
```

- [ ] **Step 2: Run and see fail.** `cargo test -p featherkey-core swipe_bias`

- [ ] **Step 3: Implement** — enumerate the union of `frequencies` keys, dispute
  counters and whitelist; keep only where `standing_discount` is `Some`.

- [ ] **Step 4: Migrate the internal swipe call site** in
  `featherkey-core/src/gesture.rs:54` from `learned_frequencies()` to
  `swipe_bias()`. Leave every other `learned_frequencies` caller alone.

- [ ] **Step 5: `cargo test --workspace` green; `python3 core/tools/bindings_check.py`
  to regenerate bindings.** Expect a checksum change — that is this task's
  signature and the reason the `.so` must be rebuilt before device testing.

- [ ] **Step 6: Commit**

---

## Task 4: A replacement records against what it displaced

Design §4.3. The half that makes one correction decisive.

**Files:**
- Modify: `core/crates/featherkey-core/src/learn.rs` (`observe_swipe_replaced`)
- Modify: `core/crates/featherkey-core/src/ffi/learn.rs`
- Test: `core/crates/featherkey-core/src/ffi/tests/learn_tests.rs`
- BDD: `core/features/personalization.feature`

**Interfaces:**
- Produces: `observe_swipe_replaced(rejected, picked, field)`

- [ ] **Step 1: BDD scenario**

```gherkin
@BR-78
Scenario: Replacing a swiped word counts against it and for its replacement
  Given the keyboard committed a word from a gesture
  When the user replaces it with an alternative
  Then the replaced word gains a rejection
  And the chosen word gains a defence
```

- [ ] **Step 2: Failing tests**

```rust
#[test]
fn a_swipe_replacement_demotes_the_displaced_word_and_promotes_the_pick() {
    let c = core();
    // Three wrong swipes, each corrected: the reported scenario exactly.
    for _ in 0..3 {
        c.learn_word("".into(), "gett".into(), ordinary());
        c.observe_swipe_replaced("gett".into(), "geet".into(), ordinary());
    }
    let bias: HashMap<String, f32> = c.swipe_bias().into_iter()
        .map(|b| (b.word, b.discount)).collect();
    assert!(bias["geet"] < bias["gett"],
        "the user's choice must outrank the keyboard's own guess");
}

#[test]
fn one_replacement_is_enough() {
    let c = core();
    c.learn_word("".into(), "gett".into(), ordinary());
    c.observe_swipe_replaced("gett".into(), "geet".into(), ordinary());
    let bias: HashMap<String, f32> = c.swipe_bias().into_iter()
        .map(|b| (b.word, b.discount)).collect();
    assert!(bias["geet"] < bias["gett"], "correcting once must be enough");
}

#[test]
fn a_sensitive_field_records_nothing() {
    // BR-26.
    let c = core();
    c.observe_swipe_replaced("gett".into(), "geet".into(), sensitive());
    assert!(c.swipe_bias().is_empty());
}

#[test]
fn the_keyboards_own_guess_never_becomes_the_users_word_while_it_is_replaced() {
    // I-2, stated directly rather than inferred from the ordering above.
    let c = core();
    for _ in 0..(EARN * 3) {
        c.learn_word("".into(), "gett".into(), ordinary());
        c.observe_swipe_replaced("gett".into(), "geet".into(), ordinary());
    }
    let bias: HashMap<String, f32> = c.swipe_bias().into_iter()
        .map(|b| (b.word, b.discount)).collect();
    assert!(bias["gett"] > bias["geet"],
        "no number of self-votes may promote it past the word the user chose");
}
```

These assert through `swipe_bias`'s ordering rather than through raw counters,
because `kept`/`rejected` have **no FFI read-back** and inventing one purely for
a test would widen the shipped surface. The exactly-once property (the design's
double-count guard) therefore belongs one layer down, where `Personalization` is
directly readable — add it to `featherkey-core`'s own `mod tests`, not the FFI
suite:

```rust
#[test]
fn a_swipe_replacement_promotes_exactly_once() {
    let mut core = test_core();
    core.observe_swipe_replaced("a", "b", &ordinary());
    assert_eq!(core.personalization().kept("b"), 1,
        "delegating to the pick handler must not also promote separately");
}
```

- [ ] **Step 2b: Consent (BR-22)**

The core gates on sensitivity; consent (BR-22) is enforced in the shell
(`LearningHandler.observeGate`). Add the shell-side assertion in Task 5 rather
than here, and note in the commit that BR-22 for this signal is a Kotlin-side
guarantee — the same split `TypingSignals` already documents.

- [ ] **Step 3: Run and see fail.**

- [ ] **Step 4: Implement** — sensitivity guard, `note_rejected(rejected)`, then
  delegate to the existing pick handling so `note_kept(picked)` has one
  implementation.

- [ ] **Step 5: `cargo test --workspace`; regenerate bindings. Commit.**

---

## Task 5: The Kotlin shell consumes the bias and signals the replacement

Design §4.2 (shell half), §4.3.

**Files:**
- Modify: `apps/android/ffi-bridge/src/main/kotlin/com/featherkey/ffi/FeatherKeyBridge.kt`
- Modify: `apps/android/ime-service/src/main/kotlin/com/featherkey/ime/GestureDecoder.kt`
- Modify: `apps/android/ime-service/src/main/kotlin/com/featherkey/ime/input/GestureHandler.kt`
- Modify: `apps/android/ime-service/src/main/kotlin/com/featherkey/ime/input/CommitEngine.kt`
- Test: `apps/android/ime-service/src/test/kotlin/com/featherkey/ime/GestureDecoderTest.kt`

- [ ] **Step 1: Failing decoder test**

```kotlin
@Test
fun `a biased word wins a geometric tie against a commoner one`() {
    val (centers, index, path) = tieFixture()   // "ba" rank 0, "be" rank 500
    assertEquals(listOf("ba"), GestureDecoder.decode(path, centers, index, ::rank, emptyMap(), 1))
    assertEquals(listOf("be"), GestureDecoder.decode(path, centers, index, ::rank, mapOf("be" to 0.45f), 1))
}

@Test
fun `an absent word still follows the bundled frequency curve`() {
    // The regression the design's Pass 1 caught: absence must mean "use the
    // curve", never "flat 1f", or every unlearned word ranks identically.
    val (centers, index, path) = tieFixture()
    assertEquals(
        listOf("ba", "be"),
        GestureDecoder.decode(path, centers, index, ::rank, emptyMap(), 2),
    )
}
```

- [ ] **Step 2: Run and see fail.**

```bash
cd apps/android && ./gradlew :ime-service:testDebugUnitTest --tests '*GestureDecoderTest*' \
  --no-daemon -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false
```

- [ ] **Step 3: Change `GestureDecoder.decode`'s parameter** to
  `bias: Map<String, Float>`, delete `LEARNED_BOOST` and the `containsKey`
  branch, and keep the frequency curve as the fallback:

```kotlin
score *= bias[e.word] ?: run {
    val r = rankOf(e.word)
    if (r >= Int.MAX_VALUE) 1f else FREQ_MIN + (1f - FREQ_MIN) * minOf(1f, r / FREQ_SPAN)
}
```

- [ ] **Step 4: Wire `GestureHandler`** — `bridge.swipeBias()` replaces
  `bridge.learnedFrequencies()`.

- [ ] **Step 5: Wire `CommitEngine.commitSuggestion`** with the branch from
  design §4.3, keeping the `correctionOnSuggestionPicked` call for its own
  bookkeeping and branching only the promotion. The swipe branch is guarded by
  `observeGate()` like every sibling — that is where BR-22 consent is enforced
  for this signal (the core enforces BR-26 only). Add the test that a
  replacement records **nothing** with learning consent off.

- [ ] **Step 6: `./gradlew testDebugUnitTest lint`. Verify the run count in the
  JUnit XML — "UP-TO-DATE" is not evidence a test ran.** Commit.

---

## Task 6: The strip offers alternatives, not an echo

Design §4.4. **Must land with Task 5's promotion branch**, or the `index > 0`
trap makes the pair a no-op.

**Files:**
- Modify: `apps/android/ime-service/src/main/kotlin/com/featherkey/ime/input/GestureHandler.kt`
- Test: `apps/android/ime-service/src/test/kotlin/…/GestureStripTest.kt`
- BDD: `core/features/gesture.feature`

- [ ] **Step 1: BDD scenario**

```gherkin
@BR-79
Scenario: After a gesture commits, every strip slot is an alternative
  Given a gesture has committed its best candidate
  Then the suggestion strip does not contain that candidate
  And picking the first suggestion still records it as the user's choice
```

- [ ] **Step 2: Failing tests** — assert the committed word is absent from the
  strip, **and** that picking index 0 promotes it. The second assertion is the
  one that fails if Task 5's branch was gated on `LowerRankedPick`.

- [ ] **Step 3: Implement** `ranked.drop(1).take(3)`.

- [ ] **Step 4: Run both tests to green.** Commit.

---

## Task 7 (droppable): The swipe path gets the sentence

Design §4.5. Independently droppable — Tasks 1–6 fix the reported bug. If the
bigram term needs tuning it becomes its own design rather than being rushed here.

- [ ] **Step 1:** BDD scenario tagged `@BR-41`, `@BR-10`.
- [ ] **Step 2:** Failing test: two same-path candidates, one strongly favoured
      by the preceding word's bigram, asserted to win.
- [ ] **Step 3:** Add `preceding` to `rank_candidates`; consult
      `self.context.next_counts(preceding)` with the same confidence gate the
      tap-path LM feature uses.
- [ ] **Step 4:** Green, then re-run the Task 2 tie tests to confirm no
      regression when `preceding` is empty.

---

## Final gate

- [ ] `bash core/tools/ci-local.sh` — expect `ALL GATES PASSED`, exit 0. Paste
      the output into the design's Audit log.
- [ ] `python3 core/tools/codemap.py` (generator), then confirm
      `codemap.py --check` is clean.
- [ ] Rebuild all three ABIs' `.so` — **mandatory**, the FFI checksum changed.
- [ ] Build and install the APK **from this branch**, then re-select the IME
      (`adb install -r` over the selected IME drops the selection).
- [ ] `bash apps/android/tools/verify-on-device.sh` — asserts `mCurImeId` is
      FeatherKey and that typing changes the field. Exit non-zero = not done.
- [ ] **Behavioural acceptance — the user's step, not a script's.** Swipe a word
      with a doubled letter whose twin is commoner (`geet` in "wéi geet et?"),
      correct it **once** from the strip, then swipe it again. Expected: the
      correction holds. Record what was swiped and what happened in the design's
      Audit log — not "it works".

## Rollback

Every task is one commit on `swipe-word-standing`. Tasks 1–4 are core-only and
revert cleanly. Tasks 5–6 must revert **together** with Task 4's shell wiring, or
the strip loses its echo while nothing records the promotion. Task 7 is a leaf
and reverts alone. Nothing touches persistence, so no migration can be stranded
by a revert.

---

## Audit log

*(appended per `/r-u-sure` run — CLAUDE.md §1.1)*

### Pass 1 — 🚧 Incomplete

Audited the plan against the design and CLAUDE.md §3. Four gaps, one of which
would have broken existing tests:

1. **Task 3 would have deleted a live test seam.** The design (and this plan)
   said to remove `learned_frequencies()`. It is the FFI read-back that
   `freq_of` (`learn_tests.rs:53`) is built on, and eight call sites assert the
   BR-22 and BR-26 gates through it. Deleting it removes the only
   FFI-observable proof that learning is gated — a strictly worse trade than
   keeping one extra export.
2. **Task 4 asserted through a helper that does not exist.** `kept_of` was
   invented; `kept`/`rejected` have no FFI read-back at all, and adding one
   purely for a test would widen the shipped surface.
3. **I-2 was not pinned by any test.** The ordering tests implied it; nothing
   stated it.
4. **BR-22 (consent) was unasserted.** The core gates BR-26 only — consent lives
   in the shell — and no task said so or tested it.
5. **`tie_fixture()` was a placeholder**, which `writing-plans` names as a plan
   failure.

Changed: Task 3 keeps `learned_frequencies` and migrates only the internal swipe
call site, with the reason recorded so a future reader does not "tidy" it away;
Task 4's exactly-once assertion moved to `featherkey-core`'s own test module
where `Personalization` is directly readable, and a named I-2 test added; a new
Step 2b routes BR-22 to Task 5 with a consent-off test; `tie_fixture()` and
`rank()` written out in full. Design §4.2 corrected in the same pass so the two
artifacts agree.

### Pass 2 — ✅ Complete and verified

Every design section maps to a task, and every invariant to a named test:

| Design | Task | Invariant | Pinned by |
|---|---|---|---|
| §4.1 evidence join | 1 | I-6 | unchanged workspace test count |
| §4.2 standing→discount | 2 | I-3 | `an_empty_bias_map_reproduces_the_bundled_frequency_ranking` |
| §4.2 bias export | 3 | — | `swipe_bias_carries_only_words_the_user_has_an_opinion_about` |
| §4.3 replacement signal | 4 | I-1, I-2, I-5 | `one_replacement_is_enough`, `the_keyboards_own_guess_never_becomes…`, `a_sensitive_field_records_nothing` |
| §4.2/§4.3 shell wiring | 5 | I-3, I-5 | `an absent word still follows the bundled frequency curve`, consent-off test |
| §4.4 strip | 6 | I-4 | strip-absence **and** index-0 promotion, asserted together |
| §4.5 context | 7 (droppable) | — | `@BR-41`/`@BR-10` scenario |

Verified this pass, by execution rather than reading:

```
OK   core/tools/bindings_check.py      OK   apps/android/tools/verify-on-device.sh
OK   core/tools/ci-local.sh            OK   apps/android/ffi-bridge/build-jni.sh
OK   core/tools/codemap.py             OK   core/tools/bdd_check.py
```

and the helpers the tests build on (`core()`, `ordinary()`, `sensitive()`,
`freq_of`) confirmed present at `learn_tests.rs:31-58`. `WordEvidence` derives
`Default`, so `p.evidence("zzz")` has a value to compare against.

Ordering holds: Task 1 is a prerequisite of Task 3 (the join), Task 4 of Task 5
(the FFI method), and Tasks 5+6 must land together — recorded in Rollback. No
task depends on a later one.

Not verified, and deliberately so: no test has been *run*, because no code
exists yet. Test evidence belongs to the build gate, and claiming it here would
be the failure the gate exists to catch.

### Pass 3 (build) — deviations from the plan, recorded as they happened

Three places where the code could not follow the plan as written. None changed
the design's intent; all three are recorded rather than absorbed silently.

1. **`swipe_bias` was written in Task 2, not Task 3.** Changing `decode`'s
   parameter to a discount map leaves the core's own call site
   (`featherkey-core/src/gesture.rs`) uncompilable, and the only honest way to
   fix it is the real bias computation. Writing a throwaway conversion would
   have been dead code with a live risk of being left behind. Task 3 became FFI
   exposure only.
2. **`Personalization::opinionated_words` was not in the plan.** `disputes` is
   private with no enumerator, so `swipe_bias` had no way to reach a word that
   carries a dispute but no frequency — exactly the `Unknown`-grade case Pass 2
   of the design flagged. One method, union of the three sources.
3. **The Kotlin decode tie test could not be written as planned.**
   `GestureDecoder.decode` takes `android.graphics.PointF`, which is not
   functional under plain JUnit — the existing test file says so explicitly.
   The discount lookup was extracted as `internal fun discountFor(...)`, which
   is pure and host-testable, and carries the behaviour that actually matters:
   absence falls through to the frequency curve. Three tests pin it.

**One planned assertion is not covered by any host test, and is not claimed to
be.** Task 6's "picking the first suggestion still promotes it" lives in
`CommitEngine.commitSuggestion`, an extension on `InputMethodService`, which
cannot be constructed off-device. The `index > 0` trap is therefore guarded by
the branch itself (which deliberately does not consult `LowerRankedPick` on the
swipe path) and by a comment stating why — **but it is verifiable only on
device**, and the acceptance step below is what verifies it. Treat it as
unverified until then.
