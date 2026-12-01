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
            .map_err(|e| JsError::new(&e.to_string()))
    }

    /// Evaluate against `input` and return the result as JSON text, or
    /// `undefined` when the result is JSONata's `undefined` (no match).
    /// Functions and regexes, which have no JSON form, come back as `""`,
    /// matching what jsonata-js gives `JSON.stringify` for them.
    pub fn evaluate(&self, input: &Document, pretty: bool) -> Result<Option<String>, JsError> {
        let result = self
            .inner
            .evaluate(&input.value)
            .map_err(|e| JsError::new(&e.to_string()))?;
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
                .map_err(|e| JsError::new(&e.to_string()))?;
        }
        Ok(iterations)
    }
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
