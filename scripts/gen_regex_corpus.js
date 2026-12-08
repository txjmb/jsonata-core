// Generates the regex differential corpus (issues #337 and #341).
//
// jsonata-js hands a regex literal to JavaScript's `new RegExp(pattern,
// flags)`, so its regex dialect is ECMAScript's without the `u` flag,
// Annex B included. This engine translates that dialect for the `regex` and
// `fancy-regex` crates (src/js_regex.rs). The corpus records what jsonata-js
// returns for each expression, and tests/regex_differential_test.rs checks
// both engines against it.
//
// Each case's `result` is the JSON text of the result, "undefined", or
// {"error": true} when jsonata-js throws.
//
// Usage: node scripts/gen_regex_corpus.js
// Writes: tests/fixtures/regex_differential.json

const fs = require('fs');
const path = require('path');
const jsonata = require(path.join(__dirname, '..', 'tests', 'jsonata-js', 'src', 'jsonata.js'));
const refVersion = require(path.join(__dirname, '..', 'tests', 'jsonata-js', 'package.json')).version;

const EXPRESSIONS = [
  // Look-ahead, look-behind and backreferences (#337)
  "$replace(\"price: 100 USD\", /\\d+(?= USD)/, \"X\")",
  "$replace(\"aa bb cd\", /(\\w)\\1/, \"<$1>\")",
  "$replace(\"\u00e91\", /(?<=\\w)\\d/, \"X\")",
  "$match(\"foobar foobaz\", /foo(?!bar)\\w+/).match",
  "$contains(\"ab\", /(?<=a)b/)",
  // `[]` and `[^]`, also next to look-around
  "$match(\"ab\", /(?=b)[]/)",
  "$match(\"ab\", /a[^](?=b)/).match",
  "$contains(\"Over 2.5\", /^[]*-[]/)",
  "$contains(\"a\\nb\", /a[^]b/)",
  "$split(\"a\\nb\", /[^]/)",
  // Quantified look-ahead, unset groups, negated classes
  "$contains(\"K\", /k(?=$)/i)",
  "$match(\"b\", /(a)?\\1b/).match",
  "$contains(\"\u00e9\", /[^\\W](?=)/)",
  "$contains(\"a\", /a(?=)+/)",
  "$contains(\"a\", /a(?=b)*/)",
  "$match(\"ab\", /a(?=(b))?/).groups",
  "$match(\"ab\", /a(?=(b))+/).groups",
  // Syntax the Rust crates read differently (`\K`, `\h`, `{,n}`, `(?>`, `&&`, `-` after a class)
  "$replace(\"ab\", /(?<=\\Ka)b|a/, \"X\")",
  "$contains(\"a\", /\\h/)",
  "$match(\"a{,2}\", /a{,2}/).match",
  "$contains(\"aab\", /(?>a+)b/)",
  "$match(\"a-b.c@x\", /[\\w-.]+(?=@)/).match",
  "$contains(\"{|}\", /[\\w-~]+/)",
  "$contains(\"a&b\", /^[a&&b]+$/)",
  "$contains(\"a&bc\", /[a&&b]+(?=c)/)",
  // Line terminators and `$split` (#341)
  "$contains(\"a\\rbb\", /a.bb/)",
  "$contains(\"a\u2028b\", /a.b/)",
  "$match(\"a\\rb\", /^b/m).match",
  "$match(\"a\\rb\", /a$/m).match",
  "$match(\"a\u2028b\", /^b/m).match",
  "$match(\"a\u2028b\", /^b(?=)/m).match",
  "$split(\"abc\", /x*/)",
  "$split(\"a1b2c\", /(?<=\\d)/)",
  "$split(\"a,b,,c\", /,/)",
  "$split(\"a,b,,c\", /,/, 2)",
  "$split(\"a,b,,c\", /,/, 0)",
  "$split(\"abc\", /z/)",
  "$split(\",a,\", /,/)",
  // Annex B legacy syntax and escapes
  "$match(\"\\u0001\", /\\cA/).match",
  "$match(\"\\\\c\", /\\c/).match",
  "$match(\"x\\\\c1\", /[\\c1]/).match",
  "$contains(\"\\u0000\", /\\0/)",
  "$contains(\"8\", /\\8/)",
  "$contains(\"\\u0001\", /\\1/)",
  "$contains(\"\\n\", /\\12/)",
  "$contains(\"a\\u0001\", /(a)\\1/)",
  "$contains(\"aa\", /(a)\\1/)",
  "$contains(\"q\", /\\q/)",
  "$contains(\"K\", /\\K/)",
  "$contains(\"p{L}\", /\\p{L}/)",
  "$contains(\"a\", /\\p{L}/)",
  "$contains(\"uu\", /\\u{2}/)",
  "$contains(\"x\", /\\x/)",
  "$contains(\"\u00e9\", /\\xe9/)",
  "$contains(\"\u00e9\", /\u00e9/)",
  "$contains(\"}\", /}/)",
  "$contains(\"]\", /]/)",
  "$contains(\"a{\", /a{/)",
  "$contains(\"a{1\", /a{1/)",
  "$contains(\"a{1,\", /a{1,/)",
  "$contains(\"aa\", /a{2}/)",
  "$contains(\"aa\", /a{2,1}/)",
  "$contains(\"\\b\", /[\\b]/)",
  "$contains(\"B\", /[\\B]/)",
  "$contains(\"-\", /[a\\-z]/)",
  "$contains(\"-\", /[a-]/)",
  "$contains(\"-\", /[-a]/)",
  "$contains(\"b\", /[a-c]/)",
  "$contains(\"b\", /[c-a]/)",
  "$contains(\"[\", /[[]/)",
  "$contains(\"[]\", /[[]]/)",
  "$contains(\"~\", /[a~~b]/)",
  "$contains(\"^\", /[\\^]/)",
  "$contains(\"a\", /[^\\d]/)",
  "$contains(\"5\", /[\\D]/)",
  "$contains(\"\u00e9\", /[\\W]/)",
  "$contains(\" \", /[\\S]/)",
  "$contains(\"\u00a0\", /\\s/)",
  "$contains(\"\ufeff\", /\\s/)",
  // Patterns JavaScript rejects
  "$contains(\"aa\", /a++/)",
  "$contains(\"a\", /(?i)a/)",
  "$contains(\"a\", /a**/)",
  "$contains(\"a\", /a*?/)",
  "$contains(\"a\", /a*??/)",
  "$contains(\"a\", /*a/)",
  "$contains(\"a\", /a{1}{2}/)",
  "$contains(\"a\", /^*/)",
  "$contains(\"a\", /\\b+/)",
  "$contains(\"a\", /(?<=a)*/)",
  "$contains(\"a\", /(a/)",
  "$contains(\"a\", /a)/)",
  "$contains(\"a\", /[a/)",
  "$contains(\"a\", /(?P<x>a)/)",
  "$contains(\"a\", /(?<1x>a)/)",
  "$contains(\"aa\", /(?<x>a)(?<x>a)/)",
  "$contains(\"a\", /a\\/)",
  "$contains(\"a\", /{1}/)",
  "$contains(\"a\", /a|*/)",
  // Named groups
  "$match(\"aa\", /(?<x>a)\\k<x>/).groups",
  "$contains(\"k<x>\", /\\k<x>/)",
  "$contains(\"a\", /(?<x>a)\\k<y>/)",
  "$match(\"2024-05\", /(?<y>\\d+)-(?<m>\\d+)/).groups",
  // Backreference edge cases
  "$match(\"aba\", /(a)b\\1/).match",
  "$match(\"abA\", /(a)b\\1/i).match",
  "$match(\"xb\", /(a)?\\1b/).match",
  "$match(\"ab\", /\\1(a)b/).match",
  "$match(\"aab\", /(a\\1)+b/).match",
  "$match(\"abab\", /(?:(a)|b)\\1/).match",
  // Case-insensitive folding
  "$contains(\"\u017f\", /s/i)",
  "$contains(\"\u017f1\", /s(?=1)/i)",
  "$contains(\"K\", /k/i)",
  "$contains(\"K1\", /k(?=1)/i)",
  "$contains(\"\u017f\", /\\w/i)",
  "$contains(\"\u017f1\", /\\w(?=1)/i)",
  "$contains(\"\u017f1\", /[a-z](?=1)/i)",
  "$contains(\"\u017f\", /[a-z]/i)",
  "$match(\"Stra\u00dfe\", /STRASSE/i)",
  // Astral characters (UTF-16 code units in JavaScript)
  "$match(\"\ud83d\ude00\", /./).match",
  "$match(\"a\ud83d\ude00b\", /a.b/).match",
  "$match(\"\ud83d\ude00\", /\ud83d\ude00/).match",
  "$contains(\"\ud83d\ude00\", /^[\\u0000-\uffff]$/)",
  "$contains(\"\ud83d\ude00\", /^[\\s\\S]$/)",
  "$contains(\"\ud83d\ude00\", /^..$/)",
  // Word boundaries
  "$match(\"\u00e91 x\", /\\b\\d/).match",
  "$match(\"caf\u00e9\", /\\w+\\b/).match",
  "$match(\"ab cd\", /\\b(?=c)\\w+/).match",
  // Positions and replacement through the backtracking engine
  "$replace(\"a1b2\", /(?<=[a-z])\\d/, \"#\")",
  "$match(\"x1 y2\", /(?<=\\s)\\w\\d/)",
  "$replace(\"aaa\", /a(?=a)/, \"b\")",
  "$replace(\"abc\", /(?=b)/, \"-\")",
  "$match(\"abc\", /(?=b)/)",
  // Flags and anchors through the backtracking engine
  "$match(\"a\\nb\\nc\", /^\\w(?=\\n|$)/m).match",
  "$match(\"a\\r\\nb\", /a$(?=\\r)/m).match",
  "$match(\"ab\\nab\", /b$(?<=b)/).match",
  "$match(\"AB ab\", /(?<=a)b/i).match",
  "$contains(\"\u00e9a\", /[\\W](?=a)/)",
  "$contains(\"\u00a0a\", /\\s(?=a)/)",
  "$contains(\"\u00a0a\", /[^\\S](?=a)/)",
  "$match(\"aaa\", /a+?(?=a)/).match",
  "$match(\"<a><b>\", /<.*?>(?=<)/).match",
  "$match(\"\u0041\", /\\101/).match",
  "$contains(\"\u00ff\", /\\377/)",
  "$contains(\" 0\", /\\400/)",
  "$contains(\"\u001f\", /[\\c_]/)",
  "$split(\"a1b2c3\", /\\d/, 2)",
  "$split(\"abc\", /(?=b)/)",
  "$split(\"abc\", /(?=b)/, 1)",
  "$split(\"a b  c\", / +/)",
  "$replace(\"2024-05-06\", /(\\d+)-(\\d+)-(\\d+)/, \"$3/$2/$1\")",
  "$replace(\"aXbX\", /X(?!$)/, \"-\")",
  "$match(\"abcabc\", /(?<x>b)c/).index",
  // Found in code review
  "$contains(\"\u212a\", /(?=x)?\\113/i)",
  "$contains(\"\u212a\", /\\113/i)",
  "$contains(\"k\", /(?<n>a)|[\\k]/)",
  "$contains(\"aa\", /(?<\\u0061>a)\\k<a>/)",
  "$contains(\"aa\", /(?<\\u{61}>a)\\k<a>/)",
  "$contains(\"aa\", /(?<\\u{61>a)/)",
  "$match(\"ab\", /(?<=\\1(a))b/).match",
  "$contains(\"\ud83d\ude03\", /[\ud83d\ude00-\ud83d\ude0f]/)",
  "$split(\"a,b,c\", /(,)/)",
  "$contains(\"\uffff\", /[\ud83d\ude00-\uffff]/)",
  "$contains(\"b\", /[a-\ud83d\ude00]/)",
  "$contains(\"\ud83d\ude03\", /[\ud83d\ude00-\uffff]/)",
  "$contains(\"\ud83c\ude00\", /[\ud83d\ude00-\uffff]/)",
  "$contains(\"\ud83d\ude03\", /[a-\ud83d\ude00]/)",
  "$contains(\"\ud83d\ude03\", /[\\ud83d]/)",
  "$contains(\"\ud83d\ude03\", /[^\\ud83d]/)",
  "$contains(\"\ud83d\ude03\", /[\\ud83d\\ude00]/)",
  "$contains(\"\ud83d\ude03\", /\\ud83d/)",
  "$match(\"\ud83d\ude03\", /[\\ud83d]/).match",
  "$replace(\"\ud83d\ude03\", /[\\ud83d]/, \"x\")",
  "$contains(\"\ud83d\ude00\", /[^\\u0000-\\uFFFF]/)",
  "$contains(\"\ud83d\ude00\", /^[^\\ud800-\\udfff]+$/)",
  "$contains(\"\ud83d\ude03x\", /[\ud83d\ude00]x/)",
  "$contains(\"\ud83d\ude03x\", /\\ud83dx/)",
  "$contains(\"\ud83d\ude03\", /^\\ud83d$/)",
  "$contains(\"\ud83d\ude00\", /^[\\ud800-\\udfff]+$/)",
  "$contains(\"\ud83d\ude00\", /^[\\ud800-\\udfff]$/)",
  "$contains(\"\ud83d\ude00\", /^[\ud83d\ude00]$/)",
  "$contains(\"\ud83d\ude00\", /^[^\ud83d\ude03]$/)",
  "$contains(\"\ud83d\ude03\", /[\\uD83C-\\uDBFF\\uDC00-\\uDFFF]/)",
  "$contains(\"\ud83d\ude03\", /[\\ude03\\ud83d]/)",
  "$contains(\"\ud83d\ude03\", /[\\ud83d\\ude00-\\ude4f]/)",
  "$contains(\"\ud83d\ude03\", /[^\ud83d\ude00]/)",
  "$replace(\"a\ud83d\ude03b\", /[^\ud83d\ude00]/, \"x\")",
  "$contains(\"\ud83d\ude03\", /\\ud83d[\\ude00-\\ude4f]/)",
  "$match(\"a\ud83d\ude03\ud83c\udf89b\", /\\ud83d[\\ude00-\\ude4f]/).match",
  "$match(\"a\ud83d\ude03b\", /[\\uD800-\\uDBFF][\\uDC00-\\uDFFF]/).match",
  "$replace(\"a\ud83d\ude03b\ud83c\udf89\", /[\\uD800-\\uDBFF][\\uDC00-\\uDFFF]/, \"\")",
  "$replace(\"a\ud83d\ude03b\", /[\\uD800-\\uDFFF]/, \"\")",
  "$match(\"a\ud83d\ude03b\", /(?:[\\uD800-\\uDBFF][\\uDC00-\\uDFFF])+/).match",
  "$contains(\"\ud83d\ude03\", /^[^\\ude03]$/)",
  "$contains(\"x\", /[]\\uDC00/)",
  "$contains(\"x\", /[][\\uDC00-\\uDFFF]x/)",
  "$contains(\"\ud83d\ude03\", /[\\uD800-\\uDBFF][\\uDC00-\\uDFFF]+/)",
  "$contains(\"\ud83d\ude03\", /[\\uD800-\\uDBFF][\\uDC00-\\uDFFF]{1}/)",
  "$contains(\"\ud83d\ude03\", /\\uD83D[\\uDE00-\\uDE4F]{1,2}/)",
  "$contains(\"\ud83d\ude03\", /[\\uD800-\\uDBFF]+[\\uDC00-\\uDFFF]/)",
  "$contains(\"\ud83c\ude00\", /[\\uD83D]*[\\uDE00]/)",
  "$contains(\"\ud83d\ude03\", /\\uD83D[\\uDE00]?/)",
  "$contains(\"\ud83d\ude03\", /\\uD83D[\\uDE00]?$/)",
  "$match(\"a\ud83d\ude03\ud83d\ude00b\", /(?:\\uD83D[\\uDE00-\\uDE4F])+/).match",
  "$contains(\"\ud83d\ude03\", /[\\uDE00-\\uDE4F]/)",
  "$contains(\"\ud83d\ude03\", /[\\uDC00-\\uDFFE]/)",
  "$contains(\"\ud83d\ude03\", /\\uD83D[^\\uDE03]/)",
  "$contains(\"\ud83d\ude00\", /\\uD83D[^\\uDE03]/)",
  "$contains(\"\ud83d\ude03\", /(?:\\uD83D)[\\uDE00-\\uDE4F]/)",
  "$contains(\"\ud83d\ude03\", /.[\\uDC00-\\uDFFF]/)",
  "$contains(\"x\", /\\uD83D?[\\uDE00]?/)",
  "$replace(\"ab\", /\\uD83D*[\\uDE00]*/, \"-\")",
  "$contains(\"\ud83d\ude03\", /\\uD83D{2}[\\uDE03]/)",
  "$contains(\"\ud83d\ude03\", /\\uD83D[\\uDE03]{2}/)",
  "$contains(\"\ud83d\ude03\", /\\uD83D[^\\D]/)",
  "$contains(\"\ud83d\ude03\", /\\uD83D[^\\W]/)",
  "$contains(\"\ud83d\ude03\", /[\\uDC00\\uDC02\\uDC04\\uDC06\\uDC08\\uDC0A\\uDC0C\\uDC0E\\uDC10]/)",
  "$contains(\"\ud83d\ude03\", /[^\\uD800-\\uDBFF\\uDC00\\uDC02\\uDC04\\uDC06\\uDC08\\uDC0A\\uDC0C\\uDC0E\\uDC10]/)",
  "$match(\"\ud83d\ude03x\", /\\uD83D[\\uDE03]??(.)/).groups",
  "$match(\"\ud83d\ude03x\", /\\uD83D[\\uDE03]+?x/).match",
  "$contains(\"aaa\", /a{0,1000000}/)",
  "$contains(\"aaa\", /a{0,4294967296}/)",
  "$contains(\"aa\", /(?<\\u{+61}>a)\\k<a>/)",
  "$contains(\"aa\", /(?<\\uD835\\u{DC00}>a)/)",
  "$contains(\"aa\", /(?<\\uD835\\uDC00>a)\\k<\\uD835\\uDC00>/)",
];

async function main() {
  const cases = [];
  for (const expression of EXPRESSIONS) {
    let result;
    try {
      const value = await jsonata(expression).evaluate({});
      result = value === undefined ? 'undefined' : JSON.stringify(value);
    } catch (e) {
      result = { error: true };
    }
    cases.push({ expression, result });
  }
  const out = {
    _comment: 'GENERATED by scripts/gen_regex_corpus.js -- do not edit by hand.',
    reference: `jsonata-js ${refVersion} (tests/jsonata-js submodule)`,
    cases,
  };
  const file = path.join(__dirname, '..', 'tests', 'fixtures', 'regex_differential.json');
  fs.writeFileSync(file, JSON.stringify(out, null, 1) + '\n');
  console.log(`wrote ${cases.length} cases to ${path.relative(process.cwd(), file)}`);
}

main();
