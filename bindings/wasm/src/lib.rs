//! WebAssembly bindings for jsonata-core.
//!
//! A deliberately small surface for the browser playground (`playground/`):
//! parse an expression once ([`Expression`]), parse a JSON document once
//! ([`Document`]), evaluate the one against the other, and run tight timing
//! loops entirely inside WebAssembly so a benchmark measures the engine and
//! not the JS/WASM boundary.

use jsonata_core::value::JValue;
use wasm_bindgen::prelude::*;

/// The crate version this module was built from (shown in the playground).
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// A parsed JSON input document, kept on the WebAssembly side so repeated
/// evaluations do not re-parse it.
#[wasm_bindgen]
pub struct Document {
    value: JValue,
}

#[wasm_bindgen]
impl Document {
    /// Parse `json`. An empty (or all-whitespace) string is JSONata's
    /// "no input" (`undefined`).
    #[wasm_bindgen(constructor)]
    pub fn new(json: &str) -> Result<Document, JsError> {
        if json.trim().is_empty() {
            return Ok(Document {
                value: JValue::Undefined,
            });
        }
        JValue::from_json_str(json)
            .map(|value| Document { value })
            .map_err(|e| JsError::new(&format!("Invalid input JSON: {e}")))
    }
}

/// The engine entry point. Releases before 2.2.9 have no
/// `jsonata_core::Expression`; the playground builds those with the
/// `legacy-api` feature, which parses once and evaluates each time on a
/// fresh tree-walking `Evaluator`, the way those releases' Rust API did.
#[cfg(not(feature = "legacy-api"))]
type Inner = jsonata_core::Expression;

#[cfg(feature = "legacy-api")]
struct Inner {
    ast: jsonata_core::ast::AstNode,
}

#[cfg(feature = "legacy-api")]
impl Inner {
    fn compile(source: &str) -> Result<Self, jsonata_core::parser::ParserError> {
        jsonata_core::parser::parse(source).map(|ast| Inner { ast })
    }

    fn evaluate(&self, data: &JValue) -> Result<JValue, jsonata_core::evaluator::EvaluatorError> {
        jsonata_core::evaluator::Evaluator::new().evaluate(&self.ast, data)
    }
}

/// A compiled JSONata expression.
#[wasm_bindgen]
pub struct Expression {
    inner: Inner,
}

#[wasm_bindgen]
impl Expression {
    /// Parse `source`. Throws an `Error` whose message carries the JSONata
    /// error code (e.g. `S0202: ...`).
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str) -> Result<Expression, JsError> {
        Inner::compile(source)
            .map(|inner| Expression { inner })
            .map_err(|e| js_error(&e.to_string()))
    }

    /// Evaluate against `input` and return the result as JSON text, or
    /// `undefined` when the result is JSONata's `undefined` (no match).
    /// Functions and regexes, which have no JSON form, come back as `""`,
    /// matching what jsonata-js gives `JSON.stringify` for them.
    pub fn evaluate(&self, input: &Document, pretty: bool) -> Result<Option<String>, JsError> {
        let result = self
            .inner
            .evaluate(&input.value)
            .map_err(|e| js_error(&e.to_string()))?;
        to_json(&result, pretty).map_err(|e| JsError::new(&e))
    }

    /// Evaluate `iterations` times, discarding results, and return how many
    /// succeeded. Timing is done by the caller around this one call, so the
    /// loop measures evaluation only (no JSON serialisation, no boundary
    /// crossings per iteration).
    pub fn run(&self, input: &Document, iterations: u32) -> Result<u32, JsError> {
        for _ in 0..iterations {
            self.inner
                .evaluate(&input.value)
                .map_err(|e| js_error(&e.to_string()))?;
        }
        Ok(iterations)
    }
}

