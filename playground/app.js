/* jsonata-core playground: UI wiring. All evaluation happens in worker.js. */
'use strict';

const EVAL_TIMEOUT_MS = 4000;
const BENCH_TIMEOUT_MS = 30000;
const BENCH_TARGET_MS = 400;
const DEBOUNCE_MS = 200;

const $ = (id) => document.getElementById(id);
const els = {
  input: $('input'), expression: $('expression'), result: $('result'), error: $('error'),
  timing: $('timing'), inputStatus: $('input-status'), version: $('engine-version'),
  examples: $('examples'), share: $('share'), formatInput: $('format-input'),
  copyResult: $('copy-result'), compare: $('compare'), runBench: $('run-bench'), bench: $('bench'),
  coreVersion: $('core-version'), jsVersion: $('js-version'),
  editor: $('expr-editor'), exprHl: $('expr-hl'), explain: $('explain'),
  tabExplain: $('tab-explain'), tabBench: $('tab-bench'),
  explainTools: $('explain-tools'), benchTools: $('bench-tools'),
};

/* ---------- highlighting and explain ---------- */

// Tokens, tree and syntax error come from the engine's own parser, run in
// analyzer.js. `analysis.source` is the text they describe; anything shown
// for other text would be misaligned, so stale results are never drawn.
let analyzer = null;
let analyzeSeq = 0;
let requestedSource = null;
let analysis = null;
let focusSpan = null;

function startAnalyzer() {
  if (!manifest.analyzer) return;
  analyzer = new Worker(`analyzer.js?${new URLSearchParams({ core: manifest.analyzer })}`);
  analyzer.onmessage = (event) => {
    const reply = event.data;
    if (reply.unavailable) {
      // This build has no analyze(): keep the plain editor.
      analyzer.terminate();
      analyzer = null;
      els.explain.innerHTML = '<p class="muted">This build has no expression breakdown.</p>';
      return;
    }
    if (reply.failed) {
      // The module trapped (e.g. an expression nested deep enough to
      // exhaust the stack). Start a fresh one, and resend the current text
      // unless it is the text that crashed it.
      const crashed = requestedSource;
      analyzer.terminate();
      analyzer = null;
      startAnalyzer();
      requestedSource = crashed;
      if (els.expression.value !== crashed) refreshAnalysis();
      return;
    }
    if (reply.id !== analyzeSeq) return;
    analysis = { ...reply.analysis, source: requestedSource };
    els.editor.classList.remove('plain');
    renderHighlight();
    renderExplain();
  };
}

// True while the Explain tree describes the text in the editor.
const explainCurrent = () => analysis && analysis.source === els.expression.value;

function refreshAnalysis() {
  renderHighlight();
  els.explain.classList.toggle('stale', !explainCurrent());
  if (!analyzer || els.expression.value === requestedSource) return;
  requestedSource = els.expression.value;
  analyzer.postMessage({ id: ++analyzeSeq, source: requestedSource });
}

const escapeHtml = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

function renderHighlight() {
  const src = els.expression.value;
  const a = analysis && analysis.source === src ? analysis : null;
  const ranges = [];
  if (a) {
    a.tokens.forEach((t, i) => {
      let kind = t.kind;
      const next = a.tokens[i + 1];
      if ((kind === 'variable' || kind === 'name') && next && src.slice(next.start, next.end) === '(') kind = 'function';
      ranges.push({ s: t.start, e: t.end, c: `t-${kind}` });
    });
    const inToken = (i) => a.tokens.some((t) => t.start <= i && i < t.end);
    for (const m of src.matchAll(/\/\*[\s\S]*?(?:\*\/|$)/g)) {
      if (m[0] && !inToken(m.index)) ranges.push({ s: m.index, e: m.index + m[0].length, c: 't-comment' });
    }
    if (a.error) ranges.push({ s: a.error.start, e: a.error.end, c: a.error.end > a.error.start ? 'err' : 'err-end' });
  }
  if (focusSpan && a) ranges.push({ s: focusSpan.start, e: focusSpan.end, c: 'focus' });
  const cuts = new Set([0, src.length]);
  for (const r of ranges) { cuts.add(r.s); cuts.add(r.e); }
  const points = [...cuts].filter((x) => x >= 0 && x <= src.length).sort((x, y) => x - y);
  let html = '';
  const markersAt = (x) => ranges.filter((r) => r.s === x && r.e === x).map((r) => `<span class="${r.c}"></span>`).join('');
  for (let i = 0; i < points.length - 1; i++) {
    const [x, y] = [points[i], points[i + 1]];
    html += markersAt(x);
    const text = escapeHtml(src.slice(x, y));
    const cls = ranges.filter((r) => r.s <= x && y <= r.e && r.e > r.s).map((r) => r.c);
    html += cls.length ? `<span class="${cls.join(' ')}">${text}</span>` : text;
  }
  html += markersAt(src.length);
  els.exprHl.innerHTML = `${html}\n`;
  els.exprHl.parentElement.scrollTop = els.expression.scrollTop;
}

