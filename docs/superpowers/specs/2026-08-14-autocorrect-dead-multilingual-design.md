# Autocorrect is dead for a multilingual user — design

**Date:** 2026-08-14
**Status:** design
**Requirements closed:** BR-12 (no-clobber), BR-18 (all active languages), BR-22/BR-26 (consent & sensitivity gating); BR-45 served consequentially — `choose_correction` empties `alternatives` on the withheld path, so restoring `applied` restores the alternative-word offer.
**Related:** `docs/superpowers/specs/2026-08-14-three-device-defects-design.md` §3 (the shell half — a lying device spell checker — already fixed in `fa1d38f`)

---

## 1. The problem

On the reporting device (Galaxy A16, five active languages `lb, en, pt, de, fr`
with **Lëtzebuergesch primary**, "Learn from what I type" **off**) autocorrect
has never fired for any typo.

An earlier session fixed one cause (the device spell checker asserting every word
was in its dictionary, starving BR-12's no-clobber policy with a false input) and
recorded a second as open, characterised as *"the core returns `alts=[]` for
every word"*. **That characterisation was wrong**, and the error mattered: it
pointed at candidate generation, which is healthy. The core finds the *correct*
winner and then discards it.

Measured against the real bundled lexicons, in the device's own language order:

```
      xat -> primary=xat      applied=false withheld=Some("at")      alts=[]
      teh -> primary=teh      applied=false withheld=None            alts=[]
  recieve -> primary=recieve  applied=false withheld=Some("receive") alts=[]
    helol -> primary=helol    applied=false withheld=Some("hell")    alts=[]
     thsi -> primary=thsi     applied=false withheld=Some("this")    alts=[]
     waht -> primary=waht     applied=false withheld=Some("what")    alts=[]
      adn -> primary=adn      applied=false withheld=None            alts=[]
      cax -> primary=cax      applied=false withheld=None            alts=[]
```

The same lexicons with **English primary** correct every one of them. So the two
`withheld` signatures are two distinct defects:

* `withheld=Some(w)` — a winner *was* found and the gate refused it → **Defect 2**
* `withheld=None` — the no-clobber veto fired before any candidate → **Defect 1**

---

## 2. Defect 1 — the no-clobber veto fires on a *prefix-only* hit

### What happens

`NoClobberCorrector::is_intended` (`core/crates/autocorrect/src/lib.rs`) decides
"did the user mean this word?" partly by asking:

```rust
|| self.locales.detect(word).is_some()
|| self.locales.detect(&lower).is_some()
```

But `LocaleManager::detect` is a **language-identification** function, not a
validity oracle. Its scorer deliberately counts prefix breadth so an *in-progress*
token can still be attributed to a language (ADR-10):

```rust
fn score(dict: &Dictionary, word: &str) -> u32 {
    let mut score = 0;
    if dict.contains(word) { score += CONTAINS_WEIGHT; }
    score += dict.prefix(word).len() as u32;   // <-- non-zero for a mere prefix
    score
}
```

`detect` returns `Some` for **any** non-zero score. So a typo that merely
*prefixes* some word in *any* of five lexicons is declared intended and is never
corrected. Measured casualties:

| Token | Vetoed by | Verdict |
|---|---|---|
| `teh` | `lb` contains **`teheran`** (prefix only; `fuzzy` finds 0 neighbours in lb) | **defect** |
| `cax` | `pt` contains **`caxias`** (prefix only) | **defect** |
| `adn` | `fr` contains **`adn`** *exactly* (ADN = DNA) | **correct — leave alone** |

`adn` is the control: it proves the exact-membership half of the veto is right
and must be preserved. The bug is only the prefix half.

The false-veto rate grows with the number of active languages and the size of the
lexicons — which is why toy fixtures never saw it (§5).

### Fix

Ask the locale manager the question `is_intended` actually needs: *is this word
exactly present in any active language's lexicon?* Add

```rust
pub fn recognizes(&self, word: &str) -> bool
```

to `LocaleManager` — exact membership in any active lexicon, no prefix term — and
use it in `is_intended` in place of the two `detect` calls.

**Why not simply delete the `detect` calls?** In the composition root they are
already redundant: `build_corrector` builds `locales` from `locale_packs()`, which
returns the *same* dictionaries as `packs`, so the packs loop already covers exact
membership. But `NoClobberCorrector` is a crate with its own contract that permits
`locales ⊇ packs`, and a BR-18 test relies on it
(`a_word_valid_only_in_a_second_active_language_is_not_corrected` builds
`packs=[en]`, `locales=[en, pt]`, and asserts `mundo` survives). Deleting the
calls would silently narrow BR-18. `recognizes` keeps the widening and drops only
the prefix false-positive.

---

## 3. Defect 2 — language momentum is gated behind the *learning-consent* switch

### What happens

The correction winner's confidence is the shared ranker's score:

```rust
score = positional_score(source_rank) + LM_WEIGHT_LANG * ln(momentum.weight_of(lang)) + source_prior
```

and `choose_correction` applies it only when
`winner_confidence + gate.residual >= AUTOCORRECT_FLOOR` (`0.3`).

`Momentum::weight_of` returns `FLOOR = 0.05` for any language never observed. The
arithmetic for `recieve → receive` (an `en` winner, `source_rank = 0`,
`source_prior = 0.2`, sticky bonus `0.5`):

| | weight | `ln(weight)` | total | vs floor `0.3` |
|---|---|---|---|---|
| `en` primary (`FLOOR + HEAD_START` = 1.05) | 1.05 | +0.0488 | **+0.7488** | applies |
| `lb` primary, `en` never observed | 0.05 | −2.9957 | **−2.2957** | withheld |

Both figures were measured, and they match the closed form exactly. The entire
3.044 gap is `ln(1.05) − ln(0.05) = ln(21)`.

This is not merely "cold". The **best achievable** score for a never-observed
language is `0 + ln(0.05) + 0.2 + 0.5 = −2.296`, which is 2.596 below the floor,
while the neural gate's residual is bounded at **±1.5**. The gate can never close
the gap, so autocorrect in a non-primary language is *unreachable*, not slow to
warm.

### Why the language is never observed

`Momentum::observe` is reached from exactly one place in the shell —
`LearningHandler.learnWord` — behind a consent guard:

```kotlin
internal fun FeatherKeyImeService.learnWord(word: String) {
    if (word.isEmpty() || field.isSensitive() || !learningEnabled) return   // <-- returns here
    ...
    runCatching { bridge?.observeLanguage(recognizers) }                     // <-- never reached
```

The reporting device has "Learn from what I type" **off**, so no language is ever
observed and every non-primary language stays pinned at `FLOOR` for the lifetime
of the process.

### Why that gating is wrong

BR-22 is about *collection*: plain-language visibility into **what is collected**
and the ability to withdraw consent. BR-26 is about sensitive fields not being
**learned, stored, or predicted**.

Language momentum is neither collected nor stored. It is a `HashMap<String, f64>`
built fresh in `FeatherKeyCore::new`, decayed on every observation, and absent
from every persistence path — verified: `Momentum` appears in no `persist`,
`restore`, or serde surface in the workspace. It is ephemeral, in-memory typing
context — the same category as "which key was pressed last", not the same category
as a learned word.

Gating it behind the learning switch means **turning off personalization silently
disables autocorrect in every non-primary language**, which no user could predict
from the switch's label and which BR-22 does not ask for.

### Fix

`learnWord` must observe momentum before the consent guard, keeping the
sensitivity guard. But it cannot be tested where it currently lives.

**Testability — the binding constraint.** `learnWord` is an extension on
`FeatherKeyImeService`, an Android service with no host-JVM constructor, and a
grep of `apps/android/*/src/test/` for `learnWord|observeLanguage|learningEnabled`
returns **zero files**: the shell's learning gate has no test at all today. Fixing
it in place would ship the shell half untested, which CLAUDE.md §0.1 forbids.

So the *decision* is extracted from the *plumbing*, exactly as `SpellVerdict` was
extracted from `DeviceDictionary` last session, and as `LanguageBundle`,
`SessionPlan` and `KeyboardLayoutChoice` already are:

```kotlin
// :platform-services — pure, host-testable
object TypingSignals {
    /** Momentum is ephemeral typing context, not collected data: it needs only
     *  the BR-26 sensitivity gate, never the BR-22 consent gate. */
    fun mayObserveLanguage(word: String, sensitive: Boolean): Boolean =
        word.isNotEmpty() && !sensitive

    /** Learning writes what the user typed, so it needs both gates. */
    fun mayLearn(word: String, sensitive: Boolean, consented: Boolean): Boolean =
        mayObserveLanguage(word, sensitive) && consented
}
```

`learnWord` becomes a delegation:

```kotlin
internal fun FeatherKeyImeService.learnWord(word: String) {
    val sensitive = field.isSensitive()
    if (!TypingSignals.mayObserveLanguage(word, sensitive)) return
    val w = word.lowercase()
    val recognizers = (vocab.languagesOf(w) + deviceDict.knownLanguages(w)).toList()
    runCatching { bridge?.observeLanguage(recognizers) }   // ephemeral → BR-26 only
    if (!TypingSignals.mayLearn(word, sensitive, learningEnabled)) return
    ...                                                    // learn + lastWord unchanged
}
```

The two gates are now named, separately testable, and their asymmetry is stated in
one place rather than implied by statement order. `deviceDict.knownLanguages` no
longer needs its own `!sensitive` check because the sensitivity gate is now the
function's precondition — the same protection, hoisted.

Sensitive fields keep the full existing protection: the early return happens
before any observation, so nothing typed into a password field reaches momentum or
the device dictionary. BR-26 is strengthened in scope (it now also gates momentum
explicitly), never weakened.

## 3a. Definition of Done

* `cargo test --workspace --all-features` green (`--all-features` is mandatory:
  `featherkey-core`'s `ffi` module is behind `#[cfg(feature = "uniffi")]` and is
  silently not compiled without it).
* `bash core/tools/ci-local.sh` exits 0 — fitness, BDD traceability, CODEMAP
  freshness, clippy.
* Android unit tests green, with the JUnit XML run count checked (a Gradle
  `UP-TO-DATE` skip is not evidence a test ran).
* A `@BR`-tagged Gherkin scenario per closed requirement.
* The real-lexicon regression test (§5) fails before the change and passes after.
* On device: a lowercase typo typed **mid-sentence** in English with `lb` primary
  and learning **off** is corrected — with `mCurImeId` asserted to be FeatherKey
  (a screenshot or `mInputShown` is not evidence).

---

## 4. Scope — what is deliberately *not* changed

* **`AUTOCORRECT_FLOOR` stays `0.3`.** Lowering a floor to make a build pass is
  exactly the failure mode this repo has recorded before. The floor is not wrong;
  it was being compared against a score depressed by an unrelated defect. With
  momentum observed, real winners score ~0.7 and clear it with margin.
* **`LocaleManager::detect` is unchanged.** Its prefix term is correct *for
  language identification*; only its misuse as a validity oracle is the bug.
* **`xat → at` (not `cat`)** is left alone. `at` genuinely outranks `cat` in the
  bundled English frequency order, so this is ranking quality, not the reported
  defect, and changing it is out of scope.
* **`adn` continues to be left alone** — a real French word.

## 5. Why the gates did not catch this

Every autocorrect and correction test in the workspace builds toy lexicons of two
to four words (`pack("en", &["cat", "dog", "hat", "bat"])`), and almost all use a
single language, which is therefore always primary and always momentum-warm. No
test anywhere loads the bundled lexicons, and none exercises a winner in a
**non-primary** language. Both defects are invisible at that scale: a 4-word
lexicon has almost no prefixes to false-veto on, and a single-language fixture
never has an unobserved winner.

The build phase therefore adds a **real-lexicon regression test** that loads the
shipped assets in the reporting device's own language order. It is the only test
that would have failed before this change, and it is what stops the next
recurrence.

## 6. Alternatives rejected

| Alternative | Why rejected |
|---|---|
| Lower `AUTOCORRECT_FLOOR` to ~−2.5 | Treats the symptom, and would apply near-zero-confidence corrections in the *primary* language too — precisely the BR-12 clobbering the floor exists to prevent. |
| Normalise `winner_confidence` into `[0,1]` before the floor | A real improvement to the gate's conditioning, but a behaviour change to every correction decision and to the trained gate's meaning. Out of scope for a defect fix; recorded as follow-up. |
| Seed every active language at `FLOOR + HEAD_START` | Destroys momentum's purpose — every language would start equally hot and per-word detection would lose its bias toward what the user is actually writing. |
| Give momentum its own consent switch | No requirement asks for it, and it is not collected data. Speculative (KISS). |
| Drop the `detect` calls from `is_intended` | Silently narrows BR-18 for any caller with `locales ⊇ packs`, and breaks an existing BR-18 test. |

## 7. Follow-ups (recorded, not built)

1. **Gate conditioning:** `AUTOCORRECT_FLOOR` is an absolute threshold compared
   against a score containing an unbounded `ln(weight)` term whose range across
   plausible states is ~3 units — wider than the gate's own ±1.5 residual
   authority. Normalising the confidence would make the floor mean the same thing
   in every language state.
2. **Momentum decay on unrecognised words:** `observe(&[])` decays every language
   and bumps none, so a long run of names/typos drifts all languages toward
   `FLOOR`. Bounded in practice by ordinary prose, but it is the same mechanism as
   Defect 2 and deserves a floor-holding rule.
3. **Lexicon hygiene:** `lb` carries `teheran` and `pt` carries `caxias` as
   lowercase common words. Proper nouns in the common-word lexicons cost both
   correction quality and language detection.
4. **A word becomes permanently uncorrectable after ONE observation.**
   `Personalization::is_known` is `frequencies.contains_key(word) || whitelist`,
   and `observe` inserts on the first sighting — so with learning on, typing a
   misspelling once makes BR-12 protect it forever. Found on device: `teh` will
   not correct on the reporting phone because it was typed during earlier
   debugging, while `waht`/`cax`/`thsi` (never typed there) all correct. This is
   BR-12 behaving as specified, but the threshold means a single fumble
   inoculates a typo against the very feature meant to fix it. Worth a
   count threshold, or excluding words that were immediately corrected/deleted.
   Deliberately **not** changed here: it is a policy question, not a defect in
   the reported fault.

## 8. Audit log

### Pass 1 — 🚧 Incomplete
Gaps: the Defect 2 fix called an invented `observeLanguageOf(word)` with no home
and no test — `learnWord` is an extension on an Android service and
`grep -rl "learnWord|observeLanguage|learningEnabled" apps/android/*/src/test/`
returns **zero files**, so the shell half would have shipped untested (violates
§0.1/§3); BR-45 unlisted though the fix restores it; no Definition of Done.

Changed: §3 now extracts the pure decision into `TypingSignals` in
`:platform-services` (the established `SpellVerdict`/`SessionPlan` pattern) and
names the two gates separately; new §3a states the DoD, including the
`--all-features` trap and the on-device identity assertion; header now lists
BR-45.

Verified during this pass (claims checked, not assumed):
`RESIDUAL_BOUND = 1.5` with `.clamp(-1.5, 1.5)` at `autocorrect-gate/src/lib.rs:12,127`
— so the ±1.5 authority genuinely cannot close the measured 2.596 gap;
`Momentum` derives only `Debug, Clone` with a single `HashMap` field and appears in
no persist/restore/serde path — the "ephemeral, not collected" basis for the BR-22
argument holds; `grep "recognizes"` over `core/crates/` and `CODEMAP.md` returns
zero hits, so §2 is satisfied and no existing capability is being duplicated.

### Pass 2 — ✅ Complete and verified
Every §1.2 element present: problem, BR IDs (BR-12/18/22/26, BR-45
consequential), modules named with their existing homes
(`featherkey-autocorrect`, `featherkey-locale-manager`, `:platform-services`,
`LearningHandler`), the invariant (`adn` — exact membership must keep vetoing),
five rejected alternatives, explicit non-scope, and a DoD. §2 done: the one new
symbol (`LocaleManager::recognizes`) was grepped for and does not exist; it lands
on the crate that already owns "answer questions about the active language set"
rather than a new module. §4: no new crate, no configuration point, no
speculative generality — the two follow-ups that *would* be generalisations
(confidence normalisation, momentum floor-holding) are recorded in §7 as
deferred, not built.

Evidence: root cause is arithmetic, not inference — measured `−2.2957` /
`+0.7488` reproduce exactly from
`positional(0) + ln(weight) + 0.2 + 0.5` with `weight ∈ {0.05, 1.05}`, and the
gap is `ln 21 = 3.0445`.
