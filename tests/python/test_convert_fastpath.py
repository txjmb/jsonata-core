"""Python→Rust conversion fast-path boundary tests.

`lazy::convert` dispatches on the type object (exact types for scalars,
`PyList_Check`/`PyDict_Check` for containers) and reads list elements as
borrowed references; scalar subclasses and duck-typed objects fall back to
the pyo3-extract chain. These tests pin the behaviors that must not differ
between the two paths, on both the lazy `evaluate(dict)` route and the
eager `JsonataData` route. The expression always *touches* the value
(`x`, not `$`), since an untouched lazy dict is passed back unconverted.
"""

import enum
import math
import sys

import jsonatapy
import pytest

X_EXPR = jsonatapy.compile("x")


class MyList(list):
    pass


class MyDict(dict):
    pass


class MyFloat(float):
    pass


class MyStr(str):
    pass


def both_paths(data):
    """Evaluate `x` over both conversion routes; assert parity; return result."""
    lazy = X_EXPR.evaluate(data)
    eager = X_EXPR.evaluate_with_data(jsonatapy.JsonataData(data))
    assert lazy == eager or (isinstance(lazy, float) and math.isnan(lazy) and math.isnan(eager))
    return lazy


def test_exact_scalars():
    assert both_paths({"x": 42}) == 42
    assert both_paths({"x": -7}) == -7
    assert both_paths({"x": 2.5}) == 2.5
    assert both_paths({"x": "héllo ✓"}) == "héllo ✓"
    assert both_paths({"x": True}) is True
    assert both_paths({"x": False}) is False
    assert both_paths({"x": None}) is None


def test_nan_and_inf_pass_through():
    assert math.isnan(both_paths({"x": float("nan")}))
    assert both_paths({"x": float("inf")}) == float("inf")


def test_exact_containers():
    assert both_paths({"x": [1, [2, "a", None, True, 3.5]]}) == [1, [2, "a", None, True, 3.5]]
    assert both_paths({"x": [{"y": 7}, {"y": 8}]}) == [{"y": 7}, {"y": 8}]
    assert jsonatapy.compile("x.y").evaluate({"x": [{"y": 7}]}) == 7


def test_empty_containers():
    assert both_paths({"x": []}) == []
    assert both_paths({"x": [[], [[]]]}) == [[], [[]]]


def test_subclasses_take_slow_path_with_same_result():
    # bool is NOT reached by the exact-int branch (distinct type object)
    assert both_paths({"x": enum.IntEnum("E", "A").A}) == 1
    assert both_paths({"x": MyFloat(1.5)}) == 1.5
    assert both_paths({"x": MyStr("hi")}) == "hi"
    assert both_paths({"x": MyList([1, 2])}) == [1, 2]
    assert both_paths({"x": MyDict(y=3)}) == {"y": 3}
    # subclass elements inside an exact list (mixed fast/slow in one loop)
    assert both_paths({"x": [MyFloat(1.5), 2, MyStr("s")]}) == [1.5, 2, "s"]


def test_int_beyond_i64_raises_on_both_paths():
    with pytest.raises((TypeError, OverflowError)):
        X_EXPR.evaluate({"x": 2**70})
    with pytest.raises((TypeError, OverflowError)):
        jsonatapy.JsonataData({"x": 2**70})


def test_lone_surrogate_string_raises_on_both_paths():
    with pytest.raises(ValueError, match="unpaired surrogate"):
        X_EXPR.evaluate({"x": "\ud800"})
    with pytest.raises(ValueError, match="unpaired surrogate"):
        jsonatapy.JsonataData({"x": "\ud800"})


def test_nested_array_indexing():
    # The "Nested Array Access" benchmark shape: pure lists all the way down.
    data = {
        "data": [[[[i, i + 1, i + 2] for i in range(0, 30, 3)] for _ in range(3)] for _ in range(3)]
    }
    assert jsonatapy.compile("data[1][1][1][1]").evaluate(data) == 4


