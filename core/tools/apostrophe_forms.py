#!/usr/bin/env python3
"""Give the bundled lexicons the apostrophe forms their consumers already expect.

**Why this exists.** The core's accent/apostrophe variant guarantee
(`featherkey-core/src/rank.rs::accent_variants` -> `guarantee_fold_variant`)
reserves a suggestion slot for a word in the typed token's fold group, and its
own documentation gives `ive -> I've` and `hell -> he'll` as examples.
`Dictionary::fold_prefix` documents `fold_prefix("dont") -> "don't"`. All of it
reads the **bundled lexicons and nothing else** — and every apostrophe form had
been filtered out of all seven of them, so half of a documented, tested contract
was unreachable (BR-80).

The Kotlin shell papered over this on Android by adding OS-spell-checker
variants as a post-step, but that is suppressed in sensitive fields (BR-26),
absent on iOS, and supplied by a device dictionary already known to be
unreliable. The bundled path is the one that should be authoritative.

**Where the words come from.** Not from `freq/`. That file is a frequency
ranking over a web corpus and contains whatever the corpus did, misspellings
included; loading it into the dictionary would put `gët` (a misspelling of
`gëtt`) one edit from a real word and directly weaken BR-12. See
`order_lexicons.py`'s docstring for the full rule. Instead:

* **Luxembourgish — derived.** `freq/lb.txt` supplies *candidates*; the lb
  lexicon supplies *approval*. `d'X` is admitted only if `X` is already a word
  in the lb lexicon, which is Hunspell-vouched. That is what separates
  `d'éischt` (admitted) from `d'eischt` (a misspelling), `d'bgl` (an acronym)
  and `d'angelina` (a name).
* **English — enumerated.** English contractions are suppletive: `won't` <-
  *will not*, `can't` <- *cannot*. Only 30 of the 46 satisfy any stem rule, and
  those by coincidence (`don`, `won`, `can` happen to be words while `isn`,
  `aren`, `wasn` are not). A rule whose successes are accidents is not a rule,
  so English ships as a reviewed constant — defensible because the set is
  closed, small, and listed here in full.

The two mechanisms are kept as separate names on purpose: merging them behind
one `admit()` would hide that English is enumerated, which is the fact a reader
most needs.

    python3 core/tools/apostrophe_forms.py            # regenerate
    python3 core/tools/apostrophe_forms.py --check    # gate: exit 1 + report

`--check` asserts the *invariant*, not equality: every apostrophe word in the lb
lexicon has a stem the lexicon vouches for. It cannot assert the full set, because
the Hunspell-derived remainder is not reproducible from anything in this repo.

Run `order_lexicons.py` afterwards: this tool appends, that one restores
frequency order. Stdlib only, no network — like every other tool here.
"""

import argparse
import os
import sys

_HERE = os.path.dirname(os.path.abspath(__file__))

#: The Android asset root, resolved from this file rather than the working
#: directory — `ci.yml` runs the gate with `working-directory: core`.
DEFAULT_ASSETS = os.path.normpath(
    os.path.join(_HERE, os.pardir, os.pardir,
                 "apps", "android", "ime-service", "src", "main", "assets")
)

#: Both apostrophes that occur in the assets: ASCII and typographic.
APOSTROPHES = ("'", "’")

#: Real elision prefixes. `d'` (the) dominates; `z'`/`l'`/`s'`/`n'`/`t'`/`o'`
#: are the remaining attested ones. Anything else ("rock'n") is not an elision.
ELISION_PREFIXES = frozenset({"d", "z", "l", "s", "n", "t", "o"})

#: How far down `freq/<tag>.txt` a candidate may sit. Matches the lexicons'
#: existing size so the set change stays proportionate (design §4.2).
DEFAULT_LIMIT = 12000

#: The reviewed English contractions, in frequency order. Closed set; mirrored
#: literally by `EXPECTED_EN_CONTRACTIONS` in `real_lexicons.rs`, which is a
#: deliberate duplication — a test that imports the value it checks asserts
#: nothing.
ENGLISH_CONTRACTIONS = (
    "we're", "it's", "we'll", "I'm", "I've", "don't", "can't", "won't", "isn't",
    "aren't", "wasn't", "weren't", "doesn't", "didn't", "hasn't", "haven't",
    "hadn't", "wouldn't", "couldn't", "shouldn't", "mustn't", "you're",
    "they're", "you've", "we've", "they've", "that's", "what's", "he's",
    "she's", "there's", "here's", "who's", "where's", "how's", "you'll",
    "they'll", "you'd", "he'd", "they'd", "he'll", "I'll", "I'd", "let's",
    "she'll", "she'd",
)

#: Apostrophe forms that predate this rule: they came from the Hunspell source,
#: which vouches for them directly, but their stems (`or`, `union` — both
#: French) are not in the lb lexicon. Exempt by name, never by loophole.
GRANDFATHERED = ("d'or", "d'union")


def has_apostrophe(word):
    """`True` if `word` contains either apostrophe character."""
    return any(a in word for a in APOSTROPHES)


