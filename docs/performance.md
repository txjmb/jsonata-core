# Performance Benchmarks

jsonatapy is a high-performance Rust implementation of JSONata with Python bindings. This page presents benchmark comparisons against other JSONata implementations.

**These numbers come from a dedicated, self-hosted Mac Mini (Apple Silicon), not a shared cloud CI runner** — single-tenant physical hardware with no other workloads competing for CPU. This matters: single-sample measurements on a shared/virtualized runner were previously noisy enough that identical code, measured twice, swung -66% to +120%. Every number below is also the *minimum* of 5 independent measurement trials per test (not an average) — for CPU-bound microbenchmarks, interference can only make a run slower than the code's true achievable speed, never faster, so the minimum across repeated trials is the best available estimate of that true speed.

## Implementations Tested

| Implementation | Language | Version | Description |
|----------------|----------|---------|-------------|
| **jsonatapy** | Rust + Python | 2.3.2 | This project (compiled Rust extension via PyO3); data crosses the boundary as Python dicts |
| **jsonatapy** (JSON string I/O) | Rust + Python | 2.3.2 | Same library via `evaluate_json`: data crosses as JSON strings, parsed/serialized by serde per call |
| **jsonata-core** (pure Rust) | Rust | 2.3.2 | This project's engine measured as a Rust library — no Python at all, data pre-parsed, expression pre-compiled (criterion methodology, per table row) |
| **jsonata-js** | JavaScript | 2.3.3 | Reference implementation (Node.js v20.20.2) |
| **jsonata-python** | Python | unknown | Python wrapper embedding a JS engine (Duktape) |
| **jsonata-rs** | Rust | 0.3 | Third-party Rust implementation (Stedi's crate — not this project; CLI harness, no Python overhead) |

### Methodology: compile-once, evaluate-many

Every implementation below is measured the way a real caller who evaluates the same expression repeatedly would use it, not its slowest possible one-off call:

- **jsonatapy** — `jsonatapy.compile(expr)` once, then `.evaluate(data)` in the timed loop. No further reuse is available; the compiled bytecode is already cached on the expression object.
- **jsonata-core (pure Rust)** — `Expression::compile(expr)` once, input parsed to a `JValue` once, then `Expression::evaluate(&data)` in an in-process timed loop with warmup — the same methodology as the criterion suite (`benches/`), reported per table row. The gap between this column and the jsonatapy columns *is* the Python boundary cost; the engine is identical.
- **jsonata-js** — `jsonata(expr)` once, then `.evaluate(data)` in the timed loop. Same story: this is already the library's fastest repeated-call path.

- **jsonata-python** — uses its documented `Context` object (`ctx = jsonata.Context()`, then `ctx(expr, data)` in the loop) rather than the one-off `transform()` convenience function. `transform()` re-bootstraps an embedded Duktape engine — reloading the `jsonata.js` library into it — on every single call; reusing a `Context` keeps that engine warm and is the library's own documented path for repeated evaluation. It is *not* a true compile-once equivalent, since `Context.__call__` still re-parses the expression string on every call, so some of the remaining gap to jsonatapy/jsonata-js is real parsing cost this library doesn't let a caller amortize away.


Benchmarks run on 2026-12-08.

## Summary by Category

| Category | jsonatapy vs JS |
|----------|----------------|
| Simple Paths | **5.4x faster** |
| Array Operations | **3.8x faster** |
| Complex Transformations | **7.8x faster** |
| Deep Nesting | **3.3x faster** |
| String Operations | **6.7x faster** |
| Higher-Order Functions | **11.9x faster** |
| Realistic Workload | **9.5x faster** |

## Detailed Results

### Simple Paths

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Simple Path | tiny | 3.497 | 4.634 | 0.716 | 16.860 | 1834.412 | 60.489 | **4.8x faster** |
| Deep Path (5 levels) | tiny | 4.312 | 6.916 | 1.277 | 25.600 | 3022.880 | 70.982 | **5.9x faster** |
| Array Index Access | 100 elements | 5.188 | 9.453 | 1.465 | 11.240 | 940.248 | 96.633 | **2.2x faster** |
| Arithmetic Expression | tiny | 2.515 | 3.965 | 0.737 | 22.240 | 2612.371 | 55.743 | **8.8x faster** |

### Array Operations

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Array Sum (100 elements) | 100 elements | 1.539 | 2.377 | 0.773 | 6.620 | 304.451 | 19.956 | **4.3x faster** |
| Array Max (100 elements) | 100 elements | 1.305 | 2.147 | 0.531 | 6.250 | 298.296 | 19.966 | **4.8x faster** |
| Array Count (100 elements) | 100 elements | 2.089 | 3.763 | 0.535 | 9.010 | 529.312 | 39.054 | **4.3x faster** |
| Array Sum (1000 elements) | 1000 elements | 2.425 | 4.007 | 1.054 | 4.690 | 178.503 | 28.414 | **1.9x faster** |
| Array Max (1000 elements) | 1000 elements | 1.938 | 3.517 | 0.556 | 3.820 | 166.330 | 28.411 | **2.0x faster** |
| Array Sum (10000 elements) | 10000 elements | 5.911 | 10.123 | 2.524 | 8.850 | 353.260 | 70.352 | **1.5x faster** |
| Array Mapping (extract field) | 100 objects | 8.069 | 26.962 | 1.296 | 21.600 | 2679.356 | 206.269 | **2.7x faster** |
| Array Mapping + Sum | 100 objects | 7.712 | 26.096 | 2.050 | 24.840 | 2992.030 | 206.952 | **3.2x faster** |
| Array Filtering (predicate) | 100 objects | 5.339 | 17.645 | 2.059 | 50.840 | 6758.392 | 107.343 | **9.5x faster** |

### Complex Transformations

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Object Construction (simple) | tiny | 4.052 | 3.859 | 2.921 | 27.210 | 2538.021 | 33.459 | **6.7x faster** |
| Object Construction (nested) | tiny | 6.165 | 5.239 | 4.330 | 33.350 | 2906.689 | 36.127 | **5.4x faster** |
| Conditional Expression | tiny | 1.163 | 1.729 | 0.414 | 13.670 | 1355.016 | 25.735 | **11.8x faster** |
| Multiple Nested Functions | tiny | 2.572 | 2.959 | 2.716 | 18.760 | 1777.243 | 27.197 | **7.3x faster** |

### Deep Nesting

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Deep Path (12 levels) | 12 levels | 4.568 | 6.524 | 1.023 | 26.030 | 2925.558 | 54.436 | **5.7x faster** |
| Nested Array Access | 4-level nested arrays | 8.780 | 13.682 | 0.676 | 7.930 | 611.137 | 107.297 | 1.1x slower |

### String Operations

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| String Uppercase | tiny | 4.069 | 4.698 | 3.258 | 22.740 | 2399.099 | 52.426 | **5.6x faster** |
| String Lowercase | tiny | 4.065 | 4.702 | 3.342 | 22.490 | 2399.568 | 52.337 | **5.5x faster** |
| String Length | tiny | 3.646 | 4.459 | 2.721 | 23.630 | 2597.969 | 53.626 | **6.5x faster** |
| String Concatenation | tiny | 3.155 | 3.234 | 2.829 | 25.590 | 1927.011 | 29.721 | **8.1x faster** |
| String Substring | tiny | 2.520 | 2.858 | 2.041 | 18.040 | 1684.687 | 27.861 | **7.2x faster** |
| String Contains | tiny | 2.169 | 2.597 | 1.672 | 15.830 | 1416.371 | 27.717 | **7.3x faster** |

### Higher-Order Functions

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| $map with lambda | 100 elements | 1.648 | 1.813 | 1.523 | 23.890 | 2689.833 | 7.569 | **14.5x faster** |
| $filter with lambda | 100 elements | 1.724 | 1.860 | 1.484 | 23.720 | 2692.471 | 7.456 | **13.8x faster** |
| $reduce with lambda | 100 elements | 3.029 | 3.196 | 3.103 | 22.690 | 2701.372 | 8.114 | **7.5x faster** |

### Realistic Workload

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Filter by category | 100 products | 7.624 | 43.235 | 2.173 | 51.430 | 7468.418 | 314.993 | **6.7x faster** |
| Calculate total value | 100 products | 7.843 | 41.652 | 4.165 | 38.440 | 5169.212 | 314.723 | **4.9x faster** |
| Complex transformation | 100 products | 15.242 | 24.649 | 8.637 | 84.320 | 9354.848 | 135.734 | **5.5x faster** |
| Group by category (aggregate) | 100 products | 12.024 | 24.106 | 7.806 | 88.530 | N/A | 133.688 | **7.4x faster** |
| Top rated products | 100 products | 1.619 | 9.447 | 1.058 | 37.180 | 4533.070 | 66.944 | **23.0x faster** |

### Path Comparison

| Operation | jsonatapy (ms) | Iterations |
|-----------|---------------|------------|
| Filter by category (data handle) | 12.349 | 500 |
| Filter by category (data→json) | 6.375 | 500 |
| Complex transformation (data handle) | 28.470 | 500 |
| Complex transformation (data→json) | 24.227 | 500 |
| Aggregate (data handle) | 4.706 | 500 |
| Aggregate (data→json) | 4.731 | 500 |

## Performance Characteristics

**Faster than JavaScript:**

- Simple Paths (**5.4x faster**)
- Array Operations (**3.8x faster**)
- Complex Transformations (**7.8x faster**)
- Deep Nesting (**3.3x faster**)
- String Operations (**6.7x faster**)
- Higher-Order Functions (**11.9x faster**)
- Realistic Workload (**9.5x faster**)

**Comparable to JavaScript:**

- (none this run)

### Optimizing Array Workloads

For array-heavy workloads, the dominant cost is converting Python dicts to Rust values on every call. Use `JsonataData` to pre-convert data once and reuse across multiple evaluations:

```python
import jsonatapy

data = {...}  # your data
expr = jsonatapy.compile("products[price > 100]")

# Pre-convert once
jdata = jsonatapy.JsonataData(data)

# Reuse many times (3-15x faster than evaluate(dict))
result = expr.evaluate_with_data(jdata)
```

## Methodology

- **Date:** 2026-12-08
- **Platform:** GitHub Actions (self-hosted Michaels-Mini, physical/dedicated hardware, macOS ARM64)
- **Python:** 3.14.6
- **Node.js:** v20.20.2
- All times are total wall-clock time for the stated number of iterations
- Each benchmark includes a warmup phase before measurement
- 'vs JS' column shows jsonatapy speedup relative to the JavaScript reference implementation
- Values > 1x mean jsonatapy is faster; < 1x means JavaScript is faster
