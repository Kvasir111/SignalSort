# SignalSort desktop design

Native Rust / egui workspace for a personal movie and TV library. The Rust application in `rust-app/` is the only implementation.

The user requested Cyberpunk UI as a visual-only restyle. The ui-ux-pro-max `cyberpunk neon terminal` style search verified that direction; focused UX guidance calls for visible keyboard focus in every interactive state. Preserve all existing layout, content, and behavior when applying the visual system.

## Layout and workflow

- Source folder at the top; large file/preview table on the left; matching inspector on the right.
- Show the exact preview scope with file and season counts, warn about hidden rows, and offer a full affected-path inspector before previewing.
- Provide a session-only error console with copyable token-redacted details, failed paths, partial-batch completion counts, and recovery steps.
- Flag uncertain numbering for explicit corrections; never infer episodes from file order.
- One preview action, using an explicit scope: whole show, selected rows, or one file. No guessed show selection or automatic renaming.
- Double-click a file to search; double-click a chosen source result to prepare previews. Ctrl+F focuses search; Ctrl+L focuses the folder; Ctrl+Enter prepares previews.
- Keep the selected show when moving within its episode group, and remember verified search choices for the current session.
- Put token setup in Settings. Put individual corrections behind an expandable control.
- Keep filenames, statuses, checked-file count, skipped reasons, and the final review available as text. Use a visible confirmation table before filesystem changes.
- Filters affect the visible file list; whole-show scope explicitly includes all scanned episodes, including filtered-out files. Checking ready files applies only to visible rows.
- Disable conflicting actions and show progress during background work. Avoid extra success dialogs. Keep error and skip feedback in the workspace, with details on demand.

## Visual system

Use a dark cyberpunk/terminal theme, implemented natively in `rust-app/src/theme.rs`. Keep the established panel arrangement, controls, wording, and interaction handlers in `app.rs`. The Refactoring UI pass refines hierarchy and grouping within that structure. Apply these tokens consistently:

- Background: `#0D0D0D`, with near-black green-tinted panels and input surfaces.
- Primary: neon green `#00FF00`; use black text on green primary buttons.
- Secondary: magenta `#FF00FF` reserved for occasional brand accents; cyan `#00FFFF` for section labels, links, and keyboard focus.
- Status: green Ready labels, yellow `#FFD700` warnings, and red `#FF0000` danger outlines with readable lighter-red error text.
- Body text: `#D1D5DB`; muted text: `#A6BBA8`.
- Typography: bundled native monospace/terminal fonts, with existing interface scaling retained. Section headings use 17px bold text; body and controls remain 13px. Supporting counts, media types, and the Rust badge use readable muted text.
- Geometry: angular controls, 8px spacing within groups, 12px folder-card padding, and 16px panel padding. Use dark dividers for table and panel structure; reserve higher-contrast outlines for controls. Static scanlines appear only behind the brand header at low opacity, keeping filenames and feedback on clean surfaces.
- Actions: neutral text for secondary controls, cyan emphasis for Build preview, and black-on-green Review & rename / final confirmation. Source attribution links remain available in muted text.

All added effects are static and input-transparent. Hover uses a stationary cyan/magenta chromatic offset on the title. There is no animated glitch, flashing, moving scanline, or decorative transition; style animation time is zero. This motion-free treatment also accommodates reduced-motion preferences without requiring a web CSS media query or adding a new control. Existing task feedback and application operations retain their behavior.

Primary and secondary normal text must meet 4.5:1 contrast on every normal, selected, and scanline-tinted surface. Meaningful focus and border colors must meet 3:1 against adjacent dark surfaces. Primary buttons use dark text instead of neon text on bright fills. A dark gap separates the cyan keyboard-focus outline from green button fills. Status has text, so color never stands alone. Use native egui accessibility names and the existing descriptive checkbox widget metadata rather than web-only ARIA attributes.

The table should keep its space as content changes. The inspector scrolls at smaller desktop sizes and with larger system text. Support 1024×720 and 1280×820 windows without hiding the final rename action. Preserve font scaling, undo, no-overwrite moves, preflight validation, and source-identity checks.
