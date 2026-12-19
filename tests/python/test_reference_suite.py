"""
Test adapter for the JSONata reference test suite.

This module loads and runs all 2020 test cases from the reference JavaScript JSONata
implementation (jsonata-js v2.3.3). All 2020 pass. A case that diverges would be listed below,
with its reason, in KNOWN_DIVERGENCES (strict xfail), and one that hangs in KNOWN_HANGS
(skipped); both are empty. See
docs/superpowers/specs/2026-07-05-reference-suite-coverage-gap-design.md and
docs/superpowers/specs/2026-07-06-parent-and-focus-binding-operators-design.md for the
history of how the gap (widened test discovery, datetime picture-strings,
formatInteger/parseInteger, the %/@/# parent-reference/focus-binding/index-binding
operators, and the array-constructor/distinct stragglers) was closed.
"""

import json
import re
from pathlib import Path
from typing import Any

import jsonatapy
import pytest

# Load all datasets once at module level
DATASETS: dict[str, Any] = {}
DATASET_DIR = Path(__file__).parent.parent / "jsonata-js/test/test-suite/datasets"

if DATASET_DIR.exists():
    for dataset_file in DATASET_DIR.glob("*.json"):
        dataset_name = dataset_file.stem  # e.g., "dataset0"
        try:
            with open(dataset_file, encoding="utf-8") as f:
                DATASETS[dataset_name] = json.load(f)
        except Exception as e:
            print(f"Warning: Could not load dataset {dataset_name}: {e}")


def load_test_cases() -> list[tuple[str, str, dict[str, Any]]]:
    """
    Load all test cases from jsonata-js test groups.

    Returns:
        List of tuples: (test_id, group_name, test_spec)
    """
    test_cases = []
    groups_dir = Path(__file__).parent.parent / "jsonata-js/test/test-suite/groups"

    if not groups_dir.exists():
        raise FileNotFoundError(f"Initialize the jsonata-js submodule: {groups_dir}")

    for group_dir in sorted(groups_dir.iterdir()):
        if not group_dir.is_dir():
            continue

        group_name = group_dir.name

        for case_file in sorted(group_dir.glob("*.json")):
            try:
                with open(case_file, encoding="utf-8") as f:
                    test_spec = json.load(f)

                # Handle both single test and array of tests
                if isinstance(test_spec, list):
                    for idx, spec in enumerate(test_spec):
                        test_id = f"{group_name}/{case_file.stem}[{idx}]"
                        test_cases.append((test_id, group_name, spec))
                else:
                    test_id = f"{group_name}/{case_file.stem}"
                    test_cases.append((test_id, group_name, test_spec))

            except Exception as e:
                raise ValueError(f"Could not load test case {case_file}") from e

    return test_cases


def extract_error_code(error_msg: str) -> str | None:
    """
    Extract JSONata error code from exception message.

    JSONata error codes follow the format: [TDUS]#### (e.g., T2001, D3030)

    Args:
        error_msg: The error message string

    Returns:
        The error code if found, None otherwise
    """
    # Codes can follow a prefix such as "Runtime error: " or "Parse error: ".
    match = re.search(r"\b([TDUS]\d{4})\b", str(error_msg))
    return match.group(1) if match else None


# Reference cases that are known to diverge, each with the reason. Marked
# xfail(strict), so one that starts passing fails the suite and has to be
# removed from here. Empty: the jsonata-js 2.3.2 cases built on an unpaired
# surrogate, the last entries, pass now that the parser keeps one as a
# stand-in character (see src/surrogate.rs).
KNOWN_DIVERGENCES: dict[str, str] = {}

# Reference cases that diverge and also run for minutes, so they are skipped
# rather than xfailed: an xfail still runs the case, and these would hold the
# suite for longer than CI allows. Empty since the linear-time picture matcher
# of jsonata-js 2.3.0 (#869) was ported. Counted with KNOWN_DIVERGENCES by
# scripts/check_reference_stats.py, and removed the same way.
KNOWN_HANGS: dict[str, str] = {}


def _build_pytest_params(
    cases: list[tuple[str, str, dict[str, Any]]],
) -> list["pytest.mark.structures.ParameterSet"]:
    params = []
    for test_id, group_name, spec in cases:
        marks = []
        if test_id in KNOWN_DIVERGENCES:
            marks.append(pytest.mark.xfail(strict=True, reason=KNOWN_DIVERGENCES[test_id]))
        elif test_id in KNOWN_HANGS:
            marks.append(pytest.mark.skip(reason=f"runs for minutes: {KNOWN_HANGS[test_id]}"))
        params.append(pytest.param(test_id, group_name, spec, id=test_id, marks=marks))
    return params


# Load all test cases
test_cases = load_test_cases()
test_params = _build_pytest_params(test_cases)

print(f"\n{'=' * 70}")
print("JSONata Reference Suite Test Loader")
print(f"{'=' * 70}")
print(f"Loaded {len(DATASETS)} datasets from {DATASET_DIR}")
print(f"Loaded {len(test_cases)} test cases")
print(f"{'=' * 70}\n")


# These two JavaScript expressions contain a literal lone surrogate. Python
# rejects it at the UTF-8 boundary before the function can raise D3140.
SURROGATE_CASES = {"function-encodeUrl/case002", "function-encodeUrlComponent/case002"}


