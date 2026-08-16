# Word standing — earning the right to veto a correction

**Date:** 2026-08-16
**Sub-project:** SP4 of the "smarter keyboard" programme
**Closes:** BR-77 (new) — refines, does not contradict, BR-12
**Status:** design — not yet planned, not yet built

---

## 1. The problem

Autocorrect stops working on a word the moment you type it once.

```rust
// core/crates/personalization/src/lib.rs:136
pub fn is_known(&self, word: &str) -> bool {
    self.frequencies.contains_key(word) || self.whitelist.contains(word)
}
```

```rust
// core/crates/autocorrect/src/lib.rs:120
fn is_intended(&self, word: &str, device_known: &[String]) -> bool {
    if word.is_empty() || self.personalization.is_known(word) {
        return true;                    // <- never corrected, ever again
    }
    ...
```

`frequencies` is a `BTreeMap<String, u32>` that **already counts occurrences**, and
`observe` is a bare `+1`. `is_known` throws the count away — `contains_key`, so
one occurrence is enough. Learning defaults ON (`learning-default-on`), so:

> Type `teh` once. It is learned. `is_known("teh")` is now true. `is_intended`
> returns true. `teh` can never be autocorrected on this device again.

This is not a tuning problem and it does not settle. It **accumulates**: every
typo a user has ever made is permanently protected, so the keyboard measurably
degrades the longer it is used. That is the precise inverse of the programme's
goal — the user ends up working for the keyboard.

### Why the predicate is wrong, not just the threshold

`is_known` answers two different questions for two different callers, and the
answers differ:

| Question | Correct source | Consumers |
|---|---|---|
| "Have I ever typed this?" | count ≥ 1 | ranking, prediction, swipe bias |
| "Is this **my word**, worth overriding a correction?" | needs evidence | the no-clobber veto |

One predicate, two responsibilities — an SRP violation that happens to be one
line long. Splitting the question is the whole design.

### BR-12 is not being weakened

> **BR-12** — Autocorrect must not replace a word the user clearly **intended**
> (especially out-of-dictionary words) with an unrelated word.

The requirement's own word is *intended*. Reading "typed once" as "intended" is
an implementation choice, and a poor one: a typo is, by definition, something
typed but not intended. This design implements BR-12's actual standard rather
than relaxing it, and BR-77 makes the evidence bar explicit so it cannot drift
back to `contains_key` silently.

---

## 2. What already exists (CLAUDE.md §2 — consulted before designing)

Everything this needs is already built. Nothing here is a new mechanism; the
work is connecting existing ones and adding one missing decision.

| Queried in `CODEMAP.md` | Found | Used how |
|---|---|---|
| `Personalization` | `frequencies: BTreeMap<String,u32>`, `whitelist`, `observe`, `frequency`, `is_known` | Gains two counters; keeps sole ownership of `Namespace::UserDict` (ADR-14) |
| `CorrectionSignal` (`correction-events`) | `RevertAfterAutocorrect{word}`, `DeleteRetype{word}`, `LowerRankedPick{prefix,picked}` | The promotion/demotion evidence — **already derived, already flowing** |
| `LastCorrection` (`featherkey-core/src/correct.rs:51`) | `features`, `winner`, `applied` | Needs one added field — see §5.3 |
| `learn.rs` observation points | `observe_strip_pick`, `observe_delete_retype`, `observe_autocorrect_outcome` — all past the BR-22/BR-26 gate | The wiring seams; no new gate, no new FFI |
| `featherkey-corrections` | `note_pick`, `note_unwanted` | Untouched — different job (strip-pick prefs), see §7 |
| `featherkey-autocorrect-gate` | neural gate over one correction decision | Untouched — decides *whether to apply*, not *whether the word is mine* |

**Nothing is duplicated.** In particular the three behavioural signals are *not*
re-derived: `correction-events` already turns raw editing events into exactly
these three, in the core, identically for every shell.

---

## 3. The decision, in one sentence

A learned word earns the right to veto a correction; it does not get it for
free, and it can lose it.

---

## 4. Module design

### 4.1 Why a new crate

