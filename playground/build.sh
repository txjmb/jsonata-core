#!/usr/bin/env bash
# Kept for compatibility: the build lives in dev.py.
#   playground/build.sh          -> build 'main' and the jsonata-js versions
#   playground/build.sh --all    -> also build the release versions
exec python3 "$(dirname "$0")/dev.py" build "$@"
