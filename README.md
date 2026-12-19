# jsonata-core (rust) + jsonatapy + jsonata C-ABI library + jsonata cli

### ▶ [Try JSONata in your browser: the jsonata-core playground](https://txjmb.github.io/jsonata-core/playground/)

[![Open the JSONata playground](https://img.shields.io/badge/JSONata%20playground-try%20it%20online-c2410c?style=for-the-badge)](https://txjmb.github.io/jsonata-core/playground/)

<a href="https://txjmb.github.io/jsonata-core/playground/"><img width="880" alt="The jsonata-core JSONata playground: paste JSON, write an expression, and see the result, a step-by-step explanation and a benchmark against jsonata-js, all in the browser" src="https://raw.githubusercontent.com/txjmb/jsonata-core/main/docs/assets/playground.png"></a>

An online JSONata tester that runs this engine compiled to WebAssembly: results as you type, syntax highlighting,
a step-by-step **Explain** view, error codes that match jsonatapy and jsonata-core, a live benchmark against
jsonata-js, version pickers, and shareable links. Nothing you type leaves the page.

#### Pypi stats
[![jsonatapy Downloads Last Month](https://assets.piptrends.com/get-last-month-downloads-badge/jsonatapy.svg 'jsonatapy Downloads Last Month by pip Trends')](https://piptrends.com/package/jsonatapy) [![jsonatapy Downloads Last Week](https://assets.piptrends.com/get-last-week-downloads-badge/jsonatapy.svg 'jsonatapy Downloads Last Week by pip Trends')](https://piptrends.com/package/jsonatapy) [![jsonatapy Average Daily Downloads](https://assets.piptrends.com/get-average-downloads-badge/jsonatapy.svg 'jsonatapy Average Daily Downloads by pip Trends')](https://piptrends.com/package/jsonatapy)

#### Crates.io stats
[![downloads](https://shieldcn.dev/crates/d/jsonata-core.svg)](https://crates.io/crates/jsonata-core)

[![Test Suite](https://github.com/txjmb/jsonata-core/actions/workflows/test.yml/badge.svg)](https://github.com/txjmb/jsonata-core/actions/workflows/test.yml)
[![Code Quality](https://github.com/txjmb/jsonata-core/actions/workflows/lint.yml/badge.svg)](https://github.com/txjmb/jsonata-core/actions/workflows/lint.yml)
[![Security](https://github.com/txjmb/jsonata-core/actions/workflows/security.yml/badge.svg)](https://github.com/txjmb/jsonata-core/actions/workflows/security.yml)

[![Crates.io](https://img.shields.io/crates/v/jsonata-core.svg)](https://crates.io/crates/jsonata-core)
[![PyPI version](https://badge.fury.io/py/jsonatapy.svg)](https://pypi.org/project/jsonatapy/)
[![Python versions](https://img.shields.io/pypi/pyversions/jsonatapy.svg)](https://pypi.org/project/jsonatapy/)
[![docs.rs](https://img.shields.io/docsrs/jsonata-core.svg)](https://docs.rs/jsonata-core)
[![Docs](https://img.shields.io/badge/docs-online-blue.svg)](https://txjmb.github.io/jsonata-core)
[![JSONata conformance](https://img.shields.io/badge/JSONata%20conformance-2020%2F2020-brightgreen.svg)](https://github.com/jsonata-js/jsonata/tree/master/test/test-suite)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

<!-- BEGIN generated performance chart -->
<!-- Regenerated from the latest benchmark run by
     benchmarks/python/generate_readme_chart.py. Do not hand-edit this block
     or the SVGs it points at; edit the generator instead. -->
<a href="https://txjmb.github.io/jsonata-core/stable/performance/">
  <picture>
    <source media="(prefers-color-scheme: dark)"
            srcset="https://raw.githubusercontent.com/txjmb/jsonata-core/main/docs/assets/realistic-workload-dark.svg">
    <img width="880"
         alt="Realistic-workload benchmark on a 100-product dataset, lower is better: jsonatapy is 7.9x faster than the jsonata-js reference on the geometric mean of 5 e-commerce queries, and the pure-Rust jsonata-core engine is faster still."
         src="https://raw.githubusercontent.com/txjmb/jsonata-core/main/docs/assets/realistic-workload-light.svg">
  </picture>
</a>

*Click the chart for the full category-by-category tables, including jsonata-python
and jsonata-rs, which are left off the chart because at 68 ms–9 s they would
flatten everything else into a sliver.*
<!-- END generated performance chart -->

High-performance [JSONata](https://jsonata.org/) implementation in Rust, with Python binding and C ABI/library.  If you use this library, please [add a GitHub star](https://github.com/txjmb/jsonata-core)!

**Try it in your browser:** the [jsonata-core playground](https://txjmb.github.io/jsonata-core/playground/) (see the top of this page). To run it locally, `python3 playground/dev.py` (see [`playground/`](playground/README.md)).

Much of this project was built using Claude Code with significant human oversight. There was no performant
JSONata implementation in Python, so the goal was to port JSONata to Rust (with a PyO3 wrapper
for Python) and see how fast it could go. The answer: faster than V8 for most expression
workloads, and faster than the next pure-Rust implementation.  The rust versions are published on crates.io, and the python wheels on pypi.  There is also a command-line binary and Python command-line available (works great with uvx) for use in scripting.  The Python library is also usable in a command-line fashion, and a C-compatible library is available for those who want to easily use jsonata in C/C++.

Many, many thanks to the incredible work of all the maintainers of the [JSONata](https://github.com/jsonata-js/jsonata) reference library.  JSONata is a very powerful, well-designed, expressive and useful language that has made an impact on many projects.  This project leverages their outstanding work to extend that capability to Python and Rust and would not be possible without that project.  The implementation in Rust was strongly influenced by their implementation.  The 1600+ (2020/2020 passing for last build of this project) tests they created provided the scaffolding and validation for all of this project.  This project will continue to follow and be a derivative of the reference project as the JSONata reference library evolves.

Release versions will follow the reference jsonata-js project major and minor release numbers, but not necessarily patches.  This will make it easier for adopters of this library to understand each release's JSONata API compatibility.  As an example, 2.2.8 should be compliant with 2.2.x jsonata-js tests, but may have fixes specific to this library.  If a patch release for jsonata-js is relevant for this project, it will be included in a patch release that may or may not follow the patch numbers of the upstream project.  "Major" versions of this library that don't include any updates to follow jsonata-js conformance will be "named" in release notes/changelog.

This project currently chooses not to implement async at this time, because it has limited value for most of the most common use-cases and the overhead of the async functionality would slow down synchronous use cases.  We focused on sync performance instead.

---

## Two packages, one implementation

| | **jsonata-core** | **jsonatapy** |
|---|---|---|
| Language | Rust | Python |
| Published on | [crates.io](https://crates.io/crates/jsonata-core) | [PyPI](https://pypi.org/project/jsonatapy/) |
| Install | `cargo add jsonata-core` | `pip install jsonatapy` |
| Use when | You're writing Rust | You're writing Python |

`jsonatapy` is a thin PyO3 wrapper around `jsonata-core`. Both live in this repo.

---

## Rust quick start

Use `Expression` to parse once and evaluate many documents. Use `Evaluator`
when working directly with an AST on the tree-walker.

```toml
[dependencies]
jsonata-core = "2.3.4"
```

To disable SIMD, use this dependency block instead.

```toml
[dependencies]
jsonata-core = { version = "2.3.4", default-features = false }
```

```rust
use jsonata_core::{value::JValue, Expression};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let expr = Expression::compile("$sum(orders[price > 100].price)")?;
    let data = JValue::from_json_str(r#"{"orders":[{"price":150},{"price":50}]}"#)?;
    assert_eq!(expr.evaluate(&data)?, JValue::Number(150.0));
    Ok(())
}
```

---

## Python quick start

```bash
pip install jsonatapy
```

```python
import jsonatapy

# One-off evaluation
result = jsonatapy.evaluate('"Hello, " & name', {"name": "World"})
print(result)  # "Hello, World"

# Compile once, evaluate many times
expr = jsonatapy.compile("$sum(orders.(quantity * price))")
data = {
    "orders": [
        {"product": "Laptop", "quantity": 2, "price": 1200},
        {"product": "Mouse",  "quantity": 5, "price": 25},
    ]
}
print(expr.evaluate(data))  # 2450

# Pre-convert data once for maximum throughput
prepared = jsonatapy.JsonataData(data)
print(expr.evaluate_with_data(prepared))  # 2450
```

Supports Python 3.11, 3.12, 3.13, 3.14, 3.15 on Linux, macOS (ARM64), and Windows.

---

## Command-line quick start

Both packages also ship a binary CLI and a Python-based CLI, `jq`-shaped, with an identical contract:

```bash
pip install jsonatapy
echo '{"orders":[{"product":"Laptop","price":1200}]}' | jsonatapy 'orders[price > 100].product'
# "Laptop"
```

See [CLI Reference](docs/cli.md) for the full flag/exit-code contract.

## C / C++ quick start

The engine exposes a C ABI with JSON text input and output, usable
from C, C++, or any language with C interop:

```c
#include <stdio.h>
#include "jsonata.h"

int main(void) {
    JsonataExpr *expr = jsonata_compile("$sum(items.price)");
    char *result = expr ? jsonata_evaluate(expr, "{\"items\":[{\"price\":2},{\"price\":3}]}") : NULL;
    char *error = jsonata_last_error_message();
    int status = error != NULL;
    if (error) fprintf(stderr, "%s\n", error);
    else puts(result ? result : "undefined");
    jsonata_free_string(error);
    jsonata_free_string(result);
    jsonata_free_expr(expr);
    return status;
}
```

Build with `cargo build --release --features capi` and include
[`bindings/c/jsonata.h`](bindings/c/jsonata.h). See the
[C API guide](bindings/c/README.md) for linking (gcc/clang, Makefile,
CMake), the memory/threading contract, and error handling.

---

## What is JSONata?

JSONata is a query and transformation language for JSON data:

- **Query** — `person.name`
- **Filter** — `products[price > 50]`
- **Transform** — `items.{"name": title, "cost": price}`
- **Aggregate** — `$sum(orders.total)`
- **Conditionals** — `price > 100 ? "expensive" : "affordable"`

See [official JSONata docs](https://docs.jsonata.org/) for the full language reference.

---

## Performance



`jsonata-core` passes **2020/2020** JSONata reference tests and is the fastest JSONata
implementation available in either Rust or Python:

- **~6x faster on average** than the JavaScript reference implementation (V8), across all
  benchmark categories — up to ~16x for complex transformations and string operations
- **~40x faster** than jsonata-rs (the next pure-Rust JSONata implementation) on pure-Rust
  Criterion benchmarks with no Python overhead on either side (`cargo bench`)
- **hundreds of times faster** than jsonata-python, even when it reuses its fastest
  (`Context`-based) repeated-evaluation path

For large array workloads, pre-convert data once with `jsonatapy.JsonataData` and reuse it
across queries — this avoids the Python↔Rust conversion cost that otherwise dominates:

```python
prepared = jsonatapy.JsonataData(data)
print(expr.evaluate_with_data(prepared))  # 2450
```

See [Performance docs](docs/performance.md) for the full category-by-category breakdown and
benchmark methodology.

---

## Features

- **2020/2020 JSONata reference tests passing**
- **Pure Rust core** — no JavaScript runtime, no Node.js dependency
- **Optional Python bindings** — PyO3/maturin, zero-copy where possible
- **Cross-platform** — Linux, macOS (ARM64), Windows; Python 3.11–3.15
- **SIMD-accelerated JSON parsing** — via `simd-json`, enabled by default (disable with `--no-default-features`)

---

## Documentation

- [Installation](docs/installation.md)
- [API Reference](docs/api.md)
- [Usage Guide](docs/usage.md)
- [CLI Reference](docs/cli.md)
- [Performance](docs/performance.md)
- [Optimization Tips](docs/optimization-tips.md)
- [Building from Source](docs/development/building.md)

---

## Building from source

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Clone
git clone https://github.com/txjmb/jsonata-core.git
cd jsonata-core

# Build and install Python extension
pip install maturin
maturin develop --release

# Run Python tests
pytest tests/python/ -v

# Run Rust benchmarks (no Python required)
cargo bench --no-default-features --features simd
```

---

## Community & feedback

- **Found a bug?** File a [GitHub issue](https://github.com/txjmb/jsonata-core/issues) to help us improve.
- **Enjoying jsonata-core?** [![Star us on GitHub](https://img.shields.io/badge/Star-us%20on%20GitHub-yellow?logo=github)](https://github.com/txjmb/jsonata-core) to show your support and help others discover the project.
- **Want to contribute?** Pull requests are welcome; [AGENTS.md](AGENTS.md) covers the build, tests and conventions.

---

## License

MIT — see [LICENSE](LICENSE).

This project implements the JSONata specification.
[jsonata-js](https://github.com/jsonata-js/jsonata) (the reference implementation) is also MIT licensed.
