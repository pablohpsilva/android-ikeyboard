# Design — rebalance the suggestion strip: bound momentum, reward continuation

**Date:** 2026-08-18
**Slug:** `strip-ranking-rebalance`
**Requirement closed:** BR-10 (predictions must be genuinely relevant)
**Requirements protected:** BR-12/BR-18 (autocorrect must not clobber), BR-11
(neural re-ranker), BR-22/26 (learning consent), BR-80

---

## 1. The symptom

On a phone with `en, pt, lb` active whose user writes mostly Portuguese, typing
`hel` offers `gel | bel | Helena` — never `help`, `held` or `hello`. Reproduced
on the Pixel 8 Pro and in a host test.

The lexicon is not at fault. With device candidates removed, the same core
returns `help, held, hell, hëllef, he'll`.

## 2. Measured cause

Feature breakdown for prefix `hel`, `pt` warmed by 20 observations, taken from
the real shipped lexicons:

| candidate | positional | ln_momentum | is_lexicon | score |
|---|---|---|---|---|
| `help` (en, lexicon) | 0.000 | **−2.058** | 1 (+0.2) | **−1.858** |
| `held` (en, lexicon) | −0.693 | −2.058 | 1 (+0.2) | −2.552 |
| `gel` (pt, device) | 0.000 | **+2.174** | 0 | **+2.174** |
| `Helena` (pt, device) | −1.099 | +2.174 | 0 | +1.075 |

Two facts follow, and they are the whole design:

### 2.1 `ln_momentum` is the only unbounded feature

Every other slot is bounded by construction:

| feature | range |
|---|---|
| `positional` | `[−ln(MAX_SUGGESTIONS), 0]` = `[−2.77, 0]` |
| `is_lexicon` / `is_device` | `{0, 1}`, coefficients 0.2 / 0.0 |
| `correction_promote` / `demote` | bounded history signals |
| `spatial` | bounded agreement score |
| `lm_logprob` | **explicitly** `.clamp(−FEATURE_BOUND, FEATURE_BOUND)` |
| **`ln_momentum`** | **unbounded, and grows with every word typed** |

`Momentum::observe` bumps a language's raw weight by 1 with decay; it is not a
probability. After 20 Portuguese words `ln(w_pt) = +2.17`; a language at
`FLOOR = 0.05` sits at `ln = −3.00`. The gap is already **4.23** and widens with
use, against a lexicon prior of **0.2** — outweighed 21×.

So momentum alone decides the strip. That an existing feature in the same vector
is already clamped, and this one is not, is the inconsistency to fix.

### 2.2 Nothing distinguishes a continuation from a correction

`help` **continues** what the user typed; `gel` **corrects** it — `gel` does not
contain the letters `hel` in order at all. The feature vector cannot tell them
apart: both are `positional = 0` at the head of their own source.

Mid-word this matters. Every character typed is evidence for a continuation and
against nothing; a correction is a hypothesis that the user made a mistake they
have not finished making. `Helena` is instructive — it *is* a continuation, and
it is the one device candidate that deserves its slot.

## 3. The design

Two changes to the strip's feature vector only. **Autocorrect is untouched:**
`rank_features` is consumed exclusively by `rank_suggestions` and its training
snapshot (`rank.rs:141`, `rank_features.rs:117`); `choose_correction` computes
its own momentum term at `correct.rs:159`. Verified by grep, stated here because
the whole safety argument rests on it.

### 3.1 Bound `ln_momentum`

```rust
ln_momentum: (w.ln() as f32).clamp(-MOMENTUM_BOUND, MOMENTUM_BOUND)
```

