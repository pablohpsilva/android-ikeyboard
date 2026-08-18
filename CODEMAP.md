# CODEMAP — what this codebase already contains

<!-- GENERATED FILE — DO NOT EDIT BY HAND.
     Source of truth: the code itself. Regenerate with:
         python3 core/tools/codemap.py
     CI and core/tools/ci-local.sh fail if this file is stale. -->

**Purpose.** Answer *"do we already have this?"* and *"where does new code
belong?"* without reading the repository. Consult this file **before** any
design, plan, or implementation — reimplementing something that already exists
is the failure this index prevents (CLAUDE.md §2).

**How to query it — grep, do not read the whole file:**

```bash
grep -n 'YourSymbol'            CODEMAP.md   # does this already exist, and where?
grep -n -A 30 '^### featherkey-dictionary$' CODEMAP.md   # one crate's full surface
sed -n '/^## 1\./,/^## 2\./p'  CODEMAP.md   # the crate map only (read this first)
grep -n 'BR-42'                 CODEMAP.md   # which crate/feature serves a requirement
```

**What it is not:** not a specification and not a rustdoc replacement. The
authorities remain `BUSINESS_REQUIREMENTS.md` (what & why),
`SOFTWARE_ENGINEERING.md` (how), `ARCHITECTURE.md` (rules), and `cargo doc`
(exact API). This file is the *fast lookup* over them.

**What is indexed.** Rust: `pub` items, inherent `impl` methods, and the methods
of `pub trait`s (the ports — they carry no `pub` keyword but are public by
definition). Kotlin: non-`private`/`internal` declarations, type members, and
public `companion object` members (the factory functions, indexed under their
enclosing type). `#[cfg(test)]` code and function-local bindings are excluded.

**Caveats.** Extraction is syntactic and indentation-based, not a compiler.
`pub(crate)` is excluded as non-public. Items marked `(internal)` are `pub` but
live in a private module and are not re-exported at the crate root: they exist —
extend them rather than writing a second copy — but reaching them from another
crate needs a `pub use` first. Everything that exists is listed, internal or not;
silence about something real is the one answer this index must never give.


## 1. Rust core — crate map

36 crates in the `core/` Cargo workspace. Layers run inward:
`foundation` → `port` → `domain` → `adapter` → `composition`; a crate may
only depend on the same or an inner layer (ARCHITECTURE.md §3.2, ADR-12).

| Crate | Layer | Its one job | Depends on |
|---|---|---|---|
| `featherkey-crash-guard` | adapter | Isolate panics at the FFI seam and provide safe-mode fallback. | — |
| `featherkey-secure-store` | adapter | Encrypt and persist all personal data — implements the `SecureStore` port; redb + AES-256-GCM. | contracts |
| `featherkey-core` | composition | Be the composition root — wire the domain crates behind the `contracts` ports and present one narrow, UniFFI-ready use-case API to the shell. | autocorrect, autocorrect-gate, candidate-ranker, context, contracts, correction-events, corrections, diagnostics, dictionary, easter-egg, editing, emoji, fold, gesture, input-decoder, kernel, keymap, language-momentum, layout-engine, locale-manager, neural-lm, neural-ranker, neural-tap, personalization, prediction, propercase, secure-store, sensitive-context, smart-typing, tap-sequence, touch-model, word-standing |
| `featherkey-autocorrect` | domain | Decide a correction for a typed token, never clobbering a word the user clearly intended (no-clobber policy, BR-12). | candidate-ranker, contracts, dictionary, language-momentum, locale-manager, personalization, word-standing |
| `featherkey-autocorrect-gate` | domain | Decide whether to trust an autocorrect — a tiny per-user neural gate over the structural features of one correction decision (`GateFeatures`). | contracts, nn |
| `featherkey-candidate-ranker` | domain | Merge and rank candidates from all sources using language momentum. | contracts, language-momentum |
| `featherkey-context` | domain | On-device next-word (bigram) model, persisted encrypted under PersonalLm via the SecureStore port. | contracts |
| `featherkey-correction-events` | domain | Derive learning signals from the user's correction behaviour — a fixed one-slot lookback over the shell's editing events. | — |
| `featherkey-corrections` | domain | On-device correction-signal model (strip-pick prefs + unwanted words), persisted encrypted under Corrections. | contracts |
| `featherkey-diagnostics` | domain | Maintain the opt-in, content-free local diagnostics ring buffer — recording *what happened, never what was typed*. | contracts |
| `featherkey-dictionary` | domain | Look words up in compact per-language lexicons — exact, prefix, and one-edit fuzzy. | fold |
| `featherkey-easter-egg` | domain | Latch a repeating count of user taps and reveal a fixed message on every seventh (BR-75). | — |
| `featherkey-editing` | domain | Model grapheme- and word-aware cursor movement and text-selection operations as pure functions. | — |
| `featherkey-emoji` | domain | The bundled emoji catalog and the recently-used model, persisted encrypted under EmojiRecents. | contracts |
| `featherkey-fold` | domain | Match-folding (lowercase, strip diacritics + apostrophes): the Rust twin of the Kotlin Diacritics object. | — |
| `featherkey-gesture` | domain | Decode a swipe/glide path into ranked words — SHARK²-style location+shape scoring over a prebuilt vocabulary index. | fold, word-standing |
| `featherkey-input-decoder` | domain | Map touch coordinates + key geometry + touch-model into the intended key and a ranked candidate set — the accuracy engine. | kernel, layout-engine, touch-model |
| `featherkey-keymap` | domain | Long-press accent alternates for the Latin letters, ordered by the active languages — the single source of which variants a key offers (BR-72). | — |
| `featherkey-language-momentum` | domain | Recency-weighted per-language momentum: which language the user is writing in now. | — |
| `featherkey-layout-engine` | domain | Provide keyboard-key layout geometry (alpha/numeric/symbol pages, key rectangles and centers) with an RTL-ready direction marker (ADR-16). | kernel |
| `featherkey-locale-manager` | domain | Track the ordered set of active languages and identify, per word, which active language it belongs to (lightweight statistical language-ID). | dictionary |
| `featherkey-neural-lm` | domain | Own the bounded per-user `Vocab` (word ↔ index map) that a tiny on-device embedding next-word LM trains and predicts over. | context, contracts, nn |
| `featherkey-neural-ranker` | domain | Tiny neural re-ranker: a 9-slot feature vector (including the confidence-gated lm_logprob LM term) and a cold-start prior that reproduces the linear candidate ranking. | contracts, nn |
| `featherkey-neural-tap` | domain | Learn a per-user coordinate warp — a bounded `(Δx, Δy)` pixel shift over a normalized tap position `(nx, ny)` in `[-1,1]` — that generalizes a person's systematic tap bias across keys, rather than per-key. | contracts, nn |
| `featherkey-nn` | domain | Tiny, dependency-free neural substrate — 1-hidden-layer MLP | — |
| `featherkey-personalization` | domain | Learn the user's vocabulary/whitelist and own the user dictionary — the sole writer of the lexical learned-data domain (`Namespace::UserDict`, ADR-14). | contracts, word-standing |
| `featherkey-prediction` | domain | Rank prefix-completion suggestions from the active-language lexicons behind the `Predictor` port. | context, contracts, dictionary, fold |
| `featherkey-propercase` | domain | Proper-noun capitalization decision: fold-keyed lexicon lookup with a common-word guard. | fold |
| `featherkey-sensitive-context` | domain | Decide whether the current editor field is sensitive and must therefore suppress learning and prediction (the BR-26 gate). | contracts |
| `featherkey-smart-typing` | domain | Decide capitalization and punctuation as pure, deterministic | — |
| `featherkey-tap-sequence` | domain | decide which real words a *sequence* of ambiguous taps explains. | — |
| `featherkey-touch-model` | domain | Maintain the per-user adaptive tap-distribution model — the sole writer of tap geometry (ADR-14). | contracts, kernel |
| `featherkey-word-standing` | domain | Decide whether a learned word has earned the right to veto an autocorrect (BR-77). | — |
| `featherkey-kernel` | foundation | Define shared value objects and error types that cross module boundaries — no logic, no dependencies. | — |
| `featherkey-contracts` | port | Define the port traits (driven & driving) that domain crates depend on instead of adapters — no logic, no dependencies beyond `kernel` (ADR-12). | kernel |
| `uniffi-bindgen-tool` | tooling | Standalone UniFFI bindgen CLI, split out of featherkey-core so the shipped crate does not carry the cli feature tree. | — |

## 2. Android app — module map

Gradle modules under `apps/android/`. The Kotlin shell holds platform
concerns only; typing logic belongs in the Rust core (SEDD §5.5 rule 2).

| Module | Packages | Source files | Test files |
|---|---|---|---|
| `:accessibility-adapter` | `com.featherkey.a11y` | 1 | 0 |
| `:app` | `com.featherkey.app` | 1 | 0 |
| `:ffi-bridge` | `com.featherkey.ffi` | 1 | 1 |
| `:ime-service` | `com.featherkey.ime`, `com.featherkey.ime.input` | 20 | 9 |
| `:keyboard-view` | `com.featherkey.keyboard`, `com.featherkey.keyboard.render` | 17 | 6 |
| `:onboarding` | `com.featherkey.onboarding` | 4 | 1 |
| `:platform-services` | `com.featherkey.platform` | 14 | 8 |
| `:settings-ui` | `com.featherkey.settings`, `com.featherkey.settings.sections` | 10 | 0 |

## 3. Rust crates — public surface

### featherkey-autocorrect

- **Path:** `core/crates/autocorrect` — **Layer:** domain
- **One job:** Decide a correction for a typed token, never clobbering a word the user clearly intended (no-clobber policy, BR-12).
- **Depends on:** `featherkey-candidate-ranker`, `featherkey-contracts`, `featherkey-dictionary`, `featherkey-language-momentum`, `featherkey-locale-manager`, `featherkey-personalization`, `featherkey-word-standing`
- **Serves:** BR-12, BR-15, BR-18, BR-45
- **Structs:** `AvailableCorrection`, `CorrectionAssessment`, `LexiconPack`, `NoClobberCorrector`
- **Constants:** `CORE_FUZZY_PRIOR`
- **Methods:** `NoClobberCorrector::assess`, `NoClobberCorrector::new`
- **Integration tests:** `tests/live_policy.rs`, `tests/no_clobber.rs`

### featherkey-autocorrect-gate

- **Path:** `core/crates/autocorrect-gate` — **Layer:** domain
- **One job:** Decide whether to trust an autocorrect — a tiny per-user neural gate over the structural features of one correction decision (`GateFeatures`).
- **Depends on:** `featherkey-contracts`, `featherkey-nn`
- **Serves:** BR-12, BR-13, BR-15, BR-22, BR-26, BR-46
- **Structs:** `AutocorrectGate`, `GateFeatures`
- **Constants:** `GATE_LR`, `INPUTS`, `RESIDUAL_BOUND`
- **Methods:** `AutocorrectGate::from_prior`, `AutocorrectGate::load`, `AutocorrectGate::persist`, `AutocorrectGate::reinforce`, `AutocorrectGate::residual`, `GateFeatures::to_array`

### featherkey-candidate-ranker

- **Path:** `core/crates/candidate-ranker` — **Layer:** domain
- **One job:** Merge and rank candidates from all sources using language momentum.
- **Depends on:** `featherkey-contracts`, `featherkey-language-momentum`
- **Free functions:** `positional_score`, `rank`, `rank_by`, `rank_with_bias`, `score`
- **Constants:** `LM_WEIGHT_LANG`, `SOURCE_PRIOR_DEVICE`, `SOURCE_PRIOR_LEXICON`
- ⚠️ **No README.md** — add one (ARCHITECTURE.md §5.2 crate anatomy).

### featherkey-context

- **Path:** `core/crates/context` — **Layer:** domain
- **One job:** On-device next-word (bigram) model, persisted encrypted under PersonalLm via the SecureStore port.
- **Depends on:** `featherkey-contracts`
- **Structs:** `Context`
- **Free functions:** `is_learnable`, `is_storable`
- **Constants:** `MIN_TOKEN_CHARS`
- **Methods:** `Context::import`, `Context::is_empty`, `Context::load`, `Context::new`, `Context::next_counts`, `Context::next_words`, `Context::persist`, `Context::record`
- ⚠️ **No README.md** — add one (ARCHITECTURE.md §5.2 crate anatomy).

### featherkey-contracts

- **Path:** `core/crates/contracts` — **Layer:** port
- **One job:** Define the port traits (driven & driving) that domain crates depend on instead of adapters — no logic, no dependencies beyond `kernel` (ADR-12).
- **Depends on:** `featherkey-kernel`
- **Traits (ports):** `AutoCorrect`, `Clock`, `Predictor`, `SecureStore`, `SensitiveContextSource`
- **Structs:** `Candidate`, `Correction`, `DeviceHints`, `RankedCandidate`, `Suggestion`, `Suggestions`, `Token`, `TypingContext`
- **Enums:** `Namespace`, `Source`, `StoreError`
- **Methods:** `AutoCorrect::correct`, `Clock::now_millis`, `Namespace::as_str`, `Predictor::suggest`, `SecureStore::get`, `SecureStore::put`, `SensitiveContextSource::is_sensitive`

### featherkey-core

