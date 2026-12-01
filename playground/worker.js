/* Evaluation worker for the jsonata-core playground.
 *
 * Runs off the main thread so a runaway expression can be stopped by
 * terminating the worker, and so benchmarks never freeze the page.
 * Loads the jsonata-core WebAssembly module eagerly and the reference
 * jsonata-js library only when a comparison is first asked for.
 */
'use strict';

/* Which builds to load come from the worker's URL: worker.js?core=2.3.0&js=2.2.2.
 * The page restarts the worker to switch versions, since each wasm-bindgen
 * module and each jsonata-js build defines the same globals. */
const params = new URLSearchParams(self.location.search);
const safe = (v, fallback) => (/^[A-Za-z0-9._-]+$/.test(v || '') ? v : fallback);
const CORE_VERSION = safe(params.get('core'), 'main');
const JSONATA_JS_VERSION = safe(params.get('js'), '2.3.0');
const JSONATA_JS_URL = `https://cdn.jsdelivr.net/npm/jsonata@${JSONATA_JS_VERSION}/jsonata.min.js`;

importScripts(`pkg/core/${CORE_VERSION}/jsonata_wasm.js`);

const ready = wasm_bindgen({ module_or_path: `pkg/core/${CORE_VERSION}/jsonata_wasm_bg.wasm` });

let jsLoaded = null;
function loadJsonataJs() {
  if (!jsLoaded) {
    jsLoaded = new Promise((resolve, reject) => {
      // Prefer the copy dev.py bundles; fall back to jsDelivr when the page
      // was built without npm.
      try {
        importScripts(`pkg/jsonata-js/${JSONATA_JS_VERSION}/jsonata.min.js`);
        resolve(self.jsonata);
        return;
      } catch { /* not bundled */ }
      try {
        importScripts(JSONATA_JS_URL);
        resolve(self.jsonata);
      } catch (e) {
        reject(new Error(`Could not load jsonata-js ${JSONATA_JS_VERSION}: ${e.message}`));
      }
    });
  }
  return jsLoaded;
}

/* Small cache so typing in the expression box does not re-parse a large
 * input on every keystroke (and vice versa). */
let cachedInput = { text: null, doc: null, js: undefined };
let cachedExpr = { text: null, expr: null };

function describeError(err) {
  const message = (err && err.message) || String(err);
  if (err instanceof RangeError || /call stack|stack overflow/i.test(message)) {
    return {
      code: 'STACK',
      message: 'The expression recursed deeper than the browser allows WebAssembly to go. ' +
        'Native builds grow their stack on demand; the browser cannot. Try fewer levels of recursion.',
      fatal: true,
    };
  }
  const code = (message.match(/\b([A-Z]\d{4})\b/) || [])[1] || null;
  // The Rust errors carry a category prefix ("Type error: T2001: ...").
  // Keep just the code and the sentence, the way jsonata-js reports them.
  let text = message.replace(/^(Invalid syntax|Type error|Reference error|Evaluation error):\s*/, '');
  if (code) text = text.replace(new RegExp(`^${code}:\\s*`), '');
  return { code, message: text, fatal: err instanceof WebAssembly.RuntimeError };
}

function getDoc(inputText) {
  if (cachedInput.text !== inputText) {
    const doc = new wasm_bindgen.Document(inputText);
    if (cachedInput.doc) cachedInput.doc.free();
    cachedInput = { text: inputText, doc, js: undefined };
  }
  return cachedInput.doc;
}

function getJsInput(inputText) {
  getDoc(inputText);
  if (cachedInput.js === undefined) {
    cachedInput.js = inputText.trim() === '' ? undefined : JSON.parse(inputText);
  }
  return cachedInput.js;
}

function getExpr(exprText) {
  let compileMs = null;
  if (cachedExpr.text !== exprText) {
    const t0 = performance.now();
    const expr = new wasm_bindgen.Expression(exprText);
    compileMs = performance.now() - t0;
    if (cachedExpr.expr) cachedExpr.expr.free();
    cachedExpr = { text: exprText, expr };
  }
  return { expr: cachedExpr.expr, compileMs };
}

async function evaluate({ expression, input }) {
  let stage = 'input';
  try {
    const t0 = performance.now();
    const doc = getDoc(input);
    const inputMs = performance.now() - t0;
    stage = 'expression';
    const { expr, compileMs } = getExpr(expression);
    stage = 'evaluate';
    const t1 = performance.now();
    const result = expr.evaluate(doc, true);
    const evalMs = performance.now() - t1;
    return { ok: true, result: result === undefined ? null : result, undefined: result === undefined, inputMs, compileMs, evalMs };
  } catch (e) {
    return { ok: false, stage, error: describeError(e) };
  }
}

/* Repeat `once` until it has run for at least `targetMs`, doubling the
 * batch size, then report the per-iteration time of the final batch. */
async function measure(once, targetMs, maxMs) {
  let n = 1;
  const started = performance.now();
  for (;;) {
    const t0 = performance.now();
    await once(n);
    const elapsed = performance.now() - t0;
    if (elapsed >= targetMs || performance.now() - started > maxMs) {
      return { iterations: n, totalMs: elapsed, perOpMs: elapsed / n };
    }
    n *= elapsed < targetMs / 8 ? 8 : 2;
  }
}

function sameResult(rustJson, jsValue) {
  try {
    const a = rustJson === undefined ? undefined : JSON.parse(rustJson);
    const b = jsValue === undefined ? undefined : JSON.parse(JSON.stringify(jsValue));
    return JSON.stringify(a) === JSON.stringify(b);
  } catch {
    return false;
  }
}

async function benchmark({ expression, input, compare, targetMs }) {
  const out = { ok: true };
  let stage = 'jsonata-core';
  try {
    const doc = getDoc(input);
    const { expr } = getExpr(expression);
    const rustResult = expr.evaluate(doc, false);
    expr.run(doc, 3); // warm-up
    out.rust = await measure((n) => expr.run(doc, n), targetMs, targetMs * 6);
    out.rust.version = wasm_bindgen.version();

    if (compare) {
      stage = 'jsonata-js';
      const jsonata = await loadJsonataJs();
      const data = getJsInput(input);
      const jsExpr = jsonata(expression);
      const jsResult = await jsExpr.evaluate(data);
      for (let i = 0; i < 3; i++) await jsExpr.evaluate(data); // warm-up
      out.js = await measure(async (n) => {
        for (let i = 0; i < n; i++) await jsExpr.evaluate(data);
      }, targetMs, targetMs * 6);
      out.js.version = JSONATA_JS_VERSION;
      out.match = sameResult(rustResult, jsResult);
    }
    return out;
  } catch (e) {
    const error = e && e.code && !(e instanceof Error && e.constructor === RangeError)
      ? { code: e.code, message: e.message } // a jsonata-js error object
      : describeError(e);
    return { ok: false, stage, error };
  }
}

self.onmessage = async (event) => {
  const { id, type, payload } = event.data;
  try {
    await ready;
  } catch (e) {
    self.postMessage({ id, ok: false, stage: 'load', error: { code: null, message: `Could not load the WebAssembly module: ${e.message}`, fatal: true } });
    return;
  }
  let reply;
  if (type === 'hello') reply = { ok: true, version: wasm_bindgen.version(), core: CORE_VERSION };
  else if (type === 'evaluate') reply = await evaluate(payload);
  else if (type === 'benchmark') reply = await benchmark(payload);
  else reply = { ok: false, error: { message: `Unknown request ${type}` } };
  self.postMessage({ id, ...reply });
};
