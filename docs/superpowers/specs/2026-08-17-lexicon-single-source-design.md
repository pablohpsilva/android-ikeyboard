# Design — the two word lists are not duplicates; document the rule, fix the one real gap

**Date:** 2026-08-17
**Slug:** `lexicon-single-source`
**Requirement closed:** BR-80 (new; see §5)
**Requirements protected:** BR-10, BR-12, BR-26, BR-69, BR-77/78, BR-29/30/31

> **This design replaced an earlier one that was refuted at its own gate.** The
> first draft proposed deleting `assets/lexicons/` and deriving it from
> `assets/freq/`. That would have corrupted the product. The evidence and the
> refutation are kept in full in the Audit log, because the reasoning that made a
> deliberate design look like rot is the most reusable thing here.

---

## 1. The question that started this

Two per-language asset lists ship:

| Asset | Consumed by | Size |
|---|---|---|
| `freq/<tag>.txt` | Kotlin `Vocabulary` — strip ranking, swipe `rankOf` | 2.9 MB, ~48k words/lang |
| `lexicons/<tag>.txt` | the Rust core, via `Lexicons.load` / `BundledLexicon.load` | 712 KB, ~12k words/lang |

Same format, one word per line, line number = rank. `lexicons` ⊂ `freq` in all
seven languages, 100%. That is what makes it look like a truncated, rotted copy.

**It is not.** They encode different knowledge:

- **`freq/` is a frequency ranking** derived from a web/news/Wikipedia corpus. It
  contains everything the corpus contained — including misspellings.
- **`lexicons/` is a spelling authority** derived from Hunspell dictionaries, then
  filtered for cross-language duplication. It answers "is this a word?"

DRY does not apply: two lists answering two questions are not one rule in two
places. Merging them is a category error, and §2 shows what it would have cost.

---

## 2. Why `lexicons/` differs from `freq/` — measured, per language

Let `derived := freq[:len(lexicon)]`.

| lang | derived == shipped | delta | explanation |
|---|---|---|---|
| pt, de, fr, es, it | **identical, order included** | 0 | nothing to filter (§2.1, §2.2 find no candidates) |
| en | differs | 46 | **exactly the 46 apostrophe words**, 46/46 |
| lb | differs | 5,509 | German/French/English overlap + corpus misspellings |

### 2.1 English: an apostrophe filter, not rot

Of `freq/en.txt`'s top 11,818, exactly 46 contain an apostrophe, and exactly
those 46 are the ones absent. **Zero apostrophe words appear in any bundled
lexicon of any language.** pt/de/fr/es/it have none in range, which is why they
match perfectly — they are not evidence of correctness, they are absence of
evidence.

### 2.2 Luxembourgish: cross-language dedup, and it is deliberate

`NOTICES` records two different sources for lb: the vocabulary from the
**Spellchecker.lu Hunspell dictionary** (EUPL v1.1), the frequencies from the
**Leipzig Corpora Collection** (CC-BY 3.0). Different provenance, different job.

Tested against words that are distinctly Luxembourgish vs. shared with German —
**100% correlation, zero counterexamples**:

| in lexicon | words | also a German word |
|---|---|---|
| **included** | `hunn` `wéi` `gëtt` `iwwer` `zesummen` `ginn` `vun` `maachen` `lëtzebuergesch` | no — all 9 |
| **excluded** | `ass` `eis` `kann` `muss` `och` `mat` `net` `dat` `eng` `sinn` `no` | yes — all 11 |

Across the whole list: a lb word that also exists in German is excluded **87%** of
the time; one that does not, **24%**.

This is coherent, and `LanguageBundle.kt` states the reason outright:

> *Luxembourgish is written by mixing German, French and English words. The Rust
> core already code-switches between active languages, so when the user first
> adds Luxembourgish we silently activate those companions too.*

`COMPANIONS = ["de", "fr", "en"]`. Measured coverage of the 5,509 exclusions:

