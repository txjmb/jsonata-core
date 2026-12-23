# Performance benchmarks

Measured on 2026-12-23 with GitHub Actions (self-hosted Michaels-Mini, physical/dedicated hardware, macOS ARM64).

| jsonatapy | Python | Node.js | jsonata-js |
| --- | --- | --- | --- |
| 2.3.5 | 3.14.6 | v20.20.2 | 2.3.3 |

## How to read the results

Times are **microseconds per evaluation**. Lower is better. Each cell divides
the recorded time by the number of iterations in that row. A dash means the
measurement or version was unavailable.

**JS / Python** divides jsonata-js time by jsonatapy time with Python input.
A ratio of 2 means Python took half the time. A ratio of 0.5 means it took twice
as long. Each category uses the geometric mean of the unrounded ratios, giving
each paired query equal weight regardless of its iteration count.

## Summary by category

| Category | JS / Python |
| --- | ---: |
| Simple Paths | 5.4x |
| Array Operations | 5.8x |
| Complex Transformations | 8.2x |
| Deep Nesting | 2.8x |
| String Operations | 8.5x |
| Higher-Order Functions | 27.4x |
| Realistic Workload | 13.2x |

## Detailed results

### Simple Paths

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Simple Path | tiny | 10000 | 0.322 | 0.476 | 0.075 | 1.693 | 183.624 | 6.137 | 5.3x |
| Deep Path (5 levels) | tiny | 10000 | 0.369 | 0.704 | 0.131 | 2.557 | 301.870 | 7.139 | 6.9x |
| Array Index Access | 100 elements | 5000 | 0.789 | 1.862 | 0.291 | 2.268 | 187.689 | 17.543 | 2.9x |
| Arithmetic Expression | tiny | 10000 | 0.274 | 0.410 | 0.079 | 2.201 | 260.920 | 5.656 | 8.0x |

### Array Operations

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Array Sum (100 elements) | 100 elements | 1000 | 0.771 | 1.827 | 0.180 | 6.990 | 304.649 | 18.235 | 9.1x |
| Array Max (100 elements) | 100 elements | 1000 | 0.798 | 1.861 | 0.212 | 6.410 | 297.882 | 18.189 | 8.0x |
| Array Count (100 elements) | 100 elements | 2000 | 0.749 | 1.836 | 0.210 | 4.595 | 264.756 | 17.749 | 6.1x |
| Array Sum (1000 elements) | 1000 elements | 200 | 5.467 | 15.545 | 1.027 | 24.200 | 896.857 | 122.774 | 4.4x |
| Array Max (1000 elements) | 1000 elements | 200 | 5.779 | 15.839 | 1.339 | 19.850 | 834.525 | 122.540 | 3.4x |
| Array Sum (10000 elements) | 10000 elements | 50 | 54.012 | 160.073 | 9.519 | 180.000 | 7092.880 | 1204.957 | 3.3x |
| Array Mapping (extract field) | 100 objects | 1000 | 4.525 | 27.136 | 1.398 | 21.800 | 2673.789 | 206.055 | 4.8x |
| Array Mapping + Sum | 100 objects | 1000 | 3.943 | 25.744 | 1.529 | 24.930 | 2981.010 | 206.336 | 6.3x |
| Array Filtering (predicate) | 100 objects | 500 | 8.792 | 36.152 | 4.454 | 101.460 | 13489.621 | 214.570 | 11.5x |

### Complex Transformations

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Object Construction (simple) | tiny | 5000 | 0.786 | 0.793 | 0.566 | 5.456 | 507.392 | 6.754 | 6.9x |
| Object Construction (nested) | tiny | 5000 | 1.199 | 1.058 | 0.785 | 6.706 | 580.543 | 7.269 | 5.6x |
| Conditional Expression | tiny | 5000 | 0.246 | 0.353 | 0.087 | 2.764 | 271.144 | 5.208 | 11.2x |
| Multiple Nested Functions | tiny | 5000 | 0.397 | 0.491 | 0.419 | 4.030 | 355.730 | 5.483 | 10.2x |

