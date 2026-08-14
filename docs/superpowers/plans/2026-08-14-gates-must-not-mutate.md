# Plan — a gate may not modify the tree it is judging

Design: `docs/superpowers/specs/2026-08-14-gates-must-not-mutate-design.md`
Branch: `gate-guardrails` (cut from `master` @ `554fada`)

Four increments. G0 first (remove the cause), then the three nets outermost-in:
authoring-time (G1), run-time (G2), exit-time (G3).

---

## Increment 1 — G0: make the supply-chain step read-only

**Files:** `core/tools/ci-local.sh`

**Steps**
1. Replace the whole `generate-lockfile` + backup/restore block (added in
   `58de1be`) with the bare `run cargo deny check` that `.github/workflows/ci.yml:189`
   already uses.
2. Verify: `cargo deny check` exits 0 and `git status --short core/Cargo.lock`
   is empty. (Both already confirmed during design; re-confirm after the edit.)

**DoD:** the step matches CI exactly; no `git checkout`/`cp` remains in it.

**Rollback:** restore the block from `58de1be`.

---

## Increment 2 — G1: fitness function, tools may not mutate the tree

**Files**
- Create: `core/tools/tests/test_fitness_gates.py`
- Modify: `core/tools/fitness/check.py`

**Steps**
1. **Write the failing tests first.** `test_fitness_gates.py` covers:
   - each banned command is flagged: `git checkout`, `git restore`, `git reset`,
     `git clean`, `git stash`, `git rm`, `git mv`, `git add`, `git commit`,
     `git apply`
   - a banned command **inside a comment** is not flagged (`# git checkout -- x`,
     and a shell line with a trailing `# ...` comment)
   - read-only git is not flagged: `git ls-files`, `git rev-parse`,
     `git status`, `git diff`
   - prose containing a bare subcommand word (`reset`, `clean`) is not flagged
   - the **real repository** passes the check
2. Run `python3 -m unittest discover -s core/tools/tests` → **expect FAIL**
   (the function does not exist).
3. Implement `check_tools_do_not_mutate_the_tree(v)` in `check.py`, register it
   in `main()`, and extend the success line's rule summary.
4. Run again → green.

**DoD:** tooling unit tests green; `python3 core/tools/fitness/check.py` exits 0.

**Rollback:** delete the test file, revert `check.py`.

---

## Increment 3 — G2: runtime postcondition in `ci-local.sh`

**Files:** `core/tools/ci-local.sh`

**Steps**
1. Near the top, before the first `step`, capture:
   ```sh
   tree_before="$(git status --porcelain --untracked-files=no)"
   ```
2. After the last step, before the verdict, compare against `tree_after` and on
   difference: print the changed paths, set `fail=1`, and print an explicit
   explanation naming the rule.
3. The verdict block must report this as a failure even when every step passed.

**DoD:** a normal run is unaffected and still prints ALL GATES PASSED; the
behavioural test in increment 4 proves the failure path.

**Rollback:** remove the two blocks.

---

## Increment 4 — G3: exit-time lock consistency, then prove both nets fire

**Files:** `core/tools/ci-local.sh`

**Steps**
1. Add as the final step:
   ```sh
   step "lockfile consistency (Cargo.lock vs. the manifests, at exit)"
   run cargo metadata --locked --format-version 1 >/dev/null
   ```
2. **Behavioural proof — the point of the whole plan.** Temporarily reintroduce
   the original bug into `ci-local.sh`:
   ```sh
   cargo generate-lockfile >/dev/null 2>&1
   git checkout -- Cargo.lock 2>/dev/null || true
   ```
   Then, with an uncommitted lock change present, confirm:
   - `python3 core/tools/fitness/check.py` **fails**, naming the file and line
     (G1 catches it at authoring time)
   - a full `ci-local.sh` run **fails** rather than printing ALL GATES PASSED
     (G2 catches it at run time)
   Record both outputs, then revert the reintroduction.
3. Final: `bash core/tools/ci-local.sh` → ALL GATES PASSED, and
   `git status --porcelain --untracked-files=no` unchanged afterwards.

**DoD:** both nets observed firing against the real bug, and green once removed.

**Rollback:** remove the step.

---

## Increment 5 — the rule, written down

**Files:** `CLAUDE.md`

Add a short "Gates are read-only" note to §6 stating the rule and the
gate/generator distinction, naming the enforcers. Regenerate `CODEMAP.md` if any
indexed surface changed (it should not — no crate or Kotlin change here).

**DoD:** `bash core/tools/ci-local.sh` green; CODEMAP fresh.

---

---

## Increment 6 — the workflow file itself must be valid (same failure family)

Reported mid-plan: GitHub rejects `.github/workflows/ci.yml` with
`(Line: 216, Col: 9): Unrecognized function: 'hashFiles'`. An invalid workflow
file does not fail loudly — **it means no CI runs at all**, so every push has
been unverified remotely. That is the same failure this plan exists to address:
a gate that is silently absent while everything looks fine.

Two defects in one line, `ci.yml:216`:

```yaml
if: ${{ hashFiles('apps/android/gradlew') != '' }}
```

1. `hashFiles()` is not available in a **job-level** `if:` — hence the invalid
   workflow.
2. Even where available, it evaluates *before* `actions/checkout`, so the
   workspace is empty, it returns `''`, and the entire Android job would never
   run. The guard would have silently disabled the Android tests.

`apps/android/gradlew` is tracked in git, so it is always present and the guard
is meaningless regardless. **Delete the `if:`.**

**Files**
- Modify: `.github/workflows/ci.yml`
- Create: `core/tools/workflow_check.py`, `core/tools/tests/test_workflow_check.py`
- Modify: `core/tools/ci-local.sh` (new step)