The graduation policy and the storage of learned words have **different reasons
to change**. The policy will be tuned (thresholds, new signals, weights); the
store will change when persistence or the namespace changes. Putting the policy
inside `Personalization` would mean every tuning pass edits the crate that owns
the encrypted blob — two reasons to change in one crate, which is the SRP
failure CLAUDE.md §4 asks the design phase to catch.

So: **`featherkey-word-standing`**, a leaf domain crate whose one job is *decide
what standing a word has earned, from its evidence*. Pure functions, no I/O, no
persistence — the same shape as `featherkey-smart-typing`, `featherkey-propercase`
and `featherkey-sensitive-context`, all of which are policy-only leaves.

Its README will read as one sentence with no "and" in it, which is the test.

### 4.2 Types and where they live

```
featherkey-word-standing   (domain, LEAF — depends on nothing)
    WordEvidence { typed, kept, rejected, whitelisted }
    Standing     { Unknown, Seen, Mine }
    fn standing(&WordEvidence) -> Standing
              ▲
              │ (new edge — the only one this design adds)
              │
featherkey-autocorrect      (domain — CONSUMER)
    is_intended() assembles evidence from the accessors below
              │
              ▼ (edge already exists)
featherkey-personalization  (domain — STORE, gains no dependency)
    frequency(word) -> u32          ← already exists, unchanged
    kept(word)      -> u32          ← new accessor
    rejected(word)  -> u32          ← new accessor
    is_whitelisted(word) -> bool    ← new accessor (whitelist is already stored)
    note_kept / note_rejected       ← new writers
```

`WordEvidence` and `Standing` live in the policy crate, **not** in `kernel`.
Kernel is the right home for a value object shared by several modules; this one
has a single producer and a single consumer, so promoting it to the shared
vocabulary would be generality without a second case (CLAUDE.md §4). More
concretely, `featherkey-personalization` today depends on **`contracts` alone** —
adding a `kernel` edge to the store purely so it can return a shared struct buys
nothing and makes the store know about a policy vocabulary.

So the store keeps returning plain numbers, the policy owns the judgement, and
the consumer joins them. One new dependency edge in the whole design, pointing
from a consumer to a leaf.

*(For the record: `domain → foundation` would have been legal —
`check_layered_dependencies` only rejects a dependency on a **higher** rank. The
reason not to is simplicity, not the rule.)*

### 4.2.1 Where the counters are stored — and why not beside the frequencies

The obvious move is to widen `frequencies: BTreeMap<String, u32>` into a map of
structs. **That is wrong here**, and the reason is load-bearing:
`Personalization::frequencies()` is read by `gesture.rs:54` (swipe bias), by
`learn.rs:176`, and through that by the **FFI-exported** `learned_frequencies`
(`ffi/learn.rs:36`). Widening the value type ripples into all three and would
change the exported surface — costing a bindings regeneration and three ABI
`.so` rebuilds for a change that has no business touching the FFI at all.

Instead the behavioural counters live in their **own sparse map**:

```rust
/// word -> (kept, rejected). Sparse ON PURPOSE: an entry exists only once the
/// user has actually defended or rejected the word. Words with no dispute —
/// which is nearly all of them — cost nothing here.
disputes: BTreeMap<String, Dispute>,
```

Three consequences, all good:

- `frequencies` and every one of its readers are **untouched**, so invariant I-6
  ("ranking sees the same data as today") is true by construction rather than by
  promise, and the zero-FFI property is structural rather than hoped for.
- Growth is bounded by **disputes, not vocabulary**. See §8 — the frequency map
  is unbounded today, and this design must not make that worse.
- The encoding is additive: a second section in the same blob, empty on every
  install that has never had a dispute.

### 4.3 The policy

```rust
/// Evidence weights. PROVISIONAL — see §9.1: these are starting values with a
/// stated rationale, NOT measured thresholds, and the plan must not present
/// them as measured.
pub const EARN: u32 = 3;

pub fn standing(e: &WordEvidence) -> Standing {
    if e.whitelisted { return Standing::Mine; }      // explicit user action
    if e.kept > 0    { return Standing::Mine; }      // you defended it once
    if e.typed == 0  { return Standing::Unknown; }
    if e.typed.saturating_sub(e.rejected) >= EARN { Standing::Mine } else { Standing::Seen }
}
```

Three rules, each answering to something observable:

