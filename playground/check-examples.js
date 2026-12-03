#!/usr/bin/env node
/* Check the built playground module against the reference jsonata-js.
 *
 * Evaluates every built-in example (plus a few edge cases) with both the
 * WebAssembly build in playground/pkg/ and jsonata-js, and fails if any
 * result differs. Run after dev.py build:
 *
 *   node playground/check-examples.js                    # core 'main' vs jsonata-js 2.3.1
 *   node playground/check-examples.js --core 2.2.17 --smoke
 *
 * so the examples the playground shows are known to match jsonata-js.
 * --smoke only checks that a build loads and evaluates (older releases are
 * not expected to match the newest jsonata-js on every example).
 */
'use strict';
const fs = require('fs');
const path = require('path');
const vm = require('vm');

const here = __dirname;
const arg = (name, fallback) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : fallback;
};
const CORE = arg('core', 'main');
const JS = arg('js', '2.3.1');
const SMOKE = process.argv.includes('--smoke');
const load = (file, exportName) => {
  vm.runInThisContext(`${fs.readFileSync(path.join(here, file), 'utf8')}\n;globalThis.${exportName} = ${exportName};`, { filename: file });
  return globalThis[exportName];
};

const EXAMPLES = load('examples.js', 'EXAMPLES');
const wasm = load(`pkg/core/${CORE}/jsonata_wasm.js`, 'wasm_bindgen');
const jsonata = require(path.join(here, `pkg/jsonata-js/${JS}/jsonata.min.js`));
wasm.initSync({ module: fs.readFileSync(path.join(here, `pkg/core/${CORE}/jsonata_wasm_bg.wasm`)) });

if (SMOKE) {
  const out = new wasm.Expression('$sum(a) & "-" & $uppercase(b)').evaluate(new wasm.Document('{"a":[1,2],"b":"x"}'), false);
  const ok = out === '"3-X"';
  console.log(`${ok ? 'ok  ' : 'FAIL'} jsonata-core ${wasm.version()} smoke test: ${out}`);
  process.exit(ok ? 0 : 1);
}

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
  console.log(`jsonata-core ${wasm.version()} (wasm) vs jsonata-js ${JS}: ${failed ? `${failed} differ` : 'all match'}`);
  const differ = failed;

  // The Explain tab: every example must parse, and every row of its
  // breakdown must map back to a span of the expression.
  if (typeof wasm.analyze === 'function') {
    const Explain = require(path.join(here, 'explain.js'));
    for (const ex of EXAMPLES) {
      const analysis = JSON.parse(wasm.analyze(ex.expression));
      let rows = 0;
      let spanless = 0;
      const walk = (row) => { rows++; if (!row.span) spanless++; row.children.forEach(walk); };
      const root = analysis.ast && Explain.explain(analysis, ex.expression);
      if (root) walk(root);
      const ok = root && spanless === 0;
      if (!ok) failed++;
      console.log(`${ok ? 'ok  ' : 'FAIL'} explain: ${ex.name} (${rows} rows${spanless ? `, ${spanless} without a span` : ''})`);
    }
    if (failed > differ) console.log(`explain: ${failed - differ} example(s) failed`);
  }
  process.exit(failed ? 1 : 0);
})();
