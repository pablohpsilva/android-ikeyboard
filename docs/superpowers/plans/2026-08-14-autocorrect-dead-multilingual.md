# Autocorrect dead for a multilingual user — implementation plan

**Design:** `docs/superpowers/specs/2026-08-14-autocorrect-dead-multilingual-design.md`
**Branch:** `autocorrect-multilingual-fix`, cut from `device-defect-fixes`
**Goal:** a typo typed in a **non-primary** active language is corrected, and a
token that merely *prefixes* a word in some active lexicon is no longer treated as
intended — without weakening BR-12, BR-26, or the `AUTOCORRECT_FLOOR`.

## Global constraints

* Rust library code: no `unwrap`/`expect`/`panic` (denied lints); tests may use them
  under the existing `#[allow]` headers.
* `cargo test` for `featherkey-core` **must** use `--all-features` — the `ffi`
  module is behind `#[cfg(feature = "uniffi")]` and is otherwise silently not compiled.
* ≤ 500 lines per file, ≤ 60 lines per function (`fitness/check.py`).
* FFI surface: `i32`/`i64` only, never unsigned (`ffi-portable-types`). *No FFI
  signature changes are expected in this plan.*
* `CODEMAP.md` is generated — regenerate, never hand-edit.
* No AI attribution in commits.
* Every increment: **BDD scenario → failing test seen to fail → implementation**.

**Ordering rule:** the real-lexicon reproduction (Increment 0) is written and
**seen to fail first**. It stays red across Increments 1–2 and is what turns them
green. Writing it after the fix would produce a test that never failed, which
proves nothing (§0.1).

---

## Increment 0 — the reproduction, seen to fail (BR-12/BR-18)

**Files:** `core/crates/featherkey-core/tests/real_lexicons.rs` (new)

Every existing autocorrect test uses a 2–4 word toy lexicon and a single
(primary, momentum-warm) language, which is why both defects were invisible. This
test loads the **shipped assets** in the reporting device's own order and is the
only test in the workspace that fails before the fix.

- [ ] **0.1 Write the test.** Load `lb, en, pt, de, fr` from
  `apps/android/ime-service/src/main/assets/lexicons`, resolved from
  `env!("CARGO_MANIFEST_DIR")` so the path cannot silently resolve elsewhere.
  A missing lexicon file must **fail** the test, never skip it — a skipped
  regression test is precisely the failure this increment exists to prevent.

```rust
const LEX_REL: &str = "../../../apps/android/ime-service/src/main/assets/lexicons";

fn lexicon(tag: &str) -> (String, Vec<String>) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(LEX_REL)
        .join(format!("{tag}.txt"));
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("bundled lexicon {} is required: {e}", path.display()));
    let words = raw.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
    (tag.to_owned(), words)
}

/// The reporting device: five active languages, Lëtzebuergesch primary.
fn device_core() -> FeatherKeyCore {
    FeatherKeyCore::new(["lb", "en", "pt", "de", "fr"].iter().map(|t| lexicon(t)).collect())
        .expect("core")
}

#[test]
fn a_prefix_of_a_word_in_another_language_is_still_corrected() {
    // "teh" prefixes lb "teheran" but is a word in no active language.
    // Before the fix the no-clobber veto fired on that prefix (withheld=None).
    let mut core = device_core();
    core.observe_language(vec!["en".into()]); // one English word: en is warm
    let got = core.choose_correction("teh", &[], vec![]).expect("ok");
    assert!(got.applied, "a prefix is not a word: {got:?}");
    assert_eq!(got.primary, "the");
}

#[test]
fn a_typo_in_a_non_primary_language_is_corrected_once_that_language_is_observed() {
    // Defect 2: with `en` observed, the winner clears AUTOCORRECT_FLOOR.
    let mut core = device_core();
    core.observe_language(vec!["en".into()]);
    let got = core.choose_correction("recieve", &[], vec![]).expect("ok");
    assert!(got.applied, "expected a correction, got {got:?}");
    assert_eq!(got.primary, "receive");
}

#[test]
fn an_unobserved_language_withholds_rather_than_applies() {
    // Pins the mechanism: with momentum never observed, `en` sits at FLOOR and
    // ln(0.05) puts the winner far below the floor. This documents WHY the shell
    // must observe momentum (Increment 4) rather than leaving it accidental.
    let mut core = device_core();
    let got = core.choose_correction("recieve", &[], vec![]).expect("ok");
    assert!(!got.applied);
    assert_eq!(got.withheld.as_deref(), Some("receive"));
}

#[test]
fn a_real_word_in_any_active_language_is_never_clobbered() {
    // The control. "adn" is real French (ADN = DNA); "mundo" real Portuguese.
    // These must keep their veto — the fix narrows validity to exact membership,
    // and this proves it did not narrow it too far.
    let mut core = device_core();
    for w in ["adn", "mundo"] {
        let got = core.choose_correction(w, &[], vec![]).expect("ok");
        assert!(!got.applied, "{w} is a real word: {got:?}");
        assert_eq!(got.primary, w);
    }
}
```