**Steps**
1. **Write the failing tests first** for `workflow_check.py`:
   - a workflow with `hashFiles(` in a job-level `if:` is rejected, naming file
     and job
   - the same expression in a *step-level* `if:` is allowed (it is valid there)
   - malformed YAML is rejected with the parse error
   - a legitimate job-level `if:` (e.g. `github.event_name == 'push'`) is allowed
   - the **real** `.github/workflows/` passes
2. Run `python3 -m unittest discover -s core/tools/tests` → expect FAIL.
3. Implement `workflow_check.py` (PyYAML is available; confirmed). If
   `actionlint` is on PATH, run it too and surface its output; it is not
   installed here, so it must be optional and must not silently substitute for
   the checks above.
4. Delete the `if:` at `ci.yml:216`.
5. Add to `ci-local.sh`: `step "GitHub workflow validity"` → `run python3 tools/workflow_check.py`.
6. Green.

**DoD:** tooling tests green; `python3 core/tools/workflow_check.py` exits 0
against the real workflows; the deleted `if:` is gone.

**Rollback:** revert `ci.yml`, delete the tool and its tests, remove the step.

---

## Final gate

1. `bash core/tools/ci-local.sh` → ALL GATES PASSED.
2. `git status --porcelain --untracked-files=no` is **empty of gate-caused
   changes** after that run — checked explicitly, since it is the thing being
   fixed.
3. `cargo check --workspace --locked` exits 0.

No device work: nothing here ships in the APK. Nothing is committed until asked.

---

## Audit log

### Pass 1 — 🚧 Incomplete

1. The plan had no increment for the documentation the design's §7 requires.
   Added increment 5 — otherwise the design would have been only partly built,
   with the gap invisible.
2. Increment 4's behavioural proof said "confirm it fails" without saying which
   net was expected to catch which thing. Split into the G1 assertion (fitness,
   authoring-time) and the G2 assertion (full run, run-time), each with the
   evidence to record — otherwise one net firing could mask the other being dead.
3. The final gate did not verify the *actual property being fixed*. Added step 2:
   check the tree is unchanged **after** the gate run, which is precisely the
   check whose absence caused this.

### Pass 2 — ✅ Complete and verified

- Every design element maps to an increment: §3→1, §4→2, §5→3, §6→4, §7→5, and
  §9's behavioural test is increment 4 step 2.
- Each increment is independently verifiable and revertible, and each red step is
  a real failure: increment 2's tests cannot pass before the function exists;
  increment 4's proof is run against a deliberately reintroduced copy of the bug
  rather than a synthetic fixture.
- Ordering is forced and stated: G0 must precede G1, or the fitness check fails
  on the very line G0 deletes.
- No placeholders; every command is written out.

Deferred to the build gate: the regex behaviour and both nets firing.

### Pass 3 — build — 🚧 Incomplete

The behavioural proof in increment 4 found **two defects, one of them in the
guardrail itself**. Neither was visible by reading the code.

1. **G3 swallowed its own verdict.** Written as
   `run cargo metadata --locked --format-version 1 >/dev/null`, the redirect
   applies to the whole `run` invocation, not to cargo — so `run()`'s own
   `OK`/`FAIL` echo went to `/dev/null` and the step printed **nothing at all**.
   A gate whose result is invisible is precisely the defect this entire change
   exists to prevent, and it very nearly shipped inside the fix for it. Wrapped
   in a `lock_consistent()` function, matching the existing `gradle_test()`
   pattern. Now prints `OK`.
2. **The first G2 proof was invalid** — my test, not the net. It appended to the
   design document, which is *untracked* on this branch, and
   `--untracked-files=no` correctly ignored it. The run printed
   `ALL GATES PASSED`, which I initially read as G2 failing to fire. Retargeted
   at `README.md` (confirmed tracked with `git ls-files --error-unmatch`).

Worth recording: had I accepted the first proof at face value, I would have
shipped a guardrail I had "tested" and which had never actually fired.

### Pass 4 — build — ✅ Complete and verified

**Red before green**, observed:

| Increment | Red | Green |
|---|---|---|
| 2 (G1) | 20 errors, `module 'check' has no attribute 'mutating_git_commands'` | 69 tests OK |
| 6 (workflow) | `ERROR: test_workflow_check (unittest.loader._FailedTest)` | 77 tests OK |

**Both nets proven against the real defect, separately, and each shown to catch
what the other cannot:**

*G1 — authoring time.* The original bug reintroduced verbatim into
`ci-local.sh`:
```
fitness: 1 violation(s):
  [gates-are-read-only] core/tools/ci-local.sh:171: `git checkout` writes to the
  working tree — a gate must leave the tree byte-identical (CLAUDE.md §6)
```
exit 1. Removed → exit 0.

*G2 — run time.* Proven with a **non-git** write to a tracked file, deliberately
chosen because G1 is blind to it (confirmed: fitness exited 0 with the injection
in place). A full run then produced:
```
==> lockfile consistency (Cargo.lock vs. the manifests, at exit)
   OK
==> the gates did not modify the tree (postcondition)
   FAIL
   before -> after:
     2a3
     >  M README.md
ci-local: FAILURES ABOVE
EXIT: 1
```
Every individual step passed and the run still failed — which is the property
being bought: `ALL GATES PASSED` can no longer be printed over a modified tree.

*Workflow validity.* `python3 tools/workflow_check.py` → `2 workflow file(s)
valid (actionlint not installed)`, exit 0, after deleting the job-level
`hashFiles()` guard from `ci.yml:216`.

Scaffolding removed afterwards and verified: no `TEMPORARY` step remains,
`git status --short README.md` empty.
