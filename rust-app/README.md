# SignalSort

SignalSort is a native Rust application, built with **egui/eframe** for the desktop interface and **reqwest/rustls** for HTTPS. All application development uses this project.

## Run

From this folder:

```sh
sh run.sh
```

An optimized Linux x86_64 executable has been built at `target/release/signalsort`. It can also be launched directly:

```sh
./target/release/signalsort
```

The executable needs a compatible Linux system with a graphical desktop (Wayland or X11) and OpenGL/EGL support. This workspace build was compiled with glibc 2.42; test or rebuild on your intended baseline before sharing with older distributions.

## Features

- Folder scanning with optional subfolders, ignoring symlinks and hidden directories.
- Named media locations saved across sessions, with per-location subfolder options, a quick picker, and automatic reopening of the last used saved location.
- Movies through TMDB and TV shows/episodes through TVmaze. Audio files are excluded from scanning.
- Filename-derived title/year/type/episode detection and editable searches.
- Whole-show, highlighted-row, and individual-file matching. Batch matching downloads one episode guide and preserves each file's season/episode number.
- Explicit source-result selection, source details/links, and double-click shortcuts for searching and previewing.
- Remembered show choices for the session, show/media/status filters, check-ready and clear-check actions, and warnings for hidden checked rows.
- Exact preview-scope counts, season totals, hidden-file warnings, and an optional affected-file inspector.
- Session-only error console with copyable, token-redacted details and recovery guidance. Partial rename failures report completed counts, the failed paths, and the durable recovery record.
- Direct skipped-file filtering and row-level correction, filename change highlights, and file context menus.
- Per-file corrections, editable proposals, visible Ready/Skipped/Unchanged statuses, and skipped/scan-error details.
- Saved TMDB token, masked by default, with an optional show toggle and interface scaling in Settings.
- Background scanning, network calls, validation, renaming, and undo. Conflicting controls and window-close requests are blocked while work runs.
- A final confirmation listing every old/new path, collision protection, changed-file detection, durable undo across restarts, and partial-batch recovery.

Matching uses filenames and your search text, not content fingerprints. Single-episode numbering supports `S01E02`, `S01.E02`, `1x02`, and `Season 1 Episode 2`, including season-zero specials. Common quality/codec suffixes and leading release-group tags are removed from search titles. Numeric movie titles are preserved. Date-based, absolute, season-only, and multi-episode filenames are flagged for explicit correction rather than guessed. Batch mode skips multi-episode filenames, missing/ambiguous guide entries, invalid filenames, and occupied targets. It never assigns episode numbers by file order. Subtitles/artwork remain untouched. Files keep their extensions and folders.

## Saved media locations

Use **File > Save current location** to bookmark the folder already open, or go to **Settings > Locations** to add a named folder using Browse or a pasted path. Choose whether that location includes subfolders, then click **Save location**. **Use location** opens the saved folder; the picker beside Open folder switches between saved entries without retyping paths.

The last used saved location is scanned in the background on the next launch. The picker and location manager mark the active folder and show the latest scan state: Not scanned, Scanning, Available, Scan warnings, or Unavailable. These are session scan results, not continuous connection monitoring. Saving a location does not require it to be online. Disconnected shares remain saved; a failed scan clears the previous file list and reports the error. Reconnect the share and click **Retry** beside the folder path, select it again, or use File > Rescan folder. Renaming still requires the complete preview and confirmation.

Network locations use the existing filesystem support: mount SMB/NFS shares with your operating system and save the mounted folder (for example `/mnt/nas/TV`). Windows builds accept UNC paths such as `\\server\share\TV`. Direct `smb://` URLs are not mounted by the app. Prefer a stable mount path over temporary document-portal paths. Share credentials remain managed by your operating system.

Locations can be renamed, edited, or removed in Settings. Removing a saved location only removes the entry, not the media files or undo history. Existing settings files without locations are supported and retain their TMDB token. Paths are stored in the same private settings file.

## Typical TV workflow

1. Choose a folder, then double-click any episode to search for its show.
2. Select the correct source result. Inspect **Match details** if needed.
3. Choose **Apply to** and check the file/season count and hidden-file warning. **Inspect files** lists every path and episode number before previewing. Double-click the source result or click **Build preview**.
4. Review the filename/status table and checked rows. Added filename text is highlighted; removed text is struck through in the quieter original name. Click the **Skipped** count to show all exceptions, then a row’s **Skipped…** button to read its reason and correct it. Filtering preserves checked files.
5. Choose **Review & rename**, inspect all paths, then confirm. The completion notice includes **Undo…**, which opens the existing undo confirmation.

Ctrl/Shift clicking filenames highlights a custom group for **Selected rows**. The separate Use checkboxes choose files for the final rename batch. Whole show includes all scanned episodes with the same filename title prefix, including filtered-out rows. Selected rows includes only highlighted visible rows. **Batch actions > Check ready files** checks only visible Ready files; **Clear checks** clears the entire batch. **Tools > Undo last batch** restores names after confirmation; **Tools > Error console** opens the session report. **File > Rescan folder** refreshes the current folder.