def test_refcounts_stable_after_failed_conversion():
    # The borrowed-reference list loop must not leak or over-decref elements
    # when conversion fails partway through the list.
    item = [1, 2, 3]
    data = {"x": [item, "\ud800", item]}
    rc_before = sys.getrefcount(item)
    for _ in range(3):
        with pytest.raises(ValueError, match="unpaired surrogate"):
            jsonatapy.JsonataData(data)
        with pytest.raises(ValueError, match="unpaired surrogate"):
            X_EXPR.evaluate(data)
    assert sys.getrefcount(item) == rc_before


# A list element that isn't an exact built-in type takes the slow path, whose
# `__index__` call runs user code. That code can mutate the list being read,
# or drop it from its parent. The list loop used to read borrowed items with a
# length captured up front, so these read freed memory or segfaulted. Each case
# runs in a subprocess so a regression fails the test instead of killing pytest.
_MUTATION_PRELUDE = """
import gc, json, jsonatapy

class Hook:
    def __init__(self, action):
        self.action = action
    def __index__(self):
        self.action()
        return 1
"""

_MUTATION_CASES = {
    "list_cleared_while_read": """
data = []
data.extend([Hook(data.clear)] + [{"a": i} for i in range(1000)])
print(json.dumps([
    jsonatapy.compile("$").evaluate(data),
    jsonatapy.JsonataData(data) is not None,
]))
""",
    "inner_list_dropped_by_parent": """
outer = []
def drop():
    outer[0] = None
    gc.collect()
    [list(range(50)) for _ in range(2000)]  # reuse the freed memory
outer.append([Hook(drop)] + [[j for j in range(8)] for _ in range(500)])
r = jsonatapy.compile("$count($[0])").evaluate(outer)
print(json.dumps([r]))
""",
    "list_grown_while_read": """
data = []
data.extend([Hook(lambda: data.append(7)), 2])
print(json.dumps([jsonatapy.compile("$").evaluate(data)]))
""",
    "int_fastpath_breakout_cleared": """
data = []
data.extend([10, 20, Hook(data.clear), 30, 40])
print(json.dumps([
    jsonatapy.compile("$").evaluate(data),
    jsonatapy.JsonataData(data) is not None,
]))
""",
    "dict_fastpath_breakout_cleared": """
data = []
data.extend([{"a": 1}, {"a": 2}, Hook(data.clear), {"a": 3}])
print(json.dumps([jsonatapy.compile("$").evaluate(data)]))
""",
}

_MUTATION_EXPECTED = {
    # Conversion stops at the list's current length, like pyo3's iterator.
    "list_cleared_while_read": [[1], True],
    # The inner list stays alive for its own conversion: 1 + 500 elements.
    "inner_list_dropped_by_parent": [501],
    # Elements appended during conversion are read too.
    "list_grown_while_read": [[1, 2, 7]],
    # Fast loop converts leading ints/dicts then hands off safely to the general loop.
    "int_fastpath_breakout_cleared": [[10, 20, 1], True],
    "dict_fastpath_breakout_cleared": [[{"a": 1}, {"a": 2}, 1]],
}


