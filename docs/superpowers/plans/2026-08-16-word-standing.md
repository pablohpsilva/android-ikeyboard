# Word Standing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A word must earn the right to veto an autocorrect, and can lose it — so typing a typo once no longer makes it permanently uncorrectable (BR-77).

**Architecture:** A new leaf policy crate (`featherkey-word-standing`) decides standing from four numbers. `featherkey-personalization` stores two new counters in their own sparse blob and gains plain accessors — it gains no dependency. `featherkey-autocorrect` joins the two. The composition root feeds the counters from correction signals that already exist and are already consent-gated.

**Tech Stack:** Rust 2021 workspace under `core/`. No new external dependencies. **No FFI change** — no bindings regeneration, no `.so` rebuild.

**Design:** `docs/superpowers/specs/2026-08-16-word-standing-design.md` — read §4.2.1, §8 and §8.2 before starting.

## Global Constraints

- **Tests first, always.** BDD scenario → failing unit test → *see it fail* → minimal implementation. A test that has never failed has not been shown to test anything (CLAUDE.md §3).
- **Errors are values.** `unwrap`/`expect`/`panic!` are denied lints in library code. Every path returns data or a `Result`.
- **No file over 500 lines, no function over 60** — `python3 tools/fitness/check.py` enforces it.
- **Do not touch `Personalization::frequencies`, `frequencies()`, `is_known`, or `learned_frequencies`.** They feed `gesture.rs:54`, `learn.rs:176` and the FFI-exported surface. Changing their shape would force a bindings regen and three ABI `.so` rebuilds. See design §4.2.1.
- **Do not put dispute data anywhere that grows with vocabulary** (design §8.2).
- **Every write must stay behind the existing consent/sensitivity gate** — BR-22/BR-26. Do not add a new gate; do not move a call outside the existing one.
- `EARN = 3` is a **guess, not a measurement**. Pin behaviour in tests, never the constant.
- Run `bash core/tools/ci-local.sh` before declaring any increment done.
- Commit messages: no AI attribution, no "generated with" trailer.

**Ordering is deliberate and must not be rearranged.** Tasks 1, 2 and 3 are pure additions that change no behaviour; Task 4 flips the veto and is last. At the end of every task the tree is shippable — there is never a state where protection is narrowed but nothing can earn it back.

---

### Task 1: The policy crate

A leaf crate with one job: decide what standing a word has earned. Pure functions, no I/O, no dependencies. Nothing else in the workspace changes.

**Files:**
- Create: `core/crates/word-standing/Cargo.toml`
- Create: `core/crates/word-standing/src/lib.rs`
- Create: `core/crates/word-standing/README.md`
- Create: `core/features/word-standing.feature`
- Modify: `core/Cargo.toml` (workspace `members`)
- Modify: `BUSINESS_REQUIREMENTS.md` — **already done**, BR-77 is present; verify, do not re-add

**Interfaces:**
- Consumes: nothing
- Produces: `WordEvidence { typed: u32, kept: u32, rejected: u32, whitelisted: bool }`, `Standing { Unknown, Seen, Mine }`, `fn standing(&WordEvidence) -> Standing`, `const EARN: u32`

- [ ] **Step 1: Write the BDD scenarios**

`core/features/word-standing.feature`:

```gherkin
# BDD specification — a word must EARN the right to veto an autocorrect.
#
# Gherkin scenarios are tagged to the Business Requirement they verify (ARCH §8).
# The executable form lives in crates/word-standing/src/lib.rs and
# crates/autocorrect/src/lib.rs.
#
# The defect these close: `is_known` used `contains_key` on a map that already
# counted occurrences, so typing a word ONCE made it permanently uncorrectable.

Feature: Word standing

  @BR-77
  Scenario: A word typed once has not earned protection
    Given the user has typed "teh" once
    And has never defended it
    Then "teh" does not veto a correction

  @BR-77
  Scenario: Reverting an autocorrect earns protection immediately
    Given the autocorrect changed "kubernetes" to something else
    And the user reverted it
    Then "kubernetes" vetoes every future correction

  @BR-77
  Scenario: A habitual typo the user keeps fixing never graduates
    Given the user has typed "recieve" five times
    And has deleted and retyped it five times
    Then "recieve" does not veto a correction

  @BR-77
  Scenario: A word typed often and never rejected graduates
    Given the user has typed "featherkey" three times
    And has never deleted and retyped it
    Then "featherkey" vetoes a correction

  @BR-12
  Scenario: An explicitly added dictionary word is always protected
    Given the user added "Pablo" to the dictionary
    And has never typed it
    Then "Pablo" vetoes every correction
```

- [ ] **Step 2: Run the BDD gate to see it fail**

Run: `cd core && python3 tools/bdd_check.py`
Expected: PASS. BR-77 and BR-12 both already exist in the BRD, so this gate is green — it checks tag→requirement traceability, not implementation. If it reports `tag @BR-77 is not a requirement`, stop: the BRD edit was lost and must be restored before continuing.

- [ ] **Step 3: Write the failing unit tests**

In `core/crates/word-standing/src/lib.rs`, below the (not yet written) implementation:

