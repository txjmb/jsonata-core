#!/usr/bin/env python3
"""Regenerate the performance page from the latest local benchmark run."""

import subprocess
import sys
from pathlib import Path

if __name__ == "__main__":
    root = Path(__file__).resolve().parent
    results = (root / "results").glob("benchmark_results_*.json")
    latest = max(results, key=lambda path: path.stat().st_mtime, default=None)
    if latest is None:
        sys.exit("No benchmark_results_*.json in benchmarks/results/")
    subprocess.run(
        [sys.executable, root / "python/generate_performance_doc.py", latest], check=True
    )
