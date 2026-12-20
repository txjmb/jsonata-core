# Python quick start

[Install jsonatapy](installation.md) and run these examples in order.

## Query a document

```python
import jsonatapy

data = {"products": [
    {"name": "Laptop", "price": 1200},
    {"name": "Mouse", "price": 25},
    {"name": "Keyboard", "price": 75},
]}

assert jsonatapy.evaluate("products[0].name", data) == "Laptop"
assert jsonatapy.evaluate("products[[1..2]].name", data) == ["Mouse", "Keyboard"]
assert jsonatapy.evaluate("$sum(products.price)", data) == 1300
```

Indexes start at zero. In `[[1..2]]`, the inner brackets build a list of
indexes, including both endpoints. The outer brackets select those positions.

## Filter and reuse a query

Compile a query once when only the input or threshold changes. Bind
`$minimum` with the Python key `"minimum"`. JSONata returns a list for
multiple matches, the value itself for one, and undefined for none.
Python receives `None` for undefined and for JSON null.

```python
names = jsonatapy.compile("products[price > $minimum].name")
assert names.evaluate(data, {"minimum": 50}) == ["Laptop", "Keyboard"]
assert names.evaluate(data, {"minimum": 100}) == "Laptop"
assert names.evaluate(data, {"minimum": 1500}) is None
```

Wrap the whole path in brackets when the caller always expects a list.

```python
as_list = jsonatapy.compile("[products[price > $minimum].name]")
assert as_list.evaluate(data, {"minimum": 100}) == ["Laptop"]
assert as_list.evaluate(data, {"minimum": 1500}) == []
```

## Transform each match

The dot before the object constructor evaluates it once per matching product.
The outer brackets preserve the array shape.

```python
query = '[products[price > 50].{"item": name, "cost": price}]'
assert jsonatapy.evaluate(query, data) == [
    {"item": "Laptop", "cost": 1200},
    {"item": "Keyboard", "cost": 75},
]
```

See [worked examples](examples.md) for grouping, string operations and
higher-order functions. For missing results in JSON text, see
`evaluate_json_or_none` in the [Python API](api.md#jsonataexpression-class).

## Error handling

Catch `ValueError` for parse or evaluation errors. A valid query with no
matches succeeds. See [error codes and examples](error-handling.md).

## Guardrails

jsonatapy accepts three optional keyword arguments, on `compile()`/`JsonataExpression.compile()`
(as defaults) and on every `evaluate*()` call (as a per-call override), to protect against
runaway or adversarial expressions. All three default to `None` (unlimited), matching prior
behavior exactly when unspecified.

- `timeout` is a cooperative evaluation deadline in milliseconds (`D1012`).
  Parsing and initial bytecode generation happen outside that deadline.
  A blocking host function must return before the evaluator can check again.
- `max_stack_depth` bounds nested evaluations, including leaves (`D1011`).
  An untaken conditional branch consumes no depth. Path steps count fewer
  levels than in jsonata-js, so `a.b` passes a limit of 1 where jsonata-js
  needs 2. Under a limit below the built-in backstop, the bytecode VM and
  compiled callbacks run only where the expression is too shallow to reach
  the limit; deeper expressions use the tree-walker, which can be slower.
- `max_sequence_length` bounds query sequences and array appends (`D2015`).
  With a limit of 2, `[1,2,3]` fails. An explicitly nested array is pushed
  directly, so `[1,2,[3]]` succeeds. A later append counts all prior elements,
  so `[[1],[2],3]` fails. This option does not bound total memory.

```python
import jsonatapy

# Set defaults at compile time...
expr = jsonatapy.compile("$sum(items.price)", timeout=1000, max_sequence_length=100_000)

# ...or override per call
result = expr.evaluate({"items": [{"price": 5}]}, timeout=5000)

# A non-terminating expression is stopped instead of hanging forever
try:
    jsonatapy.evaluate(
        "($inf := function(){$inf()}; $inf())",
        None,
        timeout=100,
    )
except ValueError as e:
    print(e)
    # D1012: Evaluation timeout after 100 milliseconds. Check for infinite loop
```

See [Error Handling](error-handling.md#guardrail-errors) for the full list of guardrail error codes.

## Reuse inputs

`evaluate(dict)` converts data lazily. An unmodified subtree in the result
can refer to an original Python object. Use `copy.deepcopy(result)` before
mutating it if you need an independent copy.

See [optimization tips](optimization-tips.md) to choose between Python
objects, JSON text and reusable data handles.