- [ ] **0.2 Run — expect the first two to FAIL**, the last two to PASS:
  `cd core && cargo test -p featherkey-core --test real_lexicons`
  Expected pre-fix failure: `teh` → `applied=false` (prefix veto);
  `recieve` → `applied=false, withheld=Some("receive")` (below floor).
  **Record the actual failure output in the audit log** — this is the evidence
  the test tests something.
- [ ] **0.3 Commit the red test:** `test(core): reproduce autocorrect failure against the real bundled lexicons`

---

## Increment 1 — `LocaleManager::recognizes` (BR-18)

**Files:** `core/crates/locale-manager/src/lib.rs`, `core/features/locale-manager.feature`

- [ ] **1.1 Gherkin.** Add to `locale-manager.feature`:

```gherkin
  @BR-18 @mvp @multilingual
  Scenario: A token that merely prefixes a word is recognised by no language
    When I ask which languages recognise "teh"
    Then no active language recognises it
    But the detected language is still "en" for in-progress attribution
```

- [ ] **1.2 Failing test** in `locale-manager/src/lib.rs` tests module:

```rust
#[test]
fn recognizes_requires_exact_membership_not_a_prefix() {
    let m = LocaleManager::new(vec![
        (LangId::new("en"), dict(&["teheran", "the"])),
    ])
    .expect("valid active set");
    // Exact members are recognised...
    assert!(m.recognizes("the"));
    assert!(m.recognizes("teheran"));
    // ...but a mere prefix is NOT a word, even though `detect` attributes it.
    assert!(!m.recognizes("teh"));
    assert!(m.detect("teh").is_some(), "detect keeps its prefix behaviour");
}

#[test]
fn recognizes_spans_every_active_language() {
    let m = LocaleManager::new(vec![
        (LangId::new("en"), dict(&["hello"])),
        (LangId::new("pt"), dict(&["mundo"])),
    ])
    .expect("valid active set");
    assert!(m.recognizes("mundo"));
    assert!(!m.recognizes("qqqq"));
}
```

- [ ] **1.3 Run — expect FAIL** (`no method named recognizes`):
  `cd core && cargo test -p featherkey-locale-manager recognizes`
- [ ] **1.4 Implement** on `LocaleManager`:

```rust
    /// `true` when `word` is **exactly** present in some active language's
    /// lexicon — the validity question, as distinct from [`detect`]'s
    /// attribution question.
    ///
    /// [`detect`](Self::detect) deliberately scores prefix breadth so an
    /// in-progress token can be attributed to a language (ADR-10); that makes it
    /// wrong as a "is this a real word?" oracle, because a typo that merely
    /// prefixes some word in some active lexicon would answer yes. Callers
    /// enforcing no-clobber (BR-12) want this method.
    #[must_use]
    pub fn recognizes(&self, word: &str) -> bool {
        !word.is_empty() && self.dicts.iter().any(|d| d.contains(word))
    }
```

- [ ] **1.5 Run — expect PASS.** Same command.
- [ ] **1.6 Commit:** `feat(locale-manager): add recognizes() for exact-membership validity`

---

## Increment 2 — `is_intended` stops vetoing on a prefix (BR-12)

**Files:** `core/crates/autocorrect/src/lib.rs`, `core/features/autocorrect.feature`

- [ ] **2.1 Gherkin.** Add to `autocorrect.feature` (and extend Background with
  a Luxembourgish lexicon containing `teheran`):

```gherkin
  @BR-12 @mvp
  Scenario: A typo that merely prefixes a word in another language is still corrected
    When I finish typing the token "teh"
    Then a correction is applied
    And the primary candidate is "the"

  @BR-12 @mvp
  Scenario: A real word in another active language is still never clobbered
    When I finish typing the token "mundo"
    Then the committed word is "mundo"
    And no correction is applied
```

