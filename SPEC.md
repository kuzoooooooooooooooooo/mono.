# mono.notepad · Phase 02.3

Version **0.1.0-alpha.2.3** targets Windows 10 and Windows 11 x64. The editor supports creating, opening, editing, saving, switching, and closing text documents. Clipboard commands, per-tab history, word wrap, and zoom work from the editor and menus. Linux remains a development platform.

## Architecture

| Path | Responsibility |
| --- | --- |
| `src/main.rs`, `src/lib.rs` | Executable entry point, Windows GUI subsystem, and Iced window configuration |
| `src/app.rs` | Tab and window lifecycle, close transactions, command dispatch, and menu state |
| `src/editor/` | Text state, history, encoding, line endings, and statistics |
| `src/platform/` | Native file pickers, file reveal, file I/O, and Windows system appearance |
| `src/ui/`, `src/theme/` | Widget layout and mono. visual styles |
| `assets/` | Local icon source, taskbar image, and Windows executable resources |
| `tests/` | Document integration tests and Windows smoke checklist |

Iced 0.14 uses Tiny Skia and Softbuffer for CPU rendering. The default WGPU feature is disabled to avoid the GPU stack on this small window. Font shaping and fallback use Cosmic Text. RFD supplies native Windows file pickers. Tempfile creates same-directory temporary files for safe replacement. The project has no telemetry, accounts, or background network requests.

Direct dependencies declare MIT (Iced, RFD) or MIT/Apache-2.0 (Tempfile), and Tiny Skia uses BSD-3-Clause. The resolved Linux and Windows graphs declare permissive license options. The Windows artifact’s third-party notice file includes mandatory companion terms such as Unicode-3.0 and uses the Apache-2.0 option for `self_cell`.

## Document behavior

- A blank editor has one logical line. A trailing newline starts an additional logical line. Character count uses Unicode scalar values and counts each logical line break once. It excludes the BOM.
- Open accepts valid UTF-8 text with or without a BOM. Files with malformed UTF-8 or NUL characters are rejected. Legacy encodings that happen to form valid UTF-8 sequences cannot be distinguished from UTF-8 by content alone.
- The editor uses LF internally and tracks the original LF, CRLF, or CR for each surviving line break. An inserted break uses the first ending found in the file, or CRLF if there is none. If editing places a lone CR directly before a lone LF, the LF is expanded to CRLF to keep both logical breaks on reopening.
- A path and save baseline are updated only after the complete output is written and persisted. On ordinary Save, a known external change or deletion produces an error. There is a narrow race between checking the destination and replacing it. Replacement may change file identity, hard-link relationships, or filesystem metadata beyond basic permissions.
- Canonical paths prevent opening or saving over another tab backed by the same path. Confirming Discard while closing the window advances to the next unsaved document. Canceling the window close keeps all open tabs and any edits still unsaved.
- History caps each undo and redo stack at 100 entries or 4 MiB of text and line endings, retaining at least one snapshot. Wrap and zoom apply across tabs. Zoom ranges from 50% to 200%.

## Window, menus, and tabs

- A 36 px custom title bar and 24 px status bar use Iced logical coordinates. Winit handles native drag, edge and corner resize, minimize, maximize and restore. Double-click the empty title region to toggle maximize. The Windows build embeds the original document icon in the executable.
- Click the document icon or press F10 for File, Edit, View, and Help. Arrow keys, Tab and Enter navigate menus. Escape and outside clicks dismiss them. Shift+F10 opens the active tab's context menu. Ctrl+Tab and Ctrl+Shift+Tab cycle tabs.
- Right-click a tab for Close, Close others, Close left, Close right, and Close all. Middle-click closes one tab. Copy file path and Reveal in File Explorer require an on-disk path. The Linux development build opens the containing folder through the desktop opener.
- Close operations collect stable target IDs and present dirty-document prompts in tab order. All targeted tabs remain open until the prompts are resolved. Cancel keeps unsaved edits and restores the original selection. Successful saves remain on disk. Closing every tab creates a blank one.
- Tab overflow scrolls horizontally and leaves space for the plus, drag region, and caption controls. Status shows a one-based logical line and Unicode-scalar column at the caret.

## Appearance and editor preferences