- **Path:** `core/crates/featherkey-core` — **Layer:** composition
- **One job:** Be the composition root — wire the domain crates behind the `contracts` ports and present one narrow, UniFFI-ready use-case API to the shell.
- **Depends on:** `featherkey-autocorrect`, `featherkey-autocorrect-gate`, `featherkey-candidate-ranker`, `featherkey-context`, `featherkey-contracts`, `featherkey-correction-events`, `featherkey-corrections`, `featherkey-diagnostics`, `featherkey-dictionary`, `featherkey-easter-egg`, `featherkey-editing`, `featherkey-emoji`, `featherkey-fold`, `featherkey-gesture`, `featherkey-input-decoder`, `featherkey-kernel`, `featherkey-keymap`, `featherkey-language-momentum`, `featherkey-layout-engine`, `featherkey-locale-manager`, `featherkey-neural-lm`, `featherkey-neural-ranker`, `featherkey-neural-tap`, `featherkey-personalization`, `featherkey-prediction`, `featherkey-propercase`, `featherkey-secure-store`, `featherkey-sensitive-context`, `featherkey-smart-typing`, `featherkey-tap-sequence`, `featherkey-touch-model`, `featherkey-word-standing` — **external:** `thiserror`, `uniffi`
- **Serves:** BR-5, BR-7, BR-8, BR-10, BR-12, BR-16, BR-26
- **Traits (ports):** `SensitiveField` *(internal)*
- **Structs:** `DecodeResult`, `EasterEgg` *(internal)*, `FeatherKeyCore`, `FfiCandidate` *(internal)*, `FfiCorrection` *(internal)*, `FfiDecode` *(internal)*, `FfiDiagnosticEvent` *(internal)*, `FfiDialKey` *(internal)*, `FfiEmojiCategory` *(internal)*, `FfiKey` *(internal)*, `FfiPoint` *(internal)*, `FfiRankCandidate` *(internal)*, `FfiRanked` *(internal)*, `FfiSelection` *(internal)*, `FfiSeparatorKey` *(internal)*, `FfiSuggestion` *(internal)*, `FfiSwipeBias` *(internal)*, `FfiTapOffset` *(internal)*, `FfiTransition` *(internal)*, `FfiWordFreq` *(internal)*, `KeyCandidate`, `KeyboardCore` *(internal)*, `LanguagePack` *(internal)*, `LayoutKey`, `RecentWords` *(internal)*, `SystemClock` *(internal)*
- **Enums:** `AutocorrectOutcome`, `FeatherKeyError`, `FfiAutocorrectOutcome` *(internal)*, `FfiCorrectionSignal` *(internal)*, `FfiError` *(internal)*, `FfiLatinLayout` *(internal)*, `FfiShiftMode` *(internal)*, `FfiSource` *(internal)*
- **Free functions:** `map_latin` *(internal)*
- **Methods:** `EasterEgg::new` *(internal)*, `EasterEgg::tap` *(internal)*, `FeatherKeyCore::active_languages`, `FeatherKeyCore::add_to_dictionary`, `FeatherKeyCore::alternates_for`, `FeatherKeyCore::auto_capitalize`, `FeatherKeyCore::buffered_taps`, `FeatherKeyCore::choose_correction`, `FeatherKeyCore::collapses_preceding_space`, `FeatherKeyCore::context_next_words`, `FeatherKeyCore::correction_clear`, `FeatherKeyCore::correction_expire_withheld`, `FeatherKeyCore::correction_note_withheld`, `FeatherKeyCore::correction_on_autocorrect`, `FeatherKeyCore::correction_on_backspace_undo`, `FeatherKeyCore::correction_on_delete_retype`, `FeatherKeyCore::correction_on_manual_word`, `FeatherKeyCore::correction_on_suggestion_picked`, `FeatherKeyCore::correction_pref_count`, `FeatherKeyCore::correction_reset`, `FeatherKeyCore::correction_unwanted_count`, `FeatherKeyCore::cursor_left`, `FeatherKeyCore::cursor_right`, `FeatherKeyCore::cursor_word_left`, `FeatherKeyCore::cursor_word_right`, `FeatherKeyCore::decimal_separator`, `FeatherKeyCore::decode`, `FeatherKeyCore::decode_gesture`, `FeatherKeyCore::diagnostics_snapshot`, `FeatherKeyCore::dialpad_rows`, `FeatherKeyCore::double_space_period`, `FeatherKeyCore::emoji_categories`, `FeatherKeyCore::emoji_recents`, `FeatherKeyCore::import_context`, `FeatherKeyCore::import_emoji_recents`, `FeatherKeyCore::import_frequencies`, `FeatherKeyCore::knows_word`, `FeatherKeyCore::language_weight`, `FeatherKeyCore::layout_keys`, `FeatherKeyCore::learn_word`, `FeatherKeyCore::learned_frequencies`, `FeatherKeyCore::match_case`, `FeatherKeyCore::new`, `FeatherKeyCore::observe_autocorrect_outcome`, `FeatherKeyCore::observe_delete_retype`, `FeatherKeyCore::observe_language`, `FeatherKeyCore::observe_strip_pick`, `FeatherKeyCore::observe_swipe_replaced`, `FeatherKeyCore::observe_tap`, `FeatherKeyCore::persist`, `FeatherKeyCore::preceding_word_starts_sentence`, `FeatherKeyCore::rank_candidates`, `FeatherKeyCore::rank_suggestions`, `FeatherKeyCore::record_emoji_use`, `FeatherKeyCore::restore`, `FeatherKeyCore::select_word_at`, `FeatherKeyCore::set_active_languages`, `FeatherKeyCore::set_diagnostics_enabled`, `FeatherKeyCore::set_latin_layout`, `FeatherKeyCore::set_layout`, `FeatherKeyCore::smart_quote`, `FeatherKeyCore::suggest`, `FeatherKeyCore::swipe_bias`, `FeatherKeyCore::tap_offsets`, `FeatherKeyCore::use_alpha_layout`, `FeatherKeyCore::use_numeric_layout`, `FeatherKeyCore::use_symbols_layout`, `FeatherKeyCore::word_frequency`, `KeyboardCore::active_languages` *(internal)*, `KeyboardCore::add_to_dictionary` *(internal)*, `KeyboardCore::alternates_for` *(internal)*, `KeyboardCore::auto_capitalize` *(internal)*, `KeyboardCore::choose_correction` *(internal)*, `KeyboardCore::collapses_preceding_space` *(internal)*, `KeyboardCore::correct` *(internal)*, `KeyboardCore::correction_clear` *(internal)*, `KeyboardCore::correction_expire_withheld` *(internal)*, `KeyboardCore::correction_note_withheld` *(internal)*, `KeyboardCore::correction_on_autocorrect` *(internal)*, `KeyboardCore::correction_on_backspace_undo` *(internal)*, `KeyboardCore::correction_on_delete_retype` *(internal)*, `KeyboardCore::correction_on_manual_word` *(internal)*, `KeyboardCore::correction_on_suggestion_picked` *(internal)*, `KeyboardCore::correction_reset` *(internal)*, `KeyboardCore::cursor_left` *(internal)*, `KeyboardCore::cursor_right` *(internal)*, `KeyboardCore::cursor_word_left` *(internal)*, `KeyboardCore::cursor_word_right` *(internal)*, `KeyboardCore::decimal_separator` *(internal)*, `KeyboardCore::decode` *(internal)*, `KeyboardCore::decode_gesture` *(internal)*, `KeyboardCore::diagnostics_snapshot` *(internal)*, `KeyboardCore::dialpad_keys` *(internal)*, `KeyboardCore::double_space_period` *(internal)*, `KeyboardCore::emoji_categories` *(internal)*, `KeyboardCore::emoji_recents` *(internal)*, `KeyboardCore::import_context` *(internal)*, `KeyboardCore::import_emoji_recents` *(internal)*, `KeyboardCore::import_frequencies` *(internal)*, `KeyboardCore::layout_keys` *(internal)*, `KeyboardCore::learn_word` *(internal)*, `KeyboardCore::learned_frequencies` *(internal)*, `KeyboardCore::match_case` *(internal)*, `KeyboardCore::observe_autocorrect_outcome` *(internal)*, `KeyboardCore::observe_delete_retype` *(internal)*, `KeyboardCore::observe_language` *(internal)*, `KeyboardCore::observe_proper_noun` *(internal)*, `KeyboardCore::observe_strip_pick` *(internal)*, `KeyboardCore::observe_swipe_replaced` *(internal)*, `KeyboardCore::observe_tap` *(internal)*, `KeyboardCore::open` *(internal)*, `KeyboardCore::persist` *(internal)*, `KeyboardCore::preceding_word_starts_sentence` *(internal)*, `KeyboardCore::proper_case` *(internal)*, `KeyboardCore::rank` *(internal)*, `KeyboardCore::rank_suggestions` *(internal)*, `KeyboardCore::record_emoji_use` *(internal)*, `KeyboardCore::select_word_at` *(internal)*, `KeyboardCore::set_active_languages` *(internal)*, `KeyboardCore::set_diagnostics_enabled` *(internal)*, `KeyboardCore::set_latin_layout` *(internal)*, `KeyboardCore::shift_after_auto_caps` *(internal)*, `KeyboardCore::shift_after_letter` *(internal)*, `KeyboardCore::shift_on_tap` *(internal)*, `KeyboardCore::smart_quote` *(internal)*, `KeyboardCore::suggest` *(internal)*, `KeyboardCore::swipe_bias` *(internal)*, `KeyboardCore::tap_offsets` *(internal)*, `KeyboardCore::use_alpha_layout` *(internal)*, `KeyboardCore::use_numeric_layout` *(internal)*, `KeyboardCore::use_symbols_layout` *(internal)*, `RecentWords::new` *(internal)*, `RecentWords::push` *(internal)*, `RecentWords::two_word_context` *(internal)*, `SensitiveField::is_sensitive` *(internal)*, `crate::observe_proper_noun` *(internal)*, `crate::proper_case` *(internal)*
- **Integration tests:** `tests/autocorrect_gate.rs`, `tests/composition.rs`, `tests/e2_sensitive_ordering.rs`, `tests/neural_learning.rs`, `tests/neural_persistence.rs`, `tests/real_lexicons.rs`, `tests/strip_acceptance.rs`, `tests/w6b_ranking_reflects_learning.rs`

### featherkey-correction-events

- **Path:** `core/crates/correction-events` — **Layer:** domain
- **One job:** Derive learning signals from the user's correction behaviour — a fixed one-slot lookback over the shell's editing events.
- **Depends on:** nothing (leaf)
- **Structs:** `CorrectionDetector`
- **Enums:** `CorrectionSignal`, `Outcome`
- **Methods:** `CorrectionDetector::clear`, `CorrectionDetector::expire_withheld`, `CorrectionDetector::note_withheld`, `CorrectionDetector::on_autocorrect`, `CorrectionDetector::on_backspace_undo`, `CorrectionDetector::on_delete_retype`, `CorrectionDetector::on_manual_word`, `CorrectionDetector::on_suggestion_picked`, `CorrectionDetector::reset`

### featherkey-corrections

- **Path:** `core/crates/corrections` — **Layer:** domain
- **One job:** On-device correction-signal model (strip-pick prefs + unwanted words), persisted encrypted under Corrections.
- **Depends on:** `featherkey-contracts`
- **Structs:** `Corrections`
- **Methods:** `Corrections::import_prefs`, `Corrections::import_unwanted`, `Corrections::load`, `Corrections::new`, `Corrections::note_pick`, `Corrections::note_unwanted`, `Corrections::persist`, `Corrections::pref_count`, `Corrections::unwanted_count`
- ⚠️ **No README.md** — add one (ARCHITECTURE.md §5.2 crate anatomy).

### featherkey-crash-guard

- **Path:** `core/crates/crash-guard` — **Layer:** adapter
- **One job:** Isolate panics at the FFI seam and provide safe-mode fallback.
- **Depends on:** nothing (leaf)
- **Serves:** BR-29, BR-30, BR-31
- **Enums:** `GuardError`
- **Free functions:** `guard`, `guard_result`

### featherkey-diagnostics

- **Path:** `core/crates/diagnostics` — **Layer:** domain
- **One job:** Maintain the opt-in, content-free local diagnostics ring buffer — recording *what happened, never what was typed*.
- **Depends on:** `featherkey-contracts`
- **Serves:** BR-60, BR-61
- **Structs:** `DiagnosticEvent`, `Diagnostics`
- **Enums:** `DiagnosticCode`, `DiagnosticsError`
- **Methods:** `C::capacity`, `C::is_empty`, `C::len`, `C::new`, `C::record`, `C::snapshot`, `DiagnosticEvent::at_millis`, `DiagnosticEvent::code`

### featherkey-dictionary

- **Path:** `core/crates/dictionary` — **Layer:** domain
- **One job:** Look words up in compact per-language lexicons — exact, prefix, and one-edit fuzzy.
- **Depends on:** `featherkey-fold` — **external:** `fst`
- **Serves:** BR-10, BR-12
- **Structs:** `Dictionary`
- **Enums:** `DictionaryError`
- **Constants:** `MAX_COMPLETIONS`
- **Methods:** `Dictionary::contains`, `Dictionary::fold_prefix`, `Dictionary::from_sorted_words`, `Dictionary::fuzzy`, `Dictionary::prefix`
- **Integration tests:** `tests/lookup.rs`

### featherkey-easter-egg

- **Path:** `core/crates/easter-egg` — **Layer:** domain
- **One job:** Latch a repeating count of user taps and reveal a fixed message on every seventh (BR-75).
- **Depends on:** nothing (leaf)
- **Structs:** `TapLatch`
- **Constants:** `MESSAGE`, `TAPS_TO_REVEAL`
- **Methods:** `TapLatch::new`, `TapLatch::pending`, `TapLatch::tap`
- ⚠️ **No README.md** — add one (ARCHITECTURE.md §5.2 crate anatomy).

### featherkey-editing

- **Path:** `core/crates/editing` — **Layer:** domain
- **One job:** Model grapheme- and word-aware cursor movement and text-selection operations as pure functions.
- **Depends on:** nothing (leaf) — **external:** `unicode-segmentation`
- **Serves:** BR-49
- **Enums:** `EditError`
- **Free functions:** `move_left`, `move_right`, `select_word`, `word_left`, `word_right`
- **Integration tests:** `tests/cursor_editing.rs`

### featherkey-emoji

- **Path:** `core/crates/emoji` — **Layer:** domain
- **One job:** The bundled emoji catalog and the recently-used model, persisted encrypted under EmojiRecents.
- **Depends on:** `featherkey-contracts`
- **Serves:** BR-44
- **Structs:** `EmojiCategory`, `Recents`
- **Free functions:** `categories`
- **Methods:** `Recents::import`, `Recents::list`, `Recents::load`, `Recents::new`, `Recents::persist`, `Recents::record`

### featherkey-fold

- **Path:** `core/crates/fold` — **Layer:** domain
- **One job:** Match-folding (lowercase, strip diacritics + apostrophes): the Rust twin of the Kotlin Diacritics object.
- **Depends on:** nothing (leaf) — **external:** `unicode-normalization`
- **Free functions:** `fold`, `fold_char`
- ⚠️ **No README.md** — add one (ARCHITECTURE.md §5.2 crate anatomy).

### featherkey-gesture

- **Path:** `core/crates/gesture` — **Layer:** domain
- **One job:** Decode a swipe/glide path into ranked words — SHARK²-style location+shape scoring over a prebuilt vocabulary index.
- **Depends on:** `featherkey-fold`, `featherkey-word-standing`
- **Structs:** `GestureIndex`, `Point`
- **Free functions:** `decode`, `key_path`, `standing_discount`
- **Methods:** `GestureIndex::build`, `GestureIndex::is_empty`

### featherkey-input-decoder

- **Path:** `core/crates/input-decoder` — **Layer:** domain
- **One job:** Map touch coordinates + key geometry + touch-model into the intended key and a ranked candidate set — the accuracy engine.
- **Depends on:** `featherkey-kernel`, `featherkey-layout-engine`, `featherkey-touch-model`
- **Serves:** BR-5, BR-6, BR-7, BR-46
- **Traits (ports):** `InputDecoder`
- **Structs:** `KeyCandidates`, `NearestKeyDecoder`
- **Methods:** `InputDecoder::decode`, `KeyCandidates::best`, `KeyCandidates::ranked`, `NearestKeyDecoder::new`
- **Integration tests:** `tests/tracer_bullet.rs`