```rust
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::{standing, Standing, WordEvidence, EARN};

    /// A word the user has typed `n` times and done nothing else with.
    fn typed(n: u32) -> WordEvidence {
        WordEvidence { typed: n, kept: 0, rejected: 0, whitelisted: false }
    }

    #[test]
    fn a_word_never_seen_is_unknown() {
        assert_eq!(standing(&typed(0)), Standing::Unknown);
    }

    /// THE defect. Before BR-77 this returned "known" and vetoed forever.
    #[test]
    fn a_word_typed_once_is_seen_but_not_mine() {
        assert_eq!(standing(&typed(1)), Standing::Seen);
    }

    #[test]
    fn repeated_use_earns_it() {
        assert_eq!(standing(&typed(EARN - 1)), Standing::Seen);
        assert_eq!(standing(&typed(EARN)), Standing::Mine);
    }

    /// One revert is enough — the rule that makes the keyboard stop fighting
    /// the user after a single correction.
    #[test]
    fn defending_a_word_once_earns_it_immediately() {
        let e = WordEvidence { typed: 1, kept: 1, rejected: 0, whitelisted: false };
        assert_eq!(standing(&e), Standing::Mine);
    }

    #[test]
    fn a_habitual_typo_the_user_keeps_fixing_never_graduates() {
        let e = WordEvidence { typed: 50, kept: 0, rejected: 50, whitelisted: false };
        assert_eq!(standing(&e), Standing::Seen);
    }

    #[test]
    fn rejections_do_not_underflow() {
        let e = WordEvidence { typed: 1, kept: 0, rejected: u32::MAX, whitelisted: false };
        assert_eq!(standing(&e), Standing::Seen);
    }

    #[test]
    fn an_explicitly_added_word_is_mine_even_untyped() {
        let e = WordEvidence { typed: 0, kept: 0, rejected: 0, whitelisted: true };
        assert_eq!(standing(&e), Standing::Mine);
    }
}
```

- [ ] **Step 4: Run the tests to verify they fail**

Run: `cd core && cargo test -p featherkey-word-standing`
Expected: FAIL to compile — `cannot find function 'standing'`, `cannot find type 'WordEvidence'`. Do not proceed until this failure is seen.

- [ ] **Step 5: Write the manifest**

`core/crates/word-standing/Cargo.toml`:

```toml
[package]
name = "featherkey-word-standing"
version = "0.0.0"
publish = false
edition.workspace = true
license.workspace = true
rust-version.workspace = true
description = "Decide whether a learned word has earned the right to veto an autocorrect (BR-77)."

[package.metadata.featherkey]
layer = "domain"

[dependencies]

[lints]
workspace = true
```

Add `"crates/word-standing"` to `members` in `core/Cargo.toml`, in sorted position.

- [ ] **Step 6: Write the implementation**

`core/crates/word-standing/src/lib.rs`, above the test module:

```rust
//! Has this word earned the right to veto an autocorrect? (BR-77)
//!
//! This crate owns **one** decision and holds no state. It exists apart from
//! `featherkey-personalization` because the two have different reasons to
//! change: the store changes when persistence does, this changes when the
//! policy is tuned. Merging them would mean every tuning pass edits the crate
//! that owns the encrypted blob.
//!
//! The defect it closes: `Personalization::is_known` answered "have I ever
//! typed this?" and `autocorrect` read the answer as BR-12's "clearly
//! intended". Typing a word once therefore made it permanently uncorrectable,
//! and since learning defaults on, every typo a user ever made accumulated
//! into permanent protection.

/// How many un-rejected observations earn a word its veto.
///
/// **A starting value, not a measurement.** Two occurrences are within the
/// range of repeating one slip; three starts to look like a habit. It moves
/// only on a device observation that shows it wrong in one of two directions —
/// a once-typed typo surviving, or a real word being fought over — and the
/// observation is recorded with the change. Tests pin the *behaviour*, never
/// this number.
pub const EARN: u32 = 3;

/// What the user's own behaviour says about a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WordEvidence {
    /// Times observed in the user's typing.
    pub typed: u32,
    /// Times the user actively defended it — reverted an autocorrect of it, or
    /// chose it over a higher-ranked suggestion.
    pub kept: u32,
    /// Times the user themselves replaced it, having typed it.
    pub rejected: u32,
    /// Explicitly added to the personal dictionary by a deliberate action.
    pub whitelisted: bool,
}

/// How much authority a word carries against a proposed correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Never seen. Carries no weight.
    Unknown,
    /// In the user's typing history — informs ranking and prediction, but does
    /// **not** veto a correction. This middle ground is what BR-77 adds.
    Seen,
    /// The user's own word. Vetoes any correction (BR-12).
    Mine,
}

/// The standing `e` has earned.
///
/// Three rules, each answering to something observable:
///
/// 1. Added deliberately → yours, absolutely.
/// 2. Defended once → yours, immediately. Undoing an autocorrect is the most
///    explicit statement a user can make without opening settings, so one is
///    enough: fight the keyboard once and it stops.
/// 3. Typed repeatedly without being repeatedly undone → yours. `rejected`
///    subtracts, so a habitual typo the user keeps fixing never graduates
///    however often it is typed — the case a plain count threshold gets wrong.
#[must_use]
pub fn standing(e: &WordEvidence) -> Standing {
    if e.whitelisted || e.kept > 0 {
        return Standing::Mine;
    }
    if e.typed == 0 {
        return Standing::Unknown;
    }
    if e.typed.saturating_sub(e.rejected) >= EARN {
        Standing::Mine
    } else {
        Standing::Seen
    }
}
```

- [ ] **Step 7: Run the tests to verify they pass**

Run: `cd core && cargo test -p featherkey-word-standing`
Expected: PASS, 7 tests.

- [ ] **Step 8: Add the property tests**

Invariants I-1 and I-2 must hold for *every* evidence value, not the seven sampled above. Add `proptest = "1.11.0"` under `[dev-dependencies]` (the version already used by `featherkey-easter-egg`), then append to the test module:

```rust
    use proptest::prelude::*;

    proptest! {
        /// I-1: a whitelisted word is Mine whatever else is true.
        #[test]
        fn whitelisting_always_wins(t: u32, k: u32, r: u32) {
            let e = WordEvidence { typed: t, kept: k, rejected: r, whitelisted: true };
            prop_assert_eq!(standing(&e), Standing::Mine);
        }

        /// I-2: one defence is enough, whatever else is true.
        #[test]
        fn any_defence_wins(t: u32, r: u32, k in 1u32..) {
            let e = WordEvidence { typed: t, kept: k, rejected: r, whitelisted: false };
            prop_assert_eq!(standing(&e), Standing::Mine);
        }

        /// Total and panic-free on every input (SEDD §5.5 r3).
        #[test]
        fn never_panics(t: u32, k: u32, r: u32, w: bool) {
            let _ = standing(&WordEvidence { typed: t, kept: k, rejected: r, whitelisted: w });
        }
    }
```