function setFocusSpan(span) {
  focusSpan = span;
  renderHighlight();
}

function columnOf(src, offset) {
  const before = src.slice(0, offset).split('\n');
  return before.length > 1 ? `line ${before.length}, column ${before[before.length - 1].length + 1}` : `column ${offset + 1}`;
}

function explainRow(row, src) {
  const li = document.createElement('li');
  const div = document.createElement('div');
  div.className = 'xrow';
  div.tabIndex = 0;
  const kind = document.createElement('span');
  kind.className = `kind k-${row.kind}`;
  kind.textContent = row.kind;
  const snippet = document.createElement('code');
  snippet.textContent = row.span ? src.slice(row.span.start, row.span.end).replace(/\s+/g, ' ') : '';
  const text = document.createElement('span');
  text.className = 'xtext';
  // Notes mark code with backticks; everything else is plain text.
  row.text.split('`').forEach((part, i) => {
    if (i % 2) { const c = document.createElement('code'); c.textContent = part; text.append(c); }
    else text.append(document.createTextNode(part));
  });
  div.append(kind, snippet, text);
  if (row.doc) {
    const a = document.createElement('a');
    a.href = row.doc;
    a.target = '_blank';
    a.rel = 'noopener';
    a.textContent = 'docs';
    a.addEventListener('click', (e) => e.stopPropagation());
    div.append(a);
  }
  if (row.span) {
    const show = () => { if (explainCurrent()) { div.classList.add('active'); setFocusSpan(row.span); } };
    const hide = () => { div.classList.remove('active'); if (focusSpan === row.span) setFocusSpan(null); };
    const select = () => {
      if (!explainCurrent()) return; // the spans describe older text
      els.expression.focus();
      els.expression.setSelectionRange(row.span.start, row.span.end);
    };
    div.addEventListener('pointerenter', show);
    div.addEventListener('pointerleave', hide);
    div.addEventListener('focus', show);
    div.addEventListener('blur', hide);
    div.addEventListener('click', select);
    div.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); select(); } });
  }
  li.append(div);
  if (row.children.length) {
    const ul = document.createElement('ul');
    for (const child of row.children) ul.append(explainRow(child, src));
    li.append(ul);
  }
  return li;
}

function renderExplain() {
  const src = els.expression.value;
  if (!analysis || analysis.source !== src) return;
  focusSpan = null;
  els.explain.classList.remove('stale');
  els.explain.replaceChildren();
  const p = (text, cls = 'muted') => { const el = document.createElement('p'); el.className = cls; el.textContent = text; return el; };
  if (!src.trim()) {
    els.explain.append(p('Type an expression to see its breakdown.'));
    return;
  }
  if (analysis.error) {
    const message = analysis.error.message.replace(/^Invalid syntax:\s*/, '');
    els.explain.append(p(`Syntax error at ${columnOf(src, analysis.error.start)}: ${message}`, 'match-bad'),
      p('The breakdown appears once the expression parses.'));
    return;
  }
  const root = Explain.explain(analysis, src);
  if (!root) return;
  const ul = document.createElement('ul');
  ul.append(explainRow(root, src));
  els.explain.append(ul);
}

