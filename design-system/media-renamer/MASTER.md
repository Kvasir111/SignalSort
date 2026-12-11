# SignalSort desktop design

SignalSort is a native Rust / egui movie and TV workspace. Keep explicit source choice, file-specific episode numbers, complete rename review, no-overwrite moves, changed-file validation, private token storage, and durable undo.

## Design direction

Use the Refactoring UI hierarchy and grouping principles with M3 Expressive containment, restrained action emphasis, and temporary menus. From M3: surface tones distinguish regions, emphasis marks the main action, menus temporarily expose secondary commands, and visible focus supports keyboard navigation. This is a custom egui adaptation, not a Material component implementation.

Our design decisions for the desktop app: keep the dark green brand identity, use neutral outlines and proportional body/control text, retain monospace filenames, and remove scanlines, chromatic title effects, and glow. Use native scale-aware logical units: body/buttons 14, supporting text 12, filename text 13, section titles 18, controls with corner radius 8 and windows 12. These are app-specific dimensions rather than a claim of exact M3 component geometry. Keep square checkbox affordances with a small radius. Decorative animation remains disabled.

## Application icon

Use the selected Match Frame concept: a green film frame and checkmark on a charcoal tile. `rust-app/packaging/signalsort.svg` is the vector source; `signalsort.png` is its transparent 256px export, embedded in the native window. Packaging includes both scalable and raster hicolor assets. Keep artwork consistent across the window and AppImage launcher. The desktop filename and native app ID are both `org.localtools.SignalSort` so Linux can associate the running window with its launcher.

## Main workspace

- Compact brand/menu row and a single folder path row, including a saved-location picker. File offers Save current location and Manage media locations. Open folder is a visible primary entry point; File also offers Open folder and Rescan folder. Ctrl+L focuses the path.
- File table and collection/status filters on the left. The skipped count filters all scanned exceptions without clearing checks; Skipped… opens that row’s reason and correction dialog. Compare filenames with added text highlighted and removed text struck through; full paths remain present in the final review. Right-click filename actions target that row, and including/excluding is available only for ready files. Keep filters visible to recover from empty results. Batch actions contains Check ready files, Clear checks, and skipped-file details. Checking affects visible ready rows; clearing affects all rows.
- Matching panel on the right: show-wide episode-file and season context plus current episode numbering, active filename on hover, media type, title search, explicit source results, scope, exact file/season count, hidden-file warning, Inspect files, and Build preview. Search is focused with Ctrl+F. Ctrl+Enter and double-click shortcuts remain available.
- More opens focused Adjust this file and Match details dialogs. Corrections only build previews; they never rename directly.
- Footer shows the checked count, Review & rename, and a concise status. A successful rename adds a compact completion count and Undo… action, which still requires confirmation. Clear that notice before a new rename or undo operation so a partial failure cannot leave misleading recovery context. Errors offer a contextual Error details action; full details remain in the console.
- Tools contains Undo last batch (with confirmation), Error console, and skipped/scan details. Console reports are session-only, copyable, bounded, and token-redacted.

## Settings

- General: subfolder scanning and interface scaling. Scanning options apply to the next scan.
- Locations: show active selection and session scan state without repeated filesystem probes. Unavailable locations offer Retry. Add, edit, remove, and open named local or mounted-share folders, with a per-location subfolder option. Save without probing offline mounts; reopen the last used saved location in a background scan. A failed switch must clear stale rows and keep the saved entry.
- Matching: saved, masked TMDB read-access token and setup link. Missing movie credentials open this section directly.
- About & sources: version, TVmaze CC BY-SA attribution, TMDB attribution/disclaimer, and shortcut help.

## Accessibility and verification

Normal and selected text must meet 4.5:1 contrast; focus and meaningful control boundaries must meet 3:1. Bright green filled actions use black text. Cyan focus uses a dark gap around the main action. Status meanings remain textual. Use native egui semantics and descriptive per-file checkbox metadata. Truncated paths and status text expose full text on hover; full affected paths and errors are available in selectable/detail views.

Verify normal, compact, enlarged-text, empty, and error states, plus Settings and correction dialogs. Preserve main actions within supported desktop dimensions. Exercise relocated commands through rendered UI interactions to confirm visible-only checks, global clearing, corrections, settings routing, and undo confirmation. Only temporary files may be used for rename testing.