Run: `cd core && cargo test -p featherkey-word-standing`
Expected: PASS, 10 tests.

- [ ] **Step 9: Write the README**

`core/crates/word-standing/README.md`. One sentence for the job — if it needs an "and", the crate is two crates (CLAUDE.md §4). Include a **Deferred** section naming time-decay of counters, which design §7 rejected for now.

- [ ] **Step 10: Gate and commit**

```bash
cd core && python3 tools/codemap.py && bash tools/ci-local.sh
```
Expected: `ALL GATES PASSED`. `codemap.py` is a **generator** — run it before the gate, never as part of one.

```bash
git add core/crates/word-standing core/Cargo.toml core/features/word-standing.feature CODEMAP.md
git commit -m "feat(core): add featherkey-word-standing — earning the autocorrect veto (BR-77)"
```

---

### Task 2: Store the evidence

Two counters per disputed word, in their own sparse blob. `frequencies`, its format and all its readers are untouched.

**Files:**
- Modify: `core/crates/personalization/src/lib.rs`
- Modify: `core/crates/personalization/src/codec.rs`

**Interfaces:**
- Consumes: nothing from Task 1 — deliberately. The store returns plain numbers and never learns the policy vocabulary.
- Produces: `Personalization::kept(&str) -> u32`, `rejected(&str) -> u32`, `is_whitelisted(&str) -> bool`, `note_kept(&mut self, &str)`, `note_rejected(&mut self, &str)`

- [ ] **Step 1: Write the failing codec tests**

In `core/crates/personalization/src/codec.rs`'s test module:

```rust
    #[test]
    fn dispute_round_trip_is_identity() {
        let mut m = BTreeMap::new();
        m.insert("teh".to_owned(), Dispute { kept: 0, rejected: 4 });
        m.insert("kubernetes".to_owned(), Dispute { kept: 2, rejected: 0 });
        assert_eq!(decode_disputes(&encode_disputes(&m)).unwrap(), m);
    }

    #[test]
    fn an_empty_dispute_map_round_trips_through_zero_bytes() {
        let empty: BTreeMap<String, Dispute> = BTreeMap::new();
        assert_eq!(encode_disputes(&empty), Vec::<u8>::new());
        assert_eq!(decode_disputes(&[]).unwrap(), empty);
    }

    #[test]
    fn decode_disputes_rejects_a_malformed_line() {
        assert!(decode_disputes(b"1\tword").is_err());     // missing a field
        assert!(decode_disputes(b"x\t1\tword").is_err());  // non-numeric count
    }
```

- [ ] **Step 2: Run to verify they fail**

Run: `cd core && cargo test -p featherkey-personalization`
Expected: FAIL to compile — `cannot find function 'encode_disputes'`.

- [ ] **Step 3: Implement the codec**

Its own blob, mirroring `encode_proper`/`decode_proper` exactly — the design's §8 explains why it cannot share the main blob (that blob classifies a line by tab presence alone). Line form: `"<kept>\t<rejected>\t<word>"`.

```rust
/// One word's dispute history: how often the user defended it, how often they
/// replaced it themselves. Sparse — an entry exists only once a word has
/// actually been disputed, so the map is bounded by disagreements rather than
/// by vocabulary (design §8.1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Dispute {
    pub(crate) kept: u32,
    pub(crate) rejected: u32,
}

/// Encode the dispute map into its own blob, `"<kept>\t<rejected>\t<word>"` per
/// line in `BTreeMap` order. Kept out of the main model blob for the same
/// reason as the proper nouns: that blob distinguishes its two record kinds by
/// the presence of a tab, and a third kind cannot join without ambiguity.
pub(crate) fn encode_disputes(map: &BTreeMap<String, Dispute>) -> Vec<u8> {
    let mut out = String::new();
    let mut first = true;
    for (word, d) in map {
        if !first {
            out.push('\n');
        }
        first = false;
        let _ = write!(out, "{}{FIELD_SEP}{}{FIELD_SEP}{word}", d.kept, d.rejected);
    }
    out.into_bytes()
}

/// Decode a dispute blob.
///
/// # Errors
/// [`StoreError::Backend`] if `bytes` is not valid UTF-8, a line has fewer than
/// three fields, or either count is not a `u32`.
pub(crate) fn decode_disputes(bytes: &[u8]) -> Result<BTreeMap<String, Dispute>, StoreError> {
    let text = std::str::from_utf8(bytes).map_err(|_| StoreError::Backend)?;
    let mut out = BTreeMap::new();
    if text.is_empty() {
        return Ok(out);
    }
    for line in text.split('\n') {
        let mut parts = line.splitn(3, FIELD_SEP);
        let kept = parts.next().ok_or(StoreError::Backend)?;
        let rejected = parts.next().ok_or(StoreError::Backend)?;
        let word = parts.next().ok_or(StoreError::Backend)?;
        out.insert(
            word.to_owned(),
            Dispute {
                kept: kept.parse().map_err(|_| StoreError::Backend)?,
                rejected: rejected.parse().map_err(|_| StoreError::Backend)?,
            },
        );
    }
    Ok(out)
}
```

Run: `cd core && cargo test -p featherkey-personalization` — the three codec tests pass.

- [ ] **Step 4: Write the failing model tests**

In `core/crates/personalization/src/lib.rs`'s test module:

The test module is inline at `lib.rs:225` and its in-memory store is **`MemStore`**
(`lib.rs:298`), whose backing field is `map: RefCell<HashMap<Vec<u8>, Vec<u8>>>` —
the existing proper-noun test at `lib.rs:364` shows the `store.map.borrow_mut().remove(...)`
idiom the "no dispute blob" test below reuses.

