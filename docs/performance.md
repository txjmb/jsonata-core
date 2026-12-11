# Performance Benchmarks

jsonatapy is a high-performance Rust implementation of JSONata with Python bindings. This page presents benchmark comparisons against other JSONata implementations.

**These numbers come from a dedicated, self-hosted Mac Mini (Apple Silicon), not a shared cloud CI runner** — single-tenant physical hardware with no other workloads competing for CPU. This matters: single-sample measurements on a shared/virtualized runner were previously noisy enough that identical code, measured twice, swung -66% to +120%. Every number below is also the *minimum* of 5 independent measurement trials per test (not an average) — for CPU-bound microbenchmarks, interference can only make a run slower than the code's true achievable speed, never faster, so the minimum across repeated trials is the best available estimate of that true speed.

## Implementations Tested

| Implementation | Language | Version | Description |
|----------------|----------|---------|-------------|
| **jsonatapy** | Rust + Python | 2.3.3 | This project (compiled Rust extension via PyO3); data crosses the boundary as Python dicts |
| **jsonatapy** (JSON string I/O) | Rust + Python | 2.3.3 | Same library via `evaluate_json`: data crosses as JSON strings, parsed/serialized by serde per call |
| **jsonata-core** (pure Rust) | Rust | 2.3.3 | This project's engine measured as a Rust library — no Python at all, data pre-parsed, expression pre-compiled (criterion methodology, per table row) |
| **jsonata-js** | JavaScript | 2.3.3 | Reference implementation (Node.js v20.20.2) |
| **jsonata-python** | Python | unknown | Python wrapper embedding a JS engine (Duktape) |
| **jsonata-rs** | Rust | 0.3 | Third-party Rust implementation (Stedi's crate — not this project; CLI harness, no Python overhead) |

### Methodology: compile-once, evaluate-many

Every implementation below is measured the way a real caller who evaluates the same expression repeatedly would use it, not its slowest possible one-off call:

- **jsonatapy** — `jsonatapy.compile(expr)` once, then `.evaluate(data)` in the timed loop. No further reuse is available; the compiled bytecode is already cached on the expression object.
- **jsonata-core (pure Rust)** — `Expression::compile(expr)` once, input parsed to a `JValue` once, then `Expression::evaluate(&data)` in an in-process timed loop with warmup — the same methodology as the criterion suite (`benches/`), reported per table row. The gap between this column and the jsonatapy columns *is* the Python boundary cost; the engine is identical.
- **jsonata-js** — `jsonata(expr)` once, then `.evaluate(data)` in the timed loop. Same story: this is already the library's fastest repeated-call path.

- **jsonata-python** — uses its documented `Context` object (`ctx = jsonata.Context()`, then `ctx(expr, data)` in the loop) rather than the one-off `transform()` convenience function. `transform()` re-bootstraps an embedded Duktape engine — reloading the `jsonata.js` library into it — on every single call; reusing a `Context` keeps that engine warm and is the library's own documented path for repeated evaluation. It is *not* a true compile-once equivalent, since `Context.__call__` still re-parses the expression string on every call, so some of the remaining gap to jsonatapy/jsonata-js is real parsing cost this library doesn't let a caller amortize away.


Benchmarks run on 2026-12-10.

## Summary by Category

| Category | jsonatapy vs JS |
|----------|----------------|
| Simple Paths | **5.4x faster** |
| Array Operations | **4.0x faster** |
| Complex Transformations | **8.2x faster** |
| Deep Nesting | **3.3x faster** |
| String Operations | **7.7x faster** |
| Higher-Order Functions | **12.1x faster** |
| Realistic Workload | **9.6x faster** |

## Detailed Results

### Simple Paths

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Simple Path | tiny | 3.481 | 4.650 | 0.712 | 16.720 | 1830.369 | 61.379 | **4.8x faster** |
| Deep Path (5 levels) | tiny | 4.293 | 6.905 | 1.265 | 25.490 | 3013.386 | 71.569 | **5.9x faster** |
| Array Index Access | 100 elements | 5.179 | 9.394 | 1.476 | 11.370 | 939.087 | 97.397 | **2.2x faster** |
| Arithmetic Expression | tiny | 2.487 | 3.975 | 0.743 | 21.900 | 2607.922 | 56.452 | **8.8x faster** |

### Array Operations

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Array Sum (100 elements) | 100 elements | 1.490 | 2.331 | 0.739 | 7.020 | 303.792 | 20.024 | **4.7x faster** |
| Array Max (100 elements) | 100 elements | 1.260 | 2.093 | 0.498 | 6.650 | 297.142 | 20.059 | **5.3x faster** |
| Array Count (100 elements) | 100 elements | 2.014 | 3.688 | 0.485 | 9.060 | 528.755 | 39.313 | **4.5x faster** |
| Array Sum (1000 elements) | 1000 elements | 2.398 | 3.976 | 1.054 | 4.780 | 178.630 | 28.677 | **2.0x faster** |
| Array Max (1000 elements) | 1000 elements | 1.902 | 3.478 | 0.559 | 3.950 | 166.143 | 28.715 | **2.1x faster** |
| Array Sum (10000 elements) | 10000 elements | 5.885 | 10.114 | 2.523 | 8.910 | 352.938 | 70.488 | **1.5x faster** |
| Array Mapping (extract field) | 100 objects | 7.981 | 27.166 | 1.284 | 21.910 | 2677.852 | 208.193 | **2.7x faster** |
| Array Mapping + Sum | 100 objects | 7.553 | 26.103 | 1.980 | 24.940 | 2983.483 | 208.951 | **3.3x faster** |
| Array Filtering (predicate) | 100 objects | 5.285 | 17.766 | 2.054 | 51.020 | 6733.984 | 108.170 | **9.7x faster** |

### Complex Transformations

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Object Construction (simple) | tiny | 4.050 | 3.887 | 3.026 | 27.310 | 2537.136 | 33.722 | **6.7x faster** |
| Object Construction (nested) | tiny | 6.323 | 5.224 | 4.390 | 33.480 | 2899.149 | 36.750 | **5.3x faster** |
| Conditional Expression | tiny | 1.157 | 1.730 | 0.416 | 13.810 | 1356.000 | 26.008 | **11.9x faster** |
| Multiple Nested Functions | tiny | 2.176 | 2.557 | 2.421 | 19.520 | 1774.587 | 27.774 | **9.0x faster** |

### Deep Nesting

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Deep Path (12 levels) | 12 levels | 4.527 | 6.517 | 1.027 | 25.950 | 2912.084 | 54.454 | **5.7x faster** |
| Nested Array Access | 4-level nested arrays | 8.795 | 13.427 | 0.685 | 7.870 | 611.513 | 107.189 | 1.1x slower |

### String Operations

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| String Uppercase | tiny | 3.710 | 4.362 | 3.019 | 23.030 | 2400.268 | 52.923 | **6.2x faster** |
| String Lowercase | tiny | 3.719 | 4.447 | 3.006 | 22.690 | 2397.191 | 53.027 | **6.1x faster** |
| String Length | tiny | 3.314 | 4.121 | 2.417 | 23.680 | 2596.475 | 54.510 | **7.1x faster** |
| String Concatenation | tiny | 2.945 | 3.059 | 2.805 | 25.630 | 1923.184 | 30.016 | **8.7x faster** |
| String Substring | tiny | 2.050 | 2.401 | 1.656 | 18.320 | 1684.336 | 28.269 | **8.9x faster** |
| String Contains | tiny | 1.738 | 2.181 | 1.341 | 16.340 | 1416.403 | 27.995 | **9.4x faster** |

### Higher-Order Functions

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| $map with lambda | 100 elements | 1.613 | 1.838 | 1.502 | 23.590 | 2685.120 | 7.508 | **14.6x faster** |
| $filter with lambda | 100 elements | 1.669 | 1.842 | 1.473 | 23.350 | 2686.293 | 7.412 | **14.0x faster** |
| $reduce with lambda | 100 elements | 3.044 | 3.209 | 3.073 | 22.960 | 2698.014 | 8.121 | **7.5x faster** |

### Realistic Workload

| Operation | Data Size | jsonatapy | jsonatapy (json I/O) | jsonata-core (pure Rust) | jsonata-js | jsonata-python | jsonata-rs | vs JS |
|-----------|-----------|-----------|----------------------|--------------------------|------------|----------------|------------|-------|
| Filter by category | 100 products | 7.701 | 43.272 | 2.169 | 51.420 | 7442.692 | 316.877 | **6.7x faster** |
| Calculate total value | 100 products | 7.773 | 41.455 | 4.167 | 38.400 | 5150.642 | 317.012 | **4.9x faster** |
| Complex transformation | 100 products | 15.044 | 24.384 | 8.778 | 85.730 | 9292.457 | 136.834 | **5.7x faster** |
| Group by category (aggregate) | 100 products | 11.643 | 23.965 | 7.744 | 88.600 | N/A | 134.268 | **7.6x faster** |
| Top rated products | 100 products | 1.600 | 9.451 | 1.048 | 37.140 | 4519.554 | 67.182 | **23.2x faster** |

### Path Comparison

| Operation | jsonatapy (ms) | Iterations |
|-----------|---------------|------------|
| Filter by category (data handle) | 12.246 | 500 |
| Filter by category (data→json) | 6.422 | 500 |
| Complex transformation (data handle) | 28.930 | 500 |
| Complex transformation (data→json) | 24.453 | 500 |
| Aggregate (data handle) | 4.665 | 500 |
| Aggregate (data→json) | 4.682 | 500 |

## Performance Characteristics

**Faster than JavaScript:**

- Simple Paths (**5.4x faster**)
- Array Operations (**4.0x faster**)
- Complex Transformations (**8.2x faster**)
- Deep Nesting (**3.3x faster**)
- String Operations (**7.7x faster**)
- Higher-Order Functions (**12.1x faster**)
- Realistic Workload (**9.6x faster**)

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

- **Date:** 2026-12-10
- **Platform:** GitHub Actions (self-hosted Michaels-Mini, physical/dedicated hardware, macOS ARM64)
- **Python:** 3.14.6
- **Node.js:** v20.20.2
- All times are total wall-clock time for the stated number of iterations
- Each benchmark includes a warmup phase before measurement
- 'vs JS' column shows jsonatapy speedup relative to the JavaScript reference implementation
- Values > 1x mean jsonatapy is faster; < 1x means JavaScript is faster
