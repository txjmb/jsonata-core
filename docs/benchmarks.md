# Run the benchmarks

The [performance report](performance.md) compares implementations. To check
a change on one machine, use the [paired comparison](#compare-two-revisions).
The workloads and timing methods differ, so keep those results separate.

## Cross-language suite

From the repository root, use a release build of the Python extension,
Node.js with npm, and the optional Rust comparison binaries. The Python
`jsonata` dependency supplies the third-party Python comparison.

```bash
uv sync --group bench --group dev
uv run --no-sync maturin develop --release
npm install --prefix benchmarks/javascript
cargo build --release --manifest-path benchmarks/rust/Cargo.toml
uv run --no-sync python benchmarks/python/benchmark.py
```

The runner writes `benchmarks/results/benchmark_results_*.json`. The release
workflow archives [macOS results](https://github.com/txjmb/jsonata-core/tree/benchmark-data/results/macos-arm64)
separately from the hosted Ubuntu measurements. Compare runs from the same
platform, with the same implementations, queries and input sizes.

### Regenerate the report and chart

Run both generators with the same results file. The chart updates the two
theme SVGs and the marked section of the README. Check the diff before
publishing. Release automation uses the dedicated Mac runner.

```bash
results=$(ls -t benchmarks/results/benchmark_results_*.json | head -1)
python benchmarks/python/generate_performance_doc.py "$results"
python benchmarks/python/generate_readme_chart.py "$results"
```

The generators use the runtime versions saved with the run. Older archives
can lack version metadata. The tables show the iteration count because
different queries use different loop lengths. Both the chart and the tables
divide each total by its own count before displaying elapsed time.

## Compare two revisions

For a performance PR, use the Mac benchmark comment. The runner alternates
the base and candidate builds and reports the median of the paired percentage
changes. The two best times may come from different rounds, so dividing them
will generally give a different percentage.

For Rust-only measurements, run `cargo bench` from the repository root.
Criterion measures the benchmarks in `benches/`. These are separate from
the Rust column in the cross-language harness.
