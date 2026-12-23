"""Lazy Python views (LazyPyDict) behavior tests.

evaluate() converts data lazily by default. `eager_eval` below uses a
pre-converted JsonataData handle (which is always eager) as the reference
point for parity checks against the lazy default.
"""

from typing import ClassVar

import jsonatapy
import pytest

PRODUCTS = {
    "products": [
        {"id": i, "name": f"Product {i}", "price": 10.0 + i * 2.5, "inStock": i % 2 == 0}
        for i in range(10)
    ]
}


def lazy_eval(expr, data):
    return jsonatapy.compile(expr).evaluate(data)


def eager_eval(expr, data):
    # Eager reference behavior via the pre-converted data handle.
    return jsonatapy.compile(expr).evaluate_with_data(jsonatapy.JsonataData(data))


@pytest.mark.parametrize(
    "expr",
    [
        "products.price",  # array field mapping
        "$sum(products.price)",  # fused aggregate
        "$count(products)",  # array passthrough
    ],
)
def test_lazy_matches_eager_vm(expr):
    assert lazy_eval(expr, PRODUCTS) == eager_eval(expr, PRODUCTS)


@pytest.mark.parametrize(
    "items,expected",
    [
        ([{}, {"v": []}, {}], []),
        ([{"v": [1]}, {}], [1]),
        ([{"v": []}, {"v": [2]}], 2),
        ([{"v": [1]}, {"v": None}], [1, None]),
        ([{}, [{"v": [1]}]], 1),
        # Dicts mixed with scalars and nested arrays (jsonata-js 2.3.3), long
        # enough (8 or more items) for the VM's whole-array read of dicts.
        (
            [{"v": 1}, 5, [{"v": 2}, {}], {"w": 3}, {"v": [4, 5]}, "s", {"v": 6}, {"v": 7}],
            [1, 2, 4, 5, 6, 7],
        ),
    ],
)
def test_projection_preserves_single_array_only_for_one_defined_field(items, expected):
    data = {"items": items}
    assert lazy_eval("items.v", data) == expected
    assert eager_eval("items.v", data) == expected


def test_lazy_missing_field_is_undefined():
    # Field-mapping shape (VM-compiled, same route as products.price):
    # a missing key on lazy elements yields undefined -> None.
    assert lazy_eval("products.nosuch", PRODUCTS) is None
    # Control: same shape with a present field returns data, proving the
    # None above means "missing field", not "path unsupported".
    assert lazy_eval("products.price", PRODUCTS) is not None


@pytest.fixture()
def force_tree_walker():
    jsonatapy._set_force_tree_walker(True)
    yield
    jsonatapy._set_force_tree_walker(False)


# Activated in Task 5 (were deferred pending whole-object/whole-stream
# consumer fixes):
#
# - "products^(price).id" (sort by field) using DECORRELATED data (price
#   descending while id is ascending), so a no-op sort would be caught --
#   PRODUCTS itself has price already in ascending insertion order, which
#   would mask a broken sort (see git history for the original repro).
DECORRELATED = {"products": [{"id": i, "price": 100 - i} for i in range(5)]}


def test_lazy_sort_by_field_matches_eager(force_tree_walker):
    expr = "products^(price).id"
    assert lazy_eval(expr, DECORRELATED) == eager_eval(expr, DECORRELATED)


def test_lazy_tuple_stream_matches_eager(force_tree_walker):
    # The tuple's focus can be a lazy dict.
    expr = "products#$i.name"
    assert lazy_eval(expr, PRODUCTS) == eager_eval(expr, PRODUCTS)


@pytest.mark.parametrize("reverse", [False, True])
def test_tuple_like_keys_cannot_supply_bindings(reverse):
    row = {"@": {"name": "inner"}, "__tuple__": True, "name": "outer", "$i": 99}
    if reverse:
        row = dict(reversed(row.items()))
    data = {"items": [row]}
    for evaluate in (lazy_eval, eager_eval):
        assert evaluate("items.($i)", data) is None
        assert evaluate('items#$i.{"name":name,"index":$i}', data) == {"name": "outer", "index": 0}
        assert evaluate("items#$i[__tuple__].name", data) == "outer"


