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
  2. No function exceeds MAX_FN_LINES lines — Rust only. The brace-counting
     heuristic in `check_function_lengths` relies on `_strip_noncode`'s
     Rust-specific literal/comment stripping; Kotlin's string templates
     (`"${expr}"`) and different comment conventions would need a separate
     scanner, so Kotlin function length is not gated yet.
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


def main() -> int:
    v = Violations()
    check_file_sizes(v)
    check_function_lengths(v)
    check_no_android_in_core(v)
    check_dependency_dag(v)
    check_layered_dependencies(v)
    check_ffi_portable_types(v)

    if v.ok():
        print("fitness: all architectural rules pass "
              f"(<= {MAX_FILE_LINES} lines/file, <= {MAX_FN_LINES} lines/fn, "
              "core purity, acyclic DAG, inward dependency rule, "
              "portable FFI types)")
        return 0

    print(f"fitness: {len(v.items)} violation(s):", file=sys.stderr)
    for item in v.items:
        print(f"  {item}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