```rust
    #[test]
    fn a_fresh_word_has_no_disputes() {
        let p = Personalization::new();
        assert_eq!(p.kept("word"), 0);
        assert_eq!(p.rejected("word"), 0);
    }

    #[test]
    fn defences_and_rejections_accumulate_independently() {
        let mut p = Personalization::new();
        p.note_kept("dog");
        p.note_kept("dog");
        p.note_rejected("dog");
        assert_eq!(p.kept("dog"), 2);
        assert_eq!(p.rejected("dog"), 1);
    }

    #[test]
    fn dispute_counts_saturate_rather_than_overflow() {
        let mut p = Personalization::new();
        p.set_dispute_for_test("dog", u32::MAX, 0);
        p.note_kept("dog");
        assert_eq!(p.kept("dog"), u32::MAX);
    }

    #[test]
    fn an_unstorable_word_is_never_recorded() {
        let mut p = Personalization::new();
        p.note_kept("");
        p.note_rejected("a\nb");
        assert_eq!(p.kept(""), 0);
        assert_eq!(p.rejected("a\nb"), 0);
    }

    #[test]
    fn the_dispute_map_is_capped() {
        let mut p = Personalization::new();
        for i in 0..(DISPUTE_CAP + 50) {
            p.note_rejected(&format!("w{i}"));
        }
        assert_eq!(p.dispute_len_for_test(), DISPUTE_CAP);
        // An EXISTING entry still updates once the cap is reached.
        p.note_rejected("w0");
        assert_eq!(p.rejected("w0"), 2);
    }

    #[test]
    fn is_whitelisted_reports_only_explicit_additions() {
        let mut p = Personalization::new();
        p.observe("typed");
        p.whitelist("added");
        assert!(!p.is_whitelisted("typed"));
        assert!(p.is_whitelisted("added"));
    }

    #[test]
    fn disputes_survive_a_persist_and_load() {
        let store = MemStore::default();
        let mut p = Personalization::new();
        p.note_kept("dog");
        p.note_rejected("cat");
        p.persist(&store).unwrap();
        let loaded = Personalization::load(&store).unwrap();
        assert_eq!(loaded.kept("dog"), 1);
        assert_eq!(loaded.rejected("cat"), 1);
    }

    /// A pre-BR-77 install has no dispute blob. It must load as an empty map,
    /// exactly as a pre-BR-69 install does for proper nouns — not as an error.
    #[test]
    fn an_install_with_no_dispute_blob_loads_empty() {
        let store = MemStore::default();
        let mut p = Personalization::new();
        p.observe("hello");
        p.persist(&store).unwrap();
        store.map.borrow_mut().remove(&DISPUTE_KEY.to_vec());
        let loaded = Personalization::load(&store).unwrap();
        assert_eq!(loaded.frequency("hello"), 1);
        assert_eq!(loaded.kept("hello"), 0);
    }

    /// The load-bearing regression: the main blob and every reader of it are
    /// untouched by this change (design §4.2.1).
    #[test]
    fn the_frequency_blob_format_is_unchanged_by_disputes() {
        let mut with = Personalization::new();
        with.observe("hello");
        with.note_rejected("hello");
        let mut without = Personalization::new();
        without.observe("hello");
        assert_eq!(
            codec::encode_model(&with.frequencies, &with.whitelist),
            codec::encode_model(&without.frequencies, &without.whitelist),
        );
    }
```

`set_dispute_for_test` and `dispute_len_for_test` are `#[cfg(test)]` helpers; the cap test needs to reach `u32::MAX` without a billion calls.

- [ ] **Step 5: Run to verify they fail**

Run: `cd core && cargo test -p featherkey-personalization`
Expected: FAIL — `no method named 'note_kept'`.

- [ ] **Step 6: Implement the model changes**

```rust
/// Storage key for the dispute blob — a *third* value under
/// [`Namespace::UserDict`], kept apart from [`BLOB_KEY`] for the same reason as
/// [`PROPER_KEY`]: that blob classifies a line purely by the presence of a tab,
/// so a third record kind cannot join it unambiguously. An install without this
/// key loads an empty map (a pre-BR-77 install).
const DISPUTE_KEY: &[u8] = b"disputes_v1";

/// Upper bound on disputed words (BR-77). Once full, a *new* word is ignored
/// and existing entries still update — the same policy as [`PROPER_NOUN_CAP`],
/// so the encrypted blob stays bounded. This map is sparse by construction (a
/// user cannot revert more corrections than they make), so the cap is a
/// backstop rather than a routine limit.
const DISPUTE_CAP: usize = 2000;
```

Add the field to the struct:

```rust
    /// Per-word dispute history (BR-77): how often the user defended a word and
    /// how often they replaced it themselves. **Sparse** — an entry exists only
    /// once a word has been disputed — so this grows with disagreements, not
    /// with vocabulary. Bounded by [`DISPUTE_CAP`]; persisted under
    /// [`DISPUTE_KEY`], never in the frequency blob (design §4.2.1).
    disputes: BTreeMap<String, Dispute>,
```

Writers, sharing one bounded-insert helper so the cap rule exists once:

```rust
    /// Record that the user defended `word` — reverted an autocorrect of it, or
    /// chose it over a higher-ranked suggestion. One defence is enough to earn
    /// the veto; see `featherkey-word-standing`.
    pub fn note_kept(&mut self, word: &str) {
        self.bump_dispute(word, |d| d.kept = d.kept.saturating_add(1));
    }

    /// Record that the user replaced `word` with something else after typing it.
    pub fn note_rejected(&mut self, word: &str) {
        self.bump_dispute(word, |d| d.rejected = d.rejected.saturating_add(1));
    }

    fn bump_dispute(&mut self, word: &str, f: impl FnOnce(&mut Dispute)) {
        if !is_storable(word) {
            return;
        }
        if !self.disputes.contains_key(word) && self.disputes.len() >= DISPUTE_CAP {
            return;
        }
        f(self.disputes.entry(word.to_owned()).or_default());
    }
```

Readers: `kept`, `rejected`, `is_whitelisted` — each a one-line lookup, all `#[must_use]`.

Extend `persist` with a third `put` under `DISPUTE_KEY` and `load` with a third `get` defaulting to an empty map, mirroring the proper-noun lines exactly.

**Update the struct doc comment** (`lib.rs:55-68`) — it currently promises "the whole model … persisted as a single atomic blob", which the proper-noun blob already made inexact. State plainly that frequencies and whitelist share one blob (their atomicity is what matters), and that proper nouns and disputes each ride in their own, being independent of it.

