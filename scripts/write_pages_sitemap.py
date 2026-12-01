#!/usr/bin/env python3
"""Write sitemap.xml at the root of a gh-pages checkout.

The GitHub Pages site has two publishers that never touch each other's files:
mike (docs.yml / release.yml) writes the versioned docs, and playground.yml
writes playground/. mike's per-version sitemaps live under each version
directory (2.3/sitemap.xml) and list that version's own URLs, so nothing told
search engines about the playground or about the stable/ URLs that every
docs page names as canonical.

This writes one sitemap at https://txjmb.github.io/jsonata-core/sitemap.xml
listing the playground first, then every page of the stable docs under
stable/. Both publishers run it after updating gh-pages, so it is current
whichever one ran last.

Usage: python3 scripts/write_pages_sitemap.py <path to gh-pages checkout>
"""

from __future__ import annotations

import sys
from pathlib import Path
from xml.sax.saxutils import escape

SITE = "https://txjmb.github.io/jsonata-core/"
# Directories of a mike-built version that are not pages worth indexing.
SKIP = {"search", "assets", "stylesheets", "superpowers"}


def stable_pages(root: Path) -> list[str]:
    stable = root / "stable"
    if not stable.exists():
        return []
    # stable is a symlink (or, after some mike versions, a copy) of the
    # released line; resolve it so the walk works either way.
    base = stable.resolve()
    pages = []
    for index in sorted(base.rglob("index.html"), key=lambda p: (len(p.parts), p)):
        rel = index.parent.relative_to(base)
        if rel.parts and rel.parts[0] in SKIP:
            continue
        path = "" if rel == Path(".") else rel.as_posix() + "/"
        pages.append(f"{SITE}stable/{path}")
    return pages


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    root = Path(sys.argv[1])
    urls: list[tuple[str, str]] = []
    if (root / "playground" / "index.html").exists():
        urls.append((f"{SITE}playground/", "1.0"))
    for url in stable_pages(root):
        urls.append((url, "0.9" if url == f"{SITE}stable/" else "0.6"))

    lines = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
    ]
    for loc, priority in urls:
        lines.append(f"  <url><loc>{escape(loc)}</loc><priority>{priority}</priority></url>")
    lines.append("</urlset>")
    (root / "sitemap.xml").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"Wrote {root / 'sitemap.xml'} with {len(urls)} URLs")
    return 0


if __name__ == "__main__":
    sys.exit(main())
