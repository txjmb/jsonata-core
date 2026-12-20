# Migrate from jsonata-js

Start with the same expression and input. Compare the result shape, host
functions and errors before changing the query. See [compatibility](compatibility.md)
for the pinned reference version and differences outside the test suite.

## Evaluate a query with bindings

In JavaScript, `evaluate` returns a promise. These JavaScript examples use
ES modules with top-level `await`.

```javascript
import jsonata from "jsonata";

const data = {items: [{name: "Widget", price: 100}, {name: "Gadget", price: 50}]};
const expr = jsonata("[items[price > $threshold].name]");
console.log(await expr.evaluate(data, {threshold: 75})); // ["Widget"]
```

In Python, `evaluate` returns the result synchronously. The binding key omits
the dollar sign in both languages. The outer brackets preserve the list when
only one item matches.

```python
import jsonatapy

data = {"items": [{"name": "Widget", "price": 100}, {"name": "Gadget", "price": 50}]}
expr = jsonatapy.compile("[items[price > $threshold].name]")
assert expr.evaluate(data, {"threshold": 75}) == ["Widget"]
assert expr.evaluate(data, {"threshold": 100}) == []
```

For a single call use `jsonatapy.evaluate(query, data, bindings)`.
Reuse compiled expressions on the thread that created them. In a thread
pool, [compile once per worker](api.md#thread-safety).

## Register a host function

JavaScript accepts an optional JSONata signature on `registerFunction`.

```javascript
import jsonata from "jsonata";

const expr = jsonata("$label(name)");
expr.registerFunction("label", value => value.toUpperCase(), "<s:s>");
console.log(await expr.evaluate({name: "Widget"})); // WIDGET
```

Python's `register` accepts a name and a synchronous callable. If you rely on
signature checks, validate the arguments in the callable.

```python
import jsonatapy

def label(value):
    if not isinstance(value, str):
        raise ValueError("Expected a string")
    return value.upper()

expr = jsonatapy.compile("$label(name)")
expr.register("label", label)
assert expr.evaluate({"name": "Widget"}) == "WIDGET"
```

See the [Python API](api.md#jsonataexpression-class) for higher-order
functions, overriding built-ins and error propagation.

## Distinguish missing values from null

| JSONata | JavaScript | Python |
| --- | --- | --- |
| `null` | `null` | `None` |
| undefined | `undefined` | `None` |
| boolean | boolean | `bool` |
| number | number | `int` or `float` |
| string | string | `str` |
| array | Array | `list` |
| object | Object | `dict` |

Use `evaluate_json_or_none` when you need to preserve the distinction.
An explicit null returns JSON text. A missing field returns Python `None`.

```python
import jsonatapy

field = jsonatapy.compile("value")
assert field.evaluate_json_or_none('{"value": null}') == "null"
assert field.evaluate_json_or_none('{}') is None
```

## Handle errors and limits

Catch `ValueError` around compilation and evaluation. Check for JSONata
error codes where available. See [error handling](error-handling.md).

```python
import jsonatapy

try:
    expr = jsonatapy.compile("$sum(items.price)", timeout=5000)
    result = expr.evaluate({"items": [{"price": 5}]})
except ValueError as error:
    print(error)
```

`timeout` is a cooperative deadline in milliseconds. You can set defaults
when compiling and override them per call. Review the [limits on depth
and sequence length](usage.md#guardrails) before migrating.

## Compare performance

Reuse the compiled expression in both languages. Include data conversion
when the application needs it. See the [benchmark report](performance.md)
for timings by query and [optimization tips](optimization-tips.md) for
choosing between Python objects, prepared data and JSON text.
