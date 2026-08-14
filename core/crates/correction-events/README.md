# featherkey-correction-events

**One job:** Turn the shell's raw editing events into the learning signals the
correction model consumes.

The shell already observes an autocorrect commit, a backspace-undo, a suggestion
pick and a delete-then-retype. Deciding *what those mean* — which of them is a
"leave my word alone" hint, which confirms a correction survived, which confirms
the gate was too cautious — is policy, and it lives here so every shell derives
it identically. Pure, no dependencies, layer: `domain`.

## Why this is not part of `featherkey-corrections`

That crate owns the correction-signal **model**: the strip-pick preferences and
unwanted words, persisted encrypted under `Corrections`. This crate owns the
**derivation** that produces its inputs. Folding them together would give one
crate two reasons to change — a new persistence format, or a new event kind —
which is the "and" test in `CLAUDE.md` §4. They are deliberately separable: this
crate reads none of the model's data.

## The two lookbacks

Both are deliberately *bounded*, because a stale signal mis-trains the gate:

- **One-slot revert lookback.** Only a backspace *immediately* after an
  autocorrect is a revert. Any other event clears the slot (`reset`), which also
  reports `Kept` — the correction survived.
- **Withheld-note reach window.** When the gate declines a correction, a note is
  armed so that the user manually reaching that same word reads as `Reached`. The
  note expires on the next checked manual word, and `expire_withheld` bounds it
  across events that never produce one (a swipe, an emoji, a newline). The
  `withheld_fresh` shield exists so the weak word's *own* boundary self-check
  does not expire the note before a same-window delete-and-retype can reach it.

That shield is the subtlest rule here and the one a re-implementation would get
wrong; `tests.rs` pins it in three separate tests.

## Provenance

Ported from the Android Kotlin `CorrectionDetector`, which was the only written
specification. `tests.rs` reproduces `CorrectionDetectorTest.kt` one-for-one —
same test names, same reasoning in the comments — so the port stays checkable
against its source. One test is new: a negative pick index, reachable over the
FFI (`i32`, so Java can call it) but not from Kotlin.