### featherkey-kernel

- **Path:** `core/crates/kernel` — **Layer:** foundation
- **One job:** Define shared value objects and error types that cross module boundaries — no logic, no dependencies.
- **Depends on:** nothing (leaf)
- **Structs:** `Confidence`, `KeyId`, `TouchPoint`
- **Enums:** `CoreError`
- **Methods:** `Confidence::new`, `Confidence::value`, `KeyId::ch`, `TouchPoint::new`

### featherkey-keymap

- **Path:** `core/crates/keymap` — **Layer:** domain
- **One job:** Long-press accent alternates for the Latin letters, ordered by the active languages — the single source of which variants a key offers (BR-72).
- **Depends on:** nothing (leaf)
- **Serves:** BR-18, BR-72
- **Free functions:** `alternates_for`, `has_alternates`

### featherkey-language-momentum

- **Path:** `core/crates/language-momentum` — **Layer:** domain
- **One job:** Recency-weighted per-language momentum: which language the user is writing in now.
- **Depends on:** nothing (leaf)
- **Structs:** `Momentum`
- **Constants:** `DECAY`, `FLOOR`, `HEAD_START`
- **Methods:** `Momentum::new`, `Momentum::observe`, `Momentum::set_languages`, `Momentum::weight_of`
- ⚠️ **No README.md** — add one (ARCHITECTURE.md §5.2 crate anatomy).

### featherkey-layout-engine

- **Path:** `core/crates/layout-engine` — **Layer:** domain
- **One job:** Provide keyboard-key layout geometry (alpha/numeric/symbol pages, key rectangles and centers) with an RTL-ready direction marker (ADR-16).
- **Depends on:** `featherkey-kernel`
- **Serves:** BR-47, BR-51, BR-53, BR-74
- **Structs:** `DialKey`, `Key`, `Layout`
- **Enums:** `Direction`, `LatinLayout`, `LayoutKind`
- **Free functions:** `decimal_separator_for`, `dialpad_rows`
- **Methods:** `Direction::is_rtl`, `Key::center`, `Key::new`, `LatinLayout::build`, `Layout::alpha_for`, `Layout::azerty`, `Layout::center_of`, `Layout::cyrillic`, `Layout::direction`, `Layout::greek`, `Layout::is_empty`, `Layout::keys`, `Layout::kind`, `Layout::new`, `Layout::normalize`, `Layout::numeric`, `Layout::qwerty`, `Layout::qwerty_tracer_row`, `Layout::qwertz`, `Layout::symbols`, `Layout::with_direction`

### featherkey-locale-manager

- **Path:** `core/crates/locale-manager` — **Layer:** domain
- **One job:** Track the ordered set of active languages and identify, per word, which active language it belongs to (lightweight statistical language-ID).
- **Depends on:** `featherkey-dictionary`
- **Serves:** BR-16, BR-17, BR-18, BR-19
- **Structs:** `LangId`, `LocaleManager`
- **Enums:** `LocaleError`
- **Methods:** `LangId::as_str`, `LangId::new`, `LocaleManager::active`, `LocaleManager::detect`, `LocaleManager::new`, `LocaleManager::recognizes`, `LocaleManager::set_active`
- **Integration tests:** `tests/detection.rs`

### featherkey-neural-lm

- **Path:** `core/crates/neural-lm` — **Layer:** domain
- **One job:** Own the bounded per-user `Vocab` (word ↔ index map) that a tiny on-device embedding next-word LM trains and predicts over.
- **Depends on:** `featherkey-context`, `featherkey-contracts`, `featherkey-nn`
- **Serves:** BR-10, BR-11
- **Structs:** `LmScores`, `NextWordLm`, `Vocab`
- **Constants:** `BOS` *(internal)*, `MAX_VOCAB` *(internal)*, `UNK` *(internal)*
- **Methods:** `NextWordLm::confidence`, `NextWordLm::load`, `NextWordLm::log_uniform`, `NextWordLm::logprob_in`, `NextWordLm::new`, `NextWordLm::observe`, `NextWordLm::persist`, `NextWordLm::rank_next`, `NextWordLm::score_next`, `NextWordLm::scores`, `Vocab::index_of`, `Vocab::intern`, `Vocab::is_empty`, `Vocab::len`, `Vocab::new`, `Vocab::word_of`

### featherkey-neural-ranker

- **Path:** `core/crates/neural-ranker` — **Layer:** domain
- **One job:** Tiny neural re-ranker: a 9-slot feature vector (including the confidence-gated lm_logprob LM term) and a cold-start prior that reproduces the linear candidate ranking.
- **Depends on:** `featherkey-contracts`, `featherkey-nn`
- **Structs:** `NeuralRanker`, `RankFeatures`
- **Constants:** `FEATURE_BOUND`, `INPUTS`
- **Methods:** `NeuralRanker::from_prior`, `NeuralRanker::load`, `NeuralRanker::persist`, `NeuralRanker::reinforce`, `NeuralRanker::score`, `RankFeatures::to_array`
- ⚠️ **No README.md** — add one (ARCHITECTURE.md §5.2 crate anatomy).

### featherkey-neural-tap

- **Path:** `core/crates/neural-tap` — **Layer:** domain
- **One job:** Learn a per-user coordinate warp — a bounded `(Δx, Δy)` pixel shift over a normalized tap position `(nx, ny)` in `[-1,1]` — that generalizes a person's systematic tap bias across keys, rather than per-key.
- **Depends on:** `featherkey-contracts`, `featherkey-nn`
- **Serves:** BR-7, BR-8
- **Structs:** `TapWarp`
- **Constants:** `INPUTS`, `WARP_BOUND`, `WARP_LR`
- **Methods:** `TapWarp::from_prior`, `TapWarp::load`, `TapWarp::persist`, `TapWarp::reinforce`, `TapWarp::warp`

### featherkey-nn

- **Path:** `core/crates/nn` — **Layer:** domain
- **One job:** Tiny, dependency-free neural substrate — 1-hidden-layer MLP
- **Depends on:** nothing (leaf)
- **Serves:** BR-7, BR-10, BR-11, BR-12
- **Structs:** `Mlp`, `MlpMulti`
- **Enums:** `NnError`
- **Methods:** `Mlp::forward`, `Mlp::from_bytes`, `Mlp::from_linear`, `Mlp::inputs`, `Mlp::to_bytes`, `Mlp::train_step`, `Mlp::with_weights`, `MlpMulti::forward`, `MlpMulti::from_bytes`, `MlpMulti::hidden`, `MlpMulti::inputs`, `MlpMulti::outputs`, `MlpMulti::reset_output_row`, `MlpMulti::softmax`, `MlpMulti::to_bytes`, `MlpMulti::train_step`, `MlpMulti::with_weights`

### featherkey-personalization

- **Path:** `core/crates/personalization` — **Layer:** domain
- **One job:** Learn the user's vocabulary/whitelist and own the user dictionary — the sole writer of the lexical learned-data domain (`Namespace::UserDict`, ADR-14).
- **Depends on:** `featherkey-contracts`, `featherkey-word-standing`
- **Serves:** BR-7, BR-9, BR-11, BR-13, BR-14, BR-57
- **Structs:** `Personalization`
- **Methods:** `Personalization::evidence`, `Personalization::frequencies`, `Personalization::frequency`, `Personalization::import`, `Personalization::is_known`, `Personalization::is_whitelisted`, `Personalization::kept`, `Personalization::load`, `Personalization::new`, `Personalization::note_kept`, `Personalization::note_rejected`, `Personalization::observe`, `Personalization::observe_proper_noun`, `Personalization::opinionated_words`, `Personalization::persist`, `Personalization::proper_nouns`, `Personalization::rejected`, `Personalization::whitelist`
- **Integration tests:** `tests/roundtrip.rs`

### featherkey-prediction

- **Path:** `core/crates/prediction` — **Layer:** domain
- **One job:** Rank prefix-completion suggestions from the active-language lexicons behind the `Predictor` port.
- **Depends on:** `featherkey-context`, `featherkey-contracts`, `featherkey-dictionary`, `featherkey-fold`
- **Serves:** BR-10, BR-11, BR-42
- **Structs:** `StatisticalPredictor`
- **Constants:** `MAX_SUGGESTIONS`
- **Methods:** `StatisticalPredictor::new`, `StatisticalPredictor::new_ranked`, `StatisticalPredictor::suggest_ranked`

### featherkey-propercase

- **Path:** `core/crates/propercase` — **Layer:** domain
- **One job:** Proper-noun capitalization decision: fold-keyed lexicon lookup with a common-word guard.
- **Depends on:** `featherkey-fold`
- **Serves:** BR-69
- **Structs:** `ProperCaser`
- **Methods:** `ProperCaser::case`, `ProperCaser::new`
- **Integration tests:** `tests/propercase_spec.rs`

### featherkey-secure-store

- **Path:** `core/crates/secure-store` — **Layer:** adapter
- **One job:** Encrypt and persist all personal data — implements the `SecureStore` port; redb + AES-256-GCM.
- **Depends on:** `featherkey-contracts` — **external:** `aes-gcm`, `redb`, `zeroize`
- **Serves:** BR-8, BR-23, BR-62
- **Structs:** `RedbSecureStore`
- **Methods:** `RedbSecureStore::open`
- **Integration tests:** `tests/roundtrip.rs`

### featherkey-sensitive-context

- **Path:** `core/crates/sensitive-context` — **Layer:** domain
- **One job:** Decide whether the current editor field is sensitive and must therefore suppress learning and prediction (the BR-26 gate).
- **Depends on:** `featherkey-contracts`
- **Serves:** BR-26
- **Structs:** `SensitivityPolicy`
- **Methods:** `SensitivityPolicy::new`, `SensitivityPolicy::should_suppress`
- **Integration tests:** `tests/br26_gate.rs`

### featherkey-smart-typing

- **Path:** `core/crates/smart-typing` — **Layer:** domain
- **One job:** Decide capitalization and punctuation as pure, deterministic
- **Depends on:** nothing (leaf)
- **Serves:** BR-48
- **Enums:** `ShiftMode`, `TypingError`
- **Free functions:** `auto_capitalize`, `collapses_preceding_space`, `curl_quote`, `double_space_period`, `match_case`, `preceding_word_starts_sentence`, `shift_after_auto_caps`, `shift_after_letter`, `shift_on_tap`, `smart_quote`
- **Constants:** `DOUBLE_TAP_MS`
- **Integration tests:** `tests/smart_typing_spec.rs`

### featherkey-tap-sequence

- **Path:** `core/crates/tap-sequence` — **Layer:** domain
- **One job:** decide which real words a *sequence* of ambiguous taps explains.
- **Depends on:** nothing (leaf)
- **Traits (ports):** `Lexicon`
- **Structs:** `Hypothesis`, `TapDistribution`, `TapSequence`
- **Free functions:** `hypotheses`
- **Constants:** `BEAM`, `BRANCH`, `COMPLETIONS`, `FLOOR`, `MAX_TAPS`, `TAIL_PENALTY`
- **Methods:** `Lexicon::completions`, `Lexicon::is_live_prefix`, `TapDistribution::best`, `TapDistribution::from_ranked`, `TapDistribution::is_empty`, `TapDistribution::keys`, `TapDistribution::len`, `TapSequence::capacity`, `TapSequence::clear`, `TapSequence::committed`, `TapSequence::is_empty`, `TapSequence::len`, `TapSequence::new`, `TapSequence::pop`, `TapSequence::push`, `TapSequence::taps`, `TapSequence::truncate`
- **Integration tests:** `tests/beam.rs`

### featherkey-touch-model

- **Path:** `core/crates/touch-model` — **Layer:** domain
- **One job:** Maintain the per-user adaptive tap-distribution model — the sole writer of tap geometry (ADR-14).
- **Depends on:** `featherkey-contracts`, `featherkey-kernel`
- **Serves:** BR-7, BR-46
- **Structs:** `TouchModel`
- **Enums:** `TouchModelError`
- **Methods:** `TouchModel::covariance`, `TouchModel::is_unbiased`, `TouchModel::load`, `TouchModel::observations`, `TouchModel::observe`, `TouchModel::offset`, `TouchModel::offsets`, `TouchModel::persist`, `TouchModel::unbiased`
- **Integration tests:** `tests/learning_improves_targeting.rs`

### featherkey-word-standing

- **Path:** `core/crates/word-standing` — **Layer:** domain
- **One job:** Decide whether a learned word has earned the right to veto an autocorrect (BR-77).
- **Depends on:** nothing (leaf)
- **Serves:** BR-12, BR-77
- **Structs:** `WordEvidence`
- **Enums:** `Standing`
- **Free functions:** `standing`
- **Constants:** `EARN`

### uniffi-bindgen-tool

- **Path:** `core/tools/uniffi-bindgen-tool` — **Layer:** tooling
- **One job:** Standalone UniFFI bindgen CLI, split out of featherkey-core so the shipped crate does not carry the cli feature tree.
- **Depends on:** nothing (leaf) — **external:** `uniffi`
- *(no public items yet)*
- ⚠️ **No README.md** — add one (ARCHITECTURE.md §5.2 crate anatomy).

## 4. Android modules — declarations

### :accessibility-adapter

- **Path:** `apps/android/accessibility-adapter`
- `KeyboardAccessibility.kt` — `class KeyboardAccessibility` — fun `KeyboardAccessibility.announce`, `KeyboardAccessibility.sendKeyEvent` — val/var `KeyboardAccessibility.isEnabled`

### :app

- **Path:** `apps/android/app`
- `FeatherKeyApplication.kt` — `class FeatherKeyApplication`

### :ffi-bridge

