"""An invalid workflow file means NO CI runs at all — the loudest gate, silent.

`.github/workflows/ci.yml` carried `if: ${{ hashFiles(...) != '' }}` at JOB
level. GitHub rejected the file ("Unrecognized function: 'hashFiles'"), so every
push went unverified. Worse, had it parsed, hashFiles() evaluates before
actions/checkout — the workspace is empty, it returns '', and the Android job
would simply never have run.
"""
import unittest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import workflow_check  # noqa: E402


def problems(text: str) -> list[str]:
    return workflow_check.check_text("ci.yml", text)


class JobLevelHashFiles(unittest.TestCase):
    BAD = """
jobs:
  android:
    runs-on: ubuntu-latest
    if: ${{ hashFiles('apps/android/gradlew') != '' }}
    steps:
      - uses: actions/checkout@v4
"""

    def test_job_level_hashfiles_is_rejected(self):
        self.assertTrue(problems(self.BAD))

    def test_the_message_names_the_job_and_the_file(self):
        msg = " ".join(problems(self.BAD))
        self.assertIn("android", msg)
        self.assertIn("ci.yml", msg)
        self.assertIn("hashFiles", msg)

    def test_step_level_hashfiles_is_allowed(self):
        # Valid there — it is how every actions/cache key is built.
        ok = """
jobs:
  android:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: cache
        if: ${{ hashFiles('**/Cargo.lock') != '' }}
        run: echo hi
"""
        self.assertEqual(problems(ok), [])

    def test_a_legitimate_job_level_if_is_allowed(self):
        ok = """
jobs:
  release:
    runs-on: ubuntu-latest
    if: github.event_name == 'push'
    steps:
      - run: echo hi
"""
        self.assertEqual(problems(ok), [])


class MalformedInput(unittest.TestCase):
    def test_unparseable_yaml_is_reported(self):
        self.assertTrue(problems("jobs:\n  a:\n   - [unclosed\n"))

    def test_a_workflow_with_no_jobs_is_reported(self):
        # A workflow that defines nothing runs nothing — the same silent absence.
        self.assertTrue(problems("name: nothing\non: push\n"))


class TheRealWorkflowsPass(unittest.TestCase):
    def test_every_committed_workflow_is_valid(self):
        found = workflow_check.workflow_files()
        self.assertGreater(len(found), 0, "no workflow files found — scanning nothing")
        problems_found = []
        for p in found:
            problems_found += workflow_check.check_text(p.name, p.read_text("utf-8"))
        self.assertEqual(problems_found, [])

    def test_ci_yml_is_among_them(self):
        names = {p.name for p in workflow_check.workflow_files()}
        self.assertIn("ci.yml", names)


if __name__ == "__main__":
    unittest.main()