- [ ] **Step 7: Run to verify they pass**

Run: `cd core && cargo test -p featherkey-personalization`
Expected: PASS, all tests including the pre-existing ones.

- [ ] **Step 8: Gate and commit**

```bash
cd core && python3 tools/codemap.py && bash tools/ci-local.sh
git commit -m "feat(core): record per-word dispute history in its own sparse blob (BR-77)"
```

---

### Task 3: Feed the evidence

Wire the three signals that already exist into the two new writers. **Still no behaviour change** — nothing reads the counters yet.

**Files:**
- Modify: `core/crates/featherkey-core/src/correct.rs` (add `LastCorrection.typed`)
- Modify: `core/crates/featherkey-core/src/learn.rs` (three call sites)

**Interfaces:**
- Consumes: `Personalization::note_kept` / `note_rejected` from Task 2
- Produces: populated dispute counters

- [ ] **Step 1: Write the failing tests**

The tests live in `core/crates/featherkey-core/src/learn/tests.rs` (declared at
`learn.rs:325`). Its existing fixtures — **use these, do not write new ones**:

| Fixture | What it gives you |
|---|---|
| `correction_core()` | a `FeatherKeyCore` whose lexicon supports a correction |
| `core()`, `core_qwerty()` | plainer cores, for the paths that need no correction |
| `non_sensitive()` → `Ordinary` | a field that permits learning |
| `sensitive()` → `Sensitive` | a field that must suppress it |
| `no_device()` | an empty `Vec<Candidate>` |

**A word that actually gets corrected.** Every revert test below depends on
`choose_correction` producing a winner — `observe_autocorrect_outcome` returns
early when `last_correction` is `None`, so a token with no fuzzy neighbour makes
these tests pass for the wrong reason. **Before writing them, read
`correction_core()`'s lexicon and pick a typo one edit from a word in it.**
`TYPO` below is a placeholder for that word; replace it, and assert in the first
test that the correction really happened, so the fixture cannot silently rot.

```rust
    #[test]
    fn reverting_an_autocorrect_defends_the_word_the_user_typed() {
        let mut core = correction_core();
        let c = core.choose_correction(TYPO, &[], no_device()).unwrap();
        // Guard: if the fixture stops correcting TYPO, fail here rather than
        // silently proving nothing below.
        assert!(c.applied, "fixture must actually correct {TYPO}");
        core.observe_autocorrect_outcome(AutocorrectOutcome::Reverted, &non_sensitive());
        assert_eq!(core.personalization.kept(TYPO), 1);
    }

    /// It must promote what the user TYPED, never what the correction proposed.
    /// `LastCorrection` held only `winner` before BR-77, which is the wrong word.
    #[test]
    fn a_revert_never_defends_the_correction_that_was_rejected() {
        let mut core = correction_core();
        let c = core.choose_correction(TYPO, &[], no_device()).unwrap();
        core.observe_autocorrect_outcome(AutocorrectOutcome::Reverted, &non_sensitive());
        assert_eq!(core.personalization.kept(&c.primary), 0);
    }

    #[test]
    fn deleting_and_retyping_a_word_rejects_it() {
        let mut core = core();
        core.observe_delete_retype("recieve", &non_sensitive());
        assert_eq!(core.personalization.rejected("recieve"), 1);
    }

    #[test]
    fn picking_a_word_from_the_strip_defends_it() {
        let mut core = core();
        core.observe_strip_pick("kub", "kubernetes", &non_sensitive());
        assert_eq!(core.personalization.kept("kubernetes"), 1);
    }

    /// BR-26. The gate is already in place on all three paths; this pins that
    /// the new writes are INSIDE it and were not accidentally hoisted above.
    #[test]
    fn nothing_is_recorded_in_a_sensitive_field() {
        let mut core = core();
        core.observe_delete_retype("secret", &sensitive());
        core.observe_strip_pick("sec", "secret", &sensitive());
        assert_eq!(core.personalization.rejected("secret"), 0);
        assert_eq!(core.personalization.kept("secret"), 0);
    }

    /// A correction that was KEPT is not a defence of the typed word — the
    /// opposite. Only Reverted promotes.
    #[test]
    fn keeping_a_correction_defends_nothing() {
        let mut core = correction_core();
        let _ = core.choose_correction(TYPO, &[], no_device());
        core.observe_autocorrect_outcome(AutocorrectOutcome::Kept, &non_sensitive());
        assert_eq!(core.personalization.kept(TYPO), 0);
    }
```

- [ ] **Step 2: Run to verify they fail**

Run: `cd core && cargo test -p featherkey-core --features featherkey-core/uniffi`
Expected: FAIL on the assertions (counters are 0), and FAIL to compile if `LastCorrection.typed` is referenced before it exists.

- [ ] **Step 3: Add the typed word to `LastCorrection`**

`correct.rs:51` — add the field with a comment explaining why `winner` cannot serve:

```rust
    /// The word the user actually typed. Distinct from `winner`, which is what
    /// the correction proposed: a revert defends what was TYPED, so promoting
    /// `winner` would reward the very correction the user rejected (BR-77).
    pub(crate) typed: String,
```

Set it at `correct.rs:119`, where `text` is already in scope: `typed: text.to_owned()`.

- [ ] **Step 4: Wire the three signals**

In `learn.rs`, each inside the existing `should_suppress` guard — add lines, never move the guard:

- `observe_autocorrect_outcome`: on `AutocorrectOutcome::Reverted` only, `self.personalization.note_kept(&last.typed)`. Note `last` is borrowed from `self`; clone the word out before the mutable borrow.
- `observe_strip_pick`: `self.personalization.note_kept(picked)`.
- `observe_delete_retype`: `self.personalization.note_rejected(word)`.

- [ ] **Step 5: Run to verify they pass**

Run: `cd core && cargo test -p featherkey-core --features featherkey-core/uniffi`
Expected: PASS.

- [ ] **Step 6: Prove the FFI surface did not move**