### Deep Nesting

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Deep Path (12 levels) | 12 levels | 5000 | 0.700 | 1.350 | 0.208 | 5.182 | 583.532 | 11.015 | 7.4x |
| Nested Array Access | 4-level nested arrays | 2000 | 3.835 | 7.013 | 0.332 | 3.975 | 305.328 | 54.108 | 1.0x |

### String Operations

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| String Uppercase | tiny | 10000 | 0.343 | 0.428 | 0.275 | 2.272 | 239.977 | 5.289 | 6.6x |
| String Lowercase | tiny | 10000 | 0.342 | 0.426 | 0.274 | 2.255 | 239.661 | 5.298 | 6.6x |
| String Length | tiny | 10000 | 0.300 | 0.403 | 0.219 | 2.351 | 260.010 | 5.442 | 7.8x |
| String Concatenation | tiny | 5000 | 0.480 | 0.534 | 0.396 | 5.168 | 384.350 | 6.006 | 10.8x |
| String Substring | tiny | 5000 | 0.368 | 0.463 | 0.297 | 3.656 | 336.537 | 5.633 | 9.9x |
| String Contains | tiny | 5000 | 0.315 | 0.420 | 0.241 | 3.304 | 283.424 | 5.601 | 10.5x |

### Higher-Order Functions

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| $map with lambda | 100 elements | 200 | 4.378 | 5.883 | 3.494 | 116.900 | 13432.721 | 35.897 | 26.7x |
| $filter with lambda | 100 elements | 200 | 4.407 | 5.629 | 3.571 | 117.300 | 13441.430 | 35.372 | 26.6x |
| $reduce with lambda | 100 elements | 200 | 4.030 | 5.119 | 3.398 | 116.100 | 13501.037 | 38.674 | 28.8x |

### Realistic Workload

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Filter by category | 100 products | 500 | 11.352 | 88.089 | 4.819 | 101.940 | 14897.821 | 629.128 | 9.0x |
| Calculate total value | 100 products | 500 | 7.932 | 77.235 | 3.141 | 76.760 | 10319.626 | 627.890 | 9.7x |
| Complex transformation | 100 products | 200 | 43.524 | 100.309 | 24.542 | 426.300 | 46584.087 | 678.230 | 9.8x |
| Group by category (aggregate) | 100 products | 200 | 28.113 | 93.481 | 19.180 | 438.400 | - | 667.536 | 15.6x |
| Top rated products | 100 products | 100 | 12.184 | 95.156 | 10.948 | 366.300 | 45230.972 | 667.275 | 30.1x |

### Path Comparison

| Operation | Iterations | jsonatapy |
| --- | ---: | ---: |
| Filter by category (data handle) | 500 | 16.493 |
| Filter by category (data→json) | 500 | 13.381 |
| Complex transformation (data handle) | 500 | 26.754 |
| Complex transformation (data→json) | 500 | 25.540 |
| Aggregate (data handle) | 500 | 3.360 |
| Aggregate (data→json) | 500 | 3.446 |

## Methodology

The cross-language tables report the best of 5 timed trials after warmup.
The separate Path Comparison measures each prepared-input path in one timed
loop after warmup. It does not contribute to the category ratios.

- **jsonatapy** reuses the compiled expression with Python input and output.
- **JSON I/O** uses the same extension with JSON text on both sides. Parsing
  and serialization are included in the timed loop.
- **Rust core** uses a compiled expression and input parsed once into `JValue`.
- **jsonata-js** reuses the compiled JavaScript expression in Node.js.
- **jsonata-python** reuses the Python wrapper's JavaScript context. The
  wrapper still accepts the expression as text on each call.
- **jsonata-rs** is a separate Rust implementation measured by the Rust harness.

For the harness and reproduction steps, see [benchmarks](benchmarks.md).
To choose a Python input and output format, see [optimization tips](optimization-tips.md).