/// Tokens, raw syntax tree and syntax error of `source`, as JSON text, for
/// the playground's highlighter and explainer:
///
/// ```json
/// { "tokens": [{"kind": "name", "start": 0, "end": 6}, ...],
///   "ast": { ...raw tree... } | null,
///   "error": {"message": "...", "start": 3, "end": 4} | null }
/// ```
///
/// Offsets are UTF-16 code units, the way JavaScript indexes strings. Needs
/// `jsonata_core::parser::trace`, which releases up to 2.3.0 lack, so it is
/// behind the default `analyze` feature; the playground loads it from the
/// `main` build whichever version evaluates.
#[cfg(feature = "analyze")]
#[wasm_bindgen]
pub fn analyze(source: &str) -> String {
    use jsonata_core::parser::{trace, Token};

    // char offset -> UTF-16 offset
    let mut utf16 = Vec::with_capacity(source.len() + 1);
    let mut at = 0usize;
    for c in source.chars() {
        utf16.push(at);
        at += c.len_utf16();
    }
    utf16.push(at);
    let pos = |i: usize| utf16[i.min(utf16.len() - 1)];

    let t = trace(source);
    let tokens: Vec<serde_json::Value> = t
        .tokens
        .iter()
        .map(|st| {
            let kind = match &st.token {
                Token::String(_) => "string",
                Token::Number(_) => "number",
                Token::True | Token::False | Token::Null | Token::Undefined => "literal",
                Token::Regex { .. } => "regex",
                Token::Identifier(_) => "name",
                Token::Variable(_) | Token::ParentVariable(_) => "variable",
                Token::Function(_) => "keyword",
                Token::And | Token::Or | Token::In => "keyword",
                Token::LeftParen
                | Token::RightParen
                | Token::LeftBracket
                | Token::RightBracket
                | Token::LeftBrace
                | Token::RightBrace => "bracket",
                Token::Comma | Token::Semicolon => "punctuation",
                Token::TemplateText(_) => "string",
                Token::TemplateStart(_) | Token::TemplateEnd => "template",
                Token::Eof => "punctuation",
                _ => "operator",
            };
            serde_json::json!({ "kind": kind, "start": pos(st.start), "end": pos(st.end) })
        })
        .collect();
    let (ast, error) = match &t.raw_ast {
        Ok(ast) => (
            serde_json::to_value(ast).unwrap_or(serde_json::Value::Null),
            None,
        ),
        Err(e) => {
            let (start, end) = t.error_span.unwrap_or((0, 0));
            (
                serde_json::Value::Null,
                Some(serde_json::json!({
                    "message": escape_stand_ins(&e.to_string()),
                    "start": pos(start),
                    "end": pos(end),
                })),
            )
        }
    };
    escape_stand_ins(
        &serde_json::json!({ "tokens": tokens, "ast": ast, "error": error }).to_string(),
    )
}

fn to_json(value: &JValue, pretty: bool) -> Result<Option<String>, String> {
    match value {
        JValue::Undefined => Ok(None),
        JValue::Lambda { .. } | JValue::Builtin { .. } | JValue::Regex { .. } => {
            Ok(Some("\"\"".to_string()))
        }
        _ => {
            let text = if pretty {
                value.to_json_string_pretty()
            } else {
                value.to_json_string()
            };
            text.map(Some).map_err(|e| e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(expr: &str, json: &str) -> Option<String> {
        let doc = Document {
            value: JValue::from_json_str(json).unwrap(),
        };
        let expr = Inner::compile(expr).unwrap();
        to_json(&expr.evaluate(&doc.value).unwrap(), false).unwrap()
    }

    #[test]
    fn evaluates_to_json() {
        assert_eq!(eval("$sum(a)", r#"{"a":[1,2,3]}"#).as_deref(), Some("6"));
    }

    #[test]
    fn undefined_is_none() {
        assert_eq!(eval("nope", r#"{"a":1}"#), None);
    }

    #[test]
    fn functions_serialise_as_empty_string() {
        assert_eq!(eval("function($x){$x}", "{}").as_deref(), Some("\"\""));
    }
}

/// Replace any lone-surrogate stand-in codepoint (U+10F800 + unit - 0xD800;
/// see `jsonata_core::surrogate`) with its `\udXXX` escape. Written out here
/// rather than calling that module because the playground builds this crate
/// against older jsonata-core releases too, which don't have it.
fn escape_stand_ins(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        match c as u32 {
            cp @ 0x10F800.. => shown.push_str(&format!("\\u{:04x}", cp - 0x10F800 + 0xD800)),
            _ => shown.push(c),
        }
    }
    shown
}

/// A JavaScript error for `message`, with any unpaired surrogate stand-in
/// shown as `\udXXX`.
fn js_error(message: &str) -> JsError {
    JsError::new(&escape_stand_ins(message))
}
