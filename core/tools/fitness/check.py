#!/usr/bin/env python3
"""FeatherKey architectural fitness functions.

These turn the anti-god-file and dependency rules from ARCHITECTURE.md §6 and
SOFTWARE_ENGINEERING.md §5.5 into an executable gate. Prose limits rot; a
failing check does not. Run locally (`python3 tools/fitness/check.py`) and in CI;
exit code is non-zero if any rule is violated.

Rules enforced (ARCH §6):
  1. No source file exceeds MAX_FILE_LINES lines — now Rust *and* Kotlin
     (apps/android reached 1290-line files precisely because this used to glob
     core/crates/**/*.rs and nothing else).
  2. No function exceeds MAX_FN_LINES lines — Rust *and* Kotlin. Kotlin needed
     its own scanner (`kotlin_function_lengths`) because `_strip_noncode` does
     not understand string templates (`"${expr}"`), and because `fun` is also
     the head of `fun interface`, which is a type. One construct remains
     deliberately ungated: an EXPRESSION-bodied Kotlin function (`fun f() = e`)
     — finding where such a body ends needs a parser, and only a block body can
     grow into a god-function. See `kotlin_function_lengths`.
  3. Core Rust crates import no Android/JNI types (host-testable core, §5.5 r2).
  4. The crate dependency graph is acyclic and `kernel` depends on nothing
     (§5.5 r4).
  5. No unsigned integer appears on the `featherkey-core` FFI surface (spec
     §0.1 portable subset) — Kotlin's unsigned inline value classes are
     effectively uncallable from Java and poorly supported by uniffi-dart.

Deliberately dependency-free (stdlib only) so it runs anywhere without install.
"""

from __future__ import annotations

import re
import sys
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
CRATES = REPO / "crates"
ANDROID = REPO.parent / "apps" / "android"

MAX_FILE_LINES = 500      # ARCH §6: no god-files
MAX_FN_LINES = 60         # ARCH §6: no god-functions
KERNEL_CRATE = "featherkey-kernel"

# Generated UniFFI bindings and Gradle build output are not authored code; a
# line limit on them measures the generator, not the engineer.
KOTLIN_EXCLUDED_PARTS = ("build", "generated")

# Files that predate the Kotlin size gate. The recorded size is a ratchet, not
# a permission — a grandfathered file that GROWS is still a violation, and
# removing an entry here is the point.
#
# EMPTY AS OF 2026-08-13: Task 8 (P0-A3) split all three originals below
# MAX_FILE_LINES, so every entry was deleted rather than lowered — a file under
# the cap is skipped before this dict is consulted, so an entry for it would be
# dead weight that silently re-permits growth back to the old number.
#
#     KeyboardView.kt         1290 -> 430   (+ render/, 6 files)
#     FeatherKeyImeService.kt 1124 -> 325   (+ input/, 8 files + Lexicons.kt)
#     SettingsActivity.kt      641 -> 217   (+ sections/, 7 files)
#
# The dict is kept rather than deleted with its mechanism: the thirteen Phase 1
# workstreams may legitimately need to grandfather something new, and the rule
# above is the part worth not re-deriving.
KOTLIN_GRANDFATHERED: dict[str, int] = {}

# Substrings that must never appear in core-crate source: the Rust core is
# Android-agnostic (SEDD §5.5 rule 2) so it stays host-testable and portable.
FORBIDDEN_IN_CORE = ("android.", "jni::", "extern crate jni", "ndk_")

# The inward Dependency Rule (ARCH §3.2, ADR-12): dependencies point inward, so a
# crate may depend only on crates in the same or an inner layer. Ranks increase
# outward; the forbidden edge is any dependency on a HIGHER-ranked (more concrete)
# layer — e.g. a domain crate depending on an adapter. Each crate declares its
# layer in Cargo.toml under [package.metadata.featherkey].
LAYER_RANK = {"foundation": 0, "port": 1, "domain": 2, "adapter": 3, "composition": 4}
DEFAULT_LAYER = "domain"  # undeclared crates are treated as domain