Run: `cd core && python3 tools/bindings_check.py --check`
Expected: PASS with no drift. This is the check that would catch an accidental change to the exported surface; a failure here means Task 2 or 3 touched something it should not have.

- [ ] **Step 7: Gate and commit**

```bash
cd core && python3 tools/codemap.py && bash tools/ci-local.sh
git commit -m "feat(core): feed correction behaviour into per-word dispute counters (BR-77)"
```

---

### Task 4: Flip the veto

The behaviour change, landing last on top of evidence that is already being collected.

**Files:**
- Modify: `core/crates/autocorrect/Cargo.toml` (one new dependency)
- Modify: `core/crates/autocorrect/src/lib.rs`

**Interfaces:**
- Consumes: `featherkey_word_standing::{standing, Standing, WordEvidence}`; `Personalization::{frequency, kept, rejected, is_whitelisted}`
- Produces: no new public API — `is_intended` is private and `correct`/`assess` are unchanged in shape

- [ ] **Step 1: Write the failing tests**

**First, deal with the test that encodes the defect.**
`core/crates/autocorrect/src/tests.rs:104` is:

```rust
#[test]
fn a_learned_word_is_never_clobbered() {
    // A word the user has typed before (observed, not whitelisted) is known
    // and therefore intended.
    let mut personal = Personalization::new();
    personal.observe("brb");
    let c = NoClobberCorrector::new(
        vec![pack("xx", &["bra", "orb"])], personal, locales("xx", &[]), mom("xx"));
    let got = correct(&c, "brb");
    assert_eq!(got.primary, "brb");
    assert!(!got.applied);
}
```

Observed **once**, asserted uncorrectable. That is precisely the behaviour BR-77
removes, so this test *will* fail — correctly. **Do not delete it and do not
make it pass by observing three times.** Its name states a claim that is no
longer true; replace it with the two claims that are, keeping the same fixture
shape and the same comment discipline:

- `a_word_typed_once_is_no_longer_treated_as_intended` — same setup, asserting
  `applied` is now **true**, with a comment naming BR-77 and the old behaviour.
- `a_word_the_user_has_stood_behind_is_never_clobbered` — same setup plus
  `personal.note_kept("brb")`, asserting `!applied`.

Record this replacement in the plan's audit log: a pre-existing test whose
premise a requirement retires is a finding worth stating, not a chore.

**Then add a fixture that takes a `Personalization`.** `corrector_over(words)`
hardcodes `Personalization::new()`, and several tests below need their own. Add
`corrector_with(words, personal)` and make `corrector_over` delegate to it, so
the four-argument constructor call exists in one place rather than being copied
into every test (DRY):

```rust
fn corrector_with(words: &[&str], personal: Personalization) -> NoClobberCorrector {
    NoClobberCorrector::new(
        vec![pack("xx", words)], personal, locales("xx", &[]), mom("xx"))
}

fn corrector_over(words: &[&str]) -> NoClobberCorrector {
    corrector_with(words, Personalization::new())
}
```

Then, in `core/crates/autocorrect/src/tests.rs`:

```rust
/// THE defect, end to end: "brb" is one edit from "bra"/"orb", so before BR-77
/// a single observation made it permanently uncorrectable.
#[test]
fn a_word_typed_once_is_still_correctable() {
    let mut p = Personalization::new();
    p.observe("brb");
    let c = corrector_with(&["bra", "orb"], p);
    assert!(correct(&c, "brb").applied);
}

#[test]
fn a_word_the_user_defended_is_never_corrected() {
    let mut p = Personalization::new();
    p.observe("brb");
    p.note_kept("brb");
    let c = corrector_with(&["bra", "orb"], p);
    assert!(!correct(&c, "brb").applied);
}

#[test]
fn a_habitual_typo_the_user_keeps_fixing_stays_correctable() {
    let mut p = Personalization::new();
    for _ in 0..10 {
        p.observe("brb");
        p.note_rejected("brb");
    }
    let c = corrector_with(&["bra", "orb"], p);
    assert!(correct(&c, "brb").applied);
}

/// Regression, BR-12: an explicit dictionary addition still wins absolutely,
/// with no observations at all behind it.
#[test]
fn an_explicitly_added_word_is_never_corrected() {
    let mut p = Personalization::new();
    p.whitelist("brb");
    let c = corrector_with(&["bra", "orb"], p);
    assert!(!correct(&c, "brb").applied);
}

/// A word with no fuzzy neighbour is unchanged whatever its standing — losing
/// the veto only matters where a correction actually exists.
#[test]
fn a_word_with_no_neighbour_is_unchanged_even_though_it_is_only_seen() {
    let mut p = Personalization::new();
    p.observe("qqzzxx");
    let c = corrector_with(&["bra", "orb"], p);
    assert!(!correct(&c, "qqzzxx").applied);
}
```

BR-18 and the device-dictionary branch already have their own regression tests
in this file — `a_word_valid_only_in_a_second_active_language_is_not_corrected`
(line 123) and the `DeviceHints` cases. **Do not duplicate them.** They must
still pass unchanged; that they do is the evidence those branches were untouched.

- [ ] **Step 2: Run to verify they fail**

Run: `cd core && cargo test -p featherkey-autocorrect`
Expected: `a_word_typed_once_is_still_correctable` and `a_habitual_typo_...` FAIL
(`assertion failed: ...applied` — the word is still vetoed). The BR-12 and
no-neighbour tests should already PASS; if one of those fails now, stop — the
fixture is wrong, not the code.

- [ ] **Step 3: Add the dependency**

`core/crates/autocorrect/Cargo.toml`, under `[dependencies]`:

```toml
featherkey-word-standing = { path = "../word-standing" }
```

Both are `layer = "domain"`, so the inward dependency rule is satisfied (`check_layered_dependencies` rejects only a dependency on a *higher* rank).

- [ ] **Step 4: Change `is_intended`**

