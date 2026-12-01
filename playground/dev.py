#!/usr/bin/env python3
"""Build and serve the jsonata-core playground.

    python3 playground/dev.py            # build 'main' + jsonata-js versions, then serve
    python3 playground/dev.py --all      # also build the release versions in versions.json
    python3 playground/dev.py build --all
    python3 playground/dev.py serve --port 8000

Building needs Rust (rustup) and, for the jsonata-js comparison, npm. Missing
pieces that can be installed into the Rust toolchain (the wasm32 target and
wasm-bindgen-cli at the version bindings/wasm pins) are installed on first
run. wasm-opt (binaryen) is used when it is on PATH.

Release versions are built from this repository's git tags. Releases predate
browser support, so each export gets the same small patch main carries: the
clock comes from JavaScript's Date.now() and getrandom uses its wasm_js
backend. Releases before 2.2.9 have no `Expression` type and are built with
the bindings' `legacy-api` feature.

Output goes to playground/pkg/ (served) and playground/.build/ (scratch).
Standard library only.
"""

from __future__ import annotations

import argparse
import contextlib
import functools
import http.server
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path
from typing import ClassVar

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
BINDINGS = REPO / "bindings" / "wasm"
PKG = HERE / "pkg"
BUILD = HERE / ".build"
TARGET = "wasm32-unknown-unknown"
WASM_CFG = 'all(target_arch = "wasm32", target_os = "unknown")'

WASM_DEPS = f"""
# Added by playground/dev.py so this release builds for browser WebAssembly.
[target.'cfg({WASM_CFG})'.dependencies]
js-sys = "0.3"
getrandom = {{ version = "0.4", features = ["wasm_js"] }}
"""

WASM_CLOCK = f"""
// Added by playground/dev.py: browser WebAssembly has no SystemTime.
#[cfg({WASM_CFG})]
fn clock_millis() -> i64 {{
    js_sys::Date::now() as i64
}}
"""


def safe_extract(tar: tarfile.TarFile, dest: str | Path, members=None) -> None:
    """extractall with the 'data' filter where this Python has it (3.11.4+)."""
    if hasattr(tarfile, "data_filter"):
        tar.extractall(dest, members=members, filter="data")
    else:  # pragma: no cover - older 3.11 patch releases
        tar.extractall(dest, members=members)


def log(msg: str) -> None:
    print(f"[playground] {msg}", flush=True)


def run(cmd: list[str], **kw) -> None:
    log("$ " + " ".join(str(c) for c in cmd))
    subprocess.run(cmd, check=True, **kw)


def load_versions() -> dict:
    return json.loads((HERE / "versions.json").read_text())


# ---------------------------------------------------------------- toolchain


def wasm_bindgen_version() -> str:
    m = re.search(r'^wasm-bindgen\s*=\s*"=([\d.]+)"', (BINDINGS / "Cargo.toml").read_text(), re.M)
    if not m:
        sys.exit("bindings/wasm/Cargo.toml must pin wasm-bindgen with '=x.y.z'")
    return m.group(1)


def ensure_toolchain() -> None:
    if not shutil.which("cargo"):
        sys.exit("Rust is required: install it from https://rustup.rs and re-run.")
    if shutil.which("rustup"):
        installed = subprocess.run(
            ["rustup", "target", "list", "--installed"], capture_output=True, text=True
        ).stdout.split()
        if TARGET not in installed:
            run(["rustup", "target", "add", TARGET])
    want = wasm_bindgen_version()
    have = None
    if shutil.which("wasm-bindgen"):
        out = subprocess.run(["wasm-bindgen", "--version"], capture_output=True, text=True).stdout
        have = (out.split() or [None, None])[-1]
    if have != want:
        log(
            f"installing wasm-bindgen-cli {want} (found {have or 'none'}); this takes a few minutes once"
        )
        run(
            [
                "cargo",
                "install",
                "wasm-bindgen-cli",
                "--version",
                want,
                "--locked",
                "--bin",
                "wasm-bindgen",
            ]
        )
    if not shutil.which("wasm-opt"):
        log("note: wasm-opt not found; modules are built unoptimised (npm i -g binaryen to add it)")


# ---------------------------------------------------------------- core builds


