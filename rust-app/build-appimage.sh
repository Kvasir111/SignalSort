#!/bin/sh
# Build the Rust AppImage from any working directory.
set -eu
rust_project=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec sh "$rust_project/scripts/build-appimage.sh" "$@"
