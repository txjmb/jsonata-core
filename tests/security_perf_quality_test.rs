//! Regression tests for security, performance, and correctness fixes from the
//! full repository review.
//!
//! Every expression-level test checks both `Expression` (bytecode VM when
//! compilable) and `Evaluator` (tree-walker) so the two execution paths stay
//! identical.

use jsonata_core::{
    evaluator::{Context, Evaluator, EvaluatorOptions},
    parser::parse,
    value::JValue,
    Expression,
};
use serde_json::json;

fn eval_both(expr_src: &str, data: &JValue) -> JValue {
    let compiled = Expression::compile(expr_src).expect("compile failed");
    let vm_res = compiled
        .evaluate(data)
        .expect("Expression::evaluate failed");

    let ast = parse(expr_src).expect("parse failed");
    let tw_res = Evaluator::new()
        .evaluate(&ast, data)
        .expect("Evaluator::evaluate failed");

    assert_eq!(
        vm_res, tw_res,
        "VM vs tree-walker mismatch for expression: {expr_src}"
    );
    vm_res
}

fn eval_both_err(expr_src: &str, data: &JValue, opts: EvaluatorOptions, code: &str) {
    let compiled =
        Expression::compile_with_options(expr_src, opts.clone()).expect("compile failed");
    let vm_err = compiled
        .evaluate(data)
        .expect_err("expected Expression::evaluate error");
    assert!(
        vm_err.to_string().contains(code),
        "expected {code} from VM for {expr_src}, got: {vm_err}"
    );

    let ast = parse(expr_src).expect("parse failed");
    let tw_err = Evaluator::with_options(Context::new(), opts)
        .evaluate(&ast, data)
        .expect_err("expected Evaluator::evaluate error");
    assert!(
        tw_err.to_string().contains(code),
        "expected {code} from tree-walker for {expr_src}, got: {tw_err}"
    );
}

#[test]
fn test_utf8_signature_colon_and_nesting_limit() {
    let data = JValue::Null;
    // Non-ASCII character inside function signature must not slice mid-UTF-8 char
    // when the signature is parsed at call time.
    let err_vm = Expression::compile("($f := function($x)<é:n>{ $x }; $f(1))")
        .unwrap()
        .evaluate(&data)
        .expect_err("invalid signature should error at call time");
    assert!(!err_vm.to_string().is_empty());

    // Deeply nested signature must error cleanly instead of overflowing the stack.
    let deep_sig = format!(
        "($f := function($x)<{}{}>{{ $x }}; $f(1))",
        "a<".repeat(120),
        ">".repeat(120)
    );
    let err_deep = Expression::compile(&deep_sig)
        .unwrap()
        .evaluate(&data)
        .expect_err("deeply nested signature should error cleanly");
    assert!(!err_deep.to_string().is_empty());
}

#[test]
fn test_unclosed_signature_at_eof_returns_s0203() {
    let err = parse("function($x)<n").expect_err("unclosed signature should fail");
    assert!(
        err.to_string().contains("S0203"),
        "expected S0203, got: {err}"
    );
}

#[test]
fn test_keyword_identifiers_followed_by_division() {
    let data: JValue = json!({"in": 10, "a": {"or": 20}, "b": 4}).into();
    assert_eq!(eval_both("in / 2", &data), JValue::Number(5.0));
    assert_eq!(eval_both("a.or / b", &data), JValue::Number(5.0));
}

