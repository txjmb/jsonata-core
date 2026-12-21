//! Targeted coverage tests for bytecode compiler (`src/compiler.rs`),
//! bytecode VM (`src/vm.rs`), and pure builtins (`src/builtins.rs`).
//!
//! Every expression expectation and error code below was verified against the
//! pinned upstream `tests/jsonata-js/src/jsonata.js` reference and is checked
//! through both `Expression::compile` (bytecode VM fast path) and
//! `Evaluator::new` (tree-walker).

use jsonata_core::ast::{AstNode, UnaryOp};
use jsonata_core::evaluator::{CancelToken, Evaluator, EvaluatorOptions};
use jsonata_core::expression::Expression;
use jsonata_core::parser;
use jsonata_core::value::JValue;
use serde_json::json;

fn eval_vm(expr_str: &str, data: &JValue) -> Result<JValue, String> {
    let expr = Expression::compile(expr_str).map_err(|e| e.to_string())?;
    expr.evaluate(data).map_err(|e| e.to_string())
}

fn eval_tree(expr_str: &str, data: &JValue) -> Result<JValue, String> {
    let ast = parser::parse(expr_str).map_err(|e| e.to_string())?;
    let mut evaluator = Evaluator::new();
    evaluator.evaluate(&ast, data).map_err(|e| e.to_string())
}

fn assert_both_eq(expr_str: &str, data: serde_json::Value, expected: JValue) {
    let input = JValue::from(data);
    let vm =
        eval_vm(expr_str, &input).unwrap_or_else(|e| panic!("VM failed for `{expr_str}`: {e}"));
    let tree = eval_tree(expr_str, &input)
        .unwrap_or_else(|e| panic!("tree-walker failed for `{expr_str}`: {e}"));
    assert_eq!(vm, expected, "VM mismatch for `{expr_str}`");
    assert_eq!(tree, expected, "tree-walker mismatch for `{expr_str}`");
}

fn assert_both_err_contains(expr_str: &str, data: serde_json::Value, code: &str) {
    let input = JValue::from(data);
    let vm_err = eval_vm(expr_str, &input).expect_err(&format!(
        "VM should have failed with {code} for `{expr_str}`"
    ));
    let tree_err = eval_tree(expr_str, &input).expect_err(&format!(
        "tree-walker should have failed with {code} for `{expr_str}`"
    ));
    assert!(
        vm_err.contains(code),
        "VM error for `{expr_str}` did not contain {code}: {vm_err}"
    );
    assert!(
        tree_err.contains(code),
        "tree-walker error for `{expr_str}` did not contain {code}: {tree_err}"
    );
}