```rust
    fn is_intended(&self, word: &str, device_known: &[String]) -> bool {
        if word.is_empty() {
            return true;
        }
        // BR-77: the user's own vocabulary vetoes a correction only once the
        // word has EARNED it. `is_known` — which was the test here — answered
        // "have I ever typed this", so a single typo became permanent.
        if standing(&self.evidence(word)) == Standing::Mine {
            return true;
        }
        let lower = word.to_lowercase();
        self.packs
            .iter()
            .any(|p| p.dict.contains(word) || p.dict.contains(&lower))
            || self.locales.recognizes(word)
            || self.locales.recognizes(&lower)
            || device_known.iter().any(|w| w.eq_ignore_ascii_case(word))
    }

    /// Join the store's plain counters into the policy crate's evidence. Kept
    /// here rather than on `Personalization` so the store never depends on the
    /// policy's vocabulary (design §4.2).
    fn evidence(&self, word: &str) -> WordEvidence {
        WordEvidence {
            typed: self.personalization.frequency(word),
            kept: self.personalization.kept(word),
            rejected: self.personalization.rejected(word),
            whitelisted: self.personalization.is_whitelisted(word),
        }
    }
```

Update the crate's module doc (`lib.rs:12-13`), which still says a token is intended when "known to the user via `Personalization::is_known` (learned or whitelisted)". That sentence is now false.

- [ ] **Step 5: Run to verify they pass**

Run: `cd core && cargo test -p featherkey-autocorrect`
Expected: PASS, including every pre-existing test in the crate other than the one
replaced in Step 1. **Any further pre-existing failure is a finding, not an
obstacle** — it means some other behaviour depended on "typed once ⇒ protected".
Read it, decide whether it encoded the defect, and record the decision in the
audit log rather than editing it to green.

Note the proptest at `tests.rs:242` (`dictionary_words_are_never_clobbered`) —
it must still pass untouched. It asserts the *lexicon* branch, which this task
does not touch, so it is a genuine independent check that the change stayed in
its lane.

- [ ] **Step 6: Full gate**

```bash
cd core && python3 tools/codemap.py && bash tools/ci-local.sh
```
Expected: `ALL GATES PASSED`, including coverage ≥ 99%.

- [ ] **Step 7: Commit**

```bash
git commit -m "feat(autocorrect): require earned standing before vetoing a correction (BR-77)"
```

---

### Task 5: Device acceptance

Host gates prove the logic. They prove nothing about the keyboard (CLAUDE.md §3.1).

- [ ] **Step 1: Build the native libraries**

They are gitignored and are often absent from a fresh tree. Skipping this ships an APK with a dead bridge.

```bash
ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 bash apps/android/ffi-bridge/build-jni.sh
```
Expected: three `.so` files listed for arm64-v8a, armeabi-v7a, x86_64.

- [ ] **Step 2: Build and install**

```bash
cd apps/android && ./gradlew :app:assembleRelease --no-daemon \
    -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false
adb install -r app/build/outputs/apk/release/app-release.apk
adb shell settings get secure default_input_method
```
The last command must still name FeatherKey — `adb install -r` over the selected IME can drop the selection. Re-select if it did. **Never `am force-stop` the selected IME** (CLAUDE.md §3.1).

- [ ] **Step 3: Prove the keyboard works at all**

```bash
bash apps/android/tools/verify-on-device.sh
```
Expected: `PASSED`, with `current IME is the one under test`. Anything less and every observation below is measuring some other keyboard.

- [ ] **Step 4: Exercise BR-77 in both directions**

This is the acceptance, and it is the user's to run — real word-typing over adb is unreliable (blind taps, straight-line swipes).

| # | Do this | Expected | Fails if |
|---|---|---|---|
| 1 | Type a typo once, e.g. `teh`, let it commit. Type it again in a new field. | Autocorrected the second time. | Still uncorrected ⇒ the veto did not narrow, or `EARN` is too low |
| 2 | Type a real word of yours that gets corrected. Backspace to undo. Type it again later. | Left alone, permanently. | Corrected again ⇒ the revert did not promote |
| 3 | Type a name/brand you use often. | Survives. | Fought over ⇒ `EARN` is too high; record the observation before changing it |
| 4 | Type in a password field. | No learning, no strip. | Anything learned ⇒ BR-26 regression, stop and fix |

- [ ] **Step 5: Record the outcome**

Append a device pass to the design's `## Audit log` with what was typed and what happened — not "it works". If `EARN` moves, record the observation that moved it (design §9.1).

---

## Audit log

### Pass 1 — 🚧 Incomplete

Audited against the design and against the code the tasks actually touch. Four
gaps, three of them the kind that waste an implementer's afternoon:

1. **Every fixture name in the first draft was invented.** `test_core`,
   `corrector_with`, `FakeStore`, `insensitive`, `no_hints`, `ctx` — none exist.
   The real ones are `correction_core`/`core`/`core_qwerty`, `non_sensitive`/
   `sensitive`, `no_device` (`learn/tests.rs`), `corrector_over`/`token`/
   `correct`/`pack`/`mom`/`locales` (`autocorrect/src/tests.rs`), and `MemStore`
   (`personalization/src/lib.rs:298`). Writing-plans calls a reference to an
   undefined helper a plan failure, and it was.
2. **A pre-existing test encodes the defect, and the plan did not say so.**
   `a_learned_word_is_never_clobbered` (`autocorrect/src/tests.rs:104`) observes
   `"brb"` **once** and asserts it is never corrected. It will fail, correctly.
   The plan now names it, quotes it, and prescribes replacing it with the two
   claims that survive BR-77 — rather than leaving an implementer to discover a
   red test and quietly patch it green.
3. **The revert tests could have passed for the wrong reason.**
   `observe_autocorrect_outcome` returns early when `last_correction` is `None`,
   which is what happens for a token with no fuzzy neighbour. A test asserting
   `kept == 1` after a revert that never occurred would fail; one asserting
   `kept == 0` would pass vacuously. Task 3 now requires reading
   `correction_core()`'s lexicon to choose a real typo, and asserts `c.applied`
   as a fixture guard.
4. `corrector_over` hardcodes `Personalization::new()`, so tests needing their
   own model would each have copied the four-argument constructor. Task 4 now
   adds `corrector_with` and makes `corrector_over` delegate.

