# Key-case visual feedback — design

**Date:** 2026-08-16
**Closes:** BR-76
**Status:** built, host-verified, **device-verified** (see Audit log pass 2)

## 1. The problem

Every letter key drew its label upper-case, always. Shift state was visible only
in the shift key's own icon, so the user could not see — before pressing —
whether the next keystroke would land as `a` or `A`. On a board that
auto-capitalizes at sentence starts, spends a one-shot shift on the next letter,
and holds caps lock across words, the case actually changes constantly and the
keys said nothing about it.

## 2. Root cause, which is not "a missing feature"

The case a key *shows* and the case it *commits* are one piece of knowledge, and
it had been split across two files that neither called nor knew about each other:

| Site | Rule it applied |
|---|---|
| `render/KeyPainter.kt:96` (draw) | `label.uppercase()` — unconditional |
| `input/TouchHandler.kt:39` (commit) | `if (shifted) decoded.uppercase() else decoded` |
| `render/KeyPainter.kt:176` (accent popup, draw) | `if (shifted) variant.uppercase() else variant` |
| `input/TouchHandler.kt:83` (accent pick, commit) | `if (shifted) ch.uppercase() else ch` |

Three of the four already agreed. The draw site for letters was the odd one out,
which is why the popup had correct feedback and the board did not. Adding a
fourth conditional at the draw site would have fixed the symptom and left the
duplication that produced it, so the change is: **one rule, one place, both
sites call it.**

## 3. Where the rule lives, and why not in the core

`ShiftMode.keyCap(text)` in `:keyboard-view`, beside the `ShiftMode` enum.

The obvious objection is that this repo puts typing decisions in the shared Rust
core so iOS inherits them. Two facts decide it the other way here:

1. **`:keyboard-view` may not reach the native bridge.** That constraint is
   already written down in `ShiftMode.kt:21`, and is why the shift *state
   machine* moved to `featherkey-smart-typing` while the *type* stayed in
   Kotlin. Drawing is the one thing the core cannot own.
2. **The board re-lays out every frame** (`KeyPainter.drawBoard` calls
   `layoutCells()` per draw, including during a swipe). A core-owned glyph rule
   would be a JNI hop per key per frame, ~30× per draw, to compute
   `.uppercase()`.

What *is* core-owned is the part that carries knowledge: `ShiftMode` and every
transition into it (`shift_on_tap`, `shift_after_letter`,
`shift_after_auto_caps`). `keyCap` renders that decision; it does not make one.

**The condition under which this moves to the core** is stated in the code and
pinned by a test: casing is currently locale-independent, because none of the
seven bundled languages (de, en, es, fr, it, lb, pt) case differently from
`Locale.ROOT`. The day FeatherKey ships Turkish, `i → I` becomes wrong (`İ` is
correct) and the rule needs the active language — which only the core has. At
that point it belongs in `featherkey-smart-typing` next to `match_case`, with
the shells calling it once per layout change rather than per glyph.

## 4. Preventing the regression

A comment saying "don't duplicate this" is not an enforcer. `check_one_key_cap_rule`
in `core/tools/fitness/check.py` fails the build when any Kotlin source outside
`ShiftMode.kt` puts a shift-state test and an upper-casing call in the same
expression — the exact shape of the original defect.

It deliberately does **not** flag caps-lock-only word casing
(`StripPresenter.kt:34`, `GestureHandler.kt:73`). Those answer a different
requirement: a swiped word or a suggestion is upper-cased only under caps lock,
because a one-shot shift capitalizes a first letter, not a word. Merging them
would couple two requirements that are free to diverge.

Its limit is honest and recorded: the scan is line-scoped, so a copy split
across two lines would pass. It catches the idiom someone reaches for when they
need a capital in a hurry, which is written on one line.

## 5. Alternatives rejected

