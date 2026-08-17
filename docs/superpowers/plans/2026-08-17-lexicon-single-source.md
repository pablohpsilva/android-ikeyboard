# Lexicon provenance + the apostrophe gap — implementation plan

> **For agentic workers:** implement task-by-task, in order. Every task is
> Red → Green → Refactor per `IMPLEMENTATION_PLAN.md` §3.

**Design:** `docs/superpowers/specs/2026-08-17-lexicon-single-source-design.md`
(gated ✅ Pass 3)

**Goal:** Record why the two word lists differ so a deliberate filter is never
again mistaken for rot, and close the one real gap — apostrophe forms are absent
from the bundled lexicons even though the core's own variant machinery reads only
those lexicons.

**Architecture:** No new crate, no new module. One new generator under
`core/tools/`, an asset change it produces, documentation of two existing
curation rules, and tests in the suite that already loads the real assets.

**Tech stack:** Python 3 (stdlib only) for the generator; Rust integration tests;
Gherkin for BDD.

## Global constraints

- **Vocabulary never comes from `freq/`.** `freq/` may supply *candidates*; the
  approval must come from a spelling authority. The admission rule (design §4.2)
  is the only sanctioned relaxation, and it is gated.
- **The two existing filters must not weaken.** lb must still exclude
  German-carried words (`net`, `och`, `mat`, `dat`, `eng`, `ass`) and corpus
  misspellings (`gët`, `nët`, `waat`, `emmer`, `gudd`). These are BR-12 guards.
- Exact additions: **en +46**, **lb +339**. No other word changes in any lexicon.
- `assets/lexicons/` is **not** deleted; `order_lexicons.py` is **not** deleted.
- Tools under `core/tools/` must not mutate the tree via git (fitness check
  `check_tools_do_not_mutate_the_tree`).
- Gates are read-only; generators write. The new tool is a generator with a
  `--check` gate mode.
- ≤ 500 lines/file, ≤ 60 lines/function. Errors are values in Rust library code.
- No AI attribution in commits.

---

### Task 1: BR-80 and the provenance documentation

**Files:**
- Modify: `BUSINESS_REQUIREMENTS.md` (append BR-80 to the requirements table)
- Modify: `core/features/dictionary.feature` (add a `@BR-80` scenario)
- Modify: `core/tools/order_lexicons.py` (module docstring — the two rules)
- Modify: `apps/android/ime-service/src/main/kotlin/com/featherkey/ime/Lexicons.kt`
- Modify: `apps/ios/FeatherKeyKit/BundledLexicon.swift`
- Modify: `NOTICES` (state which list each source backs — it currently names both
  files against both sources without saying which is which)

**Interfaces:** none — documentation and requirements only.

- [ ] **Step 1: Add BR-80** to `BUSINESS_REQUIREMENTS.md`, priority M, tracing
  P-5/OBJ-1, worded per design §5.
- [ ] **Step 2: Add the `@BR-80` scenario** to `core/features/dictionary.feature`:

```gherkin
  @BR-80
  Scenario: A bundled lexicon offers the apostrophe form of a bare stem
    Given the bundled English lexicon is active
    When the user has typed "ive"
    Then the suggestions include "I've"
```

- [ ] **Step 3: Run the traceability gate**

Run: `cd core && python3 tools/bdd_check.py`
Expected: PASS — BR-80 is mapped. (It fails if the scenario tag and the BRD
disagree, which is the point of doing this first.)

- [ ] **Step 4: Document the two curation rules** in `order_lexicons.py`'s module
  docstring, and in both shell loaders. State plainly: (1) a word carried by a
  bundled companion language is not duplicated (`LanguageBundle`, lb ↔ de/fr/en);
  (2) the lexicon is a spelling authority — `freq/` is a ranking and is not a
  source of vocabulary. Cross-reference this design doc.
- [ ] **Step 5: Commit**

