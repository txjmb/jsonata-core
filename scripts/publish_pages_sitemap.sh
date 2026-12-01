#!/usr/bin/env bash
# Regenerate sitemap.xml at the root of gh-pages and push it.
#
# Run after a mike deploy (docs.yml, release.yml) so the root sitemap lists
# the stable docs pages that deploy just published. playground.yml writes the
# same file in its own deploy. See write_pages_sitemap.py.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
pages="${RUNNER_TEMP:-/tmp}/gh-pages-sitemap"

for attempt in 1 2 3 4; do
  git fetch -q origin gh-pages
  rm -rf "$pages"
  git worktree prune
  git worktree add -q --detach "$pages" FETCH_HEAD
  python3 "$here/write_pages_sitemap.py" "$pages"
  git -C "$pages" add sitemap.xml
  if git -C "$pages" diff --cached --quiet; then
    echo "sitemap.xml unchanged"
    exit 0
  fi
  git -C "$pages" commit -q -m "Update sitemap.xml"
  if git -C "$pages" push -q origin HEAD:gh-pages; then
    exit 0
  fi
  # Another publisher pushed first: start again from its tip.
  sleep $((attempt * 5))
done
exit 1
