# Testing guide

Follow the [quick build](building.md#quick-build) to initialize the pinned
jsonata-js submodule and build the Python extension. Run commands from
the repository root in that environment. Rebuild with
`maturin develop --release` after changing Rust code.

## Running tests

| Scope | Command |
| --- | --- |
| Rust unit and integration tests, including CLI and bindings | `cargo test --all-features` |
| Rust documentation examples | `cargo test --doc` |
| All Python tests, including the reference suite | `python -m pytest tests/python/` |
| One Python test | `python -m pytest tests/python/test_basic.py::TestCompile::test_compile_returns_expression` |
| Only the reference suite | `python -m pytest tests/python/test_reference_suite.py` |

To match CI's split, run the integration tests in parallel and the reference
suite once. The second command covers both execution modes.

```bash
python -m pytest tests/python/ --ignore=tests/python/test_reference_suite.py -n auto
python -m pytest tests/python/test_reference_suite.py -x --tb=short
```

## Reference test suite

The reference test suite contains 2020 tests from the official jsonata-js repository (v2.3.3). All 2020 pass.
Each case runs with the VM preferred (including automatic fallback) and with
the tree-walker forced. Pytest therefore reports two executions per case.
The [compatibility page](../compatibility.md) covers differences outside this suite.

The adapter in `tests/python/test_reference_suite.py` reads cases from
`tests/jsonata-js/test/test-suite/groups` and shared data from the adjacent
`datasets` directory. Run `git submodule update --init --recursive` if these
directories are empty. Use `-k` to select a group or a mode.

```bash
python -m pytest tests/python/test_reference_suite.py -k 'function-sum and forced_tree_walker'
```

Check failures against the pinned JavaScript implementation. The adapter
records known differences with reasons in `KNOWN_DIVERGENCES` (strict expected
failures) and `KNOWN_HANGS` (skips). A previously expected failure that passes
fails CI until its entry is removed. Run `python scripts/check_reference_stats.py`
after updating the suite, its pin or any published counts.

## Adding tests

- Test internal Rust behavior in the module's `#[cfg(test)]` block. Put
  public API and end-to-end cases in `tests/*.rs`.
- Cover Python behavior under `tests/python/`. Request the shared `engine`
  fixture from `conftest.py` when both execution modes matter. It restores
  the previous mode after each case.
- For a bug, reduce the input and expression, verify the result or error code
  against the pinned reference, and show the test fails before the fix.
  Include zero, one and multiple matches when result shape matters.

For example, a path with one match returns the value itself. An array
constructor around the same path preserves the list.

```python
import jsonatapy

def test_single_match_shape(engine):
    data = {"items": [{"name": "A"}]}
    assert jsonatapy.evaluate("items.name", data) == "A"
    assert jsonatapy.evaluate("[items.name]", data) == ["A"]
```

## Continuous integration

See the [test workflow](https://github.com/txjmb/jsonata-core/blob/main/.github/workflows/test.yml)
for the platform matrix and [code quality workflow](https://github.com/txjmb/jsonata-core/blob/main/.github/workflows/lint.yml)
for lint and coverage. Check **All Tests Passed**, **Lint Summary** and the
commit message check before requesting review.