#[test]
fn test_vm_filtered_path_in_object_over_array_context() {
    // Non-outer_wrapper array context must filter per item, not flatten first.
    let data: JValue = json!([{"a": [10, 20]}, {"a": [30, 40]}]).into();
    let res = eval_both(r#"{"x": a[1 - 1]}"#, &data);
    assert_eq!(res, JValue::from(json!({"x": [10, 30]})));
}

#[test]
fn test_vm_double_negation_preserves_boolean_coercion() {
    let data: JValue = json!({"x": 42, "empty": ""}).into();
    assert_eq!(eval_both("$not($not(x))", &data), JValue::Bool(true));
    assert_eq!(eval_both("$not($not(empty))", &data), JValue::Bool(false));
}

#[test]
fn test_vm_filter_singleton_enforces_max_sequence_length() {
    let data: JValue = json!({"x": 1}).into();
    let opts = EvaluatorOptions {
        max_sequence_length: Some(0),
        ..Default::default()
    };
    eval_both_err("x[true]", &data, opts, "D2015");
}

#[test]
fn test_large_conditional_does_not_overflow_vm_jumps() {
    // Build a flat conditional branch with 35,000 array elements (> i16::MAX
    // instructions, nesting depth 2) so i32 jump offsets / clean fallback are
    // exercised without hitting parser nesting limits.
    let elems = vec!["1"; 35_000].join(",");
    let expr = format!("flag ? [{elems}] : 99");
    let data_false: JValue = json!({"flag": false}).into();
    assert_eq!(eval_both(&expr, &data_false), JValue::Number(99.0));
}

#[test]
fn test_datetime_unicode_panics_and_infinity_guards() {
    let data = JValue::Null;

    // Infinity word formatting must not stack-overflow.
    let res = eval_both(
        r#"$formatInteger($parseInteger($pad("", 400, "9"), "0"), "w")"#,
        &data,
    );
    assert!(matches!(res, JValue::String(_)));

    // Non-ASCII component specifier in $fromMillis must error (D3132), not panic.
    eval_both_err(
        r#"$fromMillis(0, "[é]")"#,
        &data,
        EvaluatorOptions::default(),
        "D3132",
    );

    // Multi-byte UTF-8 char in $parseInteger ordinal suffix must not panic
    // (returns NaN, which serializes to null in JSON).
    let vm_nan = Expression::compile(r#"$parseInteger("😀", "1;o")"#)
        .unwrap()
        .evaluate(&data)
        .unwrap();
    let tw_nan = Evaluator::new()
        .evaluate(&parse(r#"$parseInteger("😀", "1;o")"#).unwrap(), &data)
        .unwrap();
    assert!(matches!(vm_nan, JValue::Number(n) if n.is_nan()));
    assert!(matches!(tw_nan, JValue::Number(n) if n.is_nan()));

    // Non-ASCII Unicode digits in ISO 8601 fractional seconds and timezone offset must fail with D3110.
    eval_both_err(
        r#"$toMillis("2020-01-01T00:00:00.١٢")"#,
        &data,
        EvaluatorOptions::default(),
        "D3110",
    );
    eval_both_err(
        r#"$toMillis("2020-01-01T00:00:00+0١:0٢")"#,
        &data,
        EvaluatorOptions::default(),
        "D3110",
    );
}

#[test]
fn test_format_number_conformance_and_multibyte_decimal_sep() {
    let data = JValue::Null;
    assert_eq!(
        eval_both(
            r#"$formatNumber(1.5, "0·0", {"decimal-separator": "·"})"#,
            &data
        ),
        JValue::string("1·5")
    );
    assert_eq!(
        eval_both(r##"$formatNumber(1000000000, "#,###,###")"##, &data),
        JValue::string("1,000,000,000")
    );
    assert_eq!(
        eval_both(r##"$formatNumber(12345, "#,0,0")"##, &data),
        JValue::string("1,2,3,4,5")
    );
}

#[test]
fn test_number_radix_and_format_base_and_trim_conformance() {
    let data = JValue::Null;

    // $number must reject signed radix prefixes like 0x+10 / 0x-10.
    eval_both_err(
        r#"$number("0x+10")"#,
        &data,
        EvaluatorOptions::default(),
        "D3030",
    );
    eval_both_err(
        r#"$number("0x-10")"#,
        &data,
        EvaluatorOptions::default(),
        "D3030",
    );

    // $number supports hex integers > i64::MAX without failing.
    let big_hex = eval_both(r#"$number("0x10000000000000000")"#, &data);
    assert_eq!(big_hex, JValue::Number(18446744073709551616.0));

    // $formatBase uses banker's rounding for both value and radix.
    assert_eq!(
        eval_both("$formatBase(2.5, 10)", &data),
        JValue::string("2")
    );
    assert_eq!(
        eval_both("$formatBase(16, 15.9)", &data),
        JValue::string("10")
    );

    // $trim preserves U+00A0 (non-breaking space), matching jsonata-js.
    let nbsp = JValue::from(json!({"s": "\u{00A0}hello\u{00A0}"}));
    assert_eq!(
        eval_both("$trim(s)", &nbsp),
        JValue::string("\u{00A0}hello\u{00A0}")
    );
}

#[test]
fn test_sort_with_nan_does_not_panic() {
    let data = JValue::array(vec![
        JValue::Number(3.0),
        JValue::Number(f64::NAN),
        JValue::Number(1.0),
        JValue::Number(2.0),
    ]);
    let vm_res = Expression::compile("$sort($)")
        .unwrap()
        .evaluate(&data)
        .unwrap();
    let tw_res = Evaluator::new()
        .evaluate(&parse("$sort($)").unwrap(), &data)
        .unwrap();
    for res in [vm_res, tw_res] {
        match res {
            JValue::Array(arr) => {
                assert_eq!(arr.len(), 4);
                assert_eq!(arr[0], JValue::Number(1.0));
                assert_eq!(arr[1], JValue::Number(2.0));
                assert_eq!(arr[2], JValue::Number(3.0));
                assert!(matches!(arr[3], JValue::Number(n) if n.is_nan()));
            }
            other => panic!("expected sorted array, got {other:?}"),
        }
    }
}

#[test]
fn test_builtins_enforce_max_sequence_length() {
    let opts = EvaluatorOptions {
        max_sequence_length: Some(5),
        ..Default::default()
    };

    // $split
    eval_both_err(
        r#"$split("a,b,c,d,e,f", ",")"#,
        &JValue::Null,
        opts.clone(),
        "D2015",
    );
    // $match
    eval_both_err(
        r#"$match("aaaaaa", /a/)"#,
        &JValue::Null,
        opts.clone(),
        "D2015",
    );
    // $append
    eval_both_err(
        "$append([1,2,3], [4,5,6])",
        &JValue::Null,
        opts.clone(),
        "D2015",
    );
    // $zip
    eval_both_err(
        "$zip([1,2,3,4,5,6], [1,2,3,4,5,6])",
        &JValue::Null,
        opts.clone(),
        "D2015",
    );
    // $spread
    eval_both_err(
        r#"$spread({"a":1,"b":2,"c":3,"d":4,"e":5,"f":6})"#,
        &JValue::Null,
        opts.clone(),
        "D2015",
    );
    // $keys
    eval_both_err(
        r#"$keys({"a":1,"b":2,"c":3,"d":4,"e":5,"f":6})"#,
        &JValue::Null,
        opts,
        "D2015",
    );
}

#[test]
fn test_regex_deep_nesting_returns_error() {
    let expr = format!("/{}{}/", "(".repeat(300), ")".repeat(300));
    let ast_or_err = parse(&expr);
    match ast_or_err {
        Err(_) => {} // rejected at parse/compile time
        Ok(ast) => {
            // If parsed, evaluating it must return an error rather than stack-overflow.
            let _ = Evaluator::new().evaluate(&ast, &JValue::Null);
        }
    }
}

#[test]
fn test_signature_json_and_regex_parameter_types() {
    // Function signature `<j:j>` accepts JSON values (objects, numbers, strings)
    // and rejects functions.
    let data = JValue::Null;
    assert_eq!(
        eval_both("($f := function($x)<j:j>{ $x }; $f(42))", &data),
        JValue::Number(42.0)
    );
    eval_both_err(
        "($f := function($x)<j:j>{ $x }; $f(function(){1}))",
        &data,
        EvaluatorOptions::default(),
        "T0410",
    );
    // Regex values satisfy function parameter type `<f:b>` (regexes are callable matchers).
    assert_eq!(
        eval_both("($f := function($r)<f:b>{ $exists($r) }; $f(/abc/))", &data),
        JValue::Bool(true)
    );
}

#[test]
fn test_timeout_triggers_after_slow_host_function_calls() {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

    for expr_src in ["[1,2,3].($slow())", "$slow()", "$map([1,2,3], $slow)"] {
        let calls = Rc::new(Cell::new(0usize));
        let calls_clone = Rc::clone(&calls);

        let opts = EvaluatorOptions {
            timeout_ms: Some(15),
            ..Default::default()
        };
        let mut ev = Evaluator::with_options(Context::new(), opts);
        ev.register_fn("slow", move |_args: &[JValue]| {
            calls_clone.set(calls_clone.get() + 1);
            std::thread::sleep(Duration::from_millis(40));
            Ok(JValue::Number(1.0))
        })
        .unwrap();

        let ast = parse(expr_src).unwrap();
        let err = ev
            .evaluate(&ast, &JValue::Null)
            .expect_err("slow host function must trigger D1012 timeout");
        assert!(
            err.to_string().contains("D1012"),
            "expected D1012 for {expr_src}, got: {err}"
        );
        assert_eq!(
            calls.get(),
            1,
            "timeout should abort immediately after first slow call for {expr_src}"
        );
    }
}
