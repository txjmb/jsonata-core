"""Fixes from jsonata-js 2.3.2, beyond the cases its reference suite adds.

jsonata-js 2.3.2 (GHSA-5x6m-5jx3-q68p) rewrote `$pad`, `$length` and `$substring` so that
their memory is proportional to their result. Porting it showed two places where our
`$substring` had not matched jsonata-js: fractional arguments were truncated before the end of
the slice was worked out, and an undefined start now gives "" in jsonata-js even without a
length. Each expected value was produced by jsonata-js 2.3.2. Every case runs on the default
path and on the forced tree-walker.
"""

import time

import jsonatapy
import pytest


@pytest.fixture(params=[False, True], ids=["vm_preferred", "forced_tree_walker"])
def engine(request):
    jsonatapy._set_force_tree_walker(request.param)
    yield request.param
    jsonatapy._set_force_tree_walker(False)


@pytest.mark.parametrize(
    "expr, expected",
    [
        # The end is start + length before either is truncated, as in jsonata-js.
        ("$substring('abcd', 1.5, 1.5)", "bc"),
        ("$substring('abcd', 0.5, 2.5)", "abc"),
        ("$substring('abcd', -1.5, 1)", ""),
        ("$substring('abcd', -2.5, 1.5)", "c"),
        # An undefined start is NaN in jsonata-js's arithmetic: "" with or without a length
        # (2.3.1 gave the whole string without one). An undefined length means to the end.
        ("$substring('abc', $x)", ""),
        ("$substring('abc', $x, 2)", ""),
        ("$substring('abc', 1, $x)", "bc"),
        # Characters, not bytes or UTF-16 units.
        ("$substring('a😀bc', -3, 2)", "😀b"),
        ("$substring('a😀bc', 1, 1/0)", "😀bc"),
        ("$substring('abcd', 1e300)", ""),
        ("$substring('abcd', -1e300, 2)", "ab"),
        ("$length('a😀b')", 3),
        ("$pad('x', -6, '😀b')", "😀b😀b😀x"),
        ("$pad('é', 4, 'xyz')", "éxyz"),
    ],
)
def test_characters(engine, expr, expected):
    assert jsonatapy.compile(expr).evaluate(None) == expected


@pytest.mark.parametrize("width", [10_000_000, -10_000_000])
def test_pad_with_a_long_pad_string_is_quick(engine, width):
    # The memory problem in jsonata-js was a pad string repeated once per padding character.
    pad = "ABCDEFGHIJKLMNO" * 1000
    start = time.monotonic()
    padded = jsonatapy.compile("$pad('', $w, $p)").evaluate(None, {"w": width, "p": pad})
    assert len(padded) == 10_000_000
    assert padded.startswith("ABC")
    # Loose: jsonata-js asks for under 1 s, but CI runners vary. Quadratic work would take
    # far longer than this.
    assert time.monotonic() - start < 5


def test_substring_of_a_long_string_is_quick(engine):
    text = "a😀" * 2_000_000
    start = time.monotonic()
    result = jsonatapy.compile("$substring($t, -3, 2)").evaluate(None, {"t": text})
    assert result == "😀a"
    # Loose: jsonata-js asks for under 1 s, but CI runners vary. Quadratic work would take
    # far longer than this.
    assert time.monotonic() - start < 5
