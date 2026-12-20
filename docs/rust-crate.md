# jsonata-core (Rust crate)

`jsonata-core` is the pure Rust implementation of JSONata that powers `jsonatapy`.
It is published separately on [crates.io](https://crates.io/crates/jsonata-core) for
use in Rust projects that don't need Python bindings.

## Installation

In your Rust project, run `cargo add jsonata-core`. This enables SIMD parsing
by default. Use `cargo add jsonata-core --no-default-features` for a new
dependency without SIMD. See [Features](#features) for optional bindings.

## Quick start

Compile once with `Expression` and evaluate it against each input document.
The brackets around the path keep the result an array even for one match.

```rust
use jsonata_core::{value::JValue, Expression};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let expr = Expression::compile("[products[price > 100].name]")?;
    let data = JValue::from_json_str(r#"{"products":[
        {"name":"Laptop","price":1200},
        {"name":"Mouse","price":25}
    ]}"#)?;
    assert_eq!(expr.evaluate(&data)?.to_json_string()?, r#"["Laptop"]"#);
    Ok(())
}
```

## Public API

This is a curated overview of the most commonly used items. For the complete,
auto-generated API reference (every public item, with its full rustdoc
comments), see **[docs.rs/jsonata-core](https://docs.rs/jsonata-core)**.

### `Expression`

`Expression::compile` parses the source. On first evaluation the engine
tries to compile bytecode and caches the result. Expressions outside the VM's
supported subset use the tree-walker. Use `expr.ast()` to access the parsed
expression without parsing it again.

### `JValue`

Parse input with `JValue::from_json_str` and serialize results with
`to_json_string`. Check `is_undefined()` before serialization if you need to
distinguish a missing value from `JValue::Null`. Cloning an array, object or
string shares its reference-counted storage.

### `Evaluator` and `Context`

Use the tree-walker directly to bind variables or register host functions.
The evaluator maintains scope. Create a fresh one for each independent call.
This example binds `$threshold` using its name without the dollar sign.

```rust
use jsonata_core::{evaluator::Evaluator, parser, value::JValue};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ast = parser::parse("price > $threshold")?;
    let data = JValue::from_json_str(r#"{"price":150}"#)?;
    let mut evaluator = Evaluator::new();
    evaluator.bind("threshold".to_string(), JValue::Number(100.0));
    assert_eq!(evaluator.evaluate(&ast, &data)?, JValue::Bool(true));
    Ok(())
}
```

### Host (custom) functions

Register native Rust functions that an expression can call as `$name(...)` —
the equivalent of jsonata-js's `registerFunction`. This is how you expose
enrichment/lookup functions, host-owned formatting, or scoring logic to an
expression that is otherwise pure. Evaluation stays synchronous: a host function
that does I/O simply blocks (run evaluations across threads for concurrency).

Try the [host functions example](https://github.com/txjmb/jsonata-core/blob/main/examples/host_functions.rs)
with `cargo run --example host_functions` from the repository root.

Resolution and shadowing rules:

- A host function resolves **after** the expression's own `:=` bindings and
  language-defined functions, and **before** built-ins.
- `register_fn` **rejects a name that collides with a built-in**. To replace a
  built-in deliberately — e.g. a frozen `$now`/seeded `$random` for reproducible
  tests, or a disabled `$eval` for sandboxing — use `register_fn_override`.
- `register_fn_override` refuses to override a *compilable* built-in (those the
  compiled-expression fast path inlines — the `compilable` rows of
  `builtins::BUILTINS`); the impure built-ins that motivate overriding
  (`$now`, `$millis`, `$random`, `$eval`) are all overridable.
- Arguments arrive already evaluated. A host function that does I/O blocks;
  parallelise across threads (one `Evaluator` per thread).
- A host function that implements `HostFn` itself gets a `HostCtx`:
  `ctx.call_function(&f, &args)` calls a JSONata function it was passed (a lambda,
  a builtin, a regex), and `ctx.function_value(Rc::new(g))` makes a function value
  of `g` to return. `HostFn::arity` says how many of (value, index, array) a
  higher-order function such as `$map` passes it (every one, by default).

## Performance

The [benchmark report](performance.md) includes a pure Rust column for
precompiled expressions and pre-parsed data. Run `cargo bench` from the
repository root to measure the Criterion workloads locally.

## Untrusted inputs and guardrails

By default `EvaluatorOptions` leaves `timeout_ms`, `max_stack_depth`, and
`max_sequence_length` unbounded (`None`), and `MAX_EVAL_DEPTH` allows up to
30,000 nested calls on heap-grown stack segments. When evaluating untrusted
expressions or data, configure explicit limits via `Expression::compile_with_options`
or `Evaluator::with_options`. The deadline is cooperative and excludes parsing
and initial bytecode compilation. A blocking host function must return before
the next check. The following excerpt assumes a source string named `source`.

```rust
use jsonata_core::{Expression, evaluator::EvaluatorOptions};

let opts = EvaluatorOptions {
    timeout_ms: Some(1_000),
    max_stack_depth: Some(200),
    max_sequence_length: Some(100_000),
    cancel: None, // or Some(cancel_token) for cooperative cancellation
};
let expr = Expression::compile_with_options(source, opts)?;
```

## Features

| Feature | Default | Description |
|---------|---------|-------------|
| `simd` | yes | SIMD-accelerated JSON parsing via `simd-json` |
| `python` | no | PyO3 Python bindings (used by `jsonatapy`) |
| `cli` | no | Standalone `jsonata` CLI binary |
| `capi` | no | C ABI entry points (`bindings/c/jsonata.h`) |
| `mimalloc` | no | Use `mimalloc` as the global allocator (see note below) |

> **Note on the `mimalloc` feature for crates.io consumers:** Cargo's
> `[patch.crates-io]` does not propagate to downstream crates, so enabling
> `features = ["mimalloc"]` from crates.io currently pulls upstream
> `libmimalloc-sys 0.1.49` (mimalloc v3.3.2), which can crash on macOS next to
> other mimalloc v3 copies or after the first allocating thread exits (#298).
> Prebuilt `jsonatapy` wheels and sdists include the vendored mimalloc v3.4.5
> patch; downstream Rust crates should wait for an upstream `libmimalloc-sys`
> release bundling mimalloc >= 3.4.5 before enabling this feature.

## Compatibility

- Rust stable 1.88+ with or without default features
- Passes 2020/2020 JSONata 2.3.3 reference tests
- `!Send` — uses `Rc` internally; not safe to send across threads.
  For parallel workloads, create one `Evaluator` per thread.
