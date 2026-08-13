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


class KotlinFunctionLengths(unittest.TestCase):
    """Each case here is one thing that made a Kotlin scanner hard enough that
    check.py's docstring used to cite it as the reason Kotlin was not gated."""

    def _lengths(self, src: str) -> list[int]:
        """Every block-bodied function length the scanner finds in `src`."""
        return check.kotlin_function_lengths(src.splitlines())

    def test_block_body_is_measured_from_signature_to_closing_brace(self):
        src = "fun f() {\n" + "    x()\n" * 3 + "}\n"
        self.assertEqual(self._lengths(src), [5])

    def test_expression_body_is_not_gated(self):
        src = "fun f() = someCall(a, b)\n"
        self.assertEqual(self._lengths(src), [])

    def test_fun_interface_is_not_a_function(self):
        # Kotlin's SAM-conversion keyword. Counted as a function it makes
        # FeatherKeyBridge.kt's FieldSensitivity read as 192 lines.
        src = "fun interface F {\n    fun g(): Boolean\n}\n"
        self.assertEqual(self._lengths(src), [])

    def test_multiline_signature_is_one_unit(self):
        src = "fun f(\n    a: Int,\n    b: Int,\n) {\n    x()\n}\n"
        self.assertEqual(self._lengths(src), [6])

    def test_default_argument_equals_is_not_an_expression_body(self):
        # The `=` inside the parameter list must not be mistaken for the `=` of
        # an expression body — that would silently un-gate the function.
        src = "fun f(a: Int = 1) {\n    x()\n}\n"
        self.assertEqual(self._lengths(src), [3])

    def test_brace_inside_a_string_template_is_not_code(self):
        # Without template stripping this reads as an extra open brace and the
        # function never appears to close.
        src = 'fun f() {\n    log("${a.b}")\n}\n'
        self.assertEqual(self._lengths(src), [3])

    def test_brace_inside_a_char_literal_is_not_code(self):
        src = "fun f() {\n    val c = '{'\n}\n"
        self.assertEqual(self._lengths(src), [3])

    def test_lambda_argument_does_not_end_the_function_early(self):
        src = "fun f() {\n    list.map { it + 1 }\n    x()\n}\n"
        self.assertEqual(self._lengths(src), [4])

    def test_a_body_less_member_does_not_swallow_the_next_declaration(self):
        # Regression. An abstract/interface member has no body at all. Scanning
        # forward for "the next {" latched onto the following declaration's
        # brace and reported FeatherKeyBridge.kt's one-line FieldSensitivity as
        # a 191-line function.
        src = (
            "fun interface F {\n"
            "    fun isSensitive(): Boolean\n"
            "}\n"
            "\n"
            "class C {\n"
            "    fun real() {\n"
            "        x()\n"
            "    }\n"
            "}\n"
        )
        self.assertEqual(self._lengths(src), [3])

    def test_a_call_in_an_expression_body_does_not_hide_the_equals(self):
        # Regression. Counting a whole line's parens reads
        # `fun f() = g(x)` as balanced and returns a position PAST the `=`,
        # so the expression body was mis-read as a block and the function ran
        # on to the next one's closing brace.
        src = "fun f() = removeCallbacks(runnable)\n\nfun g() {\n    x()\n}\n"
        self.assertEqual(self._lengths(src), [3])

    def test_two_functions_are_measured_separately(self):
        src = "fun f() {\n    x()\n}\n\nfun g() {\n    y()\n    z()\n}\n"
        self.assertEqual(self._lengths(src), [3, 4])


class KotlinFunctionGate(unittest.TestCase):
    def test_the_repository_has_no_oversized_kotlin_function(self):
        v = check.Violations()
        check.check_kotlin_function_lengths(v)
        self.assertEqual(v.items, [], "\n".join(v.items))


if __name__ == "__main__":
    unittest.main()
