#!/usr/bin/env python3
"""Render docs/performance.md from the same results file as the README chart."""

import json
import sys
from pathlib import Path

from performance_metrics import category_ratio, js_ratio, microseconds

OUTPUT = Path(__file__).resolve().parents[2] / "docs" / "performance.md"
COLUMNS = {
    "jsonatapy_ms": "jsonatapy",
    "jsonatapy_json_ms": "JSON I/O",
    "jsonata_core_ms": "Rust core",
    "js_ms": "jsonata-js",
    "jsonata_python_ms": "jsonata-python",
    "jsonata_rs_ms": "jsonata-rs",
}
PATH_COMPARISON = "Path Comparison"

INTRO = """# Performance benchmarks

Measured on {date} with {platform}.

| jsonatapy | Python | Node.js | jsonata-js |
| --- | --- | --- | --- |
| {package} | {python} | {node} | {js} |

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
| --- | ---: |"""

METHOD = """## Methodology

The cross-language tables report the best of {trials} timed trials after warmup.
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
"""


def ratio_label(ratio):
    return f"{ratio:.1f}x" if ratio is not None else "-"


def detailed_table(category, rows):
    prepared = category == PATH_COMPARISON
    columns = {"jsonatapy_ms": "jsonatapy"} if prepared else COLUMNS
    headers = ["Operation", "Iterations", *columns.values()]
    if not prepared:
        headers.insert(1, "Data size")
        headers.append("JS / Python")
    lines = [f"### {category}", "", "| " + " | ".join(headers) + " |"]
    lines.append("| --- |" + " ---: |" * (len(headers) - 1))
    for row in rows:
        cells = [row["name"], str(row["iterations"])]
        if not prepared:
            cells.insert(1, row["data_size"])
        for field in columns:
            value = microseconds(row, field)
            cells.append(f"{value:.3f}" if value is not None else "-")
        if not prepared:
            cells.append(ratio_label(js_ratio(row)))
        lines.append("| " + " | ".join(cells) + " |")
    return "\n".join(lines)


def render(data):
    intro = INTRO.format(
        date=data.get("timestamp", "-")[:10],
        platform=data.get("platform", "-"),
        package=data.get("jsonatapy_version", "-"),
        python=data.get("python_version", "-"),
        node=data.get("node_version", "-"),
        js=data.get("jsonata_js_version", "-"),
    )
    groups = {}
    for row in data["results"]:
        groups.setdefault(row["category"], []).append(row)

    summary = [intro]
    tables = ["## Detailed results"]
    for category, rows in groups.items():
        if category != PATH_COMPARISON:
            summary.append(f"| {category} | {ratio_label(category_ratio(rows))} |")
        tables.append(detailed_table(category, rows))
    method = METHOD.format(trials=data.get("repeat_trials", "the recorded"))
    return "\n\n".join(["\n".join(summary), *tables, method])


def main():
    if len(sys.argv) not in (2, 3):
        print("Usage: generate_performance_doc.py <results.json> [output_path]", file=sys.stderr)
        return 2
    output = Path(sys.argv[2]) if len(sys.argv) == 3 else OUTPUT
    data = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    output.write_text(render(data), encoding="utf-8")
    print(f"Wrote {output}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