- **Path:** `apps/android/ffi-bridge`
- `FeatherKeyBridge.kt` — `class Language`; `class LayoutKeyDto`; `enum class LayoutPage`; `enum class LatinLayout`; `enum class AutocorrectOutcome`; `enum class ShiftState`; `class CorrectionSignal`; `class DialKeyDto`; `fun interface FieldSensitivity`; `class FeatherKeyBridge` — fun `FeatherKeyBridge.activeLanguages`, `FeatherKeyBridge.addToDictionary`, `FeatherKeyBridge.alternatesFor`, `FeatherKeyBridge.autoCapitalize`, `FeatherKeyBridge.chooseCorrection`, `FeatherKeyBridge.close`, `FeatherKeyBridge.collapsesPrecedingSpace`, `FeatherKeyBridge.correctionClear`, `FeatherKeyBridge.correctionExpireWithheld`, `FeatherKeyBridge.correctionNoteWithheld`, `FeatherKeyBridge.correctionOnAutocorrect`, `FeatherKeyBridge.correctionOnBackspaceUndo`, `FeatherKeyBridge.correctionOnDeleteRetype`, `FeatherKeyBridge.correctionOnManualWord`, `FeatherKeyBridge.correctionOnSuggestionPicked`, `FeatherKeyBridge.correctionReset`, `FeatherKeyBridge.decimalSeparator`, `FeatherKeyBridge.decode`, `FeatherKeyBridge.dialpadRows`, `FeatherKeyBridge.doubleSpacePeriod`, `FeatherKeyBridge.emojiCategories`, `FeatherKeyBridge.emojiRecents`, `FeatherKeyBridge.importContext`, `FeatherKeyBridge.importEmojiRecents`, `FeatherKeyBridge.importFrequencies`, `FeatherKeyBridge.layoutKeys`, `FeatherKeyBridge.learnWord`, `FeatherKeyBridge.learnedFrequencies`, `FeatherKeyBridge.matchCase`, `FeatherKeyBridge.observeAutocorrectOutcome`, `FeatherKeyBridge.observeDeleteRetype`, `FeatherKeyBridge.observeLanguage`, `FeatherKeyBridge.observeProperNoun`, `FeatherKeyBridge.observeStripPick`, `FeatherKeyBridge.observeSwipeReplaced`, `FeatherKeyBridge.observeTap`, `FeatherKeyBridge.open`, `FeatherKeyBridge.persist`, `FeatherKeyBridge.precedingWordStartsSentence`, `FeatherKeyBridge.properCase`, `FeatherKeyBridge.rank`, `FeatherKeyBridge.rankSuggestions`, `FeatherKeyBridge.recordEmojiUse`, `FeatherKeyBridge.setActiveLanguages`, `FeatherKeyBridge.setLatinLayout`, `FeatherKeyBridge.setPage`, `FeatherKeyBridge.shiftAfterAutoCaps`, `FeatherKeyBridge.shiftAfterLetter`, `FeatherKeyBridge.shiftOnTap`, `FeatherKeyBridge.smartQuote`, `FeatherKeyBridge.suggest`, `FeatherKeyBridge.swipeBias`, `FeatherKeyBridge.tapOffsets`, `FieldSensitivity.isSensitive` — val/var `LayoutKeyDto.height`, `LayoutKeyDto.label`, `LayoutKeyDto.width`, `LayoutKeyDto.x`, `LayoutKeyDto.y`
- **Tests:** 1 file(s) — `NativeCoreSmokeTest.kt`

### :ime-service

- **Path:** `apps/android/ime-service`
- `Diacritics.kt` — `object Diacritics` — fun `Diacritics.fold`, `Diacritics.foldChar`
- `EditorDecoration.kt` — `interface Decoration`; `class EditorDecoration` — fun `EditorDecoration.clearCorrection`, `EditorDecoration.clearInlinePrediction`, `EditorDecoration.resolve`, `EditorDecoration.setCorrectionUnderline`, `EditorDecoration.setInlinePrediction`, `EditorDecoration.setSwipeSpanActive`
- `EmojiRecentsMigration.kt` — `object EmojiRecentsMigration` — fun `EmojiRecentsMigration.isPending`, `EmojiRecentsMigration.migrate`, `EmojiRecentsMigration.parseRecents`
- `FeatherKeyImeService.kt` — `class FeatherKeyImeService` — fun `FeatherKeyImeService.onCreate`, `FeatherKeyImeService.onCreateInputView`, `FeatherKeyImeService.onDestroy`, `FeatherKeyImeService.onFinishInput`, `FeatherKeyImeService.onStartInput`, `FeatherKeyImeService.onStartInputView`
- `GestureDecoder.kt` — `object GestureDecoder` — fun `GestureDecoder.decode`, `GestureDecoder.keyPath`
- `GestureGeometry.kt` — `object GestureGeometry` — fun `GestureGeometry.shiftCenters`
- `LegacyMigration.kt` — `object LegacyMigration` — fun `LegacyMigration.isPending`, `LegacyMigration.migrate`, `LegacyMigration.parseContext`, `LegacyMigration.parseUsage`
- `Lexicons.kt` — `object Lexicons` — fun `Lexicons.load`
- `TypingRules.kt` — `object AutoCaps`; `object FieldLayout`; `object EnterKey`; `object TapDisambiguator`; `object SuggestionStrip`; `object GraphemeDeletion` — fun `AutoCaps.isCapitalizableTextField`, `EnterKey.insertsNewline`, `FieldLayout.affixKeys`, `FieldLayout.initialPage`, `GraphemeDeletion.lastClusterLength`, `SuggestionStrip.withGuaranteedVariant`, `TapDisambiguator.choose`
- `Vocabulary.kt` — `class Vocabulary` — fun `Vocabulary.accentVariantsOf`, `Vocabulary.accentedCanonical`, `Vocabulary.empty`, `Vocabulary.forTest`, `Vocabulary.hasWordPrefix`, `Vocabulary.languagesOf`, `Vocabulary.load`, `Vocabulary.rankOf` — val/var `Vocabulary.words`
- `CommitEngine.kt` — *(no public declarations)*
- `FieldHandler.kt` — *(no public declarations)*
- `GestureHandler.kt` — *(no public declarations)*
- `KeyHandler.kt` — *(no public declarations)*
- `LearningHandler.kt` — *(no public declarations)*
- `ShiftHandler.kt` — *(no public declarations)*
- `StripPresenter.kt` — *(no public declarations)*
- `TouchHandler.kt` — *(no public declarations)*
- `TypingGates.kt` — *(no public declarations)*
- `VoiceInput.kt` — *(no public declarations)*
- **Tests:** 9 file(s) — `DiacriticsTest.kt`, `EditorDecorationTest.kt`, `EmojiRecentsMigrationTest.kt`, `GestureDecoderTest.kt`, `GestureGeometryTest.kt`, `LegacyMigrationTest.kt`, `TypingBehaviorTest.kt`, `TypingRulesTest.kt`, `VocabularyAccentTest.kt`

### :keyboard-view

- **Path:** `apps/android/keyboard-view`
- `AccentSession.kt` — `class AccentSession` — fun `AccentSession.moveTo`, `AccentSession.open`, `AccentSession.release`, `AccentSession.reset` — val/var `AccentSession.active`, `AccentSession.base`, `AccentSession.index`, `AccentSession.variants`
- `Alternates.kt` — `object Alternates` — fun `Alternates.of`
- `Dialpad.kt` — `class DialKey`
- `EmojiCategory.kt` — `class EmojiCategory`
- `KeyRepeat.kt` — `object KeyRepeat` — fun `KeyRepeat.next` — val/var `KeyRepeat.INITIAL_MS`, `KeyRepeat.MIN_MS`, `KeyRepeat.START_MS`, `KeyRepeat.STEP_MS`
- `KeyboardGeometry.kt` — `object KeyboardGeometry`; `class Rect4`; `class StripRects`; `class CellLayoutKey` — fun `KeyboardGeometry.bottomBandPx`, `KeyboardGeometry.contentTopPx`, `KeyboardGeometry.dialRowPx`, `KeyboardGeometry.metricScale`, `KeyboardGeometry.stripSubRects`, `KeyboardGeometry.totalHeightPx` — val/var `CellLayoutKey.affixKeys`, `CellLayoutKey.dialRowsVersion`, `CellLayoutKey.height`, `CellLayoutKey.keysVersion`, `CellLayoutKey.pageOrdinal`, `CellLayoutKey.width`, `KeyboardGeometry.DIAL_ROW_FACTOR`, `KeyboardGeometry.MAX_METRIC_SCALE`, `KeyboardGeometry.MIN_METRIC_SCALE`, `KeyboardGeometry.REFERENCE_SHORT_SIDE_DP`
- `KeyboardView.kt` — `class RenderKey`; `enum class FunctionKey`; `enum class InitialPage`; `class KeyboardView` — fun `KeyboardView.applyAppearance`, `KeyboardView.armShift`, `KeyboardView.consumeShift`, `KeyboardView.onAttachedToWindow`, `KeyboardView.onConfigurationChanged`, `KeyboardView.onDetachedFromWindow`, `KeyboardView.onDraw`, `KeyboardView.onMeasure`, `KeyboardView.onTouchEvent`, `KeyboardView.resetPage`, `KeyboardView.setDialpadRows` — val/var `KeyboardView.affixKeys`, `KeyboardView.capsLocked`, `KeyboardView.emojiCategories`, `KeyboardView.hapticsEnabled`, `KeyboardView.heightScale`, `KeyboardView.imeNavBarPresent`, `KeyboardView.keyOutlines`, `KeyboardView.keys`, `KeyboardView.onAccentAlternates`, `KeyboardView.onAccentKey`, `KeyboardView.onCharKey`, `KeyboardView.onEmoji`, `KeyboardView.onFunctionKey`, `KeyboardView.onGesture`, `KeyboardView.onKeyTouch`, `KeyboardView.onShiftTap`, `KeyboardView.onSuggestion`, `KeyboardView.recents`, `KeyboardView.shiftMode`, `KeyboardView.shifted`, `KeyboardView.spaceHint`, `KeyboardView.suggestions`
- `ShiftMode.kt` — `enum class ShiftMode` — fun `ShiftMode`
- `CellLayout.kt` — *(no public declarations)*
- `EmojiPage.kt` — *(no public declarations)*
- `HeightAnimation.kt` — *(no public declarations)*
- `KeyIcons.kt` — *(no public declarations)*
- `KeyPainter.kt` — *(no public declarations)*
- `LogicalMapping.kt` — *(no public declarations)*
- `Palette.kt` — *(no public declarations)*
- `SystemBars.kt` — *(no public declarations)*
- `TouchDispatch.kt` — *(no public declarations)*
- **Tests:** 6 file(s) — `AccentSessionTest.kt`, `AlternatesTest.kt`, `DialpadTest.kt`, `KeyCapTest.kt`, `KeyRepeatTest.kt`, `KeyboardGeometryTest.kt`

### :onboarding

- **Path:** `apps/android/onboarding`
- `ConsentScreen.kt` — fun `ConsentScreen`, `OnboardingFlow`
- `ConsentStore.kt` — `class ConsentStore` — fun `ConsentStore.setDictationDisclosed`, `ConsentStore.setLearningEnabled`, `ConsentStore.setOnboardingComplete` — val/var `ConsentStore.dictationDisclosed`, `ConsentStore.learningEnabled`, `ConsentStore.onboardingComplete`
- `DictationGate.kt` — `enum class DictationAction` — fun `dictationAction`
- `DictationNoticeActivity.kt` — `class DictationNoticeActivity` — fun `DictationNoticeActivity.onCreate`
- **Tests:** 1 file(s) — `DictationConsentTest.kt`

### :platform-services

- **Path:** `apps/android/platform-services`
- `DefaultImeStatus.kt` — `object DefaultImeStatus` — fun `DefaultImeStatus.isDefault`
- `DeviceDictionary.kt` — `class DeviceDictionary` — fun `DeviceDictionary.candidatesByLanguage`, `DeviceDictionary.close`, `DeviceDictionary.knownLanguages`, `DeviceDictionary.refresh`, `DeviceDictionary.setLanguages`
- `EditorInfoSensitivity.kt` — `object EditorInfoSensitivity` — fun `EditorInfoSensitivity.isSensitive`
- `KeyboardAppearancePrefs.kt` — `enum class KeyboardHeight`; `class KeyboardAppearance`; `class KeyboardAppearancePrefs` — fun `KeyboardAppearancePrefs.haptics`, `KeyboardAppearancePrefs.height`, `KeyboardAppearancePrefs.keyOutlines`, `KeyboardAppearancePrefs.setHaptics`, `KeyboardAppearancePrefs.setHeight`, `KeyboardAppearancePrefs.setKeyOutlines`, `KeyboardAppearancePrefs.snapshot`, `KeyboardHeight.fromTag` — val/var `KeyboardAppearance.haptics`, `KeyboardAppearance.height`, `KeyboardAppearance.keyOutlines`
- `KeyboardLayoutPrefs.kt` — `enum class KeyboardLayoutChoice`; `class KeyboardLayoutPrefs` — fun `KeyboardLayoutChoice.fromTag`, `KeyboardLayoutPrefs.choice`, `KeyboardLayoutPrefs.setChoice`
- `KeystoreKeyProvider.kt` — `class KeystoreKeyProvider` — fun `KeystoreKeyProvider.provisionDataKey`
- `LanguageBundle.kt` — `object LanguageBundle` — fun `LanguageBundle.withCompanions` — val/var `LanguageBundle.COMPANIONS`, `LanguageBundle.LB`
- `LanguageCatalog.kt` — `class KeyboardLanguage`; `object LanguageCatalog` — fun `LanguageCatalog.all`, `LanguageCatalog.displayName`
- `LanguagePrefs.kt` — `class LanguagePrefs` — fun `LanguagePrefs.activeTags`, `LanguagePrefs.cyclePrimary`, `LanguagePrefs.setActiveTags`
- `PhysicalKeyboardLayout.kt` — `object PhysicalKeyboardLayout` — fun `PhysicalKeyboardLayout.classify`, `PhysicalKeyboardLayout.detect`
- `SessionPlan.kt` — `class SessionPlan` — fun `SessionPlan.of` — val/var `SessionPlan.close`, `SessionPlan.open`, `SessionPlan.order`
- `SpellVerdict.kt` — `object SpellVerdict` — fun `SpellVerdict.assertsKnown`, `SpellVerdict.usableSuggestions`
- `TypingBehaviorPrefs.kt` — `class TypingBehavior`; `class TypingBehaviorPrefs` — fun `TypingBehaviorPrefs.autoCapitalize`, `TypingBehaviorPrefs.autoCorrect`, `TypingBehaviorPrefs.periodShortcut`, `TypingBehaviorPrefs.predictions`, `TypingBehaviorPrefs.setAutoCapitalize`, `TypingBehaviorPrefs.setAutoCorrect`, `TypingBehaviorPrefs.setPeriodShortcut`, `TypingBehaviorPrefs.setPredictions`, `TypingBehaviorPrefs.snapshot` — val/var `TypingBehavior.autoCapitalize`, `TypingBehavior.autoCorrect`, `TypingBehavior.periodShortcut`, `TypingBehavior.predictions`
- `TypingSignals.kt` — `object TypingSignals` — fun `TypingSignals.mayLearn`, `TypingSignals.mayObserveLanguage`
- **Tests:** 8 file(s) — `DefaultImeStatusTest.kt`, `KeyboardLayoutChoiceTest.kt`, `LanguageBundleTest.kt`, `LanguageCatalogTest.kt`, `PhysicalKeyboardLayoutTest.kt`, `SessionPlanTest.kt`, `SpellVerdictTest.kt`, `TypingSignalsTest.kt`

### :settings-ui