class Violations:
    def __init__(self) -> None:
        self.items: list[str] = []

    def add(self, rule: str, where: str, detail: str) -> None:
        self.items.append(f"[{rule}] {where}: {detail}")

    def ok(self) -> bool:
        return not self.items


def rust_files() -> list[Path]:
    return sorted(CRATES.rglob("*.rs")) if CRATES.exists() else []


def kotlin_sources() -> list[Path]:
    """Every authored Kotlin source under apps/android."""
    if not ANDROID.exists():
        return []
    return sorted(
        p
        for p in ANDROID.rglob("*.kt")
        if not any(part in KOTLIN_EXCLUDED_PARTS for part in p.parts)
    )


# ---- Gates are read-only -----------------------------------------------------
#
# A verification gate must leave the working tree byte-identical to how it found
# it: its verdict is a statement about the tree as it exists when it exits. The
# supply-chain step of ci-local.sh once refreshed Cargo.lock and then "restored"
# it from HEAD, which threw away the lock update of any task that added a crate.
# Because it ran last — after the --locked test step had already passed — the
# script printed ALL GATES PASSED over a tree that would fail on the first CI
# run. Silent, green, and wrong.
#
# Anything that legitimately WRITES (codemap.py, bindings_check.py without
# --check, cargo fmt) is a generator, run deliberately by a person; it belongs
# outside these directories, or this rule changes deliberately. There is no
# opt-out marker on purpose: an escape hatch would become the norm.
TOOL_DIRS = (REPO / "tools", REPO.parent / "apps" / "android" / "tools")

# git subcommands that write to the working tree or the index.
_MUTATING_GIT = re.compile(
    r"\bgit\s+(?:checkout|restore|reset|clean|stash|rm|mv|add|commit|apply)\b"
)

# A `#` at line start or after whitespace begins a comment, in both shell and
# Python. Stripping it is what lets this rule be *explained* in prose — the
# comment above, and the fix that removed the original defect, must stay legal.
_COMMENT = re.compile(r"(?:^|\s)#.*$")

# Test fixtures name banned commands as data (see tools/tests/test_fitness_gates.py),
# so scanning them would flag the tests that pin this very rule. Tests are not
# gates; the run-time fingerprint in ci-local.sh covers what this cannot see.
_TOOL_EXCLUDED_PARTS = ("tests",)


def mutating_git_commands(src: str) -> list[tuple[int, str]]:
    """Every (line number, matched command) that writes to the tree or index."""
    found = []
    for n, line in enumerate(src.splitlines(), 1):
        code = _COMMENT.sub("", line)
        for m in _MUTATING_GIT.finditer(code):
            found.append((n, m.group(0)))
    return found


def tool_scripts() -> list[Path]:
    """Every authored shell/Python tool that may run as part of a gate."""
    out: list[Path] = []
    for base in TOOL_DIRS:
        if not base.exists():
            continue
        for pattern in ("*.sh", "*.py"):
            out += [
                p
                for p in base.rglob(pattern)
                if not any(part in _TOOL_EXCLUDED_PARTS for part in p.parts)
            ]
    return sorted(out)


def check_tools_do_not_mutate_the_tree(v: Violations) -> None:
    """No tool may run a git command that writes to the tree or the index."""
    for path in tool_scripts():
        rel = path.relative_to(REPO.parent)
        for n, cmd in mutating_git_commands(path.read_text(encoding="utf-8")):
            v.add(
                "gates-are-read-only",
                f"{rel}:{n}",
                f"`{cmd}` writes to the working tree — a gate must leave the "
                f"tree byte-identical (CLAUDE.md §6)",
            )


