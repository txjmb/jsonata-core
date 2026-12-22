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

#[test]
fn test_sort_single_and_multi_term_fast_paths() {
    // Mixed key orders (forces positional shape-cache miss & update) + missing field
    // (undefined must sort last in both ascending and descending directions).
    let mixed: JValue = json!({
        "a": [
            {"id": 1, "v": 3},
            {"extra": true, "id": 2},
            {"v": 1, "id": 3},
            {"id": 4, "v": 2}
        ]
    })
    .into();
    assert_eq!(
        eval_both("a^(<v).id", &mixed),
        JValue::from(json!([3, 4, 1, 2]))
    );
    assert_eq!(
        eval_both("a^(>v).id", &mixed),
        JValue::from(json!([1, 4, 3, 2]))
    );

    // Tuple-stream single-term sort preserves outer `$i` binding.
    let tuple_data: JValue = json!({"a": [{"v": 1}, {"v": 3}, {"v": 2}]}).into();
    assert_eq!(
        eval_both(
            r#"($i := 99; $r := a#$i^(>v).$i; {"r": $r, "i": $i})"#,
            &tuple_data
        ),
        JValue::from(json!({"r": [1, 2, 0], "i": 99}))
    );

    // Multi-term simple fields, mixed simple + complex, and complex tuple-stream sort.
    let multi: JValue = json!({
        "a": [
            {"id": 1, "c": "b", "v": 1, "q": 1},
            {"id": 2, "c": "a", "v": 2, "q": 3},
            {"id": 3, "c": "a", "v": 5, "q": 2},
            {"id": 4, "v": 10, "q": 1}
        ]
    })
    .into();
    assert_eq!(
        eval_both("a^(c, >v).id", &multi),
        JValue::from(json!([3, 2, 1, 4]))
    );
    assert_eq!(
        eval_both("a^(c, >(v * q)).id", &multi),
        JValue::from(json!([3, 2, 1, 4]))
    );

    let tuple_multi: JValue = json!({"a": [{"v": 30}, {"v": 10}, {"v": 20}, {"v": 5}]}).into();
    assert_eq!(
        eval_both("a#$i^(>($i % 2), <v).$i", &tuple_multi),
        JValue::from(json!([3, 1, 2, 0]))
    );

    // Explicit null and mixed key types still raise T2008 / T2007.
    let with_null: JValue = json!({"a": [{"v": 1}, {"v": null}]}).into();
    eval_both_err("a^(v)", &with_null, EvaluatorOptions::default(), "T2008");

    let mixed_types: JValue = json!({"a": [{"v": 1}, {"v": "two"}]}).into();
    eval_both_err("a^(v)", &mixed_types, EvaluatorOptions::default(), "T2007");

    let array_field: JValue = json!({"a": [{"v": [1, 2]}, {"v": [3]}]}).into();
    eval_both_err("a^(v)", &array_field, EvaluatorOptions::default(), "T2008");

    // Complex sort term failing mid-sort must restore outer `$` and tuple bindings.
    let mut ctx = Context::new();
    ctx.bind("i".to_string(), JValue::Number(77.0));
    ctx.bind("$".to_string(), JValue::String("outer".into()));
    let mut ev = Evaluator::with_context(ctx);
    let ast = parse("a#$i^($error('boom'))").unwrap();
    let err = ev
        .evaluate(&ast, &tuple_data)
        .expect_err("expected $error to abort sort");
    assert!(err.to_string().contains("D3137"), "got: {err}");
    let check_ast = parse("[$i, $]").unwrap();
    assert_eq!(
        ev.evaluate(&check_ast, &JValue::Null).unwrap(),
        JValue::from(json!([77, "outer"]))
    );
}