```bash
git add BUSINESS_REQUIREMENTS.md core/features/dictionary.feature \
        core/tools/order_lexicons.py NOTICES \
        apps/android/ime-service/src/main/kotlin/com/featherkey/ime/Lexicons.kt \
        apps/ios/FeatherKeyKit/BundledLexicon.swift
git commit -m "docs(lexicon): record why freq/ and lexicons/ differ (BR-80)"
```

---

### Task 2: The failing tests — Red, before any data changes

Written and **seen to fail** before Task 4 changes a single asset byte. This is
the task that proves the gap is real rather than asserted.

**Files:**
- Modify: `core/crates/featherkey-core/tests/real_lexicons.rs`

**Interfaces:**
- Consumes: `FeatherKeyCore::new(Vec<(String, Vec<String>)>)`,
  `FeatherKeyCore::rank_suggestions(preceding, prefix, device_candidates)`.
  `accent_variants` is private — go through `rank_suggestions`.
- Produces: nothing; a test module.

- [ ] **Step 1: Write the failing tests**

```rust
/// The apostrophe half of `accent_variants`' documented contract
/// (`ive → I've`, `hell → he'll`). The accent half works because accented
/// words ship; these did not, so half the contract was unreachable.
#[test]
fn the_bundled_lexicon_offers_english_contractions() {
    let core = device_core();
    for (typed, want) in [("ive", "I've"), ("dont", "don't"), ("hell", "he'll")] {
        let got = core.rank_suggestions("", typed, vec![]);
        assert!(
            got.iter().any(|c| c.word == want),
            "typing {typed:?} must offer {want:?}; got {:?}",
            got.iter().map(|c| &c.word).collect::<Vec<_>>()
        );
    }
}

/// The Luxembourgish half of the same gap: `d'` forms are the commonest
/// apostrophe construction in the language.
#[test]
fn the_bundled_lexicon_offers_luxembourgish_elisions() {
    let core = device_core();
    let got = core.rank_suggestions("", "deischt", vec![]);
    assert!(
        got.iter().any(|c| c.word == "d'éischt"),
        "typing \"deischt\" must offer \"d'éischt\"; got {:?}",
        got.iter().map(|c| &c.word).collect::<Vec<_>>()
    );
}
```

- [ ] **Step 2: Write the regression guards** — these must pass *now* and must
  still pass at the end. They are what stops Task 4 from re-committing the
  refuted design's error.

```rust
/// Rule 1: a word carried by a bundled companion language is NOT duplicated
/// into lb's lexicon. `LanguageBundle` activates de/fr/en with lb precisely so
/// the core can code-switch to them.
#[test]
fn luxembourgish_does_not_duplicate_words_its_companions_carry() {
    let (_, lb) = lexicon("lb");
    for w in ["net", "och", "mat", "dat", "eng", "ass", "sinn", "kann"] {
        assert!(!lb.iter().any(|x| x == w), "{w} must stay out of lb (rule 1)");
    }
}

/// Rule 2 / BR-12: the lexicon is a spelling authority. `freq/lb.txt` is a web
/// corpus ranking and contains misspellings; none may enter. `gët` is one edit
/// from `gëtt` — the BR-78 pair — so this guard is load-bearing.
#[test]
fn luxembourgish_admits_no_corpus_misspellings() {
    let (_, lb) = lexicon("lb");
    for w in ["gët", "nët", "waat", "emmer", "nemmen", "gudd", "haat", "wees"] {
        assert!(!lb.iter().any(|x| x == w), "{w} is corpus noise (rule 2)");
    }
}

/// The admission rule discriminates: a well-formed elision is admitted, its
/// misspelling is not, and acronyms/proper nouns stay out.
#[test]
fn the_admission_rule_separates_words_from_corpus_noise() {
    let (_, lb) = lexicon("lb");
    let has = |w: &str| lb.iter().any(|x| x == w);
    assert!(has("d'éischt"), "a well-formed elision is admitted");
    assert!(!has("d'eischt"), "its misspelling is not");
    for w in ["d'bgl", "d'qst", "d'angelina", "d'italia"] {
        assert!(!has(w), "{w} is an acronym or a name");
    }
}

