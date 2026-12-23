# AGENTS.md

Onboarding notes for AI coding agents (and humans) working on jsonata-core.
Claude Code loads this file through `CLAUDE.md`; other agents read it directly.
Keep it short and true: if you change a workflow, command or convention
described here, update this file in the same PR.

## What this project is

A Rust implementation of [JSONata](https://docs.jsonata.org/), the JSON query
and transformation language, aiming for exact behavioral parity with the
JavaScript reference, [jsonata-js](https://github.com/jsonata-js/jsonata).
One codebase ships several artifacts:

| Artifact | Where it lives | Published to |
|---|---|---|
| `jsonata-core` Rust crate | `src/` | crates.io |
| `jsonatapy` Python package (PyO3 bindings, `python` feature) | `src/lib.rs`, `python/jsonatapy/` | PyPI (wheels + sdist) |
| `jsonata` CLI binary (`cli` feature) | `src/bin/jsonata/` | GitHub Releases, `cargo install jsonata-core --features cli` |
| `jsonatapy` Python CLI | `python/jsonatapy/_cli/` | part of the PyPI package |
| C library (`capi` feature) | `src/capi.rs`, `bindings/c/jsonata.h` | built from source |
| WebAssembly playground | `bindings/wasm/` (unpublished crate), `playground/` | GitHub Pages `/playground/` |

Docs site: https://txjmb.github.io/jsonata-core/ (MkDocs Material, versioned with `mike`).

## Code layout

- `src/parser.rs`, `src/ast.rs`, `src/ast_transform.rs`: tokenizer, parser
  (mirrors jsonata-js `parser.js`), AST and AST post-processing.
- `src/evaluator.rs`: the tree-walking evaluator (mirrors `jsonata.js`). This
  is the reference path and the fallback for everything the VM can't compile.
- `src/compiler.rs`, `src/vm.rs`: bytecode compiler and VM, the fast path.
  The `Expression` API and Rust CLI use the VM where possible and fall back
  to the tree-walker. `Evaluator` always tree-walks.
- `src/functions.rs`, `src/builtins.rs`, `src/datetime.rs`, `src/signature.rs`:
  built-in functions, date/time pictures, signature validation (mirroring
  `functions.js`, `datetime.js`, `signature.js`).
- `src/js_regex.rs`: reads a regex literal by JavaScript's `RegExp` grammar
  (no `u` flag, Annex B) and writes it for the `regex` crate (linear time)
  or, for look-around and backreferences, `fancy-regex` (backtracking).
  Patterns match UTF-16 code units, as in JavaScript.
- `src/surrogate.rs`: unpaired surrogates, held as stand-in characters
  (U+10F800 to U+10FFFF), and the code-unit form regexes search.
- `src/value.rs`: `JValue`, the value type (`Rc`-backed, O(1) clone). Use it,
  not `serde_json::Value`, except at I/O boundaries.
- `src/lib.rs`, `src/pyhost.rs`, `src/pystack.rs`, `src/lazy.rs`: Python
  bindings, Python host functions, lazy views over Python dicts.
- `src/expression.rs`, `src/allocator.rs`: shared expression wrapper, optional
  mimalloc global allocator.
- `vendor/libmimalloc-sys/`: patched mimalloc crate (see the comment in
  `Cargo.toml` and `VENDORED.md` for why and when it can go).
- `tests/*.rs`: Rust integration tests. `tests/python/`: pytest suite.
  `tests/fixtures/`: differential corpora generated from jsonata-js by
  `scripts/gen_*_corpus.js`. `tests/jsonata-js/`: the upstream repo as a git
  submodule.
- `study/cli_spec.md` + `study/cli_fixtures.json`: the executable spec both
  CLIs (Rust and Python) must satisfy.
- `benches/` (Criterion) and `benchmarks/` (cross-implementation comparisons
  against jsonata-js and others, plus the scripts that regenerate
  `docs/performance.md`).
- `docs/`, `mkdocs.yml`, `overrides/`: the docs site. `site-root/`: files
  served at the Pages root.

### Invariants that bite

- **Two execution paths, one semantics.** A change to evaluation semantics
  must hold in both the tree-walker and the VM. Make it correct in the
  tree-walker first, then in the compiler/VM, or have the compiler fall back.
  Setting `JSONATAPY_FORCE_TREE_WALKER=1` forces the tree-walker; CI runs the
  reference suite both ways.
- **`null` and undefined are different** (a JSONata quirk). A missing field
  yields `JValue::Undefined`, never `Null`.
- **Mirror jsonata-js.** Keep module and function structure parallel to the
  JS source so upstream changes port easily, and comment any deliberate
  divergence. When behavior is in doubt, run the expression on jsonata-js
  (https://try.jsonata.org/ or the submodule) rather than guessing.
- A new object-shaped built-in needs a `JValue::LazyPyDict` arm or a
  materialize step, or it misbehaves on Python input.

## Build and test

Initialize the submodule first; several Rust tests `include_str!` its files:

```bash
git submodule update --init --recursive
```

Rust (needs a Python 3.11+ interpreter for `--all-features`, which links libpython):

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings   # zero warnings
cargo test --all-features
cargo test --doc
```

Python (uses `uv`; `scripts/setup-uv.sh` bootstraps from scratch):

```bash
uv venv && uv pip install maturin pytest pytest-xdist
uv run maturin develop --release        # rebuild after every Rust change
uv run pytest tests/python/ --ignore=tests/python/test_reference_suite.py -n auto
uv run pytest tests/python/test_reference_suite.py
ruff format --check python/ tests/ benchmarks/
ruff check python/ tests/ benchmarks/
uv run mypy python/
```

CLI: `cargo build --release --features cli` (tests in `tests/cli_test.rs`,
`tests/cli_fixtures_test.rs`, `tests/python/test_cli*.py`).

C library: `cargo test --lib --features capi capi::`, then
`cargo build --release --features capi` and compile
`bindings/c/examples/smoke.c` against `target/release` (see `capi.yml`).

Playground: `python3 playground/dev.py` builds the WASM module and serves it
on localhost; `node playground/check-examples.js` checks the examples against
jsonata-js. Details in `playground/README.md`.

Benchmarks: `cargo bench` (Criterion) and `benchmarks/python/`. Local numbers
are for direction only; trusted numbers come from CI (below).

## Conformance suite

`tests/python/test_reference_suite.py` runs every case in the jsonata-js
test suite (`tests/jsonata-js/test/test-suite/`) against the built extension.
The shared fixture runs each case in both modes in one pytest invocation.
The sync report counts a case as passing only when both modes pass.
This is the compatibility gate: every case must pass. A case that genuinely
can't is listed in `KNOWN_DIVERGENCES` (strict xfail) or `KNOWN_HANGS` in that
file, with a reason. Run the whole suite after any evaluator, parser or
function change; regressions hide in rare cases.

The suite's case count, pass count and jsonata-js version are quoted in
README and docs, and `scripts/check_reference_stats.py` (the "Reference
Suite Stats Consistency" lint job) fails if any quoted number is stale.
Don't hardcode those numbers in new places; if you must, register the claim
in that script.

`sync-jsonata.yml` checks daily for a new jsonata-js release, moves the
submodule on a `sync/*` branch, runs the tests and opens a PR.

## CI workflows

| Workflow | Runs on | What it does |
|---|---|---|
| `test.yml` (Test Suite) | push to main/develop/`sync/**`, PRs | minimum Rust version check (default, no default and all features, plus the CLI), Rust tests (Linux, Windows), Python 3.11 to 3.15 matrix, reference suite with VM and forced tree-walker, macOS allocator check. Gate job: **All Tests Passed** |
| `lint.yml` (Code Quality) | push to main, PRs | rustfmt, clippy, ruff, mypy, commit messages, codespell, file sizes, reference-stats check, TODO scan. **Lint Summary** checks fmt, clippy, ruff and reference stats. **Code Coverage** runs separately with the CLI enabled and requires XML and HTML reports |
| `security.yml` | push, PRs, daily | cargo-audit, cargo-deny, pip-audit, dependency review, gitleaks. CodeQL runs separately via GitHub default setup |
| `capi.yml` | changes to `src/capi.rs`, `bindings/c/` | C ABI tests and C/C++ smoke build |
| `playground.yml` | changes to `src/`, `bindings/wasm/`, `playground/` | builds WASM for every version in `playground/versions.json`, checks examples, deploys on main |
| `docs.yml` | push to main, manual | deploys the `dev` docs version; manual dispatch can refresh a released line or alias |
| `benchmark.yml` | push to main, weekly | benchmark tracking on `ubuntu-latest`, results to the `benchmark-data` branch |
| `benchmark-compare.yml` | PRs from this repo touching code, `benchmark-mac` label | base vs head comparison on the self-hosted macOS runner, posted as one PR comment |
| `benchmark-manual.yml` | manual | release benchmark suite on the self-hosted runner without releasing |
| `release.yml` | manual | the release pipeline (below) |
| `release-macos-backfill.yml` | manual | adds wheels to an existing release (new CPython, or a platform that failed). Don't rename it: PyPI trusted publishing is registered to this filename |

Known quirks:

- **Hosted macOS runners are sometimes unavailable.** The macOS allocator job
  (`test.yml`) can be cancelled because no GitHub-hosted macOS runner picked
  it up. The gate treats a job that never got a runner as a warning, not a
  failure; a job that ran and failed or timed out still fails. Re-run it to
  get macOS coverage.
- **A self-hosted macOS ARM64 runner** (labels `self-hosted, macOS, ARM64`)
  measures PR, manual and release benchmarks. Release builds, backfills and
  wheel tests use GitHub-hosted runners, including macOS ARM64, unless the
  dispatch sets `macos_runner: self-hosted`, which moves the macOS build and
  test jobs to this Mac (for when hosted macOS ARM64 runners are scarce).
  Those jobs get a read-only token, no secrets, and pinned rustup and uv
  with fresh homes (`.github/actions/fresh-mac-toolchains`). A hosted job records release and
  opt-in manual results from JSON artifacts.
  Hosted runners vary too much for benchmarks. It's a single persistent
  machine owned by the repository owner, so those jobs queue when it's busy
  or offline. Fork PRs never run on it. `actions/setup-python` and sudo don't
  work there; the workflows use `uv` instead, and its caches persist between
  jobs. One-time host setup is in `scripts/setup-macos-benchmark-runner.sh`.
- `benchmark.yml` (ubuntu) and the release benchmarks (self-hosted macOS)
  keep separate baselines on the `benchmark-data` branch. Don't compare them.

## Commit messages

`lint.yml` checks every non-merge commit in a PR against Conventional Commits:

```
^(feat|fix|docs|style|refactor|perf|test|chore|ci|build|revert)(\(.+\))?: .+
```

So `fix(parser): handle trailing comma` passes; `feat!: ...`, `Fix bug`, and
`Update file` fail. Rewrite non-conforming commits before asking for review.

## Changelog, versioning and releases

- Every user-facing change adds a bullet under `## [Unreleased]` in
  `CHANGELOG.md` (Keep a Changelog) in the same PR. The release refuses to
  run if `[Unreleased]` is empty, and that section becomes the GitHub
  release notes, so write it for users.
- Versions follow jsonata-js's major.minor (a release targeting jsonata-js
  2.3.x is 2.3.x); patch numbers are this project's own. Releases without a
  conformance change can carry a name (the `release_name` input).
- Don't bump versions by hand. Dispatch `release.yml` on a branch after Test Suite,
  Code Quality and Security Scanning pass on the exact commit. A dry run builds
  and tests the local version commit without pushing refs or publishing packages.
  A real run pushes the verified commit and tag together, then publishes.
- After partial publication, prefer **Re-run failed jobs** on the original run.
  For a fresh dispatch on the bot's version commit, run the three CI workflows
  manually first if that commit has no push checks.
- Run `uv run --no-project --with pyyaml==6.0.3 python .github/scripts/test_release.py -v`
  to test release guards with local repositories. Full release instructions
  are in `docs/development/releasing.md`. Only dispatch a release when asked.

## Docs and playground deployment

Both publish to the `gh-pages` branch:

- Docs: `mike` versions. A push to main updates `dev`; a release deploys
  `X.Y` with the `stable` alias (the site default). To refresh a released
  line from main without releasing, dispatch `docs.yml` with
  `version: X.Y` and `alias: stable`.
- Playground: `playground.yml` copies the built site to `gh-pages/playground/`
  on push to main. Add a release to the version picker in
  `playground/versions.json`.
- Both regenerate the root `sitemap.xml` (`scripts/write_pages_sitemap.py`).
- The Ubuntu Python 3.12 test job checks README dependency versions, runs
  the Python quick starts (usage through the Guardrails heading), compares
  the README CLI query to pinned jsonata-js, runs Rust examples with a main
  function from the README and the Rust guide, and
  builds the site without deploying it. With the extension installed, run
  `uv run --no-sync python scripts/check_doc_examples.py` from a checkout
  with Node.js, Cargo and the reference submodule. Run the report tests with
  `python -m unittest discover -s benchmarks/python`.
- Preview docs locally with `uv sync --only-group docs` and
  `uv run --no-sync mkdocs serve`. CI installs the same locked `docs` group.

## Pull requests

- Branch from `main`, open a PR against `main`; maintainers merge. Fill in
  `.github/PULL_REQUEST_TEMPLATE.md`.
- Before asking for review, CI must be green: **All Tests Passed** and
  **Lint Summary** are the checks that matter, plus the commit-message check.
- Add tests with every behavior change: a Rust test for engine internals, a
  pytest case for Python-facing behavior, and a regression test for any bug.
  Verify expected values against jsonata-js, not against this engine's output.
- Run a code review before a PR is opened for review: `/code-review` on the
  branch before opening it, or `/code-review <PR number>` once it exists.
  Review again after every push that changes code, not just docs or
  formatting. Confirm each finding before acting on it (reproduce it, ideally
  against jsonata-js), fix confirmed findings with a regression test, and post
  the outcome on the PR: each finding and whether it was fixed (with the
  commit), deferred (and where), or not changed (and why).
- For performance-sensitive changes, the Mac benchmark comment on the PR is
  the number to trust; add the `benchmark-mac` label to re-run it.
- Never commit secrets, tokens, local paths or personal data.
