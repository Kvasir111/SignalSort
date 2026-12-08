#!/bin/sh
set -eu
rust_project=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
if command -v cargo >/dev/null 2>&1; then
    cd "$rust_project"
    exec cargo "$@"
fi
export CARGO_HOME="$rust_project/.tools/cargo"
export RUSTUP_HOME="$rust_project/.tools/rustup"
if [ ! -x "$CARGO_HOME/bin/cargo" ]; then
    echo 'Rust is not installed. Run: sh scripts/setup-rust.sh' >&2
    exit 1
fi
export PATH="$CARGO_HOME/bin:$PATH"
cd "$rust_project"
exec "$CARGO_HOME/bin/cargo" "$@"