- **70.1% (3,863) are supplied by the auto-activated de/fr/en lexicons.**
- Of lb's **top-200** exclusions, **86 of 89** are supplied by the bundle.

Putting them in lb's list too would duplicate the same word across four active
lexicons — the actual DRY violation.

### 2.3 What the remaining 1,646 are — and why this nearly shipped a regression

The uncovered remainder is **not** vocabulary. It is:

- **apostrophe forms** — `d'auteur`, `d'leit`, `d'éischt`, `d'stad`, `d'land`
  (§2.1's filter, applied to lb: 564 apostrophe words in freq's top-N, 3 in the
  lexicon);
- **corpus misspellings** — `nët`, `waat`, `gët`, `haat`, `emmer`, `nemmen`,
  `gudd`, `wees`, `giff` — web-crawl noise for `net`, `wat`, `gëtt`, `hat`,
  `ëmmer`, `nëmmen`, `gutt`, `weess`, `géif`.

The Hunspell source rejects these *because it is a spelling authority*. The first
draft of this design would have loaded them into the autocorrect dictionary,
directly violating BR-12 — and `gët` is a one-edit neighbour of `gëtt`, the exact
pair from the swipe defect just fixed under BR-78. It would have made a
just-shipped fix worse.

---

## 3. The one real gap

Apostrophe words are excluded from the bundled lexicons, but the core's own
apostrophe machinery reads *only* those lexicons:

`featherkey-core/src/rank.rs::accent_variants` — *"Real dictionary words in
`prefix`'s exact accent-fold group … (`ive → I've`, `hell → he'll`, `voce →
você`) … **Derived purely from the shipped lexicons via the fold index**"* — feeds
`guarantee_fold_variant`, which reserves a strip slot so a variant is never
crowded out by a commoner plain twin.

Its accent examples work (`você`, `também` are in the lexicons). **Its apostrophe
examples cannot**: `I've` and `he'll` are not in any bundled lexicon. Half of a
documented, tested contract is unreachable because the data was filtered.
`dictionary/src/lib.rs` documents `fold_prefix("dont") → "don't"` — same problem.

The Kotlin shell masks this on Android by adding **device**-dictionary variants
as a post-step (`StripPresenter.accentVariants`), so the OS spell checker often
supplies `don't`. That is not a fix:

- it is suppressed in sensitive fields by BR-26, so contractions vanish there;
- iOS's `BundledLexicon` has no equivalent post-step — the parity gap is real;
- the device spell checker is already known to lie (see the A16 autocorrect
  investigation), so the bundled path is the one that should be authoritative.

**This is the whole defect.** It is ~46 words in English and ~564 in
Luxembourgish, not 5,509, and it is orthogonal to the cross-language filter.

---

## 4. The design

### 4.1 Keep both lists. Keep the filters. Write the rule down.

No asset is deleted, no list is regenerated, `order_lexicons.py` stays. Its
contract — *"Re-order, never re-derive; the word set is a curated decision made
elsewhere"* — is **correct**, and this exercise is evidence for it. What is
missing is that "elsewhere" is nowhere: the curation rules exist only as the
shape of the data.

Add to `core/tools/order_lexicons.py`'s module docstring and to `Lexicons.kt` the
two rules §2 recovered, with their rationale:

1. a word that also belongs to a bundled companion language is carried by that
   language's lexicon, not duplicated (lb ↔ de/fr/en, `LanguageBundle`);
2. the lexicon is a spelling authority, so corpus artefacts are excluded —
   `freq/` is a ranking and is **not** a source of vocabulary.

### 4.2 Fix the apostrophe gap at its source

Admit apostrophe forms to `lexicons/en.txt` and `lexicons/lb.txt`. Scope decided
2026-08-17: **both languages**.