function selectTab(which) {
  const explain = which === 'explain';
  els.tabExplain.setAttribute('aria-selected', String(explain));
  els.tabBench.setAttribute('aria-selected', String(!explain));
  els.tabExplain.tabIndex = explain ? 0 : -1;
  els.tabBench.tabIndex = explain ? -1 : 0;
  els.explain.hidden = !explain;
  els.bench.hidden = explain;
  els.explainTools.hidden = !explain;
  els.benchTools.hidden = explain;
  try { localStorage.setItem('jsonata-core-playground-tab', which); } catch { /* ignore */ }
}

/* ---------- versions ---------- */

// Filled from pkg/versions.json, which dev.py writes from what it built.
let manifest = { core: [{ version: 'main', label: 'main' }], jsonata_js: ['2.3.2'], default_core: 'main', default_jsonata_js: '2.3.2', analyzer: 'main' };
const selected = { core: 'main', js: '2.3.2' };

async function loadManifest() {
  try {
    const res = await fetch('pkg/versions.json', { cache: 'no-cache' });
    if (res.ok) {
      const loaded = await res.json();
      if (Array.isArray(loaded.core) && loaded.core.length && Array.isArray(loaded.jsonata_js) && loaded.jsonata_js.length) {
        manifest = loaded;
      }
    }
  } catch { /* keep the fallback */ }
  selected.core = manifest.default_core || manifest.core[0].version;
  selected.js = manifest.default_jsonata_js || manifest.jsonata_js[0];
  els.coreVersion.replaceChildren(...manifest.core.map((c) => new Option(c.label || c.version, c.version)));
  els.jsVersion.replaceChildren(...manifest.jsonata_js.map((v) => new Option(`v${v}`, v)));
}

function applyVersions(core, js) {
  if (manifest.core.some((c) => c.version === core)) selected.core = core;
  if (manifest.jsonata_js.includes(js)) selected.js = js;
  els.coreVersion.value = selected.core;
  els.jsVersion.value = selected.js;
}

function coreLabel() {
  const entry = manifest.core.find((c) => c.version === selected.core);
  return entry ? entry.label || entry.version : selected.core;
}

// Bumped on every version switch, so a benchmark started before the switch
// does not draw its (cancelled) result over the new state.
let generation = 0;

function switchVersions() {
  generation++;
  selected.core = els.coreVersion.value;
  selected.js = els.jsVersion.value;
  els.version.textContent = 'loading…';
  els.bench.innerHTML = '<p class="muted">Versions changed. Run the benchmark again to compare them.</p>';
  restartWorker({ code: null, message: 'Cancelled: the version changed.' });
  evaluateNow();
  saveDraft();
}

/* ---------- worker management ---------- */

let worker = null;
let nextId = 1;
const pending = new Map();

function startWorker() {
  const params = new URLSearchParams({ core: selected.core, js: selected.js });
  worker = new Worker(`worker.js?${params}`);
  worker.onmessage = (event) => {
    const reply = event.data;
    const entry = pending.get(reply.id);
    if (!entry) return;
    pending.delete(reply.id);
    clearTimeout(entry.timer);
    entry.resolve(reply);
    // A trap or stack overflow can leave the module's memory inconsistent:
    // start from a fresh instance for the next request.
    if (reply.error && reply.error.fatal) restartWorker({ code: null, message: 'Cancelled' });
  };
  worker.onerror = (event) => {
    event.preventDefault();
    restartWorker({ code: null, message: `The evaluation worker failed: ${event.message || 'unknown error'}` });
  };
  call('hello', null, 20000).then((reply) => {
    els.version.textContent = reply.ok ? 'wasm' : 'failed to load';
    if (!reply.ok && reply.error) showError(reply.error);
  });
}

/* Stop the worker and start a fresh one. Every request still in flight is
 * answered with `error` and its timer cleared, so a stale timer can never
 * later kill the replacement worker. Terminating is the only way to stop a
 * running WebAssembly call. */
function restartWorker(error) {
  const inFlight = [...pending];
  pending.clear();
  for (const [id, entry] of inFlight) {
    clearTimeout(entry.timer);
    entry.resolve({ id, ok: false, error });
  }
  if (worker) worker.terminate();
  worker = null;
  startWorker();
}

