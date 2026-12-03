"""Fixes from jsonata-js 2.3.1, beyond the cases its reference suite adds.

Each expected value or error code was produced by jsonata-js 2.3.1. Every case runs on the
default path and on the forced tree-walker.
"""

import re

import jsonatapy
import pytest

LIST = {"list": [{"n": "a", "v": 5}, {"n": "b", "v": 0}, {"n": "c", "v": 12}]}
UNDEFINED = object()


@pytest.fixture(params=[False, True], ids=["vm_preferred", "forced_tree_walker"])
def engine(request):
    jsonatapy._set_force_tree_walker(request.param)
    yield request.param
    jsonatapy._set_force_tree_walker(False)


def check(expr, data, expected):
    if isinstance(expected, str) and re.fullmatch(r"[TDUS]\d{4}", expected):
        with pytest.raises(ValueError, match=rf"\b{expected}\b"):
            jsonatapy.compile(expr).evaluate(data)
        return
    result = jsonatapy.compile(expr).evaluate(data)
    if expected is UNDEFINED:
        assert result is None
    else:
        assert result == expected


@pytest.mark.parametrize(
    "expr, expected",
    [
        ("$count($spread([$string]))", 1),
        ("$type($spread([$string])[0])", "function"),
        ("$type($string ~> $spread())", "function"),
        ("$spread([$string]).implementation", UNDEFINED),
        ("$count($spread([$string, {'a': 1, 'b': 2}]))", 3),
        ("$count($spread([function($x){1}]))", 1),
        ("$spread([1, $string, 2]) ~> $count()", 3),
        ('$type($spread([$sum, {"a": 1}])[0])', "function"),
        ('$spread([[{"a": 1, "b": 2}]])', [{"a": 1}, {"b": 2}]),
        ("$spread([[1, 2], 3])", [1, 2, 3]),
        ('$spread([[], {"a": 1}])', [{"a": 1}]),
        ("$spread([[[{'a': 1}], $string]]) ~> $count()", 2),
        ("$spread([[null]])", [None]),
    ],
)
def test_spread_keeps_functions(engine, expr, expected):
    """$spread returns a function unchanged, also inside an array (GHSA-hq59-fr42-mc8m).

    A nested array is spread and flattened in, as jsonata-js spreads each element recursively.
    """
    check(expr, None, expected)


def test_spread_keeps_a_registered_function_whole(engine):
    """A registered function can't be taken apart and called without its signature."""
    calls = []

    def hostfn(s):
        calls.append(type(s))
        return "host"

    expr = jsonatapy.compile("$count($spread([$hostfn]))")
    expr.register("hostfn", hostfn)
    assert expr.evaluate(None) == 1
    expr = jsonatapy.compile("$spread([$hostfn]).implementation")
    expr.register("hostfn", hostfn)
    assert expr.evaluate(None) is None
    assert calls == []


@pytest.mark.parametrize(
    "expr, expected",
    [
        ("list@$x^(>$x.v){$x.n: $x.v}", {"c": 12, "a": 5, "b": 0}),
        ("list@$x^(>$x.v)[$x.v > 1].$x.n", ["c", "a"]),
        ("list#$i^(>v){n: $i}", {"c": 2, "a": 0, "b": 1}),
        ("list#$i^(>v)[$i > 0].n", ["c", "b"]),
        ("list@$x^(>$x.v)[$x.v > 1][$x.v < 10].$x.n", "a"),
        ("list@$x^($x.v)^(>$x.n)[$x.v > 1].$x.n", ["c", "a"]),
        ("list#$i^(>v)[$i > 0]{n: $i}", {"c": 2, "b": 1}),
        ("list@$x^(>$x.v){$x.n: $count($x)}", {"c": 1, "a": 1, "b": 1}),
        ("list@$x^(>$x.v)[0].$x.n", "c"),
        ("list#$i^(>v)[$i = 1]^(n).n", "b"),
        ("list#$i[v > 1]^(>v)[$i = 0].n", "a"),
    ],
)
def test_stages_after_a_tuple_sort_see_the_bindings(engine, expr, expected):
    """A predicate or group-by right after an order-by keeps the path's variables (#886)."""
    check(expr, LIST, expected)


@pytest.mark.parametrize(
    "expr, expected",
    [
        ("(function($o){ $spread($o){ $keys(): 1 } })({'a': 5, 'b': 6})", {"a": 1, "b": 1}),
        ("(function($x){ ($append($x, 2))[0] })([1])", 1),
        ("(function($x){ $append($x, 2)[1] })([1])", 2),
        ("(function($x){ $filter($x, function($v){ true })[] })(['a'])", ["a"]),
        ("(function($x){ $append($x, [])[] })(['a'])", ["a"]),
    ],
)
def test_tail_call_keeps_stages(engine, expr, expected):
    """A call at the end of a function body keeps its predicate, group-by or [] (#885)."""
    check(expr, None, expected)
