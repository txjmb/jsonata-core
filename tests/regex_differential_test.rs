//! Regex differential test (issues #337 and #341).
//!
//! jsonata-js regexes are JavaScript `RegExp`s without the `u` flag. The
//! fixture records what jsonata-js returns for each corpus expression; this
//! test checks the compiled engine and the tree-walker against it.
//!
//! Regenerate the fixture with `node scripts/gen_regex_corpus.js`.

use jsonata_core::evaluator::{Evaluator, EvaluatorError};
use jsonata_core::parser::parse;
use jsonata_core::value::JValue;
use jsonata_core::Expression;
use serde_json::Value;

mod common;
use common::norm;

/// Cases that still differ from jsonata-js, with the reason. The list must
/// stay exact: a case that starts matching has to be removed from it.
const KNOWN_DIVERGENCES: &[(&str, &str)] = &[
    (
        r#"$match("a b", /^b/m).match"#,
        "on the linear engine `^` and `$` under `m` do not treat U+2028 and U+2029 as line breaks",
    ),
    (
        r#"$match("aab", /(a\1)+b/).match"#,
        "a group in a repeated group keeps its previous iteration's text, where JavaScript clears it",
    ),
    (
        r#"$match("ab", /(?<=\1(a))b/).match"#,
        "JavaScript reads a look-behind right to left, so a group to the right of its backreference is set first",
    ),
    (
        r#"$match("😀", /./).match"#,
        "JavaScript matches UTF-16 code units, so `.` takes half of an astral character",
    ),
    (
        r#"$match("a😀b", /a.b/).match"#,
        "JavaScript matches UTF-16 code units, so `.` takes half of an astral character",
    ),
    (
        r#"$contains("😀", /^[\u0000-￿]$/)"#,
        "JavaScript matches UTF-16 code units, so a class takes half of an astral character",
    ),
    (
        r#"$contains("😀", /^[\s\S]$/)"#,
        "JavaScript matches UTF-16 code units, so a class takes half of an astral character",
    ),
    (
        "$contains(\"🈀\", /[😀-\u{ffff}]/)",
        "JavaScript matches UTF-16 code units, so a class with a low surrogate matches the second half of an astral character",
    ),
    (
        r#"$match("😃", /[\ud83d]/).match"#,
        "JavaScript matches UTF-16 code units, so a high surrogate matches the first half of an astral character",
    ),
    (
        r#"$replace("😃", /[\ud83d]/, "x")"#,
        "JavaScript matches UTF-16 code units, so a high surrogate matches the first half of an astral character",
    ),
    (
        r#"$contains("aaa", /a{0,1000000}/)"#,
        "the Rust crates refuse a pattern that compiles too large",
    ),
    (
        r#"$contains("aaa", /a{0,4294967296}/)"#,
        "the Rust crates refuse a pattern that compiles too large",
    ),
    (
        r#"$contains("😀", /^..$/)"#,
        "JavaScript matches UTF-16 code units, so `.` takes half of an astral character",
    ),
];

/// The result as the fixture records it: JSON text, "undefined", or an
/// error.
fn show(result: Result<JValue, EvaluatorError>) -> Value {
    match result {
        Ok(JValue::Undefined) => Value::String("undefined".to_string()),
        Ok(value) => Value::String(value.to_json_string().unwrap()),
        Err(_) => serde_json::json!({"error": true}),
    }
}

/// Whether `actual` is what the fixture expects, comparing JSON by value.
fn same(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::String(a), Value::String(e)) => {
            match (
                serde_json::from_str::<Value>(a),
                serde_json::from_str::<Value>(e),
            ) {
                (Ok(a), Ok(e)) => norm(&a) == norm(&e),
                _ => a == e,
            }
        }
        _ => actual == expected,
    }
}

#[test]
fn regexes_match_jsonata_js() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/regex_differential.json")).unwrap();
    let data = JValue::from(serde_json::json!({}));
    let mut failures = Vec::new();
    let mut diverging = Vec::new();

    for case in fixture["cases"].as_array().unwrap() {
        let src = case["expression"].as_str().unwrap();
        let expected = &case["result"];
        let compiled = match Expression::compile(src) {
            Ok(expr) => show(expr.evaluate(&data)),
            Err(_) => serde_json::json!({"error": true}),
        };
        let tree = match parse(src) {
            Ok(ast) => show(Evaluator::new().evaluate(&ast, &data)),
            Err(_) => serde_json::json!({"error": true}),
        };
        let mut differs = false;
        for (engine, actual) in [("compiled", compiled), ("tree", tree)] {
            if !same(&actual, expected) {
                differs = true;
                if !KNOWN_DIVERGENCES.iter().any(|(e, _)| *e == src) {
                    failures.push(format!(
                        "{engine}: {src}\n  expected {expected}\n  got      {actual}"
                    ));
                }
            }
        }
        if differs {
            diverging.push(src);
        }
    }

    assert!(
        failures.is_empty(),
        "{} regex case(s) differ from jsonata-js:\n{}",
        failures.len(),
        failures.join("\n")
    );
    let stale: Vec<_> = KNOWN_DIVERGENCES
        .iter()
        .filter(|(e, _)| !diverging.contains(e))
        .map(|(e, _)| *e)
        .collect();
    assert!(
        stale.is_empty(),
        "known divergences that now match jsonata-js; remove them: {stale:?}"
    );
}

/// The backtracking limit counts a whole search, so an ordinary pattern
/// failed on a long string. Each start position now gets the full limit.
#[test]
fn backtracking_limit_does_not_trip_on_long_input() {
    let long = "lorem ipsum dolor sit amet ".repeat(20_000) + "the the end";
    let data = JValue::from(serde_json::json!({ "s": long, "a": "a".repeat(1000) }));
    for (src, expected) in [
        // jsonata-js: 1 and false.
        (r#"$count($match(s, /\b(\w+) \1\b/))"#, "1"),
        (r#"$contains(a, /(?:(?!END).)*END/)"#, "false"),
    ] {
        let result = Expression::compile(src).unwrap().evaluate(&data).unwrap();
        assert_eq!(result.to_json_string().unwrap(), expected, "{src}");
    }
}

/// A pattern that runs away at one position is still stopped, with an error,
/// where JavaScript would hang.
#[test]
fn runaway_pattern_is_an_error() {
    let data = JValue::from(serde_json::json!({ "x": "x".repeat(30) }));
    let src = r#"$contains(x, /(?=(x+x+)+y)\1/)"#;
    let result = Expression::compile(src).unwrap().evaluate(&data);
    assert!(result.is_err(), "{result:?}");
}

/// fancy-regex keeps at most a million positions to backtrack to, so a
/// repetition that long through look-around is an error, not a crash.
/// jsonata-js returns `true` (see docs/compatibility.md).
#[test]
fn very_long_backtracking_repetition_is_an_error() {
    let data = JValue::from(serde_json::json!({ "s": "a".repeat(1_500_000) + "END" }));
    let src = r#"$contains(s, /^(?:(?!END).)*END/)"#;
    let result = Expression::compile(src).unwrap().evaluate(&data);
    assert!(result.is_err(), "{result:?}");
}
