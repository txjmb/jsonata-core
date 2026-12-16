"""Regression tests for the December 2026 orjson-style review.

Trail of Bits and OpenAI disclosed unpatched flaws in orjson: a key cache
that compares only a 64-bit hash, so `loads` can return the wrong object key,
and heap overflows in `dumps`. `jsonatapy.json_loads` and `json_dumps` used
to switch to orjson whenever it was installed, so they carried those flaws.
They now always use the standard library.

Separately, deeply nested JSON text read by the extension (simd-json reads up
to 1024 levels) used to overflow a small thread stack and abort the process.

The crash cases run in a subprocess, since a regression would take the test
runner down with it.
"""

import ast
import json
import subprocess
import sys
import textwrap

import jsonatapy
import pytest


def _run(code):
    return subprocess.run(
        [sys.executable, "-c", textwrap.dedent(code)],
        capture_output=True,
        text=True,
        timeout=120,
    )


def test_json_helpers_ignore_installed_orjson():
    # A stand-in orjson that fails loudly if anything calls it.
    proc = _run(
        """
        import sys, types
        fake = types.ModuleType("orjson")
        def boom(*args, **kwargs):
            raise AssertionError("jsonatapy called orjson")
        fake.loads = fake.dumps = boom
        sys.modules["orjson"] = fake
        import jsonatapy
        assert jsonatapy.json_loads('{"a": [1, 2]}') == {"a": [1, 2]}
        assert jsonatapy.json_dumps({"a": [1, 2]}) == '{"a": [1, 2]}'
        print("ok")
        """
    )
    assert proc.returncode == 0, proc.stderr
    assert proc.stdout.strip() == "ok"


def test_json_loads_keeps_every_key():
    # The published orjson cache-collision example: after reading "admin",
    # orjson 3.13.0 reads this key back as "admin".
    assert jsonatapy.json_loads(b'{"admin":false}') == {"admin": False}
    payload = b'{"group:tkim2bobgfja6gmln7n":true}'
    assert jsonatapy.json_loads(payload) == json.loads(payload)


def test_json_dumps_round_trips_mixed_and_nested_lists():
    # The shapes behind orjson's serialization overflows: deep lists, and
    # lists of strings followed by floats.
    nested = []
    for _ in range(200):
        nested = [nested]
    mixed = ["x" * 64] * 50 + [1.0000000000000002e-300] * 50
    for value in (nested, mixed):
        assert json.loads(jsonatapy.json_dumps(value)) == value


@pytest.mark.parametrize(
    "call",
    [
        "jsonatapy.JsonataData.from_json(text)",
        'jsonatapy.compile("$").evaluate_json(text)',
    ],
)
@pytest.mark.parametrize("shape", ["arrays", "objects"])
def test_deep_json_text_on_a_small_thread_stack(call, shape):
    proc = _run(
        f"""
        import threading, jsonatapy
        results = []
        def run():
            for depth in (1000, 1024, 2000):
                if "{shape}" == "arrays":
                    text = "[" * depth + "]" * depth
                else:
                    text = '{{"a":' * depth + "1" + "}}" * depth
                try:
                    {call}
                    results.append("ok")
                except ValueError:
                    results.append("error")
        threading.stack_size(512 * 1024)
        t = threading.Thread(target=run)
        t.start()
        t.join()
        print(results)
        """
    )
    assert proc.returncode == 0, proc.stderr
    results = ast.literal_eval(proc.stdout.strip())
    # simd-json (the default build) reads 1000 and 1024 levels; serde_json
    # alone stops at 128. Either way it must not crash, and 2000 is refused.
    assert results[0] in ("ok", "error") and results[1] in ("ok", "error")
    assert results[2] == "error"