- **Path:** `apps/android/settings-ui`
- `SettingsActivity.kt` — `class SettingsActivity` — fun `SettingsActivity.onCreate`, `SettingsActivity.onResume`
- `Theme.kt` — fun `FeatherKeyTheme`
- `CorrectionsSection.kt` — *(no public declarations)*
- `LanguagesSection.kt` — *(no public declarations)*
- `PrivacySection.kt` — *(no public declarations)*
- `SettingsComponents.kt` — *(no public declarations)*
- `SettingsRegistry.kt` — `object SettingsRegistry` — val/var `SettingsRegistry.sections`
- `SettingsState.kt` — `class SettingsState` — val/var `SettingsState.appearance`, `SettingsState.hasLearnedData`, `SettingsState.initialActive`, `SettingsState.isDefaultKeyboard`, `SettingsState.languages`, `SettingsState.layoutPrefs`, `SettingsState.learningEnabled`, `SettingsState.onActiveChanged`, `SettingsState.onClearLearned`, `SettingsState.onCleared`, `SettingsState.onEnableKeyboard`, `SettingsState.onLearningChanged`, `SettingsState.typingPrefs`
- `SetupSection.kt` — *(no public declarations)*
- `TypingSection.kt` — *(no public declarations)*

## 5. BDD features (Gherkin)

Behaviour specs in `core/features/`, tagged to requirement IDs and gated by
`core/tools/bdd_check.py`. A new behaviour needs a scenario here **first**.

| Feature file | Title | Scenarios | Requirements |
|---|---|---|---|
| `autocorrect-gate.feature` | The autocorrect gate learns when to trust a correction | 5 | BR-12, BR-77 |
| `autocorrect.feature` | No-clobber autocorrect | 6 | BR-12, BR-18 |
| `correction-events.feature` | Correction signals from the user's own behaviour | 8 | BR-12, BR-26 |
| `crash-guard.feature` | Panic isolation and safe-mode fallback | 3 | BR-29, BR-30, BR-31 |
| `diagnostics.feature` | Content-free diagnostics ring buffer | 4 | BR-21, BR-22, BR-60, BR-61 |
| `dictation-disclosure.feature` | Dictation discloses that it leaves the device | 5 | BR-21, BR-22, BR-43 |
| `dictionary.feature` | Per-language lexicon lookup | 6 | BR-10, BR-12, BR-80 |
| `easter-egg.feature` | A hidden reveal on the Voice typing card | 4 | BR-75 |
| `editing.feature` | Cursor movement and text selection | 7 | BR-49 |
| `emoji.feature` | Emoji catalog and recently-used emoji | 6 | BR-44 |
| `featherkey-core.feature` | The composed keyboard core | 7 | BR-5, BR-7, BR-8, BR-10, BR-12, BR-16, BR-26 |
| `gesture.feature` | FeatherKey decodes swipe gestures in the shared core | 7 | BR-41, BR-70, BR-78, BR-79 |
| `input-decoder.feature` | Model-biased keystroke decoding | 3 | BR-6, BR-7, BR-46 |
| `ios_keyboard.feature` | FeatherKey types on iOS through the shared core | 4 | BR-10, BR-12, BR-47, BR-69, BR-70 |
| `keymap.feature` | Long-press key alternates | 12 | BR-18, BR-72 |
| `keystroke_decoding.feature` | Keystroke decoding accuracy | 3 | BR-5, BR-6 |
| `language-momentum.feature` | Language momentum across concurrent languages | 6 | BR-10, BR-12, BR-18, BR-19 |
| `layout-engine.feature` | Non-alphabetic pages and RTL-ready layouts | 10 | BR-47, BR-53, BR-68, BR-74 |
| `locale-manager.feature` | Concurrent multilingual typing with automatic per-word detection | 6 | BR-16, BR-17, BR-18, BR-19 |
| `neural-reranker.feature` | The suggestion strip learns which word I mean | 1 | BR-11 |
| `neural-tap-decoder.feature` | The tap decoder learns the user's systematic aim and generalizes it | 4 | BR-7 |
| `neural_lm.feature` | On-device neural next-word language model (foundation) | 4 | BR-10, BR-11 |
| `neural_lm_integration.feature` | Neural next-word LM wired into the live suggestion strip | 4 | BR-10, BR-11, BR-26 |
| `personalization.feature` | On-device personal vocabulary learning | 4 | BR-7, BR-13, BR-78 |
| `prediction.feature` | Relevant autocomplete completions for the in-progress word | 4 | BR-10 |
| `propercase.feature` | Proper-noun capitalization | 8 | BR-69 |
| `secure-store.feature` | Encrypted persistence of personal data | 4 | BR-8, BR-23, BR-62 |
| `sensitive-context.feature` | Suppress learning in sensitive fields | 2 | BR-26 |
| `smart-typing.feature` | Smart typing assistance | 18 | BR-48, BR-69 |
| `tap-sequence.feature` | Reading a whole word from ambiguous taps | 4 | BR-5, BR-6 |
| `touch-model.feature` | Adaptive tap-geometry learning | 2 | BR-7, BR-46 |
| `typing-controls.feature` | Typing behaviours can be turned off | 6 | BR-15 |
| `word-standing.feature` | Word standing | 5 | BR-12, BR-77 |

## 6. Symbol index

Every public symbol, alphabetically. **Grep this before naming anything new** —
a hit means it exists; extend it instead of writing a parallel implementation.

