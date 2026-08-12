# featherkey-keymap

Long-press accent alternates for the Latin letters (BR-72, BR-18) — a
straight port of the retired Kotlin `Accents` object: same inventory, same
per-language front-ordering, same tests.

This crate owns **one** thing: given a base letter and the caller's active
languages (preference order, primary first), which accented variants to
offer and in what order. `INVENTORY` is the complete, de-duplicated set of
variants each base letter can produce — the union across the languages
FeatherKey serves. `PRIORITY` then front-loads the variants a given
language's typists reach for most, so a straight-down slide (which commits
the first cell) lands on the likely choice for that language. Ordering
follows the first *active* language that actually carries accents for the
letter — an English-primary user with Portuguese enabled still gets the
Portuguese order for `a`/`e`/`i`/`o`/`u`/`c` (the post-Tier-1 fix, verified
on-device, preserved here by the ordering tests).

No persistence, no FFI-boundary state: this is stateless data plus a pure
lookup, called fresh on every long-press.

## Serves (BRs)

BR-72 (slide-to-select alternates), BR-18 (ordering follows the active
languages).

## Tests

Inline unit tests in `src/lib.rs`, ported case-for-case from the retired
Kotlin `AccentsTest.kt`; BDD spec in `core/features/keymap.feature`.

## Deferred

- Currency (`$`), dash (`-`) and typographic-quote (`'`/`"`) long-press
  variants: a genuine iOS-parity gap, but there is no existing spec or
  oracle to port (verified: no such table exists anywhere in the Kotlin
  app). Tracked separately; needs its own symbol-set/ordering decision
  before it can be built.
- The popup pixel hit-test (`variantIndexAt` in the retired `Accents.kt`)
  stays platform-side (`AccentSession.kt` / its Swift equivalent): it is
  geometry, not language data, and has no bearing on which variants exist.