Rule 2 forbids `freq/` as a *source* of vocabulary, and the Hunspell dictionaries
are not vendored here (§7.1). The resolution is that `freq/` supplies
**candidates** while an existing spelling authority supplies **approval** — a
stated, bounded relaxation of rule 2, not a silent one:

> **Admission rule (Luxembourgish — derived).** A word `P'S` from `freq/lb.txt`
> is admitted only if its stem `S` is already in the lb bundled lexicon and `P`
> is a real elision prefix. The stem's presence in the Hunspell-derived lexicon
> *is* the authority check; `freq/` never contributes a word whose stem it had to
> vouch for itself.
>
> **Admission rule (English — enumerated).** A fixed, reviewed list of 46
> contractions, held as a constant in the tool.

**English is not derivable, and pretending otherwise would be the same error
again.** English contractions are suppletive: `won't` ← *will not*, `can't` ←
*cannot*. Measured against the stem rule, only 30 of 46 pass — and those pass by
coincidence (`don`, `won`, `can` happen to be English words) while `isn`, `aren`,
`wasn`, `doesn` are not words at all. A rule with a 65% hit rate whose successes
are accidents is not a rule. English therefore ships as an enumerated constant,
which is defensible precisely because the set is closed, small, and reviewable in
full (§6 of the plan lists all 46). A related wrinkle the enumeration also
sidesteps: `I'm`, `I've`, `I'll`, `I'd` carry a capital `I`, and the lexicons are
otherwise lowercase.

The two mechanisms are kept visibly separate rather than merged behind one
name — the tool has an `ENGLISH_CONTRACTIONS` constant and a `derive_elisions`
function, and the `--check` invariant applies the stem rule to **lb only**.

This is what separates vocabulary from corpus noise, verifiably:

| | admitted | rejected |
|---|---|---|
| `d'éischt` (stem `éischt` ∈ lb lexicon) | ✅ | |
| `d'eischt` (misspelling; stem ∉ lexicon) | | ❌ |
| `d'stad`, `d'kanner`, `d'liewen`, `d'joer` | ✅ | |
| `d'bgl`, `d'qst`, `d'angelina`, `d'italia` (acronyms, names) | | ❌ |

**English — all 46, enumerated and individually reviewable.** Every one is a
well-formed contraction; the set is closed and listed in §6 of the plan. Two of
them, `I've` and `he'll`, are the literal examples in `rank.rs`'s dead doc
comment.

**Luxembourgish — 339.** Of 3,500 apostrophe candidates in `freq/lb.txt`, 1,796
pass the stem check; bounding to those within `freq`'s top 12,000 (the lexicon's
current size, so the change stays proportionate) gives **339**. Rejections break
down as 1,102 stem-only-in-a-companion (rule 1 — German/French carries it), 542
stem-not-in-any-authority (corpus noise), 59 malformed prefix, 1 bare `'`.

Sizes: `en` 11,818 → 11,864; `lb` 12,000 → 12,339. Both within the noise band of
§2's measured cost table — no measurable memory or startup change.

Both sets are produced by a **script committed with the change**, so the
derivation is reproducible and reviewable rather than a hand-edited asset;
`order_lexicons.py` then orders the result and keeps gating it.

### 4.3 Give iOS the device-variant parity, or drop the Kotlin post-step

Out of scope here, recorded in §7 — but §3 shows the two shells disagree today.

---

## 5. The requirement

**BR-80 (new).** Where the app ships more than one word list for a language, each
list's *purpose, source, and selection rule* must be recorded alongside it, and
any filter that removes words from one must be stated with its rationale — so
that a deliberate exclusion cannot be mistaken for data rot, and a list cannot be
regenerated from a source that does not satisfy its purpose.

Priority M. Traces to P-5, OBJ-1.

Justification: this is not a restatement of BR-10/BR-12. Those govern behaviour.
This governs whether the *provenance* of the data behind that behaviour is
knowable. Its absence is precisely what made a correct design read as a defect,
and what nearly caused a BR-12 regression to be shipped as a fix.

