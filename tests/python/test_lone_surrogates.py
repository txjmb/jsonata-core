"""Unpaired surrogates (half of a UTF-16 surrogate pair, such as '\\ud800').

jsonata-js keeps a `\\u` escape for half a pair as one character. The engine holds a stand-in
for it (see src/surrogate.rs) and turns it back into the surrogate in a Python `str` and in
JSON output. Expected values were produced by jsonata-js 2.3.2. Every evaluation runs on the
default path and on the forced tree-walker.

A Python `str` in the input can hold one too, but the engine does not accept it there: it is
rejected with one ValueError, wherever it is.
"""

import json
import os
import subprocess
import sys

import jsonatapy
import pytest

LONE = json.loads('"\\ud800"')


@pytest.fixture(params=[False, True], ids=["vm_preferred", "forced_tree_walker"])
def engine(request):
    jsonatapy._set_force_tree_walker(request.param)
    yield request.param
    jsonatapy._set_force_tree_walker(False)


@pytest.mark.parametrize(
    "expr, expected",
    [
        ("$length('a\\uD800b')", 3),
        ("$length('\\uD83D\\uDE00\\uD83D')", 2),
        ("$length('\\uD800\\u0041')", 2),
        ("'\\uD800\\u0041'", "\ud800A"),
        ("$pad('x', 5, '\\uD800')", "x\ud800\ud800\ud800\ud800"),
        ("$substring('\\uDC00\\uD800a', 0, 2)", "\udc00\ud800"),
        ("$split('a\\uD800b', '')", ["a", "\ud800", "b"]),
        ("{'k\\uDFFF': '\\uD800'}", {"k\udfff": "\ud800"}),
        (
            "[{'\\uD800': 1}, {'\\uD800': 2, 'b\\uDC00': 3}]",
            [{"\ud800": 1}, {"\ud800": 2, "b\udc00": 3}],
        ),
        ("$string({'a': '\\uD800'})", '{"a":"\\ud800"}'),
        ("$length(«a\\uD800b»)", 3),
        # Two halves joined make a pair: one character in the Python str.
        ("'\\uD83D' & '\\uDE00'", "\U0001f600"),
    ],
)
def test_expression_results(engine, expr, expected):
    assert jsonatapy.compile(expr).evaluate(None) == expected


def test_host_function_gets_the_surrogate_in_keys_next_to_a_function(engine):
    seen = []
    expr = jsonatapy.compile("$f({'k\\uD800': function(){1}})").register(
        "f", lambda d: seen.append(list(d)) or 1
    )
    assert expr.evaluate({}) == 1
    assert seen == [["k\ud800"]]


def test_error_message_shows_the_surrogate_as_an_escape(engine):
    with pytest.raises(ValueError, match=r"D3137: x\\ud800"):
        jsonatapy.compile("$error('x\\uD800')").evaluate(None)


def test_json_output_escapes_it(engine):
    assert jsonatapy.compile("['\\uD800']").evaluate_json("null") == '["\\ud800"]'
    assert jsonatapy.compile("'\\uD800'").evaluate_json_or_none(None) == '"\\ud800"'


@pytest.mark.parametrize("expr", ["$encodeUrl('\\uD800')", "$encodeUrlComponent('a\\uDC00')"])
def test_url_encoding_raises_d3140(engine, expr):
    with pytest.raises(ValueError, match="D3140"):
        jsonatapy.compile(expr).evaluate(None)


def test_host_function_receives_the_surrogate(engine):
    seen = []
    expr = jsonatapy.compile("$f('a\\uD800')").register("f", lambda s: seen.append(s) or len(s))
    assert expr.evaluate({}) == 2
    assert seen == ["a\ud800"]


def _input_error(call):
    with pytest.raises(ValueError, match="unpaired surrogate '\\\\ud800' at position 1"):
        call()


@pytest.mark.parametrize(
    "call",
    [
        lambda: jsonatapy.compile("x").evaluate({"x": "a" + LONE}),
        lambda: jsonatapy.compile("x.y").evaluate({"x": {"y": "a" + LONE}}),
        lambda: jsonatapy.compile("$keys(x)").evaluate({"x": {"a" + LONE: 1}}),
        lambda: jsonatapy.compile("$").evaluate("a" + LONE),
        lambda: jsonatapy.compile("$v").evaluate({}, {"v": "a" + LONE}),
        lambda: jsonatapy.compile("$v").evaluate({}, {"v": "a" + LONE, "f": len}),
        lambda: jsonatapy.JsonataData({"x": ["a" + LONE]}),
        lambda: jsonatapy.evaluate("x", {"x": "a" + LONE}),
    ],
    ids=[
        "field",
        "lazy-nested",
        "lazy-key",
        "top-level",
        "binding",
        "binding-with-fn",
        "data",
        "module",
    ],
)
def test_input_raises_one_value_error(engine, call):
    _input_error(call)


def test_eager_input_error_keeps_the_codec_error_as_cause():
    with pytest.raises(ValueError) as info:
        jsonatapy.JsonataData({"x": LONE})
    assert isinstance(info.value.__cause__, UnicodeEncodeError)


def test_host_function_result_raises_value_error(engine):
    expr = jsonatapy.compile("$f()").register("f", lambda: "a" + LONE)
    with pytest.raises(ValueError, match="unpaired surrogate"):
        expr.evaluate({})


def test_unread_field_is_not_converted(engine):
    assert jsonatapy.compile("y").evaluate({"x": LONE, "y": 1}) == 1


def test_cli_raw_output_prints_replacement_character():
    # UTF-8 stdout everywhere: a Windows console's default code page has no
    # U+FFFD, which is a limit of that console, not of this output.
    env = {**os.environ, "PYTHONIOENCODING": "utf-8"}
    result = subprocess.run(
        [sys.executable, "-m", "jsonatapy", "-n", "-r", "'a\\uD800b'"],
        capture_output=True,
        encoding="utf-8",
        env=env,
    )
    assert result.returncode == 0, result.stderr
    assert result.stdout == "a�b\n"


# A regex without `u` matches UTF-16 code units, so it can split an emoji from the input in
# two, and each half comes back as a lone surrogate (#341). Expected values from jsonata-js
# 2.3.2.
@pytest.mark.parametrize(
    "expr, expected",
    [
        ("$match(s, /./).match", ["a", "\ud83d", "\ude00"]),
        ("$split(s, /\\uDE00/)", ["a\ud83d", ""]),
        ("$replace(s, /[\\uD800-\\uDFFF]/, '')", "a"),
        ("$replace(s, /\\uDE00/, '\\uDE01')", "a\U0001f601"),
        ("$match(s, /\\uDE00/).index", 2),
        ("$contains(s, /^.$/)", False),
    ],
)
def test_regex_splits_an_astral_character(engine, expr, expected):
    data = {"s": "a\U0001f600"}
    assert jsonatapy.compile(expr).evaluate(data) == expected
