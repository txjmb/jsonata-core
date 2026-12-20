#!/usr/bin/env bash
# Render from the measured revision, preserving changes since then on main.
set -euo pipefail
results=$1
label=$2
destination="$RUNNER_TEMP/performance-docs"

git config user.name "github-actions[bot]"
git config user.email "github-actions[bot]@users.noreply.github.com"
git fetch origin main
git worktree add --detach "$destination" FETCH_HEAD
python3 benchmarks/python/generate_performance_doc.py "$results" "$destination/docs/performance.md"
python3 benchmarks/python/generate_readme_chart.py "$results" "$destination"

cd "$destination"
git add docs/performance.md README.md docs/assets
if ! git diff --cached --quiet; then
  git commit -m "docs(benchmarks): update performance.md and README chart $label"
  git push origin HEAD:main
fi
