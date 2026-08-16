"""The letter a key shows must be the letter it commits — one rule, one place.

The board once drew `label.uppercase()` unconditionally while the commit path
upper-cased only when shifted. Both were "correct" in isolation; together they
meant every key read `A` and typed `a`, so the user could not see which case the
next keystroke would land in (BR-76).

The fix put the decision in `ShiftMode.keyCap`. These tests pin the gate that
keeps it there: any other Kotlin source that derives a key's case from the shift
state fails the build.
"""
import tempfile
import unittest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "fitness"))
import check  # noqa: E402


class ReimplementationsAreFlagged(unittest.TestCase):
    """The shapes someone actually writes when they need a capital in a hurry."""

    def test_the_original_defect_is_flagged(self):
        # KeyPainter's and TouchHandler's pre-BR-76 lines, verbatim.
        for line in (
            "val ch = if (kb?.shifted == true) decoded.uppercase() else decoded",
            "val out = if (kb?.shifted == true) ch.uppercase() else ch",
            "val text = if (shifted) variants[i].uppercase() else variants[i]",
        ):
            with self.subTest(line=line):
                self.assertEqual(len(check.key_cap_reimplementations(line)), 1)

    def test_the_enum_spelling_is_flagged_too(self):
        src = "val g = if (shiftMode != ShiftMode.OFF) label.uppercase() else label"
        self.assertEqual(len(check.key_cap_reimplementations(src)), 1)

    def test_the_flag_reports_the_line_number(self):
        src = "\n".join([
            "package com.featherkey.keyboard",
            "",
            "fun draw(shifted: Boolean, l: String) = if (shifted) l.uppercase() else l",
        ])
        found = check.key_cap_reimplementations(src)
        self.assertEqual([n for n, _ in found], [3])

    def test_whitespace_before_the_paren_does_not_hide_it(self):
        src = "if (shifted) label.uppercase () else label"
        self.assertEqual(len(check.key_cap_reimplementations(src)), 1)


class LegitimateUsageIsNotFlagged(unittest.TestCase):
    """Casing that answers to a *different* requirement must stay allowed."""

    def test_caps_lock_only_word_casing_is_a_different_rule(self):
        # The suggestion strip and the swipe commit upper-case whole WORDS, and
        # only under caps lock — a one-shot shift capitalises the first letter,
        # not the word. Different knowledge; merging it with keyCap would couple
        # two requirements together.
        for line in (
            "if (keyboard?.capsLocked == true) ranked.map { it.uppercase() } else ranked",
            "kb?.capsLocked == true -> best.uppercase()",
        ):
            with self.subTest(line=line):
                self.assertEqual(check.key_cap_reimplementations(line), [])

    def test_shift_state_without_upper_casing_is_fine(self):
        src = 'kb?.shifted == true -> runCatching { bridge?.matchCase("A", best) }'
        self.assertEqual(check.key_cap_reimplementations(src), [])

    def test_upper_casing_without_shift_state_is_fine(self):
        src = 'tags.take(3).joinToString(" ") { it.uppercase() }'
        self.assertEqual(check.key_cap_reimplementations(src), [])

    def test_prose_in_a_comment_does_not_trip_the_gate(self):
        # This file's own explanatory comments name both halves of the defect.
        src = "// drew label.uppercase() unconditionally while shifted said otherwise"
        self.assertEqual(check.key_cap_reimplementations(src), [])

    def test_a_trailing_comment_does_not_hide_a_real_violation(self):
        src = "val c = if (shifted) l.uppercase() else l // draw the key"
        self.assertEqual(len(check.key_cap_reimplementations(src)), 1)


class TheCheckItselfFires(unittest.TestCase):
    """`key_cap_reimplementations` finding a line proves nothing on its own —
    the gate is only real if `check_one_key_cap_rule` turns that into a
    violation, and skips the one file allowed to hold the rule."""

    def setUp(self):
        # Inside the repo root, because the check reports paths relative to it
        # (`relative_to` raises on anything outside). Untracked and removed on
        # teardown, so the read-only-gates postcondition is unaffected.
        self.tmp = tempfile.TemporaryDirectory(dir=check.REPO.parent)
        self.addCleanup(self.tmp.cleanup)
        self.dir = Path(self.tmp.name)
        self.real_sources = check.kotlin_sources

    def scan(self, *files: Path) -> check.Violations:
        check.kotlin_sources = lambda: list(files)
        self.addCleanup(setattr, check, "kotlin_sources", self.real_sources)
        v = check.Violations()
        check.check_one_key_cap_rule(v)
        return v

    def write(self, name: str, body: str) -> Path:
        path = self.dir / name
        path.write_text(body, encoding="utf-8")
        return path

    def test_a_reintroduced_copy_fails_the_gate(self):
        offender = self.write(
            "KeyPainter.kt",
            "val t = if (shifted) variants[i].uppercase() else variants[i]\n",
        )
        v = self.scan(offender)
        self.assertFalse(v.ok())
        self.assertIn("one-key-cap-rule", str(v.items))
        self.assertIn("KeyPainter.kt:1", str(v.items))

    def test_the_rules_own_home_is_exempt(self):
        home = self.write(
            check.KEY_CAP_HOME,
            "fun ShiftMode.keyCap(t: String) = "
            "if (this == ShiftMode.OFF) t else t.uppercase()\n",
        )
        self.assertTrue(self.scan(home).ok())


class TheRealRepositoryPasses(unittest.TestCase):

    def test_no_kotlin_source_reimplements_the_rule(self):
        v = check.Violations()
        check.check_one_key_cap_rule(v)
        self.assertTrue(v.ok(), f"key-cap rule reimplemented: {v.items}")

    def test_the_scan_actually_reads_kotlin_files(self):
        """A gate that silently scans nothing passes for the wrong reason."""
        self.assertGreater(len(check.kotlin_sources()), 20)

    def test_the_home_of_the_rule_exists_and_is_exempt(self):
        homes = [p for p in check.kotlin_sources() if p.name == check.KEY_CAP_HOME]
        self.assertEqual(len(homes), 1, f"expected exactly one {check.KEY_CAP_HOME}")
        self.assertIn("fun ShiftMode.keyCap", homes[0].read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
