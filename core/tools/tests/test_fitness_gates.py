"""A verification gate may not write to the tree it is judging.

`ci-local.sh`'s supply-chain step once ran `cargo generate-lockfile` and then
`git checkout -- Cargo.lock`. That restored the COMMITTED lock rather than the
working tree's, silently discarding the lock update of any task that added a
crate — and it ran last, after the `--locked` test step had already passed on
the good lock. The script printed ALL GATES PASSED, exit 0, over a tree that
would fail `cargo test --locked` on the first CI run.

These tests pin the authoring-time net: no tool under tools/ may invoke a git
command that writes to the working tree or the index.
"""
import unittest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "fitness"))
import check  # noqa: E402


class BannedCommandsAreFlagged(unittest.TestCase):
    """Every git subcommand that can write to the tree or the index."""

    BANNED = [
        "git checkout -- Cargo.lock",
        "git restore Cargo.lock",
        "git reset --hard",
        "git clean -fdx",
        "git stash",
        "git rm -f something",
        "git mv a b",
        "git add -A",
        "git commit -m x",
        "git apply patch.diff",
    ]

    def test_each_banned_command_is_flagged(self):
        for cmd in self.BANNED:
            with self.subTest(cmd=cmd):
                self.assertTrue(
                    check.mutating_git_commands(cmd),
                    f"{cmd!r} should be flagged as tree-mutating",
                )

    def test_flag_reports_the_line_number(self):
        src = "echo one\necho two\ngit checkout -- Cargo.lock\n"
        self.assertEqual([n for n, _ in check.mutating_git_commands(src)], [3])

    def test_indented_and_chained_forms_are_flagged(self):
        # The original defect was indented inside an `if`, with a `|| true`.
        src = '    git checkout -- Cargo.lock 2>/dev/null || true\n'
        self.assertTrue(check.mutating_git_commands(src))

    def test_a_command_after_a_shell_separator_is_flagged(self):
        # `git status && git add -A` must not hide behind the read-only first half.
        self.assertTrue(check.mutating_git_commands("git status && git add -A"))


class LegitimateUsageIsNotFlagged(unittest.TestCase):
    def test_read_only_git_is_allowed(self):
        # The runtime postcondition in ci-local.sh is built from these.
        for cmd in (
            "git status --porcelain --untracked-files=no",
            "git ls-files --error-unmatch Cargo.lock",
            "git rev-parse HEAD",
            "git diff --stat",
            "git log --oneline -1",
        ):
            with self.subTest(cmd=cmd):
                self.assertEqual(check.mutating_git_commands(cmd), [])

    def test_a_banned_command_inside_a_shell_comment_is_allowed(self):
        # This rule must be explainable in prose, or the fix's own comment —
        # and the design doc quoting it — could not exist.
        src = "# git checkout -- Cargo.lock  <- never do this\n"
        self.assertEqual(check.mutating_git_commands(src), [])

    def test_a_trailing_comment_does_not_hide_a_real_command(self):
        src = "git add -A  # stage everything\n"
        self.assertTrue(check.mutating_git_commands(src))

    def test_a_banned_command_inside_a_python_comment_is_allowed(self):
        self.assertEqual(check.mutating_git_commands("    # git reset --hard\n"), [])

    def test_prose_mentioning_a_subcommand_is_not_flagged(self):
        # Matching is on `git <subcommand>`, not on the bare word.
        for line in (
            "echo 'reset the counter'",
            "echo 'clean build output'",
            "# the tree must be clean afterwards",
            "digit checkout",
        ):
            with self.subTest(line=line):
                self.assertEqual(check.mutating_git_commands(line), [])

    def test_git_in_a_url_or_path_is_not_flagged(self):
        self.assertEqual(
            check.mutating_git_commands("curl https://example.com/git/checkout"), []
        )


class TheRealRepositoryPasses(unittest.TestCase):
    def test_no_tool_in_the_repo_mutates_the_tree(self):
        v = check.Violations()
        check.check_tools_do_not_mutate_the_tree(v)
        self.assertTrue(v.ok(), f"tools mutate the working tree: {v.items}")

    def test_the_tool_directories_actually_exist(self):
        # A check that silently scans nothing is the failure mode this whole
        # change is about.
        self.assertTrue(
            any(d.exists() for d in check.TOOL_DIRS),
            f"none of {check.TOOL_DIRS} exist — the check would scan nothing",
        )

    def test_the_scan_actually_finds_files(self):
        self.assertGreater(len(list(check.tool_scripts())), 0)


if __name__ == "__main__":
    unittest.main()