@pytest.mark.reference
@pytest.mark.parametrize("test_id,group_name,spec", test_params)
def test_reference_suite(test_id: str, group_name: str, spec: dict[str, Any], engine: bool):
    """
    Run a single test case from the reference JSONata suite.

    Args:
        test_id: Unique identifier for the test (group/case)
        group_name: Name of the test group
        spec: Test specification dictionary with expr, data, and expected outcome
    """
    # Extract test components
    expr = spec.get("expr")

    # Handle expr-file for tests that load expression from external file (e.g., comment tests)
    if expr is None and "expr-file" in spec:
        expr_file = spec["expr-file"]
        groups_dir = Path(__file__).parent.parent / "jsonata-js/test/test-suite/groups"
        expr_file_path = groups_dir / group_name / expr_file
        try:
            with open(expr_file_path, encoding="utf-8") as f:
                expr = f.read()
        except Exception as e:
            pytest.fail(f"Could not load expression file {expr_file}: {e}")

    if expr is None:
        pytest.fail("Test spec missing 'expr' or 'expr-file' field")

    bindings = spec.get("bindings", {})

    # Get input data
    if "data" in spec:
        data = spec["data"]
    elif "dataset" in spec:
        dataset_name = spec["dataset"]
        if dataset_name is None:
            # "dataset": null means no input data
            data = None
        else:
            data = DATASETS.get(dataset_name)
            if data is None:
                pytest.fail(f"Dataset not found: {dataset_name}")
    else:
        data = None

    # Expected outcome (test should have exactly one of these)
    has_result = "result" in spec
    has_undefined = spec.get("undefinedResult", False)
    has_error_code = "code" in spec
    has_error_obj = "error" in spec

    # A case with a `timelimit` and a `depth` runs under the reference
    # runner's own guard (`timeboxExpression` in run-test-suite.js), which
    # raises U1001 once evaluation nests deeper than `depth`. jsonata-js itself
    # has no depth limit, so the case's U1001 comes from the runner, not the
    # library. Mirror it with `max_stack_depth` and `timeout`, whose D1011 and
    # D1012 stand in for the runner's U1001 below. The time limit matters: a
    # runaway tail recursion (tail-recursion/case006) has no iteration cap,
    # in jsonata-js or here (GitHub issue #251), so only the timeout ends it.
    runner_depth = spec.get("depth") if "timelimit" in spec else None
    runner_timeout = spec.get("timelimit") if runner_depth is not None else None

    # Execute test
    try:
        # Compile expression
        compiled = jsonatapy.compile(expr, max_stack_depth=runner_depth, timeout=runner_timeout)

        # Evaluate with optional bindings
        if data is None:
            # `"dataset": null` means *no input data*, which is undefined -- not
            # JSON null. The distinction matters for context-substituted
            # builtins: jsonata-js gives `$trim()` undefined with no input but
            # T0411 with a null input, and `evaluate(None)` means the latter.
            # `evaluate_json_or_none(None)` is the no-input path.
            raw = (
                compiled.evaluate_json_or_none(None, bindings)
                if bindings
                else compiled.evaluate_json_or_none(None)
            )
            result = None if raw is None else json.loads(raw)
        else:
            result = compiled.evaluate(data, bindings) if bindings else compiled.evaluate(data)

        # Check for expected result
        if has_result:
            expected = spec["result"]
            assert result == expected, (
                f"Result mismatch for expression: {expr}\n"
                f"Expected: {json.dumps(expected, indent=2)}\n"
                f"Got:      {json.dumps(result, indent=2)}"
            )

        elif has_undefined:
            assert result is None, (
                f"Expected undefined result for expression: {expr}\n"
                f"Got: {json.dumps(result, indent=2)}"
            )

        elif has_error_code or has_error_obj:
            pytest.fail(
                f"Expected error but got successful result for expression: {expr}\n"
                f"Result: {json.dumps(result, indent=2)}"
            )

        else:
            # No expected outcome specified - this is a test spec error
            pytest.fail(
                f"Test spec has no expected outcome (result, undefinedResult, code, or error)\n"
                f"Expression: {expr}"
            )

    except ValueError as e:
        # An error occurred during compilation or evaluation
        error_msg = str(e)

        if has_error_code or has_error_obj:
            expected_code = spec["code"] if has_error_code else spec["error"].get("code")
            actual_code = extract_error_code(error_msg)
            if runner_depth is not None and actual_code in ("D1011", "D1012"):
                actual_code = "U1001"  # the runner's depth and time guard, see above

            if test_id in SURROGATE_CASES:
                assert expected_code == "D3140"
                assert error_msg.startswith("Expression contains an unpaired surrogate ")
            elif expected_code:
                assert actual_code == expected_code, f"{test_id}: {error_msg}"

        elif has_result or has_undefined:
            # Unexpected error when expecting successful result
            pytest.fail(
                f"Unexpected error for expression: {expr}\n"
                f"Expected: {'undefined' if has_undefined else 'result'}\n"
                f"Error: {error_msg}"
            )

        else:
            # No expected outcome specified
            pytest.fail(
                f"Test spec has no expected outcome (result, undefinedResult, code, or error)\n"
                f"Expression: {expr}\n"
                f"Error: {error_msg}"
            )

    except Exception as e:
        # Unexpected exception type
        pytest.fail(
            f"Unexpected exception type for expression: {expr}\nException: {type(e).__name__}: {e}"
        )


if __name__ == "__main__":
    # Allow running this file directly for debugging
    print(f"Test cases loaded: {len(test_cases)}")
    print(f"Datasets loaded: {len(DATASETS)}")

    if test_cases:
        print("\nFirst test case:")
        test_id, group_name, spec = test_cases[0]
        print(f"  ID: {test_id}")
        print(f"  Group: {group_name}")
        print(f"  Expr: {spec.get('expr', 'N/A')}")

    print("\nTo run tests:")
    print("  pytest tests/python/test_reference_suite.py -v")
    print("  pytest tests/python/test_reference_suite.py -v -k 'literals'")
