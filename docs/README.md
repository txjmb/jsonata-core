# Editing the documentation

Readers can start at the [documentation home](index.md) or open the
[published site](https://txjmb.github.io/jsonata-core/).

The site uses [MkDocs configuration](../mkdocs.yml) for navigation.
Edit `index.md` for the landing page. This README is for contributors
browsing the source directory on GitHub.

From the repository root, preview the site in a dedicated docs environment.

```bash
uv sync --only-group docs --frozen
uv run --no-sync mkdocs serve
```

- Add new pages to the navigation and use relative links between pages.
  For repository files outside this directory, use absolute GitHub links.
- Update [benchmark generators](../benchmarks/python/) for changes to
  `performance.md` and the README chart. See [benchmark instructions](benchmarks.md).
- Run `python scripts/check_reference_stats.py` after editing suite counts.
- See [contributing](development/contributing.md) for the development workflow.