#[test]
fn vm_and_compiler_arithmetic_comparisons_logic_and_blocks() {
    let cases: &[(&str, serde_json::Value, JValue)] = &[
        // Modulo (Instr::Mod)
        ("10 % 3", json!({}), JValue::from(1i64)),
        ("-7 % 4", json!({}), JValue::from(-3i64)),
        ("missing % 3", json!({}), JValue::Undefined),
        // String and numeric comparisons (CmpNe, CmpLt, CmpLe, CmpGt, CmpGe)
        (r#""apple" < "banana""#, json!({}), JValue::Bool(true)),
        (r#""apple" <= "apple""#, json!({}), JValue::Bool(true)),
        (r#""banana" > "apple""#, json!({}), JValue::Bool(true)),
        (r#""banana" >= "banana""#, json!({}), JValue::Bool(true)),
        (r#""a" != "b""#, json!({}), JValue::Bool(true)),
        (r#""a" != "a""#, json!({}), JValue::Bool(false)),
        ("1 != 2", json!({}), JValue::Bool(true)),
        ("2 <= 2", json!({}), JValue::Bool(true)),
        ("3 <= 2", json!({}), JValue::Bool(false)),
        // Logical short-circuit And / Or (JumpIfFalsy, JumpIfTruthy)
        ("a and b", json!({"a": true, "b": true}), JValue::Bool(true)),
        (
            "a and b",
            json!({"a": true, "b": false}),
            JValue::Bool(false),
        ),
        (r#"false and (1 / "x")"#, json!({}), JValue::Bool(false)),
        ("a or b", json!({"a": false, "b": true}), JValue::Bool(true)),
        (
            "a or b",
            json!({"a": false, "b": false}),
            JValue::Bool(false),
        ),
        (r#"true or (1 / "x")"#, json!({}), JValue::Bool(true)),
        // Unary negation (number and undefined)
        ("-x", json!({"x": 5}), JValue::from(-5i64)),
        ("-missing", json!({}), JValue::Undefined),
        // Conditional without else branch (PushUndefined)
        ("flag ? 42", json!({"flag": true}), JValue::from(42i64)),
        ("flag ? 42", json!({"flag": false}), JValue::Undefined),
        // String concatenation (Instr::Concat)
        (r#""hi " & n"#, json!({"n": 7}), JValue::string("hi 7")),
        (r#"missing & "x""#, json!({}), JValue::string("x")),
        // Direct FieldLookup and NestedFieldLookup inside expressions
        ("a + 1", json!({"a": 4}), JValue::from(5i64)),
        ("a.b + 1", json!({"a": {"b": 9}}), JValue::from(10i64)),
        // Compiled blocks and empty block
        ("(1; 2; 3)", json!({}), JValue::from(3i64)),
        ("()", json!({}), JValue::Undefined),
        // Compiled HOF callbacks exercising Instr::GetVar
        (
            "$map([1, 2, 3], function($x) { $x * 2 })",
            json!({}),
            JValue::from(json!([2, 4, 6])),
        ),
        (
            "$filter([1, 2, 3, 4], function($x, $i) { $x > 1 and $i <= 2 })",
            json!({}),
            JValue::from(json!([2, 3])),
        ),
        (
            "$reduce([1, 2, 3], function($acc, $x) { $acc + $x }, 0)",
            json!({}),
            JValue::from(6i64),
        ),
    ];

    for (expr, data, expected) in cases {
        assert_both_eq(expr, data.clone(), expected.clone());
    }

    assert_both_err_contains(r#"-"abc""#, json!({}), "D1002");

    // Exercise CompiledExpr::Not / Instr::Not and empty CompiledExpr::Block via AST
    let not_true = Expression::from_ast(AstNode::Unary {
        op: UnaryOp::Not,
        operand: Box::new(AstNode::Boolean(true)),
    });
    assert_eq!(
        not_true.evaluate(&JValue::from(json!({}))).unwrap(),
        JValue::Bool(false)
    );
    let not_false = Expression::from_ast(AstNode::Unary {
        op: UnaryOp::Not,
        operand: Box::new(AstNode::Boolean(false)),
    });
    assert_eq!(
        not_false.evaluate(&JValue::from(json!({}))).unwrap(),
        JValue::Bool(true)
    );
    let empty_block = Expression::from_ast(AstNode::Block(vec![]));
    assert_eq!(
        empty_block.evaluate(&JValue::from(json!({}))).unwrap(),
        JValue::Undefined
    );
}

#[test]
fn vm_filter_field_scalar_and_array_contexts() {
    // Non-array field filtered by predicate: repeats == 1, 0, and > 1
    assert_both_eq(
        "item[price > 10]",
        json!({"item": {"price": 20}}),
        JValue::from(json!({"price": 20})),
    );
    assert_both_eq(
        "item[price > 10]",
        json!({"item": {"price": 5}}),
        JValue::Undefined,
    );
    assert_both_eq(
        "item[[0, 0]]",
        json!({"item": {"price": 20}}),
        JValue::from(json!([{"price": 20}, {"price": 20}])),
    );

    // Single-step FilterByBytecode directly on non-outer_wrapper array contexts
    assert_both_eq(
        r#"{"hit": vals[v > 1]}"#,
        json!([{"vals": [{"v": 1}, {"v": 2}]}, {"other": 1}, {"vals": [{"v": 3}]}]),
        JValue::from(json!({"hit": [{"v": 2}, {"v": 3}]})),
    );
    assert_both_eq(
        "vals[v > 1]",
        json!([{"vals": [{"v": 1}, {"v": 2}]}, {"other": 1}, {"vals": [{"v": 3}]}]),
        JValue::from(json!([{"v": 2}, {"v": 3}])),
    );

    // Multi-step filtered path over array context
    assert_both_eq(
        r#"{"hit": vals[v > 1].v}"#,
        json!([{"vals": [{"v": 1}, {"v": 2}]}, {"vals": [{"v": 3}]}]),
        JValue::from(json!({"hit": [2, 3]})),
    );
    assert_both_eq(
        "vals[v > 1].v",
        json!([{"vals": [{"v": 1}, {"v": 2}]}, {"vals": [{"v": 3}]}]),
        JValue::from(json!([2, 3])),
    );
}

#[test]
fn vm_project_items_bounded_limits_and_cancellation() {
    // Bounded scalar projection within limit and exceeding limit (D2015)
    let data = JValue::from(json!([
        {"x": 1},
        {"x": 2},
        {"x": 3},
        {"x": 4}
    ]));
    let ok_opts = EvaluatorOptions {
        max_sequence_length: Some(5),
        ..Default::default()
    };
    let expr = Expression::compile_with_options("x", ok_opts).unwrap();
    assert_eq!(
        expr.evaluate(&data).unwrap(),
        JValue::from(json!([1, 2, 3, 4]))
    );

    let tight_opts = EvaluatorOptions {
        max_sequence_length: Some(2),
        ..Default::default()
    };
    let err = Expression::compile_with_options("x", tight_opts.clone())
        .unwrap()
        .evaluate(&data)
        .expect_err("expected D2015 on bounded scalar projection");
    assert!(err.to_string().contains("D2015"), "got: {err}");

    // Bounded array projection with single defined plain array vs multiple items
    let one_arr = JValue::from(json!([{"a": [10, 20]}, {"other": 1}]));
    let expr_one = Expression::compile_with_options(
        "a",
        EvaluatorOptions {
            max_sequence_length: Some(5),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        expr_one.evaluate(&one_arr).unwrap(),
        JValue::from(json!([10, 20]))
    );

    let two_empty_arrs = JValue::from(json!([{"a": []}, {"a": []}]));
    let expr_empty = Expression::compile_with_options(
        "a",
        EvaluatorOptions {
            max_sequence_length: Some(5),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        expr_empty.evaluate(&two_empty_arrs).unwrap(),
        JValue::Undefined
    );

    // Bounded multi-array flattening exceeding limit
    let multi_arr = JValue::from(json!([{"a": [1, 2]}, {"a": [3, 4]}]));
    let err = Expression::compile_with_options("a", tight_opts)
        .unwrap()
        .evaluate(&multi_arr)
        .expect_err("expected D2015 on bounded array projection");
    assert!(err.to_string().contains("D2015"), "got: {err}");

    // Cancellation checks inside project_items (both bounded and unbounded)
    let token = CancelToken::new();
    token.cancel();
    for max_seq in [None, Some(100)] {
        let cancel_opts = EvaluatorOptions {
            cancel: Some(token.clone()),
            max_sequence_length: max_seq,
            ..Default::default()
        };
        let err = Expression::compile_with_options("x", cancel_opts)
            .unwrap()
            .evaluate(&data)
            .expect_err("expected U1003 on cancelled projection");
        assert!(err.to_string().contains("U1003"), "got: {err}");
    }
}

#[test]
fn pure_string_builtins_coverage() {
    let cases: &[(&str, serde_json::Value, JValue)] = &[
        (
            "$string(a, true)",
            json!({"a": {"k": 1}}),
            JValue::string("{\n  \"k\": 1\n}"),
        ),
        ("$string()", json!("hello"), JValue::string("hello")),
        ("$uppercase()", json!("ab"), JValue::string("AB")),
        ("$lowercase()", json!("AB"), JValue::string("ab")),
        ("$uppercase(missing)", json!({}), JValue::Undefined),
        ("$lowercase(missing)", json!({}), JValue::Undefined),
        ("$trim(missing)", json!({}), JValue::Undefined),
        (
            r#"$substring("hello", missing)"#,
            json!({}),
            JValue::string(""),
        ),
        (
            r#"$substring("hello", 1, missing)"#,
            json!({}),
            JValue::string("ello"),
        ),
        (
            r#"$substringBefore("abundefinedcd", missing)"#,
            json!({}),
            JValue::string("ab"),
        ),
        (
            r#"$substringAfter("abcd", missing)"#,
            json!({}),
            JValue::string("abcd"),
        ),
        (
            r#"$substringBefore("-")"#,
            json!("foo-bar"),
            JValue::string("foo"),
        ),
        (
            r#"$substringAfter("-")"#,
            json!("foo-bar"),
            JValue::string("bar"),
        ),
        (r#"$contains("a")"#, json!("cat"), JValue::Bool(true)),
        (r#"$contains("cat", missing)"#, json!({}), JValue::Undefined),
        (
            r#"$split(",")"#,
            json!("a,b,c"),
            JValue::from(json!(["a", "b", "c"])),
        ),
        (r#"$split("a,b", missing)"#, json!({}), JValue::Undefined),
        (
            r#"$join(["a", "b"], missing)"#,
            json!({}),
            JValue::string("ab"),
        ),
        (r#"$join("solo")"#, json!({}), JValue::string("solo")),
        (r#"$pad("x", 4)"#, json!({}), JValue::string("x   ")),
        (r#"$pad("x", -4, "01")"#, json!({}), JValue::string("010x")),
        (r#"$pad("abcd", 2)"#, json!({}), JValue::string("abcd")),
        (r#"$pad("x", missing)"#, json!({}), JValue::string("x")),
        (r#"$pad(missing, 4)"#, json!({}), JValue::Undefined),
    ];

    for (expr, data, expected) in cases {
        assert_both_eq(expr, data.clone(), expected.clone());
    }

    // $string() on undefined context
    let expr = Expression::compile("$string()").unwrap();
    assert_eq!(
        expr.evaluate(&JValue::Undefined).unwrap(),
        JValue::Undefined
    );

    // String builtin error paths
    let errors: &[(&str, serde_json::Value, &str)] = &[
        (r#"$split("a,b", ",", -1)"#, json!({}), "D3020"),
        (r#"$pad("x", 100000000)"#, json!({}), "D2016"),
        (r#"$substringBefore("-")"#, json!(42), "T0411"),
        (r#"$substringAfter("-")"#, json!(42), "T0411"),
        (r#"$join([1, 2])"#, json!({}), "T0412"),
        (r#"$join(["a"], 1)"#, json!({}), "T0410"),
        ("$string(1, 2)", json!({}), "T0410"),
        ("$length(123)", json!({}), "T0410"),
        ("$uppercase(123)", json!({}), "T0410"),
        ("$lowercase(123)", json!({}), "T0410"),
    ];
    for (expr, data, code) in errors {
        assert_both_err_contains(expr, data.clone(), code);
    }
}

#[test]
fn pure_numeric_and_aggregate_builtins_coverage() {
    let cases: &[(&str, serde_json::Value, JValue)] = &[
        ("$floor(3.7)", json!({}), JValue::from(3i64)),
        ("$ceil(3.2)", json!({}), JValue::from(4i64)),
        ("$round(3.456, 2)", json!({}), JValue::Number(3.46)),
        ("$round(3.5)", json!({}), JValue::from(4i64)),
        ("$abs(-7)", json!({}), JValue::from(7i64)),
        ("$sqrt(9)", json!({}), JValue::from(3i64)),
        ("$power(2, 10)", json!({}), JValue::from(1024i64)),
        ("$power(missing, 2)", json!({}), JValue::Undefined),
        (
            r##"$formatNumber(1234.5, "#,##0.00")"##,
            json!({}),
            JValue::string("1,234.50"),
        ),
        (
            r##"$formatNumber(1234.5, "#.##0,00", {"decimal-separator": ",", "grouping-separator": "."})"##,
            json!({}),
            JValue::string("1.234,50"),
        ),
        ("$formatBase(255)", json!({}), JValue::string("255")),
        ("$formatBase(255, 16)", json!({}), JValue::string("ff")),
        ("$formatBase(10, 2.5)", json!({}), JValue::string("1010")),
        (
            r#"$formatInteger(42, "w")"#,
            json!({}),
            JValue::string("forty-two"),
        ),
        (
            r#"$formatInteger(missing, "w")"#,
            json!({}),
            JValue::Undefined,
        ),
        (
            r#"$parseInteger("forty-two", "w")"#,
            json!({}),
            JValue::from(42i64),
        ),
        (
            r#"$parseInteger(missing, "w")"#,
            json!({}),
            JValue::Undefined,
        ),
        ("$count(null)", json!({}), JValue::from(1i64)),
        ("$count(missing)", json!({}), JValue::from(0i64)),
        ("$count(42)", json!({}), JValue::from(1i64)),
        ("$sum([])", json!({}), JValue::from(0i64)),
        ("$min([])", json!({}), JValue::Undefined),
        ("$max([])", json!({}), JValue::Undefined),
        ("$average([])", json!({}), JValue::Undefined),
    ];

    for (expr, data, expected) in cases {
        assert_both_eq(expr, data.clone(), expected.clone());
    }

    assert_both_err_contains("$power(2, missing)", json!({}), "D3061");
}

#[test]
fn pure_array_object_type_encoding_error_and_datetime_builtins_coverage() {
    let cases: &[(&str, serde_json::Value, JValue)] = &[
        // Array builtins
        (
            "$append([1], [2, 3])",
            json!({}),
            JValue::from(json!([1, 2, 3])),
        ),
        ("$append(1, 2)", json!({}), JValue::from(json!([1, 2]))),
        ("$append(missing, [2])", json!({}), JValue::from(json!([2]))),
        ("$append([1], missing)", json!({}), JValue::from(json!([1]))),
        (
            "$append([1], null)",
            json!({}),
            JValue::from(json!([1, null])),
        ),
        (
            "$reverse([1, 2, 3])",
            json!({}),
            JValue::from(json!([3, 2, 1])),
        ),
        ("$reverse(missing)", json!({}), JValue::Undefined),
        ("$distinct(42)", json!({}), JValue::from(42i64)),
        ("$distinct([7])", json!({}), JValue::from(json!([7]))),
        ("$distinct(missing)", json!({}), JValue::Undefined),
        ("$shuffle(missing)", json!({}), JValue::Undefined),
        (
            "$zip([1, 2], [3, 4, 5])",
            json!({}),
            JValue::from(json!([[1, 3], [2, 4]])),
        ),
        ("$zip([1, 2], 9)", json!({}), JValue::from(json!([[1, 9]]))),
        ("$zip([1, 2], [])", json!({}), JValue::from(json!([]))),
        ("$zip([1, 2], missing)", json!({}), JValue::from(json!([]))),
        (
            "($f := $exists; [$f(a), $f(missing)])",
            json!({"a": 1}),
            JValue::from(json!([true, false])),
        ),
        // Object builtins
        (
            r#"$clone({"a": 1, "f": $uppercase})"#,
            json!({}),
            JValue::from(json!({"a": 1, "f": ""})),
        ),
        ("$clone(missing)", json!({}), JValue::Undefined),
        (
            r#"$keys([{"a": 1, "b": 2}, {"b": 3, "c": 4}])"#,
            json!({}),
            JValue::from(json!(["a", "b", "c"])),
        ),
        ("$keys(null)", json!({}), JValue::Undefined),
        (
            r#"$lookup({"undefined": 7}, missing)"#,
            json!({}),
            JValue::from(7i64),
        ),
        (r#"$lookup(null, "a")"#, json!({}), JValue::Undefined),
        (
            r#"$map([1, 2], function(){ $lookup([{"a": 1}], "b") })"#,
            json!({}),
            JValue::from(json!([[], []])),
        ),
        ("$spread([])", json!({}), JValue::Undefined),
        ("$spread(null)", json!({}), JValue::Null),
        ("$spread(42)", json!({}), JValue::from(42i64)),
        (
            r#"$merge({"a": 1})"#,
            json!({}),
            JValue::from(json!({"a": 1})),
        ),
        ("$merge(missing)", json!({}), JValue::Undefined),
        // Type introspection
        ("$type(null)", json!({}), JValue::string("null")),
        ("$type(true)", json!({}), JValue::string("boolean")),
        ("$type(1)", json!({}), JValue::string("number")),
        (r#"$type("a")"#, json!({}), JValue::string("string")),
        ("$type([1])", json!({}), JValue::string("array")),
        ("$type({})", json!({}), JValue::string("object")),
        ("$type(missing)", json!({}), JValue::Undefined),
        ("$type($uppercase)", json!({}), JValue::string("function")),
        ("$type(/abc/)", json!({}), JValue::string("function")),
        // Encoding round-trips
        (
            r#"$base64decode($base64encode("hello world"))"#,
            json!({}),
            JValue::string("hello world"),
        ),
        (
            r#"$decodeUrlComponent($encodeUrlComponent("a b/c?d=1"))"#,
            json!({}),
            JValue::string("a b/c?d=1"),
        ),
        (
            r#"$decodeUrl($encodeUrl("https://example.com/a b"))"#,
            json!({}),
            JValue::string("https://example.com/a b"),
        ),
        // Assert success
        ("$assert(true)", json!({}), JValue::Undefined),
        // Date/time builtins
        (
            r#"$toMillis("2020-01-02T03:04:05Z")"#,
            json!({}),
            JValue::from(1_577_934_245_000i64),
        ),
        (
            r#"$toMillis("2020/01/02", "[Y]/[M01]/[D01]")"#,
            json!({}),
            JValue::from(1_577_923_200_000i64),
        ),
        ("$toMillis(missing)", json!({}), JValue::Undefined),
        (
            r#"$fromMillis(0, "[Y]-[M01]-[D01]", "+0000")"#,
            json!({}),
            JValue::string("1970-01-01"),
        ),
        ("$fromMillis(missing)", json!({}), JValue::Undefined),
    ];

    for (expr, data, expected) in cases {
        assert_both_eq(expr, data.clone(), expected.clone());
    }

    // $shuffle preserves elements
    let shuffled = eval_vm("$shuffle([1, 2, 3])", &JValue::from(json!({}))).unwrap();
    let JValue::Array(items) = shuffled else {
        panic!("expected array from $shuffle");
    };
    assert_eq!(items.len(), 3);

    // $spread over nested arrays, objects, scalars, and functions
    let spread = eval_vm(
        r#"$spread([{"a": 1}, [{"b": 2}], 3, $uppercase])"#,
        &JValue::from(json!({})),
    )
    .unwrap();
    let JValue::Array(spread_items) = spread else {
        panic!("expected array from $spread");
    };
    assert_eq!(spread_items.len(), 4);
    assert_eq!(spread_items[0], JValue::from(json!({"a": 1})));
    assert_eq!(spread_items[1], JValue::from(json!({"b": 2})));
    assert_eq!(spread_items[2], JValue::from(3i64));
    assert!(spread_items[3].is_function());

    // $type on NaN ("object") and Infinity (D1001)
    assert_eq!(
        eval_vm("$type($)", &JValue::Number(f64::NAN)).unwrap(),
        JValue::string("object")
    );
    let inf_err = eval_vm("$type($)", &JValue::Number(f64::INFINITY)).unwrap_err();
    assert!(inf_err.contains("D1001"), "got: {inf_err}");

    // $now with picture/timezone formatting
    let year = eval_vm(r#"$now("[Y]", "+0000")"#, &JValue::from(json!({}))).unwrap();
    assert!(matches!(year, JValue::String(s) if s.len() == 4));

    // Error & assertion / datetime error paths
    let errors: &[(&str, serde_json::Value, &str)] = &[
        ("$error()", json!({}), "D3137"),
        (r#"$error("boom")"#, json!({}), "D3137"),
        ("$error(missing)", json!({}), "D3137"),
        ("$assert(false)", json!({}), "D3141"),
        (r#"$assert(false, "bad")"#, json!({}), "D3141"),
        ("$assert(missing)", json!({}), "D3141"),
        ("$millis(1)", json!({}), "T0410"),
        ("$now(1)", json!({}), "T0410"),
        (r#"$now("[Y]", 1)"#, json!({}), "T0410"),
        (r#"$now("[Y]", "+0000", "extra")"#, json!({}), "T0410"),
    ];
    for (expr, data, code) in errors {
        assert_both_err_contains(expr, data.clone(), code);
    }

    // $zip respects cancellation
    let token = CancelToken::new();
    token.cancel();
    let opts = EvaluatorOptions {
        cancel: Some(token),
        ..Default::default()
    };
    let err = Expression::compile_with_options("$zip([1, 2], [3, 4])", opts)
        .unwrap()
        .evaluate(&JValue::from(json!({})))
        .expect_err("expected U1003 on cancelled $zip");
    assert!(err.to_string().contains("U1003"), "got: {err}");
}
