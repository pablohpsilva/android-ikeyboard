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

## Symbol keys

Currency (`$`), dash (`-`) and typographic quotes (`'`, `"`) go through the
same `alternates_for` with the same per-language ordering — a symbol is a
base key like any other, so there is no second table and no second FFI
method. Each of the four is a key that actually exists on the Android board
(`CellLayout.kt`: `-`, `$`, `"` in `NUMBERS_R2`, `'` in `PUNCT_R3`); a
variant table for a key nobody can press would be dead data.

Currency ordering follows the primary language (`pt` → `R$` first, euro-area
languages → `€` first). The Bitcoin sign `₿` is offered last by default and
never leads: it is the one entry that is not a national currency, so it
should not displace one someone types daily.

**Region is not distinguishable.** `alternates_for` keys priority on the
primary subtag (`pt-BR` → `pt`), so `en-GB` and `en-US` get the same order.
Widening the signature to take a region would change the FFI surface; the
full set is reachable either way.

## Deferred

- Long-press variants for `.` (ellipsis), `?` (`¿`) and `!` (`¡`). The
  variants are real, but arming a long-press on a key changes **when that
  key commits** — from finger-down to release — and `.` is the most
  timing-sensitive key on the board: it drives double-space-period, sentence
  detection and auto-capitalization. Changing its commit moment as a side
  effect of adding an ellipsis is a bad trade. A test in `lib.rs`
  (`the_deferred_punctuation_keys_have_no_variants_yet`) makes this deferral
  visible if someone adds them without reading this.
- The popup pixel hit-test (`variantIndexAt` in the retired `Accents.kt`)
  stays platform-side (`AccentSession.kt` / its Swift equivalent): it is
  geometry, not language data, and has no bearing on which variants exist.

## What this crate does *not* own

It decides **which variants** a character offers, and in what order. It does not
own the **selection**: opening the popup, tracking the finger across it, and
deciding which variant a release commits are still in each shell — Android's
`AccentSession`, iOS's `AccentPopupView`.

That split is deliberate for now. The selection state is driven from
`ACTION_MOVE` inside the view, 60–120 times a second, and what it computes is
pixel arithmetic (`(x - left) / cellWidth`) rather than typing policy. Routing it
through the core would put a native call on the drag path in exchange for no
shared knowledge, since the part that *is* shared knowledge — the variant list —
already comes from here.

### Deferred

Owning the selection state machine as well, so "slide-to-select" is genuinely
single-sourced. Revisit when the view gains a seam for drag state that does not
cross the FFI, or if a second shell shows the selection rule actually diverging.
See `docs/superpowers/specs/2026-08-14-shared-core-consolidation-design.md` §3.2.