def test_tuple_like_object_constructed_inside_indexed_path():
    result = lazy_eval('items#$i.{"@":name,"__tuple__":true}', {"items": [{"name": "outer"}]})
    assert result == {"@": "outer", "__tuple__": True}


@pytest.mark.parametrize(
    "expr",
    [
        "products.price",
        "$sum(products.price)",
        "products[price > 20].id",
        "products[0].name",
        "products.name[0]",  # stage on mapped field
    ],
)
def test_lazy_matches_eager_tree_walker(expr, force_tree_walker):
    assert lazy_eval(expr, PRODUCTS) == eager_eval(expr, PRODUCTS)


def test_lazy_two_step_var_field(force_tree_walker):
    expr = "($p := products; $p.price)"
    assert lazy_eval(expr, PRODUCTS) == eager_eval(expr, PRODUCTS)


def test_lazy_dynamic_key_lookup(force_tree_walker):
    # a path step over an object whose expression yields a string
    expr = 'products[0].("na" & "me")'
    assert lazy_eval(expr, PRODUCTS) == eager_eval(expr, PRODUCTS)


def test_lazy_missing_field_tree_walker(force_tree_walker):
    assert lazy_eval("products[0].nosuch", PRODUCTS) == eager_eval("products[0].nosuch", PRODUCTS)


# ── Task 5: whole-object consumers ──────────────────────────────────────

OBJ = {"a": 1, "b": {"c": 2}, "d": [1, 2]}


@pytest.fixture(params=["vm", "tree"])
def engine(request):
    jsonatapy._set_force_tree_walker(request.param == "tree")
    yield request.param
    jsonatapy._set_force_tree_walker(False)


@pytest.mark.parametrize(
    "expr,data",
    [
        ("$keys($)", OBJ),
        ("$spread($)", OBJ),
        ("$lookup($, 'a')", OBJ),
        ("$merge([$, {'e': 5}])", OBJ),
        ("$each($, function($v, $k) { $k })", OBJ),
        ("$sift($, function($v) { $v = 1 })", OBJ),
        ("$string($)", OBJ),
        ("$type($)", OBJ),
        ("$boolean($)", OBJ),
        ("$boolean($)", {}),  # empty dict → false
        ("$exists(b.c)", OBJ),
        ("'a' in $", OBJ),
        ("$ = {'a': 1, 'b': {'c': 2}, 'd': [1, 2]}", OBJ),  # deep equality lazy vs constructed
        ("$distinct([b, b, {'c': 2}])", OBJ),
        ("products^(price)", PRODUCTS),  # specialized sort comparator keys
        ("$sort(products, function($l, $r) { $l.price > $r.price })", PRODUCTS),
        ("$ ~> | b | {'c': 99} |", OBJ),  # transform operator
        (
            "products#$i.($i & ':' & name)",
            PRODUCTS,
        ),  # tuple stream (# index binding) over lazy elements
        # ── Task 6: whole-suite triage fixes ────────────────────────────
        # Wildcard/descendant steps over ARRAYS of lazy elements (e.g.
        # `Account.Order.Product.*`-shaped paths in the reference suite),
        # not just a single lazy object.
        ("products.*", PRODUCTS),  # wildcard mapped over lazy array elements
        ("**.name", PRODUCTS),  # descendant operator recursing through lazy elements
        ("$keys(products)", PRODUCTS),  # keys() collected across lazy array elements
        ("$lookup(products, 'name')", PRODUCTS),  # lookup() mapped over lazy array elements
        ("$spread(products)", PRODUCTS),  # spread() mapped over lazy array elements
        ("products.{'n': name, 'p': price}", PRODUCTS),  # object construction per lazy element
    ],
)
# NOTE: the `@` tuple-binding operator is NOT implemented in this codebase
# (deferred work) — do not add `@` expressions to these tests.
#
# NOTE: PRODUCTS' `price` field is already ascending in insertion order, so
# the "products^(price)" case above does not by itself discriminate a broken
# sort (a no-op sort coincidentally matches a correct ascending sort here) --
# same masking risk documented for the sort fix generally. The
# merge_sort_specialized/evaluate_sort_term fix is independently verified by
# test_lazy_sort_by_field_matches_eager below, which uses decorrelated data
# (price descending, id ascending) and was confirmed to fail without the fix.
def test_lazy_consumers_match_eager(expr, data, engine):
    assert lazy_eval(expr, data) == eager_eval(expr, data)


