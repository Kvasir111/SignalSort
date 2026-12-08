# Active application

SignalSort is the Rust application in `rust-app/`, the only implementation in this repository. Do all app development, fixes, UI work, tests, and packaging in the Rust project.

- `rust-app/src/`: active application source.
- `rust-app/Cargo.toml` and `Cargo.lock`: active dependencies and lockfile.
- Root `run.sh` and `build-appimage.sh`: entry points that delegate to Rust.
- `.agents/skills/`: installed skills, not application source.

Preserve explicit source selection, per-file episode numbers in batch matching, complete review before a rename, no-overwrite moves, changed-file checks, private token storage, and durable undo/partial-batch recovery. Never test rename operations against real media; use temporary files.

Use the Cargo wrapper when Rust is not on PATH:

```sh
sh rust-app/scripts/cargo.sh test --locked
sh rust-app/scripts/cargo.sh clippy --all-targets --locked -- -D warnings
sh rust-app/scripts/cargo.sh build --release --locked
```

Build AppImages with `sh build-appimage.sh`. AppImages go to `rust-app/dist/`. When app source changes, rebuild the release binary before reporting the runnable application or AppImage as updated.
