# jsonata-core

Query and transform JSON with [JSONata](https://docs.jsonata.org/) in Rust, Python,
the terminal or a C application. The Rust engine runs without a JavaScript runtime.

[![Test Suite](https://github.com/txjmb/jsonata-core/actions/workflows/test.yml/badge.svg)](https://github.com/txjmb/jsonata-core/actions/workflows/test.yml)
[![Code Quality](https://github.com/txjmb/jsonata-core/actions/workflows/lint.yml/badge.svg)](https://github.com/txjmb/jsonata-core/actions/workflows/lint.yml)
[![Docs](https://img.shields.io/badge/docs-online-blue.svg)](https://txjmb.github.io/jsonata-core/)
[![Crates.io](https://img.shields.io/crates/v/jsonata-core.svg)](https://crates.io/crates/jsonata-core)
[![PyPI version](https://badge.fury.io/py/jsonatapy.svg)](https://pypi.org/project/jsonatapy/)
[![JSONata conformance](https://img.shields.io/badge/JSONata%20conformance-2020%2F2020-brightgreen.svg)](https://github.com/jsonata-js/jsonata/tree/master/test/test-suite)
[![GitHub stars](https://img.shields.io/github/stars/txjmb/jsonata-core?style=social)](https://github.com/txjmb/jsonata-core)

[![jsonatapy Downloads Last Month](https://assets.piptrends.com/get-last-month-downloads-badge/jsonatapy.svg 'jsonatapy Downloads Last Month by pip Trends')](https://piptrends.com/package/jsonatapy)
[![jsonatapy Downloads Last Week](https://assets.piptrends.com/get-last-week-downloads-badge/jsonatapy.svg 'jsonatapy Downloads Last Week by pip Trends')](https://piptrends.com/package/jsonatapy)
[![jsonatapy Average Daily Downloads](https://assets.piptrends.com/get-average-downloads-badge/jsonatapy.svg 'jsonatapy Average Daily Downloads by pip Trends')](https://piptrends.com/package/jsonatapy)
[![Crates.io downloads](https://shieldcn.dev/crates/d/jsonata-core.svg)](https://crates.io/crates/jsonata-core)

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
jsonata-core = "2.3.5"
```

To disable SIMD, use this dependency block instead.

```toml
[dependencies]
jsonata-core = { version = "2.3.5", default-features = false }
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
         alt="Microseconds per evaluation on 100 products. The geometric mean of jsonata-js time divided by jsonatapy time is 13.2 across 5 queries."
         src="https://raw.githubusercontent.com/txjmb/jsonata-core/main/docs/assets/realistic-workload-light.svg">
  </picture>
</a>

*Open the chart for iteration counts, measurement conditions and the
jsonata-python and jsonata-rs comparisons.*
<!-- END generated performance chart -->

## Compatibility and project history

This project began as a Rust port of [jsonata-js](https://github.com/jsonata-js/jsonata)
to bring synchronous JSONata evaluation to Python through PyO3. Much of the
implementation was developed with Claude Code and human oversight.

Many, many thanks to the incredible work of all the maintainers of the [JSONata](https://github.com/jsonata-js/jsonata)
reference library. JSONata is a very powerful, well-designed, expressive and useful language
that has made an impact on many projects. This project leverages their outstanding work to
extend that capability to Python and Rust and would not be possible without that project.
The implementation in Rust was strongly influenced by their implementation.
The 1600+ (2020/2020 passing for last build of this project) tests they created
provided the scaffolding and validation for all of this project. This project
will continue to follow and be a derivative of the reference project as the
JSONata reference library evolves.

Major and minor versions track the upstream JSONata release line. Patch numbers
are independent. See [compatibility](https://github.com/txjmb/jsonata-core/blob/main/docs/compatibility.md) and the
[changelog](https://github.com/txjmb/jsonata-core/blob/main/CHANGELOG.md) for details.

## Contributing

[Build and test from source](https://github.com/txjmb/jsonata-core/blob/main/docs/development/building.md),
[read the contribution guide](https://github.com/txjmb/jsonata-core/blob/main/docs/development/contributing.md)
or [report an issue](https://github.com/txjmb/jsonata-core/issues).

## License

[MIT](https://github.com/txjmb/jsonata-core/blob/main/LICENSE). The upstream jsonata-js project also uses the MIT license.
