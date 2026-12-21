#!/usr/bin/env python3
"""Compare two jsonatapy builds on the same machine, interleaved.

The PR benchmark job compares a PR against the last `main` run, which ran
on a different GitHub-hosted runner at a different time. Runner speed
alone moves every test by 15-50% in the same direction, so that check
can't tell a real regression from a slow machine. This script times two
builds in alternating rounds on one machine and reports each build's best
round alongside the median change across matched pairs.

Each build is an unpacked wheel directory (the one holding `jsonatapy/`).
Every round runs each build in its own subprocess, alternating which goes
first.

Usage:
    ab_compare.py [--rounds N] [--markdown] BASE_DIR HEAD_DIR
"""

import argparse
import json
import os
import statistics
import subprocess
import sys
import time

REGRESSION_THRESHOLD_PCT = 10
_UNCHECKED = object()  # None is the expected result for an empty projection.


def _aggregate_cases():
    """Time preconverted arrays at each size and include conversion at 10,000."""
    import jsonatapy

    for size in (100, 10_000):
        data = {"values": list(range(size))}
        handle = jsonatapy.JsonataData(data)
        iterations = min(5000, 500_000 // size)
        for name, expected in (
            ("sum", size * (size - 1) // 2),
            ("average", (size - 1) / 2),
            ("min", 0),
            ("max", size - 1),
        ):
            expr = jsonatapy.compile(f"${name}(values)")
            label = f"Numeric {name} ({size})"
            yield f"{label} handle", expr.evaluate_with_data, handle, iterations, expected
            if size == 10_000:
                yield f"{label} dict", expr.evaluate, data, iterations, expected


def _time(evaluate, data, iterations):
    start = time.perf_counter()
    for _ in range(iterations):
        evaluate(data)
    return (time.perf_counter() - start) / iterations * 1e6


def _scaling_cases():
    """Check the exact result before timing each size and distribution."""
    yield "Distinct tiny", "$distinct(values)", {"values": [1, 2, 1]}, 3000, [1, 2]
    for size, iterations in [(100, 100), (1000, 10), (10_000, 1)]:
        values = list(range(size))
        yield (
            f"Distinct unique ({size})",
            "$distinct(values)",
            {"values": values},
            iterations,
            values,
        )
        repeated = {"values": [i % 5 for i in values]}
        yield (
            f"Distinct repeated ({size})",
            "$distinct(values)",
            repeated,
            iterations,
            list(range(5)),
        )

        yield (
            f"Sort with index binding ({size})",
            "products#$i^(>price).$i",
            {"products": [{"price": i} for i in values]},
            iterations,
            values[::-1],
        )
        for groups, label in [(1, "one group"), (size // 10, "many groups")]:
            products = [{"category": f"g{i % groups}"} for i in values]
            expected = {f"g{i}": values[i::groups] for i in range(groups)}
            yield (
                f"Index binding, {label} ({size})",
                "products#$i{category: $i}",
                {"products": products},
                iterations,
                expected,
            )


def _projection_cases():
    """Vary the number of matches without changing the number of input objects."""
    size = 10_000
    for percent in (0, 1, 10, 50, 100):
        products = [{"price": i} if i % 100 < percent else {} for i in range(size)]
        expected = [p["price"] for p in products if "price" in p]
        yield (
            f"Projection ({percent}% present)",
            "products.price",
            {"products": products},
            5,
            expected or None,
        )


def _callback_cases():
    values = list(range(1000))
    data = {"values": values}
    yield (
        "Indexed map",
        "$map(values, function($v, $i) { $v + $i })",
        data,
        25,
        [2 * v for v in values],
    )
    yield (
        "Indexed filter",
        "$filter(values, function($v, $i) { $i % 2 = 0 })",
        data,
        25,
        values[::2],
    )
    yield (
        "Reduce with initial value",
        "$reduce(values, function($acc, $v) { $acc + $v }, 1)",
        data,
        25,
        1 + sum(values),
    )
    yield (
        "Stored reducer without initial value",
        "($f := function($a,$v){$a + $v}; $reduce(values,$f))",
        data,
        25,
        sum(values),
    )
    yield (
        "Nested map with capture",
        "$map(values, function($x) { $map([1, 2], function($y) { $x + $y }) })",
        data,
        10,
        [[v + 1, v + 2] for v in values],
    )
    yield (
        "Nested reduce with capture",
        "$map(values, function($x) { $reduce([1,2], function($a,$v) { $a + $v + $x }, 0) })",
        data,
        10,
        [3 + 2 * v for v in values],
    )
    products = [
        {"id": i, "price": i % 97, "inStock": i % 3 == 0, "rating": (i % 5) + 1} for i in range(500)
    ]
    prod_data = {"products": products}
    yield (
        "Object map ($p.field)",
        "$map(products, function($p) { $p.price * 2 })",
        prod_data,
        25,
        [p["price"] * 2 for p in products],
    )
    yield (
        "Object filter ($p.field)",
        "$filter(products, function($p) { $p.price > 50 and $p.inStock }).id",
        prod_data,
        25,
        [p["id"] for p in products if p["price"] > 50 and p["inStock"]],
    )
    yield (
        "Object reduce ($p.field)",
        "$reduce(products, function($acc, $p) { $acc + $p.price }, 0)",
        prod_data,
        25,
        sum(p["price"] for p in products),
    )
    orders = [
        {"tax": 1 + (i % 3), "items": [{"price": j + 1} for j in range(5)]} for i in range(200)
    ]
    yield (
        "Nested object map ($o.field)",
        "$map(orders, function($o) { $map($o.items, function($it) { $it.price * $o.tax }) })",
        {"orders": orders},
        15,
        [[it["price"] * o["tax"] for it in o["items"]] for o in orders],
    )
    sort_products = products[:200]
    yield (
        "Custom sort comparator",
        "$sort(products, function($l, $r) { $l.price * $l.rating > $r.price * $r.rating }).id",
        {"products": sort_products},
        15,
        [p["id"] for p in sorted(sort_products, key=lambda p: p["price"] * p["rating"])],
    )


def _cases():
    products = [
        {
            "name": f"p{i}",
            "price": i % 97,
            "inStock": i % 3 == 0,
            "category": ["a", "b", "c"][i % 3],
            "vendor": {"name": f"v{i % 7}"},
            "rating": i % 5,
        }
        for i in range(100)
    ]
    shop = {"products": products}
    values_100 = {"values": list(range(100))}
    values_1000 = {"values": list(range(1000))}
    # (name, expression, data, iterations): the same kinds of expression as
    # the categories in benchmark.py, plus the path operators (%, #, @, ^).
    cases = [
        ("Simple Path", "user.name", {"user": {"name": "Alice", "age": 30}}, 5000),
        ("Deep Path (5 levels)", "a.b.c.d.e", {"a": {"b": {"c": {"d": {"e": 42}}}}}, 5000),
        ("Array Index Access", "values[50]", values_100, 3000),
        ("Arithmetic Expression", "price * quantity", {"price": 10.5, "quantity": 3}, 5000),
        ("Array Sum (100)", "$sum(values)", values_100, 2000),
        ("Array Sum (1000)", "$sum(values)", values_1000, 500),
        ("Array Mapping", "products.name", shop, 300),
        ("Array Filtering", "products[price > 50 and inStock].name", shop, 300),
        ("Object Construction", 'products.{"n": name, "p": price}', shop, 200),
        (
            "Filtered Object Construction",
            'products[price > 50 and inStock].{"name": name, "price": price, "vendor": vendor.name}',
            shop,
            200,
        ),
        ("Map step (.(expr))", "products.(price * 1.1)", shop, 300),
        ("Conditional", 'price > 50 ? "high" : "low"', {"price": 60}, 5000),
        ("String Uppercase", "$uppercase(user.name)", {"user": {"name": "alice"}}, 5000),
        ("String Concatenation", 'first & " " & last', {"first": "a", "last": "b"}, 5000),
        ("$map with lambda", "$map(values, function($v) { $v * 2 })", values_100, 300),
        ("$filter with lambda", "$filter(values, function($v) { $v % 2 = 0 })", values_100, 300),
        ("Group by", "products{category: $sum(price)}", shop, 200),
        ("Sort", "products^(>price).name", shop, 200),
        ("Parent (%)", "products.vendor[%.price > 50].name", shop, 100),
        ("Index bind (#)", "products#$i[$i < 5].name", shop, 200),
        ("Focus bind (@)", "products@$p[$p.inStock].$p.name", shop, 200),
        ("Top rated", "products[rating >= 4]^(>price)[[0..4]].name", shop, 300),
    ]
    for case in cases:
        yield (*case, _UNCHECKED)
    yield from _scaling_cases()
    yield from _projection_cases()
    yield from _callback_cases()


def run_child(iterations_scale: float) -> None:
    """Time every case once in this process; print JSON {name: us/iter}."""
    import jsonatapy

    out = {}
    # The untaken branch adds structure without adding runtime work. Compare
    # the same expression with and without a compile-time depth limit.
    source = "active ? 1 : (" + " + ".join(["price"] * 32) + ")"
    data = {"active": True}
    n = max(1, int(5000 * iterations_scale))

    # Bytecode is built lazily. Include parsing and the first evaluation
    # here, then time the same expression with cached bytecode below.
    def first_call(value):
        return jsonatapy.compile(source).evaluate(value)

    if first_call(data) != 1:
        sys.exit("unexpected first evaluation result")
    out["Conditional compile and first evaluation"] = _time(first_call, data, max(1, n // 10))

    for limit in (None, 1000):
        compiled = jsonatapy.compile(source, max_stack_depth=limit)
        if compiled.evaluate(data) != 1:
            sys.exit(f"unexpected conditional result with depth limit {limit}")
        start = time.perf_counter()
        for _ in range(n):
            compiled.evaluate(data)
        out[f"Conditional depth ({limit})"] = (time.perf_counter() - start) / n * 1e6

    for name, expression, data, iterations, expected in _cases():
        n = max(1, int(iterations * iterations_scale))
        compiled = jsonatapy.compile(expression)
        if expected is not _UNCHECKED and compiled.evaluate(data) != expected:
            sys.exit(f"unexpected benchmark result for {name}")
        for _ in range(max(5 if expected is _UNCHECKED else 1, n // 10)):
            compiled.evaluate(data)
        out[name] = _time(compiled.evaluate, data, n)
    for name, evaluate, data, iterations, expected in _aggregate_cases():
        n = max(1, int(iterations * iterations_scale))
        if evaluate(data) != expected:
            sys.exit(f"unexpected benchmark result for {name}")
        for _ in range(max(1, n // 10)):
            evaluate(data)
        out[name] = _time(evaluate, data, n)
    print(json.dumps(out))


def time_build(build_dir: str, scale: float) -> dict:
    env = dict(os.environ, PYTHONPATH=os.path.abspath(build_dir))
    result = subprocess.run(
        [sys.executable, os.path.abspath(__file__), "--child", "--scale", str(scale)],
        env=env,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        sys.exit(f"benchmark run failed for {build_dir}:\n{result.stderr}")
    return json.loads(result.stdout)


def main() -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("base", nargs="?")
    parser.add_argument("head", nargs="?")
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--scale", type=float, default=1.0, help="multiply every iteration count")
    parser.add_argument("--markdown", action="store_true")
    parser.add_argument("--child", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()

    if args.child:
        run_child(args.scale)
        return 0
    if not args.base or not args.head:
        parser.error("BASE_DIR and HEAD_DIR are required")
    if args.rounds < 2:
        parser.error("--rounds must be at least 2, so each build runs first once")

    samples: dict[str, dict[str, list[float]]] = {"base": {}, "head": {}}
    for round_no in range(args.rounds):
        order = [("base", args.base), ("head", args.head)]
        if round_no % 2:
            order.reverse()
        for label, build_dir in order:
            for name, us in time_build(build_dir, args.scale).items():
                samples[label].setdefault(name, []).append(us)
        print(f"round {round_no + 1}/{args.rounds} done", file=sys.stderr)

    rows = []
    regressions = 0
    for name in samples["base"]:
        base, head = samples["base"][name], samples["head"][name]
        base_us, head_us = min(base), min(head)
        change = statistics.median((h / b - 1) * 100 for b, h in zip(base, head, strict=True))
        flag = ""
        if change > REGRESSION_THRESHOLD_PCT:
            flag = "slower"
            regressions += 1
        elif change < -REGRESSION_THRESHOLD_PCT:
            flag = "faster"
        rows.append((name, base_us, head_us, change, flag))

    if args.markdown:
        print(f"Best of {args.rounds} interleaved rounds, microseconds per evaluation.")
        print("Change is the median of the paired percentage changes across rounds.\n")
        print("| Test | Best base | Best head | Paired change | |")
        print("|---|---:|---:|---:|---|")
        for name, base_us, head_us, change, flag in rows:
            print(f"| {name} | {base_us:.2f} | {head_us:.2f} | {change:+.1f}% | {flag} |")
        print(f"\n{regressions} test(s) more than {REGRESSION_THRESHOLD_PCT}% slower.")
    else:
        print(f"{'Test':24} {'base us':>10} {'head us':>10} {'paired change':>14}")
        for name, base_us, head_us, change, flag in rows:
            print(f"{name:24} {base_us:10.2f} {head_us:10.2f} {change:+13.1f}% {flag}")
        print(f"{regressions} test(s) more than {REGRESSION_THRESHOLD_PCT}% slower.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