# ── Task 7: Pass-through identity, value fidelity, and lazy-error semantics ──


class TestPassThrough:
    def test_filter_returns_original_dict_objects(self):
        data = {"products": [{"id": 1, "big": list(range(100))}, {"id": 2}]}
        expr = jsonatapy.compile("products[id = 1]")
        result = expr.evaluate(data)
        assert result is data["products"][0]  # identity, not a copy

    def test_pass_through_preserves_int_fidelity(self):
        data = {"items": [{"n": 1}]}
        result = jsonatapy.compile("items[n = 1]").evaluate(data)
        assert result is data["items"][0]
        assert isinstance(result["n"], int)

    def test_mutation_visible_between_calls(self):
        data = {"a": 1}
        expr = jsonatapy.compile("a")
        assert expr.evaluate(data) == 1
        data["a"] = 2
        assert expr.evaluate(data) == 2  # no implicit caching


class TestLazyErrors:
    BAD: ClassVar[dict] = {"good": 1, "bad": {1, 2, 3}}  # a set is not convertible
    # An unconvertible value nested one level inside a lazy dict -- reachable
    # only once something (concat, equality, `in`, ...) forces materialization
    # of `x` as a whole, unlike BAD above where the bad value is a top-level
    # field.
    BAD_NESTED: ClassVar[dict] = {"x": {"s": {1, 2, 3}}}

    def test_untouched_bad_field_succeeds(self):
        assert jsonatapy.compile("good").evaluate(self.BAD) == 1

    def test_touched_bad_field_raises_typeerror(self):
        with pytest.raises(TypeError):
            jsonatapy.compile("bad").evaluate(self.BAD)

    def test_later_field_error_precedes_projection_length_error(self):
        data = {"items": [{"bad": 1}, {"bad": 2}, self.BAD]}
        with pytest.raises(TypeError):
            jsonatapy.compile("items.bad").evaluate(data, max_sequence_length=1)

    def test_materializing_bad_object_raises_typeerror(self):
        with pytest.raises(TypeError):
            jsonatapy.compile("$keys($)").evaluate(self.BAD)

    def test_concat_swallowed_conversion_error_raises_typeerror(self, engine):
        # Regression: `x & ''` used to stringify a nested conversion failure
        # to the literal string "null" instead of raising. $string(x) on the
        # same data already raised correctly (dispatch normalization); `x & ''`
        # must behave identically.
        with pytest.raises(TypeError):
            jsonatapy.compile("$string(x)").evaluate(self.BAD_NESTED)
        with pytest.raises(TypeError):
            jsonatapy.compile("x & ''").evaluate(self.BAD_NESTED)

    def test_equality_swallowed_conversion_error_raises_typeerror(self, engine):
        # Regression: `=`/`!=` used to swallow a nested conversion failure and
        # silently return False/True instead of raising.
        with pytest.raises(TypeError):
            jsonatapy.compile("x = {'s': 1}").evaluate(self.BAD_NESTED)
        with pytest.raises(TypeError):
            jsonatapy.compile("x != {'s': 1}").evaluate(self.BAD_NESTED)

    def test_in_operator_needs_no_conversion(self, engine):
        # This used to assert that `in` surfaces a lazy conversion error, which
        # was right while `in` compared with deep equality: reaching the answer
        # meant reading the values, so a failure to read had to be raised rather
        # than silently reported as "not a member".
        #
        # `in` now matches jsonata-js, which compares with `===` -- primitives
        # by value, composites by identity. Distinct objects are never members
        # however similar their contents, so the answer is reachable without
        # converting anything and False is correct rather than swallowed.
        # Verified against jsonata-js: both of these are false there. (#102)
        assert jsonatapy.compile("x in [{'s': 1}]").evaluate(self.BAD_NESTED) is False
        data = {"items": [{"s": {1, 2, 3}}], "one": {"s": 1}}
        assert jsonatapy.compile("one in items").evaluate(data) is False

        # The invariant still holds for operators that must read the values.
        with pytest.raises(TypeError):
            jsonatapy.compile("x = {'s': 1}").evaluate(self.BAD_NESTED)

    def test_builtin_by_reference_swallowed_conversion_error_raises_typeerror(self, engine):
        # Regression: a builtin passed BY REFERENCE to a HOF (`$map(items, $string)`)
        # dispatches through `call_builtin_with_values`, a separate code path from
        # the inline `$string(...)` call above -- it had its own unnormalized direct
        # `functions::string::string(arg, ...)` call and needed the same fix.
        data = {"items": [{"s": {1, 2, 3}}]}
        with pytest.raises(TypeError):
            jsonatapy.compile("$map(items, $string)").evaluate(data)

    def test_concat_and_equality_on_convertible_lazy_values_still_work(self, engine):
        # Control: legitimate (convertible) lazy values must keep comparing
        # and stringifying identically after the normalize-before-compare
        # fix -- this must not regress into raising or into a proxy/wrapper
        # leaking through instead of a real comparison/string result.
        data = {"x": {"s": 1}, "y": {"s": 1}}
        assert jsonatapy.compile("x = y").evaluate(data) is True
        assert jsonatapy.compile("x != y").evaluate(data) is False
        assert jsonatapy.compile("'a' & $string(x)").evaluate(data) == 'a{"s":1}'

    def test_distinct_swallowed_conversion_error_raises_typeerror(self, engine):
        # Regression: $distinct compared elements via values_equal, whose lazy
        # arms return False (not-equal) on conversion failure by design (see
        # its doc comment) -- two references to the SAME unconvertible value
        # therefore both survived dedup instead of raising. Confirmed by
        # reverting the fix: pre-fix `$count($distinct([x, x]))` returned `2`
        # instead of raising.
        data = {"x": {"s": {1, 2, 3}}}
        with pytest.raises(TypeError):
            jsonatapy.compile("$distinct([x, x])").evaluate(data)

    def test_distinct_on_convertible_lazy_values_still_dedupes(self, engine):
        # Control: two references to the SAME convertible lazy dict must still
        # collapse to one element -- the fix must not turn every lazy element
        # into "always distinct" nor break legitimate dedup.
        data = {"b": {"s": 1}}
        assert jsonatapy.compile("$count($distinct([b, b]))").evaluate(data) == 1

    def test_builtin_by_reference_second_arg_swallowed_conversion_error_raises_typeerror(
        self, engine
    ):
        # Regression: `call_builtin_with_values` only normalized `values[0]`.
        # `$f := $append; $f(...)` binds `$f` to a `Builtin` reference and
        # dispatches through `call_builtin_with_values` (confirmed by
        # reverting the fix, see below); `append`'s own match arm reads
        # `values[0]`/`values[1]` directly (bypassing even the normalized
        # `arg` local used for the first argument by every other branch), so
        # a lazy, unconvertible SECOND argument reached it unnormalized and
        # was silently pushed into the result array instead of raising.
        # Confirmed by reverting the fix: pre-fix this returned
        # `[{'a': 1}, {'s': {1, 2, 3}}]` instead of raising.
        data = {"x": {"s": {1, 2, 3}}}
        with pytest.raises(TypeError):
            jsonatapy.compile("($f := $append; $f({'a':1}, x))").evaluate(data)

    def test_builtin_by_reference_second_arg_convertible_matches_eager(self, engine):
        # Control: a convertible lazy second argument to the same
        # by-reference dispatch must still work and match the eager
        # reference result after the blanket normalization.
        data = {"x": {"s": 1}}
        expr = "($f := $append; $f({'a':1}, x))"
        assert lazy_eval(expr, data) == eager_eval(expr, data)