**More > Adjust this file** in the matching panel lets you change season/episode numbers, movie year, or the proposed filename. Use **Match only this file** for an explicit individual match or **Update file preview** for a manual name. TV needs no API key. Movie searches need a TMDB **API Read Access Token** from [TMDB settings](https://www.themoviedb.org/settings/api).

Right-click a current filename to search its title online, adjust the filename, include/exclude a ready file, or open its containing folder. Actions target the clicked file. Open containing folder uses the native file-manager launcher (`xdg-open` on Linux); it does not run a shell command. The TV matching panel shows the active show’s scanned episode-file/season totals and the current file’s episode number. These counts include hidden files and do not change the explicitly chosen preview scope or select a source listing.

Keyboard shortcuts: Ctrl+F focuses title search, Ctrl+L focuses the folder path, and Ctrl+Enter builds previews using the selected match. **Settings > General** includes interface scaling and the subfolder scan option. **Settings > Matching** holds the TMDB token. **Settings > About & sources** contains attribution and shortcut help. Native egui controls and the AccessKit backend provide keyboard and accessibility support.

The native theme keeps SignalSort's dark green identity with restrained surfaces, rounded controls, readable proportional interface text, and monospace filenames. Scanlines, title effects, and decorative glow have been removed. The primary rename action remains black text on green; keyboard focus uses a visible cyan outline. Theme contrast checks cover text, selected surfaces, focus, and control boundaries. Motion remains disabled. The design adapts Refactoring UI hierarchy and M3 Expressive containment/menu principles to egui; it does not use a Material component library.

## Settings and undo

On Linux the Rust edition uses:

```text
~/.config/LocalTools/MediaRenamerRust/settings.json
~/.local/share/LocalTools/MediaRenamerRust/history/
```

SignalSort retains the original `MediaRenamerRust` storage folders so existing tokens and undo history remain available after the rename. XDG overrides are respected through the standard user-directory lookup. On first launch, if Rust settings do not exist, the app copies the token from the original app's `~/.config/LocalTools/MediaRenamer/settings.json` when available. Clearing the Rust token persists that choice, so the import does not repeat. Settings are plaintext with owner-only file permissions on Unix. No tokens are compiled into the executable or sent to services other than TMDB.

Undo records use a versioned format. Keep the history directory to retain undo support. Repository cleanup does not delete per-user settings or recovery records. On other platforms the per-user config/data directories follow the platform conventions.

Linux renaming uses `renameat2(RENAME_NOREPLACE)`, including for supported network shares. Unsupported native operations fall back to hard-link/unlink without overwriting. Windows uses its no-overwrite rename; other platforms use the safe hard-link fallback. If no safe operation is permitted, the app stops and keeps recovery history. The scanner checks device/inode, size, and modification time on Unix; non-Unix builds check size and modification time. Only Linux x86_64 has been compiled and tested here.

## Build from source

Requires a recent stable Rust toolchain, a C linker/build tools, and Linux development support for a graphical desktop. If Cargo is already on PATH:

```sh
cargo build --release --locked
cargo test --locked
```

If Rust is missing, this project's installer keeps the toolchain and Cargo cache under `.tools/`, verifies the rustup installer checksum, and does not change shell profiles or system packages:

```sh
sh scripts/setup-rust.sh
sh scripts/cargo.sh build --release --locked
sh scripts/cargo.sh test --locked
```

Internet access is needed to install the toolchain and fetch crates. `Cargo.lock` records the resolved dependency versions. The native binary is architecture-specific. The release profile strips symbols and uses link-time optimization.

## Checks

```sh
sh scripts/cargo.sh test --locked
./target/release/signalsort --smoke-test
./target/release/signalsort --check-sources
./target/release/signalsort --gui-smoke-test
```

`--smoke-test` uses temporary media/settings to verify scanning, safe moves, restartable undo, and unchanged contents. `--check-sources` performs a sample TVmaze search and episode-guide lookup without credentials. `--gui-smoke-test` opens the actual GUI with temporary demonstration data, saves a screenshot to `/tmp/signalsort.png` (override with `MEDIA_RENAMER_SCREENSHOT`), then closes. It does not load your real settings or change real media. Set `SIGNALSORT_SMOKE_VIEW` to `scope`, `skipped`, `skipped-correction`, `complete`, `unavailable`, `review`, `errors`, `empty`, `settings`, `locations`, `matching`, `about`, `adjust`, or `details` to inspect temporary demonstration states. `SIGNALSORT_SMOKE_SIZE=950x680` and `SIGNALSORT_SMOKE_SCALE=1.25` exercise compact or enlarged-text layouts. These overrides only apply in GUI smoke mode.

## AppImage

```sh
sh build-appimage.sh
APPIMAGE_EXTRACT_AND_RUN=1 ./dist/SignalSort-1.0.0-x86_64.AppImage
```

The packager requires `curl` and `sha256sum`, verifies appimagetool 1.9.1 against a pinned checksum, and works without FUSE. Normal AppImage launching is also available on systems with working FUSE. Build on the oldest compatible Linux baseline you want to support. An AppImage does not remove display-driver, glibc, or share-permission requirements.

From the repository root, run `sh build-appimage.sh` or `sh rust-app/build-appimage.sh`. The builder compiles the release executable, tests it, creates the AppImage, tests the actual package without FUSE, and writes a `.sha256` checksum alongside it in `rust-app/dist/`. It uses your installed Cargo or the project-local toolchain installed by `scripts/setup-rust.sh`.

## Sources

- [TVmaze API](https://www.tvmaze.com/api), CC BY-SA.
- [TMDB API](https://developer.themoviedb.org/docs/search-and-query-for-details). This product uses the TMDB API but is not endorsed or certified by TMDB.

Search responses are cached in memory for the current process. Only search text, IDs, and episode numbers are sent for matching; media files stay local. Opening a source link uses the system browser.
