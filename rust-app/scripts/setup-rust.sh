#!/bin/sh
# Install only inside this project, without editing shell profiles.
set -eu
rust_project=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
if command -v cargo >/dev/null 2>&1; then
    cargo --version
    exit 0
fi
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) rust_host=x86_64-unknown-linux-gnu ;;
    Linux-aarch64) rust_host=aarch64-unknown-linux-gnu ;;
    *) echo 'Install Rust from https://rustup.rs for this platform.' >&2; exit 1 ;;
esac
mkdir -p "$rust_project/.tools"
installer="$rust_project/.tools/rustup-init"
curl --fail --location --retry 3 "https://static.rust-lang.org/rustup/dist/$rust_host/rustup-init" --output "$installer"
curl --fail --location --retry 3 "https://static.rust-lang.org/rustup/dist/$rust_host/rustup-init.sha256" --output "$installer.sha256"
expected=$(cut -d ' ' -f 1 "$installer.sha256")
printf '%s  %s\n' "$expected" "$installer" | sha256sum --check
chmod +x "$installer"
CARGO_HOME="$rust_project/.tools/cargo" RUSTUP_HOME="$rust_project/.tools/rustup" \
    "$installer" -y --no-modify-path --profile minimal --default-toolchain stable