1. **You added it deliberately** → yours, absolutely. Unchanged from today.
2. **You defended it once** → yours, immediately. `correction-events` already
   describes `RevertAfterAutocorrect` as "a strong *leave my word alone* hint",
   and that is the right reading: undoing an autocorrect is the most explicit
   statement a user can make without opening settings. **One revert is enough.**
   This is the rule that makes the keyboard work for the user rather than the
   reverse — fight it once, it stops.
3. **You typed it repeatedly and did not keep fixing it** → yours.
   `rejected` subtracts, so a word you habitually mistype *and habitually
   correct yourself* never graduates, however often it is typed. That is the
   case a pure count threshold gets wrong.

`Standing::Seen` is the new middle ground that did not exist: known to typing
history — so it still informs ranking and prediction exactly as today — but
carrying no veto.

**Rule 2's blast radius is small, and worth stating.** "One revert ⇒ `Mine`
forever" sounds broad, but it only *matters* for words that are not already in a
lexicon: a real dictionary word is vetoed by a different branch of `is_intended`
regardless of standing. So the population rule 2 governs is exactly
"out-of-dictionary words the user has actively defended" — which is BR-12's
named concern ("especially out-of-dictionary words"), reached by evidence rather
than by assumption.

### 4.4 What changes at the call site

```rust
// autocorrect/src/lib.rs — the only behavioural change in this crate
fn is_intended(&self, word: &str, device_known: &[String]) -> bool {
    if word.is_empty() { return true; }
    if standing(&self.personalization.evidence(word)) == Standing::Mine { return true; }
    ...unchanged: lexicon membership, locale recognition, device dictionary...
}
```

`Personalization::is_known` keeps its current meaning — "have I ever seen this"
— and therefore keeps serving `knows_word` and every ranking consumer unchanged.
It simply stops being the no-clobber veto.

---

### 4.5 Port traits: none, deliberately

CLAUDE.md §1.2 asks a design to name its port traits. This one introduces **no
new port**, and that is a decision rather than an omission.

Ports exist to invert a dependency on something replaceable — a store, a clock,
a platform service (ADR-12). `standing()` is a pure function over four numbers:
there is nothing to substitute, nothing to fake in a test, and no adapter behind
it. Adding a `WordStanding` trait would buy a seam with one implementation and
no second caller — the speculative generality CLAUDE.md §4 asks the design phase
to refuse.

The persistence this design touches already sits behind the `SecureStore` port
via `Personalization`, which remains the sole writer of `Namespace::UserDict`
(ADR-14). That boundary is unchanged.

## 5. Wiring the evidence

### 5.1 Promotion — the user defends a word

`learn.rs::observe_autocorrect_outcome` already runs on
`AutocorrectOutcome::Reverted`, already past the BR-22/BR-26 gate. It gains one
line: `self.personalization.note_kept(typed)`.

`observe_strip_pick` already receives `picked`; a `LowerRankedPick` promotes the
picked word the same way.

### 5.2 Demotion — the user rejects their own word

`learn.rs::observe_delete_retype` already receives the rejected `word` and is
already gated. It gains `self.personalization.note_rejected(word)`.

### 5.3 The one real gap

`LastCorrection` (`correct.rs:51`) stores `features`, `winner` and `applied` —
the word corrected **to**, not the word the user **typed**. A revert must promote
what the user typed, so `LastCorrection` gains a `typed: String` field, set where
the struct is already constructed (`correct.rs:119`, which has the token in
scope).

This is core-internal. **The FFI surface does not change**, so this slice needs
no bindings regeneration and no `.so` rebuild for all three ABIs — the same
zero-FFI property the neural roadmap held to.

---

## 6. Invariants

| # | Invariant | Enforced by |
|---|---|---|
| I-1 | A whitelisted word is always `Mine` | `standing` — first branch, property test over arbitrary evidence |
| I-2 | `kept > 0` ⇒ `Mine`, whatever else is true | property test |
| I-3 | Standing never depends on anything but the word's own evidence | pure function, no `&self` |
| I-4 | Counters saturate; they never wrap and never overflow the blob | `saturating_add`, cap per §8 |
| I-5 | Nothing is recorded in a sensitive field or without consent | unchanged — every write is behind the existing gate in `learn.rs` |
| I-6 | Ranking and prediction see the same learned data as today | Structural: `frequencies` and its readers are not modified at all (§4.2.1) |
| I-7 | BR-18 is unaffected: a genuine word in any active language still survives | The lexicon, locale-recognition and device-dictionary branches of `is_intended` are untouched; only the personalization branch narrows |
| I-8 | The FFI surface does not change | No exported signature is touched (§4.2.1, §5.3); asserted by the existing bindings-freshness gate |

