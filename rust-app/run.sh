#!/bin/sh
set -eu
rust_project=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -x "$rust_project/target/release/signalsort" ]; then
    exec "$rust_project/target/release/signalsort" "$@"
fi
exec sh "$rust_project/scripts/cargo.sh" run --release -- "$@"