---

## 6. How this is verified

**BDD** — `core/features/dictionary.feature`, `@BR-80`: a bundled lexicon offers
the apostrophe form of a typed bare stem.

**TDD, written first, seen to fail** (only §4.2 changes behaviour):

| Test | Asserts | Fails today because |
|---|---|---|
| `accent_variants("ive")` yields `I've` | §3's dead contract | `I've` absent from the lexicon |
| `accent_variants("hell")` yields `he'll` | the doc's own second example | same |
| `fold_prefix("dont")` yields `don't` | `dictionary`'s documented example | same |
| lb: `fold_prefix("deischt")` yields `d'éischt` | the lb half of the same gap | absent |
| **lb lexicon still excludes `net`, `och`, `mat`, `dat`, `eng`, `ass`** | rule 1 is not weakened | passes — guard, must stay green |
| **lb lexicon still excludes `gët`, `nët`, `waat`, `emmer`, `gudd`** | rule 2 / BR-12 — no corpus noise | passes — guard, must stay green |
| **lb lexicon excludes `d'eischt` while containing `d'éischt`** | the admission rule discriminates | both absent today |
| lb excludes `d'bgl`, `d'qst`, `d'angelina`, `d'italia` | acronyms/names stay out | passes — guard |
| every admitted word's stem is in that language's lexicon | the admission rule, as an invariant over the whole set | — |
| en gains exactly 46 words, lb exactly 339 | the change is the reviewed one, nothing else | — |
| every lexicon remains in `freq/` order | `order_lexicons --check` still clean | — |

**Gates:** `bash core/tools/ci-local.sh` clean, `order_lexicons.py --check`
retained, `codemap.py --check`, coverage ≥ 98%.

**Device (§3.1):** `verify-on-device.sh` for IME identity, then type `dont` in an
English field and confirm `don't` is offered **in a password field too** (BR-26
suppresses the device post-step there, so only the bundled path can supply it —
that is the assertion that proves the fix landed in the core and not the OS).

---

## 7. Open decisions and deferrals

1. ~~**§4.2's vocabulary source.**~~ **Resolved 2026-08-17.** Hunspell stays
   un-vendored; §4.2's admission rule uses the existing lexicon as the authority
   and `freq/` only as a candidate source. Vendoring the Hunspell dictionaries
   and generating the sets outright remains the better long-term answer (it would
   also recover the 542 stem-not-in-authority words that are real but rarer
   vocabulary) — deferred, with its licence review (EUPL v1.1 for lb).
2. ~~**Whether lb apostrophe forms are in scope.**~~ **Resolved 2026-08-17: in
   scope**, bounded to 339 by §4.2. The residual risk is that lb's set changes by
   +2.8% against a language stabilised only this week; §6's two regression guards
   and the device check are what hold it.
3. **iOS device-variant parity** (§4.3).
4. **The one-shot companion bundle.** `LanguageBundle.withCompanions` never
   re-applies. A user who removes German after adding lb permanently loses the
   3,863 lb words German was carrying, with no warning. Real, narrow, unmeasured
   — and invisible to every existing test.
6. **Device candidates arrive duplicated per language** (§8, part 1) — `font/en`
   and `font/pt` are the same string ranked twice, so one spell-checker word can
   consume two candidate slots before dedup at cap. Harmless now that §8's fix
   protects the variant, but it wastes ranking depth and makes the warm language
   doubly advantaged. Fix would be to dedupe by surface form in the shell,
   keeping the best-momentum language tag. Unmeasured.
7. **English lexicon words rank far below device candidates** on a device whose
   user writes another language, because `ln(momentum)` for a cold language is
   ≈ −3.0. §8's fix rescues the *variant*, not the general case: typing `hel`
   still shows device candidates ahead of `hello`/`held`. Whether that is
   correct behaviour or a floor that is too punishing is a real open question,
   and it is BR-10's, not this design's.