---

## 7. Alternatives rejected

| Alternative | Why not |
|---|---|
| Change `contains_key` to `>= 3` in place | Two lines, and it does fix the "typed once" poisoning. But it cannot demote, so a habitual typo still becomes permanent — just after three tries. The user explicitly chose behaviour-aware graduation over this. |
| Put the policy inside `Personalization` | Two reasons to change in the crate that owns the encrypted blob (SRP). Tuning a threshold would touch persistence. |
| Reuse `featherkey-corrections` (`note_unwanted`) as the evidence store | Different job: it models strip-pick preferences and unwanted *suggestions*, keyed and persisted under its own `Corrections` namespace. Learned-vocabulary standing belongs to `UserDict`, whose sole writer is `Personalization` (ADR-14). Merging them would couple two namespaces and two requirements. |
| Let the neural autocorrect gate learn this | The gate decides *whether to apply a correction now*, from structural features of one decision. "Is this word mine" is durable, per-word state, not a per-decision feature. Also: a neural answer here is unexplainable, and this is exactly the behaviour a user will want to reason about. |
| Decay counters over time | Real, and probably right eventually — an old typo should fade. Deferred: it needs a clock in a crate that has none, and `rejected` already handles the case that motivates it. Recorded under "Deferred" in the crate README, not built early (CLAUDE.md §4). |
| Remove the dead `knows_word` FFI export while here | Correct eventually, but it changes the API checksum and would force a bindings regen plus three ABI `.so` rebuilds for a cleanup unrelated to this requirement. Tracked separately. |

---

## 8. Bounds and persistence

The model is one encrypted blob under `Namespace::UserDict`, keyed
`BLOB_KEY = b"v1"` (`personalization/src/lib.rs:35`). The key *is* the version —
`codec.rs` carries no version field of its own — and the constant's own comment
states the intent: "versioned so a future encoding change can be detected rather
than silently mis-parsed." Today's line format is `count<TAB>word` for
frequencies, decoded with `split_once(FIELD_SEP)`, plus bare words for the
whitelist. Two counters per word are added, so:

- **Encoding — corrected during planning.** An earlier draft of this section
  proposed bumping `BLOB_KEY` to `b"v2"` with a `v1` fallback. That is more work
  than the problem needs and touches a format that has no reason to change.
  `codec.rs`'s own module doc explains why the proper-noun map got its **own
  blob**: the main blob classifies a line purely by whether it contains a tab, so
  a third record kind cannot safely share it.

  Disputes take the same route: a new key `DISPUTE_KEY = b"disputes_v1"` under
  the same `Namespace::UserDict`, with its own encode/decode pair. `BLOB_KEY`,
  its format, and every reader of it are then **completely untouched**.

- **Migration becomes a non-event.** `PROPER_KEY` already establishes the
  pattern and the wording — "an install without this key loads an empty set"
  (`lib.rs:38`). A pre-BR-77 install simply has no dispute blob and loads an
  empty map. There is no version fallback to write, no stale blob to delete, and
  no upgrade path that can lose data. The un-poisoning still happens for free,
  because it comes from the `standing()` rule, not from the storage.

- **Atomicity.** `persist` will now write three blobs rather than two. They are
  independent by construction — a dispute entry for a word absent from
  `frequencies` is meaningful and harmless — so a partial write cannot produce
  an inconsistent model. The atomicity promise that matters (frequencies and
  whitelist landing together) is unchanged, since they still share one blob.

### 8.1 The frequency map is unbounded — a pre-existing condition

`PROPER_NOUN_CAP = 2000` bounds the proper-noun map (`lib.rs:45`). **Nothing
bounds `frequencies`.** Counts saturate at `u32::MAX`, but the number of *words*
grows without limit — every distinct word the user ever types, for the life of
the install, in one blob that is re-encoded on every persist.