/// Every apostrophe word in the **Luxembourgish** lexicon satisfies the
/// derived admission rule: the stem after the elision is itself a lexicon
/// word. Asserted over the whole set, not sampled.
///
/// English is deliberately excluded: its contractions are suppletive
/// (`won't` ← will not) and only 30 of 46 satisfy any stem rule, by
/// coincidence. English ships as an enumerated constant instead, pinned by
/// `english_contractions_are_exactly_the_reviewed_set` below.
#[test]
fn every_luxembourgish_elision_has_an_authorised_stem() {
    let (_, words) = lexicon("lb");
    let set: std::collections::HashSet<&str> = words.iter().map(String::as_str).collect();
    for w in words.iter().filter(|w| w.contains('\'')) {
        let stem = w.split('\'').nth(1).unwrap_or("");
        assert!(
            !stem.is_empty() && set.contains(stem),
            "lb: {w} has no authorised stem — rule 2 breached"
        );
    }
}

/// The English additions are exactly the reviewed 46 — no more, no fewer.
/// An enumerated set is only defensible if it is actually pinned.
#[test]
fn english_contractions_are_exactly_the_reviewed_set() {
    let (_, words) = lexicon("en");
    let mut got: Vec<&str> = words
        .iter()
        .filter(|w| w.contains('\''))
        .map(String::as_str)
        .collect();
    got.sort_unstable();
    let mut want = EXPECTED_EN_CONTRACTIONS.to_vec();
    want.sort_unstable();
    assert_eq!(got, want, "the English contraction set drifted");
}
```

`EXPECTED_EN_CONTRACTIONS` is a `const [&str; 46]` in the test file, listing all
46 literally (design §4.2). It is duplicated from the tool's constant **on
purpose**: a test that imports the value it is checking asserts nothing. This is
the one place in this change where duplication is correct, and it carries a
comment saying so.

```rust
```

- [ ] **Step 3: Run them and SEE THEM FAIL**

Run: `cd core && cargo test -p featherkey-core --test real_lexicons`
Expected: the two "offers" tests FAIL (words absent); `d'éischt` assertion in
`the_admission_rule_separates_words_from_corpus_noise` FAILS; the two rule
guards PASS. **Record the actual output in the task's audit note** — a test that
was never seen red has not been shown to test anything.

- [ ] **Step 4: Commit the red tests**

```bash
git add core/crates/featherkey-core/tests/real_lexicons.rs
git commit -m "test(lexicon): pin the apostrophe gap and both curation rules"
```

---

### Task 3: The derivation tool

**Files:**
- Create: `core/tools/apostrophe_forms.py`
- Create: `core/tools/tests/test_apostrophe_forms.py`

**Interfaces:**
- `ENGLISH_CONTRACTIONS: tuple[str, ...]` — the reviewed 46, literal (design §4.2)
- `candidates(assets, tag) -> list[str]` — apostrophe words from `freq/<tag>.txt`
- `admit(candidates, lexicon) -> list[str]` — the **derived** rule: stem after the
  elision is in `lexicon`, prefix is a real elision prefix. lb only.
- `additions(assets, tag) -> list[str]` — dispatches: `ENGLISH_CONTRACTIONS` for
  `en`, `admit(candidates(...))` bounded to `freq`'s top 12,000 for `lb`
- `violations(assets, tag) -> list[str]` — apostrophe words **already in** the lb
  lexicon whose stem is not authorised (the `--check` gate). Returns `[]` for
  `en`, whose set is enumerated rather than derived, and is pinned by the Rust
  test instead.
- `main(argv)` — `--check` gates; bare run rewrites and reports counts

The two mechanisms stay separate functions with separate names. Merging them
behind one `admit()` would hide that English is enumerated, which is the fact a
reader most needs.

Separate tool, not a branch inside `order_lexicons.py`: that tool orders a set,
this one derives one. One crate/tool, one reason to change.

- [ ] **Step 1: Write the failing unit tests** (`test_apostrophe_forms.py`),
  using small in-memory fixtures — not the real assets, which Task 2 covers:

```python
def test_admits_a_form_whose_stem_is_in_the_lexicon(self):
    self.assertEqual(admit(["d'éischt"], {"éischt"}), ["d'éischt"])

def test_rejects_a_form_whose_stem_is_absent(self):
    self.assertEqual(admit(["d'eischt"], {"éischt"}), [])

def test_rejects_a_form_with_no_stem(self):
    self.assertEqual(admit(["d'", "'"], {"éischt"}), [])

def test_rejects_an_unrecognised_elision_prefix(self):
    self.assertEqual(admit(["rock'n"], {"n"}), [])

def test_preserves_candidate_order(self):
    self.assertEqual(admit(["d'a", "d'b"], {"a", "b"}), ["d'a", "d'b"])

def test_violations_finds_an_unauthorised_apostrophe_word_already_shipped(self):
    self.assertEqual(violations_in({"d'zzz", "abc"}, {"abc"}), ["d'zzz"])

def test_english_is_enumerated_not_derived(self):
    # The stem rule must never be applied to English: only 30 of the 46 real
    # contractions satisfy it, and those by coincidence.
    self.assertEqual(len(ENGLISH_CONTRACTIONS), 46)
    self.assertIn("won't", ENGLISH_CONTRACTIONS)   # suppletive: "wo" is no stem
    self.assertEqual(admit(["won't"], {"wo", "won"}), [])

def test_english_additions_ignore_the_frequency_list(self):
    self.assertEqual(additions_for("en", freq=["zzz'zzz"], lexicon=set()),
                     list(ENGLISH_CONTRACTIONS))
```

- [ ] **Step 2: Run them and SEE THEM FAIL**

Run: `cd core && python3 -m unittest tests.test_apostrophe_forms -v`
Expected: FAIL — `ModuleNotFoundError: No module named 'apostrophe_forms'`.

- [ ] **Step 3: Implement `apostrophe_forms.py`** — stdlib only, no network, in
  the house style of `order_lexicons.py` (module docstring explaining *why*,
  `DEFAULT_ASSETS` resolved from `__file__`, `--check` returning 1 with a report).
  Elision prefixes: `d z l s n t o` for lb, plus the English contraction shape.
  Bound lb additions to candidates within `freq`'s top 12,000 (design §4.2).
- [ ] **Step 4: Run the tests to green**

Run: `cd core && python3 -m unittest tests.test_apostrophe_forms -v`
Expected: all PASS.

- [ ] **Step 5: Commit**

```bash
git add core/tools/apostrophe_forms.py core/tools/tests/test_apostrophe_forms.py
git commit -m "feat(tools): derive apostrophe forms from an authorised stem"
```

---

### Task 4: Apply it — the asset change

**Files:**
- Modify: `apps/android/ime-service/src/main/assets/lexicons/en.txt` (+46)
- Modify: `apps/android/ime-service/src/main/assets/lexicons/lb.txt` (+339)

- [ ] **Step 1: Generate**

```bash
python3 core/tools/apostrophe_forms.py
python3 core/tools/order_lexicons.py     # re-order the enlarged sets
```

- [ ] **Step 2: Assert the change is exactly the reviewed one**

```bash
git diff --numstat apps/android/ime-service/src/main/assets/lexicons/
```
Expected: `en.txt` +46/−0 lines beyond reordering, `lb.txt` +339/−0. Verify the
**set** delta (not the line delta, which reordering inflates):

```bash
python3 - <<'PY'
import subprocess
for tag, want in (("en", 46), ("lb", 339)):
    p = f"apps/android/ime-service/src/main/assets/lexicons/{tag}.txt"
    old = set(subprocess.run(["git","show",f"HEAD:{p}"],capture_output=True,text=True).stdout.split())
    new = set(open(p,encoding="utf-8").read().split())
    added, removed = new - old, old - new
    print(tag, "added", len(added), "removed", len(removed))
    assert len(added) == want and not removed, (tag, sorted(added)[:10], sorted(removed)[:10])
print("set delta is exactly as designed")
PY
```