Also corrected: `DeviceHints::default()` is the existing idiom (via the `correct`
helper), not a hand-built struct; `proptest = "1.11.0"` is already a
dev-dependency of both `personalization` and `autocorrect`, so only the new crate
needs it added.

### Pass 2 — ⚠️ Plan complete; unexecuted by definition

Every task now has real file paths, real fixture names, code for every code step,
a command with an expected result for every verification step, and a stated
rollback. The task ordering (1 → 2 → 3 → 4) is load-bearing and justified: the
veto narrows **last**, so there is no intermediate commit where protection is
reduced but nothing can earn it back.

Design coverage — every §4 and §5 element maps to a task:

| Design element | Task |
|---|---|
| §4.2 policy crate, own types, one new edge | 1, 4 |
| §4.2.1 sparse `disputes` map, `frequencies` untouched | 2 |
| §4.3 the three graduation rules | 1 |
| §4.4 the `is_intended` change | 4 |
| §4.5 no port trait | 1 (nothing to do — pinned by having no trait) |
| §5.1/5.2 promotion and demotion wiring | 3 |
| §5.3 `LastCorrection.typed` | 3 |
| §8 own blob, `DISPUTE_KEY`, no migration | 2 |
| §8.1 cap | 2 |
| §9.1 `EARN` validated behaviourally | 5 |
| §9.4 device acceptance | 5 |
| I-1…I-8 | 1 (property tests), 2, 3, 4 |

**Why ⚠️ and not ✅:** no step has been run. A plan's verdict cannot be
"verified" — that belongs to the build. The residual risks are named rather than
hidden: the `TYPO` fixture choice in Task 3, and whether `EARN = 3` survives
contact with a real person's typing (Task 5).

### Pass 3 — ⚠️ Tasks 1–4 built and host-verified; Task 5 (device) not run

Commits: `283459e` (crate), `65072c2` (store), `68820a9` (wiring), `fb6d939`
(veto). Evidence: `cargo test --workspace` 860 passed / 0 failed;
`ci-local.sh` ALL GATES PASSED; coverage 98.71% region / **99.05% line** (floor
99%); `bindings_check --check` OK, so the zero-FFI claim held and no `.so`
rebuild is owed.

TDD order was followed and the failure seen at every task, not assumed:

| Task | The RED that was actually observed |
|---|---|
| 1 | `unresolved imports super::standing, super::Standing, super::WordEvidence, super::EARN` |
| 2 | `cannot find struct Dispute`; then `cannot find value DISPUTE_CAP`, `no method named note_kept` |
| 3 | 3 failed: `reverting_an_autocorrect_defends_the_word_the_user_typed`, `deleting_and_retyping_a_word_rejects_it`, `picking_a_word_from_the_strip_defends_it` |
| 4 | 2 failed: `a_word_typed_once_is_no_longer_treated_as_intended`, `a_habitual_typo_the_user_keeps_fixing_stays_correctable` |

**Deviations from this plan, all deliberate:**

1. **Task 1 Step 5 said "in sorted position".** `core/Cargo.toml`'s `members`
   list is append-ordered, not sorted. Appended, following the file.
2. **Two file splits the plan did not foresee**, both forced by the 500-line
   fitness limit and both pure moves: `personalization/src/lib.rs` → `tests.rs`
   (618 lines), `featherkey-core/src/learn/tests.rs` → `tests/disputes.rs`
   (529 lines). No test content changed in either.
3. **Task 2's saturation test was widened** to assert `rejected` saturates too,
   not only `kept`. The plan tested one of the two `saturating_add` calls.

**Two findings the build produced that the plan did not predict:**

4. **A stale-snapshot defect in `choose_correction` (`correct.rs`).** The
   no-winner path returned early *without* clearing `last_correction`, so a
   later `observe_autocorrect_outcome` trained the gate against whatever word
   was corrected some arbitrary time earlier. Pre-existing and near-harmless
   while it only nudged a gate — but once a revert also grants a permanent
   veto, it would hand that veto to a word the user never defended. Fixed in
   `fb6d939` with the regression test
   `a_revert_after_a_vetoed_word_defends_nothing`.

5. **A second pre-existing test had its premise retired**, beyond the one this
   plan predicted. `repeatedly_reverting_one_correction_suppresses_it`
   (`tests/autocorrect_gate.rs`) reverted "xat" eight times and asserted the
   gate had pushed it under the floor with `withheld: Some("cat")`. One revert
   now makes "xat" the user's word, so the veto fires *before* the gate and
   there is no withheld candidate. Replaced by
   `reverting_a_correction_once_stops_it_recurring` (the stronger claim) plus
   `a_revert_still_trains_the_gate_for_other_words` (pinning that BR-77
   short-circuits the repeat of one word, not the gate's cross-word learning).
   The BDD scenarios in `features/autocorrect-gate.feature` moved with them.
   Decided, not patched green: the old test asserted a *mechanism* that BR-77
   supersedes, while its user-visible claim ("stop repeating a fix I keep
   reverting") is now satisfied after one revert instead of eight.

**Consent gating, checked rather than assumed.** `should_suppress` covers BR-26
only. BR-22 (the "learn from what I type" switch) is enforced in the shell:
`observeGate() = learningEnabled && !field.isSensitive()`
(`LearningHandler.kt:57`) guards all three call sites —
`CommitEngine.kt:45`, `:239`, and `emitOutcome`. The new writes inherit that
gate; none was added, moved or widened.

**Why ⚠️ and not ✅:** Task 5 has not been run. Every claim above is a host
claim. Nothing here is evidence the keyboard behaves correctly on a phone
(CLAUDE.md §3.1), and `EARN = 3` remains an unvalidated guess.

## Rollback

Each task is one commit and they are independent in the reverse order they landed. Task 4 alone restores the old behaviour (`git revert` the autocorrect commit) while leaving the crate and the counters in place, harmlessly collecting evidence. No persisted data is destroyed by a revert: the dispute blob simply stops being read. There is no schema migration to undo, which is the main reason §8 chose a separate blob over a version bump.
