/* Expression breakdown for the playground.
 *
 * Input: the engine's own tokens (with source spans) and raw syntax tree, as
 * returned by the wasm `analyze()` (see bindings/wasm). Output: a tree of
 * rows, each with the source text it covers and a plain-English note.
 *
 * The raw tree carries no positions, so spans are recovered by walking the
 * tree in source order and matching its leaves (names, literals, variables,
 * operators) against the token stream, then widening a node over the
 * brackets it opened. Where that fails a row simply has no highlight.
 */
'use strict';

const Explain = (() => {
  const DOCS = 'https://docs.jsonata.org/';
  const FN_PAGES = {
    'string-functions': 'string length substring substringBefore substringAfter uppercase lowercase trim pad contains split join match replace eval base64encode base64decode encodeUrlComponent encodeUrl decodeUrlComponent decodeUrl',
    'numeric-functions': 'number abs floor ceil round power sqrt random formatNumber formatBase formatInteger parseInteger',
    'aggregation-functions': 'sum max min average',
    'boolean-functions': 'boolean not exists',
    'array-functions': 'count append sort reverse shuffle distinct zip',
    'object-functions': 'keys lookup spread merge sift each error assert type',
    'date-time-functions': 'now millis fromMillis toMillis',
    'higher-order-functions': 'map filter single reduce',
  };
  const FN_DOC = {};
  for (const [page, names] of Object.entries(FN_PAGES)) {
    for (const n of names.split(' ')) FN_DOC[n] = `${DOCS}${page}#${n.toLowerCase()}`;
  }
  const FN_SUMMARY = {
    sum: 'adds up the numbers in an array', max: 'the largest number in an array', min: 'the smallest number in an array',
    average: 'the mean of the numbers in an array', count: 'how many items an array has',
    string: 'converts a value to a string', length: 'the number of characters in a string',
    substring: 'part of a string, by position', substringBefore: 'the part of a string before a given substring',
    substringAfter: 'the part of a string after a given substring', uppercase: 'the string in upper case',
    lowercase: 'the string in lower case', trim: 'removes extra whitespace', pad: 'pads a string to a width',
    contains: 'whether a string contains a substring or matches a regex', split: 'splits a string into an array',
    join: 'joins an array of strings into one', match: 'regex matches in a string', replace: 'replaces matches in a string',
    eval: 'evaluates a JSONata expression given as a string', number: 'converts a value to a number',
    abs: 'absolute value', floor: 'rounds down', ceil: 'rounds up', round: 'rounds to a number of decimal places',
    power: 'raises to a power', sqrt: 'square root', random: 'a random number in [0, 1)',
    formatNumber: 'formats a number with a picture string', formatBase: 'formats a number in another base',
    formatInteger: 'formats an integer with a picture string', parseInteger: 'parses an integer from a formatted string',
    boolean: 'converts a value to a Boolean', not: 'logical negation', exists: 'whether the argument has a value',
    append: 'joins two arrays', sort: 'sorts an array', reverse: 'reverses an array', shuffle: 'shuffles an array',
    distinct: 'removes duplicate values', zip: 'combines arrays item by item', keys: 'the keys of an object',
    lookup: 'the value of a key in an object', spread: 'splits an object into one-key objects',
    merge: 'merges objects into one', sift: 'keeps the object entries a function accepts',
    each: 'calls a function for each entry of an object', error: 'raises an error', assert: 'raises an error unless a condition holds',
    type: 'the type of a value', now: 'the current time as an ISO 8601 string', millis: 'the current time in milliseconds',
    fromMillis: 'formats milliseconds as a date-time string', toMillis: 'parses a date-time string to milliseconds',
    map: 'calls a function on each item of an array', filter: 'keeps the items a function accepts',
    single: 'the one item a function accepts (an error if not exactly one)', reduce: 'combines the items of an array into one value',
  };

  const OP_TEXT = {
    Add: '+', Subtract: '-', Multiply: '*', Divide: '/', Modulo: '%', Equal: '=', NotEqual: '!=',
    LessThan: '<', LessThanOrEqual: '<=', GreaterThan: '>', GreaterThanOrEqual: '>=', And: 'and', Or: 'or',
    Concatenate: '&', Range: '..', In: 'in', ColonEqual: ':=', FocusBind: '@', IndexBind: '#', Map: '.',
    Filter: '[', KeepArray: '[', Coalesce: '??', Default: '?:', ChainPipe: '~>',
  };
  const OP_NOTE = {
    Add: 'adds two numbers', Subtract: 'subtracts the right number from the left', Multiply: 'multiplies two numbers',
    Divide: 'divides the left number by the right', Modulo: 'the remainder of dividing the left number by the right',
    Equal: 'true when both sides are equal', NotEqual: 'true when the sides differ', LessThan: 'true when the left side is smaller',
    LessThanOrEqual: 'true when the left side is smaller or equal', GreaterThan: 'true when the left side is larger',
    GreaterThanOrEqual: 'true when the left side is larger or equal', And: 'true when both sides are true',
    Or: 'true when either side is true', Concatenate: 'joins both sides as strings', Range: 'an array of the integers from left to right',
    In: 'true when the left value is in the right array', Coalesce: 'the left value, or the right one if the left has no value',
    Default: 'the left value, or the right one if the left is falsy',
  };

  /* ---------- tree helpers ---------- */

  const tagOf = (node) => (typeof node === 'string' ? node : Object.keys(node)[0]);
  const bodyOf = (node) => (typeof node === 'string' ? null : node[tagOf(node)]);

  /* Children in source order, with the operator token text expected
   * between them (so a Binary's operator can be matched too). */
  function parts(node) {
    const tag = tagOf(node);
    const b = bodyOf(node);
    switch (tag) {
      case 'Binary': {
        if (b.op === 'KeepArray') return [b.lhs, { op: '[' }];
        return [b.lhs, { op: OP_TEXT[b.op] }, b.rhs];
      }
      case 'Unary': return [{ op: b.op === 'Negate' ? '-' : 'not' }, b.operand];
      case 'Path': return b.steps.map((s) => s.node);
      case 'Function': return [{ leaf: 'function', name: b.name, builtin: b.is_builtin }, ...b.args];
      case 'Call': return [b.procedure, ...b.args];
      case 'Lambda': return [{ leaf: 'keyword' }, ...b.params.map((p) => ({ leaf: 'param', name: p })), b.body];
      case 'Array': case 'Block': case 'ArrayGroup': return b;
      // Its `<<`/`«` and `>>`/`»` delimiters bracket the parts.
      case 'Template': return [{ leaf: 'template' }, ...b, { leaf: 'template' }];
      case 'Object': return b.flat();
      case 'ObjectTransform': return [b.input, ...b.pattern.flat()];
      case 'Conditional': return [b.condition, { op: '?' }, b.then_branch, ...(b.else_branch ? [{ op: ':' }, b.else_branch] : [])];
      case 'Sort': return [b.input, { op: '^' }, ...b.terms.map((t) => t[0])];
      case 'Transform': return [{ op: '|' }, b.location, { op: '|' }, b.update, ...(b.delete ? [b.delete] : [])];
      case 'FunctionApplication': return [b];
      default: return [];
    }
  }

  const isNode = (p) => p && !(p.op !== undefined || p.leaf !== undefined);

  /* ---------- spans ---------- */

  function computeSpans(ast, tokens, source) {
    const text = (t) => source.slice(t.start, t.end);
    const match = new Array(tokens.length).fill(-1);
    const stack = [];
    tokens.forEach((t, i) => {
      const c = text(t);
      if (t.kind !== 'bracket') return;
      if ('([{'.includes(c)) stack.push(i);
      else if (stack.length) { const j = stack.pop(); match[i] = j; match[j] = i; }
    });

    let cursor = 0;
    const spans = new Map();
    const find = (pred) => {
      for (let i = cursor; i < tokens.length; i++) {
        if (pred(tokens[i], text(tokens[i]), i)) { cursor = i + 1; return i; }
      }
      return -1;
    };
    const unquote = (s) => (s.startsWith('`') ? s.slice(1, -1) : s);

    function leafToken(node) {
      const tag = tagOf(node);
      const b = bodyOf(node);
      switch (tag) {
        case 'Name': return find((t, s) => t.kind === 'name' && unquote(s) === b);
        case 'String': return find((t) => t.kind === 'string');
        case 'Number': return find((t) => t.kind === 'number');
        case 'Boolean': case 'Null': case 'Undefined': return find((t) => t.kind === 'literal');
        case 'Regex': return find((t) => t.kind === 'regex');
        case 'Variable': return find((t, s) => t.kind === 'variable' && s === `$${b}`);
        case 'ParentVariable': return find((t, s) => t.kind === 'variable' && s === `$$${b}`);
        case 'Wildcard': return find((t, s) => s === '*');
        case 'Descendant': return find((t, s) => s === '**');
        case 'Parent': return find((t, s) => s === '%');
        case 'Placeholder': return find((t, s) => s === '?');
        // An empty constructor or block: its opening bracket (the closer
        // is taken in below).
        case 'Array': return find((t, s, i) => s === '[' && match[i] === i + 1);
        case 'Object': return find((t, s, i) => s === '{' && match[i] === i + 1);
        case 'Block': return find((t, s, i) => s === '(' && match[i] === i + 1);
        default: return -1;
      }
    }

    // Returns [first, last] token indices covered, or null.
    function walk(node) {
      let first = Infinity;
      let last = -1;
      const take = (i) => { if (i >= 0) { first = Math.min(first, i); last = Math.max(last, i); } };
      const kids = parts(node);
      if (!kids.length) take(leafToken(node));
      for (const p of kids) {
        if (isNode(p)) {
          const r = walk(p);
          if (r) { take(r[0]); take(r[1]); }
        } else if (p.op !== undefined) {
          take(find((t, s) => s === p.op));
        } else if (p.leaf === 'function') {
          const i = find((t, s) => (p.builtin ? s === `$${p.name}` : unquote(s) === p.name));
          take(i);
          // Its argument list, even when empty: `$now()`.
          if (i >= 0 && match[i + 1] > i + 1) take(match[i + 1]);
        } else if (p.leaf === 'template') {
          take(find((t) => t.kind === 'template'));
        } else if (p.leaf === 'keyword') {
          take(find((t) => t.kind === 'keyword'));
        } else if (p.leaf === 'param') {
          take(find((t, s) => s === `$${p.name}`));
        }
      }
      if (last < 0) return null;
      // Take in the closers of brackets opened inside the node...
      let changed = true;
      while (changed) {
        changed = false;
        for (let i = first; i <= last; i++) {
          const j = match[i];
          if (j > last) { last = j; changed = true; }
          if (j >= 0 && j < first) { first = j; changed = true; }
        }
      }
      // ...and the opener of a constructor or block that starts the node.
      const tag = tagOf(node);
      const opener = { Array: '[', Object: '{', Block: '(', ArrayGroup: '[' }[tag];
      // (An empty one already starts at its own opener.)
      if (opener && kids.length && first > 0 && text(tokens[first - 1]) === opener) {
        const j = match[first - 1];
        if (j >= last) { first -= 1; last = j; }
      }
      if (last >= cursor) cursor = last + 1;
      spans.set(node, { start: tokens[first].start, end: tokens[last].end });
      return [first, last];
    }

    walk(ast);
    return spans;
  }

  /* ---------- notes ---------- */

  const code = (s) => `\`${s}\``;

  function note(node) {
    const tag = tagOf(node);
    const b = bodyOf(node);
    switch (tag) {
      case 'Name': return { kind: 'field', text: `the value of field ${code(b)} in each input item` };
      case 'String': return { kind: 'string', text: `the string ${JSON.stringify(b)}` };
      case 'Number': return { kind: 'number', text: `the number ${b}` };
      case 'Boolean': return { kind: 'literal', text: `the Boolean ${b}` };
      case 'Null': return { kind: 'literal', text: 'JSON null' };
      case 'Undefined': return { kind: 'literal', text: 'no value (undefined)' };
      case 'Regex': return { kind: 'regex', text: `the regular expression /${b.pattern}/${b.flags}` };
      case 'Variable':
        return b === '' ? { kind: 'variable', text: 'the context item (the value currently being processed)' }
          : { kind: 'variable', text: `the variable ${code('$' + b)}` };
      case 'ParentVariable': return { kind: 'variable', text: b === '' ? 'the root of the input document' : `the variable ${code('$$' + b)}` };
      case 'Wildcard': return { kind: 'path', text: 'the values of every field of each item' };
      case 'Descendant': return { kind: 'path', text: 'every value at any depth below each item' };
      case 'Parent': return { kind: 'path', text: 'the parent of the current item' };
      case 'Placeholder': return { kind: 'function', text: 'a placeholder: this call makes a new function that takes the missing argument (partial application)' };
      case 'Path': return { kind: 'path', text: 'a path step' };
      case 'Unary': return { kind: 'operator', text: b.op === 'Negate' ? 'the negative of the operand' : 'logical not' };
      case 'Binary': {
        switch (b.op) {
          case 'Map': return { kind: 'path', text: 'a path: each step is evaluated against every result of the step before it' };
          case 'Filter': return { kind: 'filter', text: 'keeps the items for which the predicate in [ ] is true (a number selects by position)' };
          case 'KeepArray': return { kind: 'filter', text: 'always returns an array, even for a single match' };
          case 'ChainPipe': return { kind: 'function', text: 'passes the left value as the first argument of the function on the right' };
          case 'ColonEqual': return { kind: 'variable', text: `binds ${code(unparseName(b.lhs))} to the value on the right` };
          case 'FocusBind': return { kind: 'variable', text: 'binds each item of the step to a variable' };
          case 'IndexBind': return { kind: 'variable', text: 'binds the position of each item to a variable' };
          default: return { kind: 'operator', text: OP_NOTE[b.op] || b.op };
        }
      }
      case 'Function': {
        // `$name(...)` parses the same whether `$name` is built in or bound
        // in the expression; only the unbound ones are the built-ins.
        const builtin = b.is_builtin && !userBound.has(b.name);
        const doc = builtin ? FN_DOC[b.name] : null;
        const summary = builtin && FN_SUMMARY[b.name];
        return {
          kind: 'function',
          text: summary ? `${code('$' + b.name)}: ${summary}` : `calls ${code((b.is_builtin ? '$' : '') + b.name)}`,
          doc,
        };
      }
      case 'Call': return { kind: 'function', text: 'calls the function the expression evaluates to' };
      case 'Lambda': return { kind: 'function', text: `a function of ${b.params.length ? b.params.map((p) => code('$' + p)).join(', ') : 'no arguments'}${b.signature ? ` with signature ${code(b.signature)}` : ''}` };
      case 'Array': return { kind: 'constructor', text: `an array of ${b.length} item${b.length === 1 ? '' : 's'}` };
      case 'Object': return { kind: 'constructor', text: `an object with ${b.length} field${b.length === 1 ? '' : 's'}` };
      case 'ObjectTransform': return { kind: 'group', text: 'groups the items on the left by each key expression into one object, evaluating each value over its group' };
      case 'Block': return { kind: 'block', text: 'evaluates each expression in turn, in its own variable scope; the last one is the result' };
      case 'Template': return { kind: 'string', text: 'a template string' };
      case 'Conditional': return { kind: 'operator', text: 'if the condition is true, the first branch, otherwise the second' };
      case 'Sort': return { kind: 'sort', text: 'sorts the items by the terms in ^( ) (< ascending, > descending)' };
      case 'Transform': return { kind: 'function', text: 'a transform: copies its input, updating (and deleting from) the matched objects' };
      case 'ArrayGroup': return { kind: 'constructor', text: 'an array constructor in a path, keeping the results grouped' };
      default: return { kind: 'other', text: tag };
    }
  }

  function unparseName(node) {
    return tagOf(node) === 'Variable' ? `$${bodyOf(node)}` : '…';
  }

  /* Flatten `a.b.c` (left-nested Map nodes) into one path row. */
  function children(node) {
    const tag = tagOf(node);
    const b = bodyOf(node);
    if (tag === 'Binary' && b.op === 'Map') {
      const steps = [];
      let n = node;
      while (tagOf(n) === 'Binary' && bodyOf(n).op === 'Map') { steps.unshift(bodyOf(n).rhs); n = bodyOf(n).lhs; }
      steps.unshift(n);
      return steps;
    }
    if (tag === 'Path' && b.steps.length === 1) return [];
    return parts(node).filter(isNode);
  }

  /* A row per node; a single-step Path shows as its step. */
  function build(node, spans) {
    if (tagOf(node) === 'Path' && bodyOf(node).steps.length === 1) {
      const step = bodyOf(node).steps[0].node;
      const row = build(step, spans);
      return { ...row, span: spans.get(node) || row.span };
    }
    return { node, ...note(node), span: spans.get(node) || null, children: children(node).map((c) => build(c, spans)) };
  }

  /* Names the expression binds itself: `$x := ...` and lambda parameters.
   * Scope is ignored on purpose: a name bound anywhere loses its built-in
   * note everywhere, which can only under-describe a call, never mislabel one. */
  let userBound = new Set();
  function boundNames(node, out = new Set()) {
    if (!node || typeof node !== 'object') return out;
    const tag = tagOf(node);
    const b = bodyOf(node);
    if (tag === 'Binary' && b.op === 'ColonEqual' && tagOf(b.lhs) === 'Variable') out.add(bodyOf(b.lhs));
    if (tag === 'Lambda') b.params.forEach((p) => out.add(p));
    for (const p of parts(node)) if (isNode(p)) boundNames(p, out);
    return out;
  }

  function explain(analysis, source) {
    if (!analysis.ast) return null;
    userBound = boundNames(analysis.ast);
    const spans = computeSpans(analysis.ast, analysis.tokens, source);
    return build(analysis.ast, spans);
  }

  return { explain, computeSpans, docsFor: (name) => FN_DOC[name] || null };
})();

if (typeof module !== 'undefined') module.exports = Explain;