function call(type, payload, timeoutMs) {
  const id = nextId++;
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      pending.delete(id);
      resolve({ id, ok: false, timedOut: true, error: { code: 'TIMEOUT', message: `Stopped after ${timeoutMs / 1000} s. The expression may loop forever, or the input is very large.` } });
      restartWorker({ code: 'TIMEOUT', message: 'Cancelled because another request timed out.' });
    }, timeoutMs);
    pending.set(id, { resolve, timer });
    worker.postMessage({ id, type, payload });
  });
}

/* ---------- evaluation ---------- */

let evalSeq = 0;
let debounceTimer = null;

function scheduleEvaluate() {
  refreshAnalysis();
  clearTimeout(debounceTimer);
  debounceTimer = setTimeout(evaluateNow, DEBOUNCE_MS);
  els.result.classList.add('stale');
  saveDraft();
}

function fmtMs(ms) {
  if (ms == null) return '';
  if (ms < 0.01) return '<0.01 ms';
  if (ms < 10) return `${ms.toFixed(2)} ms`;
  return `${ms.toFixed(0)} ms`;
}

let benchRunning = false;
let evaluateAfterBench = false;

async function evaluateNow() {
  clearTimeout(debounceTimer);
  refreshAnalysis();
  // The worker is single-threaded: an evaluation queued behind a benchmark
  // would sit out its timeout and kill the benchmark. Run it afterwards.
  if (benchRunning) {
    evaluateAfterBench = true;
    return;
  }
  const seq = ++evalSeq;
  const expression = els.expression.value;
  const input = els.input.value;
  if (expression.trim() === '') {
    hideError();
    setResult('', false);
    els.timing.textContent = '';
    return;
  }
  const reply = await call('evaluate', { expression, input }, EVAL_TIMEOUT_MS);
  if (seq !== evalSeq) return; // a newer evaluation superseded this one
  els.result.classList.remove('stale');
  els.inputStatus.textContent = reply.stage === 'input' ? 'invalid JSON' : '';
  if (reply.ok) {
    hideError();
    setResult(reply.undefined ? 'No match (undefined)' : reply.result, reply.undefined);
    const parts = [];
    if (reply.compileMs != null) parts.push(`compile <b>${fmtMs(reply.compileMs)}</b>`);
    parts.push(`evaluate <b>${fmtMs(reply.evalMs)}</b>`);
    els.timing.innerHTML = parts.join(' · ');
  } else {
    showError(reply.error, reply.stage);
    setResult('', false);
    els.timing.textContent = '';
  }
}

function setResult(text, isUndefined) {
  els.result.textContent = text;
  els.result.classList.toggle('undefined', isUndefined);
}

function showError(error, stage) {
  const where = stage === 'input' ? 'Input JSON' : stage === 'expression' ? 'Syntax' : null;
  els.error.replaceChildren();
  if (error.code && error.code !== 'STACK' && error.code !== 'TIMEOUT') {
    const code = document.createElement('code');
    code.textContent = error.code;
    els.error.append(code);
  } else if (where) {
    const code = document.createElement('code');
    code.textContent = where;
    els.error.append(code);
  }
  els.error.append(document.createTextNode(error.message));
  els.error.hidden = false;
}

function hideError() {
  els.error.hidden = true;
}

/* ---------- benchmark ---------- */

function opsPerSec(m) {
  return 1000 / m.perOpMs;
}

function fmtOps(n) {
  if (n >= 1e6) return `${(n / 1e6).toFixed(2)}M`;
  if (n >= 1e4) return `${(n / 1e3).toFixed(1)}k`;
  if (n >= 100) return n.toFixed(0);
  return n.toFixed(1);
}

function fmtPerOp(ms) {
  if (ms < 0.001) return `${(ms * 1e6).toFixed(0)} ns`;
  if (ms < 1) return `${(ms * 1000).toFixed(1)} µs`;
  return `${ms.toFixed(2)} ms`;
}