def check_file_sizes(v: Violations) -> None:
    for f in rust_files():
        n = sum(1 for _ in f.open("r", encoding="utf-8"))
        if n > MAX_FILE_LINES:
            v.add("file-size", f.relative_to(REPO).as_posix(),
                  f"{n} lines > {MAX_FILE_LINES}")

    for f in kotlin_sources():
        n = sum(1 for _ in f.open("r", encoding="utf-8"))
        if n <= MAX_FILE_LINES:
            continue
        rel = f.relative_to(REPO.parent).as_posix()
        ceiling = KOTLIN_GRANDFATHERED.get(rel)
        if ceiling is None:
            v.add("file-size", rel, f"{n} lines > {MAX_FILE_LINES}")
        elif n > ceiling:
            v.add("file-size-debt", rel,
                  f"{n} lines > its grandfathered {ceiling} — a grandfathered "
                  "file may not grow (Task 8/P0-A3 splits it)")


_CHAR_LIT = re.compile(r"'(\\.|[^'\\])'")
_STR_LIT = re.compile(r'"(\\.|[^"\\])*"')
_BLOCK_COMMENT = re.compile(r"/\*.*?\*/")


def _strip_noncode(line: str) -> str:
    """Blank out char/string literals and comments so `{`/`}` inside them are not
    counted as code braces. Without this, a line like `matches!(c, '{' | '}')`
    would corrupt a brace-depth scan (a real false-positive this guards against).
    Single-line only; multi-line strings/block comments are rare in this code and
    not relied upon.
    """
    line = _CHAR_LIT.sub("_", line)
    line = _STR_LIT.sub("_", line)
    line = _BLOCK_COMMENT.sub("", line)
    idx = line.find("//")
    return line[:idx] if idx != -1 else line


def check_function_lengths(v: Violations) -> None:
    """Count lines from a `fn` signature's opening brace to its matching close,
    counting only braces that are actual code (not inside literals/comments).
    """
    fn_sig = re.compile(r"\bfn\s+\w+")
    for f in rust_files():
        raw = f.read_text(encoding="utf-8").splitlines()
        lines = [_strip_noncode(ln) for ln in raw]
        i = 0
        while i < len(lines):
            if fn_sig.search(lines[i]):
                start, depth, seen_open = i, 0, False
                while i < len(lines):
                    depth += lines[i].count("{") - lines[i].count("}")
                    if "{" in lines[i]:
                        seen_open = True
                    if seen_open and depth <= 0:
                        break
                    i += 1
                length = i - start + 1
                if seen_open and length > MAX_FN_LINES:
                    v.add("fn-length", f.relative_to(REPO).as_posix(),
                          f"function starting line {start + 1} is {length} lines > {MAX_FN_LINES}")
            i += 1


_KT_TRIPLE = re.compile(r'""".*?"""')
_KT_TEMPLATE = re.compile(r"\$\{[^}]*\}")

# `fun` as a declaration keyword, but never Kotlin's `fun interface` (SAM
# conversion), which is a TYPE, not a function — counted as one it reads as a
# 192-line function in FeatherKeyBridge.kt.
_KT_FUN = re.compile(r"\bfun\s+(?!interface\b)")


def _strip_kotlin(line: str) -> str:
    """The Kotlin counterpart of `_strip_noncode`.

    Ordering matters: `${…}` is blanked BEFORE string literals, because the
    template lives inside a string and blanking the string first would leave the
    template's braces stranded as apparent code. Single-line only, like its Rust
    sibling; a raw string spanning lines with an unbalanced brace would defeat
    it, and there is none in this codebase.
    """
    line = _KT_TRIPLE.sub("_", line)
    line = _KT_TEMPLATE.sub("_", line)
    line = _CHAR_LIT.sub("_", line)
    line = _STR_LIT.sub("_", line)
    line = _BLOCK_COMMENT.sub("", line)
    idx = line.find("//")
    return line[:idx] if idx != -1 else line


def _kt_skip_params(lines: list[str], i: int, col: int) -> tuple[int, int] | None:
    """Position just past the parameter list opened at or after `(i, col)`.

    Column-accurate rather than line-accurate on purpose. Counting a whole
    line's parens instead reads `fun f() = g(x)` as balanced and loses track of
    where the parameter list actually ended — which then loses the `=` and
    mis-reads an expression body as a block.
    """
    depth, opened = 0, False
    while i < len(lines):
        line = lines[i]
        while col < len(line):
            ch = line[col]
            if ch == "(":
                depth += 1
                opened = True
            elif ch == ")":
                depth -= 1
                if opened and depth <= 0:
                    return i, col + 1
            col += 1
        i, col = i + 1, 0
    return None


