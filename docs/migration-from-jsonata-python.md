# Migrate from the Python jsonata wrapper

This guide covers the `jsonata` package that provides `transform` and
`Context`. If your application uses a different port, check its API before
applying these examples.

Install `jsonatapy` alongside the existing package so you can compare the
same inputs before switching.

```bash
python -m pip install jsonatapy
```

## Check a single query

Both APIs take the expression first. Use the same query and document on
each side, and assert the expected value as well as equality.

```python
import jsonata
import jsonatapy

data = {"orders": [{"quantity": 2, "price": 10}, {"quantity": 1, "price": 25}]}
query = "$sum(orders.(quantity * price))"
assert jsonata.transform(query, data) == jsonatapy.evaluate(query, data) == 45
```

## Migrate repeated evaluations

With the wrapper, a reusable `Context` accepts the expression text on each
call. With jsonatapy, compile each expression once and pass the documents
to the resulting object.

```python
import jsonata
import jsonatapy

documents = [{"items": [{"price": 5}]}, {"items": [{"price": 7}, {"price": 3}]}]
query = "$sum(items.price)"
context = jsonata.Context()
before = [context(query, doc) for doc in documents]

expr = jsonatapy.compile(query)
after = [expr.evaluate(doc) for doc in documents]
assert before == after == [5, 10]
```

In a threaded application, [compile once per worker](api.md#thread-safety).
For multiple queries against one input, consider a reusable
[JsonataData handle](api.md#jsonatadata-class).

## Check result shapes and errors

A path can return no matches, one value or a sequence. Test all three with
representative documents. Use brackets around the path when the caller
expects a list even for zero or one match.

```python
import jsonatapy

names = jsonatapy.compile("[items[price > $limit].name]")
data = {"items": [{"name": "A", "price": 50}, {"name": "B", "price": 100}]}
assert names.evaluate(data, {"limit": 100}) == []
assert names.evaluate(data, {"limit": 75}) == ["B"]
assert names.evaluate(data, {"limit": 25}) == ["A", "B"]
```

- Review handling of missing results. Python `None` can mean an undefined
  result or explicit null. Use `evaluate_json_or_none` with JSON text to
  preserve the distinction.
- Catch [parse and evaluation errors](error-handling.md) as `ValueError`.
  Include failing queries in your migration tests.
- Check [language compatibility](compatibility.md). jsonatapy passes **2020/2020** of the official JSONata reference test suite.
- Measure [your workload](optimization-tips.md) with equivalent inputs, setup
  and outputs. The [benchmark report](performance.md) lists the two Python
  implementations separately.