function benchRow(label, sub, cls, m, best) {
  const pct = Math.max(2, (best / m.perOpMs) * 100);
  return `
    <div class="label">${label}<small>${sub}</small></div>
    <div class="track"><div class="fill ${cls}" style="width:${pct.toFixed(1)}%"></div></div>
    <div class="num">${fmtPerOp(m.perOpMs)} / eval · ${fmtOps(opsPerSec(m))} ops/s</div>`;
}

async function runBenchmark() {
  const expression = els.expression.value;
  const input = els.input.value;
  if (!expression.trim()) return;
  const compare = els.compare.checked;
  els.runBench.disabled = true;
  els.runBench.textContent = 'Running…';
  els.bench.innerHTML = `<p class="muted">Measuring${compare ? ' jsonata-core, then jsonata-js' : ''}…</p>`;
  benchRunning = true;
  const startedIn = generation;
  const reply = await call('benchmark', { expression, input, compare, targetMs: BENCH_TARGET_MS }, BENCH_TIMEOUT_MS);
  benchRunning = false;
  if (evaluateAfterBench) {
    evaluateAfterBench = false;
    evaluateNow();
  }
  els.runBench.disabled = false;
  els.runBench.textContent = 'Run benchmark';
  if (startedIn !== generation) return;
  if (!reply.ok) {
    const who = reply.stage ? `${reply.stage}: ` : '';
    els.bench.innerHTML = '';
    const p = document.createElement('p');
    p.className = 'match-bad';
    p.textContent = `${who}${reply.error.code ? reply.error.code + ' ' : ''}${reply.error.message}`;
    els.bench.append(p);
    return;
  }
  const best = Math.min(reply.rust.perOpMs, reply.js ? reply.js.perOpMs : Infinity);
  let html = '<div class="rows">';
  html += benchRow('jsonata-core', `${coreLabel()} · WebAssembly · ${reply.rust.iterations.toLocaleString()} runs`, 'rust', reply.rust, best);
  if (reply.js) {
    html += benchRow('jsonata-js', `v${reply.js.version} · ${reply.js.iterations.toLocaleString()} runs`, 'js', reply.js, best);
  }
  html += '</div>';
  if (reply.js) {
    const ratio = reply.js.perOpMs / reply.rust.perOpMs;
    const verdict = ratio >= 1
      ? `${ratio.toFixed(ratio < 10 ? 1 : 0)}× faster`
      : `${(1 / ratio).toFixed(1)}× slower`;
    html += `<div class="verdict"><span class="speedup">jsonata-core: ${verdict}</span>`;
    html += reply.match
      ? '<span class="match-ok">✓ Both engines returned the same result.</span>'
      : '<span class="match-bad">✗ The engines returned different results for this expression.</span>';
    html += '</div>';
  }
  html += '<p class="muted" style="margin-top:8px">Browser timings vary with the machine, the browser and what else is running. The native Rust library and the Python wheel are faster again than this WebAssembly build.</p>';
  els.bench.innerHTML = html;
}

/* ---------- state: examples, drafts, share links ---------- */

function loadExample(index) {
  const ex = EXAMPLES[index];
  els.input.value = ex.input();
  els.expression.value = ex.expression;
  els.inputStatus.textContent = '';
  evaluateNow();
  saveDraft();
}

function saveDraft() {
  try {
    localStorage.setItem('jsonata-core-playground', JSON.stringify(currentState()));
  } catch { /* storage unavailable: drafts are a convenience only */ }
}

function currentState() {
  return { e: els.expression.value, i: els.input.value, c: selected.core, j: selected.js };
}

function loadDraft() {
  try {
    const s = JSON.parse(localStorage.getItem('jsonata-core-playground') || 'null');
    if (s && typeof s.e === 'string' && typeof s.i === 'string') return s;
  } catch { /* ignore */ }
  return null;
}

function toBase64Url(bytes) {
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function fromBase64Url(text) {
  const s = atob(text.replace(/-/g, '+').replace(/_/g, '/'));
  return Uint8Array.from(s, (c) => c.charCodeAt(0));
}

async function pipeThrough(bytes, stream) {
  return new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(stream)).arrayBuffer());
}

async function encodeState() {
  const bytes = new TextEncoder().encode(JSON.stringify(currentState()));
  if (typeof CompressionStream === 'function') {
    return `z=${toBase64Url(await pipeThrough(bytes, new CompressionStream('deflate-raw')))}`;
  }
  return `j=${toBase64Url(bytes)}`;
}

