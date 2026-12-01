# jsonata-core playground

A browser tester for JSONata expressions, running jsonata-core compiled from
Rust to WebAssembly. Published at
<https://txjmb.github.io/jsonata-core/playground/> by
`.github/workflows/playground.yml` on every push to `main` that touches the
engine or the playground.

What it does:

- Evaluates as you type, with compile and evaluation times.
- **Syntax highlighting** from the engine's own tokenizer, so colours match
  what the parser sees; a syntax error is underlined where it occurs.
- **Explain** breaks the expression into a tree of steps (paths, filters,
  functions, operators, constructors, ...) with a plain-English note for
  each and a link to the docs for built-in functions. Hovering a step
  highlights its text in the expression; clicking selects it.
- Shows JSONata errors with their codes (`S0203`, `T2001`, ...).
- Runs evaluation in a Web Worker: an expression that loops forever is
  stopped after 4 seconds instead of freezing the tab.
- **Version pickers.** Choose the jsonata-core build (the current `main`
  and a few releases) in the header, and the jsonata-js version to compare
  against in the Benchmark pane. Both are listed in `versions.json`.
- **Benchmark** times the current expression against the current input on
  jsonata-core and on jsonata-js in the same tab, and says whether both
  returned the same result. Both sides compile the expression once and parse
  the input once; only evaluation is timed.
- **Share** puts the expression, input and chosen versions, compressed, into
  the URL. Nothing is sent to a server.

## Run it locally

One command, from the repository root:

```bash
python3 playground/dev.py
```

That builds the current source to WebAssembly, downloads the jsonata-js
versions (with npm), and serves the page at <http://localhost:8000/>.
On first run it also adds the `wasm32-unknown-unknown` Rust target and
installs `wasm-bindgen-cli` at the version `bindings/wasm` pins, which takes
a few minutes once. You need Rust ([rustup](https://rustup.rs)) and Python
3.11+; npm is optional (without it, jsonata-js comes from jsDelivr), and so is
`wasm-opt` (`npm install --global binaryen`), which makes the module smaller.

Other commands:

```bash
python3 playground/dev.py --all              # also build every release in versions.json
python3 playground/dev.py build --versions main,2.3.0
python3 playground/dev.py serve --port 9000  # serve what is already built
node playground/check-examples.js            # examples must match jsonata-js
```

The page has to be served over HTTP; opening `index.html` from disk will not
load the worker.

## Versions

`versions.json` lists what the pickers offer. `main` is the working tree.
Each release entry names a git tag: `dev.py` exports that tag, applies the
same small browser patch `main` carries (clock from `Date.now()`, getrandom's
`wasm_js` backend), seeds the lockfile from the release's own `Cargo.lock`,
and builds it. Releases before 2.2.9, which have no `Expression` type, build
with the bindings' `legacy-api` feature (parse once, evaluate on a fresh
tree-walking `Evaluator`). To offer another version, add it to
`versions.json`; CI builds every entry and smoke-tests it.

## Layout

| File | Role |
| --- | --- |
| `index.html`, `style.css`, `app.js` | The page and its UI wiring |
| `worker.js` | Loads the chosen builds, evaluates, runs benchmarks |
| `analyzer.js` | Tokens and syntax tree for highlighting and Explain (always the `main` build) |
| `explain.js` | Turns the syntax tree into the Explain tree and maps it to source spans |
| `examples.js` | Built-in examples (original sample data) |
| `versions.json` | Versions the pickers offer |
| `dev.py` | Builds `pkg/` and serves the page (`build.sh` calls it) |
| `check-examples.js` | CI check: every example agrees with jsonata-js |
| `../bindings/wasm/` | The wasm-bindgen crate (`Expression`, `Document`) |

## How Explain works

`analyze()` in `bindings/wasm` returns what `jsonata_core::parser::trace`
reports: every token with its span, the raw syntax tree (the shape
jsonata-js's parser produces, before the evaluator's rewrites), and the span
of a syntax error. The tree carries no positions, so `explain.js` recovers
each node's span by walking it in source order, matching its names, literals,
variables and operators against the tokens, and widening over the brackets
it opened. Across the 1,918 parseable expressions in the jsonata-js test
suite that maps all but 2 of 11,647 steps to a span. Releases up to 2.3.0
have no `trace`, so highlighting and Explain always come from the `main`
build, whichever version evaluates.

## Known limits

- **Recursion depth.** Browsers run WebAssembly on the JavaScript engine's
  fixed native stack, which the native builds' on-demand stack growth cannot
  extend. Non-tail recursion in a JSONata function tops out at roughly 400
  levels in Chromium (jsonata-js manages several thousand); the playground
  reports this as an error and recovers. Tail calls are not affected.
- Each jsonata-core build is about 1.9 MB (about 720 KB gzipped, which is
  what GitHub Pages serves); only the selected one is downloaded.
- Timings vary by browser and machine; the native Rust library and the
  Python wheel are faster than the WebAssembly build.
