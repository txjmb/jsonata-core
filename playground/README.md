# jsonata-core playground

A browser tester for JSONata expressions, running jsonata-core compiled from
Rust to WebAssembly. Published at
<https://txjmb.github.io/jsonata-core/playground/> by
`.github/workflows/playground.yml` on every push to `main` that touches the
engine or the playground.

What it does:

- Evaluates as you type, with compile and evaluation times.
- Shows JSONata errors with their codes (`S0203`, `T2001`, ...).
- Runs evaluation in a Web Worker: an expression that loops forever is
  stopped after 4 seconds instead of freezing the tab.
- **Benchmark** times the current expression against the current input on
  jsonata-core and on the reference jsonata-js (2.3.0, bundled), in the same
  tab, and says whether both returned the same result. Both sides compile the
  expression once and parse the input once; only evaluation is timed.
- **Share** puts the expression and input, compressed, into the URL. Nothing
  is sent to a server.

## Build and run locally

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm install --global binaryen      # optional: wasm-opt shrinks the module

playground/build.sh                 # writes playground/pkg/
node playground/check-examples.js   # examples must match jsonata-js
python3 -m http.server -d playground 8000
```

Then open <http://localhost:8000/>. The page needs to be served over HTTP;
opening `index.html` from disk will not load the worker.

## Layout

| File | Role |
| --- | --- |
| `index.html`, `style.css`, `app.js` | The page and its UI wiring |
| `worker.js` | Loads the module, evaluates, runs benchmarks |
| `examples.js` | Built-in examples (original sample data) |
| `check-examples.js` | CI check: every example agrees with jsonata-js |
| `build.sh` | Builds `pkg/` from `bindings/wasm` |
| `../bindings/wasm/` | The wasm-bindgen crate (`Expression`, `Document`) |

## Known limits

- **Recursion depth.** Browsers run WebAssembly on the JavaScript engine's
  fixed native stack, which the native builds' on-demand stack growth cannot
  extend. Non-tail recursion in a JSONata function tops out at roughly 400
  levels in Chromium (jsonata-js manages several thousand); the playground
  reports this as an error and recovers. Tail calls are not affected.
- The module is about 1.9 MB (about 720 KB gzipped, which is what GitHub
  Pages serves).
- Timings vary by browser and machine; the native Rust library and the
  Python wheel are faster than the WebAssembly build.
