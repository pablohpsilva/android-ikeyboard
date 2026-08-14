#!/usr/bin/env python3
"""GitHub workflow validity gate.

An invalid workflow file is the quietest failure in this repository: GitHub
rejects the file and **no CI runs at all**, so every push looks fine locally and
is verified nowhere. There is no red X to notice on the commit — the checks are
simply absent.

That happened here. `.github/workflows/ci.yml` carried, at JOB level:

    if: ${{ hashFiles('apps/android/gradlew') != '' }}

    (Line: 216, Col: 9): Unrecognized function: 'hashFiles'

Wrong twice over. `hashFiles()` is not available in a job-level `if:`, which
invalidates the whole file. And even where it is available it evaluates *before*
`actions/checkout`, so the workspace is empty, it returns `''`, and the guarded
job would never have run — a gate silently disabled by its own guard.

This tool is the local net for that class. It is not a full workflow validator
(that is `actionlint`, run when present); it checks the things whose failure
mode is silence:

  1. the file parses as YAML at all;
  2. it defines at least one job — a workflow that runs nothing is the same
     silent absence;
  3. no job-level `if:` calls a function GitHub does not provide there.

Usage:
    python3 core/tools/workflow_check.py          # the gate: exit 1 on problems
"""

from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path

import yaml

REPO = Path(__file__).resolve().parents[2]
WORKFLOWS = REPO / ".github" / "workflows"

# Functions GitHub does not expose in a job-level `if:`. `hashFiles` is the one
# that bit; `always`/`cancelled`/`success`/`failure` ARE valid there, so they are
# deliberately absent from this list.
JOB_IF_FORBIDDEN = ("hashFiles",)


def workflow_files() -> list[Path]:
    if not WORKFLOWS.exists():
        return []
    return sorted(p for p in WORKFLOWS.iterdir() if p.suffix in (".yml", ".yaml"))


def check_text(name: str, text: str) -> list[str]:
    """Problems in one workflow file, as human-readable strings."""
    try:
        doc = yaml.safe_load(text)
    except yaml.YAMLError as exc:
        return [f"{name}: not valid YAML — {str(exc).splitlines()[0]}"]

    if not isinstance(doc, dict):
        return [f"{name}: top level is not a mapping"]

    jobs = doc.get("jobs")
    if not isinstance(jobs, dict) or not jobs:
        return [f"{name}: defines no jobs — this workflow would run nothing"]

    problems: list[str] = []
    for job_name, job in jobs.items():
        if not isinstance(job, dict):
            continue
        cond = job.get("if")
        if cond is None:
            continue
        for fn in JOB_IF_FORBIDDEN:
            if f"{fn}(" in str(cond):
                problems.append(
                    f"{name}: job '{job_name}' uses {fn}() in a job-level `if:` — "
                    f"GitHub does not provide it there (the whole workflow is "
                    f"rejected as invalid, so NO CI runs), and it would evaluate "
                    f"before actions/checkout in any case. Move it to a step, or "
                    f"delete the guard."
                )
    return problems


def run_actionlint() -> list[str]:
    """actionlint if it is installed — a bonus, never a substitute."""
    if not shutil.which("actionlint") or not WORKFLOWS.exists():
        return []
    proc = subprocess.run(
        ["actionlint"], cwd=REPO, capture_output=True, text=True, check=False
    )
    if proc.returncode == 0:
        return []
    return [line for line in proc.stdout.splitlines() if line.strip()]


def main() -> int:
    files = workflow_files()
    if not files:
        print("workflow_check: no workflow files found", file=sys.stderr)
        return 1

    problems: list[str] = []
    for path in files:
        problems += check_text(path.name, path.read_text(encoding="utf-8"))
    problems += run_actionlint()

    if problems:
        print(f"workflow_check: {len(problems)} problem(s):", file=sys.stderr)
        for p in problems:
            print(f"  {p}", file=sys.stderr)
        return 1

    extra = "" if shutil.which("actionlint") else " (actionlint not installed)"
    print(f"workflow_check: {len(files)} workflow file(s) valid{extra}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
