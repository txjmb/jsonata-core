"""Run the public quick starts from a checkout with jsonatapy installed."""

import json
import re
import shlex
import shutil
import subprocess
import sys
import tomllib
from itertools import pairwise
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def blocks(path, language, *, before=None):
    """Collect complete fenced examples, preserving order and source line numbers."""
    text = (ROOT / path).read_text(encoding="utf-8")
    if before:
        text, heading, _ = text.partition(before)
        if not heading:
            raise ValueError(f"{path} is missing {before}")
    matches = re.finditer(rf"^```{language}\n(.*?)^```$", text, re.MULTILINE | re.DOTALL)
    examples = [(text.count("\n", 0, m.start()) + 2, m[1]) for m in matches]
    if not examples:
        raise ValueError(f"No {language} blocks in {path}")
    return examples


def check_python(path, *, before=None):
    # Run each page in a fresh process. Later blocks can use earlier definitions.
    source = ""
    for line, example in blocks(path, "python", before=before):
        source += "\n" * (line - 1 - source.count("\n")) + example
    subprocess.run([sys.executable, "-"], input=source, text=True, check=True, cwd=ROOT)


def check_cargo_versions():
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    version = manifest["package"]["version"]
    for line, example in blocks("README.md", "toml"):
        dep = tomllib.loads(example)["dependencies"]["jsonata-core"]
        shown = dep if isinstance(dep, str) else dep["version"]
        if shown != version:
            raise ValueError(f"README.md:{line} uses {shown}, Cargo.toml uses {version}")


def _target_dir():
    metadata = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--no-deps", "--format-version", "1"],
            cwd=ROOT,
            text=True,
        )
    )
    return Path(metadata["target_directory"])


def check_rust(path):
    # Use the checkout and its locked dependencies, never a published crate.
    # Reuse one fixed example name and delete its compiled artifacts afterwards so
    # repeated runs never accumulate random binaries in target/debug/examples/.
    programs = [code for _, code in blocks(path, "rust") if "fn main()" in code]
    if not programs:
        raise ValueError(f"No runnable Rust examples in {path}")
    example_name = "_docs_check"
    scratch = ROOT / "examples" / example_name
    examples_bin_dir = _target_dir() / "debug" / "examples"
    shutil.rmtree(scratch, ignore_errors=True)
    try:
        scratch.mkdir(parents=True)
        for example in programs:
            (scratch / "main.rs").write_text(example, encoding="utf-8")
            subprocess.run(
                ["cargo", "run", "--locked", "--example", example_name],
                cwd=ROOT,
                check=True,
            )
    finally:
        shutil.rmtree(scratch, ignore_errors=True)
        if examples_bin_dir.is_dir():
            for artifact in examples_bin_dir.glob(f"{example_name}*"):
                if artifact.is_dir():
                    shutil.rmtree(artifact, ignore_errors=True)
                else:
                    artifact.unlink(missing_ok=True)


def check_cli():
    # Parse just the documented pipeline. Never execute a Markdown shell block.
    commands = []
    for _, example in blocks("README.md", "bash"):
        lines = example.splitlines()
        commands.extend(
            (command, output) for command, output in pairwise(lines) if "| jsonatapy " in command
        )
    if len(commands) != 1:
        raise ValueError("Expected one README pipeline using jsonatapy")
    command, output = commands[0]
    echo, document, pipe, tool, query = shlex.split(command)
    if (echo, pipe, tool) != ("echo", "|", "jsonatapy"):
        raise ValueError("Expected echo <JSON> | jsonatapy <query>")
    reference = """
const jsonata = require('./tests/jsonata-js/src/jsonata.js');
const [query, document] = process.argv.slice(1);
jsonata(query).evaluate(JSON.parse(document)).then(value => console.log(JSON.stringify(value)));
"""
    expected = subprocess.check_output(
        ["node", "-e", reference, query, document], text=True, cwd=ROOT
    )
    actual = subprocess.check_output(
        [sys.executable, "-m", "jsonatapy", query], input=document, text=True, cwd=ROOT
    )
    if not json.loads(actual) == json.loads(expected) == json.loads(output.removeprefix("# ")):
        raise ValueError(f"CLI {actual!r}, jsonata-js {expected!r} and README {output!r} differ")


if __name__ == "__main__":
    check_cargo_versions()
    check_python("README.md")
    check_python("docs/installation.md")
    check_python("docs/usage.md", before="## Guardrails")
    check_cli()
    check_rust("README.md")
    check_rust("docs/rust-crate.md")
