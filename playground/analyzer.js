/* Analysis worker: tokens, syntax tree and syntax error for the expression
 * editor's highlighting and the Explain tab.
 *
 * Always runs the build named by `?core=` (the page passes the manifest's
 * `analyzer`, normally `main`), whichever version evaluates, because only
 * builds with the `analyze` feature have it. Separate from worker.js so a
 * long evaluation never holds up highlighting.
 */
'use strict';

const params = new URLSearchParams(self.location.search);
const core = /^[A-Za-z0-9._-]+$/.test(params.get('core') || '') ? params.get('core') : 'main';

importScripts(`pkg/core/${core}/jsonata_wasm.js`);
const ready = wasm_bindgen({ module_or_path: `pkg/core/${core}/jsonata_wasm_bg.wasm` });

self.onmessage = async (event) => {
  const { id, source } = event.data;
  try {
    await ready;
    if (typeof wasm_bindgen.analyze !== 'function') {
      self.postMessage({ id, unavailable: true });
      return;
    }
    self.postMessage({ id, analysis: JSON.parse(wasm_bindgen.analyze(source)) });
  } catch (e) {
    // A trap (e.g. stack overflow on a pathological expression) leaves the
    // module unusable; the page restarts this worker on `failed`.
    self.postMessage({ id, failed: true, message: String((e && e.message) || e) });
  }
};