- [ ] **Step 3: Run Task 2's tests — they must now be GREEN**

Run: `cd core && cargo test -p featherkey-core --test real_lexicons`
Expected: all PASS, including the two rule guards that were green before. If a
guard has gone red, the tool has re-committed the refuted design's error — stop
and fix the tool, never the guard.

- [ ] **Step 4: Full workspace test**

Run: `cd core && cargo test --workspace`
Expected: PASS. Watch specifically for autocorrect tests: a larger lexicon
changes the fuzzy candidate set, and BR-12's no-clobber behaviour is what would
notice.

- [ ] **Step 5: Commit**

```bash
git add apps/android/ime-service/src/main/assets/lexicons/en.txt \
        apps/android/ime-service/src/main/assets/lexicons/lb.txt
git commit -m "fix(lexicon): ship the apostrophe forms the variant machinery reads"
```

---

### Task 5: Wire the gate, regenerate the index, run every gate

**Files:**
- Modify: `core/tools/ci-local.sh` (add `apostrophe_forms.py --check`)
- Modify: `.github/workflows/ci.yml` (same step, beside `order_lexicons`)
- Modify: `CODEMAP.md` (regenerated, never hand-edited)

- [ ] **Step 1: Add the gate step** next to the existing `order_lexicons --check`
  in both files, with a comment saying what it protects.
- [ ] **Step 2: Verify the workflow is still valid**

Run: `cd core && python3 tools/workflow_check.py`
Expected: PASS. (An invalid workflow means no CI runs at all, with no red X.)

- [ ] **Step 3: Regenerate the code index**

Run: `python3 core/tools/codemap.py`

- [ ] **Step 4: Run the full gate sequence on a quiescent tree**

Run: `bash core/tools/ci-local.sh`
Expected: `ALL GATES PASSED`.
**Nothing may follow this command on the same line** — a trailing `echo` reports
its own exit code and has hidden four real failures in this repo before. Commit
first so the tree-fingerprint postcondition has nothing to flag.

- [ ] **Step 5: Commit**

```bash
git add core/tools/ci-local.sh .github/workflows/ci.yml CODEMAP.md
git commit -m "build(lexicon): gate the apostrophe admission rule"
```

---

### Task 6: Device verification — behavioural, against the right IME

Per `CLAUDE.md` §3.1. A screenshot is not evidence; `mInputShown` is not evidence.

- [ ] **Step 1: Rebuild the native libs**, then the release APK. Fresh bindings
  over a stale `.so` passes every host gate and presents as a dead keyboard.
- [ ] **Step 2: Identity + liveness**

Run: `bash apps/android/tools/verify-on-device.sh`
Expected: exit 0, `current IME is the one under test`.

- [ ] **Step 3: The behavioural check that can only pass via the core.** In an
  **English password field** (BR-26 suppresses the device-dictionary post-step
  there, so the OS spell checker cannot supply the answer), type `dont` and
  confirm `don't` is offered. That field is the discriminator: a pass proves the
  bundled path works, which is the entire point of the change.
- [ ] **Step 4: The Luxembourgish check.** Type `deischt`; confirm `d'éischt` is
  offered.
- [ ] **Step 5: The regression check.** Swipe `geet` in an lb field and confirm it
  still commits `geet` — BR-78 shipped this week and `gët` lives one edit away in
  the corpus this change drew candidates from.
- [ ] **Step 6: Report honestly.** If a step did not run, say so. "Unverified on
  device" is an acceptable outcome; implying verification is not.

---

## Rollback

Each task is one commit. Task 4 is the only one that changes behaviour: revert
that single commit and the lexicons return to their shipped state with the tool,
tests and documentation intact. The regression guards in Task 2 stay valid either
way — they describe rules that predate this work.

## Audit log

### Pass 1 — 🚧 Incomplete → fixed in the same pass

**Gap found: the design's admission rule does not work for English, and the
plan's own invariant test hid it.**