That is not this design's bug, and fixing it is not this design's job. What this
design owes is: **do not make it worse.** Widening every entry by two counters
would have multiplied the per-word cost of an unbounded map by roughly three.
The sparse `disputes` map in §4.2.1 avoids that — it holds an entry only for
words the user has actively fought over, which is a tiny, self-limiting set
(you cannot revert more autocorrects than you make).

`disputes` still takes an explicit cap, for the same reason `PROPER_NOUN_CAP`
exists: a bounded blob is a property worth keeping rather than assuming. Once
full, an existing entry still updates and a new key is ignored — the same
policy, and the same wording, as `observe_proper_noun`.

The unbounded `frequencies` map is recorded as a **separate follow-up**, not
silently absorbed here.

### 8.2 A second symptom of the same root, found while planning

`FeatherKeyCore::build_corrector` (`correct.rs:154`) runs on **every**
`choose_correction` — that is, once per word boundary, on the typing path — and
line 167 does `self.personalization.clone()`. `Personalization` owns the
unbounded `frequencies` map, so every word boundary deep-clones every word the
user has ever typed.

This is the same class of defect as the per-keystroke `Dictionary` deep-clone
fixed earlier with an `Arc`, one level less severe because it is per word rather
than per keystroke. It is **pre-existing and out of scope here**, but it is
recorded because SP4 touches this exact structure and because it compounds §8.1:
an unbounded map that is also cloned per word gets worse along two axes at once.

What SP4 owes it: **do not make it measurably worse.** The sparse, capped
`disputes` map adds a clone of a structure bounded by the number of words the
user has actively fought over — a set that cannot grow faster than the user
reverts corrections. The plan must not, for convenience, put dispute data
anywhere that grows with vocabulary.
- **Migration is deliberately absent, and that is the point.** An existing
  install's counts are already on the device. Under the new rule every word
  typed fewer than `EARN` times silently loses its veto the moment the new
  version loads — **the un-poisoning is retroactive and free**, with no data
  loss and no migration pass. Words genuinely typed often keep their standing.
- **Bound.** The blob must stay bounded; the counter fields are `u32` and
  saturate. The word-count cap policy is unchanged by this design.

---

## 9. Risks and open questions

### 9.1 The thresholds are guesses and must be labelled as such

`EARN = 3` is a starting value chosen for a stated reason (two occurrences is
within the range of repeating the same slip; three starts to look like a habit),
**not** a measured one. Per the repo's standing rule — never gate on a number
quoted rather than measured, never lower a floor to make something pass — the
plan must:

- express the rule so the constant is trivially changeable in one place;
- pin the *behaviour* in tests (a word typed once is correctable; a defended word
  is not), never the constant itself, so tuning does not rewrite the suite;
- treat any later change as a deliberate, measured decision.

**How it gets validated.** There is no corpus of this user's typos to measure
against, and inventing one would produce a number that looks measured and is
not. So the honest validation is behavioural, on device, against the two
failure directions:

| Direction | Question to answer on device | What a failure looks like |
|---|---|---|
| Too high | Do words you type once still get corrected? | A typo survives — the bug is unfixed |
| Too low | Do names, slang and brand words you use survive? | The keyboard fights you on your own vocabulary |

`EARN` moves only if the device pass shows one of these, and the move is
recorded with the observation that caused it. It is not tuned toward a metric.

### 9.2 We will now correct words we previously left alone

That is the intent, but it is a behaviour change users can feel. Mitigations are
already in the system and must be verified, not assumed: corrections are
revertible, and one revert now promotes the word permanently (§4.3 rule 2). So
the worst case for any single word is: corrected once, reverted once, never
again. That bound should be stated in a BDD scenario.

### 9.3 It interacts with SP3

SP3 (momentum-weighted validity) changes the *other* half of `is_intended`.
These are independent branches of the same function and can land in either
order, but whichever lands second must re-read the first. Noted here so it is
not discovered during SP3's build.

### 9.4 Device evidence is required and is not optional

Per CLAUDE.md §3.1, none of this may be reported as working from host tests.
The acceptance is behavioural and specific: type a typo once, confirm it is
still corrected afterwards; revert one correction, confirm that word is then
left alone permanently. `mCurImeId` must be asserted as FeatherKey throughout.