def _kt_body_start(lines: list[str], i: int, col: int) -> int | None:
    """Index of the line opening a block body, or None if there is no block body.

    Scans from just AFTER the parameter list's closing paren, so a default
    argument's `=` cannot be mistaken for the `=` of an expression body — that
    mistake would silently un-gate every function with a defaulted parameter.

    Only the closing-paren line and the next non-blank line are considered. A
    Kotlin block body's `{` is on one of those two, always. Scanning further is
    what makes an ABSTRACT member (`fun isSensitive(): Boolean`, no body at all)
    latch onto the next declaration's brace and swallow the rest of the file —
    observed here as a 191-line "function" in FeatherKeyBridge.kt, which is in
    fact a one-line interface method.
    """
    checked = 0
    while i < len(lines) and checked < 2:
        tail = lines[i][col:]
        col = 0
        if tail.strip():
            checked += 1
            brace, eq = tail.find("{"), tail.find("=")
            if brace != -1 and (eq == -1 or brace < eq):
                return i
            if eq != -1:
                return None            # expression body
            if checked == 2:
                return None            # no body: abstract or interface member
        i += 1
    return None


def _kt_match_brace(lines: list[str], i: int) -> int:
    """Index of the line closing the brace opened on line `i`."""
    depth, seen = 0, False
    while i < len(lines):
        depth += lines[i].count("{") - lines[i].count("}")
        if "{" in lines[i]:
            seen = True
        if seen and depth <= 0:
            return i
        i += 1
    return len(lines) - 1


def kotlin_functions(raw: list[str]) -> list[tuple[int, int]]:
    """`(start_line, length)` for every BLOCK-bodied Kotlin function in `raw`,
    `start_line` being 1-indexed. See `kotlin_function_lengths` for what is and
    is not measured."""
    lines = [_strip_kotlin(ln) for ln in raw]
    out: list[tuple[int, int]] = []
    i = 0
    while i < len(lines):
        m = _KT_FUN.search(lines[i])
        if not m:
            i += 1
            continue
        start = i
        params = _kt_skip_params(lines, i, m.end())
        body = _kt_body_start(lines, *params) if params else None
        if body is None:
            i += 1
            continue
        close = _kt_match_brace(lines, body)
        out.append((start + 1, close - start + 1))
        i = close + 1
    return out


def kotlin_function_lengths(raw: list[str]) -> list[int]:
    """Length in lines of every BLOCK-bodied Kotlin function in `raw`.

    Expression-bodied functions (`fun f() = expr`) are deliberately NOT measured.
    Only a block can grow into a god-function, and deciding where an expression
    body ends needs a parser rather than a brace count. Stating the exclusion
    here is the point: an ungated construct nobody wrote down is an ungated
    construct everybody starts using.
    """
    return [length for _, length in kotlin_functions(raw)]


def check_kotlin_function_lengths(v: Violations) -> None:
    for f in kotlin_sources():
        raw = f.read_text(encoding="utf-8").splitlines()
        for start, length in kotlin_functions(raw):
            if length > MAX_FN_LINES:
                v.add("kt-fn-length", f.relative_to(REPO.parent).as_posix(),
                      f"function starting line {start} is {length} lines "
                      f"> {MAX_FN_LINES}")


def check_no_android_in_core(v: Violations) -> None:
    for f in rust_files():
        text = f.read_text(encoding="utf-8")
        for needle in FORBIDDEN_IN_CORE:
            if needle in text:
                v.add("core-purity", f.relative_to(REPO).as_posix(),
                      f"forbidden Android/JNI reference '{needle}'")


def crate_manifests() -> dict[str, dict]:
    out: dict[str, dict] = {}
    for manifest in CRATES.glob("*/Cargo.toml"):
        with manifest.open("rb") as fh:
            data = tomllib.load(fh)
        name = data.get("package", {}).get("name")
        if name:
            out[name] = data
    return out


