"""Unit tests for `apostrophe_forms.py` — the apostrophe-form derivation.

Fixtures are in-memory and tiny on purpose. The real assets are covered by
`crates/featherkey-core/tests/real_lexicons.rs`, which loads what actually
ships; duplicating that here would test the data twice and the rule not at all.
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), os.pardir))

from apostrophe_forms import (  # noqa: E402
    ENGLISH_CONTRACTIONS,
    additions,
    admit,
    candidates,
    violations_in,
)


class TestAdmit(unittest.TestCase):
    """The derived rule: a stem the lexicon already vouches for."""

    def test_admits_a_form_whose_stem_is_in_the_lexicon(self):
        self.assertEqual(admit(["d'éischt"], {"éischt"}), ["d'éischt"])

    def test_rejects_a_form_whose_stem_is_absent(self):
        # `d'eischt` is the corpus misspelling of `d'éischt`. Rejecting it is
        # the whole point: freq/ carries web-crawl noise, the lexicon does not.
        self.assertEqual(admit(["d'eischt"], {"éischt"}), [])

    def test_rejects_a_form_with_no_stem(self):
        self.assertEqual(admit(["d'", "'"], {"éischt"}), [])

    def test_rejects_an_unrecognised_elision_prefix(self):
        # "rock'n" is not an elision; only the real prefixes are admitted.
        self.assertEqual(admit(["rock'n"], {"n"}), [])

    def test_accepts_the_typographic_apostrophe(self):
        self.assertEqual(admit(["d’stad"], {"stad"}), ["d’stad"])

    def test_preserves_candidate_order(self):
        # Order is frequency rank; `order_lexicons.py` relies on it downstream.
        self.assertEqual(admit(["d'a", "d'b"], {"a", "b"}), ["d'a", "d'b"])

    def test_does_not_readmit_a_word_already_present(self):
        self.assertEqual(admit(["d'a"], {"a", "d'a"}), [])


class TestEnglishIsEnumerated(unittest.TestCase):
    """English contractions are suppletive and cannot be derived."""

    def test_the_reviewed_set_is_closed_at_46(self):
        self.assertEqual(len(ENGLISH_CONTRACTIONS), 46)
        self.assertEqual(len(set(ENGLISH_CONTRACTIONS)), 46, "no duplicates")

    def test_every_reviewed_word_carries_an_apostrophe(self):
        for w in ENGLISH_CONTRACTIONS:
            self.assertIn("'", w, w)

    def test_the_stem_rule_would_reject_a_real_contraction(self):
        # `won't` <- "will not": there is no stem to vouch for. This is why
        # English is a constant rather than a derivation.
        self.assertIn("won't", ENGLISH_CONTRACTIONS)
        self.assertEqual(admit(["won't"], {"wo", "won", "will", "not"}), [])

    def test_english_additions_ignore_the_frequency_list(self):
        got = additions("en", freq=["zzz'zzz"], lexicon=set())
        self.assertEqual(got, list(ENGLISH_CONTRACTIONS))

    def test_english_additions_skip_what_already_ships(self):
        got = additions("en", freq=[], lexicon=set(ENGLISH_CONTRACTIONS))
        self.assertEqual(got, [])


class TestCandidates(unittest.TestCase):

    def test_selects_only_apostrophe_words_in_file_order(self):
        self.assertEqual(candidates(["an", "d'stad", "de", "d'land"]), ["d'stad", "d'land"])

    def test_ignores_words_without_an_apostrophe(self):
        self.assertEqual(candidates(["an", "de"]), [])


class TestAdditionsForLuxembourgish(unittest.TestCase):

    def test_bounds_candidates_to_the_head_of_the_frequency_list(self):
        # Only the first `limit` lines of freq/ are eligible, so the set change
        # stays proportionate to the lexicon's existing size.
        freq = ["a", "b", "d'a", "d'b"]
        got = additions("lb", freq=freq, lexicon={"a", "b"}, limit=3)
        self.assertEqual(got, ["d'a"])


class TestViolations(unittest.TestCase):
    """The `--check` gate: an apostrophe word already shipped whose stem is not
    vouched for. Grandfathered forms are passed in, never hardcoded here."""

    def test_finds_an_unauthorised_apostrophe_word(self):
        self.assertEqual(violations_in({"d'zzz", "abc"}, {"abc"}, exempt=()), ["d'zzz"])

    def test_accepts_an_authorised_one(self):
        self.assertEqual(violations_in({"d'abc", "abc"}, {"abc"}, exempt=()), [])

    def test_honours_the_exemption_list(self):
        self.assertEqual(violations_in({"d'or"}, set(), exempt=("d'or",)), [])

    def test_reports_deterministically(self):
        got = violations_in({"d'b", "d'a"}, set(), exempt=())
        self.assertEqual(got, ["d'a", "d'b"])


if __name__ == "__main__":
    unittest.main()