---

## 10. Test strategy

**BDD first** — `core/features/word-standing.feature`, tagged `@BR-77`:

1. A word typed once is still corrected.
2. A word the user reverted an autocorrect on is never corrected again.
3. A word typed many times but repeatedly self-corrected does not graduate.
4. An explicitly added dictionary word is never corrected. *(regression — today's
   behaviour must survive)*
5. A word in `Standing::Seen` still appears in suggestions and prediction.
   *(regression — the veto is removed, the learning is not)*
6. Nothing is recorded in a sensitive field. *(regression — BR-26)*

**TDD** — unit tests on `standing()` including property tests over arbitrary
`WordEvidence` for I-1 and I-2; codec round-trip tests including loading a
current-version blob into the new model; and an `autocorrect` test that the other
three validity branches are unchanged.

**Coverage** — the gate floor is 99% lines, measured. A new leaf crate of pure
functions should reach 100%; the codec path is where the risk sits.

---

## Audit log

### Pass 1 — 🚧 Incomplete

Gaps found by auditing the design's claims against the code rather than against
its own summary:

1. **I-6 was asserted, not designed for.** Widening `frequencies` into a map of
   structs — the obvious way to store the counters — changes the type of
   `Personalization::frequencies()`, which is read by `gesture.rs:54`,
   `learn.rs:176`, and through it the **FFI-exported** `learned_frequencies`
   (`ffi/learn.rs:36`). The document's headline "zero-FFI" property was one
   unstated design choice away from being false.
2. **§8 cited a cap policy that does not exist.** `PROPER_NOUN_CAP = 2000`
   bounds proper nouns only; `frequencies` is unbounded. The design would have
   tripled the per-word cost of an unbounded map while implying a bound existed.
3. **`WordEvidence` in `kernel` was not the simplest correct placement.** Legal
   (`check_layered_dependencies:461` only rejects depending on a *higher* rank),
   but `personalization` depends on `contracts` alone today, and a kernel edge on
   the store bought nothing.
4. BR-18 was left un-addressed in writing, though unaffected in fact.
5. No statement about port traits, which CLAUDE.md §1.2 requires.
6. Rule 2's blast radius was unstated.
7. BR-77 was not in the BRD; the blob version was described rather than read.

Changed in response:

- New **§4.2.1**: counters live in their own sparse `disputes` map; `frequencies`
  and all its readers are untouched, making I-6 structural and the zero-FFI
  property real. I-8 added to pin it.
- New **§8.1**: states plainly that `frequencies` is unbounded today, that this
  design's duty is not to worsen it, and that `disputes` carries its own cap.
  The pre-existing unboundedness is recorded as a separate follow-up rather than
  absorbed.
- **§4.2** rewritten: the policy crate owns its own types; one new dependency
  edge in the whole design, consumer → leaf.
- **§4.5** added (ports: none, with the reason). **I-7** added (BR-18).
- **§4.3** gained the blast-radius paragraph; **§9.1** gained a concrete
  validation route for `EARN`; **§8** now names `BLOB_KEY = b"v1"` read from
  `lib.rs:35`. BR-77 written into `BUSINESS_REQUIREMENTS.md`.

### Pass 2 — ⚠️ Design complete; correctness is design-level only

Every §1.2 element is now present with evidence: problem (quoted code),
requirements (BR-77 in the BRD, BR-12/18/22/26 addressed individually), modules
with existence checked against `CODEMAP.md`, ports (§4.5, none, justified),
invariants I-1…I-8 each with an enforcer, and six rejected alternatives with
reasons.

The claims that could be checked against the code, were:

| Claim | Verified against |
|---|---|
| One live caller of `is_known` | grep of `core/crates`: `autocorrect/src/lib.rs:121` and `learn.rs:238` (`knows_word`, no Kotlin caller) |
| The three signals already exist and flow | `correction-events/src/lib.rs:29-39`; `learn.rs:86,127,143` |
| Every write is consent/sensitivity gated | `learn.rs:83,124,136` — `should_suppress` on each path |
| `LastCorrection` lacks the typed word | `correct.rs:51-57` — `features`, `winner`, `applied` |
| Blob key and format | `lib.rs:35` (`b"v1"`), `codec.rs:40-76` (`count<TAB>word`) |
| `frequencies` is unbounded | `lib.rs` — cap exists for proper nouns only |
| Layer rule permits the rejected option | `fitness/check.py:461` |