def read_words(path):
    """The non-empty, stripped lines of `path`, in file order."""
    with open(path, encoding="utf-8") as fh:
        return [line.strip() for line in fh if line.strip()]


def split_elision(word):
    """`(prefix, stem)` around the first apostrophe, or `None` if malformed."""
    for apostrophe in APOSTROPHES:
        if apostrophe in word:
            prefix, _, stem = word.partition(apostrophe)
            return prefix, stem
    return None


def candidates(freq_words):
    """The apostrophe-bearing words of `freq_words`, in file (frequency) order."""
    return [w for w in freq_words if has_apostrophe(w)]


def admit(words, lexicon):
    """`words` whose stem the `lexicon` already vouches for, in input order.

    The derived rule (Luxembourgish). A word is admitted only when its prefix is
    a real elision prefix and the stem after the apostrophe is itself a lexicon
    word. Words already in `lexicon` are skipped — this returns *additions*.
    """
    out = []
    for word in words:
        if word in lexicon:
            continue
        parts = split_elision(word)
        if parts is None:
            continue
        prefix, stem = parts
        if prefix.lower() not in ELISION_PREFIXES or not stem:
            continue
        if stem in lexicon:
            out.append(word)
    return out


def additions(tag, freq, lexicon, limit=DEFAULT_LIMIT):
    """The words to add to `tag`'s lexicon: enumerated for `en`, derived otherwise."""
    if tag == "en":
        return [w for w in ENGLISH_CONTRACTIONS if w not in lexicon]
    return admit(candidates(freq[:limit]), lexicon)


def violations_in(lexicon, stems, exempt=GRANDFATHERED):
    """Apostrophe words in `lexicon` with no stem in `stems`, sorted.

    The `--check` invariant. `exempt` is passed in rather than read from the
    module constant by callers that need a different policy, so the exemption is
    always visible at the call site.
    """
    bad = []
    for word in lexicon:
        if not has_apostrophe(word) or word in exempt:
            continue
        parts = split_elision(word)
        if parts is None or not parts[1] or parts[1] not in stems:
            bad.append(word)
    return sorted(bad)


def lexicon_path(assets, tag):
    return os.path.join(assets, "lexicons", f"{tag}.txt")


def bundled_tags(assets):
    """Every language tag with a bundled lexicon, in a stable order."""
    directory = os.path.join(assets, "lexicons")
    if not os.path.isdir(directory):
        return []
    return sorted(
        name[: -len(".txt")] for name in os.listdir(directory) if name.endswith(".txt")
    )


def freq_words(assets, tag):
    """`freq/<tag>.txt`'s words, or `[]` when it does not ship."""
    path = os.path.join(assets, "freq", f"{tag}.txt")
    return read_words(path) if os.path.isfile(path) else []


def pending(assets, tag):
    """The additions `tag` still needs, given what it already ships."""
    words = read_words(lexicon_path(assets, tag))
    return additions(tag, freq_words(assets, tag), set(words))


def check(assets):
    """`[(tag, [offending words])]` for every lexicon breaching the invariant."""
    failures = []
    for tag in bundled_tags(assets):
        words = set(read_words(lexicon_path(assets, tag)))
        if tag == "en":
            continue  # enumerated, not derived — pinned by real_lexicons.rs
        bad = violations_in(words, words)
        if bad:
            failures.append((tag, bad))
    return failures


def regenerate(assets):
    """Append the missing apostrophe forms to each lexicon. Returns `[(tag, n)]`."""
    changed = []
    for tag in bundled_tags(assets):
        extra = pending(assets, tag)
        if not extra:
            continue
        path = lexicon_path(assets, tag)
        with open(path, "a", encoding="utf-8", newline="\n") as fh:
            fh.write("".join(word + "\n" for word in extra))
        changed.append((tag, len(extra)))
    return changed


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--check", action="store_true",
        help="exit 1 if a lexicon holds an apostrophe word with no vouched stem",
    )
    parser.add_argument(
        "--assets", default=DEFAULT_ASSETS,
        help="Android asset root (defaults to the one in this repository)",
    )
    args = parser.parse_args(argv)

    if args.check:
        failures = check(args.assets)
        if failures:
            print("apostrophe_forms: unauthorised apostrophe words:")
            for tag, bad in failures:
                shown = ", ".join(bad[:8]) + (" …" if len(bad) > 8 else "")
                print(f"  lexicons/{tag}.txt — {len(bad)}: {shown}")
            print("  a stem must be a word in the same lexicon; freq/ is not a source")
            return 1
        print("apostrophe_forms: every bundled apostrophe word has a vouched stem")
        return 0

    changed = regenerate(args.assets)
    if changed:
        print("apostrophe_forms: added " + ", ".join(f"{n} to {t}" for t, n in changed))
        print("  now run: python3 core/tools/order_lexicons.py")
    else:
        print("apostrophe_forms: nothing to add")
    return 0


if __name__ == "__main__":
    sys.exit(main())
