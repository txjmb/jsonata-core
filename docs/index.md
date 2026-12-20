# jsonata-core and jsonatapy

JSONata lets you select, reshape and aggregate JSON in one expression.
The same Rust engine runs in Python, Rust, C, the command line and the browser.

## Try a query

Paste this document into the [playground](https://txjmb.github.io/jsonata-core/playground/).

```json
{"orders": [{"price": 150}, {"price": 50}, {"price": 120}]}
```

Run `$sum(orders[price > 100].price)` to get **270**. Select **Explain** to
see how the filter keeps two orders, the path extracts their prices and
`$sum` adds them.

## Choose an interface

| I want to… | Start here | Details |
| --- | --- | --- |
| Query Python objects | [Install jsonatapy](installation.md) | [Quick start](usage.md) · [API](api.md) |
| Embed the engine in Rust | [Add the crate](rust-crate.md) | [Rust API](https://docs.rs/jsonata-core/) |
| Process files or standard input | [Install a CLI](cli.md#installation) | [Flags](cli.md#flags) |
| Call from C or C++ | [Build and link the library](https://github.com/txjmb/jsonata-core/blob/main/bindings/c/README.md) | [Header](https://github.com/txjmb/jsonata-core/blob/main/bindings/c/jsonata.h) |

## Explore further

- Learn the [JSONata language](jsonata-language.md) or adapt a [worked example](examples.md).
- Compare [evaluation methods](optimization-tips.md) and [benchmark results](performance.md).
- Check [compatibility and known differences](compatibility.md). The pinned suite has
  **2020/2020** JSONata reference tests passing.
- [Build from source](development/building.md) or [contribute](development/contributing.md).

[![Playground showing input, a query, its result and an explanation](assets/playground.png)](https://txjmb.github.io/jsonata-core/playground/)
