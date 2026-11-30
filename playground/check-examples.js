#!/usr/bin/env node
/* Check the built playground module against the reference jsonata-js.
 *
 * Evaluates every built-in example (plus a few edge cases) with both the
 * WebAssembly build in playground/pkg/ and jsonata-js, and fails if any
 * result differs. Run after build.sh:
 *
 *   node playground/check-examples.js            # uses pkg/jsonata.min.js
 *
 * so the examples the playground shows are known to match jsonata-js.
 */
'use strict';
const fs = require('fs');
const path = require('path');
const vm = require('vm');

const here = __dirname;
const load = (file, exportName) => {
  vm.runInThisContext(`${fs.readFileSync(path.join(here, file), 'utf8')}\n;globalThis.${exportName} = ${exportName};`, { filename: file });
  return globalThis[exportName];
};

const EXAMPLES = load('examples.js', 'EXAMPLES');
const wasm = load('pkg/jsonata_wasm.js', 'wasm_bindgen');
const jsonata = require(path.join(here, 'pkg/jsonata.min.js'));
wasm.initSync({ module: fs.readFileSync(path.join(here, 'pkg/jsonata_wasm_bg.wasm')) });

const EXTRA = [
  { name: 'undefined result', input: () => '{"a":1}', expression: 'b' },
  { name: 'no input', input: () => '', expression: '1 + 2' },
  { name: 'clock', input: () => '{}', expression: '$millis() > 1700000000000 and $now() ~> $type() = "string"' },
  { name: 'random', input: () => '{}', expression: '$random() < 1 and $count($shuffle([1,2,3])) = 3' },
];

const normalise = (v) => (v === undefined ? undefined : JSON.stringify(v));

(async () => {
  let failed = 0;
  for (const ex of [...EXAMPLES, ...EXTRA]) {
    const input = ex.input();
    let js;
    let rust;
    try {
      js = normalise(await jsonata(ex.expression).evaluate(input.trim() ? JSON.parse(input) : undefined));
    } catch (e) {
      js = `error ${e.code}`;
    }
    try {
      const text = new wasm.Expression(ex.expression).evaluate(new wasm.Document(input), false);
      rust = text === undefined ? undefined : normalise(JSON.parse(text));
    } catch (e) {
      rust = `error ${(e.message.match(/\b[A-Z]\d{4}\b/) || [e.message])[0]}`;
    }
    const same = js === rust;
    if (!same) failed++;
    console.log(`${same ? 'ok  ' : 'FAIL'} ${ex.name}`);
    if (!same) console.log(`     jsonata-js:   ${js}\n     jsonata-core: ${rust}`);
  }
  console.log(`jsonata-core ${wasm.version()} (wasm) vs jsonata-js: ${failed ? `${failed} differ` : 'all match'}`);
  process.exit(failed ? 1 : 0);
})();
