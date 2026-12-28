# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

### Changed

- The optional `mimalloc` feature now depends on `mimalloc` and
  `libmimalloc-sys` 3.7.3 from crates.io, which bundle mimalloc v3.7.3. The
  repository no longer vendors a patched `libmimalloc-sys`, and Rust crates
  that enable the feature from crates.io now get the same fixed allocator as
  the `jsonatapy` wheels, without the macOS and thread-exit crashes of
  mimalloc v3.3.2 (#298). A Rust project that enables the feature can no
  longer also depend on `mimalloc` 0.1.x, directly or through another crate,
  because both versions link the same native library; move it to
  `mimalloc` 3.7.3 too.

### Deprecated

### Removed

### Fixed

### Security

## [2.3.5] "Perform-ata, Part 2" - 2026-12-23

'Tis the season for sequels, what with Dune and the Avengers.  Not to be outdone, we put together a
blockbuster of our own, "Perform-ata, Part 2", with benchmark reviews topping the charts!  Enjoy!

### Performance compared with 2.3.4

Measured on the project's Mac Mini (Apple Silicon, macOS, Python 3.14) with
`benchmarks/python/ab_compare.py`: the 2.3.4 release and this release built
from source and timed in 12 alternating rounds on the same machine. Times are
the best round, in microseconds per evaluation from Python. The change is the
median of the paired per-round changes. 65 of 69 benchmarks are faster. The
other 4 are expressions that take about 0.2 µs, now up to 5.4% slower.

- **Tuple streams and index binding** (`#`, `@`, `%`, sort with `#`): 57% to
  99.5% less time. Binding an index over 10,000 items in one group fell from
  440 ms to 2.3 ms (193 times faster).
- **`$distinct`**: 11% to 99% less time. 10,000 unique values fell from
  81.7 ms to 0.85 ms (96 times faster).
- **Callbacks in `$map`, `$filter`, `$reduce` and `$sort`**: 34% to 87% less
  time, and 71% to 82% when the callback reads fields of the item
  (`$p.price`).
- **Numeric aggregates** (`$sum`, `$average`, `$min`, `$max`): 39% to 86%
  less time.
- **Everyday paths**: filtering, object construction, `.(expr)` map steps,
  grouping and sorting take 34% to 51% less time.
- **Python input**: reading one field from 10,000 Python dicts takes 40% to
  55% less time.
- **Compile and first evaluation**: 19% less time.
- **Tiny expressions**: a simple conditional, simple arithmetic and the
  conditional depth checks are 4% to 5% slower, about 0.01 µs each. Simple
  and deep paths, array indexing and string functions are 7% to 25% faster.

<details>
<summary>All 69 benchmarks</summary>

| Benchmark | 2.3.4 (µs) | This release (µs) | Change | Speedup |
|---|---:|---:|---:|---:|
| Conditional compile and first evaluation | 11.70 | 9.50 | -18.9% | 1.2× |
| Conditional depth (None) | 0.19 | 0.21 | +5.4% | 0.9× |
| Conditional depth (1000) | 0.20 | 0.21 | +5.0% | 1.0× |
| Simple Path | 0.35 | 0.32 | -9.1% | 1.1× |
| Deep Path (5 levels) | 0.44 | 0.37 | -15.3% | 1.2× |
| Array Index Access | 1.04 | 0.78 | -25.2% | 1.3× |
| Arithmetic Expression | 0.25 | 0.26 | +5.4% | 1.0× |
| Array Sum (100) | 1.49 | 0.76 | -49.3% | 2.0× |
| Array Sum (1000) | 11.93 | 5.32 | -55.1% | 2.2× |
| Array Mapping | 12.92 | 8.45 | -34.5% | 1.5× |
| Array Filtering | 22.49 | 12.15 | -46.0% | 1.9× |
| Object Construction | 52.97 | 28.25 | -46.7% | 1.9× |
| Filtered Object Construction | 30.97 | 18.85 | -39.3% | 1.6× |
| Map step (.(expr)) | 15.48 | 7.65 | -50.5% | 2.0× |
| Conditional | 0.23 | 0.24 | +3.7% | 1.0× |
| String Uppercase | 0.47 | 0.42 | -11.8% | 1.1× |
| String Concatenation | 0.45 | 0.41 | -7.4% | 1.1× |
| $map with lambda | 8.17 | 4.38 | -47.2% | 1.9× |
| $filter with lambda | 12.22 | 7.96 | -34.5% | 1.5× |
| Group by | 26.80 | 14.06 | -47.4% | 1.9× |
| Sort | 25.35 | 12.52 | -50.6% | 2.0× |
| Parent (%) | 85.00 | 30.25 | -64.5% | 2.8× |
| Index bind (#) | 37.09 | 16.07 | -56.8% | 2.3× |
| Focus bind (@) | 63.11 | 22.71 | -64.1% | 2.8× |
| Top rated | 18.89 | 14.18 | -25.3% | 1.3× |
| Distinct tiny | 0.47 | 0.42 | -11.2% | 1.1× |
| Distinct unique (100) | 11.20 | 7.13 | -36.1% | 1.6× |
| Distinct repeated (100) | 1.97 | 1.32 | -33.2% | 1.5× |
| Sort with index binding (100) | 78.72 | 20.01 | -74.6% | 3.9× |
| Index binding, one group (100) | 105.61 | 22.24 | -79.0% | 4.7× |
| Index binding, many groups (100) | 77.22 | 26.55 | -65.7% | 2.9× |
| Distinct unique (1000) | 845.60 | 90.12 | -88.9% | 9.4× |
| Distinct repeated (1000) | 15.25 | 8.99 | -40.9% | 1.7× |
| Sort with index binding (1000) | 782.11 | 206.98 | -73.6% | 3.8× |
| Index binding, one group (1000) | 4,697.08 | 223.57 | -95.2% | 21× |
| Index binding, many groups (1000) | 777.91 | 270.27 | -65.3% | 2.9× |
| Distinct unique (10000) | 81,743.25 | 853.13 | -98.9% | 96× |
| Distinct repeated (10000) | 149.13 | 87.33 | -41.5% | 1.7× |
| Sort with index binding (10000) | 7,901.67 | 2,055.33 | -73.8% | 3.8× |
| Index binding, one group (10000) | 439,777.92 | 2,277.17 | -99.5% | 193× |
| Index binding, many groups (10000) | 7,885.00 | 2,728.25 | -65.4% | 2.9× |
| Projection (0% present) | 512.10 | 230.92 | -54.8% | 2.2× |
| Projection (1% present) | 517.50 | 237.08 | -54.1% | 2.2× |
| Projection (10% present) | 553.37 | 267.11 | -51.8% | 2.1× |
| Projection (50% present) | 694.48 | 382.57 | -45.0% | 1.8× |
| Projection (100% present) | 864.37 | 522.55 | -39.8% | 1.7× |
| Indexed map | 170.62 | 53.83 | -68.5% | 3.2× |
| Indexed filter | 173.65 | 84.59 | -51.3% | 2.1× |
| Reduce with initial value | 150.90 | 37.21 | -75.5% | 4.1× |
| Stored reducer without initial value | 156.55 | 40.27 | -74.4% | 3.9× |
| Nested map with capture | 1,433.83 | 214.83 | -85.0% | 6.7× |
| Nested reduce with capture | 1,831.75 | 237.40 | -87.0% | 7.7× |
| Object map ($p.field) | 157.21 | 40.28 | -74.4% | 3.9× |
| Object filter ($p.field) | 219.80 | 63.81 | -71.1% | 3.4× |
| Object reduce ($p.field) | 185.82 | 38.44 | -79.2% | 4.8× |
| Nested object map ($o.field) | 899.86 | 160.90 | -82.1% | 5.6× |
| Custom sort comparator | 1,139.92 | 287.09 | -74.7% | 4.0× |
| Numeric sum (100) handle | 0.71 | 0.24 | -66.8% | 3.0× |
| Numeric average (100) handle | 0.88 | 0.24 | -72.7% | 3.7× |
| Numeric min (100) handle | 0.50 | 0.26 | -48.3% | 1.9× |
| Numeric max (100) handle | 0.47 | 0.26 | -44.7% | 1.8× |
| Numeric sum (10000) handle | 50.27 | 9.58 | -80.9% | 5.2× |
| Numeric sum (10000) dict | 117.33 | 53.57 | -54.4% | 2.2× |
| Numeric average (10000) handle | 70.79 | 9.58 | -86.4% | 7.4× |
| Numeric average (10000) dict | 137.90 | 53.42 | -61.2% | 2.6× |
| Numeric min (10000) handle | 28.44 | 12.70 | -55.3% | 2.2× |
| Numeric min (10000) dict | 95.56 | 56.73 | -40.8% | 1.7× |
| Numeric max (10000) handle | 25.32 | 12.75 | -49.8% | 2.0× |
| Numeric max (10000) dict | 92.38 | 56.64 | -38.8% | 1.6× |

</details>

### Added

- Runnable Rust, Python and C quick starts and examples for slicing, bindings and missing results.

### Changed

- **MSRV updated to Rust 1.88** for all feature configurations to
  match current dependency requirements (`simd-json`, `pyo3`, `rand`, `clap`, `thiserror`, `fancy-regex`).
- **Performance improvements**:
  - Skip a second walk of compiled expressions by checking bytecode pool indices at insertion.
  - Emit field lookups directly and skip two bytecode passes on first evaluation.
  - Compile nested inline `$map`, `$filter` and `$reduce` calls in tail position.
  - Borrow callback arguments in compiled `$map`, `$filter` and `$reduce` calls to avoid allocating variable maps.
  - Validate and aggregate numeric arrays in one pass for `$sum`, `$min`, `$max` and `$average`.
  - Index scalar `$distinct` inputs by value while preserving first-seen order and deep object comparison.
  - Reuse each binding's buffer when reducing grouped tuples to avoid repeatedly copying earlier rows.
  - Reuse the compiled depth bound across evaluations while checking each call's stack limit.
  - Strided timeout clock checks (every 256 AST/VM checkpoints) to avoid per-node `Instant::elapsed()` overhead when `timeout_ms` is set.
  - Collect VM field projections in one pass without an input-sized temporary buffer.
  - Read a field from a list of Python dicts with one interpreter attach and one key lookup for the whole list, and reuse the first object's Python keys by position when returning a list of objects (about 20% faster projections over 10,000 dicts).
  - Replaced O(N²) constant-pool deduplication in the bytecode compiler with an O(1) hash index, and eliminated per-instruction temporary `Vec` allocations in the VM and redundant AST ancestry cloning when no `@`/`#` aliases are present.
  - Eliminated throwaway `Evaluator::new()` probes during host-function registration and reused `Rc<dyn HostFn>` handles across C API evaluations.
  - Adaptive fallback in Python object-array conversion (`json_to_python`) avoids extra dict probes on heterogeneous object arrays.
  - Eliminated O(N²) loops in `$keys`, `$formatNumber`, `$formatBase`, `$formatInteger`, and fractional-second formatting, and avoided intermediate allocations in `$join`, `$zip`, and compact Python CLI output.
  - Eliminated per-row `Vec` and redundant tuple/scope allocations in sort (`^`), tuple-stream creation/projection (`#`, `@`, `%`), and grouping (`{}`), using contiguous sort keys, positional field caching, single-column tuple reduction, and direct final-step projection.
  - Compile `$var.field`, `$var.a.b`, and filtered `$var.a[pred].b` paths inside higher-order function callbacks and reuse compiled callbacks in `$sort`, `$single`, `$each`, and `$sift` in addition to `$map`, `$filter`, and `$reduce`.
  - Reduced Python boundary overhead with an inline `Empty`/`Small`/`Map` `LazyPyDict` field cache, a GIL-scoped 2-hit `PyString` field-key cache using `PyDict_GetItemWithError`, homogeneous `list[int]`/`list[float]`/`list[dict]` conversion loops, and direct `PyList_New`/`PyList_SET_ITEM` output construction.
  - Compiled trailing object-constructor (`prefix.{...}`) and `.(expr)` path steps via `CompiledExpr::PathMap`, enabled compiled field-lookup fast paths inside path filter predicates, and replaced per-call `HashMap` shape caches with compact 4-byte inline `Cell<u32>` field slot caches.
  - Accelerated parent (`%`), focus (`@`), and index (`#`) tuple streams with compiled zero-allocation tuple filter predicates (`TuplePred`), owned-stream in-place `Rc<JMap>` focus updates, direct positional-cached field/variable step evaluation, and zero-copy array fan-out iteration.

### Deprecated

### Removed

### Fixed

- A list of objects returned to Python keeps each object's own key order.
  Objects after the first were rebuilt in the first object's key order, so
  `[{"a": 1, "b": 2}, {"b": 3, "a": 4}]` came back as
  `[{"a": 1, "b": 2}, {"a": 4, "b": 3}]`.
- `$sort` with a comparator that subtracts, such as
  `function($l, $r) { $l.price - $r.price }`, now gives jsonata-js's
  result. jsonata-js swaps two items whenever the comparator returns a
  truthy value, so a nonzero difference is not a sort order. A fast path
  used to sort such comparators by the field instead. Use `>` or `<` to sort.
- `$single` now raises D3138 at the second match, as jsonata-js does, instead
  of running the predicate on the remaining items first. An error from a later
  item no longer hides D3138. The D3138 message also no longer adds a count
  that jsonata-js doesn't give.
- A partial application of `$zip` now returns `[]` for an argument that is
  not an array, as jsonata-js does: `$zip(?)(null)` and `$zip(?)(1)` are
  `[]`, not `[[null]]` and `[[1]]`. Direct calls such as
  `$zip([1, 2], null)` were already correct (`[[1, null]]`).
- Objects with `@` and `__tuple__` fields now keep their values and cannot
  override path bindings, regardless of key order (#412). Thanks to
  @raufer for the report.
- `$reduce` now uses the first item when its initial value evaluates to
  undefined. A nested `$filter` in tail position preserves an empty result
  for a scalar input inside `$map`.
- `$filter` and `$reduce` now treat a `null` input as a one-item array, as
  jsonata-js does: `$filter(null, function($x){true})` is `null` and
  `$reduce(null, $f, init)` calls `$f`. `$reduce` of an empty array with no
  initial value is now undefined instead of `null`.
- Release dry runs now leave remote branches and tags untouched. Both package
  registries wait for passing CI, wheel tests, CLI and source builds, release
  notes and Cargo package verification.

- **IEEE-754 `i64::MAX` boundary rounding**: `9223372036854775808.0` (`2^63`) is no longer silently
  truncated to `9223372036854775807` (`i64::MAX`) when converting to Python integers, `JValue::as_i64`,
  or serializing JSON.
- Restore the previous focus and tuple bindings when a grouping key or value raises an error.
- **Bytecode VM correctness and overflow safety**:
  - Widened VM jump offsets from `i16` to `i32` and checked all constant-pool, slot, and jump-offset
    conversions so large expressions fall back to the tree-walker instead of silently wrapping.
  - Fused single-step filtered paths into `FilterByBytecode` so expressions like `{"x": a[1 - 1]}`
    filter per item on array contexts identically to `jsonata-js`.
  - Removed faulty peephole passes that deleted `Not; Not` (breaking boolean coercion) and `JumpIfFalsy(0)`/`JumpIfTruthy(0)` (corrupting the stack), and properly popped discarded block statements.
- **Parser and signature edge cases**:
  - An unterminated comment now reports `S0106`, matching the reference parser.
  - Identifiers named `and`, `or`, or `in` followed by `/` (e.g. `in / 2`, `a.or / b`) now lex `/`
    as division rather than a regex literal.
  - Unclosed function signatures at EOF (`function($x)<n`) now fail with `S0203`.
  - Function signature validation now handles `ParamType::Json` and regex values for function parameters,
    and avoids UTF-8 slicing panics on multi-byte characters in signatures.
- **Built-in conformance and panic fixes**:
  - Fixed UTF-8 slicing panics on multi-byte characters in `$fromMillis`, `$parseInteger`, and `$formatNumber`,
    and non-ASCII digit panics in `$toMillis`.
  - Fixed `$trim` to trim/normalize only ASCII `[ \t\n\r]` (preserving `\u00A0` like `jsonata-js`).
  - Fixed `$number` radix parsing (`0x`/`0o`/`0b`) to reject signed prefixes like `0x+10` and support
    values above `i64::MAX`.
  - Fixed `$formatBase` to use round-half-to-even for both value and radix and handle non-finite/large values.
  - Fixed `$formatNumber` multi-group pictures (`#,###,###`) and irregular grouping patterns (`#,0,0`).
  - Fixed `$sort` comparator to use `f64::total_cmp` (preventing panics on `NaN`).
- **Python, CLI, C, and WASM polish**:
  - Consistent `ValueError` (instead of bare `UnicodeEncodeError`) for lone surrogates across
    `JsonataExpression.compile`, `evaluate`, `JsonataData.from_json`, `evaluate_json`, and `evaluate_json_or_none`.
  - Preserved `LAST_ERROR` across re-entrant C host-function callbacks.
  - Escaped lone-surrogate stand-ins in CLI parser errors and WASM `analyze()` output; handled
    `BrokenPipe`, invalid UTF-8 files/stdin, and deep JSON `RecursionError` cleanly in both CLIs.

### Security

- Enforce configured depth limits on compilable expressions and leaves, and
  sequence limits when array constructors append values across evaluation paths.

- **C FFI panic and integer-truncation hardening**: wrapped all remaining C ABI entry points
  (`jsonata_bind_var`, `jsonata_free_expr`, `jsonata_free_string`, `jsonata_last_error_message`,
  `jsonata_last_error_code`, `jsonata_set_limits`) in `catch_unwind` guards so panics cannot unwind
  across `extern "C"`, and saturated `u64` limits to `usize::MAX` on 32-bit targets instead of
  silently truncating.
- **Unbounded recursion and DoS guards**:
  - Added explicit nesting depth caps to JS regex parsing (`MAX_REGEX_DEPTH = 250`) and function
    signature parsing (`MAX_SIGNATURE_DEPTH = 64`), and guarded infinite recursion on non-finite
    numbers in `$formatInteger` word/letter formatting.
  - Added `stacker` stack guards to `JValue` display/serde conversions, `$spread`, VM execution,
    and Python host-function conversion; capped `pyhost`/`pystack` host stack reservation to 16 MiB
    and made Python callback/evaluator TLS state panic-safe via RAII guards.
  - Enforced `max_sequence_length` (`D2015`) and timeout/cancellation checkpoints in `$split`,
    `$match`, `$spread`, `$append`, `$zip`, `$keys`, and VM filter/field loops.
  - Capped retained capacity of the thread-local JSON parser scratch buffer at 4 MiB so large
    payloads do not permanently pin memory in thread pools.
- **GitHub Actions workflow hardening**: eliminated shell injection vectors by passing workflow
  inputs/outputs/refs via `env:`, anchored semver validation regexes, scoped `GITHUB_TOKEN`
  permissions per job, added `--redact` to `gitleaks`, prevented `create-github-release` from
  running on dry runs or failed publishes, and updated `SECURITY.md` to cover `2.3.x`, WASM
  bindings, and vendored `libmimalloc-sys`.

## [2.3.4] - 2026-12-16

### Added

### Changed

### Deprecated

### Removed

### Fixed

### Security

- **`jsonatapy.json_loads` and `json_dumps` no longer use orjson**: they used to switch to
  orjson whenever it was installed, which carried orjson's unpatched flaws disclosed in December
  2026 into jsonatapy. One of them lets crafted JSON be read back under a different key (for
  example a forged `"admin"` field). Both functions now always use Python's standard `json`
  module, so their output no longer depends on whether orjson is installed. If you had orjson
  installed, `json_dumps` now writes the standard library's format (`", "` and `": "`
  separators, non-ASCII as `\uXXXX`, `NaN` and `Infinity` as bare tokens rather than `null`),
  and raises `TypeError` for values orjson converted itself, such as `datetime`, `UUID`,
  dataclasses, enums and numpy values. Call `orjson` or `json` yourself if you need either.
- **Deeply nested JSON input no longer crashes the process on small thread stacks**: JSON text
  nested 1000 levels deep, a 2KB input, read through `JsonataData.from_json`, `evaluate_json` or
  the C API on a thread with a 512KB stack, overflowed the stack and aborted the process. Reading JSON
  now moves to a fresh stack segment when it runs low, as evaluation already did.

## [2.3.3] "Full jsonata-js 2.3.3 conformance" - 2026-12-11

### Added

- **Lazy signature modifiers**: a function signature can now combine modifiers as jsonata-js
  does, so `n+?` takes as few arguments as the parameters after it leave, and `n??` (or `n-?`)
  is an optional parameter that does the same. They used to be rejected as invalid signatures.
  Modifiers that jsonata-js also rejects, such as `n++`, are still an error (here when the
  function is called; jsonata-js rejects them when the expression is compiled).

### Changed

- **Conformance target is jsonata-js 2.3.3**: the reference suite moves to jsonata-js 2.3.3
  (7 new cases, 2020 in all), and `jsonatapy.__jsonata_version__` is now `"2.3.3"`. All of its
  cases pass on both the bytecode VM and the tree-walker.

### Deprecated

### Removed

### Fixed

### Security

- **Signature matching no longer slows down sharply on long signatures** (jsonata-js 2.3.3,
  GHSA-rh36-2cjc-63v9): jsonata-js matched a call's arguments to a signature with a
  backtracking regex, so a signature with several `+` or `?` parameters could keep it busy
  for a very long time. jsonata-core matched them with the `regex` crate, which doesn't
  backtrack but still slowed down sharply on long signatures, so an expression could keep
  it busy too: calling a lambda declared with 2,560 optional parameters took 15 seconds,
  5,120 took over two minutes, and rejecting a call to 1,280 took 7 seconds. Signatures are
  now matched with jsonata-js 2.3.3's new matcher, ported, which takes time roughly
  proportional to the parameters times the arguments, and does each of those in
  milliseconds. Arguments match the same parameters, and errors point at the same argument,
  as before. Calls to built-in functions also check their arguments a little faster.

## [2.3.2] "/^Conformant$/" - 2026-12-08

**Full jsonata-js 2.3.2 conformance.** The reference suite moves to jsonata-js 2.3.2, and all
**2013/2013** of its cases pass on both the bytecode VM and the tree-walker, with no known
divergences. That includes the cases with unpaired surrogates, which now work in expression
strings, and 2.3.2's `$substring` and `$pad` changes.

Regular expressions now behave as JavaScript's `RegExp` does: look-ahead, look-behind and
backreferences work, patterns are read by JavaScript's grammar (legacy syntax included), and
text is matched by UTF-16 code units. On 50,000 generated patterns, results equal JavaScript's
in 99.95% of cases.

Thanks to @NirRosh, who reported the look-around (#337) and empty-class (#338) differences and
wrote the fixes for both (#339, #340); the new regex engine is built on his look-around
fallback. Thanks to @Tangerinedream13, whose review of #340 found the `\K` panic, the
non-JavaScript syntax the fallback accepted, the `[\w-.]` class bug and the short-input
backtrack limit, all fixed in this release.

### Added

- **Unpaired surrogates in expressions**: a `\u` escape for half of a surrogate pair, such as
  `'\uD800'`, is now kept as one character, as in jsonata-js, instead of failing with S0104.
  `$length`, `$substring` and `$pad` count it as jsonata-js does, it comes back as the surrogate
  in a Python `str`, and JSON output writes it as `\ud800`. `$encodeUrl` and
  `$encodeUrlComponent` raise D3140 for it, as jsonata-js does. Rust callers get a stand-in
  character in the string; the new `jsonata_core::surrogate` module converts it. See
  [Compatibility](https://txjmb.github.io/jsonata-core/compatibility/) for the edge cases that
  still differ.
- **Regex look-ahead, look-behind and backreferences** (`(?=`, `(?!`, `(?<=`, `(?<!`, `\1`,
  `\k<name>`), which jsonata-js accepts and the `regex` crate rejects: `$match(s, /\d+(?= USD)/)`
  used to fail with "Invalid regex" (#337). Such patterns run on `fancy-regex`, which
  backtracks; every other pattern stays on the linear-time `regex` crate. A search that takes
  more than a million backtracking steps from one start position, or that has to keep about a
  million positions to backtrack to, stops with an error, where JavaScript could hang.
  Thanks to @NirRosh, who reported this and wrote the fallback (#340).

### Changed

- **Rust API: regex matches can hold half of an astral character.**
  `functions::string::RegexMatch`'s `text` and `groups` are `Cow<str>`, since a match on text
  with an emoji is taken from its UTF-16 code units (see Fixed). `JsRegex` is
  `#[non_exhaustive]` and has a `LinearLines` variant, and `JsRegex::find_at` expects text
  already split into code units; `RegexMatches` and `JsRegex::is_match` do that for you.
- **Unpaired surrogates in Python input raise one `ValueError`**: a `str` holding half a surrogate
  pair in input data, bindings or a host function result used to raise a `TypeError` or a raw
  `UnicodeEncodeError`, depending on where it was. It now raises a `ValueError` that names the
  character and its position (the codec error is its cause).
- **Conformance target is jsonata-js 2.3.2**: the reference suite moves to jsonata-js 2.3.2,
  and `jsonatapy.__jsonata_version__` is now `"2.3.2"`. All of its cases pass.
- **`$substring` with an undefined start returns `""`**, as it does in jsonata-js 2.3.2:
  `$substring('abc', $missing)` used to return `"abc"`.

### Deprecated

### Removed

- **`jsonatapy._jsonatapy.compile` is now `_compile_expression`**: the private native module
  exports it under that name, so `jsonatapy/__init__.py` no longer imports a function named
  like the `compile()` built-in (which Socket reports as "Uses eval"). The public
  `jsonatapy.compile()` is unchanged; only code importing `jsonatapy._jsonatapy.compile`
  directly needs the new name.

### Fixed

- **`timeout_ms` and a `CancelToken` stop a long regex search.** A look-around or
  backreference pattern that runs out of backtracking budget is retried at each start
  position. On a long string that can take seconds, as it does in JavaScript, and nothing
  checked the timeout or cancel token in between. It now stops with D1012 or U1003.
- **A quantified empty group** in a regex (`()*`, `(?:)*`, `(){0,2}`) now compiles on the
  look-around path, where it failed with "Invalid regex". With a minimum of zero, its group
  stays unset (null), as in jsonata-js.
- **Regexes are read as JavaScript reads them** (#341): jsonata-js hands a regex literal to
  JavaScript's `RegExp`, and this engine now parses it by the same grammar, legacy syntax
  included, before handing it to the Rust crates, which read many patterns differently.
  - `.` no longer matches `\r`, U+2028 or U+2029, and `^`/`$` with the `m` flag treat `\r` as a
    line break: `$contains("a\rbb", /a.bb/)` is now `false`, as in jsonata-js.
  - `$split` with a regex walks the matches as `$match` does, so a separator that matches an
    empty string after the first match (`/x*/`, `/(?<=\d)/`) is D1004, as in jsonata-js.
  - JavaScript's legacy syntax works: `a{,2}`, a lone `]` or `}`, `\cA`, octal escapes (`\0`,
    `\12`), `\8`, and identity escapes like `\q` or `\K`. `[a&&b]`, `[a~~b]` and `[[]` are
    plain classes, and a `-` next to `\w`, `\d` or `\s` in a class is a hyphen
    (`/[\w-.]+/`). Thanks to @Tangerinedream13, whose review of #340 found these (and the
    `\K` panic, now read as a literal `K` as JavaScript reads it).
  - Patterns JavaScript rejects are errors here too: `a++`, `(?i)a`, `(?>a)`, `(?P<n>a)`, `a**`.
    `\h` and `\p{L}` no longer have their Rust meaning.
  - A backreference to a group that didn't take part matches the empty string, a quantified
    look-ahead (`/a(?=b)*/`) is accepted, and the `i` flag folds case JavaScript's way on the
    look-around path too. A class range with an emoji at one end (`[😀-😏]`) is out of order,
    as in JavaScript, and a group name can hold `\u` escapes.
  - A group that holds only assertions can take a quantifier, as in JavaScript:
    `/(?:(?<=a))*b/` and `/(?<=((?<=a))?)b/` used to fail with "Invalid regex".
  - A backreference inside its own group matches the empty string, as in JavaScript, where it
    matched what the group took in an earlier iteration: `$match("aab", /(a\1)+b/)` is
    `"aab"`, not `"ab"`.
  - Text with an emoji or another astral character is matched by UTF-16 code units, as
    JavaScript matches it: `/^.$/` doesn't match `"😀"`, `$match("a😀", /./)` gives three
    matches, and a surrogate escape (`\uD83D`, `[\uD800-\uDFFF]`) matches half of an emoji,
    which comes back as an unpaired surrogate. So `[\uD800-\uDFFF]` finds and strips emoji as
    in jsonata-js.
  - With the `m` flag, `^` and `$` also match at U+2028 and U+2029 and between `\r` and `\n`,
    as in JavaScript: `$match("a\u2028b", /^b/m)` finds `"b"`. On Windows line endings a
    pattern that can match the empty string there now finds that match too, so
    `$match("a\r\nb", /^.*$/m)` is D1004, as in jsonata-js.
  - A large repetition count no longer fails with "Invalid regex" in most cases:
    `/a{0,1000000}/` and `/.{0,60000}/` compile, and `/a{4294967296}/` never matches, as in
    JavaScript. The compatibility page lists the edge cases.
  - On 50,000 generated patterns, results equal JavaScript's `RegExp` in 99.95% of cases. The
    remaining differences, mostly which groups stay unset in a repeated group, are listed in
    [Compatibility](https://txjmb.github.io/jsonata-core/compatibility/#regular-expressions).
- **`$substring` with a fractional start or length matches jsonata-js**: the end of the slice
  is now worked out before either number is truncated, so `$substring('abcd', 1.5, 1.5)` is
  `"bc"` (it was `"b"`) and `$substring('abcd', -1.5, 1)` is `""` (it was `"d"`).
- **`[]` and `[^]` in a regex mean what they mean in jsonata-js**: `[]` is a class that
  matches nothing and `[^]` one that matches any character, newline included. The regex
  crate read `[]*-[]` as a class of `]`, a range and `[`, so `$contains("Over 2.5", /^[]*-[]/)`
  was `true` (jsonata-js: `false`), and `/[]-[]*$/` and `/[^]/` failed with "Invalid regex".
  (#338, #339) Thanks to @NirRosh for the report and the fix.

### Security

- **`$substring` and `$pad` use memory in proportion to their result** (jsonata-js 2.3.2,
  GHSA-5x6m-5jx3-q68p): `$substring` no longer copies the whole string into a list of
  characters to take a slice of it, and `$pad` no longer copies its pad string. `$length`
  already counted without copying, and `$pad` already built only the padding it needed, so
  the memory exhaustion jsonata-js fixed (a long pad string repeated once per padding
  character) did not affect jsonata-core.
- **jsonatapy no longer reads freed memory when a list changes while it is converted**: an
  element that isn't a built-in `int`, `float` or `str` is converted through its `__index__`
  or `__float__` method. If that method cleared, extended or replaced the list being passed in,
  conversion read past the list's end or read a freed list, which could crash Python with a
  segfault. Conversion now keeps each list alive while reading it and stops at its current
  length, the way Python's own list iteration does. (#342)
- **serde_json is now at least 1.0.157**, which fixes RUSTSEC-2026-0649, RUSTSEC-2026-0650
  and RUSTSEC-2026-0659. jsonata-core doesn't use `RawValue`, so the engine wasn't exposed,
  but the raised minimum keeps the patched version in every build that depends on this crate.
  The cargo-audit CI job, which could not fail before, now fails on a reported advisory. (#343)

## [2.3.1] "Full jsonata-js 2.3.1 conformance" - 2026-12-03

### Added

- Playground discoverability: the playground now leads the README (link,
  badge and screenshot), has a Playground tab and a site-wide banner in the
  docs, and is the Playground link in the PyPI project URLs. The playground
  page has a search-friendly title and description, a canonical URL, Open
  Graph and Twitter card tags with a preview image, and WebApplication
  structured data. A root `sitemap.xml` on GitHub Pages lists the playground
  and the stable docs (`scripts/write_pages_sitemap.py`, written by the
  playground, docs and release workflows), and every docs version names its
  `stable/` page as canonical (mike `canonical_version`).
- Browser playground (`playground/`): try expressions live in the browser on
  jsonata-core compiled to WebAssembly, with a side-by-side benchmark against
  jsonata-js 2.3.0. Published to GitHub Pages under `/playground/` by the new
  `playground.yml` workflow, which also builds the WebAssembly module on pull
  requests that touch the core.
- `bindings/wasm`: the small wasm-bindgen crate behind the playground (not
  published).
- Playground version pickers: choose the jsonata-core build (`main` and
  recent releases) and the jsonata-js version to benchmark against.
  `python3 playground/dev.py` builds and serves it locally in one step.
- `parser::trace`: an expression's tokens with their source spans, its raw
  syntax tree and the span of any syntax error, for tooling. The playground
  uses it for syntax highlighting (coloured by the engine's own tokenizer,
  with the syntax error underlined) and an Explain tab that breaks the
  expression down step by step, regex101-style.

### Changed

- The crate now builds for `wasm32-unknown-unknown`: there, `$now()` and
  `$millis()` read JavaScript's `Date.now()` (`SystemTime` panics in browser
  WebAssembly), and `$random()`/`$shuffle()` draw from
  `crypto.getRandomValues` through getrandom's `wasm_js` backend. Other
  targets are unchanged and gain no dependencies.

### Deprecated

### Removed

- **The MCP server (`jsonatapy mcp`) and the `mcp` extra are removed.**
  The server wrapped the same evaluation the CLI offers, and its `fastmcp`
  dependency tree (about 60 packages) drove most of the package's
  supply-chain alerts and dependency security updates. Agents can run the
  `jsonatapy` CLI directly. `jsonatapy mcp` now prints a removal notice and
  exits 2; `pip install 'jsonatapy[mcp]'` installs plain `jsonatapy` with a
  warning that the extra does not exist.
- The `dev`, `bench` and `docs` extras are no longer published with the
  Python package. They held contributor tooling (pytest, mypy, matplotlib,
  mkdocs and their dependencies), and supply-chain scanners such as Socket
  counted that whole tree against `jsonatapy`. They are now uv dependency
  groups for working in a checkout (`uv sync --group bench`, and so on), and
  `jsonatapy` itself still has no required dependencies. The source
  distribution and crate also stop shipping two stray repository folders
  (`.serena/`, `site-root/`).

### Fixed

- Conformance with jsonata-js 2.3.1: the reference suite moves to 2.3.1 and
  every case passes on both the compiled and the tree-walking path.
  `__jsonata_version__` is now `"2.3.1"`, and the playground benchmarks
  against jsonata-js 2.3.1 by default.
- `$spread` keeps a function inside an array instead of dropping it, so
  `$spread([$string, {"a": 1}])` has two items, the function first, as in
  jsonata-js. A function is never taken apart, so a built-in or registered
  function can't be reached without its signature (jsonata-js 2.3.1,
  GHSA-hq59-fr42-mc8m; functions here were never taken apart, only dropped).
  An array nested in the argument is now spread too: `$spread([[{"a": 1,
  "b": 2}]])` is `[{"a": 1}, {"b": 2}]`, not the nested array unchanged.
- A predicate or group-by straight after an order-by in a path that binds
  variables now sees those variables: `list@$x^(>$x.v)[$x.v > 1].$x.n` and
  `list#$i^(>v){n: $i}` used to give nothing and `{}` (jsonata-js 2.3.1,
  #886).
- The tail-call fix in jsonata-js 2.3.1 (#885), which kept a predicate,
  group-by or `[]` on a call at the end of a function body, needed no change
  here; its new reference cases pass.
- `$exists($)` now asks whether the context value is there, as in jsonata-js.
  It used to return false for every context, so a filter such as
  `arr[$exists($)]` dropped every element and `arr.$exists($)` gave all
  false (#331). Thanks to @NirRosh for the report, with a minimal
  reproduction and a side-by-side comparison against jsonata-js.

### Security

## [2.3.0] "Full jsonata-js 2.3.0 conformance" - 2026-11-28

Conforms to jsonata-js 2.3.0: all 1972 cases of the jsonata-js 2.3.0 reference
suite pass, with no known divergences, on both the default path and the forced
tree-walker. The JavaScript-only checks in jsonata-js's implementation tests are
triaged in `tests/python/test_implementation_parity.py`: 151 are ported and 46
don't apply to a Python or Rust host, each with its reason.

### Added

- Template strings, from jsonata-js 2.3.0 (#860): `«Hello, {name}!»` or
  `<<Hello, {name}!>>` joins its text and the value of each embedded
  `{expression}`, cast to a string as `&` casts its operands. Templates
  nest inside `{}`; `\{`, `\}`, `\<`, `\>`, `\«` and `\»` escape the
  delimiters in the text, and an unescaped `}` there is S0108. A template
  with no `{}` in a path step stays a string (`Account.Order.«OrderID»` is
  `"OrderID"` per order) rather than naming a field. A template that isn't
  closed is S0107. `<<` opens a template only where an operand starts, so
  `"a"<<<b>>` is `"a" < <<b>>`. The default path compiles templates as well
  as the tree-walker.
- Functions cross the Python host boundary both ways, as between jsonata-js
  and JavaScript. A JSONata function in a host function's arguments arrives
  as a callable that applies it, and a Python callable in a host function's
  result or in the bindings is a JSONata function: a custom matcher for
  `$match`, `$split`, `$replace` and `$contains`, a closure, or the methods
  of an object (`$counter(0).inc().value`). They used to arrive as `None`,
  and a callable in a result or a binding was an error. In Rust, `HostCtx`
  gives a host function `call_function` and `function_value`.
- `$split` and `$contains` take a custom matcher function, as `$match` and
  `$replace` do. A matcher's `next` can be a host function.
- A transform copies its input with a host override of `clone`, or a `clone`
  in the bindings, as jsonata-js does; a `clone` binding that isn't a
  function is T2013.
- `$clone`, the jsonata-js builtin that deep-copies an object or array
  through JSON (`JSON.parse($string(arg))`), so a function inside it becomes
  `""`. It was T1006. `register("clone", f)` still works and is the host `clone`
  a transform copies with.
- Python 3.14 and 3.15 wheels for every platform, tested in the release pipeline and CI. The backfill workflow (`release-macos-backfill.yml`, now "Backfill Release Wheels") can add wheels for chosen Python versions and platforms to an already published release.

### Changed

- A host function passed to `$map`, `$filter`, `$each` and the other
  higher-order functions gets only as many of (value, index, array) as it
  declares, as jsonata-js reads a JavaScript function's `length`: the
  positional parameters before the first default, `*args` or keyword-only
  one. `$map([1, 4], $sqrt)` with `math.sqrt` works; it raised "takes exactly
  one argument (3 given)". A `*args` callable now gets one argument, as a
  JavaScript `function(...args)` does, and one `inspect.signature` can't
  read still gets every argument.
- Names follow jsonata-js's tokenizer: a name runs up to whitespace or an
  operator character, so `a€` and `bar»` are names (they were S0204). A `/`
  after `.`, `..` or `|` starts a regex, as it does after other operators.
- A string literal that ends in a backslash raises S0103 (an illegal
  escape), as in jsonata-js, rather than S0101.
- A regex literal is scanned as jsonata-js scans it: it ends at the first
  `/` outside brackets, so `/[/]/` is one regex; an unmatched bracket or a
  missing closing `/` is S0302 (it was S0101, or accepted), an empty `//` is
  S0301, and only `i` and `m` are flags.
- The input ending where an operand should be is S0203 when a token is
  expected after it (`(`, `[1,`, `$f(`, `«a {`), as in jsonata-js, and
  S0207 otherwise (`1 +`). It was always S0207.
- `__jsonata_version__` is `2.3.0`: every case of the jsonata-js 2.3.0
  reference suite passes.

- Behavior follows jsonata-js 2.3.0 in these cases:
  - `$split` and `$replace` return undefined when the pattern is undefined
    (jsonata-js #831). They used to raise T1010 or an uncoded error.
  - `**` no longer returns functions, the same as `*` (jsonata-js #873):
    `[[$sum].**]` is `[]`.
  - The boolean cast raises D1001 when it reads an infinite number: the
    `and`/`or` operands, a condition, `?:`, `$boolean`, `$not`, predicates,
    and `$filter`, `$single` and `$sift` (jsonata-js #857).
    `(1e308 * 10) and true` used to be `true`. NaN is now false there, as in
    jsonata-js; `(0/0) and true` used to be `true`.
  - A computed index that selects one array returns that array when another
    predicate follows, as a literal index does (jsonata-js #861):
    `$arr[$i][0]` is `4` for `$arr = [[1,2],[4,5]]` and `$i = 1`, not `[4,5]`.
  - A constructed array stays one value in a tuple stream (jsonata-js #841):
    `orders#$i.[items.sku]` keeps each order's array instead of flattening it,
    and so does `foo.[$, 9]#$k`.
  - The transform operator runs its update and delete clauses, and checks
    their types, for every match, including scalars and arrays, so
    `|a.b|"s"|` raises T2011 and `|a.b|{}, 5|` raises T2012. A `null` update
    raises T2011 instead of being ignored.
  - A path step after a group-by reads the grouped object as one value
    (jsonata-js #838): `n.m{k: v}.a` is the group's `a` entry, and
    `o{c: b}.$keys()` lists the group's keys. `o.b{"k":$}[].k` used to be
    `{}`.
  - `$formatNumber` formats the shortest decimal that converts back to the
    number, as XPath F&O 3.1 section 4.7.5 says, and rounds that decimal
    exactly (jsonata-js #868, #865). An exponent mantissa that rounds up is
    scaled back down, so `$formatNumber(9.99, '0.0e0')` is `1.0e1`, not
    `10.0e0`. Long fractions no longer show the double's binary value:
    `$formatNumber(0.1 + 0.2, '0.##################')` is
    `0.30000000000000004`, not `0.300000000000000044`.
  - `$formatNumber` gives the `NaN` and `infinity` properties of the decimal
    format for a NaN or infinite number from a binding, and for a number that
    overflows when scaled by `%` or `‰`: `$formatNumber(1e308, '0%')` is
    `Infinity%`. Both properties can be set in the options object.
  - `$formatInteger` is exact above the 64-bit integer range (jsonata-js
    #864): `$formatInteger(1e21, '#,##0')` is
    `1,000,000,000,000,000,000,000`. It used to saturate at
    `9,223,372,036,854,775,807`.
  - `$fromMillis` writes fractional seconds as the digits of a fraction,
    padded and truncated on the right (jsonata-js #855): 30 ms with `[f01]`
    is `03`, not `30`, and a one-digit `[f]` shows up to three digits.
  - `$fromMillis` gives both parts of a negative timezone offset its sign
    (jsonata-js #856): `-0330` is `-03:30` and moves the time back three and
    a half hours. It was read as `-4` hours and `-30` minutes.
  - `$fromMillis` formats a date outside JavaScript's range, or with a
    timezone that isn't a number, as jsonata-js 2.3.0 does (#869): its
    digits are `NaN` and its names, words, roman numerals and letters are
    empty. `$fromMillis(1e20, "[Y0001]")` is `0NaN`; it used to raise
    "Invalid timestamp". A timezone too large for a 64-bit integer is also
    treated as not a number, where jsonata-js still formats its digits.
  - `$toMillis` matches a timestamp against its picture with jsonata-js
    2.3.0's linear-time matcher (#869) instead of a generated regex. Long or
    adversarial pictures no longer take minutes, and every case of the
    reference suite's `parseDateTime` group now matches jsonata-js. Along
    with it:
    - a negative offset with minutes, such as `-03:30`, gives its sign to
      both parts (#856); it was read as `-02:30`
    - a month or day name that isn't written as the picture asks (say
      `january` for `[MNn]`) counts as not given, as in jsonata-js, rather
      than raising D3136 straight away
    - a width modifier is read like JavaScript's `parseInt`, so `[Y,5x]`
      has a width of 5; a negative maximum matches nothing, and one that
      isn't a number fixes no width
    - truncated names that collide resolve to the last, as jsonata-js's
      lookup does: `Ju` with `[MNn,2-2]` is July
    - roman numerals in the wrong case under `[YI]` give NaN, and letters
      are read as JavaScript numbers, so a long run doesn't overflow
    - a number directly after another only fixes the earlier one's width
      when it is in digits
- `$parseInteger` removes every grouping separator of the picture, not only
  commas (`$parseInteger('1.234.567', '#.##0')` is `1234567`), and gives NaN
  for a word it doesn't know instead of raising D3136, as jsonata-js does.

### Deprecated

### Removed

- Python 3.10, which reached end of life in October 2026. `requires-python` is
  now `>=3.11`, and releases build and test wheels for 3.11 through 3.15.
  jsonatapy 2.2.x stays installable on 3.10. The `mcp` extra and the charts
  in the `bench` extra lose their 3.11-only markers, since every supported
  Python now meets them.

### Fixed

- `$random()` returns a number in [0, 1). It raised T1006. As a callback it
  is T0410, as in jsonata-js, since its signature takes no argument.
- On the right of `~>`, a call missing its `$` (`x ~> count()`) evaluates
  the left side first, as jsonata-js does, so an error there comes first:
  `[0..100].([0..100]) ~> count()` with a 1000-item sequence limit is D2015,
  not T1005.
- The docs said a compiled expression can be shared across threads. It
  belongs to the thread that compiled it: the thread-pool examples now
  compile one per worker.
- `&` raises D3001 for a number that isn't finite (`"" & 1/0`), from
  `$string`, as jsonata-js does. It was an uncoded type error.
- `$formatNumber` scales a negative number by the percent or per-mille sign
  of the sub-picture it uses: `$formatNumber(-0.5, "0;0%")` is `50%`, not
  `0%`. Both sub-pictures are checked for errors whatever the number's sign,
  so `$formatNumber(1, "0;0%e0")` raises D3092. With a custom `zero-digit`,
  optional zeros are dropped as they are with `0`:
  `$formatNumber(1.5, "#.##", {"zero-digit": "٠"})` is `١.٥`.

### Security

## [2.2.17] - 2026-11-28

### Added

### Changed

### Deprecated

### Removed

### Fixed

- The transform operator (`~> | location | update |`) now changes only the
  objects its location matches, by identity, as jsonata-js does. It used to
  match by value, so `{"b":{"a":1},"c":{"a":1}} ~> | b | {"x":2} |` changed
  `c` too. Matches now also apply in order, each to the object as earlier
  matches left it, and the delete clause sees the object after its update.
  A location that matches an object outside the input's copy (one it built,
  such as `{}` or `$merge([a])`) raises D1014, as in jsonata-js 2.3.0.
- Inputs that panicked or exhausted memory now give a result or a coded
  error, following the limits jsonata-js 2.3.0 added for them:
  - `$pad` raises D2016 when the padding would exceed 1e7 characters
    (jsonata-js #832). A huge width no longer saturates to 2^31 and
    allocates gigabytes.
  - `$formatInteger` (and date/time pictures) format numbers above 1e7 as
    decimal digits instead of roman numerals, so `$formatInteger(-1e15, 'i')`
    no longer tries to build 1e12 `M`s.
  - A date/time width modifier above 100 raises D3142, so `[Y,600000000]`
    no longer divides by zero and `[f,150000000]` no longer builds a
    150-million-character string. `[Y,100]` no longer panics on `10^100`.
  - `$parseInteger('12', '١')` (ASCII digits with a picture in another digit
    family) no longer panics, and `$fromMillis(0, '[fN]')` raises D3133
    instead of panicking.
  - `$toMillis` returns undefined, without building the regex, when the
    timestamp is shorter than the picture needs or matching it would be too
    large, so a picture with 100,000 markers or a 10-million-character
    literal no longer exhausts memory.

### Security

## [2.2.16] - 2026-11-27

### Added

### Changed

- Updated Rust dependencies: `regex` 1.13.1 → 1.13.2, `regex-syntax` 0.8.11 → 0.8.12,
  `rand` 0.10.3 → 0.10.4 and `clap` 4.6.7 → 4.6.9. (#297)

### Deprecated

### Removed

### Fixed

- Python wheels now build mimalloc v3.4.5 (vendored `libmimalloc-sys` with
  updated sources) instead of v3.3.2, fixing two allocator crashes (#298). On
  macOS, v3.3.2 kept its thread heap in fixed thread-specific-data slots that
  every mimalloc v3 copy in the process shares, so importing jsonatapy before
  pyarrow 24.0.0 (or chdb) made the first `compile()` segfault or hang. On
  every platform, a crash followed once the first thread that used jsonatapy
  had exited (microsoft/mimalloc#1287). Only the PyPI wheels and sdist get the
  vendored copy: Rust users who enable the optional `mimalloc` feature from
  crates.io still build v3.3.2 until `libmimalloc-sys` ships mimalloc >= 3.4.5.
  Thanks to @dotsonwells-vynca for the report, whose clean reproduction and
  import-order and version matrix made the cause quick to find.

### Security

## [2.2.15] - 2026-11-18

### Added

### Changed

- **Breaking for Rust users of the AST:** `parser::Parser::parse` now returns the finished
  tree, with ancestry resolved, as `parser::parse` does, and `ast_transform::resolve_ancestry`
  is no longer public. `BinaryOp` has the raw path operators `Map`, `Filter` and `KeepArray`,
  and `AstTransformError` has `Syntax`, so an exhaustive match on either needs the new arms.
  `PathStep` has a `runs_on_nothing` cache field (`StepCache::default()` in a struct literal).
  This doesn't call for a major version: the AST is an internal representation, not a
  supported API. `parse()`, `Expression::compile`, the C API and the Python package are
  unchanged, so the release stays on 2.x.
- **Less per-call work from the #254 and #260 fixes**
  ([#288](https://github.com/txjmb/jsonata-core/issues/288)). The closure that wraps a function
  argument no longer copies the function's parameter names, and whether a step's filters run on
  nothing is worked out the first time the step runs and kept on the step.

### Deprecated

### Removed

- **The `chrono` dependency.** RUSTSEC-2026-0543 marks it unmaintained, with no fixed
  release. The date arithmetic `$fromMillis`, `$toMillis` and `$now` need (UTC calendar
  dates, weekdays, ISO week numbers) is now a small calendar type in `src/datetime.rs`,
  computing on the proleptic Gregorian calendar as JavaScript's `Date` does. Output is
  unchanged except at the edge below.

### Fixed

- **`$now()` and `$millis()` report one timestamp per evaluation, as in jsonata-js**
  ([#294](https://github.com/txjmb/jsonata-core/issues/294)). The clock was read on every
  call, so two calls in one expression could disagree.
- **`$fromMillis` takes the whole range of a JavaScript date**, ±8.64e15 milliseconds
  (years -271821 to 275760). It stopped at chrono's ±262143 years.
  It also takes a fraction of a millisecond, dropping it as JavaScript's `Date` does, where it
  raised "requires an integer".
- **`$toMillis` returns what jsonata-js does across its edge cases**
  ([#295](https://github.com/txjmb/jsonata-core/issues/295)). With a picture, the timestamp is
  built as `Date.UTC` builds it: a field past its range carries into the next (`"2018-02-30"`
  with `"[Y]-[M]-[D]"` is 2 March, hour 24 is the next midnight, month 13 is January of the
  next year), a two-digit year is in the 1900s, a day of the year past the year's end keeps
  the parsed year, and a component of 0 counts as not given when choosing the date and time
  types, as jsonata-js's truthiness test does (so `"0:33 am"` with `"[h]:[m] [P]"` is D3136).
  Components the picture leaves out come from the evaluation's timestamp, and the timezone
  offset is applied in floating point. Without a picture, the timestamp is read as
  `Date.parse` reads it: a day up to 31 carries over, `T24:00:00` is the next midnight, and
  the pattern that decides D3110 is jsonata-js's own. A date past JavaScript's range, a month
  or day of 0, a month over 12 or a day over 31 is NaN, as in jsonata-js (`nan` in Python);
  these were D3136 or D3110. A fraction or a numeric offset with no time is NaN, as
  V8's `Date.parse` gives, except that V8's fallback parser reads `"2018.5"` as 1 May and
  `"2018-01.5"` as 5 January, which are NaN here. A date-time with no offset is still read as
  UTC, where `Date.parse` uses the host's time zone.
- **Arithmetic checks each operand in jsonata-js's order.** A NaN operand is T2001/T2002
  (`(0/0) + 1` returned undefined), and the left side is checked before the right, so
  `"a" + (1/0)` is T2001 rather than D1001.
- **`$type` and `$number` on NaN and Infinity match jsonata-js.** `$type` of NaN (such as an
  invalid `$toMillis` date) is `"object"`, and of Infinity is D1001. `$number` returns any
  number as it is, so `$number(1/0)` is Infinity rather than D3030.
- **Week numbers and day of the year for years 0 to 99 match jsonata-js**, which reads those
  years as 1900 to 1999 when it works them out (`Date.UTC`).
- **`$encodeUrl` and `$encodeUrlComponent` encode what JavaScript's `encodeURI` and
  `encodeURIComponent` do.** `$encodeUrl("a b")` is `"a%20b"`, where it was `"a b"`: only
  control characters were encoded. `$encodeUrlComponent` no longer encodes `-_.!~*'()`.
- **`$now(picture, timezone)` formats the time as `$fromMillis` does, as in jsonata-js.** It
  was T0410.

- **A `[]` after a group-by on a path keeps the `~>` result an array, as in jsonata-js**
  ([#292](https://github.com/txjmb/jsonata-core/issues/292)). `o.b{"k":$}[] ~> $map(f)` is
  `[{"k":1}]`, where it was `{"k":1}`; a `[]` before the group-by (`o.b[]{"k":$}`) still keeps
  nothing there. `$filter` of a single value gives a one-item sequence, as in jsonata-js, so
  `o.b{"k":$}[] ~> $filter(f)` keeps the array too. In the Rust AST, such a `[]` is now a `KeepArray` stage on a one-step path
  around the `ObjectTransform`, not a stage of the path's last step.
- **A builtin's partial application takes the parameters jsonata-js's function declares**
  ([#292](https://github.com/txjmb/jsonata-core/issues/292)). An argument past the builtin's
  parameters is dropped (`$sum(?, 1)` given `[1,2]` is 3, and `$zip(?, [1])` given `[2]` is
  `[[2]]`), and a trailing undefined one isn't passed (`$millis(?)()` and `$now(?)()` give the
  time, where they were T0410). `$string(?)` is S0208, as in jsonata-js, whose `$string`
  declares `prettify = false`, which doesn't parse as a parameter name; it was a function.

- **A group-by over a block whose path stops before its tuple step groups once, as in
  jsonata-js** ([#285](https://github.com/txjmb/jsonata-core/issues/285)). jsonata-js enters
  tuple mode only when a path reaches a tuple step, so `(%.b)[%.x]{"k":1}.k` and
  `(nope.b)[%.x]{"k":1}.k` are `1`, where they were undefined, and `nope^(d)#$i{"k":1}` and
  `c[d=9].(nope.b)[%.x]{"k":1}` and `c[d=9].d#$i^($){"k":1}` are `{"k":1}`, where they were `{}`. A path that starts with a sort
  of such a block is a tuple stream, since the sort is a tuple step itself:
  `(nope.b)[%.x]^(x){"k":1}.k` is `{}`, where it was `{"k":1}`.

- **A filter or group-by on the call after `~>` is ignored, as in jsonata-js**
  ([#286](https://github.com/txjmb/jsonata-core/issues/286)). jsonata-js applies the call and
  never reads its filters or group-by; only `[]` carries over, and a `[]` on the left side or on a
  function value on the right (`$x[] ~> $f`, `x ~> $f[]`) now keeps a single result as an array
  too. With `a` holding `[{"b":"x"},
  {"b":"y"}]`, `a ~> $map(function($v){$v.b})[1]` is now `["x","y"]` (it was `"y"`), `"z" ~>
  $append([1])[0]` is `["z",1]` (it was `"z"`), and `x#$i ~> $count(){"k": $count($)}` is 0 (it
  was T0410). This changes the result of expressions that relied on the filter; to filter the
  result, wrap the chain in parentheses: `(a ~> $map(...))[1]`.

- **A `**` step on a missing value runs its filters on nothing, as jsonata-js does**
  ([#290](https://github.com/txjmb/jsonata-core/issues/290)). `nope[**[$error("E")]]` is D3137
  and `nope[x[**[1+"a"]]]` is T2002, where both were undefined. A `*` there still runs none.
  A `*` that starts a path runs none on nothing either when more steps follow
  (`*[$error("E")].x` on a string is undefined, where it was D3137).

- **A group-by on a step that isn't a path applies where jsonata-js applies it** (stage 3 of
  [#219](https://github.com/txjmb/jsonata-core/issues/219)). On a block, `*` or other node, the
  group now runs inside the step, after the node's predicates and before the step binds its
  focus, index or ancestor: `(objs)@$v{"k": $v.p}.$v` binds `$v` to the grouped object. `#`
  turns the node's predicates into stages applied after the group, so `(objs)[false]{"k": 1}#$j`
  is undefined while `(objs)[false]{"k": 1}` is `{"k": 1}`. A `%` slot left on a step that another
  step follows, or put on a path's last step by a predicate, is never resolved and evaluates to
  nothing, as in jsonata-js, rather than failing with S0217 or resolving against an earlier step
  (`(objs)[%.%.x].p`, `a#$i[%.%.x]`, `a.b{"k": 1}[%.%.a]`). This removes the remaining pinned
  path-semantics divergences. A block whose tail binds nothing (`(%)`, `(*)`, `(%.%)`) gives the
  group plain values, and `#` after predicates on a non-path node still groups as a tuple stream
  (`%[%.x]#$i{"k": 1}` is `{}`).

- **Paths are built the way jsonata-js builds them** (stage 2 of
  [#219](https://github.com/txjmb/jsonata-core/issues/219)). The parser uses jsonata-js's binding
  powers for the path operators (`.` 75; `[`, `(`, `@`, `#` 80; group-by `{` 70; sort `^` 40) and
  leaves them as raw nodes, which `ast_transform` resolves in jsonata-js's `processAST` order.
  `-a{...}` and `a = b^(x)` now group as in jsonata-js. Calling something that isn't a function
  (`1()`, `"f"@$v()`, `[1]()`) is T1006 (T1008 for `1(?)`) when the call runs, after its
  arguments, as in jsonata-js (`1($error("x"))` is D3137), not a parse error, so a call of a filtered, sorted or grouped step now evaluates and calling a
  transform (`|x|{"z":1}|($)`) works. Where an expression has more than one path error (S0209,
  S0210, S0213, S0215, S0216, S0217), the one reported is the one jsonata-js raises first, with
  a call's arguments before its procedure: `1.b.2()` and `a[0]@$v(1.b)` are S0213. A second `#`
  on a step without other stages replaces its index (`a#$i#$j`). A `%` predicate (`x[%]`, `x[%[0]]`)
  and a `%` under `#` or `^` (`%#$i`, `%^(x)`) are left unresolved, giving undefined as in
  jsonata-js rather than S0217 or the input. `x ~> $f()#$i` is T2006. S0209, S0210 and S0213
  keep their "Parse error" prefix. Known differences: `#` after `[]` adds an index rather than
  replacing one (`x[]#$i#$j` keeps `$i`); a `[]` after `#` keeps a singleton array that
  jsonata-js unwraps (`acct.o[0]#$i[].id`); and the members of an array or object constructor
  run in order, so the first member's error is reported, where jsonata-js runs them
  concurrently.
- **Filters on a missing step run as jsonata-js runs them**
  ([#260](https://github.com/txjmb/jsonata-core/issues/260)). jsonata-js evaluates the filters
  of a step that gives nothing against `[undefined]`. A computed index of 0 now keeps that
  undefined item, so the next filter runs: `nope[$count([])][$error('E')]` is D3137 and
  `arr.nope[$count([])][$string(1,2,3)]` is T0410 (both were undefined). A predicate that makes
  no call now runs there too when an operator in it can fail its type check without the context:
  `nope[1+'a']` is T2002, `nope[-'a']` D1002, `nope['a'<1]` T2009, `nope[true<1]` T2010,
  `nope[[1..'a']]` T2004, `nope[$$.s+1]` T2001, `nope[{1:2}]` T1003 and
  `nope[{"a":1,"a":2}]` D1009 (all were undefined). The filters of a path in the predicate run
  on nothing too, as before: `nope[x[$error("E")]]` is D3137. Predicates whose operands are all
  paths from the context, such as `nope[price > 5]`, are still skipped. A compiled path step does the same:
  it runs such a filter once on a missing field, so both engines agree. Such a step leaves the
  VM's single-step shortcut for the general compiled path, with no measurable cost
  (`items[$contains(sku,'A')]` over 300,000 items times the same as before).
- **`$eval` reports an error its expression raises as D3121**, with the inner message (quoted,
  without its code), as jsonata-js does: `$eval('1+"a"')` was T2002. Only unknown functions were wrapped before. The
  engine's own guardrails (timeout D1012, cancellation U1003, depth D1011 and U1001, sequence
  length D2015) keep their codes.
- **A function passed as an argument of a call runs with a null input**
  ([#254](https://github.com/txjmb/jsonata-core/issues/254)). jsonata-js wraps each function
  argument of a call in a closure that applies it with a null input, which a builtin the function
  calls in tail position reads: `($h := function($f){ $f("x") }; $h(function($e){ $eval("a") }))`
  is now undefined (it was 5, the known gap noted under 2.2.12), and
  `($h := function($f){ $f() }; $h($string))` is `"null"`. The wrapper is a partial application
  marked as an argument closure, so the function keeps its arity, and a tail call through one
  still runs in constant stack. A tail call's arguments and the left side of `~>` are not
  wrapped, as in jsonata-js. Inside a path step, `$` in an `$eval` expression is now the eval's
  input rather than the step's item, so this holds there too, and `a.$eval("$", 7)` is 7 for
  each item (it was the item). A partial application of a builtin runs with no input, as
  jsonata-js's does, whether it is called directly or passed as an argument: `($f := $eval(?);
  $f("$"))` and `($h := function($f){ $f("$") }; $h($eval(?)))` are undefined
  ([#287](https://github.com/txjmb/jsonata-core/issues/287); they were the input and null). Its
  arguments are checked against the builtin's signature without taking one from the context, so
  `($f := $substring(?, 1); $f(5))` is T0410; jsonata-js doesn't check them at all, and fails
  inside the function (see `docs/compatibility.md`).

### Security

- `uv.lock`: `dnspython` 2.9.0 → 2.9.2 (CVE-2026-128089) and `opentelemetry-api` 1.45.1 → 1.45.2
  (CVE-2026-126360), clearing the two advisories that failed the scheduled Security Scanning run
  on 2026-11-14. Both are transitive dependencies of the optional `mcp` extra, not of the
  published crate or of the wheel, which has no runtime dependencies. Users of the `mcp` extra
  resolve their own versions and should upgrade both packages.

## [2.2.14] - 2026-11-04

### Added

### Changed

- **Compiled regexes are reused.** The same regex literal evaluated again, such as once per element
  under `$map`, no longer compiles again; each thread keeps up to 256.
- Updated Rust dependencies: `simd-json` 0.18.1 → 0.19.0, used by the default `simd` feature. (#274)
- **The `mcp` extra now needs Python 3.11 or later.** On Python 3.10, `pip install
  'jsonatapy[mcp]'` installs no `fastmcp`, and `jsonatapy mcp` says the extra needs 3.11. Its
  `dnspython` dependency (through `email-validator`) has no release for 3.10 with the fix for
  GHSA-45c3-73f7-pv4m. The rest of `jsonatapy` still supports 3.10.

### Deprecated

### Removed

### Fixed

- **Object keys are in JavaScript's order**: integer-like keys first in ascending order, then the
  rest in insertion order, so `$keys({"b":1,"2":2})` is `["2","b"]` as in jsonata-js. Python
  callers see it too: a dict an expression builds comes back in that order, while a dict passed
  through untouched is the caller's own object and keeps its order. (#273) Thanks to
  @Sawmonabo for finding this and for the fix.
- **A cancel or a timeout now stops `$distinct` and `$keys` part way.** Both compare each element
  with every one kept so far, and over a large input that ran to the end before U1003 or D1012 was
  seen. (#272) Thanks to @Sawmonabo for the cancel check; the timeout check followed from it.
- **`\d`, `\w`, `\s` and `\b` in a regex now mean what they mean in jsonata-js**: ASCII digits and
  word characters and ECMAScript's whitespace, so `$contains("٣", /\d/)` is `false`. (#271)
  Thanks to @Sawmonabo for finding and fixing this.
- **A regex with the `i` flag folds case as jsonata-js does**, by upper case rather than Unicode
  case folding. The Kelvin sign (U+212A) and the long s (U+017F) match only themselves, so
  `$contains("\u212A", /k/i)` and `/[\w]/i` against it are `false`; `ß` and `ẞ` no longer match,
  nor the Ohm and Angstrom signs with `ω` and `å`; and characters outside the BMP no longer fold.

### Security

- `uv.lock`: `authlib` 1.7.2 → 1.9.1 (seven advisories), `joserfc` 1.7.3 → 1.7.7
  (GHSA-jpxq-7h8p-2q76, GHSA-9pg5-8c7x-5hfx), and `dnspython` 2.8.0 → 2.9.0
  (GHSA-45c3-73f7-pv4m), which no longer resolves for Python 3.10 now that the `mcp` extra needs
  3.11 (see Changed). All three are transitive dependencies of the optional `mcp` extra, not
  of the published crate or of the wheel, which has no runtime dependencies. Users of the `mcp`
  extra resolve their own versions and should upgrade these. (#269, #270)

## [2.2.13] - 2026-10-24

**Upgrade notes**

- **Breaking for Rust code that builds `EvaluatorOptions` field by field.** `EvaluatorOptions`
  has a new public `cancel` field (see Added), so a struct literal that lists every field
  without `..Default::default()` no longer compiles. Add `cancel: None`, or end the literal with
  `..Default::default()`. Strict semver would call this a major change. It ships in a patch
  release because jsonata-core's version tracks the jsonata-js version it targets (2.2), and
  code that uses `..Default::default()` is unaffected. The Python and C APIs are unchanged.
- **`jsonatapy[mcp]` now needs fastmcp 4.1.2 or later**, which brings `mcp` 2.x (see Changed).

### Added

- **An evaluation can be cancelled from another thread.** `EvaluatorOptions` has a new
  `cancel` field that takes a `CancelToken`. Calling `cancel()` on any clone of the token
  stops the evaluation with `U1003: Evaluation cancelled` wherever `timeout_ms` is checked:
  each node evaluated, each element a higher-order builtin hands its callback, each match
  `$replace` hands its replacement function, and each pass of a tail-call loop. A single
  builtin call over a large input finishes first, as it does under `timeout_ms`, and if it is
  the last step the evaluation returns its result. jsonata-js has no cancellation, so the
  code is in the `U` series. This is a Rust API only. See the upgrade notes above for the
  `EvaluatorOptions` source break. (#264) Thanks to @jonking-ajar for the design, the
  implementation and its tests.

### Changed

- **The `mcp` extra now needs fastmcp 4.1.2 or later** (was 3.0). fastmcp 4 brings `mcp` 2.x
  and replaces `httpx` with `httpx2`, so an environment that pins `mcp<2` or depends on
  `httpx` alongside `jsonatapy[mcp]` may need updating. The `jsonatapy mcp` server itself is
  unchanged. 4.1.2 is also the first 4.x release with the fix for GHSA-7xgj-8392-5q4r.

### Deprecated

### Removed

### Fixed

- **`timeout_ms` now stops `$map`, `$filter`, `$reduce`, `$single`, `$sift`, `$each` and
  `$sort` when their callback is a builtin, host or partial function, and `$replace` when its
  replacement function is one.** Their loops over such a function had no checkpoint, because
  the call evaluates no node, so `$map(items, $string)` over a large array ran to the end past
  its timeout. A lambda callback was already stopped, since its body is checked like any node.
  An expression with `timeout_ms` set that used to finish late in one of these loops and
  return a result now fails with D1012 instead. (#264) Thanks to @jonking-ajar, who found and
  fixed this alongside the cancellation work.

### Security

## [2.2.12] "Gymkata" - 2026-10-20

### Added

### Changed

- **The mimalloc allocator no longer falls into its aligned slow path.** With the `mimalloc`
  feature (the published wheels), every allocation went through `mi_malloc_aligned`. There,
  once the free list of a size class whose block size is not a power of two runs dry, each
  allocation of that size over-allocates from a larger class instead of refilling it (about
  110 extra instructions per allocation), and which sizes are hit depends on what else
  shares their class. The global allocator now calls `mi_malloc` for the alignments mimalloc
  guarantees (up to 16 bytes on 64-bit targets, 8 on 32-bit, for sizes that are a multiple
  of the alignment), which is nearly every Rust allocation, and uses the aligned API for the
  rest. Callgrind on the A/B benchmark expressions: 0.2% to 3.6% fewer instructions on every
  one, both engines (Sort 3.6%, Deep Path 2.8%, Parent 1.9%).
- **An object constructor or `.(expr)` path step is compiled once per evaluation, not each
  time it runs** ([#197](https://github.com/txjmb/jsonata-core/issues/197)). The evaluator
  keeps each step's compiled form, so a step inside a function body, such as `$map(big,
  function($v){ $v.items.{"a": x, "b": y} })`, compiles once instead of once per call (about
  10% fewer instructions for 200 calls), and a step that does not compile is not retried.
  Whether a builtin the step calls is shadowed is still checked every time it runs. Rust API:
  `PathStep` has a new `id: StepId` field, the key for that cache (`StepId::default()` in a
  struct literal, which gives a new id; `PathStep::new` and `with_stages` set it). It is
  ignored by equality and serde, and code that rewrites a step's `node` should give it a new
  id. `AstNode` stays `Send + Sync`.
- **A `$` step over an array known to hold no arrays skips the nested-array scan**
  ([#196](https://github.com/txjmb/jsonata-core/issues/196)). `JArray` gains a private `flat`
  flag, read with `is_flat()` and set with `JArray::new_flat` or `JValue::sequence_flat`, for
  arrays known to hold no array a path step flattens. Input conversion (JSON, `serde_json`,
  Python lists), numeric ranges, path steps that flattened nothing, field lookups over arrays
  and `[...]` constructors over flat parts set it where knowing costs nothing; `make_mut` and
  `with_items` clear it. `$sum(values.$)` over 1,000 numbers runs about 14% fewer instructions
  (callgrind), and results are unchanged, including `n.$` over nested arrays.
- **A filter, sort or group-by right after a sort of a tuple stream sees each tuple as an
  object** ([#214](https://github.com/txjmb/jsonata-core/issues/214)). jsonata-js's sort returns
  a tuple stream's tuples as a plain array, so the stage that follows reads the tuple, not its
  value: `acct.Order.P^(>%.id)[N = "C"]` is undefined (it was `{"N":"C"}`), a second sort such
  as `^(N)` keeps the order, `{N: N}` gives `{}`, and `o.t^(>%.id)^($)` is T2008. This holds
  after a position filter such as `[0]` too. Later path steps see the values as before, and a
  sort used as a value (`$x := acct.Order.P^(>%.id)`, `$string(...)`) gives the values rather
  than the internal tuples.
- **A group-by on a path groups the whole path**
  ([#208](https://github.com/txjmb/jsonata-core/issues/208)). In jsonata-js the `{...}` is
  the path's group, and later `.` steps, calls, filters, sorts and binds extend that same path
  before it is grouped. So `acct.Order.P{N: N}.A` groups `acct.Order.P.A` and gives `{}` (it
  was `"A"`), `acct.Order.P{N: N}[0]` filters step `P` (it was S0209), and a second group-by
  on the same path, as in `acct.Order{id: id}.P{N: N}`, is S0210. A group-by on a block, `$x`
  or `*` still applies to that step alone, and `[]` after it keeps the array instead of
  raising S0209.
- **Rust API: `JValue::Array` holds a `JArray`** instead of an `Rc<Vec<JValue>>` (#184). `JArray`
  dereferences to `Vec<JValue>`, so code that reads arrays is unaffected. Code that builds them
  calls `JValue::array(vec)`, and `JArray::make_mut`, `into_vec` and `ptr_eq` replace
  `Rc::make_mut`, `Rc::try_unwrap` and `Rc::ptr_eq`. `JArray` also carries the `sequence`, `cons`
  and `keep_singleton` flags jsonata-js keeps on arrays, and an `outer_wrapper` flag for the
  top-level input array.
- **Results are unwrapped and flattened by jsonata-js's two rules** (#184). A path step's
  results are flattened one level, except for arrays built by `[...]`, and on the last step a
  single array result is returned as is. After every expression, an empty sequence is
  undefined and a one-item sequence is its item unless `[]` applies. These replace the
  engine's own heuristics, so results now match jsonata-js 2.2.2 in cases such as
  `[{'a':[[1]]}].(a)` (`[[1]]`), `n.$` over nested arrays, `$lookup` and `*` (which flatten
  one level), `x[]@$v` (now accepted) and a range that counts down (`[3..1]`, undefined).
- **A top-level array input is one item to a path**, as jsonata-js's `outerWrapper` makes it,
  while `$`, `*` and an object constructor see the bare array: `{"x": a[0]}` over
  `[{"a":[1,2]},{"a":[3]}]` is `{"x":[1,3]}`. `$eval(expr, array)` wraps its focus the same way.
- **An object constructor groups an array input's items by key**, as jsonata-js
  `evaluateGroupExpression` does: a value is evaluated over its group's items, so
  `[[1,2],[3]].{"x": $}` is `{"x":[1,2,3]}` and over `[4]` it is `{"x":4}`. A group-by's keys
  keep the order they are first produced in.
- **`function` and `λ` are names, not keywords.** They open a lambda only when immediately
  followed by `(`, matching jsonata-js, which has no such keyword and decides lambda-ness from
  the callee of a call. Anywhere else they are ordinary path steps, so `function` now reads a
  field called `function` (and `λ` a field called `λ`) instead of being a parse error.
- **A `/` after a bare `function`/`λ` divides** instead of opening a regex literal. The lexer
  treated the lambda opener as an operator for this purpose, but a lambda's next token is always
  `(` — so a `/` can only follow one of these when it is a name, and a name is a value.
  `function / 2` is now 21, as upstream.
- **A lambda's signature is validated when it is parsed**, not when it is first called — but
  only for the two errors jsonata-js also raises at parse time, `S0401` and `S0402`. Every other
  signature complaint still surfaces at call time as before.

### Deprecated

### Removed

### Fixed

- **Recursion through a tail-called partial application no longer crashes the process**
  ([#255](https://github.com/txjmb/jsonata-core/issues/255)).
  `($f := function($n){ $n <= 0 ? 1 : $f($n-1, ?)() }; $f(2000))` is 1, as in jsonata-js; it
  overflowed the native stack at about 2,000 levels on both engines and killed the Python
  process. A call of a value in tail position that is not a function with tail calls (a
  partial application, also of a builtin such as `$reduce(?, $g, 0)`, or a builtin called as
  a value, `($reduce)(xs, $g, 0)`) was applied by the trampoline outside any evaluation
  step, so a recursion through it bypassed both the native-stack guard and the depth limit.
  It now runs under both: deep recursion evaluates, and with no base case it raises U1001 at
  the 30,000-level limit.
- **A tail-recursive loop no longer stops at 100,000 iterations**
  ([#251](https://github.com/txjmb/jsonata-core/issues/251)). The tail-call trampoline had a
  hardcoded 100,000-iteration cap when no timeout was set, so
  `($loop := function($n){ $n = 0 ? "done" : $loop($n - 1) }; $loop(200000))` raised
  "U1001: Stack overflow - maximum recursion depth (500) exceeded" on both engines, naming a
  depth nothing enforced. jsonata-js has no such cap and returns `"done"`. Tail calls now run
  without any limit: a tail loop keeps one frame, so a million iterations take about 0.4s
  with no memory growth. `max_stack_depth` (D1011) and the 30,000-level U1001 backstop still
  bound non-tail recursion, and a `timeout` (D1012) is what stops a runaway tail loop. The
  U1001 message now names its real limit and follows the wording of the jsonata-js test
  runner's U1001: "Stack overflow error: evaluation nested deeper than 30000 levels. Check for
  non-terminating recursive function. Consider rewriting as tail-recursive."
- **`$eval` with an undefined focus evaluates against the current input**, as in jsonata-js
  ([#247](https://github.com/txjmb/jsonata-core/issues/247)). `$eval("a", $v)` with `$v`
  unbound used the undefined focus as its input and was undefined; it now reads `a` from
  the input, as `$eval("a")` does. A defined focus still replaces the input.
- **A builtin called in a function's tail position returns its result as jsonata-js does**
  ([#250](https://github.com/txjmb/jsonata-core/issues/250)). jsonata-js runs such a call
  from its trampoline, which never unwraps the result, but it was unwrapped here, so an
  empty sequence became undefined: `$map([1,2], function($v){ $keys({}) })` was undefined
  instead of `[[], []]`, and `$keys({"a":1})` there gave `"a"` instead of `["a"]`. A direct
  call such as `$f()` still unwraps it. With this, `$keys` of undefined and `$lookup` over
  an array that matches nothing give an empty sequence, as in jsonata-js; a conditional
  without an else in that position is undefined, not null; and `$sort` tests its
  comparator's result with JavaScript truthiness, so a comparator returning `[]` or `{}`
  swaps. `$split` of undefined is undefined, not null, so
  `$map([1,2], function($v){ $split(nothing, " ") })` is undefined instead of
  `[null, null]` and `[$split(nothing, " ")]` is `[]`; `$sift(nothing, $f)` is undefined
  instead of an error.
- **A builtin called in a function's tail position runs with the input jsonata-js gives it**
  ([#247](https://github.com/txjmb/jsonata-core/issues/247),
  [#250](https://github.com/txjmb/jsonata-core/issues/250)). jsonata-js's trampoline applies
  it with the input of the function's own application: null when the function is a
  callback of a builtin such as `$map` or is applied by `~>` to a non-call, and the call
  site's input for a direct call. It used the function body's input instead, so
  `$map(["a"], function($e){ $string() })` gave the input instead of `"null"`,
  `$map(["a"], function($e){ $eval("a") })` gave 5 instead of undefined, and
  `($f := function(){ $eval("a") }; {"a":7}.$f())` read the outer input instead of
  `{"a":7}`. This affects only what such a builtin reads from the context: `$eval`'s
  focus, and a signature's `-` parameter left without an argument. A builtin that is
  itself a function's tail call applies the functions it is given with the input they were
  defined with, as jsonata-js's trampoline passes them unwrapped:
  `($o := function(){ $map([1], function(){ $eval("a") }) }; $o())` is 5. Known gap
  ([#254](https://github.com/txjmb/jsonata-core/issues/254)): jsonata-js wraps a function
  passed as an argument of a direct call in a closure that applies it with a null input,
  which is not modelled yet, so
  `($h := function($f){ $f("x") }; $h(function($e){ $eval("a", $nope) }))` gives 5 instead
  of undefined.
- **A string literal heading a path reads that field under its predicates, group-by, sort or
  bindings.** `"s"{k: v}.p`, `"s"[0].k`, `"s"#$i.k` and `"s"^(v).k` read field `s`, as in
  jsonata-js, whose `.` makes every string step of a path a name; only a bare `"s".k` did, so
  these read the string itself and gave undefined. `"s"{k: v}.%` is the input (it was S0217).
- **`~>` into a call of an expression's value passes the left side as the first argument.**
  `"x" ~> $uppercase[0]()` is `"X"` and `1 ~> $o[1]()` calls `$o[1]` with 1, as in
  jsonata-js; only a call of a named function got the left side, so these called the function
  without it (T0410) or applied its result (T2006).
- **A called path naming a function without its `$` raises T1005**, as in jsonata-js:
  `uppercase#$i()`, `uppercase[0]()` and `($x := 1; x#$i())` suggest `$uppercase` and `$x`
  instead of raising T1006. As upstream, the hint is given when the path gives nothing and
  its first step names a builtin or a binding with a JavaScript-truthy value, and not when
  that step is a quoted string after `.` (`a."uppercase"[0]()` is T1006).
- **Calling a quoted string step after `.` calls the string, raising T1006.** In jsonata-js,
  `(` takes `"f"` (or `"f"[0]`, `"f"#$i`) as its procedure before `.` makes the path's string
  steps names, so `$o."f"("a")` and `arr."uppercase"()` are T1006; they called the function in
  field `f`, or raised T1005.
- **Calling a step with an index or focus binding calls what the step gives.**
  `($o := [function($x){$x}]; $o#$i(3))` and `$o.g[0]#$i(3)` are 3, as in jsonata-js, where
  `#` and `@` bind tighter than `.` and `(` takes the bound step as its procedure; they were
  parse errors (T1006). A bound last step of a longer path is called in each context item.
  `$o[0]@$v(3)` now raises the S0215 that `$o[0]@$v` does, instead of T1006.
- **A filtered array constructor inside an array constructor keeps its nesting**
  ([#249](https://github.com/txjmb/jsonata-core/issues/249)), as in jsonata-js, which pushes
  a member that is an array constructor whole, with any predicates or `[]` after it.
  `[[0..9][$ % 2 = 0]]` is `[[0,2,4,6,8]]` and `[[1, 2, [3, 4]][-1]]` is `[[3,4]]` (they were
  `[0,2,4,6,8]` and `[3,4]`), and so for `[[1,2][]]`, `[[[1,2]][0]]`, `[1,[2,3][$>0]]` and
  a constructor in an object value; `$count([[1,2][$>0]])` is 1 (it was 2). A member that is
  a path is still spliced in: `[([1,2])[$>0]]`, `[[1,2]#$i]` and `[[3,1,2]^($)]` are flat.
- **A filter on a step that gives nothing is still evaluated once**, as in jsonata-js, whose
  `evaluateFilter` filters `[undefined]` there: `x[$string(1,2,3)]` raises T0410 and
  `x[[a()]]` T1006 when `x` is missing (they gave undefined). The result is still undefined,
  and a filter that selects nothing (`x[false]`, `x[0]`) stops the later ones. As there, a
  sort step's filters do not run when the sort gives nothing (`x^(a)[$error("e")]`), nor do
  those on the call after `~>`. A filter that calls nothing (`x[$ > 5]`) is not run on an
  item without the field, as it cannot raise an error there.
- **Calling a bound literal is the same T1006 as calling the literal.** `"f"@$v()`,
  `a.1@$v()` and `a.true#$i()` raise T1006 while parsing, as `"f"()` and `a.1()` do, ahead of
  a literal-step S0213 or another member's error (`[$string(1,2,3), "f"@$v()]`). A bound
  `.(expr)` step is called as its block: `a.(1)@$v()` is T1006 (it had no error code). A `@`
  on a sort or group-by under a unary minus after `.` comes after that `.`'s S0213
  (`true.-a^(x)@$v` is S0213), as both bind looser than `.` in jsonata-js.
- **A misplaced `@` binding is reported before a literal path step**, as in jsonata-js,
  whose `processAST` checks a `@` step before the `.` around it checks its steps:
  `1[0]@$v.**.q`, `null[0]@$v.$append(a.c.$, n[])` and `1.a[0]@$v` are S0215 and
  `1^(x)@$v.a` is S0216 (they were S0213 since the S0213 check below covered every step).
- **A literal used as a path step is S0213 wherever it is in the path**
  ([#248](https://github.com/txjmb/jsonata-core/issues/248)), as in jsonata-js, which checks
  every step of a path built by `.`. Only a literal right of a dot was rejected, so `null.$`,
  `true.$`, `2#$q.a`, `null@$x.a`, `2[0].a`, `null^(x).a` and `null.(1)` were evaluated, and
  `a.-2` gave `[-2,-2]` (jsonata-js folds `-2` into a number first). A number followed by `.`
  and no digit is now the number and a path step, as in jsonata-js's tokenizer, so `2.a` and
  `1.5.a` are S0213 too (`2.a` was "Invalid number"), and an exponent with no digits (`2e`)
  is S0201. The same check turns a string step into a field name anywhere in the path:
  `"a"[0].b`, `"a".(b)`, `"a".[b]` and `"a"#$i.b` read the field `a` (they used the string).
- **Creating a function with a deeply nested body no longer crashes deep in a recursion.**
  Creating a function clones its body and collects its free variables, two recursive walks
  over the body that ran without the stack guard deep evaluation uses. A body nested a few
  hundred levels deep, created inside a recursion thousands of calls deep, could overrun
  the stack headroom left there and crash the process (a native stack overflow, seen on
  Windows with a 300-level body). Both walks now move to a new stack segment when the
  stack runs low, as the value walkers do.
- **A null sort term raises T2008 whatever the term's form**, as in jsonata-js. A term that is
  not a plain field name (`a.b`, `$.a`, a function call) turned a null result into undefined,
  so `[{"a":{"b":2}},{"a":{"b":null}}]^(a.b)` and `[{"a":2},{"a":null}]^($.a)` returned the
  input unsorted; a plain field such as `^(a)` already raised T2008. The null is now kept, and
  jsonata-js's comparator raises T2008 when it compares it with another defined term. A null
  beside only undefined terms, or in a one-item sort, is never compared, so it does not raise
  and sorts before the undefined ones: `[{},{"a":null}]^($.a)` is `[{"a":null},{}]` (it was
  `[{},{"a":null}]`).
- **Calling an indexed variable calls the function it gives.** `($o := [function(){1}];
  $o[0]())` is 1 and `$string[0](1)` is `"1"`, as in jsonata-js, which evaluates a call's
  procedure expression and calls the result; they were parse errors ("Invalid function name"),
  and T1006 in v2.2.11, so `$exists($o) ? $o[0]() : "none"` failed to compile instead of giving
  `"none"`. An indexed field as a path's last step is called in each context item, as `(` binds
  tighter than `.` in jsonata-js: `$o.g[0]()` gives what `g[0]` returns (it was T1006). An
  index that gives no function is still T1006 (T1008 for a partial application).
- **A group-by on a leading array constructor followed by another step is undefined again**,
  as in jsonata-js and v2.2.11. jsonata-js groups on the constructor node and evaluates that
  step once, so the next step reads the grouped object as an input with no items. Since the
  path-group change for [#208](https://github.com/txjmb/jsonata-core/issues/208) the step ran
  once per item instead: `[1,2]{"k": $}.k` gave `[1,2]` and `[1,2]{$string($): $}.[nothing]`
  gave `[]`. These, `[1,2]{"k": $}.{"z": $}`, `[1,2][]{"k": $}.k` and a group on a block
  starting with a constructor (`([1,2].$){"k": $}.k`) are undefined. `[1,2]{"k":$}` is still
  `{"k":[1,2]}`, `([1,2]){"k":$}.[5]` is still `[5]` and `[1,2]{"k":$}[0]` is still S0209.
- **Freeing a very deeply nested value no longer overflows the stack**
  ([#233](https://github.com/txjmb/jsonata-core/issues/233)). A value was dropped by plain
  recursion, one stack frame per level, so an array or object nested more than about 10,000
  deep (easy to build with `$reduce`, e.g. `$reduce([1..100000], function($a, $i){ {'a': $a}
  }, {})`) crashed the process when it was freed. So did reading down a deep Python input
  (`$reduce([1..99999], function($x, $i){ $x.a }, $)` over `{"a": {"a": ...}}`), as each lazy
  dict wrapper holds the next. The payloads behind an array's and an object's `Rc`, and lazy
  dict wrappers, now check the stack before freeing values that hold containers, and once it
  runs low they take the rest of the value apart on a heap work-list instead of recursing. A
  small payload that frees no container (the common leaf object) skips the check after a
  look at its values; a lazy Python dict wrapper records whether it holds a container, and
  a chain of wrappers read down from one another checks once every 32 levels. Only what
  this drop frees is taken apart; a shared value is just released. Callgrind on the A/B
  benchmark expressions over Python input, against main with the allocator change above
  (instructions per evaluation from the difference between 600 and 100 evaluations): at
  most 0.72% more (the 5-level path lookup on the tree-walker, under 100 instructions),
  0.5% to 0.65% more on the `%`, `#`, `@` and top-rated expressions, and fewer on about half.
  Rust API: `JValue::Object` holds `Rc<JMap>` instead of `Rc<IndexMap<String, JValue>>`, and
  `JArray`'s items sit in a `JItems`. `JMap` dereferences to the `IndexMap`, and `JItems` to
  `Vec<JValue>`; both iterate by reference, and `JMap` collects from `(String, JValue)` pairs.
  `JValue::object` still takes an `IndexMap`. What breaks: `JValue::Object(Rc::new(map))`
  needs `Rc::new(map.into())` or `JValue::object(map)`; `Rc::try_unwrap`, `Rc::make_mut` and
  `Rc::unwrap_or_clone` on an object's payload yield a `JMap` (use `.into_inner()`, or use it
  through deref); `LazyPyDict::to_object()` returns `Rc<JMap>`. Not covered: closures. A
  chain of tens of thousands of closures, each capturing the previous one, is still freed by
  recursion.
- **A function body resolves names where the function is defined, not where it is called**
  ([#191](https://github.com/txjmb/jsonata-core/issues/191)). A binding in the caller's scope
  leaked into the body: `($f := function($x){ $string($x) }; ($string := function($x){"z"};
  $f(1)))` is `"1"` as in jsonata-js (it was `"z"`), and `($g := function(){ $v }; $f :=
  function($v){ $g() }; $f(1))` is undefined (it was `1`). The same holds for transforms,
  partial applications, tail calls, and internal temporaries such as `$__temp_arg_0`, and to a
  closure returned from another function, which resolves through its maker's defining scope and
  never its maker's callers. While the defining scope is still running, a binding made there
  after the function is seen too; once that scope has finished, only the bindings the function
  captured when it was defined remain (jsonata-js keeps the whole scope alive, so
  `($f := ($g := function(){ $y }; $y := 5; $g); $f())` is 5 there and undefined here). A partial
  application such as `$uppercase(?)` now resolves its function when it is made, as jsonata-js
  does: rebinding `$uppercase` afterwards no longer changes it, and partially applying an
  unbound name is T1008 when the partial is made. Every compiled fast
  path now checks builtin shadowing through one rule, so `$map`/`$filter`/`$reduce` callbacks,
  object constructors, predicates and fused aggregates call a builtin only where the
  tree-walker would; a parameter named like a builtin (`function($string){ $string(1) }`) now
  shadows it there too. Calling a name bound to something that is not a function, such as
  `$string := 5; $string(1)`, is T1006 (T1008 when partially applied) instead of calling the
  builtin. Deep recursion no longer slows down with depth when its body calls a builtin, since a
  lookup skips the caller frames. `$eval` runs in its caller's scope without seeing the
  evaluator's temporaries, and a binding it makes lands there, even when it is reached through
  `$map`: `($m := $map; $m(["$w := 3"], $eval); $w)` is 3. A composition `f ~> g` calls g in
  the scope it is called from and f in a call frame of its own below the scope where `~>` was,
  as jsonata-js's `chainAST` does, so `($x := 7; ($string ~> $eval)("$x"))` is 7 (it was
  undefined) and `($c := $eval ~> $string; $c("$z := 5"); $z)` stays undefined. g's call is a
  tail call, so `($inc ~> $loop)($n)` in tail position loops without growing the stack. `$eval`
  as a lambda body's tail call runs where the chain of tail calls began, as jsonata-js applies
  a tail call's thunk: `($v := "root"; $h := function(){ $eval("$v") }; ($v := "caller";
  $h()))` is "caller", while `($r := $eval("$v"); $r)` in the body still reads the body's own
  scope. A tail-call loop reuses its frame for the next pass unless a function that can see
  the frame outlives the pass; functions the pass makes and drops, including ones kept in
  local arrays, objects or other functions, or tail-called, do not count, so such loops run in
  constant memory. A function that does live on, such as one passed to the next pass, keeps
  its frame, so a loop that passes a new closure on each pass still grows with the number of
  passes. That is a cost of lexical scoping, as in jsonata-js: a loop that collects a closure
  on each pass into an accumulator (`$f($k - 1, $append($acc, $c))`) keeps every pass's frame
  with all its bindings, the accumulator so far included, so its memory grows with the square
  of the number of passes (about 1.1 GB at 5,000 passes, where it was 41 MB). A builtin such as
  `$map` run as a tail call applies its function arguments where the chain of tail calls began,
  as jsonata-js does (`$sort` excepted, since jsonata-js fails that call with "comp is not a
  function"); recursion through such a callback, or through a tail-called composition, goes as
  deep as other recursion and is U1001 without a base case, never a native stack overflow.
  Still different from jsonata-js: the right side of `?:` and `??` is not a
  tail position here; a partial application of a user function does not carry the chain of
  tail calls, and a `$eval(?)` partial runs where it is called, not where it was made; function
  arguments of a builtin called outside a tail position are applied where the builtin runs, not
  in jsonata-js's wrapper over the caller's environment; a tail `$eval` takes the call
  site's context as its input; and a composition's first function flattens one more level of
  nested one-item sequences than jsonata-js when its result comes from such a tail-called
  builtin (`($r ~> $string)(4)` with a `$r` nesting `$map` is `"[[0]]"`, `"[[[0]]]"` there).
- **A sort over one item gives that item, not a one-item array**
  ([#221](https://github.com/txjmb/jsonata-core/issues/221)). jsonata-js sorts as a step after
  its input, which flattens the input into a sequence, and returns a sequence of zero or one
  item as is, so it is unwrapped: `acct.Order[1].P^(N)` is `{"N":"C"}` (it was `[{"N":"C"}]`),
  `[{"N":"C"}]^(N)` likewise, and a sort over an empty array is undefined (it was `[]`). A `[]`
  on the sorted path keeps the array (`P[]^(N)`, `P^(N)[]`, `$#$i[]^($)`); a `[]` on a block,
  variable or constructor before the sort (`$x[]^(p)`, `$x[]#$i^(p)`) does not. A sort whose
  input is not a path (a block, literal, function call or array constructor) evaluates it once
  per item of an array input, as a path's first step: over `[{"a":[2,1]},{"a":[3]}]`,
  `(a[0])^($)` is `[2,3]` (it was `2`) and `$count(a[0])^($)` is `2` (it was `1`). A sort of
  objects that only look like internal tuples (`{"@": 2, "__tuple__": true}`) now orders them as data instead of leaving
  them unsorted. A group-by after a sort groups a single array as one item (`z^($){"k": $}` is
  `{"k": [5]}` for `z: [[5]]`), an object constructor inside a `.( … )` block reads `$` as its
  own context (`[1].([[5]].{"v": $})` is `{"v": 5}`), and a field sort term over an array item
  reads its items' fields, so `[[{"p":2},{"p":1}],[{"p":3}]]^(p)` raises T2008 as in jsonata-js.
  The order-by clause sorts with jsonata-js's merge sort and comparator: a missing term sorts
  last in either direction (`[{"p":1},{"q":1}]^(>p)` keeps its order; it put `{"q":1}` first),
  and is checked before the types, so `[{"p":null},{"q":1}]^(p)` keeps its order instead of
  raising T2008. A leading array constructor with a focus or index binding is evaluated once,
  the binding ignored, when a `.` follows it (jsonata-js `consarray`), so `[$]@$w.($)` over
  `[1,2,3]` is `[1,2,3]` and `[a]@$w.{"v": $}` over `[{"a":1},{"a":2}]` is
  `{"v": [{"a":1},{"a":2}]}`.
- **A higher-order function evaluates its callback once, to a function value**
  ([#204](https://github.com/txjmb/jsonata-core/issues/204)). `$map`, `$filter`, `$reduce`,
  `$single`, `$sift`, `$each` and `$sort` evaluate a callback that is not an inline lambda or a
  variable once, then call the function it gives with as many arguments as it takes, as
  jsonata-js's `hofFuncArgs` does. Before, the expression was evaluated again for each item
  with the item as context, so `$map([1,2], ($string))` and `$map([1,2], [$string][0])` gave
  functions instead of `["1","2"]`, `$filter([1,2], (function($v){$v>1}))` was undefined
  instead of 2, and a host function inside the callback ran once per item. `$reduce` raises
  D3050 for any callback taking fewer than two arguments, so `$reduce([1,2], $sum ~> $string)`
  and `$reduce([1,2], $string)` are D3050. The nine higher-order builtins have their
  jsonata-js arities, so `$map([[3,1]], $sort)` hands `$sort` two arguments.
- **A regex literal is a function value**
  ([#205](https://github.com/txjmb/jsonata-core/issues/205)). As in jsonata-js, `/re/` called
  with a string gives its first match as `{match, start, end, groups, next}`, with `start` and
  `end` in UTF-16 code units, `groups` always present and `next()` giving the following match
  (undefined after the last, D1004 for a zero-length one). It can be bound
  (`($f := /a/; $f("xa"))`), passed as a callback (`$filter(["ab","cd"], /b/)`), composed on
  either side of `~>` (`$sort ~> /a/`), and passed to `$match`, `$replace`, `$split` and
  `$contains` from a variable. `$type(/a/)` is `"function"`, `$string(/a/)` is `""`,
  `$boolean(/a/)` is false, and a regex returned to Python is `None`. `"xa" ~> /a/` goes
  through the general `~>` path, so its result has `groups` and `next`. A regex now reads as
  one after `:=`, `(`, `:`, `=`, `?` and the other operators that were read as division
  before (`$string(/a/)` was S0211), `m.next()` calls a field holding a function, and `~>`
  binds at 40 as in jsonata-js, so `"é" & "a" ~> /a/` matches `"éa"`. Deliberate
  divergences: an undefined subject gives undefined (jsonata-js matches the text
  `"undefined"`), and each match's `next()` continues from where that match ended, while
  jsonata-js's continues from wherever the regex last stopped, shared by every match it
  gave: `($m := /a/("xaya"); [$m.next().start, $m.next().start])` is `[3, 3]` here and `[3]`
  in jsonata-js.
- **Non-tail recursion goes about 10,000 calls deep**
  ([#200](https://github.com/txjmb/jsonata-core/issues/200)). Evaluation stopped at 302 levels
  with U1001, so `($f := function($n){ $n <= 0 ? 0 : 1 + $f($n - 1) }; $f(150))` failed where
  jsonata-js gives 150. jsonata-js has no fixed limit; here U1001 now comes at 30,000 levels,
  about 10,000 calls, on both engines. Deep levels run on stack segments allocated as needed,
  so this holds on a 1MB thread stack (Windows' default) too. Converting a deeply nested result
  to and from Python, serializing it, `$string`, `=` and `**` likewise no longer overflow a
  small stack. `max_stack_depth` still raises D1011. A compiled sub-expression nested more than
  128 levels deep now runs on the tree-walker. A Python host function called deep inside a
  recursion gets a stack as large as its caller had, and on Python 3.14 CPython is told where
  that stack is, so its own recursion still ends in `RecursionError` rather than a crash.
- **`$replace` drives a regex or a matcher function as jsonata-js does**
  ([#198](https://github.com/txjmb/jsonata-core/issues/198)). A replacement function's
  `$m.start` and `$m.end` count UTF-16 code units, so `$replace("éab", /a/, function($m)
  {$string($m.start)})` is `"é1b"` (it was `"é2b"`). A zero-length match after the first is
  D1004 with a replacement function too, so `$replace("abc", /x*/, function($m){"-"})` raises
  it (it gave `"-a-b-c-"`), and is still found after the limit is reached. A first match may
  be zero-length, so `$replace("abc", /x*$/, "-")` is `"abc-"` (it was D1004). A custom
  matcher function works as the pattern, with a replacement string or function, and its
  result is checked as `$match` checks it (T1010).
- **`$$name` is the variable named `$name`**
  ([#201](https://github.com/txjmb/jsonata-core/issues/201)). jsonata-js reads everything after
  the leading `$` as the variable name, so `$$` is the variable `$` (the input) and `$$a` is
  the variable `$a`, undefined unless bound. Over `{"a": [1, 2, 3]}`, `$$a` and `$string($$a)`
  are undefined (they were `null` and `"null"`), `($a := 5; $$a)` is undefined, and
  `($$x := 2; $$x * 3)` is 6. `$$` and `$$.a` are unchanged.
- **A lambda called as a path step gets only the arguments written**
  ([#202](https://github.com/txjmb/jsonata-core/issues/202)). The parser no longer passes the
  context item as an implicit first argument, so over `{"a": [1, 2, 3]}`
  `a.function($v) { $v * 2 }()` is undefined (it was `[2, 4, 6]`), as in jsonata-js; pass
  `$` to get the items. A parenthesised step called the same way, as in
  `a.(function($v) { $v * 2 })($)`, now works (it was T1006).
- **Calling an expression applies any function value**, as jsonata-js does. `($uppercase)("x")`
  is `"X"` and `a.($string)()` calls the builtin per item (both were errors). A `?` argument
  partially applies it, so `(function($v, $w) { $v + $w })(?, 1)(5)` is 6, also as the last
  expression of a lambda (`$f := function() { $g(?) }` was an error). Calling a
  non-function, as in `(1)(2)`, raises T1006 (it had no code).
- **`$` may appear inside a name**, as in jsonata-js: `$a$b` is the variable `a$b` and `a$b`
  the field `a$b` (both were parse errors).
- **`@` on a block, `*` or `$` outside a path binds nothing**
  ([#213](https://github.com/txjmb/jsonata-core/issues/213)). jsonata-js only applies a
  binding to a path step, so `(acct.Order.P)@$v` is the three products (it was the input,
  three times), `*@$v[0]` is the first child and `(acct.Order.P){N: N}@$v` groups the
  products. A `.`, sort or `#` after it still makes it a path. `$[]#$i` drops the `[]`, as
  the path `#` builds keeps no singleton array.
- **A `%` filter on a block or `*` outside a path raises S0217**
  ([#211](https://github.com/txjmb/jsonata-core/issues/211)). jsonata-js reports
  `(acct.Order.P)[%.id = "o1"]` and `*[%.id = "o1"]`, which were accepted here. Inside a
  path, as in `(acct.Order.P)[%.id = "o1"].N`, they still work. A `%` on either side of `~>`
  is not passed on, as in jsonata-js, so `%.id ~> $count` is 0 where it raised S0217.
  A filtered group-by under a sort, as in `(acct.Order.P)[%.id = "o1"]{N: N}^(N)`, gives a
  value, and `@` after a filtered group-by, as in `acct.Order.P[0]{N: N}@$v`, raises S0215.
- **A sort over a block's tuple stream unwraps a single or empty result**
  ([#207](https://github.com/txjmb/jsonata-core/issues/207)). `(acct.Order.P[N="C"])^(%.id)`
  is `{"N":"C"}` (it was `[{"N":"C"}]`), and `(acct.Order.P)[N = "Z"]^(>%.id)` is undefined
  (it was `[]`).
- **A `%` looks back through a group-by on a bare `*` or `%`**
  ([#209](https://github.com/txjmb/jsonata-core/issues/209)). `*{N: N}.%` is the whole
  input and `acct.Order.P.(%{"x": id}).%` reaches `acct`, as in jsonata-js, where both raised
  S0217. Inside a block, as in `acct.(*{"k": 1}).%` or `acct.(*).%`, the `%` is undefined.
- **A group-by over an empty tuple stream is `{}`**
  ([#215](https://github.com/txjmb/jsonata-core/issues/215)). `acct.Order.P[%.id = "zz"]{"k": 1}`
  gave `{"k": 1}`. A group-by over an empty plain value still evaluates its pairs once, so
  `nope{"k": $count($)}` stays `{"k": 0}`.
- **`%` inside a group-by no longer raises S0217**
  ([#192](https://github.com/txjmb/jsonata-core/issues/192)). As in jsonata-js, a `%` in a
  group-by's key or value is never resolved and evaluates to undefined, so
  `acct.Order.P{%.id: N}` is `{}` and `acct.Order.P{N: $count(%)}` counts 0. A `%` after a
  group-by, as in `(acct.Order.P{N: N}).%`, seeks through the grouped path. S0217 now uses
  jsonata-js's message: "The object representing the 'parent' cannot be derived from this
  expression".
- **`~>` follows jsonata-js `evaluateApplyExpression`**
  ([#193](https://github.com/txjmb/jsonata-core/issues/193)). The left side is evaluated once
  and passed on even when undefined, so `nope ~> $count()` is `0` and `nope ~> $append([])` is
  `[]` (both used to be undefined). A call on the right gets the left side as its first
  argument. Any other right side is evaluated and must be a function: two functions compose
  wherever they appear, so `arr ~> ($sum ~> $string)` and `$type($sum ~> $string)` now work, and
  `5 ~> nope` raises T2006 instead of giving undefined. A partial application is applied like
  any function, so `"abc" ~> $substring(?, ?)` is `"abc"`. The left side used to be evaluated
  twice, calling a host function on it twice. Two jsonata-js behaviours are deliberately not
  followed: it drops the filter on a call (`arr ~> $map($f)[0]` gives the whole array there),
  and it matches a regex against an undefined left side as the text `"undefined"`.
- **A transform is always a function value that runs when invoked**, as in jsonata-js. It used
  to run at once wherever `$` was bound, so a `~>` into a transform inside another transform's
  update, or `a.(|x|{}|)`, ran it on the wrong input. `$` in a transform's update is now the
  matched object, not the transform's input, and so it is in the delete clause, which is
  evaluated for each matched object as jsonata-js does (it used to be evaluated once, against
  the input). A delete clause that is not a string or an array of strings raises T2012, as
  does one with a non-string item, which used to be skipped, and a transform called with more
  than one argument raises T0410. Like a lambda, it closes over the variables it
  uses, and written directly as a higher-order function's argument it is called, as a
  composition such as `$map(n, $sum ~> $string)` now is.
- **`$sort`, `$single` and the other higher-order builtins can be called by value**:
  `[3,1,2] ~> $sort`, `$f := $single` and `$sort ~> $reverse` used to raise T0410. They now run
  as a direct call does, validating their arguments the same way.
- **A host function named without a call is a function value**, as a builtin is, so
  `5 ~> $dbl`, `$f := $dbl`, `$map(arr, $dbl)` and `$exists($dbl)` work for a function
  registered with `register`. `$exists` on a variable checks its binding first, so a bound
  name that shadows a builtin, such as `($sort := nope; $exists($sort))`, is `false`.
- **A lambda parameter without an argument is undefined**, not `null`, on every path:
  `($f := function($v) { $type($v) }; $f())` used to be `"null"` when the body was simple
  enough to compile, and a tail-recursive lambda bound it as `null` too.
- **`$single`, transforms and partial applications handle undefined as jsonata-js does**
  ([#193](https://github.com/txjmb/jsonata-core/issues/193)). `$single` gives undefined for an
  undefined input and treats `null` as a one-item sequence. A transform gives undefined for an
  undefined input and raises T0410 for one that is not an object or array, however it is
  invoked (`$t(5)` used to return `5`). A placeholder left without an argument is undefined, not
  `null`.
- **`??` propagates errors and coalesces any undefined value**, as jsonata-js does
  ([#195](https://github.com/txjmb/jsonata-core/issues/195)). jsonata-js reads `a ?? b` as
  `$exists(a) ? a : b`. `$error("x") ?? 1` used to swallow the error and give `1`, and the right
  side could then see variables left bound by the failed left side. An undefined left side that
  isn't a path or a variable, such as `$lookup({}, "a") ?? 3`, used to give undefined instead of
  `3`.
- **Each evaluation runs in a scope of its own**, as jsonata-js runs each in a new frame. An
  `Evaluator` reused through the Rust API used to keep what an earlier evaluation bound: a
  top-level `$x := 1`, and on a failed evaluation any scope or temporary `$` an error skipped
  popping. Bindings set on the `Context` beforehand are still visible. `$$` is each evaluation's
  own input; a reused evaluator used to keep answering it from the first.
- **A `.(...)` step's `:=` bindings stay in the step.** `($y := 1; a.($y := 5); $y)` is `1`, as
  in jsonata-js; it used to be `5`. In the Rust AST, a `.(expr)` step is now always
  `FunctionApplication(Block([...]))`, even with one expression, so it can be told apart from a
  `.$fn(...)` step, whose `:=` arguments still bind outside the step.
- **A builtin's arguments are all evaluated.** Two leftover checks returned early: one for an
  unbound variable argument, which skipped the other arguments' errors and signature checks and
  gave `null` rather than undefined (`{"x": $string($nope)}` is now `{}`); and one that
  evaluated a path argument a first time, discarding any error, before evaluating it again.
- **`$match` returns every match**, as jsonata-js does ([#194](https://github.com/txjmb/jsonata-core/issues/194)).
  jsonata-js regexes are always global, so `$match("aba", /a/)` gives both matches, not only
  the first, and the limit argument caps how many are returned. Each match object now always
  has `groups`, and an unmatched capture group in it is undefined, not null. `index` counts
  UTF-16 code units like JavaScript strings, not bytes, so it changes for text before the match
  that isn't ASCII. A negative limit raises `D3040`, and a regex that would match a zero-length
  string again raises `D1004`. A custom matcher's results are checked as jsonata-js checks them,
  so a malformed result raises `T1010`, and a limit of 0 no longer calls the matcher.
- **A fractional limit in `$match` and `$replace` rounds up**, as in jsonata-js, which keeps
  matching while the count is below the limit. `$replace("aaa", "a", "b", 1.5)` is now `"bba"`.
- **Field paths in lambda bodies map over arrays.** `($f := function() { objs.p }; $f())` was
  undefined when `objs` held an array; it is now `[1, 2]` as in jsonata-js.
- **Compiled predicates read the right field from objects with different key orders.** A
  predicate inside a lambda body, such as `xs[a > 2].b`, read fields by the first object's key
  positions and so tested the wrong field on objects ordered differently.
- **Index binding on a sort numbers the sorted items**: `arr^($)#$i` is the sorted array and
  `$i` its positions, where it used to return the input object.
- **Object keys that are null or repeated raise jsonata-js's errors**: a null key is `T1003`
  (it used to be skipped), and two pairs with the same literal key are `D1009` (the later
  value used to win).

- **`unknown(function)` now reports `T1006`** ("Attempted to invoke a non-function") instead of
  `S0202`. The `function` keyword in argument position used to commit the parser to a lambda,
  which then failed on its shape before anything decided the call target was not a function.
  (reference suite `errors/case005`, [#150](https://github.com/txjmb/jsonata-core/issues/150))
- **A choice group containing a parameterized type — `<(sa<n>)>` — now reports `S0402`**
  ("Choice groups containing parameterized types are not supported") instead of `S0202`. The
  signature parser rejected the shape while still reading characters, so it never got far enough
  to say what it was looking at. `S0401` was carried as text inside an uncoded error and is now
  a first-class variant too.
  (reference suite `function-signatures/case034`,
  [#150](https://github.com/txjmb/jsonata-core/issues/150))

  With these two, the jsonata-js reference suite is at **1686/1686** and
  `KNOWN_DIVERGENCES` is empty.

### Security

## [2.2.11] - 2026-10-02

### Added

### Changed
- GitHub Release notes are now the version's `CHANGELOG.md` section (via the new
  `scripts/release-notes.sh`) instead of a list of every commit subject since the previous tag,
  which included merge commits, superseded intermediate steps and unrelated housekeeping. The
  notes also link to the full commit comparison and include the Cargo install line.
- Updated Rust dependencies: `thiserror` 2.0.20 → 2.0.21 and `rand` 0.10.2 → 0.10.3. (#175)

### Deprecated

### Removed

### Fixed
- The release workflow now updates the `jsonata-core = "…"` install snippet in `README.md` when
  it bumps the version. It previously went stale on every release and needed a manual follow-up
  commit. The snippet is updated to 2.2.10 here.
- `$match` now returns undefined (an empty sequence, as in jsonata-js) instead of `null` when a
  regex matches nothing. Since 2.2.8 made `$exists(null)` true, `$exists($match(...))` was true and
  `$count($match(...))` was 1 for a failed match; they are now false and 0, and `[$match(...)]`
  is `[]`. (#176, #177) Thanks to @MonkeyChap for the problem identification and fix.

### Security
- Updated the locked Python dev dependencies `pyjwt` 2.13.0 → 2.15.1 and `urllib3` 2.7.0 → 2.8.0,
  clearing 15 advisories that `pip-audit` reported against `uv.lock` and that were failing the
  Security Scanning workflow. Both are transitive dependencies of optional extras (`fastmcp` and
  the docs tooling), not of the published crate or of the wheel, which has no runtime
  dependencies. This only changes the repository's lockfile; users of the `mcp` extra resolve
  their own versions and should upgrade `pyjwt` to 2.15.1 or later. (#178)

## [2.2.10] - 2026-09-24

### Added
- `SECURITY.md` security policy: security fixes ship as a new patch release of the latest
  minor line (currently 2.2.x) with no backports, and vulnerabilities are reported privately
  through the repository's Security tab rather than in public issues. (#171)
- Benchmark tables gain a per-row **jsonata-core (pure Rust)** column, measured by a new
  `benchmarks/rust` harness that evaluates this project's engine as a Rust library with no
  Python boundary. The column previously labelled `jsonatapy (rust)` is relabelled
  `jsonatapy (json I/O)`: it was always the `evaluate_json` path of the same engine, not a
  separate Rust implementation. (#162)
- The README's performance section now shows an auto-generated chart of the "Realistic
  Workload" benchmarks, regenerated alongside `docs/performance.md` on each release. (#165)
- `CONTRIBUTORS.md`. (#167)

### Changed
- Updated Rust dependencies: `simd-json` 0.18.0 → 0.18.1 (#163), `indexmap` 2.14.0 → 2.14.2
  (#168), and `clap` 4.6.6 → 4.6.7, used only by the `jsonata` CLI (#169).
- CodeQL now runs through GitHub's CodeQL default setup, covering Rust, Python, C/C++,
  JavaScript/TypeScript and GitHub Actions, instead of CodeQL jobs in the Security Scanning
  workflow. (#170, #171)
- The Security Scanning workflow now audits the resolved `uv.lock` with `pip-audit`, not just
  the packages installed on the runner, and fails on a vulnerable locked dependency. It also
  lists `cargo-audit` warnings such as yanked crates, without failing the build on them. (#170)

### Deprecated

### Removed

### Fixed
- The default docs URL (`/stable/`) served the previous release's performance page: the
  release job deployed docs from the release tag, which never contains that release's own
  benchmark numbers. Release docs now take `docs/performance.md` from `main` after the
  benchmark job records it, and the docs workflow can republish the released docs line
  without a new release. (#164)
- Resolved all 18 open CodeQL code-quality alerts in the benchmark and test scripts, and
  implemented the previously stubbed `test_compile_invalid_expression` test. (#170)

### Security
- `Cargo.lock`: `chacha20` 0.10.1 → 0.10.2. 0.10.1 was yanked; it reaches the build through
  `rand` and was compiled into the 2.2.9 Python wheels and CLI binaries. (#170)
- `uv.lock`: `anyio` 4.14.1 → 4.15.1 (CVE-2026-63374, CVE-2026-64847, CVE-2026-63349),
  `cryptography` 49.0.0 → 50.0.1 (PYSEC-2026-3552), and `mkdocs-material` 9.7.6 → 9.7.7
  (PYSEC-2026-3864). These are development and documentation dependencies only; the published
  `jsonatapy` package has no Python dependencies and was not affected. (#170)

## [2.2.9] "Perform-ata" - 2026-08-31

### Changed
- Lambda values now carry their closure directly — `JValue::Lambda(Rc<StoredLambda>)`
  instead of a `lambda_id` name tag resolved through a per-scope side table (#157).
  The `Rc` provides the closure's lifetime, so the side table (`Scope.lambdas`),
  the escape-analysis GC (`extract_lambda_ids`/`collect_lambda_ids` walking every
  block/lambda result, `pop_scope_preserving_lambdas`) and the dual-map handling in
  `unbind`/`clear_current_scope` are gone, along with the O(result size) walk on
  every scope pop. Recursion is late-bound letrec: a closure defined as
  `$f := function ...` records its own name and binds it to itself at each
  invocation, so no `Rc` cycles exist and closures cannot leak (guarded by a
  live-count test). Free-variable capture remains a by-value snapshot at
  definition time, now applied uniformly to lambda-valued variables too.
  Behavioral fixes (all matching jsonata-js, pinned in
  `tests/lambda_closure_suite.rs`): a transform bound to a variable is callable
  and pipeable (`$t := |...|...|; $t(x)`, `x ~> $t`); a partial application
  escaping the scope that defined its target function works; an alias
  (`$g := $f`) survives `$f` being rebound; calling a name rebound to a
  non-function raises T1006 instead of silently invoking the stale lambda; a
  closure captured inside another escaping closure's environment no longer
  dangles. Function equality is now closure identity rather than id-string
  equality. Remaining known divergences from jsonata-js's live-frame capture
  are documented in the same suite's `divergent_from_reference` module.
- Partial application is a typed representation instead of a stringly-typed
  protocol: `StoredLambda` carries an optional `PartialApplication { target,
  bound_args, placeholder_positions, total_args }`, replacing the
  `"__partial_call:name:bool:n"` marker-string body that was parsed at every
  invocation and the `__bound_arg_N` / `__placeholder_positions` /
  `__total_args` / `__partial_target` values smuggled through `captured_env`.
  A user-defined target is a captured closure (`PartialTarget::Lambda`);
  builtins/host functions stay name-resolved at call time
  (`PartialTarget::Named`), preserving call-time shadowing. Partials no longer
  snapshot the entire environment at creation (the old
  `capture_current_environment()` call was only ever a smuggling container),
  and one behavior corner now matches jsonata-js: rebinding a user function
  after partially applying it no longer changes what the partial calls
  (pinned in `tests/lambda_closure_suite.rs` with eight other partial pins).

### Added
- `jsonata_set_limits` on the C ABI: wall-clock timeout (D1012), max AST recursion
  depth (D1011), and max sequence length (D2015) — the same three guardrails the
  Python bindings expose. C embedders previously had no way to bound a runaway
  expression at all (the cleanup review's finding); 0 = unlimited, resettable per
  handle. Covered by the C/C++ smoke tests and a Rust-side capi test.
- `jsonata_core::Expression` — a compile-once API for Rust callers that runs
  compilable expressions on the bytecode VM, exactly like the Python and C
  bindings always have. Until now the VM was unreachable from the pure-Rust
  surface: `Evaluator` always tree-walks, so Rust (and CLI) callers silently
  got the slower path. `Expression::compile(src)?.evaluate(&data)` lowers to
  bytecode lazily and falls back to the tree-walker for non-compilable
  expressions; bindings and host functions still go through `Evaluator`. The
  dispatch now lives in one place (`expression::run_compiled`), shared by the
  Rust API, the Python bindings' `run_eval`, and the C ABI (which previously
  carried a hand-copied duplicate of it), and the CLI uses it when no `--arg`
  bindings are given. The `vm`/`compiler` modules are unconditionally compiled
  again (the cfg gates added earlier in this cycle are gone — the default
  build now has a real consumer).

### Changed
- Python→Rust data conversion — the cost that dominates `evaluate(dict)` on array-heavy
  inputs — is faster on two fronts. `lazy::convert` now dispatches on the exact type object
  and iterates lists via borrowed references instead of pyo3's instance-check chain
  (subclasses still take the original chain, so semantics, error types included, are
  unchanged; pinned by `tests/python/test_convert_fastpath.py`). And the published wheels
  now use mimalloc as the global allocator (new opt-in `mimalloc` cargo feature, enabled in
  `pyproject.toml`), roughly halving the per-list/per-object allocation cost that JValue's
  Rc-per-container representation makes the conversion floor. Measured together on the
  benchmark suite's shapes: "Nested Array Access" (`data[1][1][1][1]`, the one row where
  jsonata-js was still ahead) drops ~35% (12.0µs → 7.8µs on the dev container), the four
  `lazy_check.py` gate rows drop 10–17%, and string-heavy conversion roughly halves. The
  structural fix for the nested-array row — lazy list views — remains deferred (see the
  2026-07-12 lazy-views spec's Limitations).
- The `vm` and `compiler` modules (the bytecode pipeline) are now cfg-gated on the features
  that actually consume them (`python`, `capi`, `bench`) — they were compiled but unreachable
  in a default-feature build, producing 12 permanent dead-code warnings that CI's
  `--all-features` clippy never saw. A default `cargo build` is now warning-clean, and both
  modules carry a header note naming their consumers. List and dict *subclasses* now take the
  boundary converter's fast path too (`PyList_Check`/`PyDict_Check`; iteration was already
  C-level for them, so behavior is unchanged), which let the duplicate slow-path container
  loops be deleted.

### Changed (evaluator internals)
- The vestigial `*_is_explicit_null` plumbing is gone: since the null/undefined split
  (#32) a runtime `JValue::Null` is always an explicit null, yet the flags were still
  computed and threaded through ~20 signatures — nine arithmetic/comparison wrapper
  methods, the `CompiledExpr::ExplicitNull` variant (now `Literal(Null)`), a
  `PushExplicitNull` instruction, and per-instruction bool pairs on the VM's
  arithmetic/comparison opcodes — with both terminal consumers ignoring them (~200
  lines removed). Arithmetic and ordered comparison now have exactly one
  implementation each, shared by the tree-walker, the compiled path, and the VM; as
  part of that, the compiled/VM paths' T2010/T2009 error texts now match the
  tree-walker's richer messages ("Cannot compare X and Y", operator symbol in T2009)
  instead of the generic "Type mismatch in comparison" — same codes, better text, and
  the two engines no longer disagree. `Evaluator::is_truthy` likewise now delegates to
  the shared `compiled_is_truthy` instead of maintaining a twin (#111 had to be fixed
  in both).
- More single-definition consolidation: the two verbatim 45-line signature-error
  translation blocks (direct vs TCO lambda invocation) are one `coerce_lambda_args`
  helper; the five copies of jsonata-js's `hofFuncArgs` argument shaping are two
  helpers (`hof_array_call_args` for $map/$filter/$single, `hof_object_call_args` for
  $sift/$each); the six copy-pasted encoding builtin arms share `unary_string_encoding`.
  `signature.rs` dropped its dead `return_type` field and test-only constructors, and
  a builtin signature that fails to parse now panics at cache build instead of leaving
  that builtin silently unvalidated. `ast_transform.rs`'s 157-line module header — a
  stale task journal whose ~20 line references were all wrong — is a 30-line statement
  of the actual recursion/drop invariants, and `push_ast_node_children`'s leaf arm
  lists every variant explicitly instead of `_ => {}`, so a future `AstNode` variant
  cannot silently opt out of the stack-overflow-on-drop guard.
- Five hand-maintained parallel lists of builtin names (the pure set, the arity table,
  the compilable set, the signature table, and a test's own literal copy) are one
  sorted `builtins::BUILTINS` spec table; `is_pure_builtin`, `is_compilable_builtin`,
  `builtin_arity`, and `signature::builtin_signature` all derive from it, and the
  jsonata-js fixture drift tests still police the data. Adding a builtin is now one
  row plus its dispatch arm. Membership and values are unchanged (the table was
  generated mechanically from the lists it replaces).
- The bare-`AstNode::Name` arm of `evaluate_internal_impl` — a private field-access
  copy that had drifted (kept nulls, never flattened, no tuple or lazy-dict handling)
  and that instrumentation shows no expression in any suite reaches — now delegates
  to `compiled_field_step`, the semantics owner for a single field step.

### Deprecated

### Removed
- Repository hygiene: the checked-in `rustup-init.exe` (12.9 MB Windows installer that
  dominated clone size and permanently tripped the file-size lint), the orphaned root
  `node_modules/jsonata/` copy (~830 KB; nothing referenced it — the benchmark harness
  installs its own under `benchmarks/javascript/`, and the reference implementation is the
  `tests/jsonata-js` submodule), and the stale `src/parser/README.md` (every structural
  claim in it — line counts, ranges, even the crate name in its example — was wrong).
- Dead code that survived the 2.2.8 builtins consolidation: `functions::numeric::{max,
  min, average}` and `functions::object::{keys, lookup}` had no callers and encoded
  pre-#109 semantics the engine no longer has (`Null` instead of `Undefined` on empty
  input, no nested-array recursion) — a trap for anyone fixing a `$max`/`$lookup` bug in
  the wrong place. Their tests, which pinned the wrong behavior, went with them. Also
  removed the unused `datetime::parse_iso8601`. Technically these were `pub` items of the
  crate, so strict semver would call this a breaking change; they were never used by the
  engine itself.

### Fixed
- Two families of tree-walker drift found by unifying the remaining field-extraction
  loops onto `compiled_field_step` (each pinned on BOTH engines in
  `tests/python/test_field_step_and_arraygroup.py` with jsonata-js reference outputs):
  the single-step-Name fast path skipped null-valued fields and returned Null on empty
  (`p` over `[{"p":null},{"p":2}]` was `2` on the tree-walker, `[null,2]` on the VM and
  in the reference — the engines disagreed); and the `.[...]` array-group constructor
  kept undefined elements as null (`foo.blah.[baz]` gave `[[..],[null],[null]]` instead
  of `[[..],[],[]]`, masked downstream by that null-skip), while its empty results
  conflated "constructed empty array over a single value" (kept: `{"a":1}.[b]` is `[]`)
  with "mapped over an empty array" (undefined: `emptyarr.[b]`). Both tree-walker
  Name-step loops (the fast path and the general step loop's inner loop) now delegate
  to `compiled_field_step`, deleting ~100 lines of drifted copies; the reference
  suite's `array-constructor/case013`/`case014` now pass by the correct route. The
  fast path's tuple branch (a third copy, with the same null-skip drift) is deleted
  outright — tuple streams fall through to the general step loop's single tuple
  implementation, and `$#$i.p` over `[{"p":null},{"p":2}]` is now `[null,2]` on both
  engines, matching the reference.
- Errors carry their JSONata spec code at the front of the message again: the
  `FunctionError` wrapping used to bury codes behind prose prefixes ("Runtime
  error: D3030: Cannot convert 'x' to number"), so the C ABI, the Rust CLI, and
  the Python CLI each grew a different classifier and disagreed on whether the
  same error was coded. The inner message now passes through unwrapped
  ("D3030: ..."), `EvaluatorError::code()` / `evaluator::error_code_prefix` is
  the one definition of "coded error" (prefix-anchored), and the C ABI and both
  CLIs classify with it — the same failure now presents identically in every
  binary. The C ABI's mid-string code scan is retired (it existed only to see
  through the now-removed prose prefixes).
- Number stringification now matches jsonata-js exactly (verified against the pinned
  reference with a 307-case randomized differential over scalars, containers,
  prettified output, and `&` concatenation). Three divergences fixed: non-integers
  were truncated to 14 significant digits instead of rounded to 15 (`$string(1/3)`
  was `0.33333333333333`, now `0.333333333333333` — the old formatter counted the
  `0` of a leading `0.` as significant); integer-valued floats above 2^53 printed
  their exact i64 digits instead of the float's shortest round-trip decimal; and
  numbers nested in containers went through serde with different rules again.
  `$string` now stringifies through its own writer implementing the reference's
  replacer (functions → `""`, non-integers → `toPrecision(15)`), and one
  `value::js_number_to_string` defines JS number printing (plain digits in
  [1e-6, 1e21), exponential with `+` outside, `-0` as `0`) for `$string`, concat,
  `Display`, and `$join`. Pinned by `tests/python/test_number_stringification.py`.
- `$var.field` over an array containing nested-array elements now recurses into
  them like jsonata-js's `lookup`: `($v := [[{"p":1}],{"p":2}]; $v.p)` is `[1,2]`
  (previously `2` — the tree-walker's two-step fast path hand-rolled its mapping
  loop and silently skipped non-object elements; it now delegates to the shared
  field step). Found while consolidating the seven divergent field-extraction
  loops the cleanup review flagged; pinned by `tests/python/test_var_field_nested.py`.
- Regex literals now honor the `m` (multiline) flag in `$match` and the `~>`
  chain-pipe, matching `$split`/`$replace` and jsonata-js — the two paths
  previously translated only `i` (see `tests/python/test_regex_flags.py`).

### Security

## [2.2.8] "Conform-ata" - 2026-08-25

Primarily a conformance release, with documentation work on the Rust crate alongside it. Most
of what follows brings `jsonatapy` closer to the pinned jsonata-js (v2.2.2), and a fair amount
of it **changes the answer** for expressions that already run today. If you are upgrading, the
summary below is the part worth reading; the itemised entries follow.

### What changed, and who it affects

**Boolean coercion of containers — the broadest change.** JSONata has one truthiness rule and
applies it recursively: a container is truthy only if some element is truthy, all the way down.
`jsonatapy` had three rules, and the one every implicit consumer used asked only "is it
non-empty?". A single-element array holding a falsy value — `[0]`, `[""]`, `[false]`, `[null]` —
was therefore truthy where the reference says false. That affects `? :`, `and`, `or`, `$not`,
filter predicates, `$filter`, and any lambda whose result is coerced.

*You are exposed if* your data holds one-element arrays of falsy values (`{"flags": [false]}`,
`{"counts": [0]}`) or you build them (`[expr]`, `expr[]`, `$map`, `$filter`). Ordinary path
expressions are unaffected — a path matching one value unwraps to the scalar, so
`items[v=0].v` was already `0`, not `[0]`.

**`$formatNumber` produces different numbers.** Rounding was half-away-from-zero; the reference
rounds half-to-even. `$formatNumber(12.345, "#,##0.00")` was `"12.35"` and is now `"12.34"`.
Three further defects around empty fractional parts, optional digits and exponents are fixed in
the same pass.

*You are exposed if* you format numbers for display or comparison and depend on the previous
rounding.

**Sequence and null handling in paths.** `*` on a value with no children is `undefined` rather
than `null`; `*` and `#$i` now unwrap a lone result like every other sequence-producing step;
an explicit null is treated as a value by object construction and `[]` rather than
short-circuiting them; and `[]` and `[true]` are finally distinct operators.

*You are exposed if* you rely on the shape (wrapped vs unwrapped) of single-result expressions,
or on `null` where the reference produces `undefined` — the two differ in object construction,
which drops undefined-valued keys but keeps null-valued ones.

**Stricter argument validation.** Six builtins (`$base64encode`, `$base64decode`, `$toMillis`,
`$fromMillis`, `$formatInteger`, `$parseInteger`) had no signature at all and so validated
nothing. They now reject an explicit null with `T0410` where they previously returned `null`,
and they accept the context forms (`str.$base64encode()`) that never worked.

*You are exposed if* you pass a possibly-null value to any of those six and relied on getting
`null` back rather than an error.

**More permissive parsing in two places.** `$base64decode` now accepts what the reference
accepts — partial quanta, characters outside the alphabet, the URL-safe alphabet — instead of
raising. `$parseInteger` returns `NaN` for a value that does not match its picture rather than
raising `D3136`.

*You are exposed if* you depended on those raising to detect bad input.

**Error codes.** This is the largest single change by count. Errors across the evaluator and the
parser reported the wrong JSONata code, or none at all — an error with no code is not something
a caller can branch on. Of the reference suite's 273 code-bearing cases, 107 could not be
verified at 2.2.7 because our error carried no code to compare; that is now 2, and those two are
unreachable rather than unfixed. Parse errors in particular went from uncoded prose to carrying
`S0101`, `S0103`, `S0104`, `S0105`, `S0202`, `S0203`, `S0204`, `S0207`, `S0208`, `S0211`, `S0212`
and `S0401`, so a syntax error is now distinguishable from any other failure.

**Things that used to fail and now work.** Passing a builtin by reference through a variable
(`$f := $uppercase; $map(arr, $f)`) returned empty strings and now works, for every builtin.
`$eval` works as a callback. `$single` is recognised when passed by reference. Twenty-four
builtins that worked in direct calls but raised when passed to `$map`/`$filter` now behave
identically either way.

**Documentation — the Rust crate.** Its examples were marked `rust,ignore`, so nothing verified
they were correct; they are now four compiling doctests. Five rustdoc warnings that rendered as
broken links on docs.rs are gone, the crate header no longer names the wrong crate, and the
module list no longer advertises two private modules while omitting two feature-gated ones. On
the Python side, the package is classified Production/Stable rather than Beta — it still said
Beta at full reference-suite parity. Itemised under Added, Changed and Fixed below.

**Internals with no behavioural intent.** Builtin dispatch is now a single shared
implementation rather than three partial copies, and the differential harness gained the
ability to see distinctions it was previously blind to — `null` vs `undefined`, error codes,
and by-reference dispatch of evaluator-dependent builtins. Each of those blind spots was
hiding real divergences, which is where most of this release came from.

### Compatibility

The differential corpus — over 20,000 comparisons against jsonata-js across two engines and two
input paths — has **no known divergences** for the first time. The one deliberate exception is
base64's character set, documented below.

All 1686 reference-suite cases pass, and each now runs through **both** evaluation engines —
the suite previously ran only whichever the default resolved to, so the tree-walker was
exercised by the differential corpus and nowhere else.

Worth stating plainly rather than quoting the pass count: 43 of its error-expecting cases still
assert only that *something* was raised, because the errors we produce for them carry no JSONata
code to compare, and 15 more specify an error object that is not inspected. That is
[#144](https://github.com/txjmb/jsonata-core/issues/144), and it is mostly parser errors. It is
a gap in what the suite verifies, not a set of known failures — a test now pins the count so it
cannot grow unnoticed.


### Added
- The `jsonata-core` crate documentation now carries four compiling examples — quick start,
  compile-once/evaluate-many, error handling, and host functions via `register_fn`. The
  crate-level example was previously marked `rust,ignore`, so nothing verified it was correct;
  `cargo test --doc` now runs 5 doctests.

### Changed
- The published Python package is now classified `Development Status :: 5 - Production/Stable`.
  It still read `4 - Beta` at full reference-suite parity, and that classifier is the only
  signal the PyPI sidebar and downstream trend trackers read.
- Every builtin that needs only its arguments is now implemented once, in `src/builtins.rs`,
  and shared by the compiled path and the tree-walker instead of being written out in each.
  Fifty-three builtins were spread across two dispatch sites: twenty-nine were implemented
  twice, and twenty-four existed in exactly one, which is why `$type(x)` worked while
  `$map(arr, $type)` raised. The differential corpus and the 1686-case reference suite
  confirm the extraction preserves *value* and *error* behaviour for every builtin other
  than the six listed under Fixed below. Both harnesses collapse `null` and `undefined` to
  Python `None`, so that axis is confirmed only where the corpus's new object-construction
  probes cover it directly (an undefined-valued key is dropped, a null-valued one is kept).
  `$string()` against an explicit-null context is a further route disagreement at the
  pre-branch baseline: the compiled path answered `undefined`, the tree-walker answered
  `null`. The shared dispatcher answers `null` on both. `evaluate_function_call` drops from
  2688 lines to 1266.
  (issue [#107](https://github.com/txjmb/jsonata-core/issues/107))

### Deprecated

### Removed

### Fixed
- The last uncoded errors carry their code: calling a non-function is `T1006`, partially
  applying one (a call carrying a `?` placeholder) is `T1008`, assigning to something that is
  not a variable is `S0212`, and a type parameter applied to something other than a function or
  array is `S0401`. Every reference case that names an error code now has that code compared
  against ours, except two that cannot be reached at all — `$encodeUrl` on an unpaired
  surrogate, where the expression never crosses into Rust to be parsed.
  (issue [#144](https://github.com/txjmb/jsonata-core/issues/144))
- Parse errors carry their JSONata code. Unterminated strings are `S0101`, unsupported escapes
  `S0103`, a malformed `\u` escape `S0104`, an unterminated backquoted name `S0105`, a wrong
  token `S0202`, running out of input while expecting one `S0203`, an unknown operator `S0204`,
  an unexpected end of expression `S0207`, and a symbol used where an operand belongs `S0211`.
  Previously all of these were uncoded prose, so callers branching on error codes could not
  distinguish a syntax error from any other failure.
  (issue [#144](https://github.com/txjmb/jsonata-core/issues/144))
- Nine more evaluator errors carry their JSONata code: `$sqrt` of a negative number is `D3060`,
  `$power` overflowing is `D3061`, the single-argument `$sort` on mixed types is `D3070`,
  `$single` matching more than one value is `D3138`, a non-string object key is `T1003`, a
  non-function right side of `~>` is `T2006`, and `$split` given a matcher function that does
  not produce the expected structure is `T1010`. Calling a function without its `$` splits the
  way jsonata-js splits it: a name that *is* a builtin gets `T1005` with the "did you mean
  `$name`?" suggestion, anything else gets `T1006`.
  (issue [#144](https://github.com/txjmb/jsonata-core/issues/144))
- `$decodeUrl` and `$decodeUrlComponent` report `D3140` on malformed input, naming the function
  and quoting the value as jsonata-js does, instead of an uncoded "Invalid percent-encoded URL".
- An expression containing an unpaired surrogate no longer leaks a raw `UnicodeEncodeError`. A
  Python `str` can hold one and a Rust `String` cannot, so such an expression cannot cross the
  boundary to be parsed at all; PyO3's codec error now becomes a `ValueError` naming the
  surrogate and its position, so the library keeps a single error type. (`$encodeUrl` on a lone
  surrogate is `D3140` upstream; there is no point at which we could raise it, since the
  expression never parses.)
- The reference suite compares the `code` of cases that specify an error *object*, not just
  those with a bare `code` field. Nothing about those 15 was checked before.
- `$.7a` now raises `S0201`, not `S0213`. jsonata-js raises `S0213` ("literal value cannot be
  used as a step") from a pass that runs *after* parsing, so an unexpected trailing token fails
  the parse first; we raised it inline, before the trailing token was reached. Our `S0213` was
  already right for `$.7` and `a.7` — only the ordering was wrong. A leftover token now also
  carries `S0201`, the code the reference uses for it, instead of an uncoded "Expected end of
  expression".
- Every reference-suite case now runs through both evaluation engines, and the suite pins how
  many of its error cases it cannot actually verify. At 2.2.7 four cases had the two engines
  raising different errors, each accepted because both were errors and the check was loose.
- The test reporter no longer crashes the run with an `INTERNALERROR` when a non-parametrized
  test fails; it read `item.callspec` unguarded on the failure path.
- The reference-suite harness compares error codes it previously ignored. `extract_error_code`
  was anchored to the start of the message, so any coded error carrying a prefix — `"Runtime
  error: D3030: ..."`, `"Parse error: Invalid syntax: S0209: ..."` — read as *uncoded*, and an
  uncoded error is accepted for any expected code. 36 cases that emit exactly the right code
  were passing without it ever being compared, and one emitting the wrong code passed the same
  way. Now 228 of the 273 code-expecting cases are genuinely compared, up from 191.
  (issue [#144](https://github.com/txjmb/jsonata-core/issues/144))
- Five rustdoc warnings that rendered as broken links on docs.rs are gone. JSONata syntax in
  doc comments — `[expr]`, `|location|update[,delete]|` — was being parsed as intra-doc links,
  and `Rc<str>` as an unclosed HTML tag. `cargo doc` is now warning-free under both the default
  features and `--all-features`.
- The crate's documentation header said `jsonatapy` (the crate is `jsonata-core`), and its
  module list advertised `datetime` and `signature` as public when both are private while
  omitting the feature-gated `lazy` and `capi`.
- A positional predicate that names the same index more than once now repeats the element, as
  jsonata-js does: `nums[[0,0]]` is `[10, 10]`, not `10`. The reference walks the selector array
  and pushes the item on every hit; we used an `any()`-style membership test, which can only ever
  yield each element once. Singleton sequences repeat too — `num[[0,0]]` is `[5, 5]`.
- The tree-walker now recognises an *array* of indices as a positional selector against a scalar.
  It tested only for a single number, so `num[[0]]` was `undefined` and `num[[1]]` was `5` — both
  inverted, because the array fell through to the truthiness branch where an all-falsy container
  is falsy and a non-empty one is truthy. The compiled path was already correct, so the two
  engines disagreed.
- `$eval` can be passed by reference: `$map(["1+1"], $eval)` is `2` rather than an error. It is
  the one evaluator-dependent builtin whose arguments are ordinary values — an expression string
  and an optional focus — so unlike the other nine it runs from evaluated values. Its
  implementation is now shared by the two dispatch paths rather than living only in
  `evaluate_function_call`.
- The other nine evaluator-dependent builtins (`$map`, `$filter`, `$reduce`, `$single`, `$sift`,
  `$each`, `$sort`, `$match`, `$replace`) now raise `T0410` when handed to a higher-order
  function, matching jsonata-js, instead of an uncoded internal error. They still cannot run
  as callbacks — each needs a *function* argument and a callback receives a value and an index,
  which the reference rejects on the signature too — so this is the error code, not the
  behaviour.
- `$single` is recognised as a builtin when passed by reference. The internal name list carried
  `singletonArray`, which is not a JSONata function and appears nowhere in jsonata-js, and
  omitted `single` — so `$map(arr, $single)` raised "Argument 2 must be Function" while direct
  calls worked. (issue [#140](https://github.com/txjmb/jsonata-core/issues/140))
- `$eval(null)` now raises `T0410` rather than returning `null`. The reference's signature is
  `<sx?:x>`, and `s` admits *missing* but not null; `$eval(nothing)` still propagates undefined.
- Truthiness is now one rule, applied recursively, matching `$boolean`. JSONata coerces a
  value to boolean the same way everywhere: a container is truthy only if some element is
  truthy, checked all the way down, so `[0]`, `[[0]]` and `[0,0]` are falsy. `jsonata-core`
  had three rules — `$boolean` (correct), a flat "is it non-empty?" used by every implicit
  consumer, and a third half-recursive one used only by `?:`. `$not([0])` was `false` where
  `$boolean([0])` was already `false`, so `$not` was not computing `!$boolean(x)`. This
  changes the answer for `$not`, `? :`, `and`, `or`, filter predicates, `$filter` and any
  lambda whose result is coerced — 54 measured cases across those seven consumers — whenever
  the value is a container whose contents are all falsy. The `?:`-only rule is deleted rather
  than realigned: with `is_truthy` correct the two agree exactly.
  (issue [#111](https://github.com/txjmb/jsonata-core/issues/111))
- `$formatNumber` now produces the same value as jsonata-js. Four separate defects, all in
  picture analysis and formatting:
  - **Rounding was half-away-from-zero, not half-to-even.** The reference routes this through
    the same helper `$round` uses. `$formatNumber(12.345, "#,##0.00")` was `"12.35"` and is
    `"12.34"`; `$formatNumber(0.25, "0.0")` was `"0.3"` and is `"0.2"`. Our `$round` builtin
    was already correct — `$formatNumber` simply did not use it. This produced wrong numbers
    for ordinary pictures, not just edge cases.
  - **An empty fractional part invented a digit and a separator.** Fractional digit counts now
    come only from the picture, so `"0."` has none: `$formatNumber(1.5, "0.")` was `"1.5"` and
    is `"2"`, and `$formatNumber(1, "0.")` was `"1."` and is `"1"`.
  - **`#` did not suppress a leading zero.** `$formatNumber(0.25, "#.#")` was `"0.3"` and is
    `".2"`, per F&O 4.7.4's adjustments to the minimum digit counts.
  - **The exponent's upper bound was inclusive.** `$formatNumber(1, "#.e0")` was `"0.1e1"` and
    is `"1.0e0"`.

  326 cases across 21 pictures now agree, including negatives, grouping, sub-pictures and
  percent/per-mille. Values at or beyond `1e21` are deliberately excluded: JavaScript switches
  to exponential notation there and the reference formats the resulting text as if it were
  digits, so `$formatNumber(1e21, "#,##0.00")` is `"1e,+21.00"` upstream — a grouping separator
  inside the exponent. (issue [#136](https://github.com/txjmb/jsonata-core/issues/136))
- `$formatNumber` now reports the same picture-string error as jsonata-js. The reference runs
  every sub-picture check in sequence and lets the *last* failure name the error (F&O 4.7.3);
  ours returned on the first, so a picture failing several checks reported the wrong one —
  `"k"` fails both `D3085` and `D3086` and is `D3086`, `"%%"` was `D3082`, `".."` was `D3081`
  and `"e"` was `D3085`. A picture containing no active character at all was also swallowed
  whole as a prefix rather than treated as the active part, which is what stopped `D3086` from
  ever firing for `"k"` or `"%%"`. 29 pictures now agree where 7 diverged.
  (issue [#135](https://github.com/txjmb/jsonata-core/issues/135))
- Error *codes* now match jsonata-js where they did not. The differential harness compared
  only "did it raise", so any error satisfied an expected error — `$replace(1)` raising
  "Argument count mismatch" read as a match for the reference's `T0410`. Comparing codes
  surfaced 112 cases across nine shapes, all now fixed: signature arity failures carry `T0410`;
  `$single` reports `D3138`/`D3139`; `$power` with a missing exponent reports `D3061`;
  `$toMillis` on an unparseable timestamp reports `D3110`; `$millis`/`$now` handed arguments
  by a higher-order function report `T0410`; and `$error`/`$assert` treat an undefined argument
  as the signature says they must — `s`/`b` admit *missing*, so `$error(missing.x)` is
  `D3137` ("no message") and `$assert(missing.x)` is `D3141` (a failed assertion), not type
  errors. (issue [#126](https://github.com/txjmb/jsonata-core/issues/126))
- A builtin bound to a variable now works as a callback: `($f := $uppercase; $map(arr, $f))`
  is `["A", "B"]` rather than `["", ""]`. Binding stores a `JValue::Builtin`, which is not a
  lambda, so `apply_function` fell through to evaluating `$f` as an ordinary variable and the
  callback yielded the function value instead of calling it. Callback arity was resolved from
  the variable's name too, so `$map` handed a one-argument builtin all three of its arguments.
  Both now resolve through the bound builtin, and a host-registered override of the same name
  still suppresses arity truncation. Every builtin was affected, not just the reported
  `$uppercase`; direct invocation (`$f("a")`) always worked, which is why this looked narrow.
  (issue [#126](https://github.com/txjmb/jsonata-core/issues/126))
- `$base64decode` now accepts what jsonata-js accepts. The reference decodes through Node's
  `Buffer`, which ignores characters outside the base64 alphabet, stops at the first padding
  character, takes the URL-safe alphabet alongside the standard one, and drops an incomplete
  trailing quantum — so `$base64decode("a")` is `""`, `$base64decode("YQ")` is `"a"` and
  `$base64decode("!!!!")` is `""`, where a strict decoder rejects all three.
- `$parseInteger` no longer raises `D3136` on a value that does not match its picture. The
  reference runs the picture parse without validating the input — its own source marks that
  path `TODO validate input based on the matcher regex` — so the answer is JavaScript's
  `parseInt`: a leading run of digits, or `NaN` when there is none. `$parseInteger("12a", "000")`
  is `12` and `$parseInteger("abc", "000")` is `NaN`. A malformed *picture* still raises
  `D3130`, and the letters/roman/words parsers are untouched because date-time component
  parsing shares them and needs the error. (issue [#126](https://github.com/txjmb/jsonata-core/issues/126))

- An explicit null now behaves as a value in object construction and in the `[]` array-keep,
  rather than short-circuiting them: `nul{"a": $}` is `{"a": null}` (it was `null`, and
  disagreed with the dotted `nul.{"a": $}`, which was already right), `nul[]` is `[null]`,
  and `nul[][0]` is `[null]`. Four separate sites each carried a pre-`Undefined` `JValue::Null`
  arm that made the operation a no-op. `emptyarr[]` is now `[]` rather than `undefined` — an
  empty array held in a field is a value, unlike an empty result sequence such as `arr.p` over
  `{"arr": []}`, which stays `undefined`.
- `[]` and `[true]` are no longer the same thing. Both parsed to `Predicate(Boolean(true))`,
  but jsonata treats them as different operators: `[]` keeps the result an array while
  `[true]` is an ordinary filter that keeps everything and then unwraps a lone result. One of
  the two therefore had to be wrong for every input — `num[]` and `num[true]` were both `[5]`
  where the reference gives `[5]` and `5`. A dedicated `AstNode::KeepArray`/`Stage::KeepArray`
  marker separates them. (issue [#126](https://github.com/txjmb/jsonata-core/issues/126))
- `#$i` positional binding now unwraps a one-value result, matching every other
  sequence-producing step: `num#$i` is `5` rather than `[5]`, and `deep#$i.$i` is `0` rather
  than `[0]`. The rule holds for every input kind — `arr#$i` and `arrobj#$i` only ever looked
  correct because a multi-element result has no singleton to unwrap, and the filtered form
  `arr#$i[$i=0]` was right for the unrelated reason that a filter predicate already forced
  the unwrap. (issue [#126](https://github.com/txjmb/jsonata-core/issues/126))
- `*` applied to anything without children is now `undefined` rather than `null`, and its
  result unwraps a lone value the way every other sequence-producing step does. jsonata-js
  guards the wildcard with `typeof input === 'object' && input !== null`, so `num.*`,
  `str.*`, `true.*` and the rest all map over nothing; only the `null` case had been fixed
  here, leaving the arm inconsistent with the catch-all beside it, and the two collapse into
  one now that they give the same answer. Separately, `*` was missing from the list of steps
  that produce a query-result sequence — the list `**` and filter predicates are already on —
  so a one-value result stayed wrapped: `deep.*` over `{"a": {"b": 1}}` was `[{"b": 1}]` and
  is now `{"b": 1}`, which also lets `deep.*.*` reach the inner value instead of an array.
  (issue [#126](https://github.com/txjmb/jsonata-core/issues/126))
- Six builtins — `$base64encode`, `$base64decode`, `$toMillis`, `$fromMillis`,
  `$formatInteger` and `$parseInteger` — now validate their arguments. They had no entry in
  the builtin signature table, and a missing entry is not a weaker check but no check at
  all: validation returns early for a name it does not know, so these six fell back to
  hand-rolled arity and type guards. An explicit null returned `null` where jsonata-js
  raises `T0410` (`$base64encode(null)`), the `-` context marker never fired
  (`str.$base64encode()` was `null`, not `"YQ=="`), `$formatInteger`'s context form was
  rejected as an arity error, and `$base64encode`/`$base64decode` raised a type error on a
  missing argument instead of propagating `undefined`. The table had drifted to a strict
  *subset* of jsonata-js's own — 55 of its 63 entries, every one byte-identical, with eight
  simply absent — which is why nothing caught it; a new test compares the two tables in
  both directions against a generated fixture, so a submodule bump that adds or changes a
  signature now fails CI. The two entries still absent are deliberate and named in that
  test: `$clone` is not implemented here at all, and `$eval` needs the evaluator.
  (issue [#126](https://github.com/txjmb/jsonata-core/issues/126))
- `$sum`, `$max`, `$min` and `$average` over a path of the form `array.field` no longer
  silently skip non-numeric values. The fused aggregate fast path
  (`Evaluator::try_fused_aggregate`) reimplemented aggregate semantics rather than
  delegating to them, and treated a present non-numeric field the same as an absent one.
  With `{"orders": [{"p": 1}, {"p": "free"}]}`, `$sum(orders.p)` returned `1` instead of
  raising `T0412` — a plausible but wrong number rather than an error. The same path also
  returned `0`/`null` for an empty sequence where jsonata-js returns `undefined`. The fast
  path now declines when its assumptions do not hold, so the canonical aggregate produces
  both the error and the empty-sequence semantics. (issue [#97](https://github.com/txjmb/jsonata-core/issues/97))
- Builtin argument handling now matches jsonata-js for a missing argument in a *required*
  slot. The reference validates a call and then hands the arguments to the function body
  unchanged, so an undefined that the signature admitted reaches a JavaScript expression
  and JavaScript's coercion supplies the answer: `$substring("abcdef", missing.x)` is
  `"abcdef"` (and `$substring("abcdef", missing.x, 2)` is `""`, because the undefined start
  makes the end `NaN`), `$pad("a", missing.x)` is `"a"`, and `$substringBefore` and
  `$lookup` stringify the missing argument to the literal `"undefined"` rather than
  treating it as absent. `$trim(missing.x)` propagates undefined instead of raising.
- `$substring`, `$substringBefore` and `$substringAfter` given a single missing argument
  now raise `T0411` on both engines. The compiled path applied its undefined-propagation
  shortcut before signature validation; jsonata-js validates first, and for these three
  the lone undefined argument binds to parameter 2 while parameter 1 comes from the
  context. The tree-walker never had the shortcut, so the two engines disagreed.
- `$spread` and `$each` now follow jsonata-js's sequence rules: `$spread({"k": 1})` is the
  object rather than `[{"k": 1}]`, and `$spread([])`, `$spread({})` and `$each({}, fn)` are
  `undefined` rather than empty containers. `$spread`'s *array* branch is deliberately
  exempt — the reference folds it with `concat`, which drops the sequence flag — so
  `$spread([{"k": 1}])` stays wrapped. `$each` also no longer drops explicit nulls from its
  results.
- `$sift(obj)` now raises instead of returning `undefined`. The one-argument form is
  `$sift(function)`, with the object taken from the context.
  (issue [#104](https://github.com/txjmb/jsonata-core/issues/104))
- `$trim`, `$merge`, `$reverse`, `$distinct`, `$join` and `$keys` given a missing argument
  now yield `undefined` rather than `null`, matching jsonata-js. This was visible through
  object construction, which drops an undefined-valued key but keeps a null-valued one:
  `{"k": $trim(missing)}` was `{"k": null}` and is now `{}`. For the first five, the two
  evaluation routes previously disagreed — the compiled/VM path returned `null` while the
  tree-walker returned `undefined` — and the shared dispatcher makes them agree. `$keys`
  was wrong on both routes; the tree-walker arm had no `Undefined` case at all, and the new
  shared dispatcher's corpus is what exposed it.
  (issue [#107](https://github.com/txjmb/jsonata-core/issues/107))

### Deliberately not changed
- `$base64encode`/`$base64decode` keep treating their payload as UTF-8, because jsonata's own
  documentation asks for both latin1 *and* UTF-8 and its implementation matches only the first.
  `$base64encode` is documented as latin1 — "all characters in the string are in the 0x00 to
  0xFF range... Unicode characters outside of that range are not supported" — while
  `$base64decode` is documented as "using a UTF-8 Unicode codepage", which its implementation
  does not do. No reading of the reference is self-consistent, and UTF-8 on both sides is the
  half that matches a documented contract exactly while also round-tripping. Above `0xFF`
  nothing is defined at all: `window.btoa` throws `InvalidCharacterError` where Node truncates
  each UTF-16 code unit to a byte, so browser and Node disagree. The cost is real but narrow —
  for `0x80`–`0xFF`, encode has an environment-independent documented answer we do not give
  (`$base64encode("héllo")` is `"aOlsbG8="` upstream, `"aMOpbGxv"` here); matching it would
  require latin1 decode too, which would then contradict the decode docs. A unit test pins our
  choice, with the full reasoning, so it cannot flip unnoticed.
  (issue [#126](https://github.com/txjmb/jsonata-core/issues/126))

### Security

## [2.2.7] - 2026-07-21

### Added

### Changed
- Dependabot no longer auto-bumps the `tests/jsonata-js` reference submodule (removed the
  `gitsubmodule` ecosystem entry). Reference-suite updates are handled by the
  `sync-jsonata.yml` workflow, which runs the conformance suite against each new jsonata-js
  release and opens a tracking issue (or a clean PR) — avoiding context-free failing bump
  PRs like #82.

### Deprecated

### Removed

### Fixed
- Ensures compliance with the **jsonata-js 2.2.2** reference test suite (reference submodule
  bumped to `6c7e95f`); the full reference suite — 1686 cases — passes. Three behavior
  changes were required to match jsonata-js 2.2.2:
  - `$contains(str, token)` now returns `undefined` when either argument is undefined,
    instead of raising a type error (jsonata-js #809).
  - `$each(obj, fn)` now returns `undefined` when its first argument is undefined, instead
    of raising `each() first argument must be an object`.
  - An object constructor (group-by) applied to an empty or undefined sequence now yields
    an empty object `{}` instead of `undefined` (jsonata-js #817, "correctly handle empty
    joins"); `null` input still returns `null` and non-empty grouping is unchanged.

### Security

## [2.2.6] - 2026-07-20

### Added
- Host-callable custom functions (Rust core): `Evaluator::register_fn` and
  `Evaluator::register_fn_override` let a host register native functions callable
  from an expression as `$name(...)` — the equivalent of jsonata-js's
  `registerFunction`. Functions are plain closures
  (`Fn(&[JValue]) -> Result<JValue, EvaluatorError>`) and resolve after the
  expression's own bindings/lambdas and before built-ins. `register_fn` rejects
  collisions with built-ins; `register_fn_override` allows deliberately replacing
  the impure built-ins (`$now`, `$millis`, `$random`, `$eval`) for determinism
  injection or sandboxing. Evaluation stays synchronous. See
  `examples/host_functions.rs` and the Rust crate docs.
- Host-callable custom functions (Python binding): `JsonataExpression.register(name,
  func)` and `.register_override(name, func)` expose the above to Python. The callable
  receives already-evaluated positional arguments and must return a JSON-compatible
  value synchronously; an `async def` (coroutine) is rejected at call time with
  guidance to await I/O outside jsonata and pass results via `bindings`. Collision and
  compilable-builtin-override rules are validated at `register()` time.
- Host-callable custom functions (C ABI): `jsonata_register_fn(expr, name, fn, user_data)`
  and `jsonata_register_fn_override(...)` expose the feature to C and any language with C
  interop. The callback receives its arguments as a JSON array string and returns a JSON
  result string (jsonata copies it; the host retains ownership), or NULL to signal an error.
  See `bindings/c/jsonata.h`, `bindings/c/README.md`, and `bindings/c/examples/smoke.c`.

### Changed

### Deprecated

### Removed

### Fixed
- Path expressions no longer drop explicit `null` values from query-result sequences.
  `evaluate_path`'s array-mapping fast path predates the null/undefined migration in #32
  and skipped both, so `arr.p` over `[{"p": 1}, {"p": null}]` returned `1` instead of
  `[1, null]`. Only an *absent* field is undefined and drops out; a present `null` is a
  value and stays. Fixed for both the JSON and Python-dict (lazy view) routes. This
  corrects everything downstream of such a sequence — `$count`, array construction,
  comparison and arithmetic operands, and the fused aggregates, which now raise `T0412`
  on a null element rather than silently summing around it.
  ([#98](https://github.com/txjmb/jsonata-core/issues/98), root cause 1)
- Filter predicates now unwrap a single-element result, so `arr[p = 1]` is `{"p": 1}` rather
  than `[{"p": 1}]`. The tree-walker decided this from `step.stages` alone, but `arr[p = 1]`
  parses its predicate as a `Predicate` step *node* with empty stages, so no filter written
  that way was ever recognised as an array operation. Numeric-literal predicates are excluded:
  those are index access and already return the selected element, so counting them would
  unwrap twice and turn `a[0]` over `[[5]]` into `5`.
  ([#98](https://github.com/txjmb/jsonata-core/issues/98), root cause 2)
- Numeric filter predicates now select by position instead of being treated as truthy. In
  JSONata `arr[p]` keeps an element only when `p` equals that element's own index; negative
  values count from the end and fractional values floor, and an array of numbers is a set of
  such indices. The tree-walker previously evaluated the predicate against the whole array
  and treated a numeric result as a multi-index selector, so `arr[p]` over
  `[{"p": 1}, {"p": 2}]` returned both elements instead of nothing. Fixed for standalone
  predicates; filters in *stage* position (`a.b[-1]`, which maps the index over each
  extracted sub-array) keep their existing semantics.
  ([#98](https://github.com/txjmb/jsonata-core/issues/98), root cause 3)
- The compiled path and bytecode VM now apply the same index rule. `CompiledStep` records
  whether its filter came from a standalone `Predicate` step or a `Stage::Filter`, a
  distinction the compiler previously discarded on the stated assumption that "both
  encodings have identical runtime semantics" -- true for boolean predicates, false for
  numeric ones. ([#98](https://github.com/txjmb/jsonata-core/issues/98), root cause 3)
- A predicate applied to a non-array value now treats it as the singleton sequence it is:
  index 0, length 1. `arr[p]` over `{"p": 1}` is undefined (1 does not match index 0) and
  `arr[-1]` wraps to the value itself. A string predicate on an object is no longer computed
  property access -- `o["a"]` keeps the object because a non-empty string is truthy, matching
  jsonata-js, rather than looking up the key.
  ([#98](https://github.com/txjmb/jsonata-core/issues/98), root cause 4)
- A non-empty Python `dict` is no longer falsy on the bytecode VM and compiled paths.
  Dicts cross the boundary as a lazy view rather than a materialised object, and
  `compiled_is_truthy` had no arm for that variant, so it fell through to its catch-all and
  returned `false` for every one. This affected any truthiness context on the compiled path
  -- `o ? a : b`, `and`/`or`, `$boolean`, `$not`, filter predicates -- and only when data was
  passed as a dict, so the same expression over an equivalent JSON string was correct. The
  tree-walker was unaffected. ([#98](https://github.com/txjmb/jsonata-core/issues/98))
- Ordered comparisons (`<`, `<=`, `>`, `>=`) against an undefined operand now return undefined
  instead of raising `T2010`, and an explicit `null` operand now raises `T2010` instead of
  returning null. `ordered_compare` predated the null/undefined split and matched only on
  `JValue::Null`, so a real `Undefined` reached its catch-all. Rewritten to jsonata-js's rule:
  only numbers, strings and undefined are comparable; an undefined operand yields undefined;
  otherwise a type mismatch is `T2009`.
- An unbound variable (`$x`) now evaluates to undefined rather than null, so `3 > $x` is
  undefined, `{"a": $x}` drops the key, and `$not($x)` is undefined -- all matching jsonata-js.
  The surrounding comment already described these as the intended results; only the value was
  wrong. ([#98](https://github.com/txjmb/jsonata-core/issues/98), root cause 5)
- Explicit nulls now survive a stage filter (`arr.p[-1]`, `arr.p[0]`, `arr.p[]`). The
  tuple/stage branch of `evaluate_path` mapped an absent field to `JValue::Null` and then
  skipped every null, dropping present nulls alongside genuinely missing fields -- the same
  pre-migration pattern already fixed in the no-stages fast path, in three more places
  (the object arm, the tuple arm and the lazy-dict arm).
  ([#98](https://github.com/txjmb/jsonata-core/issues/98))
- `arr.p[-1]` now takes the last element of each extracted group on the bytecode VM, matching
  the tree-walker. Numeric-literal predicates are index access and are deliberately left to
  the tree-walker, but the guard tested only for `AstNode::Number` -- `[-1]` parses as a
  *negation* of a literal, slipped through, and compiled to a plain truthy constant that kept
  every element. ([#98](https://github.com/txjmb/jsonata-core/issues/98))
- Arithmetic on an explicit `null` now raises instead of silently producing null, including
  when the null arrives at runtime rather than as a literal -- `$map([1, null], function($v)
  { $v * 2 })` raises `T2001` where it previously returned `[2, null]`. Only *undefined*
  propagates. Error codes now match jsonata-js: a bad left operand is `T2001` and a bad right
  operand is `T2002` (previously `T2002` for both), and each defined operand is type-checked
  before undefined propagation, so `false + $x` raises rather than returning undefined. The
  five tree-walker operators now delegate to the same shared implementation as the compiled
  path and VM instead of each carrying its own copy of the null handling.
  ([#98](https://github.com/txjmb/jsonata-core/issues/98))
- Ordered comparisons inside filters and sort comparators now reject uncomparable operands.
  `compiled_ordered_cmp` was the un-migrated twin of `Evaluator::ordered_compare`: it still
  conflated `JValue::Null` with `JValue::Undefined`, so `arr[p > 1]` over
  `[{"p": 1}, {"p": null}]` silently returned undefined where jsonata-js raises `T2010`.
  Rewritten to the same rule -- only numbers, strings and undefined are comparable; an
  undefined operand yields undefined; a type mismatch is `T2009`.
- `$sort` comparators of the form `function($l, $r) { $l.f > $r.f }` no longer sort inputs
  that jsonata-js rejects. The specialized Schwartzian-transform fast path collapsed every
  non-numeric, non-string key into "missing" and treated mixed types as "keep original
  order"; it now declines those inputs so the general comparator raises `T2010`/`T2009`.
  Absent keys are still undefined and still sort last on the fast path.
  ([#102](https://github.com/txjmb/jsonata-core/issues/102), cluster A)
- `$map` and `$filter` now return sequences rather than arrays: a single result unwraps to
  that result and an empty result is undefined, so `$map(arr, function($v){$v.p})` over
  `[{"p": "free"}]` is `"free"` rather than `["free"]`, and over `[]` is undefined rather
  than `[]`. `$map` also accepts a non-array argument as the singleton sequence containing
  it, which `$filter` already did.
- Field access on a lambda parameter (`$v.p`, `$l.rating`) now yields undefined for a missing
  field instead of null. The `$var.field` fast path used by sort and higher-order-function
  bodies predates the null/undefined split, which is why `$map` produced `[1, null]` where
  jsonata-js drops the undefined, and why `$filter` raised `T2010` comparing what was really
  a missing field. ([#102](https://github.com/txjmb/jsonata-core/issues/102), cluster B)
- `!=` against an undefined operand is now `false`, matching `=`. jsonata-js returns false
  for both when either side is undefined -- `!=` is not the negation of `=` there -- so
  `arr[p != null]` no longer keeps elements whose `p` is missing.
- Object construction as a path step now follows sequence semantics: `arr.{"k": p}` over a
  single element is the object rather than a one-element array, and over a non-array value it
  builds from that value instead of from the root document (previously `{}`).
  ([#102](https://github.com/txjmb/jsonata-core/issues/102), cluster C)
- `&` now stringifies an explicit `null` as `"null"`, matching `$string(null)`, and treats
  only an *undefined* operand as the empty string. `null & "x"` was `"x"` and is now
  `"nullx"`; `missing.x & "x"` is still `"x"`.
- `in` is membership again, not array filtering. An array on the left made `evaluate_binary_op`
  treat the expression as `array[predicate]`, so `arr in 1` evaluated as `arr[1]` and returned
  an element. It now follows jsonata-js: an undefined operand on either side gives `false`, a
  non-array right side is wrapped, and membership is decided with `===` -- primitives by value,
  composites by identity. `obj in [obj]` is true, `obj in [{"k": 1}]` is false, and an object
  on the right is no longer treated as key-containment (`"k" in obj` is `false`).
- Division and modulo by zero no longer raise. jsonata-js checks operands, never results:
  `1/0` is `Infinity` and `0/0` is `NaN`, and the `D1001` appears when such a value is used as
  an operand (`1/(10e300 * 10e100)`) or serialised inside a composite
  (`$string({"inf": 1/0})`). The multiply overflow check moved from the result to the operands
  to match. JSON cannot spell Infinity, so the JSON-returning APIs give `null` for it, exactly
  as JavaScript's `JSON.stringify` does.
- Unary negation of an explicit `null` now raises `D1002` instead of returning null; only
  *undefined* propagates.

### Security

## [2.2.5] - 2026-07-14

### Added
- C API (`capi` cargo feature): use the engine from C, C++, or any language with C interop.
  Eight functions, JSON text in/out (`jsonata_compile`, `jsonata_evaluate`, `jsonata_bind_var`,
  `jsonata_free_expr`, `jsonata_free_string`, `jsonata_last_error_message`,
  `jsonata_last_error_code`, `jsonata_version`), thread-local error slot, and engine panics
  caught at the boundary instead of aborting the host process. Ships with a hand-written
  header (`bindings/c/jsonata.h`), build/link/CMake documentation (`bindings/c/README.md`),
  and a CI-gated smoke test compiled as both C and C++. Build with
  `cargo build --release --features capi`.

### Fixed
- Performance regression in v2.2.4 on small/fast expressions (issue #74): the
  `JSONATAPY_FORCE_TREE_WALKER` test toggle read the environment variable on every
  evaluation (both `evaluate()` and `evaluate_json()`), costing ~100-200ns per call —
  10-30% of a sub-microsecond expression. The toggle is now a process-wide atomic seeded
  from the environment once at import (whole-process forcing works unchanged) and flippable
  via a private test hook. Small-expression benchmarks recover 5-16%; the remaining few
  percent vs v2.2.3 on tiny payloads is the documented cost of lazy conversion (which makes
  realistic workloads up to 48% faster, see 2.2.4 notes).

### Changed
- Benchmark tooling: PR benchmark comments and release regression issues now state their
  comparison baseline explicitly (which commit/release, recorded when, on which runner),
  and the vs-jsonata-js comparison is labeled as such.

## [2.2.4] - 2026-07-13

### Added
- `JSONATAPY_FORCE_TREE_WALKER=1` environment variable (testing/debugging): forces every
  evaluation through the tree-walking evaluator, bypassing the default lazy/VM-preferred path.

### Changed
- `evaluate(dict)` now converts Python data lazily by default. Previously every call eagerly
  converted the entire input `dict` (and nested structures) to the internal value tree before
  evaluation began; now only the fields an expression actually touches are converted, and
  untouched input subtrees pass straight through to the output unchanged. Measured on the dev
  machine (min-of-5, vs. the prior eager `evaluate(dict)`):
  - `products.price` (100 objects): 34.9µs → 11.3µs (3.1x)
  - Filter by category (100 products, 9 fields each): 129.3µs → 23.4µs (5.5x)
  - `$sum(products[inStock].price)`: 116.4µs → 17.1µs (6.8x)
  - Complex dense transformation: 160.9µs → 79µs (2.0x)

  Every measured row now beats jsonata-js on identical data and machine (14.6/93.7/67.6/415.1µs
  respectively). See `benchmarks/python/lazy_check.py` for the reproducible gate.
- **Behavior change:** results containing an unmodified input subtree now reference the
  caller's *original* Python `dict`/`list` objects (result aliasing, matching jsonata-js),
  rather than a fresh copy. Mutating such a result mutates the corresponding input — copy
  explicitly (e.g. `copy.deepcopy`) first if you plan to mutate. Passed-through values also keep
  their exact Python type (an `int` field the expression never reads stays an `int`); fields the
  expression does touch still round-trip through the engine's number representation (whole
  values come back as Python `int`), as before.
- **Behavior change:** an unconvertible input value (e.g. a `set`) now raises `TypeError` only
  when the expression actually touches it, instead of eagerly for the whole input at the start
  of `evaluate()`. Any Python exception raised while lazily reading a field (e.g. `OverflowError`
  on an integer too large to represent) is likewise normalized to `TypeError` at this boundary,
  rather than propagating as its original exception type.

### Deprecated

### Removed

### Fixed

### Security

## [2.2.3] - 2026-07-12

### Added
- `evaluate_json_or_none()`'s `json_str` parameter now accepts `None` (in addition to a JSON
  string), binding the top-level context (`$`) to a true JSONata `Undefined` rather than an
  explicit `null`. (#68)
- `docs/cli.md`: a full command-line reference for both `jsonata` (Rust) and `jsonatapy`
  (Python), covering flags, input resolution, output/exit-code semantics, and the MCP
  subcommand — previously undocumented outside internal spec/plan files. (#68)

### Changed
- Release CLI binary archives are now named `jsonata-v<version>-<target>.tar.gz`/`.zip`
  (previously `jsonata-<target>.tar.gz`/`.zip` with no version embedded).

### Deprecated

### Removed

### Fixed
- The Python CLI's `-n`/`--null-input` now binds `$` to a true `Undefined`, matching the Rust
  CLI exactly (`jsonatapy -n '$'` now prints nothing, as `jsonata -n '$'` already did). It
  previously passed an explicit JSON `null` context instead, observable only for expressions
  referencing `$` directly. (#68)
- Release workflow: `publish-pypi` and `publish-crates` now require `build-cli-binaries` to
  succeed first. Previously the two registry publishes were independent of the CLI binary
  build, so a CLI build failure (untested in a real release prior to this) would have shipped
  a version to PyPI/crates.io with no CLI binaries attached and no way to reuse that version
  number.

### Security

## [2.2.2] - 2026-07-09

### Added
- Documented `JsonataData`, `evaluate_with_data`, and `evaluate_data_to_json` in `docs/api.md`
  (previously absent from the API reference entirely, despite being the "3-15x faster"
  pre-converted-data path highlighted in the README's Performance section). Added a cross-link
  from `docs/rust-crate.md` to the full auto-generated API reference on docs.rs. (#65)

### Changed
- Updated Rust dependencies to the latest versions compatible with existing (unpinned) semver
  requirements: `simd-json` 0.17.0 → 0.17.2 plus 6 transitive patch bumps. No security advisories
  found before or after (`cargo deny check`). (#65)

### Deprecated

### Removed

### Fixed
- SIMD-accelerated JSON parsing (`simd-json` feature, on by default) was consistently *slower*
  than the plain `serde_json` fallback for most payload sizes (up to 29% slower at 180KB), the
  opposite of its intent — caused by allocating fresh internal scratch buffers on every single
  parse call. Fixed by reusing a thread-local scratch buffer across calls; SIMD parsing now beats
  `serde_json` consistently (up to +22% faster) instead of losing at 3 of 4 tested sizes.
  Also corrected the README's "(optional feature)" wording for SIMD, which implied opt-in when
  it's actually enabled by default, including in published wheels. (#65)

### Security

## [2.2.1] - 2026-07-08

> Same code as [2.1.7](#217---2026-07-08) below, renumbered. This project's release versions
> track the jsonata-js major/minor version they target (patch numbers are independent — see
> README). `2.1.7` incorrectly continued the old `2.1.x` patch series even though this release's
> guardrails feature and signature-engine fixes target jsonata-js `2.2.0`/`2.2.1`; `2.1.7` is
> superseded immediately by this release and should not be used.

### Added
- Guardrails: `timeout` (ms, error code `D1012`), `max_stack_depth` (error code `D1011`), and
  `max_sequence_length` (error code `D2015`) keyword arguments on `compile()` and every
  `evaluate*()` call, enforced consistently across all three execution engines (tree-walker,
  compiled-expression fast path, bytecode VM). All default to `None` (unlimited) — no behavior
  change unless configured. See [Guardrails](docs/api.md#guardrails). (jsonata-js 2.2.1 Phase 2, #56)
- Documented the guardrails API in `docs/api.md`, `docs/usage.md`, and `docs/error-handling.md`
  (previously shipped with accurate Python docstrings but no user-facing docs), and corrected
  `docs/migration-from-js.md`'s stale claim that Python had no built-in timeout support.

### Fixed
- A deeply-nested expression (arithmetic chains, parenthesized/grouped expressions) no longer
  crashes the whole process (previously a native stack overflow) — now raises a graceful `U1002`
  error instead, via a depth guard in the parser and a second, defense-in-depth guard in the
  post-parse AST pass.
- `Instr::MakeArray`/`MakeObject`/`BlockEnd`'s bytecode operands (and `CallBuiltin`'s argument
  count, and internal constant-pool bookkeeping) no longer silently produce wrong, truncated
  results for oversized literals/blocks/calls (e.g. array literals with more than 65,535
  elements) — such cases now fall back to the always-correct tree-walker instead.
- `ast_transform.rs`'s depth-guard error messages no longer imply `%`/`@`/`#` ancestor-operator
  usage (e.g. "...while resolving ancestor/path metadata") when the guard fires for any
  sufficiently-nested expression, including plain arithmetic.
- Release workflow now fails loudly on a fresh dispatch when the target version tag already
  exists at a different commit, instead of silently reusing the wrong commit (#53).

## [2.1.7] - 2026-07-08

**Superseded by [2.2.1](#221---2026-07-08) above, published the same day.** This version was
numbered following a simple patch-increment from `2.1.6` rather than this project's actual
versioning policy (track jsonata-js's major/minor). It is fully functional and was not yanked —
package registries don't allow deleting a published version — but `2.2.1` is the version that
should be used going forward.

### Added
- Guardrails: `timeout` (ms, error code `D1012`), `max_stack_depth` (error code `D1011`), and
  `max_sequence_length` (error code `D2015`) keyword arguments on `compile()` and every
  `evaluate*()` call, enforced consistently across all three execution engines (tree-walker,
  compiled-expression fast path, bytecode VM). All default to `None` (unlimited) — no behavior
  change unless configured. See [Guardrails](docs/api.md#guardrails). (jsonata-js 2.2.1 Phase 2, #56)
- Documented the guardrails API in `docs/api.md`, `docs/usage.md`, and `docs/error-handling.md`
  (previously shipped with accurate Python docstrings but no user-facing docs), and corrected
  `docs/migration-from-js.md`'s stale claim that Python had no built-in timeout support.

### Fixed
- A deeply-nested expression (arithmetic chains, parenthesized/grouped expressions) no longer
  crashes the whole process (previously a native stack overflow) — now raises a graceful `U1002`
  error instead, via a depth guard in the parser and a second, defense-in-depth guard in the
  post-parse AST pass.
- `Instr::MakeArray`/`MakeObject`/`BlockEnd`'s bytecode operands (and `CallBuiltin`'s argument
  count, and internal constant-pool bookkeeping) no longer silently produce wrong, truncated
  results for oversized literals/blocks/calls (e.g. array literals with more than 65,535
  elements) — such cases now fall back to the always-correct tree-walker instead.
- `ast_transform.rs`'s depth-guard error messages no longer imply `%`/`@`/`#` ancestor-operator
  usage (e.g. "...while resolving ancestor/path metadata") when the guard fires for any
  sufficiently-nested expression, including plain arithmetic.
- Release workflow now fails loudly on a fresh dispatch when the target version tag already
  exists at a different commit, instead of silently reusing the wrong commit (#53).

## [2.1.6] - 2026-07-07

### Added
- `%` (parent-reference) and `@`/`#` (focus/index binding) operators.
- jsonata-js 2.2.1 Phase 1: signature engine rewrite adding `+`/`-` arity support (#36).
- Versioned documentation via `mike`, fixing a gh-pages deploy race (#39).

### Fixed
- Reference test-suite coverage gaps: loader fix, datetime picture-strings,
  `formatInteger`/`parseInteger` (Phases 0-2), and array-constructor/`distinct` stragglers
  (Phase 5, #44).
- `release.yml` never actually built macOS wheels, due to a broken `actions/setup-python`
  invocation (#41).
- Several benchmark accuracy/fairness corrections (await `jsonata-js` calls properly, substantiate
  pre-converted-data speedup claims, use clean CI-sourced numbers, use jsonata-python's `Context`
  for fair repeated-eval timing) (#45, #46, #49, #50).

### Changed
- macOS temporarily dropped from the main release matrix pending a self-hosted runner fix (#45,
  #47) — later restored via a self-hosted Mac Mini runner.

## [2.1.5] - 2026-07-04

### Fixed
- Native stack overflow on deep recursion — replaced with a graceful, coded error (fixes #34).
- Lambda IDs are now generated from a monotonic counter instead of an AST pointer address, fixing
  a ~0.5%-frequency wrong-closure bug from id aliasing across recursive/repeated evaluation
  (fixes #35).
- Tree-walker missing-path/field access now correctly produces `Undefined` instead of `Null` in
  the ~20 sites that predated the `Null`/`Undefined` distinction (fixes #32).
- CI repairs following the default-branch rename to `main`; patched `RUSTSEC-2026-0097`.

### Changed
- Bumped `pyo3` to 0.29 and `rand` to 0.10.

## [2.1.4] - 2026-03-22

### Added
- `cargo publish` step in the release workflow.

### Fixed
- Release workflow is now idempotent for version-bump and tag-creation steps.
- Corrected an incorrect expected value in the `substring` test suite.

## [2.1.3] - 2026-03-22

> Versions 2.1.1 and 2.1.2 were bumped internally but never published as standalone tagged
> releases — their changes are folded into this entry, the next version actually released.

### Added
- Bytecode VM (`compiler.rs` + `vm.rs`, "Phase 4") restored and wired into the Python execution
  path, with Criterion benchmarks comparing it against the tree-walker.
- `pyo3` made an optional dependency; Rust crate renamed to `jsonata-core` and published to
  crates.io independently of the `jsonatapy` PyPI package.

### Fixed
- PyO3 0.28 compatibility (`PyObject` → `Py<PyAny>`).
- Clippy deprecations and `cargo-deny` license-check failures.
- Upgraded Pillow (dev/docs dependency) to 12.1.1 for a CVE fix.

### Changed
- Multiple benchmark documentation and accuracy corrections.

## [2.1.0] - 2026-02-08

### Added
- Initial public release: Rust-based JSONata implementation targeting jsonata-js v2.1.0 semantics.
- Full jsonata-js v2.1.0 reference test-suite compatibility.
- Python bindings (PyO3), published as `jsonatapy` on PyPI.
- Rust core, published as `jsonata-core` on crates.io.

---

## Reference Implementation Tracking

This project tracks the [jsonata-js](https://github.com/jsonata-js/jsonata) reference implementation.

**Current status:** Full test-suite compatibility with jsonata-js v2.1.0 (+3 commits). jsonata-js
v2.2.1 compatibility work is in progress — Phase 1 (signature engine, `+`/`-` arity support) and
Phase 2 (resource guardrails) are done; see
`docs/superpowers/specs/2026-07-04-jsonata-2.2.1-design.md` for the authoritative, up-to-date
status of this effort.

### Version History
- Target tracking v2.1.0 - Project initialization (2025-01-17)
