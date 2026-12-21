"""Regression tests for Python bindings and CLI security/correctness fixes."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import jsonatapy
import pytest


def test_field_name_pool_overflow_preserves_both_block_results() -> None:
    """A 65,537th field name must not wrap around to the first field."""
    left = ";".join(f"f{i}" for i in range(32_768))
    right = ";".join(f"f{i}" for i in range(32_768, 65_537))
    expr = jsonatapy.compile(f"[({left}),({right})]")
    data = {"f0": "wrong", "f32767": "left", "f65536": "right"}
    assert expr.evaluate(data) == ["left", "right"]


@pytest.mark.parametrize("force_tw", [False, True], ids=["vm", "tree_walker"])
def test_ieee754_i64_max_boundary_does_not_truncate(force_tw: bool) -> None:
    """2**63 (9223372036854775808.0) must not saturate to i64::MAX (2**63 - 1)."""
    jsonatapy._set_force_tree_walker(force_tw)
    try:
        # 2**63 is exact in IEEE-754 f64 (9223372036854775808.0)
        res = jsonatapy.compile("$power(2, 63)").evaluate(None)
        assert res == float(2**63)
        assert res != 2**63 - 1
        assert isinstance(res, float)

        # -2**63 (-9223372036854775808) IS exact in i64
        neg = jsonatapy.compile("-$power(2, 63)").evaluate(None)
        assert neg == -(2**63)
    finally:
        jsonatapy._set_force_tree_walker(False)


def test_heterogeneous_object_array_conversion() -> None:
    """Arrays of heterogeneous objects should round-trip accurately with adaptive fallback."""
    data = [{f"k{i}": i, f"extra{i}": i * 2} for i in range(40)]
    res = jsonatapy.compile("$").evaluate(data)
    assert res == data


@pytest.mark.parametrize(
    "call",
    [
        lambda: jsonatapy.compile("'\ud800'"),
        lambda: jsonatapy.JsonataExpression.compile("'\ud800'"),
        lambda: jsonatapy.evaluate("'\ud800'", {}),
        lambda: jsonatapy.JsonataData.from_json('"\ud800"'),
        lambda: jsonatapy.compile("$").evaluate_json('"\ud800"'),
        lambda: jsonatapy.compile("$").evaluate_json_or_none('"\ud800"'),
    ],
    ids=[
        "compile",
        "JsonataExpression.compile",
        "evaluate",
        "JsonataData.from_json",
        "evaluate_json",
        "evaluate_json_or_none",
    ],
)
def test_unpaired_surrogates_raise_value_error_consistently(call) -> None:
    """Every Python string entry point should surface ValueError (not bare UnicodeEncodeError)."""
    with pytest.raises(ValueError, match="unpaired surrogate") as exc_info:
        call()
    assert isinstance(exc_info.value.__cause__, UnicodeEncodeError)


def test_async_host_function_coroutine_is_closed_cleanly() -> None:
    """Rejecting an async def host function should close its coroutine (no RuntimeWarning)."""

    async def bad_async() -> int:
        return 1

    expr = jsonatapy.compile("$bad()").register("bad", bad_async)
    with pytest.raises(ValueError, match=r"synchronous|coroutine|async"):
        expr.evaluate({})


def test_cli_non_utf8_files_exit_two(tmp_path: Path) -> None:
    """Invalid UTF-8 expression or input files should exit 2 cleanly instead of traceback."""
    bad_file = tmp_path / "bad.bin"
    bad_file.write_bytes(b"\xff\xfe\x00\x01")

    res_expr = subprocess.run(
        [sys.executable, "-m", "jsonatapy", "-n", "-f", str(bad_file)],
        capture_output=True,
        text=True,
    )
    assert res_expr.returncode == 2
    assert "could not read expression file" in res_expr.stderr

    res_input = subprocess.run(
        [sys.executable, "-m", "jsonatapy", "$", str(bad_file)],
        capture_output=True,
        text=True,
    )
    assert res_input.returncode == 2
    assert "could not read input file" in res_input.stderr


def test_cli_deeply_nested_json_input_exits_three() -> None:
    """Deeply nested JSON exceeding parser recursion limits should exit 3 cleanly."""
    deep = "[" * 2000 + "]" * 2000
    res = subprocess.run(
        [sys.executable, "-m", "jsonatapy", "$"],
        input=deep,
        capture_output=True,
        text=True,
    )
    assert res.returncode == 3
    assert "invalid JSON input" in res.stderr


def test_cli_json_loads_recursion_error_exits_three(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """RecursionError raised by Python's json.loads must exit 3 cleanly on every Python version."""
    from jsonatapy._cli import run as cli_run

    def _boom(*_args, **_kwargs):
        raise RecursionError("maximum recursion depth exceeded")

    monkeypatch.setattr(cli_run.json, "loads", _boom)
    monkeypatch.setattr(cli_run.sys, "stdin", type("S", (), {"read": staticmethod(lambda: "[]")})())
    assert cli_run.run(["$"]) == 3
    assert "invalid JSON input" in capsys.readouterr().err


@pytest.mark.parametrize("force_tw", [False, True], ids=["vm", "tree_walker"])
def test_timeout_triggers_after_slow_host_function(force_tw: bool) -> None:
    """A handful of slow host calls must trip D1012 rather than slipping between strided checks."""
    import time

    jsonatapy._set_force_tree_walker(force_tw)
    try:
        calls = 0

        def slow() -> int:
            nonlocal calls
            calls += 1
            time.sleep(0.05)
            return 1

        expr = jsonatapy.compile("[1,2,3].($slow())").register("slow", slow)
        with pytest.raises(ValueError, match="D1012"):
            expr.evaluate(None, timeout=10)
        assert calls == 1
    finally:
        jsonatapy._set_force_tree_walker(False)
