# Design — a gate may not modify the tree it is judging

Date: 2026-08-14
Status: approved for planning
Closes: the defect fixed narrowly in `58de1be`, generalised so the class cannot recur

---

## 1. The problem, stated as a class

`ci-local.sh`'s supply-chain step ran `cargo generate-lockfile` and then
"restored" the lock with `git checkout -- Cargo.lock`. That restores the
**committed** lock, not the tree's, so any task adding a crate or dependency had
its lock update silently discarded — and the step runs *last*, after the
`--locked` test had already passed on the good lock.

The observable result was the worst possible one:

```
ci-local: ALL GATES PASSED        exit 0
$ cargo check --workspace --locked
error: cannot update the lock file ... because --locked was passed
```

A green verdict about a tree that no longer existed by the time the verdict was
printed.

**The narrow fix (`58de1be`) is not enough.** It made *this* step restore the
right bytes. It left the underlying licence intact: a gate is still allowed to
write to the working tree, and the next one to do so will produce the same
undetectable outcome in a different file. The failure was never really about
`Cargo.lock`.

**The rule this design establishes:**

> A verification gate is **read-only** with respect to tracked files. It must
> leave the working tree byte-identical to how it found it, and its verdict is a
> statement about the tree *as it exists when the gate exits*.

Anything that needs to *change* the tree (`codemap.py`, `bindings_check.py`
without `--check`, `cargo fmt` without `--check`) is a **generator**, not a gate.
Generators are run deliberately by a person; gates are run to be believed.

## 2. Why one guardrail is not enough

Three independent things went wrong, and each needs its own net, because each
would have caught this on its own and none of them existed:

| # | What was missing | What it would have caught |
|---|---|---|
| G1 | Nothing stopped a gate from *writing* | The `git checkout --` at authoring time |
| G2 | Nothing checked the tree *after* the gates ran | The mutation at run time, whatever caused it |
| G3 | Nothing re-checked lock/manifest consistency at exit | This exact symptom, cheaply and by name |

Defence in depth is warranted here specifically because the failure mode is
*silence*: it produced no error, no warning and a green verdict. A single
guardrail that itself has a bug reproduces the original problem exactly.

## 3. G0 — remove the mutation at its source

Before adding nets, delete the thing that fell. The `generate-lockfile` +
restore dance is unnecessary:

- `.github/workflows/ci.yml:189` runs bare `cargo deny check` — no
  `generate-lockfile`, no restore. **CI has always worked this way.**
- Verified locally: `cargo deny check` exits 0 against the committed lock and
  leaves `git status` clean.

So `ci-local.sh`'s supply-chain step becomes exactly what CI runs. This is also
the right outcome on its own terms: `ci-local.sh`'s entire purpose is to be "the
exact CI gate sequence, locally", and this step had silently diverged from it.

## 4. G1 — a fitness function: gates may not mutate the tree

A new check in `core/tools/fitness/check.py`, so it is enforced by the same gate
that enforces every other architectural rule, in CI, on every clone:

```
check_tools_do_not_mutate_the_tree()
```

It scans the shell and Python under `core/tools/` and `apps/android/tools/` for
commands that write to the working tree or the index:

`git checkout`, `git restore`, `git reset`, `git clean`, `git stash`,
`git rm`, `git mv`, `git add`, `git commit`, `git apply`.

**Matching rules, chosen so the check is neither noisy nor bypassable:**

