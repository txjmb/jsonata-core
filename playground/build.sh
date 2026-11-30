#!/usr/bin/env bash
# Build the playground's WebAssembly module into playground/pkg/.
#
# Needs: the wasm32-unknown-unknown Rust target, and wasm-bindgen-cli at the
# exact version bindings/wasm pins (wasm-bindgen refuses a mismatch):
#   rustup target add wasm32-unknown-unknown
#   cargo install wasm-bindgen-cli --version 0.2.130 --locked
# Optional: wasm-opt (binaryen) on PATH shrinks and speeds up the module.
#
# Then serve this directory over HTTP, e.g. `python3 -m http.server -d playground`.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
crate="$here/../bindings/wasm"
out="$here/pkg"

cargo build --manifest-path "$crate/Cargo.toml" --target wasm32-unknown-unknown --release
rm -rf "$out"
# `no-modules` output loads with importScripts() in a classic worker, which
# is also how the worker pulls in jsonata-js for the comparison.
wasm-bindgen --target no-modules --no-typescript --out-dir "$out" \
  "$crate/target/wasm32-unknown-unknown/release/jsonata_wasm.wasm"

if command -v wasm-opt >/dev/null 2>&1; then
  wasm-opt -O3 --strip-debug --strip-producers \
    --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals --enable-reference-types --enable-multivalue \
    "$out/jsonata_wasm_bg.wasm" -o "$out/jsonata_wasm_bg.wasm"
else
  echo "note: wasm-opt not found; skipping optimisation" >&2
fi

# Self-host the reference jsonata-js for the side-by-side benchmark, so the
# page does not depend on a CDN. Keep the version in step with worker.js.
JSONATA_JS_VERSION=2.3.0
if command -v npm >/dev/null 2>&1; then
  tmp="$(mktemp -d)"
  (cd "$tmp" && npm pack --silent "jsonata@$JSONATA_JS_VERSION" >/dev/null)
  tar -xzf "$tmp/jsonata-$JSONATA_JS_VERSION.tgz" -C "$tmp" package/jsonata.min.js package/LICENSE
  cp "$tmp/package/jsonata.min.js" "$out/jsonata.min.js"
  cp "$tmp/package/LICENSE" "$out/jsonata-js-LICENSE"
  rm -rf "$tmp"
else
  echo "note: npm not found; the page will load jsonata-js from jsDelivr instead" >&2
fi

ls -l "$out"
