"""`$exists($)` asks whether the context value is there (GitHub issue #331).

It used to answer false for every context, so `arr[$exists($)]` dropped every
element. Each expected value was produced by jsonata-js 2.3.0, and every case
runs on the default path and on the forced tree-walker.
"""

import jsonatapy
import pytest

UNDEFINED = object()
DATA = {"items": ["p", "q"], "o": {"a": 1}}


@pytest.fixture(params=[False, True], ids=["vm_preferred", "forced_tree_walker"])
def engine(request):
    jsonatapy._set_force_tree_walker(request.param)
    yield request.param
    jsonatapy._set_force_tree_walker(False)


@pytest.mark.parametrize(
    "expr, expected",
    [
        ('["a","b"][$exists($)]', ["a", "b"]),
        ("[1,2][$exists($)]", [1, 2]),
        ("[null,1][$exists($)]", [None, 1]),
        ("$map([1,2,3], function($n,$i){$i>0?$n:undefined})[$exists($)]", [2, 3]),
        ('["a","b"][$not($exists($))]', UNDEFINED),
        ('["a","b"].$exists($)', [True, True]),
        ("$exists($)", True),
        ("o.$exists($)", True),
        ("items[$exists($)]", ["p", "q"]),
        ('($f := function(){ $exists($) }; ["a"].$f())', True),
    ],
)
def test_exists_of_context_value(engine, expr, expected):
    result = jsonatapy.compile(expr).evaluate(DATA)
    if expected is UNDEFINED:
        assert result is None
    else:
        assert result == expected