- Comments are stripped before matching, so the *explanation* of a banned
  pattern is allowed (this design and the fix's own comment must remain legal).
- Matching is on the command token (`git` followed by the subcommand), not on
  the bare word, so prose mentioning "reset" is not a hit.
- There is **no allow-list and no escape comment.** A tool that genuinely needs
  to write to the tree is a generator and belongs outside these directories, or
  it changes this rule deliberately with the reasoning recorded. An
  opt-out marker would be the first thing a future author reached for, and the
  rule would die quietly.

Read-only git (`git ls-files`, `git rev-parse`, `git status`, `git diff`) stays
allowed — G2 below is built from exactly those.

## 5. G2 — a runtime postcondition: the tree must survive the gate

`ci-local.sh` records the tracked-file state before its first step and compares
after its last:

```sh
tree_fingerprint() { git status --porcelain --untracked-files=no; }
```

`--untracked-files=no` is deliberate: gates legitimately create *untracked*
build output (`target/`, `build/`, coverage data). What they may never do is
change a **tracked** file. Comparing porcelain status rather than file mtimes
means a write that restores identical bytes is correctly treated as harmless.

On a difference the script prints the offending paths, marks the run failed, and
exits non-zero **regardless of how the individual steps fared**. Concretely,
this is the assertion that "ALL GATES PASSED" can never again be printed over a
tree the gates modified.

This is the general net: it does not know what `Cargo.lock` is, and it catches
the next occurrence in whatever file it happens in.

## 6. G3 — a final, explicit lock-consistency step

The last step of `ci-local.sh` becomes:

```sh
step "lockfile consistency (Cargo.lock vs. the manifests, at exit)"
run cargo metadata --locked --format-version 1 >/dev/null
```

`cargo metadata --locked` fails if the lock would need updating, and is
seconds-cheap because it resolves without building. Placed **last** so it
describes the tree that is about to be committed, complementing the existing
`--locked` on the tests step (which describes the tree at that moment). The two
are not redundant: this whole incident lived in the gap between them.

## 7. Documentation — the rule, where a future author will meet it

`CLAUDE.md` §6 (Commands) gains a short "Gates are read-only" note stating the
rule and the generator/gate distinction, so it is a stated norm and not merely
an enforced one. A rule only present in a linter reads as an obstacle; a rule
with its reasoning written down survives contact with someone in a hurry.

## 8. Alternatives rejected

| Alternative | Why not |
|---|---|
| Keep only the `58de1be` fix | Fixes one file. The licence for a gate to write to the tree — the actual defect — survives, and the next instance is equally silent. |
| Only G2 (runtime check) | Catches it at run time, but only for whoever runs the full script; a fitness rule catches it in review and in CI at authoring time. |
| Only G1 (static check) | A grep cannot see a mutation from a subprocess, a Python tool, or a cargo plugin. G2 observes the actual outcome regardless of cause. |
| Make gates run in a temp worktree | Correct in principle, heavy in practice: it changes every path, breaks the Gradle/NDK caches this repo depends on, and slows the loop that people are meant to run constantly. |
| `chmod -w` the tree during the run | Blunt; breaks legitimate untracked build output and cargo's own caching. |
| An `# allow-mutation` escape comment on G1 | The escape hatch becomes the norm. §4. |

## 9. Test plan

| Level | What | Where |
|---|---|---|
| TDD | G1 flags each banned command; ignores it inside a comment; ignores read-only git; passes on the real tree | `core/tools/tests/test_fitness_gates.py` |
| Behavioural | With a deliberate `git checkout -- Cargo.lock` reintroduced into `ci-local.sh`, G1 fails **and** G2 fails; both green once removed | manual, recorded in the audit log |
| Gate | `bash core/tools/ci-local.sh` — all stages, plus the two new ones | — |

The behavioural test is the one that matters: a guardrail that has never been
seen to fire is not known to work. Both nets are proven against a *reintroduced*
copy of the original bug, not against a hypothetical one.

## 10. Out of scope

- Auditing every other script in the repo for tree writes (G1 does this
  mechanically and continuously).
- Changing `.github/workflows/ci.yml` — it never had the defect.
- Making `codemap.py` / `bindings_check.py` read-only: they are generators by
  design, and their `--check` modes are already the gate form.

---

## Audit log

### Pass 1 — 🚧 Incomplete

Gaps in the draft:

1. G1's scope was "banned git commands" without saying how comments are handled.
   The fix commit `58de1be` and this document both *describe* `git checkout --
   Cargo.lock`; a naive grep would fail on its own explanation. Added the
   comment-stripping rule and the command-token requirement.
2. G2 said "compare `git status`" without specifying untracked files. Gates
   legitimately produce untracked build output, so an unqualified comparison
   would fail on every run. Added `--untracked-files=no` and the reasoning.
3. No alternative was recorded for the obvious "just run the gate in a temp
   worktree" suggestion. Added, with the concrete reason it is rejected here.
4. The test plan verified the guardrails only against synthetic input. Added the
   behavioural test that reintroduces the real bug and requires both nets to
   fire — the only evidence that they work.

### Pass 2 — ✅ Complete and verified

- Every claim about existing behaviour was read, not recalled: `ci.yml:189` runs
  bare `cargo deny check`; `cargo deny check` locally exits **0** and leaves
  `git status --short Cargo.lock` **empty**; a repo-wide grep for `git ` under
  `core/tools/` and `apps/android/tools/` returns exactly one hit — the comment
  added by `58de1be` — so G0 removes the only tree-mutating command that exists
  today and G1 starts from a clean tree.
- The three nets are independent, and §2 states what each catches alone. G0
  removes the cause; G1/G2/G3 are ordered authoring-time → run-time → exit-time.
- No placeholders; every new command is written out in full.
- The rule is stated once (§1) and referenced by the enforcers, rather than
  restated differently in each.

Deferred to the build gate, not claimed here: that the fitness check's regexes
behave as described, and that both nets fire against the reintroduced bug.

<!-- injected by a gate -->