**Why ⚠️ and not ✅:** no code exists yet, so nothing here has been executed. A
design cannot be "verified" in the sense §1.1 means — that verdict belongs to
the build. The remaining risk is not in the analysis but in the two things only
running code can settle: whether `EARN = 3` behaves well for a real person
(§9.1), and whether the load path is correct on a device carrying real learned
data (§8). Both are named, both are on the plan's critical path.

### Pass 3 — ⚠️ Design revised by the planning phase

Writing the plan against the actual code found two things this document had
wrong. Both are corrected above rather than left for the build to discover.

1. **§8's storage plan was more work than the problem needed.** It proposed
   bumping `BLOB_KEY` to `b"v2"` with a `v1` fallback and a stale-blob deletion.
   But `codec.rs`'s module doc already explains why the proper-noun map got its
   **own blob** — the main blob classifies a line purely by whether it contains
   a tab, so a third record kind cannot safely share it. Disputes take the same
   route: a new `DISPUTE_KEY`, its own encode/decode pair, `BLOB_KEY` and every
   reader of it completely untouched.

   This is strictly better on every axis that matters here: no format change to
   an existing blob, no version fallback, no stale blob to delete, no upgrade
   path that can lose data, and a rollback that destroys nothing. It also
   follows a pattern already established in the same file, which is the DRY
   answer to *how* rather than *what*.

2. **New §8.2 — a second symptom of the unbounded map.**
   `build_corrector` (`correct.rs:154`) runs per word boundary on the typing
   path and clones the whole `Personalization`, unbounded `frequencies` and all.
   Same class as the per-keystroke `Dictionary` clone fixed earlier with an
   `Arc`, one level less severe. Pre-existing and out of scope, but recorded
   because SP4 touches this structure and because it constrains the design: the
   dispute map must stay bounded by *disagreements*, never by vocabulary.

The plan carries its own audit log with four further findings, all of which are
about the plan's fidelity to the code rather than about this design.

### Pass 4 — ⚠️ Design realized; one duplication it did not know about

Built as `283459e`, `65072c2`, `68820a9`, `fb6d939`. The design held: no FFI
change (`bindings_check --check` OK), `frequencies` and every reader untouched,
`BLOB_KEY` untouched, the sparse map in its own blob, and the policy crate free
of any dependency. See the plan's Pass 3 for the build evidence and for two
defects the build turned up.

**The finding this design missed, and should have.** §5.1 wired
`CorrectionSignal::RevertAfterAutocorrect` to `note_kept`, presenting it as the
mechanism that makes one revert enough. The Android shell **already** does this,
and more strongly: `CommitEngine.kt:246-248` calls `bridge.addToDictionary(word)`
on that same signal, and `add_to_dictionary` **whitelists**. So on a real device
a reverted word was already `Standing::Mine` — via `whitelisted`, not `kept` —
before this slice existed.

Three consequences, none of which invalidate the work:

1. **The defect BR-77 actually fixes is the `observe`/`is_known` path**, not the
   revert path. `learnWord` observes every committed word, and `is_known` was
   `contains_key`, so one typed typo bought permanent protection. That is what
   Task 4 removes, and it was never reachable through the revert route.
2. **The revert rule now exists twice** — as a Kotlin whitelist and as a Rust
   `kept` counter. They agree, so nothing is broken, but two copies of one rule
   is the duplication CLAUDE.md §4 calls a defect rather than a style issue.
3. **The two copies are not equivalent, and the Kotlin one is worse.** A
   whitelist entry is permanent and unconditional; `kept` is evidence that a
   later policy could weigh, decay or overturn. BR-77 asks for protection that
   is *losable*, and `addToDictionary` cannot lose.

**Follow-up (not in this slice):** drop `addToDictionary` from the shell's
revert path and let the core's `note_kept` own the rule, so it lives in one
place and stays revisable. That is a behaviour change on the device path and
deserves its own increment and its own device acceptance — it is not a
tidy-up to fold into this one.

**Why ⚠️:** device acceptance (§9.4) has not been run.
