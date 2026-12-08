//! Unpaired surrogates in expression strings (see `src/surrogate.rs`).
//!
//! jsonata-js keeps a `\u` escape for half a surrogate pair as one UTF-16
//! unit. Expected values below were checked against jsonata-js 2.3.2.

use jsonata_core::surrogate::{contains_lone_surrogate, replace_lone_surrogates, to_utf16};
use jsonata_core::value::JValue;
use jsonata_core::Expression;

fn eval(expr: &str) -> Result<JValue, String> {
    Expression::compile(expr)
        .map_err(|e| e.to_string())?
        .evaluate(&JValue::Null)
        .map_err(|e| e.to_string())
}

fn json(expr: &str) -> String {
    eval(expr).unwrap().to_json_string().unwrap()
}

#[test]
fn counts_an_unpaired_surrogate_as_one_character() {
    assert_eq!(json(r"$length('a\uD800b')"), "3");
    assert_eq!(json(r"$length('\uDC00\uD800')"), "2");
    assert_eq!(json(r"$length('\uD800\uDC00')"), "1");
    assert_eq!(json(r"$length('\uD83D\uDE00\uD83D')"), "2");
    // A high half followed by an escape that is not a low half: both kept.
    assert_eq!(json(r"$length('\uD800\u0041')"), "2");
    assert_eq!(json(r"'\uD800\u0041'"), r#""\ud800A""#);
}

#[test]
fn slices_and_pads_like_jsonata_js() {
    assert_eq!(
        json(r"$pad('x', 5, '\uD800')"),
        r#""x\ud800\ud800\ud800\ud800""#
    );
    assert_eq!(json(r"$substring('a😀b\uD800c', -3)"), r#""b\ud800c""#);
    assert_eq!(json(r"$substring('\uD800\uDC00\uD800', 1)"), r#""\ud800""#);
    assert_eq!(
        json(r"$substring('\uDC00\uD800a', 0, 2)"),
        r#""\udc00\ud800""#
    );
    assert_eq!(json(r#"$split('a\uD800b', '')"#), r#"["a","\ud800","b"]"#);
}

#[test]
fn json_output_escapes_it_as_json_stringify_does() {
    assert_eq!(json(r"{'k\uDFFF': '\uD800'}"), r#"{"k\udfff":"\ud800"}"#);
    assert_eq!(
        json(r"$string({'a': '\uD800'})"),
        r#""{\"a\":\"\\ud800\"}""#
    );
    assert_eq!(json(r"$string(['\uDC00', 1])"), r#""[\"\\udc00\",1]""#);
    let pretty = eval(r"['\uD800']")
        .unwrap()
        .to_json_string_pretty()
        .unwrap();
    assert!(pretty.contains(r#""\ud800""#), "{pretty}");
}

#[test]
fn regex_positions_count_it_as_one_unit() {
    assert_eq!(json(r"$match('\uD800ab', /b/).index"), "2");
    assert_eq!(json(r"$replace('x\uD800ya', /a/, '-')"), r#""x\ud800y-""#);
    assert_eq!(
        json(r"$split('\uD800a\uDC00a', /a/)"),
        r#"["\ud800","\udc00",""]"#
    );
}

#[test]
fn regex_patterns_match_it() {
    // A `\uD800` in a pattern, alone, in a class or in a look-around,
    // matches the unpaired surrogate, as in jsonata-js.
    assert_eq!(json(r"$replace('a\uD800b', /\uD800/, 'X')"), r#""aXb""#);
    assert_eq!(json(r"$contains('x\uD800', /\uD800/)"), "true");
    assert_eq!(json(r"$match('\uD800a\uD800b', /(?<=\uD800)b/).index"), "3");
    assert_eq!(json(r"$match('\uD800\uD800', /\uD800{2}/).index"), "0");
    assert_eq!(json(r"$replace('a\uD800b', /[\s\uD800]/, '_')"), r#""a_b""#);
    assert_eq!(
        json(r"$replace('a\uD800b\uDC00', /[^\uD800]/, '-')"),
        r#""-\ud800--""#
    );
    assert_eq!(
        json(r"$split('a\uD800b', /[\uD800-\uDBFF]/)"),
        r#"["a","b"]"#
    );
    // A class of low halves does not match an unpaired high one.
    assert_eq!(
        json(r"$split('a\uD800b\uDC00c', /[\uDC00-\uDFFF]/)"),
        r#"["a\ud800b","c"]"#
    );
    assert_eq!(json(r"$match('😀\uD800', /\uD800/).index"), "2");
}

#[test]
fn custom_matchers_slice_by_utf16_unit() {
    let matcher = "function($s){ {'match':'a','start':1,'end':2,'groups':[],\
                   'next':function(){undefined}} }";
    assert_eq!(
        json(&format!(r"$split('\uD800ab', {matcher})")),
        r#"["\ud800","b"]"#
    );
    assert_eq!(
        json(&format!(r"$replace('\uD800ab', {matcher}, 'X')")),
        r#""\ud800Xb""#
    );
    // Splitting a real pair leaves two halves, as in jsonata-js.
    let empty = "function($s){ {'match':'','start':1,'end':1,'groups':[],\
                 'next':function(){undefined}} }";
    assert_eq!(
        json(&format!("$replace('😀', {empty}, '|')")),
        r#""\ud83d|\ude00""#
    );
}

#[test]
fn error_messages_show_the_surrogate() {
    let err = eval(r"$error('x\uD800')").unwrap_err();
    let shown = jsonata_core::surrogate::escape_lone_surrogates(&err);
    assert!(shown.contains(r"x\ud800"), "{shown}");
}

#[test]
fn template_strings_keep_it_too() {
    assert_eq!(json(r"$length(«a\uD800b»)"), "3");
}

#[test]
fn url_encoding_raises_d3140() {
    for expr in [r"$encodeUrl('\uD800')", r"$encodeUrlComponent('a\uDC00')"] {
        let err = eval(expr).unwrap_err();
        assert!(err.contains("D3140"), "{expr}: {err}");
        // The message shows the surrogate, not its stand-in.
        assert!(err.contains(r"\ud800") || err.contains(r"\udc00"), "{err}");
    }
}

#[test]
fn base64_encodes_it_as_the_replacement_character() {
    // jsonata-core encodes text as UTF-8, where a lone surrogate is U+FFFD.
    assert_eq!(json(r"$base64encode('\uD800')"), r#""77+9""#);
}

#[test]
fn public_helpers_restore_the_surrogate() {
    let JValue::String(s) = eval(r"'a\uD800\uD83D\uDE00'").unwrap() else {
        panic!("expected a string");
    };
    assert!(contains_lone_surrogate(&s));
    assert_eq!(to_utf16(&s), vec![0x61, 0xD800, 0xD83D, 0xDE00]);
    assert_eq!(replace_lone_surrogates(&s), "a\u{FFFD}\u{1F600}");
    assert!(!contains_lone_surrogate("a\u{1F600}é"));
}
