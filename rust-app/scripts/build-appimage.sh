#!/bin/sh
set -eu
rust_project=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$rust_project"
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) rust_arch=x86_64; tool_sha=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 ;;
    Linux-aarch64) rust_arch=aarch64; tool_sha=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158 ;;
    *) echo 'Build on Linux x86_64 or aarch64.' >&2; exit 1 ;;
esac
for prerequisite in curl sha256sum mktemp; do
    command -v "$prerequisite" >/dev/null 2>&1 || {
        printf 'Missing build prerequisite: %s\n' "$prerequisite" >&2
        exit 1
    }
done
printf 'Building SignalSort (%s)…\n' "$rust_arch"
sh scripts/cargo.sh build --release --locked
./target/release/signalsort --smoke-test
stage="$rust_project/build/SignalSort.AppDir"
# Only clear this builder's generated staging folder, to avoid stale contents.
rm -rf "$stage"
mkdir -p "$stage/usr/bin" "$stage/usr/share/doc/signalsort" "$rust_project/build/tools" "$rust_project/dist"
cp target/release/signalsort "$stage/usr/bin/"
cp packaging/AppRun "$stage/AppRun"
chmod +x "$stage/AppRun"
cp packaging/org.localtools.SignalSort.desktop "$stage/"
cp packaging/signalsort.svg "$stage/"
mkdir -p "$stage/usr/share/icons/hicolor/scalable/apps" "$stage/usr/share/icons/hicolor/256x256/apps"
cp packaging/signalsort.svg "$stage/usr/share/icons/hicolor/scalable/apps/"
cp packaging/signalsort.png "$stage/usr/share/icons/hicolor/256x256/apps/"
cp README.md Cargo.toml Cargo.lock "$stage/usr/share/doc/signalsort/"
sh scripts/cargo.sh tree --locked > "$stage/usr/share/doc/signalsort/dependencies.txt"
tool="$rust_project/build/tools/appimagetool-1.9.1-$rust_arch.AppImage"
if [ ! -f "$tool" ]; then
    curl --fail --location --retry 3 "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-$rust_arch.AppImage" --output "$tool.download"
    mv "$tool.download" "$tool"
fi
printf '%s  %s\n' "$tool_sha" "$tool" | sha256sum --check
chmod +x "$tool"
tool_work=$(mktemp -d /tmp/signalsort-appimage.XXXXXX)
trap 'rm -rf "$tool_work"' EXIT HUP INT TERM
output="$rust_project/dist/SignalSort-1.0.0-$rust_arch.AppImage"
(
    cd "$tool_work"
    "$tool" --appimage-extract >/dev/null
    ARCH="$rust_arch" VERSION=1.0.0 ./squashfs-root/AppRun "$stage" "$output"
)
chmod +x "$output"
printf '\nChecking the packaged AppImage…\n'
APPIMAGE_EXTRACT_AND_RUN=1 "$output" --smoke-test
(
    cd dist
    sha256sum "$(basename -- "$output")" > "$(basename -- "$output").sha256"
)
printf '\nBuilt: %s\n' "$output"
printf 'Checksum: %s.sha256\n' "$output"