def export_tag(tag: str, dest: Path) -> None:
    """Extract `tag` into `dest` and patch it for browser WebAssembly."""
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    archive = subprocess.run(
        ["git", "-C", str(REPO), "archive", "--format=tar", tag], check=True, capture_output=True
    ).stdout
    with tempfile.TemporaryFile() as f:
        f.write(archive)
        f.seek(0)
        with tarfile.open(fileobj=f) as tar:
            safe_extract(tar, dest)

    cargo = dest / "Cargo.toml"
    text = cargo.read_text()
    if "wasm_js" not in text:
        cargo.write_text(text + WASM_DEPS)

    dt = dest / "src" / "datetime.rs"
    src = dt.read_text()
    if "fn clock_millis() -> i64 {" in src and WASM_CFG not in src:
        src = src.replace(
            "fn clock_millis() -> i64 {", f"#[cfg(not({WASM_CFG}))]\nfn clock_millis() -> i64 {{", 1
        )
        dt.write_text(src + WASM_CLOCK)


def bindings_for(version: str, core_dir: Path, dest: Path) -> list[str]:
    """Write a copy of bindings/wasm that depends on `core_dir`. Returns
    extra cargo arguments (features) the release needs."""
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(BINDINGS / "src", dest / "src")
    manifest = (BINDINGS / "Cargo.toml").read_text()
    manifest = manifest.replace('path = "../.."', f'path = "{core_dir.as_posix()}"', 1)
    manifest = re.sub(r'^version = ".*"$', f'version = "{version}"', manifest, count=1, flags=re.M)
    (dest / "Cargo.toml").write_text(manifest)
    # Seed the lockfile from the release so its dependencies stay as shipped.
    lock = core_dir / "Cargo.lock"
    if lock.exists():
        shutil.copy(lock, dest / "Cargo.lock")
    lib = (core_dir / "src" / "lib.rs").read_text()
    # Releases have no parser::trace, which the default `analyze` feature
    # needs; the page takes highlighting from the main build instead.
    extra = ["--no-default-features"]
    if "pub use expression::Expression" not in lib:
        extra += ["--features", "legacy-api"]
    return extra


def build_core(entry: dict) -> None:
    version = entry["version"]
    out = PKG / "core" / version
    env = dict(os.environ, CARGO_TARGET_DIR=str(BUILD / "target"))
    if "tag" in entry:
        core_dir = BUILD / "src" / version
        crate = BUILD / "bindings" / version
        export_tag(entry["tag"], core_dir)
        extra = bindings_for(version, core_dir, crate)
    else:
        crate, extra = BINDINGS, []
    log(f"building jsonata-core {version}")
    run(
        [
            "cargo",
            "build",
            "--manifest-path",
            str(crate / "Cargo.toml"),
            "--target",
            TARGET,
            "--release",
            *extra,
        ],
        env=env,
    )
    wasm = BUILD / "target" / TARGET / "release" / "jsonata_wasm.wasm"
    if out.exists():
        shutil.rmtree(out)
    run(
        [
            "wasm-bindgen",
            "--target",
            "no-modules",
            "--no-typescript",
            "--out-dir",
            str(out),
            str(wasm),
        ]
    )
    if shutil.which("wasm-opt"):
        run(
            [
                "wasm-opt",
                "-O3",
                "--strip-debug",
                "--strip-producers",
                "--enable-bulk-memory",
                "--enable-nontrapping-float-to-int",
                "--enable-sign-ext",
                "--enable-mutable-globals",
                "--enable-reference-types",
                "--enable-multivalue",
                str(out / "jsonata_wasm_bg.wasm"),
                "-o",
                str(out / "jsonata_wasm_bg.wasm"),
            ]
        )


# ---------------------------------------------------------------- jsonata-js


