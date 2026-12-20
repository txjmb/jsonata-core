# jsonata-core

Query and transform JSON with [JSONata](https://docs.jsonata.org/) in Rust, Python,
the terminal or a C application. The Rust engine runs without a JavaScript runtime.

[![Test Suite](https://github.com/txjmb/jsonata-core/actions/workflows/test.yml/badge.svg)](https://github.com/txjmb/jsonata-core/actions/workflows/test.yml)
[![Code Quality](https://github.com/txjmb/jsonata-core/actions/workflows/lint.yml/badge.svg)](https://github.com/txjmb/jsonata-core/actions/workflows/lint.yml)
[![Crates.io](https://img.shields.io/crates/v/jsonata-core.svg)](https://crates.io/crates/jsonata-core)
[![PyPI version](https://badge.fury.io/py/jsonatapy.svg)](https://pypi.org/project/jsonatapy/)
[![JSONata conformance](https://img.shields.io/badge/JSONata%20conformance-2020%2F2020-brightgreen.svg)](https://github.com/jsonata-js/jsonata/tree/master/test/test-suite)

| Interface | Installation | Guide |
| --- | --- | --- |
| Browser | [Open the playground](https://txjmb.github.io/jsonata-core/playground/) | Try `$sum([2, 3])` and select **Explain** |
| [Python](#python-quick-start) | `pip install jsonatapy` | [Python API](https://github.com/txjmb/jsonata-core/blob/main/docs/api.md) |
| [Rust](#rust-quick-start) | `cargo add jsonata-core` | [Rust API](https://docs.rs/jsonata-core) |
| [Command line](#command-line-quick-start) | `pip install jsonatapy` or `cargo install jsonata-core --features cli` | [CLI flags and exit codes](https://github.com/txjmb/jsonata-core/blob/main/docs/cli.md) |
| [C and C++](#c-api) | `cargo build --release --features capi` from a checkout | [C API](https://github.com/txjmb/jsonata-core/blob/main/bindings/c/README.md) |

## Python quick start

For one query, use `jsonatapy.evaluate`. Compile the expression once to reuse it
across documents. If the input stays the same, `JsonataData` lets you reuse
the converted data too.

```python
import jsonatapy

data = {"orders": [{"price": 150}, {"price": 50}]}
assert jsonatapy.evaluate("orders.price", data) == [150, 50]

expr = jsonatapy.compile("$sum(orders[price > 100].price)")
assert expr.evaluate(data) == 150
prepared = jsonatapy.JsonataData(data)
assert expr.evaluate_with_data(prepared) == 150
```

See [installation and supported platforms](https://github.com/txjmb/jsonata-core/blob/main/docs/installation.md)
and [more examples](https://github.com/txjmb/jsonata-core/blob/main/docs/usage.md).

## Rust quick start

If you prefer editing `Cargo.toml` to running `cargo add`, choose one of the dependency blocks below.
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

## Command-line quick start

Pipe JSON to `jsonatapy` (Python) or `jsonata` (Rust). Both accept the same flags.
In a POSIX shell, single quotes keep `$` in the expression intact.

```bash
echo '{"orders":[{"price":150},{"price":50}]}' | jsonatapy '$sum(orders[price > 100].price)'
# 150
```

## C API

The engine exposes a C ABI with JSON text input and output, usable
from C, C++, or any language with C interop. This program prints `5`.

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
[`bindings/c/jsonata.h`](https://github.com/txjmb/jsonata-core/blob/main/bindings/c/jsonata.h). See the
[C API guide](https://github.com/txjmb/jsonata-core/blob/main/bindings/c/README.md) for linking (gcc/clang, Makefile,
CMake), the memory/threading contract, and error handling.

## Performance

Compare [benchmarks by workload](https://github.com/txjmb/jsonata-core/blob/main/docs/performance.md) and
[choose an evaluation method](https://github.com/txjmb/jsonata-core/blob/main/docs/optimization-tips.md) for your data.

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

## Compatibility and project history

This project began as a Rust port of [jsonata-js](https://github.com/jsonata-js/jsonata)
to bring synchronous JSONata evaluation to Python through PyO3. Much of the
implementation was developed with Claude Code and human oversight. We thank
the upstream maintainers for the language, reference engine and conformance suite.

Major and minor versions track the upstream JSONata release line. Patch numbers
are independent. See [compatibility](https://github.com/txjmb/jsonata-core/blob/main/docs/compatibility.md) and the
[changelog](https://github.com/txjmb/jsonata-core/blob/main/CHANGELOG.md) for details.

## Contributing

[Build and test from source](https://github.com/txjmb/jsonata-core/blob/main/docs/development/building.md),
[read the contribution guide](https://github.com/txjmb/jsonata-core/blob/main/docs/development/contributing.md)
or [report an issue](https://github.com/txjmb/jsonata-core/issues).

## License

[MIT](https://github.com/txjmb/jsonata-core/blob/main/LICENSE). The upstream jsonata-js project also uses the MIT license.