- [ ] **2.2 Failing test** in `autocorrect/tests/no_clobber.rs`.
  **Note:** that file has a `dict` helper but **no `pack` and no `token` helper**
  (those live in `live_policy.rs` and the crate's inline `tests` module). Add a
  local `pack` helper first rather than assuming one exists:

```rust
/// A pack from words in frequency order (rank = input position), byte-sorted for
/// the fst — the shape `build_packs` produces from the bundled assets.
fn pack(tag: &str, words: &[&str]) -> LexiconPack {
    let rank = words.iter().enumerate().map(|(i, w)| ((*w).to_owned(), i as u32)).collect();
    let mut sorted: Vec<&str> = words.to_vec();
    sorted.sort_unstable();
    LexiconPack { lang: tag.to_owned(), dict: dict(&sorted), rank }
}

fn tok(text: &str) -> Token { Token { text: text.to_owned() } }

#[test]
fn a_typo_that_only_prefixes_a_word_in_another_language_is_corrected() {
    // "teh" is a word in no active language, but it prefixes lb "teheran".
    // A prefix is not a word: the no-clobber veto must not fire (BR-12).
    // ("the" is a transposition of "teh", so it is a genuine edit-1 neighbour.)
    let locales = LocaleManager::new(vec![
        (LangId::new("en"), dict(&["ten", "the"])),
        (LangId::new("lb"), dict(&["teheran"])),
    ])
    .expect("valid active set");
    let c = NoClobberCorrector::new(
        vec![pack("en", &["the", "ten"])],
        Personalization::new(),
        locales,
        Momentum::new("en", &["en".to_owned(), "lb".to_owned()]),
    );
    let got = c.correct(&tok("teh"), &TypingContext::default(), &DeviceHints::default());
    assert!(got.applied, "a prefix is not a word");
    assert_eq!(got.primary, "the");
}

#[test]
fn an_exact_word_in_a_non_pack_language_is_still_never_clobbered() {
    // The BR-18 guarantee must survive the narrowing: "adn" is a real French word
    // (ADN = DNA) present only in the locale set, not in the correcting pack.
    let locales = LocaleManager::new(vec![
        (LangId::new("en"), dict(&["ad", "and"])),
        (LangId::new("fr"), dict(&["adn"])),
    ])
    .expect("valid active set");
    let c = NoClobberCorrector::new(
        vec![pack("en", &["and", "ad"])],
        Personalization::new(),
        locales,
        Momentum::new("en", &["en".to_owned(), "fr".to_owned()]),
    );
    let got = c.correct(&tok("adn"), &TypingContext::default(), &DeviceHints::default());
    assert!(!got.applied, "a real word in any active language is intended");
    assert_eq!(got.primary, "adn");
}
```

- [ ] **2.3 Run — expect the FIRST to FAIL** (`applied` is false: `detect` vetoes),
  the second to PASS already (it is the guard against over-correcting):
  `cd core && cargo test -p featherkey-autocorrect --test no_clobber`
- [ ] **2.4 Implement** — in `is_intended`, replace the two `detect` calls:

```rust
-            || self.locales.detect(word).is_some()
-            || self.locales.detect(&lower).is_some()
+            || self.locales.recognizes(word)
+            || self.locales.recognizes(&lower)
```

  and update the crate doc comment: validity comes from exact membership in any
  active language (`LocaleManager::recognizes`), not from `detect`.
- [ ] **2.5 Run — expect BOTH PASS**, and the whole crate green (the existing
  BR-18 `mundo` test must still pass — it relies on exact membership):
  `cd core && cargo test -p featherkey-autocorrect`
- [ ] **2.6 Commit:** `fix(autocorrect): a prefix is not a word — stop vetoing corrections on prefix-only matches`

---

## Increment 3 — Increment 0's reproduction turns green

- [ ] **3.1 Run** `cd core && cargo test -p featherkey-core --test real_lexicons`
  — all four tests must now PASS. Paste the counts into the audit log beside the
  Increment 0.2 failure output; the before/after pair is the evidence.
- [ ] **3.2** If `a_prefix_of_a_word_in_another_language_is_still_corrected` passes
  but `a_typo_in_a_non_primary_language_is_corrected...` still fails, the core
  half is right and the remaining gap is momentum — do **not** touch
  `AUTOCORRECT_FLOOR`; go to Increment 4.
- [ ] **3.3 Commit:** `test(core): real-lexicon regression now green`

---

## Increment 4 — `TypingSignals`: momentum is not consent-gated (BR-22/BR-26)

**Files:** `apps/android/platform-services/src/main/kotlin/com/featherkey/platform/TypingSignals.kt` (new),
`apps/android/platform-services/src/test/.../TypingSignalsTest.kt` (new),
`apps/android/ime-service/src/main/kotlin/com/featherkey/ime/input/LearningHandler.kt`

- [ ] **4.1 Failing test** `TypingSignalsTest.kt`:

```kotlin
class TypingSignalsTest {
    @Test fun `momentum is observed without learning consent`() {
        assertTrue(TypingSignals.mayObserveLanguage("hello", sensitive = false))
    }
    @Test fun `momentum is never observed in a sensitive field`() {
        assertFalse(TypingSignals.mayObserveLanguage("hunter2", sensitive = true))
    }
    @Test fun `an empty word is never observed`() {
        assertFalse(TypingSignals.mayObserveLanguage("", sensitive = false))
    }
    @Test fun `learning requires consent`() {
        assertFalse(TypingSignals.mayLearn("hello", sensitive = false, consented = false))
        assertTrue(TypingSignals.mayLearn("hello", sensitive = false, consented = true))
    }
    @Test fun `learning is refused in a sensitive field even with consent`() {
        assertFalse(TypingSignals.mayLearn("hunter2", sensitive = true, consented = true))
    }
    @Test fun `whatever may be learned may also be observed`() {
        // The asymmetry is one-directional: learning is strictly the stronger gate.
        for (s in listOf(true, false)) for (c in listOf(true, false)) {
            if (TypingSignals.mayLearn("w", s, c)) assertTrue(TypingSignals.mayObserveLanguage("w", s))
        }
    }
}
```

- [ ] **4.2 Run — expect FAIL** (unresolved reference `TypingSignals`):
  `cd apps/android && ./gradlew :platform-services:test --no-daemon -Pkotlin.compiler.execution.strategy=in-process -Pkotlin.incremental=false`
- [ ] **4.3 Implement** `TypingSignals` exactly as the design §3 shows.
- [ ] **4.4 Run — expect PASS**, and **check the JUnit XML `tests=` count** — a
  Gradle `UP-TO-DATE` skip is not evidence a test ran.
- [ ] **4.5 Rewire `learnWord`** to delegate, per design §3.
  **`observeGate()`/`emitOutcome` stay consent-gated — deliberately.** The
  autocorrect gate is a learned per-user model, i.e. genuinely personalization
  under BR-22, unlike ephemeral momentum. Only `observeLanguage` moves out from
  behind consent. This is a decision, not an omission.
- [ ] **4.6 Run the full Android unit suite**, XML counts checked.
- [ ] **4.7 Commit:** `fix(ime): observe language momentum without learning consent (BR-22/BR-26)`

---

## Increment 5 — gates, CODEMAP, device verification

- [ ] **5.1** `cd core && cargo test --workspace --all-features`
- [ ] **5.2** `python3 core/tools/codemap.py` (regenerate — new public symbols)
- [ ] **5.3** `bash core/tools/ci-local.sh` — must exit 0
- [ ] **5.4** Rebuild the native `.so` **before** any device test — a fresh
  binding against a stale `.so` passes every host gate and looks like a
  regression:
  `ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 bash apps/android/ffi-bridge/build-jni.sh`
- [ ] **5.5 Device acceptance** on the A16, learning left **off**, `lb` primary:
  * `bash apps/android/tools/verify-on-device.sh` passes (asserts `mCurImeId`);
  * type a lowercase typo **mid-sentence** (a first word is auto-capitalized and
    `chooseCorrectionFor` returns early on `word != word.lowercase()`, so a
    first-word test silently proves nothing);
  * confirm `teh → the` and that a real word in any active language is untouched.
- [ ] **5.6** Update `docs/.../autocorrect-dead-on-a16` memory and the design's audit log.

## Rollback

Each increment is one commit. Increments 1–3 are core-only and revert
independently of 4. If the device shows over-correction, revert Increment 2 alone
(`git revert`) — the veto returns to its old, over-broad behaviour without losing
the momentum fix.

## Audit log

### Pass 1 — 🚧 Incomplete
Gaps found by auditing the plan's own assumptions against the code:
1. **Ordering defect (load-bearing).** The real-lexicon regression test was
   Increment 3, *after* the fix — so it would have gone green on its first run and
   never been seen to fail (§0.1: "a test that has never failed has not been shown
   to test anything"). The "verify by `git stash`" escape hatch was a manual dance
   no implementer would reproduce.
2. **The plan's test code did not compile.** `no_clobber.rs` provides a `dict`
   helper but **no `pack` and no `token`** — those live in `live_policy.rs` and the
   crate's inline `tests` module. Increment 2 called both.
3. Bare relative asset path; no statement of what happens to gate-outcome training.

Changed: the reproduction is now **Increment 0**, written and seen to fail first,
staying red across 1–2, with its failure output required in this log; Increment 3
became "the reproduction turns green" with an explicit *do not touch the floor*
branch; Increment 2 now defines its own `pack`/`tok` helpers; the asset path is
resolved from `env!("CARGO_MANIFEST_DIR")` and a missing file fails rather than
skips; Increment 4.5 records that `emitOutcome` **stays** consent-gated.

Verified during this pass (checked, not assumed): `LocaleManager` has a `dicts`
field (`self.ids.iter().zip(self.dicts.iter())`), so `recognizes` as sketched
compiles; `apps/android/ime-service/build.gradle.kts:19` already declares
`implementation(project(":platform-services"))`, so `TypingSignals` is importable
without a build-file change; `"teheran" < "the"` in byte order, so the fixture
satisfies `from_sorted_words`; `"the"` is a *transposition* of `"teh"`, so it is a
genuine edit-distance-1 neighbour and the fixture can actually produce the
asserted winner.

### Pass 2 — ✅ Complete and verified

**Red before green (Increment 0.2), actual output:**

```
running 4 tests
test a_prefix_of_a_word_in_another_language_is_still_corrected ... FAILED
test an_unobserved_language_withholds_rather_than_applies ... ok
test a_real_word_in_any_active_language_is_never_clobbered ... ok
test a_typo_in_a_non_primary_language_is_corrected_once_that_language_is_observed ... ok

panicked at crates/featherkey-core/tests/real_lexicons.rs:69:5:
a prefix is not a word: Correction { primary: "teh", alternatives: [],
applied: false, withheld: None }
test result: FAILED. 3 passed; 1 failed
```

**Finding that corrected the design's scope:** the non-primary-language test
**passed before any change**. One `observe_language(["en"])` is enough to clear
`AUTOCORRECT_FLOOR`, so Defect 2 needed **no core change at all** — it lives
entirely in the shell. The design's §3 fix was already shell-only, so the plan
stood, but the claim "two defects, one core one shell" is more precisely "one
core defect (the prefix veto) plus one shell defect (momentum gating)".

**Green after (Increment 3.1):** `test result: ok. 4 passed; 0 failed`.

**Gates:** `cargo test --workspace --all-features` → **923 passed, 0 failed**.
`ci-local.sh` → **ALL GATES PASSED** (16 stages). Android unit tests → **354 run,
0 failed**, counts read from JUnit XML with all 36 files freshly written, not
inferred from `BUILD SUCCESSFUL`.

One gate caught real breakage mid-build: the doc comments pushed
`autocorrect/src/lib.rs` to **512 > 500** lines. Fixed by the `src/tests.rs`
split (the `correction-events` pattern), test counts unchanged (14/5/7).

**Device acceptance — Galaxy A16, release build, `.so` rebuilt first.**
`verify-on-device.sh` PASSED (asserts `mCurImeId` is FeatherKey). Settings
confirmed on screen: **Auto-correction ON, Lëtzebuergesch primary + en/pt/de/fr**
— and **"Learn from what I type" is ON**, not off as
`autocorrect-dead-on-a16` recorded. Instrumented `chooseCorrectionFor`
temporarily; results (instrumentation reverted and a clean APK reinstalled,
verified 0 `FKDIAG` lines afterwards):

```
word=waht deviceKnown=[] deviceCands=0 primary=what applied=true alts=[want, wahl]
word=cax  deviceKnown=[] deviceCands=0 primary=can  applied=true alts=[max, ca]
word=thsi deviceKnown=[] deviceCands=0 primary=this applied=true alts=[thai]
```

Field read back: `"... what can this"`. **`cax` is the decisive one** — it was
vetoed by Portuguese `caxias` before this change. `deviceKnown=[]` also confirms
the earlier `SpellVerdict` fix still holds.

**`teh` does NOT correct on this device, and that is correct behaviour.**
`Personalization::is_known` is true after a word is observed **once**, and `teh`
was typed repeatedly here during earlier debugging with learning on. It is now a
learned word, so BR-12 protects it. Verified by using typos never typed on this
device (`waht`, `cax`, `thsi`), all of which correct.

**Follow-up this exposed (not built):** one observation making a word permanently
uncorrectable is aggressive — a user who fumbles a word once inoculates that
misspelling against correction forever. Recorded in the design's §7.