5. **Vocabulary size.** Measured while investigating: FST lookup is **flat** across
   N = 12k…48k (2.06–2.11 µs) because cost is O(prefix), not O(vocabulary); only
   startup and memory scale (8.2 MB/25.7 ms at 12k → 28.6 MB/86.1 ms at 48k, all
   five languages). So a larger *dictionary* is affordable if a source of clean
   vocabulary exists. `freq/` is not one.

---

## 8. Found during device verification: the guarantee that guaranteed nothing

Shipping §4.2 exposed a second, **pre-existing** defect that had been invisible
because its subject never existed: `guarantee_fold_variant` (and its Kotlin twin
`SuggestionStrip.withGuaranteedVariant`) could not put a variant where the user
could see it. Closes BR-10, not BR-80.

**Symptom.** On a Pixel 8 Pro with `en, pt, lb` active, typing `dont` offered
`font | Sony | dono` — never `don't`. Typing `ive` offered `vive | IgE | ice`.

**Evidence** (temporary `FKStrip` logging at the shell↔core boundary, reverted
after one run — the two consecutive keystrokes that flip the behaviour):

```
dev=[don't/en, font/en, song/en, Sony/en, done/en]
core=[don't, font, dont, song, Sony, done]                       don't #1  ✅

dev=[don't/en, font/en, …, font/pt, Sony/pt, dono/pt, Rony/pt, fonte/pt]
core=[font, Sony, dono, Rony, fonte, don't, dont, song, done]    don't #6  ❌
```

**Root cause, two parts.**

1. The OS spell checker returns the *same surface words tagged for more than one
   language* (`font/en` **and** `font/pt`). This user writes Portuguese, so the
   `pt` copies carry warm momentum while `en` sits near its floor; the duplicates
   sweep the top of the ranking.
2. `guarantee_fold_variant` built its `shown` set from **all** of `ranked` — and
   `ranked` is `MAX_SUGGESTIONS` (16) deep while the strip shows three. A variant
   crowded down to index 6 therefore counted as "already shown" and the guarantee
   returned untouched. It no-opped in exactly the crowded case it exists for.

**Fix.** A *slot*, not a mention: a variant ranked below `GUARANTEED_SLOT` (1) is
**promoted** to it — moved, not copied, so the ranked entry keeps its score — and
one already inside the visible window is left alone so a promotion never spends a
second slot on the same job. Applied identically to both twins, which are
documented as mirrors and must stay in step.

Part 1 is left alone deliberately: ranking the same word under two languages is
how momentum is *supposed* to arbitrate, and the harm came entirely from part 2.
Deduplicating device candidates by surface form is recorded in §7.6 instead.

**Why this was invisible until now.** Before §4.2, no bundled lexicon contained
an apostrophe form, so `accent_variants` always returned empty and the guarantee
never had anything to place. The data fix gave it a subject, and the subject
immediately exposed the bug.

## Audit log

### Pass 1 — 🚧 Incomplete (design refuted, rewritten)

**Gaps found.** The design's §1.3 root-cause claim — *"no set is curated; the
premise `order_lexicons.py` defers to is false"* — was inferred from "100% of
lexicon words appear in `freq/`". That only proves *subset*, not *arbitrary
subset*. The inference was invalid and the conclusion was wrong.

Evidence that refuted it, gathered during this pass:

- `NOTICES:4-21` — lb's two lists have **different sources**: Hunspell (EUPL
  v1.1) for vocabulary, Leipzig corpus (CC-BY 3.0) for frequency. The design had
  not read `NOTICES` at all.
- en's 46 "missing" words are **exactly** its 46 apostrophe words (46/46); zero
  apostrophe words exist in any bundled lexicon.
- lb exclusion vs. German membership: **100% correlation on a 20-word probe, zero
  counterexamples**; 87% vs 24% across the full list.