@pytest.mark.parametrize("case", sorted(_MUTATION_CASES))
def test_list_mutated_by_conversion_hook_is_memory_safe(case):
    import json
    import subprocess

    proc = subprocess.run(
        [sys.executable, "-c", _MUTATION_PRELUDE + _MUTATION_CASES[case]],
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert proc.returncode == 0, f"exit {proc.returncode}: {proc.stderr[-2000:]}"
    assert json.loads(proc.stdout) == _MUTATION_EXPECTED[case]


def test_homogeneous_list_fast_paths_and_breakout():
    # Pure homogeneous lists + mixed breakouts (verifying flat flag & exact values).
    assert both_paths({"x": [1, 2, 3, 4]}) == [1, 2, 3, 4]
    assert both_paths({"x": [1.5, 2.5, 3.5]}) == [1.5, 2.5, 3.5]
    assert both_paths({"x": [1, 2, "three", [4, 5]]}) == [1, 2, "three", [4, 5]]
    assert both_paths({"x": [1.5, 2.5, None, True]}) == [1.5, 2.5, None, True]
    assert both_paths({"x": [{"a": 1}, {"a": 2}, [3]]}) == [{"a": 1}, {"a": 2}, [3]]
    # Overflow inside homogeneous list[int] must surface cleanly on both routes.
    with pytest.raises((TypeError, OverflowError)):
        X_EXPR.evaluate({"x": [1, 2, 2**70]})
    with pytest.raises((TypeError, OverflowError)):
        jsonatapy.JsonataData({"x": [1, 2, 2**70]})


def test_dict_subclass_lazy_and_eager_parity():
    class SubDict(dict):
        pass

    rows = [SubDict(real=i, nested=SubDict(v=i * 2)) for i in range(5)]
    data = SubDict(rows=rows, present="yes")
    for expr_src in ["rows.real", "rows.nested.v", "$exists(present)", "$exists(absent)"]:
        expr = jsonatapy.compile(expr_src)
        assert expr.evaluate(data) == expr.evaluate_with_data(jsonatapy.JsonataData(data))


def test_scoped_key_cache_reentrancy_and_overflow():
    inner = jsonatapy.compile("items.v")
    outer = jsonatapy.compile("$map(rows, function($r) { $nested($r.sub) + $r.v })")
    outer.register("nested", lambda sub: sum(inner.evaluate({"items": sub})))

    payload = {"rows": [{"v": i, "sub": [{"v": 1}, {"v": 2}]} for i in range(10)]}
    assert outer.evaluate(payload) == [i + 3 for i in range(10)]

    # Re-entrant call that raises inside a custom dict key's __eq__ must not
    # panic on RefCell borrow or corrupt the outer key cache.
    boom_inner = jsonatapy.compile("x")

    class CollidingKey:
        def __hash__(self):
            return hash("target")

        def __eq__(self, other):
            assert boom_inner.evaluate({"x": 7}) == 7
            return False

    tricky = {CollidingKey(): 1, "target": 42}
    assert jsonatapy.compile("target").evaluate(tricky) == 42

    # More than MAX_CACHED_KEYS (32) distinct repeated keys in one evaluation.
    keys = [f"k{i}" for i in range(45)]
    expr_src = " + ".join(f"$sum(rows.{k})" for k in keys)
    rows = [dict.fromkeys(keys, 1) for _ in range(4)]
    assert jsonatapy.compile(expr_src).evaluate({"rows": rows}) == 45 * 4


def test_lazy_field_cache_small_to_map_promotion_and_materialization():
    # Access > SMALL_FIELD_CACHE_LIMIT (16) heap-typed fields on one dict,
    # triggering Empty -> Small -> Map promotion, then re-read and materialize.
    fields = {f"s{i}": f"val{i}" for i in range(24)}
    read_twice = " & ".join(f"s{i}" for i in range(24))
    expr = jsonatapy.compile(f"({read_twice}) = ({read_twice}) and $count($keys($)) = 24")
    assert expr.evaluate(fields) is True


def test_output_pylist_direct_construction_and_surrogates():
    # Homogeneous object array, heterogeneous object array, and scalar array.
    hom = [{"a": i, "b": f"s{i}"} for i in range(20)]
    assert jsonatapy.compile('items.{"a": a, "b": b}').evaluate({"items": hom}) == hom

    het = [{"a": 1}, {"b": 2}, {"c": 3}, {"d": 4}]
    assert jsonatapy.compile("$").evaluate(het) == het

    nums = list(range(50))
    assert jsonatapy.compile("values").evaluate({"values": nums}) == nums