def local_deps(manifest: dict, known: set[str]) -> set[str]:
    deps = manifest.get("dependencies", {})
    return {d for d in deps if d in known}


def check_dependency_dag(v: Violations) -> None:
    manifests = crate_manifests()
    known = set(manifests)
    graph = {name: local_deps(m, known) for name, m in manifests.items()}

    if KERNEL_CRATE in graph and graph[KERNEL_CRATE]:
        v.add("kernel-purity", KERNEL_CRATE,
              f"must depend on nothing, found {sorted(graph[KERNEL_CRATE])}")

    # Cycle detection via DFS coloring.
    WHITE, GRAY, BLACK = 0, 1, 2
    color = {n: WHITE for n in graph}

    def visit(node: str, stack: list[str]) -> None:
        color[node] = GRAY
        for dep in graph.get(node, ()):  # noqa: SIM118
            if color.get(dep) == GRAY:
                cycle = " -> ".join(stack[stack.index(dep):] + [dep])
                v.add("acyclic", "crate-graph", f"cycle: {cycle}")
            elif color.get(dep) == WHITE:
                visit(dep, stack + [dep])
        color[node] = BLACK

    for n in graph:
        if color[n] == WHITE:
            visit(n, [n])


def crate_layer(manifest: dict) -> str:
    meta = manifest.get("package", {}).get("metadata", {}).get("featherkey", {})
    return meta.get("layer", DEFAULT_LAYER)


def check_layered_dependencies(v: Violations) -> None:
    """Enforce the inward Dependency Rule via each crate's declared layer.

    A crate of rank R may depend only on crates of rank <= R. The load-bearing
    case this catches: a `domain` crate (rank 2) depending on an `adapter`
    (rank 3) — the exact erosion the acyclic-only check could not see.
    """
    manifests = crate_manifests()
    known = set(manifests)
    layer = {name: crate_layer(m) for name, m in manifests.items()}

    for name, manifest in manifests.items():
        self_layer = layer[name]
        self_rank = LAYER_RANK.get(self_layer)
        if self_rank is None:
            v.add("layer", name, f"unknown layer '{self_layer}'")
            continue
        for dep in local_deps(manifest, known):
            dep_rank = LAYER_RANK.get(layer.get(dep, DEFAULT_LAYER), LAYER_RANK[DEFAULT_LAYER])
            if dep_rank > self_rank:
                v.add("dependency-rule", name,
                      f"{self_layer} crate depends on {layer.get(dep)} crate "
                      f"'{dep}' — dependencies must point inward (ARCH §3.2)")


FFI_DIR = CRATES / "featherkey-core" / "src" / "ffi"
UNSIGNED = re.compile(r"\b(u8|u16|u32|u64|u128|usize)\b")
# Vec<u8> is the byte-buffer idiom UniFFI maps to ByteArray/Data on every
# target; it is portable and therefore exempt.
BYTE_VEC = re.compile(r"Vec\s*<\s*u8\s*>")
# [u8; N] is a fixed-size byte array (e.g. the 32-byte device key). It is
# never itself an exported FFI type in this codebase — the exported shape is
# always Vec<u8> (already exempt above); this appears only as an internal
# conversion target, never a type that crosses the boundary.
BYTE_ARRAY = re.compile(r"\[u8;\s*\d+\]")
# `<uint>::try_from(x)` / `x as <uint>` converts an already-portable value
# (arrived as i32/i64 across the FFI) into Rust's internal representation for
# a downstream call — a local clamp, never a type that itself crosses the
# boundary. Exempt so the boundary-clamping idiom (see `rank`,
# `learned_frequencies`) doesn't trip the very check it exists to satisfy. A
# bare declaration like `pub score: u32` does not match this pattern, so the
# check is not weakened for the case it exists to catch.
UINT_CAST = re.compile(
    r"\b(?:u8|u16|u32|u64|u128|usize)::try_from\b|\bas\s+(?:u8|u16|u32|u64|u128|usize)\b"
)


