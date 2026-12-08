# SignalSort

SignalSort is a native **Rust desktop application** for matching movies and TV episodes to online sources, previewing batch filenames, and safely renaming files with durable undo.

All ongoing development is in **[`rust-app/`](rust-app/)**, using egui/eframe and reqwest/rustls.

## Run

From this repository folder:

```sh
sh run.sh
```

This launches the Rust release executable, or builds it if one has not been built yet. After changing Rust source, rebuild with:

```sh
sh rust-app/scripts/cargo.sh build --release --locked
```

The Linux x86_64 executable is `rust-app/target/release/signalsort`. If Rust is missing, `sh rust-app/scripts/setup-rust.sh` installs a project-local toolchain. Only Linux x86_64 has been tested here; `run.bat` targets the Rust version for Windows builds.

## Build an AppImage

```sh
sh build-appimage.sh
```

The output and checksum are written to `rust-app/dist/`. Both the standalone binary and packaged AppImage are checked during the build. On systems without FUSE:

```sh
APPIMAGE_EXTRACT_AND_RUN=1 ./rust-app/dist/SignalSort-1.0.0-x86_64.AppImage
```

The older `sh scripts/build-appimage.sh` command also builds the Rust application.

## Development

```sh
sh rust-app/scripts/cargo.sh test --locked
sh rust-app/scripts/cargo.sh clippy --all-targets --locked -- -D warnings
```

See the [Rust application guide](rust-app/README.md) for usage, metadata providers, settings paths, network-share support, compatibility, and packaging details.

Rust is the only application implementation in this repository. User settings and durable undo history remain in their existing per-user folders outside the repository.