async function decodeState(hash) {
  const m = hash.match(/^#([zj])=([A-Za-z0-9_-]+)$/);
  if (!m) return null;
  let bytes = fromBase64Url(m[2]);
  if (m[1] === 'z') bytes = await pipeThrough(bytes, new DecompressionStream('deflate-raw'));
  const s = JSON.parse(new TextDecoder().decode(bytes));
  return typeof s.e === 'string' && typeof s.i === 'string' ? s : null;
}

function toast(text) {
  const t = document.createElement('div');
  t.className = 'toast';
  t.textContent = text;
  document.body.append(t);
  setTimeout(() => t.remove(), 1800);
}

async function share() {
  const url = `${location.origin}${location.pathname}#${await encodeState()}`;
  history.replaceState(null, '', url);
  try {
    await navigator.clipboard.writeText(url);
    toast('Link copied');
  } catch {
    toast('Link is in the address bar');
  }
}

/* ---------- editor niceties ---------- */

function handleTab(event) {
  if (event.key === 'Tab' && !event.shiftKey && !event.ctrlKey && !event.metaKey && !event.altKey) {
    event.preventDefault();
    const ta = event.target;
    ta.setRangeText('  ', ta.selectionStart, ta.selectionEnd, 'end');
    scheduleEvaluate();
  }
  if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
    event.preventDefault();
    evaluateNow();
  }
  if (event.key === 'Escape') event.target.blur(); // so keyboard users can leave the Tab trap
}

/* ---------- boot ---------- */

async function boot() {
  // Versions first: the worker is started for the chosen build, and nothing
  // that sends it work is wired up until it exists.
  await loadManifest();
  let state = null;
  try {
    state = await decodeState(location.hash);
  } catch {
    toast('That share link could not be read');
  }
  state = state || loadDraft();
  if (state) applyVersions(state.c, state.j);
  else applyVersions(selected.core, selected.js);
  startWorker();
  startAnalyzer();

  els.tabExplain.addEventListener('click', () => selectTab('explain'));
  els.tabBench.addEventListener('click', () => selectTab('bench'));
  for (const tab of [els.tabExplain, els.tabBench]) {
    tab.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
        const next = tab === els.tabExplain ? 'bench' : 'explain';
        selectTab(next);
        (next === 'explain' ? els.tabExplain : els.tabBench).focus();
      }
    });
  }
  let tab = 'explain';
  try { tab = localStorage.getItem('jsonata-core-playground-tab') || 'explain'; } catch { /* ignore */ }
  selectTab(tab === 'bench' ? 'bench' : 'explain');
  els.expression.addEventListener('scroll', () => { els.exprHl.parentElement.scrollTop = els.expression.scrollTop; });

  EXAMPLES.forEach((ex, i) => els.examples.add(new Option(ex.name, String(i))));
  els.examples.add(new Option('Examples…', '', true, true), 0);
  els.examples.options[0].disabled = true;
  els.examples.addEventListener('change', () => {
    if (els.examples.value !== '') loadExample(Number(els.examples.value));
    els.examples.selectedIndex = 0;
  });

  for (const ta of [els.input, els.expression]) {
    ta.addEventListener('input', scheduleEvaluate);
    ta.addEventListener('keydown', handleTab);
  }
  els.formatInput.addEventListener('click', () => {
    try {
      els.input.value = JSON.stringify(JSON.parse(els.input.value), null, 2);
      scheduleEvaluate();
    } catch {
      toast('The input is not valid JSON');
    }
  });
  els.copyResult.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(els.result.textContent);
      toast('Result copied');
    } catch {
      toast('Copy failed');
    }
  });
  els.share.addEventListener('click', share);
  els.runBench.addEventListener('click', runBenchmark);
  els.coreVersion.addEventListener('change', switchVersions);
  els.jsVersion.addEventListener('change', switchVersions);

  if (state) {
    els.expression.value = state.e;
    els.input.value = state.i;
    evaluateNow();
  } else {
    loadExample(0);
  }
}

boot();