| Symbol | Kind — where |
|---|---|
| `AccentSession` | kotlin class — `:keyboard-view` |
| `AccentSession.active` | kotlin val/var — `:keyboard-view` |
| `AccentSession.base` | kotlin val/var — `:keyboard-view` |
| `AccentSession.index` | kotlin val/var — `:keyboard-view` |
| `AccentSession.moveTo` | kotlin fun — `:keyboard-view` |
| `AccentSession.open` | kotlin fun — `:keyboard-view` |
| `AccentSession.release` | kotlin fun — `:keyboard-view` |
| `AccentSession.reset` | kotlin fun — `:keyboard-view` |
| `AccentSession.variants` | kotlin val/var — `:keyboard-view` |
| `Alternates` | kotlin object — `:keyboard-view` |
| `Alternates.of` | kotlin fun — `:keyboard-view` |
| `alternates_for` | fn — `featherkey-keymap` |
| `auto_capitalize` | fn — `featherkey-smart-typing` |
| `AutoCaps` | kotlin object — `:ime-service` |
| `AutoCaps.isCapitalizableTextField` | kotlin fun — `:ime-service` |
| `AutoCorrect` | trait — `featherkey-contracts` |
| `AutoCorrect::correct` | method — `featherkey-contracts` |
| `AutocorrectGate` | struct — `featherkey-autocorrect-gate` |
| `AutocorrectGate::from_prior` | method — `featherkey-autocorrect-gate` |
| `AutocorrectGate::load` | method — `featherkey-autocorrect-gate` |
| `AutocorrectGate::persist` | method — `featherkey-autocorrect-gate` |
| `AutocorrectGate::reinforce` | method — `featherkey-autocorrect-gate` |
| `AutocorrectGate::residual` | method — `featherkey-autocorrect-gate` |
| `AutocorrectOutcome` | enum — `featherkey-core::correct`; kotlin enum class — `:ffi-bridge` |
| `AvailableCorrection` | struct — `featherkey-autocorrect::rank` |
| `BEAM` | const — `featherkey-tap-sequence` |
| `BOS` | const — `featherkey-neural-lm::vocab` *(internal)* |
| `BRANCH` | const — `featherkey-tap-sequence` |
| `C::capacity` | method — `featherkey-diagnostics` |
| `C::is_empty` | method — `featherkey-diagnostics` |
| `C::len` | method — `featherkey-diagnostics` |
| `C::new` | method — `featherkey-diagnostics` |
| `C::record` | method — `featherkey-diagnostics` |
| `C::snapshot` | method — `featherkey-diagnostics` |
| `Candidate` | struct — `featherkey-contracts` |
| `categories` | fn — `featherkey-emoji::catalog` |
| `CellLayoutKey` | kotlin class — `:keyboard-view` |
| `CellLayoutKey.affixKeys` | kotlin val/var — `:keyboard-view` |
| `CellLayoutKey.dialRowsVersion` | kotlin val/var — `:keyboard-view` |
| `CellLayoutKey.height` | kotlin val/var — `:keyboard-view` |
| `CellLayoutKey.keysVersion` | kotlin val/var — `:keyboard-view` |
| `CellLayoutKey.pageOrdinal` | kotlin val/var — `:keyboard-view` |
| `CellLayoutKey.width` | kotlin val/var — `:keyboard-view` |
| `Clock` | trait — `featherkey-contracts` |
| `Clock::now_millis` | method — `featherkey-contracts` |
| `collapses_preceding_space` | fn — `featherkey-smart-typing` |
| `COMPLETIONS` | const — `featherkey-tap-sequence` |
| `Confidence` | struct — `featherkey-kernel` |
| `Confidence::new` | method — `featherkey-kernel` |
| `Confidence::value` | method — `featherkey-kernel` |
| `ConsentScreen` | kotlin fun — `:onboarding` |
| `ConsentStore` | kotlin class — `:onboarding` |
| `ConsentStore.dictationDisclosed` | kotlin val/var — `:onboarding` |
| `ConsentStore.learningEnabled` | kotlin val/var — `:onboarding` |
| `ConsentStore.onboardingComplete` | kotlin val/var — `:onboarding` |
| `ConsentStore.setDictationDisclosed` | kotlin fun — `:onboarding` |
| `ConsentStore.setLearningEnabled` | kotlin fun — `:onboarding` |
| `ConsentStore.setOnboardingComplete` | kotlin fun — `:onboarding` |
| `Context` | struct — `featherkey-context` |
| `Context::import` | method — `featherkey-context` |
| `Context::is_empty` | method — `featherkey-context` |
| `Context::load` | method — `featherkey-context` |
| `Context::new` | method — `featherkey-context` |
| `Context::next_counts` | method — `featherkey-context` |
| `Context::next_words` | method — `featherkey-context` |
| `Context::persist` | method — `featherkey-context` |
| `Context::record` | method — `featherkey-context` |
| `CORE_FUZZY_PRIOR` | const — `featherkey-autocorrect::rank` |
| `CoreError` | enum — `featherkey-kernel` |
| `Correction` | struct — `featherkey-contracts` |
| `CorrectionAssessment` | struct — `featherkey-autocorrect::rank` |
| `CorrectionDetector` | struct — `featherkey-correction-events` |
| `CorrectionDetector::clear` | method — `featherkey-correction-events` |
| `CorrectionDetector::expire_withheld` | method — `featherkey-correction-events` |
| `CorrectionDetector::note_withheld` | method — `featherkey-correction-events` |
| `CorrectionDetector::on_autocorrect` | method — `featherkey-correction-events` |
| `CorrectionDetector::on_backspace_undo` | method — `featherkey-correction-events` |
| `CorrectionDetector::on_delete_retype` | method — `featherkey-correction-events` |
| `CorrectionDetector::on_manual_word` | method — `featherkey-correction-events` |
| `CorrectionDetector::on_suggestion_picked` | method — `featherkey-correction-events` |
| `CorrectionDetector::reset` | method — `featherkey-correction-events` |
| `Corrections` | struct — `featherkey-corrections` |
| `Corrections::import_prefs` | method — `featherkey-corrections` |
| `Corrections::import_unwanted` | method — `featherkey-corrections` |
| `Corrections::load` | method — `featherkey-corrections` |
| `Corrections::new` | method — `featherkey-corrections` |
| `Corrections::note_pick` | method — `featherkey-corrections` |
| `Corrections::note_unwanted` | method — `featherkey-corrections` |
| `Corrections::persist` | method — `featherkey-corrections` |
| `Corrections::pref_count` | method — `featherkey-corrections` |
| `Corrections::unwanted_count` | method — `featherkey-corrections` |
| `CorrectionSignal` | enum — `featherkey-correction-events`; kotlin class — `:ffi-bridge` |
| `crate::observe_proper_noun` | method — `featherkey-core` *(internal)* |
| `crate::proper_case` | method — `featherkey-core` *(internal)* |
| `curl_quote` | fn — `featherkey-smart-typing` |
| `DECAY` | const — `featherkey-language-momentum` |
| `decimal_separator_for` | fn — `featherkey-layout-engine::separator` |
| `decode` | fn — `featherkey-gesture::score` |
| `DecodeResult` | struct — `featherkey-core` |
| `Decoration` | kotlin interface — `:ime-service` |
| `DefaultImeStatus` | kotlin object — `:platform-services` |
| `DefaultImeStatus.isDefault` | kotlin fun — `:platform-services` |
| `DeviceDictionary` | kotlin class — `:platform-services` |
| `DeviceDictionary.candidatesByLanguage` | kotlin fun — `:platform-services` |
| `DeviceDictionary.close` | kotlin fun — `:platform-services` |
| `DeviceDictionary.knownLanguages` | kotlin fun — `:platform-services` |
| `DeviceDictionary.refresh` | kotlin fun — `:platform-services` |
| `DeviceDictionary.setLanguages` | kotlin fun — `:platform-services` |
| `DeviceHints` | struct — `featherkey-contracts` |
| `Diacritics` | kotlin object — `:ime-service` |
| `Diacritics.fold` | kotlin fun — `:ime-service` |
| `Diacritics.foldChar` | kotlin fun — `:ime-service` |
| `DiagnosticCode` | enum — `featherkey-diagnostics` |
| `DiagnosticEvent` | struct — `featherkey-diagnostics` |
| `DiagnosticEvent::at_millis` | method — `featherkey-diagnostics` |
| `DiagnosticEvent::code` | method — `featherkey-diagnostics` |
| `Diagnostics` | struct — `featherkey-diagnostics` |
| `DiagnosticsError` | enum — `featherkey-diagnostics` |
| `DialKey` | kotlin class — `:keyboard-view`; struct — `featherkey-layout-engine::dialpad` |
| `DialKeyDto` | kotlin class — `:ffi-bridge` |
| `dialpad_rows` | fn — `featherkey-layout-engine::dialpad` |
| `DictationAction` | kotlin enum class — `:onboarding` |
| `dictationAction` | kotlin fun — `:onboarding` |
| `DictationNoticeActivity` | kotlin class — `:onboarding` |
| `DictationNoticeActivity.onCreate` | kotlin fun — `:onboarding` |
| `Dictionary` | struct — `featherkey-dictionary` |
| `Dictionary::contains` | method — `featherkey-dictionary` |
| `Dictionary::fold_prefix` | method — `featherkey-dictionary` |
| `Dictionary::from_sorted_words` | method — `featherkey-dictionary` |
| `Dictionary::fuzzy` | method — `featherkey-dictionary` |
| `Dictionary::prefix` | method — `featherkey-dictionary` |
| `DictionaryError` | enum — `featherkey-dictionary` |
| `Direction` | enum — `featherkey-layout-engine::direction` |
| `Direction::is_rtl` | method — `featherkey-layout-engine` |
| `double_space_period` | fn — `featherkey-smart-typing` |
| `DOUBLE_TAP_MS` | const — `featherkey-smart-typing::shift` |
| `EARN` | const — `featherkey-word-standing` |
| `EasterEgg` | struct — `featherkey-core::ffi::easter_egg` *(internal)* |
| `EasterEgg::new` | method — `featherkey-core` *(internal)* |
| `EasterEgg::tap` | method — `featherkey-core` *(internal)* |
| `EditError` | enum — `featherkey-editing::error` |
| `EditorDecoration` | kotlin class — `:ime-service` |
| `EditorDecoration.clearCorrection` | kotlin fun — `:ime-service` |
| `EditorDecoration.clearInlinePrediction` | kotlin fun — `:ime-service` |
| `EditorDecoration.resolve` | kotlin fun — `:ime-service` |
| `EditorDecoration.setCorrectionUnderline` | kotlin fun — `:ime-service` |
| `EditorDecoration.setInlinePrediction` | kotlin fun — `:ime-service` |
| `EditorDecoration.setSwipeSpanActive` | kotlin fun — `:ime-service` |
| `EditorInfoSensitivity` | kotlin object — `:platform-services` |
| `EditorInfoSensitivity.isSensitive` | kotlin fun — `:platform-services` |
| `EmojiCategory` | kotlin class — `:keyboard-view`; struct — `featherkey-emoji::catalog` |
| `EmojiRecentsMigration` | kotlin object — `:ime-service` |
| `EmojiRecentsMigration.isPending` | kotlin fun — `:ime-service` |
| `EmojiRecentsMigration.migrate` | kotlin fun — `:ime-service` |
| `EmojiRecentsMigration.parseRecents` | kotlin fun — `:ime-service` |
| `EnterKey` | kotlin object — `:ime-service` |
| `EnterKey.insertsNewline` | kotlin fun — `:ime-service` |
| `FeatherKeyApplication` | kotlin class — `:app` |
| `FeatherKeyBridge` | kotlin class — `:ffi-bridge` |
| `FeatherKeyBridge.activeLanguages` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.addToDictionary` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.alternatesFor` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.autoCapitalize` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.chooseCorrection` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.close` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.collapsesPrecedingSpace` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.correctionClear` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.correctionExpireWithheld` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.correctionNoteWithheld` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.correctionOnAutocorrect` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.correctionOnBackspaceUndo` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.correctionOnDeleteRetype` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.correctionOnManualWord` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.correctionOnSuggestionPicked` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.correctionReset` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.decimalSeparator` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.decode` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.dialpadRows` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.doubleSpacePeriod` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.emojiCategories` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.emojiRecents` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.importContext` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.importEmojiRecents` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.importFrequencies` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.layoutKeys` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.learnedFrequencies` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.learnWord` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.matchCase` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.observeAutocorrectOutcome` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.observeDeleteRetype` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.observeLanguage` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.observeProperNoun` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.observeStripPick` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.observeSwipeReplaced` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.observeTap` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.open` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.persist` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.precedingWordStartsSentence` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.properCase` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.rank` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.rankSuggestions` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.recordEmojiUse` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.setActiveLanguages` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.setLatinLayout` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.setPage` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.shiftAfterAutoCaps` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.shiftAfterLetter` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.shiftOnTap` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.smartQuote` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.suggest` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.swipeBias` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyBridge.tapOffsets` | kotlin fun — `:ffi-bridge` |
| `FeatherKeyCore` | struct — `featherkey-core` |
| `FeatherKeyCore::active_languages` | method — `featherkey-core` |
| `FeatherKeyCore::add_to_dictionary` | method — `featherkey-core` |
| `FeatherKeyCore::alternates_for` | method — `featherkey-core` |
| `FeatherKeyCore::auto_capitalize` | method — `featherkey-core` |
| `FeatherKeyCore::buffered_taps` | method — `featherkey-core` |
| `FeatherKeyCore::choose_correction` | method — `featherkey-core` |
| `FeatherKeyCore::collapses_preceding_space` | method — `featherkey-core` |
| `FeatherKeyCore::context_next_words` | method — `featherkey-core` |
| `FeatherKeyCore::correction_clear` | method — `featherkey-core` |
| `FeatherKeyCore::correction_expire_withheld` | method — `featherkey-core` |
| `FeatherKeyCore::correction_note_withheld` | method — `featherkey-core` |
| `FeatherKeyCore::correction_on_autocorrect` | method — `featherkey-core` |
| `FeatherKeyCore::correction_on_backspace_undo` | method — `featherkey-core` |
| `FeatherKeyCore::correction_on_delete_retype` | method — `featherkey-core` |
| `FeatherKeyCore::correction_on_manual_word` | method — `featherkey-core` |
| `FeatherKeyCore::correction_on_suggestion_picked` | method — `featherkey-core` |
| `FeatherKeyCore::correction_pref_count` | method — `featherkey-core` |
| `FeatherKeyCore::correction_reset` | method — `featherkey-core` |
| `FeatherKeyCore::correction_unwanted_count` | method — `featherkey-core` |
| `FeatherKeyCore::cursor_left` | method — `featherkey-core` |
| `FeatherKeyCore::cursor_right` | method — `featherkey-core` |
| `FeatherKeyCore::cursor_word_left` | method — `featherkey-core` |
| `FeatherKeyCore::cursor_word_right` | method — `featherkey-core` |
| `FeatherKeyCore::decimal_separator` | method — `featherkey-core` |
| `FeatherKeyCore::decode` | method — `featherkey-core` |
| `FeatherKeyCore::decode_gesture` | method — `featherkey-core` |
| `FeatherKeyCore::diagnostics_snapshot` | method — `featherkey-core` |
| `FeatherKeyCore::dialpad_rows` | method — `featherkey-core` |
| `FeatherKeyCore::double_space_period` | method — `featherkey-core` |
| `FeatherKeyCore::emoji_categories` | method — `featherkey-core` |
| `FeatherKeyCore::emoji_recents` | method — `featherkey-core` |
| `FeatherKeyCore::import_context` | method — `featherkey-core` |
| `FeatherKeyCore::import_emoji_recents` | method — `featherkey-core` |
| `FeatherKeyCore::import_frequencies` | method — `featherkey-core` |
| `FeatherKeyCore::knows_word` | method — `featherkey-core` |
| `FeatherKeyCore::language_weight` | method — `featherkey-core` |
| `FeatherKeyCore::layout_keys` | method — `featherkey-core` |
| `FeatherKeyCore::learn_word` | method — `featherkey-core` |
| `FeatherKeyCore::learned_frequencies` | method — `featherkey-core` |
| `FeatherKeyCore::match_case` | method — `featherkey-core` |
| `FeatherKeyCore::new` | method — `featherkey-core` |
| `FeatherKeyCore::observe_autocorrect_outcome` | method — `featherkey-core` |
| `FeatherKeyCore::observe_delete_retype` | method — `featherkey-core` |
| `FeatherKeyCore::observe_language` | method — `featherkey-core` |
| `FeatherKeyCore::observe_strip_pick` | method — `featherkey-core` |
| `FeatherKeyCore::observe_swipe_replaced` | method — `featherkey-core` |
| `FeatherKeyCore::observe_tap` | method — `featherkey-core` |
| `FeatherKeyCore::persist` | method — `featherkey-core` |
| `FeatherKeyCore::preceding_word_starts_sentence` | method — `featherkey-core` |
| `FeatherKeyCore::rank_candidates` | method — `featherkey-core` |
| `FeatherKeyCore::rank_suggestions` | method — `featherkey-core` |
| `FeatherKeyCore::record_emoji_use` | method — `featherkey-core` |
| `FeatherKeyCore::restore` | method — `featherkey-core` |
| `FeatherKeyCore::select_word_at` | method — `featherkey-core` |
| `FeatherKeyCore::set_active_languages` | method — `featherkey-core` |
| `FeatherKeyCore::set_diagnostics_enabled` | method — `featherkey-core` |
| `FeatherKeyCore::set_latin_layout` | method — `featherkey-core` |
| `FeatherKeyCore::set_layout` | method — `featherkey-core` |
| `FeatherKeyCore::smart_quote` | method — `featherkey-core` |
| `FeatherKeyCore::suggest` | method — `featherkey-core` |
| `FeatherKeyCore::swipe_bias` | method — `featherkey-core` |
| `FeatherKeyCore::tap_offsets` | method — `featherkey-core` |
| `FeatherKeyCore::use_alpha_layout` | method — `featherkey-core` |
| `FeatherKeyCore::use_numeric_layout` | method — `featherkey-core` |
| `FeatherKeyCore::use_symbols_layout` | method — `featherkey-core` |
| `FeatherKeyCore::word_frequency` | method — `featherkey-core` |
| `FeatherKeyError` | enum — `featherkey-core::error` |
| `FeatherKeyImeService` | kotlin class — `:ime-service` |
| `FeatherKeyImeService.onCreate` | kotlin fun — `:ime-service` |
| `FeatherKeyImeService.onCreateInputView` | kotlin fun — `:ime-service` |
| `FeatherKeyImeService.onDestroy` | kotlin fun — `:ime-service` |
| `FeatherKeyImeService.onFinishInput` | kotlin fun — `:ime-service` |
| `FeatherKeyImeService.onStartInput` | kotlin fun — `:ime-service` |
| `FeatherKeyImeService.onStartInputView` | kotlin fun — `:ime-service` |
| `FeatherKeyTheme` | kotlin fun — `:settings-ui` |
| `FEATURE_BOUND` | const — `featherkey-neural-ranker` |
| `FfiAutocorrectOutcome` | enum — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiCandidate` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiCorrection` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiCorrectionSignal` | enum — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiDecode` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiDiagnosticEvent` | struct — `featherkey-core::ffi::diagnostics` *(internal)* |
| `FfiDialKey` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiEmojiCategory` | struct — `featherkey-core::ffi::emoji` *(internal)* |
| `FfiError` | enum — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiKey` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiLatinLayout` | enum — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiPoint` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiRankCandidate` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiRanked` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiSelection` | struct — `featherkey-core::ffi::editing` *(internal)* |
| `FfiSeparatorKey` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiShiftMode` | enum — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiSource` | enum — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiSuggestion` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiSwipeBias` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiTapOffset` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiTransition` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FfiWordFreq` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `FieldLayout` | kotlin object — `:ime-service` |
| `FieldLayout.affixKeys` | kotlin fun — `:ime-service` |
| `FieldLayout.initialPage` | kotlin fun — `:ime-service` |
| `FieldSensitivity` | kotlin fun interface — `:ffi-bridge` |
| `FieldSensitivity.isSensitive` | kotlin fun — `:ffi-bridge` |
| `FLOOR` | const — `featherkey-language-momentum`; const — `featherkey-tap-sequence` |
| `fold` | fn — `featherkey-fold` |
| `fold_char` | fn — `featherkey-fold` |
| `FunctionKey` | kotlin enum class — `:keyboard-view` |
| `GATE_LR` | const — `featherkey-autocorrect-gate` |
| `GateFeatures` | struct — `featherkey-autocorrect-gate` |
| `GateFeatures::to_array` | method — `featherkey-autocorrect-gate` |
| `GestureDecoder` | kotlin object — `:ime-service` |
| `GestureDecoder.decode` | kotlin fun — `:ime-service` |
| `GestureDecoder.keyPath` | kotlin fun — `:ime-service` |
| `GestureGeometry` | kotlin object — `:ime-service` |
| `GestureGeometry.shiftCenters` | kotlin fun — `:ime-service` |
| `GestureIndex` | struct — `featherkey-gesture` |
| `GestureIndex::build` | method — `featherkey-gesture` |
| `GestureIndex::is_empty` | method — `featherkey-gesture` |
| `GraphemeDeletion` | kotlin object — `:ime-service` |
| `GraphemeDeletion.lastClusterLength` | kotlin fun — `:ime-service` |
| `guard` | fn — `featherkey-crash-guard` |
| `guard_result` | fn — `featherkey-crash-guard` |
| `GuardError` | enum — `featherkey-crash-guard` |
| `has_alternates` | fn — `featherkey-keymap` |
| `HEAD_START` | const — `featherkey-language-momentum` |
| `hypotheses` | fn — `featherkey-tap-sequence::beam` |
| `Hypothesis` | struct — `featherkey-tap-sequence::beam` |
| `InitialPage` | kotlin enum class — `:keyboard-view` |
| `InputDecoder` | trait — `featherkey-input-decoder` |
| `InputDecoder::decode` | method — `featherkey-input-decoder` |
| `INPUTS` | const — `featherkey-autocorrect-gate`; const — `featherkey-neural-ranker`; const — `featherkey-neural-tap` |
| `is_learnable` | fn — `featherkey-context` |
| `is_storable` | fn — `featherkey-context` |
| `Key` | struct — `featherkey-layout-engine` |
| `Key::center` | method — `featherkey-layout-engine` |
| `Key::new` | method — `featherkey-layout-engine` |
| `key_path` | fn — `featherkey-gesture` |
| `KeyboardAccessibility` | kotlin class — `:accessibility-adapter` |
| `KeyboardAccessibility.announce` | kotlin fun — `:accessibility-adapter` |
| `KeyboardAccessibility.isEnabled` | kotlin val/var — `:accessibility-adapter` |
| `KeyboardAccessibility.sendKeyEvent` | kotlin fun — `:accessibility-adapter` |
| `KeyboardAppearance` | kotlin class — `:platform-services` |
| `KeyboardAppearance.haptics` | kotlin val/var — `:platform-services` |
| `KeyboardAppearance.height` | kotlin val/var — `:platform-services` |
| `KeyboardAppearance.keyOutlines` | kotlin val/var — `:platform-services` |
| `KeyboardAppearancePrefs` | kotlin class — `:platform-services` |
| `KeyboardAppearancePrefs.haptics` | kotlin fun — `:platform-services` |
| `KeyboardAppearancePrefs.height` | kotlin fun — `:platform-services` |
| `KeyboardAppearancePrefs.keyOutlines` | kotlin fun — `:platform-services` |
| `KeyboardAppearancePrefs.setHaptics` | kotlin fun — `:platform-services` |
| `KeyboardAppearancePrefs.setHeight` | kotlin fun — `:platform-services` |
| `KeyboardAppearancePrefs.setKeyOutlines` | kotlin fun — `:platform-services` |
| `KeyboardAppearancePrefs.snapshot` | kotlin fun — `:platform-services` |
| `KeyboardCore` | struct — `featherkey-core::ffi` *(internal)* |
| `KeyboardCore::active_languages` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::add_to_dictionary` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::alternates_for` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::auto_capitalize` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::choose_correction` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::collapses_preceding_space` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::correct` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::correction_clear` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::correction_expire_withheld` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::correction_note_withheld` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::correction_on_autocorrect` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::correction_on_backspace_undo` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::correction_on_delete_retype` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::correction_on_manual_word` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::correction_on_suggestion_picked` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::correction_reset` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::cursor_left` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::cursor_right` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::cursor_word_left` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::cursor_word_right` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::decimal_separator` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::decode` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::decode_gesture` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::diagnostics_snapshot` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::dialpad_keys` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::double_space_period` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::emoji_categories` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::emoji_recents` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::import_context` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::import_emoji_recents` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::import_frequencies` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::layout_keys` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::learn_word` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::learned_frequencies` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::match_case` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::observe_autocorrect_outcome` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::observe_delete_retype` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::observe_language` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::observe_proper_noun` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::observe_strip_pick` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::observe_swipe_replaced` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::observe_tap` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::open` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::persist` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::preceding_word_starts_sentence` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::proper_case` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::rank` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::rank_suggestions` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::record_emoji_use` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::select_word_at` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::set_active_languages` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::set_diagnostics_enabled` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::set_latin_layout` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::shift_after_auto_caps` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::shift_after_letter` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::shift_on_tap` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::smart_quote` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::suggest` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::swipe_bias` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::tap_offsets` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::use_alpha_layout` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::use_numeric_layout` | method — `featherkey-core` *(internal)* |
| `KeyboardCore::use_symbols_layout` | method — `featherkey-core` *(internal)* |
| `KeyboardGeometry` | kotlin object — `:keyboard-view` |
| `KeyboardGeometry.bottomBandPx` | kotlin fun — `:keyboard-view` |
| `KeyboardGeometry.contentTopPx` | kotlin fun — `:keyboard-view` |
| `KeyboardGeometry.DIAL_ROW_FACTOR` | kotlin val/var — `:keyboard-view` |
| `KeyboardGeometry.dialRowPx` | kotlin fun — `:keyboard-view` |
| `KeyboardGeometry.MAX_METRIC_SCALE` | kotlin val/var — `:keyboard-view` |
| `KeyboardGeometry.metricScale` | kotlin fun — `:keyboard-view` |
| `KeyboardGeometry.MIN_METRIC_SCALE` | kotlin val/var — `:keyboard-view` |
| `KeyboardGeometry.REFERENCE_SHORT_SIDE_DP` | kotlin val/var — `:keyboard-view` |
| `KeyboardGeometry.stripSubRects` | kotlin fun — `:keyboard-view` |
| `KeyboardGeometry.totalHeightPx` | kotlin fun — `:keyboard-view` |
| `KeyboardHeight` | kotlin enum class — `:platform-services` |
| `KeyboardHeight.fromTag` | kotlin fun — `:platform-services` |
| `KeyboardLanguage` | kotlin class — `:platform-services` |
| `KeyboardLayoutChoice` | kotlin enum class — `:platform-services` |
| `KeyboardLayoutChoice.fromTag` | kotlin fun — `:platform-services` |
| `KeyboardLayoutPrefs` | kotlin class — `:platform-services` |
| `KeyboardLayoutPrefs.choice` | kotlin fun — `:platform-services` |
| `KeyboardLayoutPrefs.setChoice` | kotlin fun — `:platform-services` |
| `KeyboardView` | kotlin class — `:keyboard-view` |
| `KeyboardView.affixKeys` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.applyAppearance` | kotlin fun — `:keyboard-view` |
| `KeyboardView.armShift` | kotlin fun — `:keyboard-view` |
| `KeyboardView.capsLocked` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.consumeShift` | kotlin fun — `:keyboard-view` |
| `KeyboardView.emojiCategories` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.hapticsEnabled` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.heightScale` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.imeNavBarPresent` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.keyOutlines` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.keys` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.onAccentAlternates` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.onAccentKey` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.onAttachedToWindow` | kotlin fun — `:keyboard-view` |
| `KeyboardView.onCharKey` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.onConfigurationChanged` | kotlin fun — `:keyboard-view` |
| `KeyboardView.onDetachedFromWindow` | kotlin fun — `:keyboard-view` |
| `KeyboardView.onDraw` | kotlin fun — `:keyboard-view` |
| `KeyboardView.onEmoji` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.onFunctionKey` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.onGesture` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.onKeyTouch` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.onMeasure` | kotlin fun — `:keyboard-view` |
| `KeyboardView.onShiftTap` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.onSuggestion` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.onTouchEvent` | kotlin fun — `:keyboard-view` |
| `KeyboardView.recents` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.resetPage` | kotlin fun — `:keyboard-view` |
| `KeyboardView.setDialpadRows` | kotlin fun — `:keyboard-view` |
| `KeyboardView.shifted` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.shiftMode` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.spaceHint` | kotlin val/var — `:keyboard-view` |
| `KeyboardView.suggestions` | kotlin val/var — `:keyboard-view` |
| `KeyCandidate` | struct — `featherkey-core` |
| `KeyCandidates` | struct — `featherkey-input-decoder` |
| `KeyCandidates::best` | method — `featherkey-input-decoder` |
| `KeyCandidates::ranked` | method — `featherkey-input-decoder` |
| `KeyId` | struct — `featherkey-kernel` |
| `KeyId::ch` | method — `featherkey-kernel` |
| `KeyRepeat` | kotlin object — `:keyboard-view` |
| `KeyRepeat.INITIAL_MS` | kotlin val/var — `:keyboard-view` |
| `KeyRepeat.MIN_MS` | kotlin val/var — `:keyboard-view` |
| `KeyRepeat.next` | kotlin fun — `:keyboard-view` |
| `KeyRepeat.START_MS` | kotlin val/var — `:keyboard-view` |
| `KeyRepeat.STEP_MS` | kotlin val/var — `:keyboard-view` |
| `KeystoreKeyProvider` | kotlin class — `:platform-services` |
| `KeystoreKeyProvider.provisionDataKey` | kotlin fun — `:platform-services` |
| `LangId` | struct — `featherkey-locale-manager` |
| `LangId::as_str` | method — `featherkey-locale-manager` |
| `LangId::new` | method — `featherkey-locale-manager` |
| `Language` | kotlin class — `:ffi-bridge` |
| `LanguageBundle` | kotlin object — `:platform-services` |
| `LanguageBundle.COMPANIONS` | kotlin val/var — `:platform-services` |
| `LanguageBundle.LB` | kotlin val/var — `:platform-services` |
| `LanguageBundle.withCompanions` | kotlin fun — `:platform-services` |
| `LanguageCatalog` | kotlin object — `:platform-services` |
| `LanguageCatalog.all` | kotlin fun — `:platform-services` |
| `LanguageCatalog.displayName` | kotlin fun — `:platform-services` |
| `LanguagePack` | struct — `featherkey-core::ffi::ffi_types` *(internal)* |
| `LanguagePrefs` | kotlin class — `:platform-services` |
| `LanguagePrefs.activeTags` | kotlin fun — `:platform-services` |
| `LanguagePrefs.cyclePrimary` | kotlin fun — `:platform-services` |
| `LanguagePrefs.setActiveTags` | kotlin fun — `:platform-services` |
| `LatinLayout` | enum — `featherkey-layout-engine::scripts`; kotlin enum class — `:ffi-bridge` |
| `LatinLayout::build` | method — `featherkey-layout-engine` |
| `Layout` | struct — `featherkey-layout-engine` |
| `Layout::alpha_for` | method — `featherkey-layout-engine` |
| `Layout::azerty` | method — `featherkey-layout-engine` |
| `Layout::center_of` | method — `featherkey-layout-engine` |
| `Layout::cyrillic` | method — `featherkey-layout-engine` |
| `Layout::direction` | method — `featherkey-layout-engine` |
| `Layout::greek` | method — `featherkey-layout-engine` |
| `Layout::is_empty` | method — `featherkey-layout-engine` |
| `Layout::keys` | method — `featherkey-layout-engine` |
| `Layout::kind` | method — `featherkey-layout-engine` |
| `Layout::new` | method — `featherkey-layout-engine` |
| `Layout::normalize` | method — `featherkey-layout-engine` |
| `Layout::numeric` | method — `featherkey-layout-engine` |
| `Layout::qwerty` | method — `featherkey-layout-engine` |
| `Layout::qwerty_tracer_row` | method — `featherkey-layout-engine` |
| `Layout::qwertz` | method — `featherkey-layout-engine` |
| `Layout::symbols` | method — `featherkey-layout-engine` |
| `Layout::with_direction` | method — `featherkey-layout-engine` |
| `LayoutKey` | struct — `featherkey-core` |
| `LayoutKeyDto` | kotlin class — `:ffi-bridge` |
| `LayoutKeyDto.height` | kotlin val/var — `:ffi-bridge` |
| `LayoutKeyDto.label` | kotlin val/var — `:ffi-bridge` |
| `LayoutKeyDto.width` | kotlin val/var — `:ffi-bridge` |
| `LayoutKeyDto.x` | kotlin val/var — `:ffi-bridge` |
| `LayoutKeyDto.y` | kotlin val/var — `:ffi-bridge` |
| `LayoutKind` | enum — `featherkey-layout-engine::kind` |
| `LayoutPage` | kotlin enum class — `:ffi-bridge` |
| `LegacyMigration` | kotlin object — `:ime-service` |
| `LegacyMigration.isPending` | kotlin fun — `:ime-service` |
| `LegacyMigration.migrate` | kotlin fun — `:ime-service` |
| `LegacyMigration.parseContext` | kotlin fun — `:ime-service` |
| `LegacyMigration.parseUsage` | kotlin fun — `:ime-service` |
| `Lexicon` | trait — `featherkey-tap-sequence` |
| `Lexicon::completions` | method — `featherkey-tap-sequence` |
| `Lexicon::is_live_prefix` | method — `featherkey-tap-sequence` |
| `LexiconPack` | struct — `featherkey-autocorrect` |
| `Lexicons` | kotlin object — `:ime-service` |
| `Lexicons.load` | kotlin fun — `:ime-service` |
| `LM_WEIGHT_LANG` | const — `featherkey-candidate-ranker` |
| `LmScores` | struct — `featherkey-neural-lm::model` |
| `LocaleError` | enum — `featherkey-locale-manager` |
| `LocaleManager` | struct — `featherkey-locale-manager` |
| `LocaleManager::active` | method — `featherkey-locale-manager` |
| `LocaleManager::detect` | method — `featherkey-locale-manager` |
| `LocaleManager::new` | method — `featherkey-locale-manager` |
| `LocaleManager::recognizes` | method — `featherkey-locale-manager` |
| `LocaleManager::set_active` | method — `featherkey-locale-manager` |
| `map_latin` | fn — `featherkey-core::ffi::ffi_types` *(internal)* |
| `match_case` | fn — `featherkey-smart-typing` |
| `MAX_COMPLETIONS` | const — `featherkey-dictionary` |
| `MAX_SUGGESTIONS` | const — `featherkey-prediction` |
| `MAX_TAPS` | const — `featherkey-tap-sequence` |
| `MAX_VOCAB` | const — `featherkey-neural-lm::vocab` *(internal)* |
| `MESSAGE` | const — `featherkey-easter-egg` |
| `MIN_TOKEN_CHARS` | const — `featherkey-context` |
| `Mlp` | struct — `featherkey-nn` |
| `Mlp::forward` | method — `featherkey-nn` |
| `Mlp::from_bytes` | method — `featherkey-nn` |
| `Mlp::from_linear` | method — `featherkey-nn` |
| `Mlp::inputs` | method — `featherkey-nn` |
| `Mlp::to_bytes` | method — `featherkey-nn` |
| `Mlp::train_step` | method — `featherkey-nn` |
| `Mlp::with_weights` | method — `featherkey-nn` |
| `MlpMulti` | struct — `featherkey-nn::multi` |
| `MlpMulti::forward` | method — `featherkey-nn` |
| `MlpMulti::from_bytes` | method — `featherkey-nn` |
| `MlpMulti::hidden` | method — `featherkey-nn` |
| `MlpMulti::inputs` | method — `featherkey-nn` |
| `MlpMulti::outputs` | method — `featherkey-nn` |
| `MlpMulti::reset_output_row` | method — `featherkey-nn` |
| `MlpMulti::softmax` | method — `featherkey-nn` |
| `MlpMulti::to_bytes` | method — `featherkey-nn` |
| `MlpMulti::train_step` | method — `featherkey-nn` |
| `MlpMulti::with_weights` | method — `featherkey-nn` |
| `Momentum` | struct — `featherkey-language-momentum` |
| `Momentum::new` | method — `featherkey-language-momentum` |
| `Momentum::observe` | method — `featherkey-language-momentum` |
| `Momentum::set_languages` | method — `featherkey-language-momentum` |
| `Momentum::weight_of` | method — `featherkey-language-momentum` |
| `move_left` | fn — `featherkey-editing::cursor` |
| `move_right` | fn — `featherkey-editing::cursor` |
| `Namespace` | enum — `featherkey-contracts` |
| `Namespace::as_str` | method — `featherkey-contracts` |
| `NearestKeyDecoder` | struct — `featherkey-input-decoder` |
| `NearestKeyDecoder::new` | method — `featherkey-input-decoder` |
| `NeuralRanker` | struct — `featherkey-neural-ranker` |
| `NeuralRanker::from_prior` | method — `featherkey-neural-ranker` |
| `NeuralRanker::load` | method — `featherkey-neural-ranker` |
| `NeuralRanker::persist` | method — `featherkey-neural-ranker` |
| `NeuralRanker::reinforce` | method — `featherkey-neural-ranker` |
| `NeuralRanker::score` | method — `featherkey-neural-ranker` |
| `NextWordLm` | struct — `featherkey-neural-lm::model` |
| `NextWordLm::confidence` | method — `featherkey-neural-lm` |
| `NextWordLm::load` | method — `featherkey-neural-lm` |
| `NextWordLm::log_uniform` | method — `featherkey-neural-lm` |
| `NextWordLm::logprob_in` | method — `featherkey-neural-lm` |
| `NextWordLm::new` | method — `featherkey-neural-lm` |
| `NextWordLm::observe` | method — `featherkey-neural-lm` |
| `NextWordLm::persist` | method — `featherkey-neural-lm` |
| `NextWordLm::rank_next` | method — `featherkey-neural-lm` |
| `NextWordLm::score_next` | method — `featherkey-neural-lm` |
| `NextWordLm::scores` | method — `featherkey-neural-lm` |
| `NnError` | enum — `featherkey-nn::error` |
| `NoClobberCorrector` | struct — `featherkey-autocorrect` |
| `NoClobberCorrector::assess` | method — `featherkey-autocorrect` |
| `NoClobberCorrector::new` | method — `featherkey-autocorrect` |
| `OnboardingFlow` | kotlin fun — `:onboarding` |
| `Outcome` | enum — `featherkey-correction-events` |
| `Personalization` | struct — `featherkey-personalization` |
| `Personalization::evidence` | method — `featherkey-personalization` |
| `Personalization::frequencies` | method — `featherkey-personalization` |
| `Personalization::frequency` | method — `featherkey-personalization` |
| `Personalization::import` | method — `featherkey-personalization` |
| `Personalization::is_known` | method — `featherkey-personalization` |
| `Personalization::is_whitelisted` | method — `featherkey-personalization` |
| `Personalization::kept` | method — `featherkey-personalization` |
| `Personalization::load` | method — `featherkey-personalization` |
| `Personalization::new` | method — `featherkey-personalization` |
| `Personalization::note_kept` | method — `featherkey-personalization` |
| `Personalization::note_rejected` | method — `featherkey-personalization` |
| `Personalization::observe` | method — `featherkey-personalization` |
| `Personalization::observe_proper_noun` | method — `featherkey-personalization` |
| `Personalization::opinionated_words` | method — `featherkey-personalization` |
| `Personalization::persist` | method — `featherkey-personalization` |
| `Personalization::proper_nouns` | method — `featherkey-personalization` |
| `Personalization::rejected` | method — `featherkey-personalization` |
| `Personalization::whitelist` | method — `featherkey-personalization` |
| `PhysicalKeyboardLayout` | kotlin object — `:platform-services` |
| `PhysicalKeyboardLayout.classify` | kotlin fun — `:platform-services` |
| `PhysicalKeyboardLayout.detect` | kotlin fun — `:platform-services` |
| `Point` | struct — `featherkey-gesture::score` |
| `positional_score` | fn — `featherkey-candidate-ranker` |
| `preceding_word_starts_sentence` | fn — `featherkey-smart-typing` |
| `Predictor` | trait — `featherkey-contracts` |
| `Predictor::suggest` | method — `featherkey-contracts` |
| `ProperCaser` | struct — `featherkey-propercase` |
| `ProperCaser::case` | method — `featherkey-propercase` |
| `ProperCaser::new` | method — `featherkey-propercase` |
| `rank` | fn — `featherkey-candidate-ranker` |
| `rank_by` | fn — `featherkey-candidate-ranker` |
| `rank_with_bias` | fn — `featherkey-candidate-ranker` |
| `RankedCandidate` | struct — `featherkey-contracts` |
| `RankFeatures` | struct — `featherkey-neural-ranker` |
| `RankFeatures::to_array` | method — `featherkey-neural-ranker` |
| `Recents` | struct — `featherkey-emoji::recents` |
| `Recents::import` | method — `featherkey-emoji` |
| `Recents::list` | method — `featherkey-emoji` |
| `Recents::load` | method — `featherkey-emoji` |
| `Recents::new` | method — `featherkey-emoji` |
| `Recents::persist` | method — `featherkey-emoji` |
| `Recents::record` | method — `featherkey-emoji` |
| `RecentWords` | struct — `featherkey-core::recent` *(internal)* |
| `RecentWords::new` | method — `featherkey-core` *(internal)* |
| `RecentWords::push` | method — `featherkey-core` *(internal)* |
| `RecentWords::two_word_context` | method — `featherkey-core` *(internal)* |
| `Rect4` | kotlin class — `:keyboard-view` |
| `RedbSecureStore` | struct — `featherkey-secure-store` |
| `RedbSecureStore::open` | method — `featherkey-secure-store` |
| `RenderKey` | kotlin class — `:keyboard-view` |
| `RESIDUAL_BOUND` | const — `featherkey-autocorrect-gate` |
| `score` | fn — `featherkey-candidate-ranker` |
| `SecureStore` | trait — `featherkey-contracts` |
| `SecureStore::get` | method — `featherkey-contracts` |
| `SecureStore::put` | method — `featherkey-contracts` |
| `select_word` | fn — `featherkey-editing::selection` |
| `SensitiveContextSource` | trait — `featherkey-contracts` |
| `SensitiveContextSource::is_sensitive` | method — `featherkey-contracts` |
| `SensitiveField` | trait — `featherkey-core::ffi` *(internal)* |
| `SensitiveField::is_sensitive` | method — `featherkey-core` *(internal)* |
| `SensitivityPolicy` | struct — `featherkey-sensitive-context` |
| `SensitivityPolicy::new` | method — `featherkey-sensitive-context` |
| `SensitivityPolicy::should_suppress` | method — `featherkey-sensitive-context` |
| `SessionPlan` | kotlin class — `:platform-services` |
| `SessionPlan.close` | kotlin val/var — `:platform-services` |
| `SessionPlan.of` | kotlin fun — `:platform-services` |
| `SessionPlan.open` | kotlin val/var — `:platform-services` |
| `SessionPlan.order` | kotlin val/var — `:platform-services` |
| `SettingsActivity` | kotlin class — `:settings-ui` |
| `SettingsActivity.onCreate` | kotlin fun — `:settings-ui` |
| `SettingsActivity.onResume` | kotlin fun — `:settings-ui` |
| `SettingsRegistry` | kotlin object — `:settings-ui` |
| `SettingsRegistry.sections` | kotlin val/var — `:settings-ui` |
| `SettingsState` | kotlin class — `:settings-ui` |
| `SettingsState.appearance` | kotlin val/var — `:settings-ui` |
| `SettingsState.hasLearnedData` | kotlin val/var — `:settings-ui` |
| `SettingsState.initialActive` | kotlin val/var — `:settings-ui` |
| `SettingsState.isDefaultKeyboard` | kotlin val/var — `:settings-ui` |
| `SettingsState.languages` | kotlin val/var — `:settings-ui` |
| `SettingsState.layoutPrefs` | kotlin val/var — `:settings-ui` |
| `SettingsState.learningEnabled` | kotlin val/var — `:settings-ui` |
| `SettingsState.onActiveChanged` | kotlin val/var — `:settings-ui` |
| `SettingsState.onCleared` | kotlin val/var — `:settings-ui` |
| `SettingsState.onClearLearned` | kotlin val/var — `:settings-ui` |
| `SettingsState.onEnableKeyboard` | kotlin val/var — `:settings-ui` |
| `SettingsState.onLearningChanged` | kotlin val/var — `:settings-ui` |
| `SettingsState.typingPrefs` | kotlin val/var — `:settings-ui` |
| `shift_after_auto_caps` | fn — `featherkey-smart-typing::shift` |
| `shift_after_letter` | fn — `featherkey-smart-typing::shift` |
| `shift_on_tap` | fn — `featherkey-smart-typing::shift` |
| `ShiftMode` | enum — `featherkey-smart-typing::shift`; kotlin enum class — `:keyboard-view`; kotlin fun — `:keyboard-view` |
| `ShiftState` | kotlin enum class — `:ffi-bridge` |
| `smart_quote` | fn — `featherkey-smart-typing` |
| `Source` | enum — `featherkey-contracts` |
| `SOURCE_PRIOR_DEVICE` | const — `featherkey-candidate-ranker` |
| `SOURCE_PRIOR_LEXICON` | const — `featherkey-candidate-ranker` |
| `SpellVerdict` | kotlin object — `:platform-services` |
| `SpellVerdict.assertsKnown` | kotlin fun — `:platform-services` |
| `SpellVerdict.usableSuggestions` | kotlin fun — `:platform-services` |
| `Standing` | enum — `featherkey-word-standing` |
| `standing` | fn — `featherkey-word-standing` |
| `standing_discount` | fn — `featherkey-gesture::score` |
| `StatisticalPredictor` | struct — `featherkey-prediction` |
| `StatisticalPredictor::new` | method — `featherkey-prediction` |
| `StatisticalPredictor::new_ranked` | method — `featherkey-prediction` |
| `StatisticalPredictor::suggest_ranked` | method — `featherkey-prediction` |
| `StoreError` | enum — `featherkey-contracts` |
| `StripRects` | kotlin class — `:keyboard-view` |
| `Suggestion` | struct — `featherkey-contracts` |
| `Suggestions` | struct — `featherkey-contracts` |
| `SuggestionStrip` | kotlin object — `:ime-service` |
| `SuggestionStrip.withGuaranteedVariant` | kotlin fun — `:ime-service` |
| `SystemClock` | struct — `featherkey-core::diagnostics_api` *(internal)* |
| `TAIL_PENALTY` | const — `featherkey-tap-sequence` |
| `TapDisambiguator` | kotlin object — `:ime-service` |
| `TapDisambiguator.choose` | kotlin fun — `:ime-service` |
| `TapDistribution` | struct — `featherkey-tap-sequence` |
| `TapDistribution::best` | method — `featherkey-tap-sequence` |
| `TapDistribution::from_ranked` | method — `featherkey-tap-sequence` |
| `TapDistribution::is_empty` | method — `featherkey-tap-sequence` |
| `TapDistribution::keys` | method — `featherkey-tap-sequence` |
| `TapDistribution::len` | method — `featherkey-tap-sequence` |
| `TapLatch` | struct — `featherkey-easter-egg` |
| `TapLatch::new` | method — `featherkey-easter-egg` |
| `TapLatch::pending` | method — `featherkey-easter-egg` |
| `TapLatch::tap` | method — `featherkey-easter-egg` |
| `TAPS_TO_REVEAL` | const — `featherkey-easter-egg` |
| `TapSequence` | struct — `featherkey-tap-sequence` |
| `TapSequence::capacity` | method — `featherkey-tap-sequence` |
| `TapSequence::clear` | method — `featherkey-tap-sequence` |
| `TapSequence::committed` | method — `featherkey-tap-sequence` |
| `TapSequence::is_empty` | method — `featherkey-tap-sequence` |
| `TapSequence::len` | method — `featherkey-tap-sequence` |
| `TapSequence::new` | method — `featherkey-tap-sequence` |
| `TapSequence::pop` | method — `featherkey-tap-sequence` |
| `TapSequence::push` | method — `featherkey-tap-sequence` |
| `TapSequence::taps` | method — `featherkey-tap-sequence` |
| `TapSequence::truncate` | method — `featherkey-tap-sequence` |
| `TapWarp` | struct — `featherkey-neural-tap` |
| `TapWarp::from_prior` | method — `featherkey-neural-tap` |
| `TapWarp::load` | method — `featherkey-neural-tap` |
| `TapWarp::persist` | method — `featherkey-neural-tap` |
| `TapWarp::reinforce` | method — `featherkey-neural-tap` |
| `TapWarp::warp` | method — `featherkey-neural-tap` |
| `Token` | struct — `featherkey-contracts` |
| `TouchModel` | struct — `featherkey-touch-model` |
| `TouchModel::covariance` | method — `featherkey-touch-model` |
| `TouchModel::is_unbiased` | method — `featherkey-touch-model` |
| `TouchModel::load` | method — `featherkey-touch-model` |
| `TouchModel::observations` | method — `featherkey-touch-model` |
| `TouchModel::observe` | method — `featherkey-touch-model` |
| `TouchModel::offset` | method — `featherkey-touch-model` |
| `TouchModel::offsets` | method — `featherkey-touch-model` |
| `TouchModel::persist` | method — `featherkey-touch-model` |
| `TouchModel::unbiased` | method — `featherkey-touch-model` |
| `TouchModelError` | enum — `featherkey-touch-model` |
| `TouchPoint` | struct — `featherkey-kernel` |
| `TouchPoint::new` | method — `featherkey-kernel` |
| `TypingBehavior` | kotlin class — `:platform-services` |
| `TypingBehavior.autoCapitalize` | kotlin val/var — `:platform-services` |
| `TypingBehavior.autoCorrect` | kotlin val/var — `:platform-services` |
| `TypingBehavior.periodShortcut` | kotlin val/var — `:platform-services` |
| `TypingBehavior.predictions` | kotlin val/var — `:platform-services` |
| `TypingBehaviorPrefs` | kotlin class — `:platform-services` |
| `TypingBehaviorPrefs.autoCapitalize` | kotlin fun — `:platform-services` |
| `TypingBehaviorPrefs.autoCorrect` | kotlin fun — `:platform-services` |
| `TypingBehaviorPrefs.periodShortcut` | kotlin fun — `:platform-services` |
| `TypingBehaviorPrefs.predictions` | kotlin fun — `:platform-services` |
| `TypingBehaviorPrefs.setAutoCapitalize` | kotlin fun — `:platform-services` |
| `TypingBehaviorPrefs.setAutoCorrect` | kotlin fun — `:platform-services` |
| `TypingBehaviorPrefs.setPeriodShortcut` | kotlin fun — `:platform-services` |
| `TypingBehaviorPrefs.setPredictions` | kotlin fun — `:platform-services` |
| `TypingBehaviorPrefs.snapshot` | kotlin fun — `:platform-services` |
| `TypingContext` | struct — `featherkey-contracts` |
| `TypingError` | enum — `featherkey-smart-typing` |
| `TypingSignals` | kotlin object — `:platform-services` |
| `TypingSignals.mayLearn` | kotlin fun — `:platform-services` |
| `TypingSignals.mayObserveLanguage` | kotlin fun — `:platform-services` |
| `UNK` | const — `featherkey-neural-lm::vocab` *(internal)* |
| `Vocab` | struct — `featherkey-neural-lm::vocab` |
| `Vocab::index_of` | method — `featherkey-neural-lm` |
| `Vocab::intern` | method — `featherkey-neural-lm` |
| `Vocab::is_empty` | method — `featherkey-neural-lm` |
| `Vocab::len` | method — `featherkey-neural-lm` |
| `Vocab::new` | method — `featherkey-neural-lm` |
| `Vocab::word_of` | method — `featherkey-neural-lm` |
| `Vocabulary` | kotlin class — `:ime-service` |
| `Vocabulary.accentedCanonical` | kotlin fun — `:ime-service` |
| `Vocabulary.accentVariantsOf` | kotlin fun — `:ime-service` |
| `Vocabulary.empty` | kotlin fun — `:ime-service` |
| `Vocabulary.forTest` | kotlin fun — `:ime-service` |
| `Vocabulary.hasWordPrefix` | kotlin fun — `:ime-service` |
| `Vocabulary.languagesOf` | kotlin fun — `:ime-service` |
| `Vocabulary.load` | kotlin fun — `:ime-service` |
| `Vocabulary.rankOf` | kotlin fun — `:ime-service` |
| `Vocabulary.words` | kotlin val/var — `:ime-service` |
| `WARP_BOUND` | const — `featherkey-neural-tap` |
| `WARP_LR` | const — `featherkey-neural-tap` |
| `word_left` | fn — `featherkey-editing::cursor` |
| `word_right` | fn — `featherkey-editing::cursor` |
| `WordEvidence` | struct — `featherkey-word-standing` |
