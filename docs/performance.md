# Performance Benchmarks

jsonatapy is a high-performance Rust implementation of JSONata with Python bindings. This page presents benchmark comparisons against other JSONata implementations.

**These numbers come from a dedicated, self-hosted Mac Mini (Apple Silicon), not a shared cloud CI runner** — single-tenant physical hardware with no other workloads competing for CPU. This matters: single-sample measurements on a shared/virtualized runner were previously noisy enough that identical code, measured twice, swung -66% to +120%. Every number below is also the *minimum* of 5 independent measurement trials per test (not an average) — for CPU-bound microbenchmarks, interference can only make a run slower than the code's true achievable speed, never faster, so the minimum across repeated trials is the best available estimate of that true speed.

## Implementations Tested

| Implementation | Language | Version | Description |
|----------------|----------|---------|-------------|
| **jsonatapy** | Rust + Python | 2.3.4 | This project (compiled Rust extension via PyO3); data crosses the boundary as Python dicts |
| **jsonatapy** (JSON string I/O) | Rust + Python | 2.3.4 | Same library via `evaluate_json`: data crosses as JSON strings, parsed/serialized by serde per call |
| **jsonata-core** (pure Rust) | Rust | 2.3.4 | This project's engine measured as a Rust library — no Python at all, data pre-parsed, expression pre-compiled (criterion methodology, per table row) |
| **jsonata-js** | JavaScript | 2.3.3 | Reference implementation (Node.js v20.20.2) |
| **jsonata-python** | Python | unknown | Python wrapper embedding a JS engine (Duktape) |
| **jsonata-rs** | Rust | 0.3 | Third-party Rust implementation (Stedi's crate — not this project; CLI harness, no Python overhead) |

### Methodology: compile-once, evaluate-many

Every implementation below is measured the way a real caller who evaluates the same expression repeatedly would use it, not its slowest possible one-off call:

- **jsonatapy** — `jsonatapy.compile(expr)` once, then `.evaluate(data)` in the timed loop. No further reuse is available; the compiled bytecode is already cached on the expression object.
- **jsonata-core (pure Rust)** — `Expression::compile(expr)` once, input parsed to a `JValue` once, then `Expression::evaluate(&data)` in an in-process timed loop with warmup — the same methodology as the criterion suite (`benches/`), reported per table row. The gap between this column and the jsonatapy columns *is* the Python boundary cost; the engine is identical.
- **jsonata-js** — `jsonata(expr)` once, then `.evaluate(data)` in the timed loop. Same story: this is already the library's fastest repeated-call path.

- **jsonata-python** — uses its documented `Context` object (`ctx = jsonata.Context()`, then `ctx(expr, data)` in the loop) rather than the one-off `transform()` convenience function. `transform()` re-bootstraps an embedded Duktape engine — reloading the `jsonata.js` library into it — on every single call; reusing a `Context` keeps that engine warm and is the library's own documented path for repeated evaluation. It is *not* a true compile-once equivalent, since `Context.__call__` still re-parses the expression string on every call, so some of the remaining gap to jsonatapy/jsonata-js is real parsing cost this library doesn't let a caller amortize away.


Benchmarks run on 2026-12-16.

## Summary by Category

| Category | jsonatapy vs JS |
|----------|----------------|
| Simple Paths | **5.4x faster** |
| Array Operations | **3.9x faster** |
| Complex Transformations | **8.0x faster** |
| Deep Nesting | **3.3x faster** |
| String Operations | **7.6x faster** |
| Higher-Order Functions | **11.9x faster** |
| Realistic Workload | **9.4x faster** |

## Detailed Results

### Simple Paths

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Simple Path | tiny | 3.570 | 4.712 | 0.713 | 16.990 | 1832.924 | 61.079 | **4.8x faster** |
| Deep Path (5 levels) | tiny | 4.351 | 7.092 | 1.283 | 25.520 | 3025.201 | 71.117 | **5.9x faster** |
| Array Index Access | 100 elements | 5.251 | 9.498 | 1.537 | 11.270 | 940.659 | 96.793 | **2.1x faster** |
| Arithmetic Expression | tiny | 2.541 | 4.084 | 0.738 | 22.260 | 2613.642 | 56.139 | **8.8x faster** |

### Array Operations

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Array Sum (100 elements) | 100 elements | 1.498 | 2.323 | 0.736 | 6.970 | 305.191 | 20.004 | **4.7x faster** |
| Array Max (100 elements) | 100 elements | 1.263 | 2.081 | 0.495 | 6.480 | 298.308 | 19.945 | **5.1x faster** |
| Array Count (100 elements) | 100 elements | 2.029 | 3.672 | 0.468 | 9.260 | 529.553 | 39.009 | **4.6x faster** |
| Array Sum (1000 elements) | 1000 elements | 2.402 | 3.970 | 1.055 | 4.760 | 179.546 | 28.385 | **2.0x faster** |
| Array Max (1000 elements) | 1000 elements | 1.906 | 3.466 | 0.556 | 3.950 | 167.917 | 28.402 | **2.1x faster** |
| Array Sum (10000 elements) | 10000 elements | 5.875 | 10.069 | 2.523 | 8.930 | 355.549 | 70.311 | **1.5x faster** |
| Array Mapping (extract field) | 100 objects | 7.935 | 27.428 | 1.282 | 21.800 | 2677.864 | 208.138 | **2.7x faster** |
| Array Mapping + Sum | 100 objects | 7.563 | 26.248 | 1.981 | 25.180 | 2983.002 | 210.126 | **3.3x faster** |
| Array Filtering (predicate) | 100 objects | 5.359 | 17.884 | 2.056 | 50.470 | 6770.475 | 108.276 | **9.4x faster** |

### Complex Transformations

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Object Construction (simple) | tiny | 4.117 | 3.907 | 3.003 | 27.300 | 2540.644 | 33.604 | **6.6x faster** |
| Object Construction (nested) | tiny | 6.379 | 5.255 | 4.366 | 33.280 | 2905.577 | 36.474 | **5.2x faster** |
| Conditional Expression | tiny | 1.226 | 1.780 | 0.414 | 13.770 | 1358.473 | 25.924 | **11.2x faster** |
| Multiple Nested Functions | tiny | 2.228 | 2.559 | 2.515 | 19.870 | 1781.280 | 27.436 | **8.9x faster** |

### Deep Nesting

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Deep Path (12 levels) | 12 levels | 4.589 | 6.663 | 1.023 | 25.940 | 2926.461 | 54.784 | **5.7x faster** |
| Nested Array Access | 4-level nested arrays | 8.814 | 14.171 | 0.677 | 8.060 | 612.493 | 107.230 | 1.1x slower |

### String Operations

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| String Uppercase | tiny | 3.809 | 4.411 | 2.999 | 22.710 | 2402.315 | 52.624 | **6.0x faster** |
| String Lowercase | tiny | 3.813 | 4.408 | 2.928 | 22.880 | 2404.377 | 52.547 | **6.0x faster** |
| String Length | tiny | 3.384 | 4.159 | 2.353 | 23.390 | 2602.244 | 54.191 | **6.9x faster** |
| String Concatenation | tiny | 2.935 | 3.019 | 2.782 | 25.830 | 1930.084 | 29.846 | **8.8x faster** |
| String Substring | tiny | 2.054 | 2.406 | 1.671 | 18.240 | 1691.820 | 28.030 | **8.9x faster** |
| String Contains | tiny | 1.783 | 2.213 | 1.313 | 16.610 | 1422.042 | 27.744 | **9.3x faster** |

### Higher-Order Functions

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| $map with lambda | 100 elements | 1.644 | 1.806 | 1.509 | 23.500 | 2691.411 | 7.450 | **14.3x faster** |
| $filter with lambda | 100 elements | 1.729 | 1.832 | 1.489 | 23.710 | 2694.250 | 7.471 | **13.7x faster** |
| $reduce with lambda | 100 elements | 3.036 | 3.201 | 3.089 | 23.100 | 2706.345 | 8.136 | **7.6x faster** |

### Realistic Workload

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Filter by category | 100 products | 7.797 | 43.670 | 2.197 | 50.970 | 7468.396 | 317.026 | **6.5x faster** |
| Calculate total value | 100 products | 7.808 | 41.866 | 4.110 | 38.090 | 5181.005 | 317.103 | **4.9x faster** |
| Complex transformation | 100 products | 15.173 | 24.644 | 8.637 | 85.710 | 9349.852 | 136.481 | **5.6x faster** |
| Group by category (aggregate) | 100 products | 11.535 | 24.228 | 7.790 | 88.240 | N/A | 134.366 | **7.6x faster** |
| Top rated products | 100 products | 1.634 | 9.514 | 1.047 | 36.540 | 4544.420 | 67.674 | **22.4x faster** |

### Path Comparison

| Operation | jsonatapy (ms) | Iterations |
|-----------|---------------|------------|
| Filter by category (data handle) | 12.411 | 500 |
| Filter by category (data→json) | 6.500 | 500 |
| Complex transformation (data handle) | 28.560 | 500 |
| Complex transformation (data→json) | 24.158 | 500 |
| Aggregate (data handle) | 4.701 | 500 |
| Aggregate (data→json) | 4.668 | 500 |

## Performance Characteristics

**Faster than JavaScript:**

- Simple Paths (**5.4x faster**)
- Array Operations (**3.9x faster**)
- Complex Transformations (**8.0x faster**)
- Deep Nesting (**3.3x faster**)
- String Operations (**7.6x faster**)
- Higher-Order Functions (**11.9x faster**)
- Realistic Workload (**9.4x faster**)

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

- **Date:** 2026-12-16
- **Platform:** GitHub Actions (self-hosted Michaels-Mini, physical/dedicated hardware, macOS ARM64)
- **Python:** 3.14.6
- **Node.js:** v20.20.2
- All times are total wall-clock time for the stated number of iterations
- Each benchmark includes a warmup phase before measurement
- 'vs JS' column shows jsonatapy speedup relative to the JavaScript reference implementation
- Values > 1x mean jsonatapy is faster; < 1x means JavaScript is faster
