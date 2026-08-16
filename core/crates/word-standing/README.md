# featherkey-word-standing

Decides whether a word has earned the right to veto an autocorrect (BR-77).
Given four numbers about the user's own behaviour — how often they typed it,
how often they defended it, how often they undid it themselves, and whether
they added it deliberately — returns `Unknown`, `Seen`, or `Mine`.

Only `Mine` vetoes a correction. `Seen` is the middle ground BR-77 adds: the
word is in the user's history and informs ranking and prediction, but has not
earned protection. Before this crate, `Personalization::is_known` answered
"have I ever typed this?" and `featherkey-autocorrect` read that as BR-12's
"clearly intended" — so typing a word once made it permanently uncorrectable,
and the keyboard got worse the longer it was used.

Losing standing matters as much as gaining it: `rejected` subtracts from
`typed`, so a habitual typo the user keeps deleting and retyping never
graduates however often it is typed.

No state, no I/O, no dependencies, no panics. The evidence is passed in, so
this crate never depends on `featherkey-personalization` — and the store never
depends on the policy.

## Serves (BRs)

BR-77; refines BR-12 without weakening it for explicitly added words.

## Tests

Inline unit tests and property tests in `src/lib.rs`; BDD spec in
`features/word-standing.feature`. The property tests pin the two absolute
rules (an added word and a defended word are always `Mine`) across every
input, not just the sampled ones.

`EARN` is a starting value, not a measurement. Tests pin the behaviour; none
of them assert the number.

## Deferred

- **Time decay of the counters.** A word abandoned two years ago keeps its
  standing forever. Decaying `typed`/`kept` would need a clock in a crate that
  is deliberately pure, and a stored timestamp per word in a map that must
  stay bounded by disagreements. Revisit only if a real user reports an old
  word winning against a current one.
- **Per-language standing.** Standing is currently global across all active
  languages, matching the boolean-union validity in BR-18.
