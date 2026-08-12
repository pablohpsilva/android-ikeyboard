"""The fitness gate must govern Kotlin, not only Rust.

apps/android reached 1290-line files precisely because check.py globbed
core/crates/**/*.rs and nothing else.
"""
import unittest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "fitness"))
import check  # noqa: E402


class KotlinSourceDiscovery(unittest.TestCase):
    def test_kotlin_sources_are_discovered(self):
        files = check.kotlin_sources()
        self.assertTrue(files, "no Kotlin sources found — the glob is wrong")

    def test_generated_bindings_are_excluded(self):
        # featherkey_core.kt is 3671 generated lines; gating it is meaningless.
        offenders = [f for f in check.kotlin_sources() if "generated" in f.parts]
        self.assertEqual(offenders, [])

    def test_build_output_is_excluded(self):
        offenders = [f for f in check.kotlin_sources() if "build" in f.parts]
        self.assertEqual(offenders, [])


if __name__ == "__main__":
    unittest.main()
