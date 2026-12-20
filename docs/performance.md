# Performance benchmarks

Measured on 2026-12-16 with GitHub Actions (self-hosted Michaels-Mini, physical/dedicated hardware, macOS ARM64).

| jsonatapy | Python | Node.js | jsonata-js |
| --- | --- | --- | --- |
| 2.3.4 | 3.14.6 | v20.20.2 | - |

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
| Simple Paths | 4.8x |
| Array Operations | 3.4x |
| Complex Transformations | 7.7x |
| Deep Nesting | 2.3x |
| String Operations | 7.5x |
| Higher-Order Functions | 11.4x |
| Realistic Workload | 7.9x |

## Detailed results

### Simple Paths

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Simple Path | tiny | 10000 | 0.357 | 0.471 | 0.071 | 1.699 | 183.292 | 6.108 | 4.8x |
| Deep Path (5 levels) | tiny | 10000 | 0.435 | 0.709 | 0.128 | 2.552 | 302.520 | 7.112 | 5.9x |
| Array Index Access | 100 elements | 5000 | 1.050 | 1.900 | 0.307 | 2.254 | 188.132 | 19.359 | 2.1x |
| Arithmetic Expression | tiny | 10000 | 0.254 | 0.408 | 0.074 | 2.226 | 261.364 | 5.614 | 8.8x |

### Array Operations

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Array Sum (100 elements) | 100 elements | 1000 | 1.498 | 2.323 | 0.736 | 6.970 | 305.191 | 20.004 | 4.7x |
| Array Max (100 elements) | 100 elements | 1000 | 1.263 | 2.081 | 0.495 | 6.480 | 298.308 | 19.945 | 5.1x |
| Array Count (100 elements) | 100 elements | 2000 | 1.015 | 1.836 | 0.234 | 4.630 | 264.776 | 19.504 | 4.6x |
| Array Sum (1000 elements) | 1000 elements | 200 | 12.011 | 19.850 | 5.274 | 23.800 | 897.731 | 141.924 | 2.0x |
| Array Max (1000 elements) | 1000 elements | 200 | 9.531 | 17.328 | 2.779 | 19.750 | 839.584 | 142.008 | 2.1x |
| Array Sum (10000 elements) | 10000 elements | 50 | 117.510 | 201.377 | 50.463 | 178.600 | 7110.988 | 1406.226 | 1.5x |
| Array Mapping (extract field) | 100 objects | 1000 | 7.935 | 27.428 | 1.282 | 21.800 | 2677.864 | 208.138 | 2.7x |
| Array Mapping + Sum | 100 objects | 1000 | 7.563 | 26.248 | 1.981 | 25.180 | 2983.002 | 210.126 | 3.3x |
| Array Filtering (predicate) | 100 objects | 500 | 10.718 | 35.767 | 4.112 | 100.940 | 13540.950 | 216.552 | 9.4x |

### Complex Transformations

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Object Construction (simple) | tiny | 5000 | 0.823 | 0.781 | 0.601 | 5.460 | 508.129 | 6.721 | 6.6x |
| Object Construction (nested) | tiny | 5000 | 1.276 | 1.051 | 0.873 | 6.656 | 581.115 | 7.295 | 5.2x |
| Conditional Expression | tiny | 5000 | 0.245 | 0.356 | 0.083 | 2.754 | 271.695 | 5.185 | 11.2x |
| Multiple Nested Functions | tiny | 5000 | 0.446 | 0.512 | 0.503 | 3.974 | 356.256 | 5.487 | 8.9x |

### Deep Nesting

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Deep Path (12 levels) | 12 levels | 5000 | 0.918 | 1.333 | 0.205 | 5.188 | 585.292 | 10.957 | 5.7x |
| Nested Array Access | 4-level nested arrays | 2000 | 4.407 | 7.086 | 0.338 | 4.030 | 306.246 | 53.615 | 0.9x |

### String Operations

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| String Uppercase | tiny | 10000 | 0.381 | 0.441 | 0.300 | 2.271 | 240.232 | 5.262 | 6.0x |
| String Lowercase | tiny | 10000 | 0.381 | 0.441 | 0.293 | 2.288 | 240.438 | 5.255 | 6.0x |
| String Length | tiny | 10000 | 0.338 | 0.416 | 0.235 | 2.339 | 260.224 | 5.419 | 6.9x |
| String Concatenation | tiny | 5000 | 0.587 | 0.604 | 0.556 | 5.166 | 386.017 | 5.969 | 8.8x |
| String Substring | tiny | 5000 | 0.411 | 0.481 | 0.334 | 3.648 | 338.364 | 5.606 | 8.9x |
| String Contains | tiny | 5000 | 0.357 | 0.443 | 0.263 | 3.322 | 284.408 | 5.549 | 9.3x |

### Higher-Order Functions

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| $map with lambda | 100 elements | 200 | 8.221 | 9.031 | 7.545 | 117.500 | 13457.056 | 37.252 | 14.3x |
| $filter with lambda | 100 elements | 200 | 8.644 | 9.159 | 7.446 | 118.550 | 13471.248 | 37.353 | 13.7x |
| $reduce with lambda | 100 elements | 200 | 15.179 | 16.007 | 15.445 | 115.500 | 13531.727 | 40.679 | 7.6x |

### Realistic Workload

| Operation | Data size | Iterations | jsonatapy | JSON I/O | Rust core | jsonata-js | jsonata-python | jsonata-rs | JS / Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Filter by category | 100 products | 500 | 15.595 | 87.339 | 4.394 | 101.940 | 14936.792 | 634.053 | 6.5x |
| Calculate total value | 100 products | 500 | 15.616 | 83.733 | 8.221 | 76.180 | 10362.010 | 634.206 | 4.9x |
| Complex transformation | 100 products | 200 | 75.863 | 123.220 | 43.183 | 428.550 | 46749.261 | 682.403 | 5.6x |
| Group by category (aggregate) | 100 products | 200 | 57.677 | 121.142 | 38.952 | 441.200 | - | 671.830 | 7.6x |
| Top rated products | 100 products | 100 | 16.339 | 95.145 | 10.470 | 365.400 | 45444.198 | 676.735 | 22.4x |

### Path Comparison

| Operation | Iterations | jsonatapy |
| --- | ---: | ---: |
| Filter by category (data handle) | 500 | 24.822 |
| Filter by category (data→json) | 500 | 13.000 |
| Complex transformation (data handle) | 500 | 57.120 |
| Complex transformation (data→json) | 500 | 48.316 |
| Aggregate (data handle) | 500 | 9.402 |
| Aggregate (data→json) | 500 | 9.336 |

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