- Settings is under File and has two sections. Appearance has Dark, Light, and System plus an Animations on/off switch. Editor has a font family chooser and sizes 12, 13, 14, 15, 16, 18, 20, and 24 px.
- Dark, motion on, and 15 px are the defaults. The editor defaults to Consolas on Windows when installed and system monospace otherwise. Installed Cascadia Mono and Segoe UI are offered along with embedded Figtree and system monospace. A missing configured face falls back to system monospace. Zoom multiplies the base size independently. The Figtree UI font and document state are independent of the editor choices.
- The versioned `preferences.conf` lives under `%LOCALAPPDATA%\mono.notepad` on Windows, with `%APPDATA%` as a fallback, or under `$XDG_CONFIG_HOME/mono-notepad` on Linux, defaulting to `~/.config/mono-notepad`. It stores four preferences as text. Missing or unreadable files fall back to defaults. Invalid values use their defaults, and unsupported schema versions recover to the default configuration. Writes use a same-directory temporary file and atomic replacement. If the preferences file itself is open in the editor, settings changes stay in memory and the dialog reports the failed save.
- System mode reads the current per-user Windows app theme and watches registry notifications for changes. The watcher blocks between notifications. Linux currently uses Dark for System. Manual Windows desktop testing is required for live changes and picker appearance.
- Iced frame events drive short transitions only while active. Main and context menus open over 100 ms, cascading submenus open over 80 ms, and outgoing application, context, and submenu surfaces fade for 60 ms without accepting input. Settings option lists open over 80 ms and close immediately. Iced owns the option-list overlay lifecycle, so the selector border and fill settle after closure over 60 ms. Enabling the motion switch blends its colors over 100 ms. Disabling motion cancels all transitions. Tab and hover fills remain 80 ms, and the modal scrim remains 120 ms. Editor, theme switching, and toggle geometry are immediate.
- Settings ends after Font size. Preference storage and version access through Help → About are unchanged.
- Windows system appearance uses `windows-sys`, already present in the locked graph, as a direct Windows-only dependency. Upstream dependencies, the renderer, and the bundled font are otherwise unchanged.

## Text rendering investigation

- The pinned Winit enables Windows DPI awareness by default and attempts Per-Monitor V2 first, with fallbacks for older Windows APIs. Iced layout uses logical pixels and passes the current scale to Tiny Skia. The renderer asks Cosmic Text for glyphs at physical size. It rounds the line baseline contribution and applies physical pixel placement. Cosmic Text retains horizontal subpixel bins and uses Swash hinting with this font configuration. Bundled Figtree has TrueType hinting tables. No application code rescales a bitmap of the dialog.
- Default 1.3× line height can create fractional logical heights in small text. Some fractional physical positions remain at mixed display scales even with a whole logical line height. The compact Settings and menu changes use explicit 16 px lines and higher secondary text contrast in Dark. Other text sizes, font selection, hinting, and antialiasing remain as before.
- The screenshot indicates small low-contrast descriptions as a useful comparison point. It does not establish Windows display scale, DPI compatibility overrides, or whether the image was resampled. A native Windows capture at each scale is needed to confirm the cause and effect. See the [Windows smoke checklist](tests/windows-smoke.md).

## Performance and alpha limits

Windows targets are under 30 MB of idle RAM, under 300 ms cold startup, an executable under 15 MB, and near-zero idle CPU use. Tiny Skia avoids GPU initialization but repaints with the CPU. The editor keeps a text buffer, save baseline, and bounded snapshots and scans text on edits, which can slow down large documents. Unwrapped lines have a horizontal scrollbar with estimated content width. Keyboard movement does not automatically pan the horizontal viewport.

Custom caption controls use Iced widgets. The native Windows 11 Snap Layouts flyout on maximize-button hover and native screen-reader exposure for the custom controls are unavailable. Iced/Winit delegate normal movement and resizing to the OS. Windows edge Snap, keyboard Snap shortcuts, mixed-DPI monitor transitions, and taskbar work-area behavior require Windows desktop verification. Builds are unsigned, and this phase has no installer, crash recovery, autosave, session restoration, or live reload for external edits.

A paired Linux X11 release sample used the same cloud host, a focused window with three blank tabs, animations enabled, and eight seconds of idle after settling. Phase 02.2 measured 6,614,416 executable bytes, 13,036 KiB RSS, and 90 ms process CPU time. Phase 02.3 measured 6,620,968 bytes, 12,952 KiB RSS, and 80 ms process CPU time. These are single samples. Windows performance and cold startup were not measured.

## Roadmap

Measure startup, idle consumption, and executable size on Windows. Improve large-document history and no-wrap navigation. Evaluate search, remembered preferences, and full Linux support after the Windows foundation is validated.


### Stable Windows file associations

The stable Windows installer will offer mono.notepad as an available handler for `.txt`, `.log`, `.ini`, `.cfg`, `.conf`, and `.md`. It will expose these associations in **Open with** and **Windows Default Apps**. The initial registration excludes `.xml`, `.csv`, `.json`, `.yaml`, and `.yml`. Supported files can still be opened manually.

The launcher will accept one or more file arguments, including Unicode filenames and paths with spaces. It will open each supported file in a document tab and use the same validation and encoding rules as File → Open. The future **Integration** section will include a **Set as default** action that lets the user choose through Windows. Existing defaults and `UserChoice` entries remain under Windows and user control. Uninstallation will remove application-owned registration entries. Portable builds will run without automatic registry registration.

Association registration, argument handling for the shell, the installer, and the Integration section are future stable-release work.