| Alternative | Why not |
|---|---|
| Add `if (shifted)` at the draw site, done | Fixes the symptom; leaves four independent copies of one rule, which is what caused it. |
| Expose `key_cap` over UniFFI | Per-glyph per-frame JNI, and it breaks `:keyboard-view`'s no-bridge rule. Also costs a bindings regen + all three ABI `.so` rebuilt, for a rule that carries no language-dependent knowledge yet. |
| Have `layout_keys` return pre-cased labels | The clean core-owned shape, but it needs the shift mode as a parameter — an FFI signature change — and the labels are also the decoder's key *identities*, which must stay lower-case. Two meanings on one field. |
| A `lint`/detekt rule instead of a fitness function | The repo's enforcement lives in `fitness/check.py` and runs in both CI and `ci-local.sh`. A second mechanism for one rule is not worth the split. |

## 6. Scope held out

- **Suggestion-strip casing** is untouched (see §4).
- **The shift key's own icon** already reflects the three modes
  (`KeyIcons.kt:97`) and needed nothing.
- **Number/symbol pages** pass through `keyCap` harmlessly: caseless characters
  return unchanged, which a test pins in all three modes.

## Audit log

### Pass 1 — ✅ Complete and verified (host)

Requirements, each with its evidence:

- *Keys show the case that will be typed* — `KeyPainter.kt:96` now calls
  `shiftMode.keyCap(...)`. `KeyCapTest` (7 tests) pins OFF→lower,
  ONE_SHOT→upper, LOCKED→upper.
- *The accent popup follows the same rule* — `KeyPainter.kt:176` and
  `TouchHandler.kt:83` both call `keyCap`.
- *Shown case and committed case are one decision* — both call sites route
  through the single `fun ShiftMode.keyCap`; `check_one_key_cap_rule` fails the
  build on a third copy, proven firing by
  `test_a_reintroduced_copy_fails_the_gate`.
- *Non-Latin scripts and caseless characters* — covered by
  `non-latin scripts case with the rest` and
  `caseless characters are returned unchanged in every mode`.

Evidence run:

- RED seen first: `Unresolved reference 'keyCap'` × 14, `BUILD FAILED in 9s`.
- GREEN: `KeyCapTest` result XML `tests=7 failures=0 errors=0 skipped=0` — read
  from the XML, not from "BUILD SUCCESSFUL", because an UP-TO-DATE task prints
  the same line while running nothing.
- Kotlin shell, all modules: **184 tests, 0 failed, 0 skipped**
  (ffi-bridge 2, ime-service 84, keyboard-view 56, onboarding 5,
  platform-services 37).
- Tooling: `tools/tests/test_key_cap_rule.py` — **Ran 14 tests … OK**.
- `bash core/tools/ci-local.sh` → **ALL GATES PASSED**, with
  `fitness: … one key-cap rule` in the success line and the read-only
  postcondition OK.

### Pass 2 — ✅ Complete and verified (device, Galaxy A16 `RZCY51D0T1K`)

Signed release APK, `adb install -r` over the existing 0.3.0 (selection survived;
`default_input_method` still `com.featherkey/.ime.FeatherKeyImeService` after the
install). Native `.so` rebuilt for all three ABIs first — they are gitignored and
were absent from the tree, so an APK built without that step would have shipped a
dead bridge.

`bash apps/android/tools/verify-on-device.sh`:

```
device=RZCY51D0T1K ime=com.featherkey/.ime.FeatherKeyImeService
  ok   current IME is the one under test
  ok   IME window is shown
  ok   a key tap changed the focused field
verify-on-device: PASSED
```

BR-76 itself is a rendering requirement, so the evidence is the state machine
observed changing the *labels*, not a photograph of a keyboard:

| Step | Keys drawn | Shift icon |
|---|---|---|
| Unshifted field | `q w e r t y …` | hollow |
| One shift tap | `Q W E R T Y …` | filled |
| Type `a` (spends the one-shot) | back to `q w e r t y …` | hollow |

And the committed text matched what the keys showed at each step: with the
one-shot armed, tapping `a` then `s` left the field reading **`As`** (read from
the `uiautomator` tree, `text="As"`) — capital under the armed shift, lower-case
after it was spent. That is the draw/commit agreement BR-76 asks for, exercised
rather than inspected.