def check_ffi_portable_types(v: Violations) -> None:
    """No unsigned integers on the FFI surface (spec §0.1).

    kotlin.UInt/ULong/UByte are inline value classes, effectively uncallable
    from Java, and uniffi-dart handles them poorly. Signed types cost nothing
    and keep Java and Dart shells possible.
    """
    if not FFI_DIR.exists():
        return
    for path in sorted(FFI_DIR.rglob("*.rs")):
        for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            # A doc comment explaining *why* a field is i32 rather than u32
            # legitimately says "u32" in prose; only code should be scanned
            # (reuses the same literal/comment stripping as fn-length).
            stripped = _strip_noncode(line)
            stripped = BYTE_VEC.sub("", stripped)
            stripped = BYTE_ARRAY.sub("", stripped)
            stripped = UINT_CAST.sub("", stripped)
            if UNSIGNED.search(stripped):
                v.add("ffi-portable-types",
                      f"{path.relative_to(REPO).as_posix()}:{n}",
                      "unsigned integer on the FFI surface — use i32/i64 "
                      "(spec §0.1 portable subset)")


# The board's letter labels and the letters the board commits are one piece of
# knowledge, and it lives in exactly one place: `ShiftMode.keyCap` in
# :keyboard-view. It got split once — KeyPainter drew `label.uppercase()`
# unconditionally while TouchHandler upper-cased only when shifted — and the
# result was a keyboard whose keys all read `A` and typed `a`, with no way for
# the user to see which case the next keystroke would land in (BR-76).
#
# Rather than trust a comment, fail the build on the shape of the mistake: a
# shift-state test in the same expression as an upper-casing call.
KEY_CAP_HOME = "ShiftMode.kt"
_SHIFT_STATE = re.compile(r"\b(?:shifted|shiftMode)\b")
_UPPERCASING = re.compile(r"\.uppercase\s*\(")


def key_cap_reimplementations(src: str) -> list[tuple[int, str]]:
    """(line number, line) for each line deriving a key's case from shift state.

    Line-scoped, like every other scan here: a copy of the rule split across
    two lines would slip through. That is an accepted limit, not an oversight —
    the check exists to catch the idiom someone reaches for when they need a
    capital letter in a hurry, which is written on one line.
    """
    out: list[tuple[int, str]] = []
    for n, line in enumerate(src.splitlines(), 1):
        code = _strip_noncode(line)
        if _SHIFT_STATE.search(code) and _UPPERCASING.search(code):
            out.append((n, line.strip()))
    return out


def check_one_key_cap_rule(v: Violations) -> None:
    """Only ShiftMode.kt may decide a key's case from the shift state (BR-76)."""
    for path in kotlin_sources():
        if path.name == KEY_CAP_HOME:
            continue
        for n, line in key_cap_reimplementations(path.read_text(encoding="utf-8")):
            v.add("one-key-cap-rule",
                  f"{path.relative_to(REPO.parent).as_posix()}:{n}",
                  f"derives a key's case from the shift state ({line!r}) — call "
                  f"`ShiftMode.keyCap` instead, so what a key shows is what it "
                  f"commits (BR-76)")


def main() -> int:
    v = Violations()
    check_file_sizes(v)
    check_function_lengths(v)
    check_kotlin_function_lengths(v)
    check_no_android_in_core(v)
    check_dependency_dag(v)
    check_layered_dependencies(v)
    check_ffi_portable_types(v)
    check_tools_do_not_mutate_the_tree(v)
    check_one_key_cap_rule(v)

    if v.ok():
        print("fitness: all architectural rules pass "
              f"(<= {MAX_FILE_LINES} lines/file, <= {MAX_FN_LINES} lines/fn, "
              "core purity, acyclic DAG, inward dependency rule, "
              "portable FFI types, gates are read-only, one key-cap rule)")
        return 0

    print(f"fitness: {len(v.items)} violation(s):", file=sys.stderr)
    for item in v.items:
        print(f"  {item}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
