#!/bin/sh
# Compatibility entry point for the original root-level build command.
set -eu
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
exec sh "$project_root/rust-app/build-appimage.sh" "$@"