- `LanguageBundle.kt` — lb auto-activates `de, fr, en` *because* "Luxembourgish is
  written by mixing German, French and English words". **70.1%** of lb's
  exclusions, and **86 of its top-200**, are carried by that bundle.
- The uncovered remainder is apostrophe forms plus **corpus misspellings**
  (`gët`, `nët`, `waat`, `emmer`, `gudd`). The rejected design would have loaded
  these into the autocorrect dictionary — a direct BR-12 regression, and `gët` is
  one edit from `gëtt`, the exact pair from the BR-78 fix shipped this week.

Two further breakages the rejected design had missed: `NOTICES` attributes a
file it would have deleted, and `apps/ios/FeatherKey.xcodeproj/project.pbxproj`
references `lexicons` as a Resources build phase — the iOS build would have
broken.

**Changed.** Design rewritten end to end: conclusion inverted (keep both lists,
keep both filters, delete nothing), scope narrowed from 5,555 words to the
apostrophe gap (§3), BR-80 restated from "one definition" to "recorded
provenance", §6 gained two regression guards that must stay green (lb still
excludes German-shared words; lb still excludes corpus misspellings), and §7
records four deferrals plus the open decision blocking the plan phase.

**Method note.** The refuting evidence came from asking "what would make this
data correct?" rather than "how did this data rot?" — the second question assumes
its answer. `NOTICES` and `LanguageBundle.kt` were both one grep away and neither
was consulted before the design was written.

### Pass 2 — ⚠️ Design sound, blocked on an input decision

**Verified.** Every §2 claim re-derived from the assets in this pass (counts,
correlations, coverage percentages quoted inline). §3's dead-contract claim
verified by reading `rank.rs::accent_variants`, `guarantee_fold_variant`, and
`StripPresenter.accentVariants` — the core path reads only bundled lexicons; the
device post-step is Android-only and BR-26-suppressed.

**Not verified.** No code has been written and no test run — this is the design
phase. §4.2 cannot proceed to a plan until §7.1 (where the added vocabulary
legitimately comes from) is decided, because rule 2 forbids the only word source
currently in the repo.

**Verdict:** design complete and evidenced; **plan phase blocked on §7.1**.

### Pass 3 — ✅ Complete and verified (design phase)

**Trigger.** §7.1/§7.2 resolved by the user: scope is English **and**
Luxembourgish.

**Gap found and closed.** Choosing lb re-opened the §7.1 blocker, because rule 2
forbids `freq/` as a vocabulary source and lb's `d'` forms exist nowhere else in
the repo. Resolving it by simply taking `freq`'s apostrophe words would have
re-committed Pass 1's exact error at smaller scale — `d'eischt`, `d'grondsteier`,
`d'bühn` and 542 other stem-unverifiable strings sit in that candidate list
alongside the real words.

**Changed.** §4.2 now carries an explicit **admission rule** (stem must be in the
language's own lexicon) declared as a *bounded relaxation* of rule 2 rather than
an unstated exception; the counts are derived, not estimated (3,500 candidates →
1,796 stem-valid → **339** within the size bound; rejections itemised by reason);
§7.1/§7.2 marked resolved with the un-vendored-Hunspell option kept as the better
long-term answer and its cost named; §6 gained four rows, including the
discriminating test (`d'éischt` in, `d'eischt` out) that fails today in both
directions and is the single best evidence the rule works.

**Evidence.** Admission rule executed against the real assets this pass:
`d'éischt`/`d'stad`/`d'kanner`/`d'liewen` admitted; `d'eischt`/`d'bgl`/`d'qst`/
`d'angelina`/`d'italia` rejected. English set enumerated in full — 46 words, all
well-formed contractions, zero without an apostrophe.

**Not verified.** No code written, no test run — correct for this phase. The
`+46`/`+339` counts are computed from today's assets and must be re-asserted by a
test in the build phase rather than trusted from here (§6 row 10).

**Verdict:** ✅ design complete and verified. Proceed to the plan phase.