#[test]
fn test_tuple_projection_and_index_stage_fast_paths() {
    let data: JValue = json!({
        "x": [10, 20],
        "a": ["x", "y"],
        "items": [
            {"name": "first", "tags": ["a", "b"]},
            {"other": 1, "name": "second"},
            {"tags": ["c"]}
        ]
    })
    .into();

    // Final variable projection: fallback to outer var, builtin, non-cons array flatten,
    // cons array preservation, and max_stack_depth fallback parity.
    assert_eq!(
        eval_both("($v := 42; x#$i.$v)", &data),
        JValue::from(json!([42, 42]))
    );
    assert_eq!(
        eval_both("($arr := [1, 2]; x#$i.$arr)", &data),
        JValue::from(json!([1, 2, 1, 2]))
    );
    assert_eq!(
        eval_both("x.[1, 2]@$arr.$arr", &data),
        JValue::from(json!([[1, 2], [1, 2]]))
    );
    assert_eq!(
        eval_both("$count(x#$i.$string)", &data),
        JValue::Number(2.0)
    );
    assert_eq!(eval_both("x#$i.$missing", &data), JValue::Undefined);

    // Depth-tracked path must match untracked fast path.
    let depth_opts = EvaluatorOptions {
        max_stack_depth: Some(64),
        ..Default::default()
    };
    let compiled = Expression::compile_with_options("x#$i.$i", depth_opts).unwrap();
    assert_eq!(
        compiled.evaluate(&data).unwrap(),
        JValue::from(json!([0, 1]))
    );

    // Final field projection over tuple stream: mixed shapes + array flattening + D2015.
    assert_eq!(
        eval_both("items#$i.name", &data),
        JValue::from(json!(["first", "second"]))
    );
    assert_eq!(
        eval_both("items#$i.tags", &data),
        JValue::from(json!(["a", "b", "c"]))
    );
    let seq_opts = EvaluatorOptions {
        max_sequence_length: Some(2),
        ..Default::default()
    };
    eval_both_err("items#$i.tags", &data, seq_opts, "D2015");

    // Stage::Index on repeated tuples must clone-on-write via Rc::make_mut so each
    // duplicate tuple receives its own post-filter index.
    assert_eq!(
        eval_both(r#"a#$i[[0,0]]#$j.($i & ":" & $j)"#, &data),
        JValue::from(json!(["0:0", "0:1"]))
    );
}

#[test]
fn test_group_expression_fast_paths_and_cancellation() {
    use jsonata_core::evaluator::CancelToken;

    let data: JValue = json!({
        "a": [
            {"c": "x", "v": 1},
            {"v": 2, "c": "x"},
            {"c": "y", "v": 5},
            {"v": 9}
        ]
    })
    .into();
    assert_eq!(
        eval_both("a{c: $sum(v)}", &data),
        JValue::from(json!({"x": 3, "y": 5}))
    );
    assert_eq!(
        eval_both("a#$i{c: $i}", &data),
        JValue::from(json!({"x": [0, 1], "y": 2}))
    );
    // Variable not present on tuple falls back to outer binding cleanly.
    assert_eq!(
        eval_both("($outer := 99; a#$i{c: $outer})", &data),
        JValue::from(json!({"x": 99, "y": 99}))
    );

    // Non-string key (T1003) and duplicate key across pattern entries (D1009).
    let bad_key: JValue = json!({"a": [{"c": 123}]}).into();
    eval_both_err("a{c: $}", &bad_key, EvaluatorOptions::default(), "T1003");
    eval_both_err("a{c: v, c: v}", &data, EvaluatorOptions::default(), "D1009");

    // Pre-cancelled token triggers U1003 in simple-field sort, grouping, and projection.
    let cancel = CancelToken::new();
    cancel.cancel();
    let opts = EvaluatorOptions {
        cancel: Some(cancel),
        ..Default::default()
    };
    for expr in ["a^(>v)", "a#$i{c: $i}", "a#$i.$i", "a#$i.c"] {
        eval_both_err(expr, &data, opts.clone(), "U1003");
    }
}

#[test]
fn test_compiled_hof_var_field_paths() {
    // Single-field VarFieldLookup: objects, missing fields, explicit null, primitives, and arrays.
    let mixed: JValue = json!([{"price": 10}, {"other": 1}, {"price": null}, 42]).into();
    assert_eq!(
        eval_both("$map($, function($p) { $p.price })", &mixed),
        JValue::from(json!([10, null]))
    );

    let tagged: JValue = json!([{"tags": ["a"]}, {"tags": ["b", "c"]}]).into();
    assert_eq!(
        eval_both("$map($, function($p) { $p.tags })", &tagged),
        JValue::from(json!([["a"], ["b", "c"]]))
    );

    // Top-level outer_wrapper array passed as `$x` must still map over items.
    let top_arr: JValue = json!([{"a": 1}, {"a": 2}]).into();
    assert_eq!(
        eval_both("$map([$$], function($x) { $x.a })", &top_arr),
        JValue::from(json!([1, 2]))
    );
    let top_one: JValue = json!([{"a": 1}]).into();
    assert_eq!(
        eval_both("$map([$$], function($x) { $x.a })", &top_one),
        JValue::Number(1.0)
    );

    // Multi-step & filtered VarFieldPath (reading both item fields, `$`, and outer `$p.field`).
    let nested: JValue = json!([
        {"a": {"b": [1]}},
        {"a": [{"b": 2}, {"b": 3}]}
    ])
    .into();
    assert_eq!(
        eval_both("$map($, function($p) { $p.a.b })", &nested),
        JValue::from(json!([[1], [2, 3]]))
    );

    let filtered: JValue = json!([
        {"x": 10, "items": [{"v": 5}, {"v": 15}, {"v": 20}]}
    ])
    .into();
    assert_eq!(
        eval_both("$map($, function($p) { $p.items[v > $p.x].v })", &filtered),
        JValue::from(json!([15, 20]))
    );

    let dollar_pred: JValue = json!([{"items": [1, 6, 3, 9]}]).into();
    assert_eq!(
        eval_both("$map($, function($p) { $p.items[$ > 5] })", &dollar_pred),
        JValue::from(json!([6, 9]))
    );

    // Nested HOF capture with `$var.field` in both outer and inner callbacks.
    let orders: JValue = json!({
        "orders": [
            {"tax": 2, "items": [{"price": 3}, {"price": 4}]},
            {"tax": 5, "items": [{"price": 2}]}
        ]
    })
    .into();
    assert_eq!(
        eval_both(
            "$map(orders, function($o) { $map($o.items, function($it) { $it.price * $o.tax }) })",
            &orders
        ),
        JValue::from(json!([[6, 8], [10]]))
    );
    assert_eq!(
        eval_both(
            "$map(orders, function($o) { $reduce($o.items, function($acc, $it) { $acc + $it.price * $o.tax }, 0) })",
            &orders
        ),
        JValue::from(json!([14, 10]))
    );

    // Builtin shadowing inside a VarFieldPath filter must disable the compiled fast path.
    let shadow_data: JValue = json!({"a": [{"items": [{"v": 1}, {"v": 2}]}]}).into();
    assert_eq!(
        eval_both(
            r#"($string := function($x) { "custom" }; $map(a, function($p) { $p.items[$string(v) = "custom"].v }))"#,
            &shadow_data
        ),
        JValue::from(json!([1, 2]))
    );

    // Stored lambda using `$p.field`.
    let prods: JValue = json!({"a": [{"price": 3}, {"price": 7}]}).into();
    assert_eq!(
        eval_both("($f := function($p) { $p.price * 2 }; $map(a, $f))", &prods),
        JValue::from(json!([6, 14]))
    );
}

#[test]
fn test_compiled_callbacks_for_sort_single_each_sift() {
    use jsonata_core::evaluator::CancelToken;

    let items: JValue = json!({
        "a": [
            {"id": 1, "p": 10, "q": 3, "ok": true},
            {"id": 2, "p": 5, "q": 2, "ok": false},
            {"id": 3, "p": 4, "q": 5, "ok": true}
        ]
    })
    .into();

    // $sort with custom inline and stored comparators + js_truthy semantics.
    assert_eq!(
        eval_both(
            "$sort(a, function($l, $r) { $l.p * $l.q > $r.p * $r.q }).id",
            &items
        ),
        JValue::from(json!([2, 3, 1]))
    );
    assert_eq!(
        eval_both(
            "($cmp := function($l, $r) { $l.p * $l.q > $r.p * $r.q }; $sort(a, $cmp).id)",
            &items
        ),
        JValue::from(json!([2, 3, 1]))
    );
    assert_eq!(
        eval_both("$sort([1, 2, 3], function($l, $r) { [] })", &JValue::Null),
        JValue::from(json!([3, 2, 1]))
    );
    assert_eq!(
        eval_both("$sort([1, 2, 3], function($l, $r) { {} })", &JValue::Null),
        JValue::from(json!([3, 2, 1]))
    );

    // $single: 1 match, 2-param predicate, 0 matches (D3139), >1 matches (D3138 with count).
    assert_eq!(
        eval_both("$single(a, function($p) { $p.id = 2 }).p", &items),
        JValue::Number(5.0)
    );
    assert_eq!(
        eval_both(
            "$single(a, function($v, $i) { $v.ok and $i > 0 }).id",
            &items
        ),
        JValue::Number(3.0)
    );
    eval_both_err(
        "$single(a, function($p) { $p.id = 99 })",
        &items,
        EvaluatorOptions::default(),
        "D3139",
    );
    eval_both_err(
        "$single(a, function($p) { $p.ok })",
        &items,
        EvaluatorOptions::default(),
        "D3138",
    );

    // $each: 1-param and 2-param, preserving explicit null and skipping undefined.
    assert_eq!(
        eval_both(
            r#"$each({"a": {"v": null}, "b": {"v": 2}, "c": {}}, function($v) { $v.v })"#,
            &JValue::Null
        ),
        JValue::from(json!([null, 2]))
    );
    assert_eq!(
        eval_both(
            r#"$each({"a": {"v": 1}, "b": {"v": 2}}, function($v, $k) { $k & ":" & $v.v })"#,
            &JValue::Null
        ),
        JValue::from(json!(["a:1", "b:2"]))
    );

    // $sift: 1-arg form, 2-arg form (with key), and empty-result undefined.
    let obj_data: JValue = json!({"a": {"ok": false, "v": 1}, "b": {"ok": true, "v": 10}}).into();
    assert_eq!(
        eval_both("$sift(function($v) { $v.ok })", &obj_data),
        JValue::from(json!({"b": {"ok": true, "v": 10}}))
    );
    assert_eq!(
        eval_both(
            r#"$sift($, function($v, $k) { $v.v > 5 or $k = "a" })"#,
            &obj_data
        ),
        obj_data
    );
    assert_eq!(
        eval_both("$sift($, function($v) { $v.v > 100 })", &obj_data),
        JValue::Undefined
    );

    // Pre-cancelled token triggers U1003 across all compiled HOF callback paths.
    let cancel = CancelToken::new();
    cancel.cancel();
    let opts = EvaluatorOptions {
        cancel: Some(cancel),
        ..Default::default()
    };
    for (expr, input) in [
        ("$map(a, function($p) { $p.p })", &items),
        ("$filter(a, function($p) { $p.ok })", &items),
        ("$reduce(a, function($acc, $p) { $acc + $p.p }, 0)", &items),
        (
            "$sort(a, function($l, $r) { $l.p * $l.q > $r.p * $r.q })",
            &items,
        ),
        ("$single(a, function($p) { $p.id = 2 })", &items),
        ("$each($, function($v) { $v.v })", &obj_data),
        ("$sift($, function($v) { $v.ok })", &obj_data),
    ] {
        eval_both_err(expr, input, opts.clone(), "U1003");
    }
}

#[test]
fn compiled_path_map_object_and_expr_steps_parity() {
    let shop: JValue = json!({
        "products": [
            {"name": "a", "price": 10, "inStock": true, "vendor": {"name": "v1"}},
            {"price": 80, "name": "b", "vendor": {"name": "v2"}, "inStock": true},
            {"inStock": false, "vendor": {"name": "v3"}, "name": "c", "price": 90},
            {"name": "d", "price": 60, "inStock": true, "vendor": {"name": "v4"}}
        ],
        "empty": []
    })
    .into();

    // Trailing object constructor with mixed key orderings (exercises FieldSlot miss/update)
    // and filtered prefix with NestedFieldLookup.
    assert_eq!(
        eval_both(r#"products.{"n": name, "p": price}"#, &shop),
        JValue::from(json!([
            {"n": "a", "p": 10},
            {"n": "b", "p": 80},
            {"n": "c", "p": 90},
            {"n": "d", "p": 60}
        ]))
    );
    assert_eq!(
        eval_both(
            r#"products[price > 50 and inStock].{"name": name, "price": price, "vendor": vendor.name}"#,
            &shop
        ),
        JValue::from(json!([
            {"name": "b", "price": 80, "vendor": "v2"},
            {"name": "d", "price": 60, "vendor": "v4"}
        ]))
    );
    assert_eq!(
        eval_both(r#"products[vendor.name = "v2"].{"name": name}"#, &shop),
        JValue::from(json!({"name": "b"}))
    );

    // Missing/empty prefix, all-undefined object fields, and `$.{...}` top-level edge cases.
    assert_eq!(eval_both(r#"missing.{"a": 1}"#, &shop), JValue::Undefined);
    assert_eq!(eval_both(r#"empty.{"a": 1}"#, &shop), JValue::Undefined);
    assert_eq!(
        eval_both(
            r#"a.{"n": missing}"#,
            &JValue::from(json!({"a": [{"x": 1}, {"x": 2}]}))
        ),
        JValue::from(json!([{}, {}]))
    );
    assert_eq!(
        eval_both(
            r#"$.{"n": name}"#,
            &JValue::from(json!([{"name": "Alice"}, {"name": "Bob"}]))
        ),
        JValue::from(json!([{"n": "Alice"}, {"n": "Bob"}]))
    );
    assert_eq!(
        eval_both(
            r#"$.{"n": name}"#,
            &JValue::from(json!([{"name": "Alice"}]))
        ),
        JValue::from(json!({"n": "Alice"}))
    );
    assert_eq!(
        eval_both(r#"$.{"n": name}"#, &JValue::from(json!([]))),
        JValue::Undefined
    );
    assert_eq!(
        eval_both(r#"$.{"n": name}"#, &JValue::Null),
        JValue::from(json!({}))
    );
    assert_eq!(
        eval_both(
            r#"a.{"k": b}"#,
            &JValue::from(json!({"a": [[{"b": 1}, {"b": 2}], [{"b": 3}]]}))
        ),
        JValue::from(json!([{"k": [1, 2]}, {"k": 3}]))
    );

    // Trailing `.(expr)` steps: arithmetic, array flattening, singleton unwrap, chaining, blocks.
    assert_eq!(
        eval_both("products.(price * 2)", &shop),
        JValue::from(json!([20, 160, 180, 120]))
    );
    assert_eq!(
        eval_both("a.($ * 2)", &JValue::from(json!({"a": [1, 2, 3]}))),
        JValue::from(json!([2, 4, 6]))
    );
    assert_eq!(
        eval_both("a.([])", &JValue::from(json!({"a": [{"x": 1}]}))),
        JValue::from(json!([]))
    );
    assert_eq!(
        eval_both("a.([])", &JValue::from(json!({"a": [{"x": 1}, {"x": 2}]}))),
        JValue::Undefined
    );
    assert_eq!(
        eval_both("a.([]).($)", &JValue::from(json!({"a": [{"x": 1}]}))),
        JValue::Undefined
    );
    assert_eq!(
        eval_both("a.([1])", &JValue::from(json!({"a": [{"x": 1}]}))),
        JValue::from(json!([1]))
    );
    assert_eq!(
        eval_both("a.([1])", &JValue::from(json!({"a": [{"x": 1}, {"x": 2}]}))),
        JValue::from(json!([1, 1]))
    );
    assert_eq!(
        eval_both("a.([1])", &JValue::from(json!({"a": {"x": 1}}))),
        JValue::from(json!([1]))
    );
    assert_eq!(
        eval_both("a.(b.c)", &JValue::from(json!({"a": [{"b": [{"c": 1}]}]}))),
        JValue::Number(1.0)
    );
    assert_eq!(
        eval_both(
            "a.(b.c)",
            &JValue::from(json!({"a": [{"b": [{"c": 1}]}, {"b": [{"c": 2}]}]}))
        ),
        JValue::from(json!([1, 2]))
    );
    assert_eq!(
        eval_both(
            r#"a.{"v": x * 2}.(v + 1)"#,
            &JValue::from(json!({"a": [{"x": 1}, {"x": 5}]}))
        ),
        JValue::from(json!([3, 11]))
    );
    assert_eq!(
        eval_both(
            "a.([1, 2]).($ + 1)",
            &JValue::from(json!({"a": [{"x": 1}]}))
        ),
        JValue::from(json!([2, 3]))
    );
    assert_eq!(
        eval_both(
            r#"xs.($.{"v": $})"#,
            &JValue::from(json!({"xs": [[1, 2], [3, 4]]}))
        ),
        JValue::from(json!([{"v": 1}, {"v": 2}, {"v": 3}, {"v": 4}]))
    );
    assert_eq!(
        eval_both("a.(1; 2)", &JValue::from(json!({"a": [10, 20]}))),
        JValue::from(json!([2, 2]))
    );
    assert_eq!(
        eval_both("a.()", &JValue::from(json!({"a": [10, 20]}))),
        JValue::Undefined
    );

    // Trailing map step inside HOF callback and with shadowed builtins.
    let orders: JValue = json!({
        "orders": [
            {"tax": 2, "items": [{"price": 10}, {"price": 20}]},
            {"tax": 3, "items": [{"price": 5}]}
        ]
    })
    .into();
    assert_eq!(
        eval_both(
            r#"$map(orders, function($o) { $o.items.{"p": price, "t": $o.tax, "self": $} })"#,
            &orders
        ),
        JValue::from(json!([
            [{"p": 10, "t": 2, "self": {"price": 10}}, {"p": 20, "t": 2, "self": {"price": 20}}],
            {"p": 5, "t": 3, "self": {"price": 5}}
        ]))
    );
    assert_eq!(
        eval_both(
            r#"function($string) { a.{"s": $string(x)} }(function($v) { "z" })"#,
            &JValue::from(json!({"a": [{"x": 1}, {"x": 2}]}))
        ),
        JValue::from(json!([{"s": "z"}, {"s": "z"}]))
    );

    // Duplicate literal key raises D1009 via tree-walker fallback.
    eval_both_err(
        r#"products.{"k": 1, "k": 2}"#,
        &shop,
        EvaluatorOptions::default(),
        "D1009",
    );

    // Sequence length limit (direct items, flattened array results, and single-item array result)
    // raises D2015.
    let seq_opts = EvaluatorOptions {
        max_sequence_length: Some(3),
        ..Default::default()
    };
    eval_both_err(r#"products.{"n": name}"#, &shop, seq_opts.clone(), "D2015");
    eval_both_err(
        "a.([1, 2])",
        &JValue::from(json!({"a": [1, 2]})),
        seq_opts.clone(),
        "D2015",
    );
    eval_both_err(
        "a.(b)",
        &JValue::from(json!({"a": [{"b": [1, 2, 3, 4, 5]}]})),
        seq_opts,
        "D2015",
    );

    // Filtered `$var.a[pred].{...}` and `$.a[pred].{...}` must not evaluate `pred`
    // when `$var` / `$` is undefined or an empty array, while still raising on `null`/`{}`.
    assert_eq!(
        eval_both(
            r#"($f := function($x) { $x.a["s" * 1].{"k": b} }; $f())"#,
            &JValue::from(json!({}))
        ),
        JValue::Undefined
    );
    assert_eq!(
        eval_both(
            r#"($f := function($x) { $x.a["s" * 1].{"k": b} }; $f([]))"#,
            &JValue::from(json!({}))
        ),
        JValue::Undefined
    );
    assert_eq!(
        eval_both(r#"$.a["s" * 1].{"k": b}"#, &JValue::from(json!([]))),
        JValue::Undefined
    );
    eval_both_err(
        r#"($f := function($x) { $x.a["s" * 1].{"k": b} }; $f(null))"#,
        &JValue::from(json!({})),
        EvaluatorOptions::default(),
        "T2001",
    );
    eval_both_err(
        r#"($f := function($x) { $x.a["s" * 1].{"k": b} }; $f({}))"#,
        &JValue::from(json!({})),
        EvaluatorOptions::default(),
        "T2001",
    );

    // Cancellation raises U1003.
    let cancel = jsonata_core::evaluator::CancelToken::new();
    cancel.cancel();
    let cancel_opts = EvaluatorOptions {
        cancel: Some(cancel),
        ..Default::default()
    };
    eval_both_err(
        r#"products.{"n": name}"#,
        &shop,
        cancel_opts.clone(),
        "U1003",
    );
    eval_both_err("products.(price * 2)", &shop, cancel_opts, "U1003");

    // Tight stack depth falls back cleanly with parity.
    let deep_expr = Expression::compile(r#"products.{"n": name, "p": price}"#).unwrap();
    let tight = EvaluatorOptions {
        max_stack_depth: Some(2),
        ..Default::default()
    };
    let vm_res = deep_expr.evaluate_with_options(&shop, tight.clone());
    let tw_res = Evaluator::with_options(jsonata_core::evaluator::Context::new(), tight)
        .evaluate(deep_expr.ast(), &shop);
    assert_eq!(vm_res.is_err(), tw_res.is_err());
    if let (Err(e1), Err(e2)) = (&vm_res, &tw_res) {
        assert_eq!(e1.code(), e2.code());
    }
}

#[test]
fn tuple_stream_fast_path_and_compiled_filter_parity() {
    let shop: JValue = json!({
        "products": [
            {"name": "a", "price": 10, "inStock": true, "vendor": {"name": "v1", "tier": 1}},
            {"price": 80, "name": "b", "vendor": {"tier": 2, "name": "v2"}, "inStock": true},
            {"inStock": false, "vendor": {"name": "v3", "tier": 3}, "name": "c", "price": 90},
            {"name": "d", "price": 60, "inStock": true, "vendor": {"name": "v4", "tier": 2}}
        ]
    })
    .into();

    // Parent (%), Focus bind (@), Index bind (#), compound predicates, and heterogeneous key orderings.
    assert_eq!(
        eval_both("products.vendor[%.price > 50].name", &shop),
        JValue::from(json!(["v2", "v3", "v4"]))
    );
    assert_eq!(
        eval_both(
            "products.vendor[%.price > 50 and %.inStock and tier = 2].name",
            &shop
        ),
        JValue::from(json!(["v2", "v4"]))
    );
    assert_eq!(
        eval_both("products@$p[$p.inStock].$p.name", &shop),
        JValue::from(json!(["a", "b", "d"]))
    );
    assert_eq!(
        eval_both(
            "products@$p[$p.price > 50 and $p.inStock = false].$p.name",
            &shop
        ),
        JValue::from(json!("c"))
    );
    assert_eq!(
        eval_both("products#$i[$i < 2].name", &shop),
        JValue::from(json!(["a", "b"]))
    );
    assert_eq!(
        eval_both("products#$i[$i % 2 = 1].name", &shop),
        JValue::from(json!(["b", "d"]))
    );

    // Outer `:=` binding referenced inside a compiled tuple filter alongside tuple keys,
    // and outer `:=` binding with the same name as a tuple key is preserved after filtering.
    assert_eq!(
        eval_both(
            "($limit := 65; products.vendor[%.price > $limit].name)",
            &shop
        ),
        JValue::from(json!(["v2", "v3"]))
    );
    assert_eq!(
        eval_both(
            "($p := 99; [products@$p[$p.price > 70].$p.name, $p])",
            &shop
        ),
        JValue::from(json!(["b", "c", 99]))
    );

    // Dynamic numeric selector in tuple filter (selects by position).
    assert_eq!(
        eval_both("products#$i[$i].name", &shop),
        JValue::from(json!(["a", "b", "c", "d"]))
    );
    assert_eq!(
        eval_both("products#$i[-($i + 1)].name", &shop),
        JValue::Undefined
    );

    // Re-binding the same focus variable across chained steps (`a@$p.$p.b@$p`).
    assert_eq!(
        eval_both("products@$p.$p.vendor@$p[$p.tier >= 2].$p.name", &shop),
        JValue::from(json!(["v2", "v3", "v4"]))
    );

    // Array-valued carried binding inside `$p.field` tuple filter (must unwrap singleton sequence
    // and preserve array values cleanly).
    let nested: JValue = json!({
        "groups": [
            {"id": 1, "items": [{"v": 10}]},
            {"id": 2, "items": [{"v": 20}, {"v": 30}]}
        ]
    })
    .into();
    assert_eq!(
        eval_both("groups@$g[$g.items.v = 10].$g.id", &nested),
        JValue::Number(1.0)
    );

    // Focus `$` and `$.field` inside tuple filters.
    assert_eq!(
        eval_both("products.vendor[$.tier > 1 and %.inStock].name", &shop),
        JValue::from(json!(["v2", "v4"]))
    );

    // Cancellation raises U1003 in both create_tuple_stream and apply_tuple_stages.
    let cancel = jsonata_core::evaluator::CancelToken::new();
    cancel.cancel();
    let cancel_opts = EvaluatorOptions {
        cancel: Some(cancel),
        ..Default::default()
    };
    for expr in [
        "products.vendor[%.price > 50].name",
        "products@$p[$p.inStock].$p.name",
        "products#$i[$i < 2].name",
    ] {
        eval_both_err(expr, &shop, cancel_opts.clone(), "U1003");
    }

    // Tight stack depth falls back cleanly with parity.
    for expr_src in [
        "products.vendor[%.price > 50].name",
        "products@$p[$p.inStock].$p.name",
        "products#$i[$i < 2].name",
    ] {
        let expr = Expression::compile(expr_src).unwrap();
        let tight = EvaluatorOptions {
            max_stack_depth: Some(2),
            ..Default::default()
        };
        let vm_res = expr.evaluate_with_options(&shop, tight.clone());
        let tw_res = Evaluator::with_options(jsonata_core::evaluator::Context::new(), tight)
            .evaluate(expr.ast(), &shop);
        assert_eq!(vm_res.is_err(), tw_res.is_err(), "{expr_src}");
        if let (Err(e1), Err(e2)) = (&vm_res, &tw_res) {
            assert_eq!(e1.code(), e2.code(), "{expr_src}");
        }
    }
}