Auditing Task 2's `every_apostrophe_word_has_an_authorised_stem` against the real
assets showed two faults compounding:

1. Design §4.2 stated a single stem-based admission rule covering both languages.
   Measured: **only 30 of English's 46 contractions satisfy it**, and those pass
   by coincidence — `don`, `won`, `can` happen to be English words, while `isn`,
   `aren`, `wasn`, `doesn` are not. English contractions are suppletive
   (`won't` ← *will not*); they are not derivable from a stem at all.
2. The test written to enforce that rule contained
   `!stem.is_empty() && set.contains(stem) || tag == "en"`. Rust precedence makes
   that `(… && …) || (tag == "en")`, so the English half **passed
   unconditionally**. A test that cannot fail for half its input, asserting a
   rule that does not hold for that half — it would have gone green and been
   cited as evidence.

**Changed.** Design §4.2 now declares two explicitly separate mechanisms (lb
derived by stem; en enumerated) with the 30/46 measurement as the stated reason,
and notes the capital-`I` wrinkle the enumeration sidesteps. Plan Task 2 splits
the invariant into `every_luxembourgish_elision_has_an_authorised_stem` (lb only,
no escape hatch) plus `english_contractions_are_exactly_the_reviewed_set`, which
pins all 46 against a literal `const` deliberately duplicated from the tool —
with a comment explaining that a test importing the value it checks asserts
nothing. Task 3's interface splits `admit` (lb) from `ENGLISH_CONTRACTIONS`
(enumerated) and adds two unit tests asserting English is *not* derived.

**Method note.** Both faults came from the same impulse the design's Pass 1
already recorded — reaching for one unifying rule over data that has two. The
`|| tag == "en"` was written precisely because the rule did not fit, and it
disguised the misfit instead of reporting it.

### Pass 2 — ✅ Complete and verified (plan phase)

**Design coverage.** §4.1 (document the rules) → Task 1. §4.2 (both admission
mechanisms) → Tasks 3–4. §6's test table → Task 2, row for row, plus the two
split invariants. Gates → Task 5. Device §6 → Task 6. §4.3 (iOS parity) is
carried as design §7.3, not silently dropped.

**TDD order.** Task 2 writes the failing tests and requires their red output be
recorded, before Task 4 changes an asset byte. Task 3 fails its unit tests on
`ModuleNotFoundError` before the tool exists.

**Placeholder scan.** No "TBD", no "handle edge cases", no "similar to Task N".
Every code step carries the actual code; every run step carries the exact command
and expected result.

**Consistency.** `admit`, `candidates`, `additions`, `violations`,
`ENGLISH_CONTRACTIONS` are used with the same signatures in Tasks 3 and 4.
`lexicon(tag)` in Task 2 is the helper that already exists in
`real_lexicons.rs:34`, not a new one.

**Not verified.** Nothing has been executed — this is the plan phase. The `+46` /
`+339` counts come from the design's measurement and are re-asserted by Task 4
Step 2 rather than trusted.

**Verdict:** ✅ plan complete and verified. Proceed to build.

### Pass 3 — ⚠️ Build complete and host-verified; UNVERIFIED ON DEVICE

**Evidence, per task.**

| Task | Commit | Evidence |
|---|---|---|
| 1 docs + BR-80 | `408f5d0` | `bdd_check.py`: *33 feature files traceable — all scenarios @BR-tagged* |
| 2 red tests | `7b53b68` | **seen red**: `8 passed; 4 failed` — `typing "ive" must offer "I've"; got ["ive","ivete"]`, `typing "deischt" … got []`, contraction set `left: []`, `a well-formed elision is admitted` |
| 3 the tool | `1a72653` | 19 new unit tests pass; red first on `ModuleNotFoundError`; fitness OK; 253 lines |
| 4 assets | `524dda8` | en 11,818→11,864 (+46, −0); lb 12,000→12,338 (+338, −0); `real_lexicons` **12 passed, 0 failed**; workspace **875 passed, 0 failed** |
| 5 CI gate | `6096ba7` | `workflow_check`: 2 files valid; new gate green; `codemap --check` unchanged |
| 6 device | — | **not run — no device connected** |