**This clamp does not, by itself, fix §1 — and an earlier draft of this design
claimed it did.** The attractive derivation `MOMENTUM_BOUND = ln(MAX_SUGGESTIONS)
≈ 2.77` ("a language preference may not outweigh being sixteen places down the
list") is **inert at the measured values**: `+2.174` and `−2.058` both sit inside
±2.77, so nothing would be clamped and the strip would be unchanged. It sounded
principled and did nothing.

The clamp is kept for its own, separate reason: **an unbounded feature in an
otherwise bounded vector is a latent hazard**, and `lm_logprob` in the same
vector is already clamped. Momentum's raw weight grows with every word typed, so
today's 4.23 gap is not a ceiling — it widens indefinitely with use, and any
fixed counterweight is eventually outgrown. Bounding it is what makes §3.2's
coefficient stable over the life of the install rather than correct only this
week.

`MOMENTUM_BOUND` is therefore **not** `ln(MAX_SUGGESTIONS)`; like §3.2's
coefficient it is an output of the §5 table (see §3.3).

### 3.2 Add a `continues_prefix` feature

Slot 8; the constant bias moves to slot 9; `INPUTS` 9 → 10.

```
continues_prefix = 1.0 if fold(candidate).starts_with(fold(prefix)) else 0.0
```

Fold-based (`featherkey_fold::fold`) so it is accent- and apostrophe-insensitive
and case-insensitive: `d'éischt` continues `deischt`, `I've` continues `ive`.
Empty prefix (next-word prediction) ⇒ 0.0 for every candidate, so the feature is
inert exactly where it is meaningless.

### 3.3 The two constants are linked, and that link is the whole difficulty

Write `B = MOMENTUM_BOUND`, `K = CONTINUES_PREFIX_COEFF`. For a continuation in a
floor-momentum language to beat a non-continuation in the warmest one:

```
−B + SOURCE_PRIOR_LEXICON + K  >  +B      ⟹      K > 2B − 0.2
```

**Both directions of this are dangerous, which is why neither constant can be
picked alone:**

- **`K` too small** ⇒ §1 is not fixed. Against today's *unclamped* gap the
  requirement is `K > 4.03` — measured, not assumed.
- **`K` too large** ⇒ continuation becomes a hard partition and buries
  `teh → the`. `the` does not continue `teh`, yet it is exactly the suggestion
  the user needs. A `K` above roughly the `positional` range (2.77) starts
  outranking every correction by every continuation, however poor.

The only way to satisfy both is for **`B` to actually bind** — small enough that
`2B − 0.2` lands below the partition threshold, leaving room for a moderate `K`.
That is precisely why §3.1's inert `ln(16)` was wrong: with `B = 2.77` the
inequality demands `K > 5.34`, which is *above* the partition threshold, so no
valid `K` exists. **The clamp must bite for this design to work at all.**

Both constants are therefore fixed together, as the pair with the **smallest
`K`** that satisfies the whole §5 table. The table is the measurement; the
constants are its output. The derived figures (`K > 2B − 0.2`, today's gap 4.03,
partition threshold ≈ 2.77) are recorded so a later reader can check a proposed
value against the constraints rather than re-deriving them — and so nobody
"simplifies" `B` back up to a round number that silently disables the feature.

If no `(B, K)` pair satisfies §5, the design fails and alternative **A** in §4
(enforce `DeviceDictionary`'s documented contract) is the fallback. That
possibility is real and is the reason §5 is written before the constants are
chosen.

## 4. Alternatives rejected

**A. Enforce `DeviceDictionary`'s documented contract** — its header says it is
"the base vocabulary for languages we do not bundle a word list for", which the
shell does not enforce. Dropping device candidates for bundled languages fixes
§1 outright, with no constants. Rejected by the user in favour of rebalancing:
it would also drop contact names and the personal dictionary (`Helena`), which
are genuinely useful and unavailable anywhere else. Recorded because it remains
the cheapest fallback if §3 cannot be tuned to satisfy §5.

**B. Keep only prefix-continuing device candidates.** A middle road: keeps
`Helena`, drops `gel`/`bel`. Rejected for the same reason as A in the general
case — it hard-codes in the shell a policy the ranker should express, and it
would silently drop legitimate mid-word corrections the device is better at than
we are.

**C. Raise `SOURCE_PRIOR_LEXICON`.** Rejected: it cannot work while momentum is
unbounded (any fixed prior is eventually outgrown), and it would express "our
lexicon beats the device" when the actual signal is "this word continues what
you typed" — which is true of device candidates too.

## 5. Verification — the acceptance table IS the measurement

Both constants are fixed by making this table pass with the smallest
`CONTINUES_PREFIX_COEFF`. Run against the **real shipped lexicons**, `en/pt/lb`
active, `pt` warmed by 20 observations (the reproducing condition; a cold core
does not show the bug at all).

| # | prefix | device candidates | must hold | protects |
|---|---|---|---|---|
| 1 | `hel` | `gel`,`bel`,`Helena` (pt) | `help` in top 3 | §1, BR-10 |
| 2 | `hel` | as above | `Helena` still surfaces | device value not lost |
| 3 | `teh` | — | `the` in top 3 | corrections survive §3.3 |
| 4 | `dont` | the logged Pixel set | `don't` at index ≤ 1 | BR-80 regression |
| 5 | `deischt` | — | `d'éischt` in top 3 | BR-80 regression |
| 6 | `obrig` | — | `obrigado` (pt) leads | momentum still orders |
| 7 | `hel` (cold core) | `gel`,`bel` | `help` in top 3 | no momentum ⇒ no change |

Plus, as unit tests: `ln_momentum` is clamped both directions;
`continues_prefix` is fold-insensitive (`ive`→`I've`, `deischt`→`d'éischt`) and
0.0 on an empty prefix.

**Gates:** `ci-local.sh` clean, coverage ≥ 99%.

**Device (CLAUDE.md §3.1):** `verify-on-device.sh`, then type `hel` and confirm
`help`/`held` appear; type `dont` and confirm `don't` still holds its slot.
Rebuild the `.so` first — this is a Rust change, and a stale `.so` silently
ships half a fix (see the 2026-08-17 incident).

## 6. Cost, stated plainly

`INPUTS` 9 → 10 invalidates every persisted re-ranker model.
`NeuralRanker::load` already rejects a wrong-shape blob and falls back to
`PRIOR_COEFFS` (`persist.rs:47`, tested by
`load_falls_back_to_prior_on_wrong_shape_blob`), so this is graceful and
pre-designed — but it is a real loss: **every user's trained re-ranker resets to
cold-start priors.** Learned vocabulary, momentum, the LM and correction history
are all stored separately and are unaffected; only the re-ranker's own weights
reset, and BR-11's online training rebuilds them from use.

No FFI surface changes, so no bindings regeneration and no `.so` checksum change
for the shell — but the `.so` must still be rebuilt, because the logic lives in
it.

---

## Audit log

### Pass 1 — 🚧 Incomplete: the headline fix was inert. Fixed in this pass.

**Gap found.** §3.1 claimed `MOMENTUM_BOUND = ln(MAX_SUGGESTIONS) ≈ 2.77` was
"derived, not chosen" and presented it as the fix. Checked against the numbers
this design itself measured: `+2.174` and `−2.058` are **both inside ±2.77**, so
nothing is clamped and the strip is unchanged. The clamp would have shipped,
passed its own unit test ("values outside the bound are clamped" — true and
irrelevant), and fixed nothing.

The derivation was reverse-engineered from a quantity that sounded related
(`positional`'s range) rather than from the behaviour being fixed. That is the
same failure as the lexicon design's Pass 1: an argument built to sound
principled instead of one checked against data.

**Worse, the flaw was load-bearing.** Working the algebra with `B = 2.77` gives
`K > 5.34`, which is *above* the threshold at which continuation becomes a hard
partition and breaks `teh → the`. So with the "derived" bound there is **no valid
`K` at all** — the design was not merely weaker than claimed, it was
unsatisfiable, and the acceptance table would have failed with no explanation of
why.

**Changed.** §3.1 now states plainly that the clamp does not fix §1 and keeps it
for its own reason (an unbounded feature that grows with use makes any fixed
counterweight temporary). §3.3 rewritten around the `K > 2B − 0.2` link, with
both failure directions quantified (`K > 4.03` to fix §1 today; `K` above ≈2.77
partitions), the conclusion that **`B` must bind**, and an explicit failure exit
to alternative A if no pair satisfies §5. §5 was already written before the
constants — that ordering is what caught this.

**Method note.** The check that found it took one line of arithmetic against
numbers already in the document. Any constant introduced with a derivation should
be evaluated against the measured inputs *in the same pass that derives it*.

### Pass 2 — ⚠️ Design sound; constants deliberately unresolved

**Verified this pass.** `rank_features` has exactly two call sites
(`rank.rs:141`, `rank_features.rs:117`), both on the strip path; `correct.rs:159`
computes autocorrect's momentum separately — so §3 cannot weaken BR-12/BR-18.
`NeuralRanker::load` rejects a wrong-shape blob and falls back to `PRIOR_COEFFS`
(`persist.rs:47`), already covered by `load_falls_back_to_prior_on_wrong_shape_blob`,
so §6's `INPUTS` change is graceful. `RankFeatures` slot 8 is the constant bias,
**not** a spare slot — checked, because reusing a spare would have avoided the
model reset entirely and it would have been convenient to assume one existed.

**Not verified.** No code written, no constant chosen. `B` and `K` are outputs of
§5 and are deliberately absent from this document; committing to them here would
repeat Pass 1's error in a different place.

**Verdict:** ⚠️ Design complete and evidenced, with `(B, K)` explicitly deferred
to the build phase's measurement, and a named fallback if none exists. Proceed to
the plan.