def fetch_jsonata_js(version: str) -> bool:
    out = PKG / "jsonata-js" / version
    if (out / "jsonata.min.js").exists():
        return True
    if not shutil.which("npm"):
        return False
    with tempfile.TemporaryDirectory() as tmp:
        try:
            subprocess.run(
                ["npm", "pack", "--silent", f"jsonata@{version}"],
                cwd=tmp,
                check=True,
                capture_output=True,
            )
            with tarfile.open(Path(tmp) / f"jsonata-{version}.tgz") as tar:
                safe_extract(
                    tar,
                    tmp,
                    members=[
                        m
                        for m in tar.getmembers()
                        if m.name in ("package/jsonata.min.js", "package/LICENSE")
                    ],
                )
        except (subprocess.CalledProcessError, OSError, tarfile.TarError) as e:
            log(
                f"note: could not fetch jsonata-js {version} with npm ({e}); the page will use jsDelivr"
            )
            return False
        if not (Path(tmp) / "package" / "jsonata.min.js").exists():
            log(f"note: jsonata-js {version} has no jsonata.min.js; the page will use jsDelivr")
            return False
        out.mkdir(parents=True, exist_ok=True)
        shutil.copy(Path(tmp) / "package" / "jsonata.min.js", out / "jsonata.min.js")
        if (Path(tmp) / "package" / "LICENSE").exists():
            shutil.copy(Path(tmp) / "package" / "LICENSE", out / "LICENSE")
    return True


# ---------------------------------------------------------------- commands


def main_version() -> str:
    m = re.search(r'^version = "(.*)"$', (REPO / "Cargo.toml").read_text(), re.M)
    return m.group(1) if m else "?"


def build(all_versions: bool, only: list[str] | None) -> None:
    ensure_toolchain()
    cfg = load_versions()
    wanted = []
    for entry in cfg["core"]:
        v = entry["version"]
        if only is not None:
            if v in only:
                wanted.append(entry)
        elif v == "main" or all_versions:
            wanted.append(entry)
    if only is not None:
        unknown = sorted(set(only) - {e["version"] for e in cfg["core"]})
        if unknown:
            known = ", ".join(e["version"] for e in cfg["core"])
            sys.exit(f"Unknown version(s): {', '.join(unknown)}. versions.json offers: {known}")
    for entry in wanted:
        build_core(entry)

    js_built = [v for v in cfg["jsonata_js"] if fetch_jsonata_js(v)]
    if not js_built:
        log("note: no jsonata-js bundled; the page loads it from jsDelivr instead")

    # The manifest lists what is actually in pkg/ (including earlier builds).
    core = []
    for entry in cfg["core"]:
        v = entry["version"]
        if (PKG / "core" / v / "jsonata_wasm_bg.wasm").exists():
            label = f"main ({main_version()}+)" if v == "main" else v
            core.append(
                {"version": v, "label": entry.get("label", label) if v != "main" else label}
            )
    default_core = (
        cfg["default_core"]
        if any(c["version"] == cfg["default_core"] for c in core)
        else (core[0]["version"] if core else None)
    )
    manifest = {
        "core": core,
        "jsonata_js": cfg["jsonata_js"],
        "jsonata_js_bundled": js_built,
        "default_core": default_core,
        "default_jsonata_js": cfg["default_jsonata_js"],
        # Highlighting and the Explain tab need the `analyze` feature, which
        # only the main build has (release builds lack parser::trace).
        "analyzer": "main" if (PKG / "core" / "main" / "jsonata_wasm.js").exists() else None,
    }
    (PKG / "versions.json").write_text(json.dumps(manifest, indent=2) + "\n")
    log("built: " + ", ".join(c["label"] for c in core))


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map: ClassVar[dict[str, str]] = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".js": "text/javascript",
    }

    def end_headers(self) -> None:
        self.send_header("Cache-Control", "no-store")
        super().end_headers()


def serve(port: int) -> None:
    if not (PKG / "versions.json").exists():
        sys.exit("Nothing built yet: run `python3 playground/dev.py build` first.")
    handler = functools.partial(Handler, directory=str(HERE))
    with http.server.ThreadingHTTPServer(("127.0.0.1", port), handler) as httpd:
        log(f"serving on http://localhost:{port}/  (Ctrl+C to stop)")
        with contextlib.suppress(KeyboardInterrupt):
            httpd.serve_forever()


def main() -> None:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "command",
        nargs="?",
        choices=["build", "serve", "run"],
        default="run",
        help="build, serve, or run (build then serve; the default)",
    )
    parser.add_argument(
        "--all", action="store_true", help="also build every release in versions.json"
    )
    parser.add_argument(
        "--versions", help="comma-separated core versions to build, e.g. main,2.3.0"
    )
    parser.add_argument("--port", type=int, default=8000)
    args = parser.parse_args()
    only = [v.strip() for v in args.versions.split(",")] if args.versions else None
    if args.command in ("build", "run"):
        build(args.all, only)
    if args.command in ("serve", "run"):
        serve(args.port)


if __name__ == "__main__":
    main()