**Full gate:** `bash core/tools/ci-local.sh` → `ALL GATES PASSED`, on a quiescent
tree, nothing following it on the command line. Coverage **99.16% line** (gate
≥ 99%). Tree postcondition OK.

**Deviations from the plan, recorded rather than silent.**

1. **lb gained 338, not the planned 339.** `d'mannst` was already shipped, so the
   design's count double-counted it. The plan's Step 2 assertion caught this by
   failing, which is what it was for; the expected value was corrected to the
   measured one only after confirming the cause.
2. **The grandfather list is two words, not three.** Task 2 was written assuming
   all three pre-existing `d'` forms were unauthorised. Running it showed
   `d'mannst`'s stem *is* in the lexicon; only `d'or` and `d'union` (French
   stems) need the exemption. Narrowing it made the exemption smaller, and
   `the_grandfathered_elisions_are_exactly_these_two` now closes the list so it
   cannot grow quietly.
3. **An unplanned rustfmt commit** (`577a2a6`). `ci-local` failed its first run on
   formatting alone; no logic changed.
4. **The `.so` was not rebuilt.** `git diff --name-only master...HEAD -- core/crates/*/src/`
   is empty — no Rust library code changed, only tests and tools — so the master
   libs remain correct. Verified the built APK carries the new data instead:
   46 apostrophe words in `assets/lexicons/en.txt`, 341 in `lb.txt`, with
   `I've`, `don't`, `he'll` present.

**What is NOT verified.** Task 6 in full. `adb devices` reports none attached, so
`verify-on-device.sh` did not run, no IME identity was asserted, and nothing was
typed. The password-field check — the discriminating one, because BR-26
suppresses the device-dictionary post-step there so only the bundled path can
supply `don't` — is outstanding. **No claim is made that this works on a phone.**

**Verdict:** ⚠️ Done, host-verified, **unverified on device**.

### Pass 4 — ✅ Complete and verified, on device

Task 6 ran. It failed first, found a second defect, and passed after fixing it.

**Task 6 as written was wrong.** Its discriminating check — type `dont` in a
password field, where BR-26 suppresses the device post-step — cannot work:
BR-26 suppresses the **entire strip** in a sensitive field
(`rankForStrip` returns empty), so nothing is offered either way. Replaced with a
better discriminator that needs no password field: **Luxembourgish**. Android
ships no lb spell checker, so `d'éischt` can only come from the bundled lexicon.

**Round 1 — the data fix, verified; a second defect found.**

| Check | Result |
|---|---|
| `verify-on-device.sh` | PASSED (IME identity + live input path) |
| type `deischt` → `d'éischt` | ✅ `discutir \| discute \| d'éischt` — proves new data reached the core |
| type `dont` → `don't` | ❌ `font \| Sony \| dono` |
| type `ive` → `I've` | ❌ `vive \| IgE \| ice` |
| **control:** type `hel` | ❌ `gel \| bel \| Helena` — no `hello`/`help`, which predate this change |

The control is what made the finding safe: English lexicon words were suppressed
generally, so the failure was **not** caused by this task. Two wrong hypotheses
were tested and discarded before instrumenting — case (`Dont` vs `dont`; the core
handles both, now pinned by a test) and en not being active (`thr` → `through`
proved it is). Root cause then came from one instrumented run, not from more
guessing. Full analysis in design §8.

**Round 2 — after the ranking fix** (`99f9498`), same build, no instrumentation
(`grep -c FKStrip` = 0):

| Typed | Strip | |
|---|---|---|
| `dont` | `font \| **don't** \| Sony` | ✅ |
| `ive` | `vive \| **I've** \| IgE` | ✅ |
| `hell` | `gelo \| **he'll** \| help` | ✅ — and `help`, a lexicon word, surfaces too |
| `deischt` | `discutir \| **d'éischt** \| discute` | ✅ promoted from slot 3 to 2 |
| `verify-on-device.sh` | PASSED | ✅ |

