# Optimization tips

Start with the data format your application already uses. Measure the full
operation, including any conversions you add around evaluation.

## Choose an evaluation method

| Input and reuse | Python API | Work saved |
| --- | --- | --- |
| A single query on a Python object | `jsonatapy.evaluate(query, data)` | No separate setup |
| Same query, different objects | `expr = jsonatapy.compile(query)`, then `expr.evaluate(data)` | Repeated parsing of the expression |
| Same input, multiple queries | `expr.evaluate_with_data(handle)` | Repeated conversion of the input |
| JSON text in and out | `expr.evaluate_json(text)` | Building Python objects at the boundary |
| Prepared input, JSON text out | `expr.evaluate_data_to_json(handle)` | Converting the input again and building a Python result |

Use `evaluate_json_or_none` if a missing result must be distinguishable from
JSON null. See the [API reference](api.md#jsonataexpression-class) for details.

## Reuse an expression

Compile outside the loop. Supply changing values as bindings to avoid
building a new expression string for each record.

```python
import jsonatapy

documents = [{"price": 5}, {"price": 15}]
above = jsonatapy.compile("price > $minimum")
assert [above.evaluate(doc, {"minimum": 10}) for doc in documents] == [False, True]
```

Bindings and registered host functions use the tree-walker. When timing a
query, use the same bindings and functions as the application. In a thread
pool, [compile once per worker](api.md#thread-safety).

## Reuse an input

For one query on a large dictionary, lazy conversion can avoid reading
unneeded fields. For repeated queries on the same data, try paying the
conversion cost once. Rebuild the handle when the input changes.

```python
import jsonatapy

data = {"items": [{"price": 5}, {"price": 15}]}
handle = jsonatapy.JsonataData(data)
total = jsonatapy.compile("$sum(items.price)")
highest = jsonatapy.compile("$max(items.price)")
assert total.evaluate_with_data(handle) == 20
assert highest.evaluate_with_data(handle) == 15
```

If your source is already JSON text, use `JsonataData.from_json(text)`.
Serializing a dictionary solely to pass it to `evaluate_json` adds work.
For large streams of independent documents, process each document as it
arrives and release its handle when finished.

## Preserve the query's meaning

Filtering before sorting can reduce the number of records sorted **when
the requested result is limited to that subset**. To find the two cheapest
available products, filter by availability first. Sorting all products,
taking two and then filtering could return fewer than two available products.

```python
import jsonatapy

data = {"items": [
    {"price": 1, "available": False},
    {"price": 7, "available": True},
    {"price": 3, "available": True},
]}
query = "[items[available]^(<price)[[0..1]].price]"
assert jsonatapy.evaluate(query, data) == [3, 7]
```

When comparing alternatives, check empty inputs, single matches and missing
fields. A path can return a scalar while an array constructor returns a list.

## Measure your workload

This example compares repeated calls after setup. It checks that both paths
produce the same result and includes a warmup call for each. Replace the
sample data with representative input.

```python
from timeit import repeat
import jsonatapy

data = {"items": [{"price": i} for i in range(100)]}
prepared = jsonatapy.JsonataData(data)
expr = jsonatapy.compile("$sum(items.price)")
assert expr.evaluate(data) == expr.evaluate_with_data(prepared) == 4950

iterations = 1000
for label, method, value in [
    ("dict", expr.evaluate, data),
    ("handle", expr.evaluate_with_data, prepared),
]:
    times = repeat(lambda: method(value), repeat=5, number=iterations)
    print(f"{label} {min(times) * 1_000_000 / iterations:.2f} us per evaluation")
```

For one-off requests include compilation and handle construction in the
timed operation. Compare the [published measurements](performance.md)
only when their inputs and setup match your use case.