**Host evidence for the fix.** Reproduced before fixing: the test asserted
`don't` at index ≤ 1 and failed with
`was Some(5) in ["font","Sony","dono","Rony","fonte","don't",…]` — byte-identical
to the device log. It only reproduces with pt momentum warmed; on a cold core the
bug is invisible, which is why every existing test missed it. Kotlin twin: 2 new
tests seen red (`24 tests completed, 2 failed`), then `tests="25" skipped="0"
failures="0"` read from the JUnit XML rather than trusting `BUILD SUCCESSFUL`.

`bash core/tools/ci-local.sh` → `ALL GATES PASSED`; coverage 99.16% line.

**A test of mine was wrong, not the code.** `a_promoted_variant_is_moved_rather_
than_duplicated` first asserted promotion for a variant at index 3 with `cap = 4`
— which is *visible*, so leaving it alone was correct. Fixed the expectation, and
added `a_variant_inside_the_visible_window_is_left_where_it_is` to pin that
direction explicitly.

**Not verified.** The swipe regression check (swipe `geet`, expect `geet`). Blind
adb swipes are unreliable in this repo, so it needs a real finger. `gët` remains
absent from the lexicon — asserted by
`luxembourgish_admits_no_corpus_misspellings` — so the BR-78 pair is unchanged by
this work, but the end-to-end gesture path is unconfirmed.

**Verdict:** ✅ Complete and verified on device, with one named exception above.

### Pass 5 — 🚧 Pass 4's device verdict was WRONG: stale `.so`. Re-verified.

**Pass 4 claimed the ranking fix was verified on device. Half of it was not on the
device at all.**

The fix has two halves — `rank.rs::guarantee_fold_variant` (Rust, ships inside
`libfeatherkey_core.so`) and `TypingRules.withGuaranteedVariant` (Kotlin). Gradle
only *packages* the `.so`; it never rebuilds it. Timestamps:

| Artifact | Time |
|---|---|
| `libfeatherkey_core.so` (all three ABIs) | **08:27** — built from `master`, before any of this work |
| `rank.rs` edited | 11:41 |
| APK built and installed | 11:48 |

So the 11:48 APK carried a `.so` predating the Rust fix by three hours. Every
Pass 4 screenshot was produced by the **Kotlin half alone** — the OS spell checker
supplied `don't/en` as a device variant (it is in the logged `dev=[…]` list) and
Kotlin promoted it. The Rust half was untested.

Task 6 Step 1 says "Rebuild the native libs, then the release APK". It was
skipped on the reasoning recorded in Pass 3 deviation 4 — *"no Rust library code
changed, only tests and tools"* — which was true **then** and stopped being true
the moment the ranking fix was written. The deviation was never revisited.

**Corrected and re-verified.** `.so` rebuilt (arm64 1,972,144 → **1,972,856**
bytes — the size change is itself evidence the code differs), APK rebuilt, the
embedded `.so` confirmed byte-count-identical to the rebuild, installed 11:56.

| Check | Result |
|---|---|
| `verify-on-device.sh` | PASSED |
| type `dont` | `font \| **don't** \| Sony` ✅ |
| type `deischt` | `discutir \| **d'éischt** \| discute` ✅ |
| uniffi / checksum / `UnsatisfiedLink` / fatal in logcat | **0** |
| `FKStrip` instrumentation lines | **0** |

The outcome is unchanged — but it is now evidenced for the build that is actually
installed, which the previous verdict was not.

**The lesson, stated so it is not re-learned.** "No Rust source changed" is a
claim with a shelf life of exactly one commit. The check that would have caught
it is mechanical and cheap: compare the `.so` mtime against
`git log -1 --format=%cd -- core/crates` before *every* device claim, rather than
reasoning about what changed since the last rebuild.

**Verdict:** ✅ Complete and verified on device — against the installed binary,
with the swipe-gesture exception from Pass 4 still outstanding.
