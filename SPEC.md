# mono.notepad · Phase 03

Version **0.1.0-alpha.3** targets Windows 10 and Windows 11 x64. The editor supports creating, opening, editing, saving, switching, and closing text documents. Clipboard commands, per-tab history, word wrap, zoom, Find and Replace, and Go to Line work from the editor and menus. Linux remains a development platform.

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

The existing Windows dependency licenses are supplemented by caseless (MIT) and unicode-normalization (MIT or Apache-2.0, with Unicode-3.0). Tiny Skia retains BSD-3-Clause. The resolved Linux and Windows graphs declare permissive license options. The Windows artifact’s third-party notice file includes mandatory companion terms such as Unicode-3.0 and uses the Apache-2.0 option for `self_cell`.

## Document behavior

- A blank editor has one logical line. A trailing newline starts an additional logical line. Character count uses Unicode scalar values and counts each logical line break once. It excludes the BOM.
- Open accepts valid UTF-8 text with or without a BOM. Files with malformed UTF-8 or NUL characters are rejected. Legacy encodings that happen to form valid UTF-8 sequences cannot be distinguished from UTF-8 by content alone.
- The editor uses LF internally and tracks the original LF, CRLF, or CR for each surviving line break. An inserted break uses the first ending found in the file, or CRLF if there is none. If editing places a lone CR directly before a lone LF, the LF is expanded to CRLF to keep both logical breaks on reopening.
- A path and save baseline are updated only after the complete output is written and persisted. On ordinary Save, a known external change or deletion produces an error. There is a narrow race between checking the destination and replacing it. Replacement may change file identity, hard-link relationships, or filesystem metadata beyond basic permissions.
- Canonical paths prevent opening or saving over another tab backed by the same path. Confirming Discard while closing the window advances to the next unsaved document. Canceling the window close keeps all open tabs and any edits still unsaved.
- History caps each undo and redo stack at 100 entries or 4 MiB of text and line endings, retaining at least one snapshot. Wrap and zoom apply across tabs. Zoom ranges from 50% to 200%.

## Window, menus, and tabs

- A 36 px custom title bar and 25 px status bar use Iced logical coordinates. Winit handles native drag, edge and corner resize, minimize, maximize and restore. Double-click the empty title region to toggle maximize. The Windows build embeds the original document icon in the executable.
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

## Viewport and selection

The Iced TextEditor uses the native Cosmic Text buffer for both axes. Scrollbar travel maps to the scrollable area and the thumb reflects the viewport portion, subject to a 24 px minimum. A widget reserves a stable 14 px gutter and delegates text, focus, keyboard movement, and IME to the existing TextEditor. Wheel, track paging, thumb dragging, Page Up and Down, Ctrl+Home and Ctrl+End, and caret movement act on that viewport. Offsets remain with each tab and clamp after changes to layout. Shift+wheel pans unwrapped text horizontally. Word wrap clears the horizontal offset.

The geometry index uses actual laid-out visual rows and widths for visited lines. Small documents are measured completely. For larger documents, unvisited lines contribute an estimate until Cosmic Text lays them out. A thumb can adjust as previously unmeasured lines come into view. The app avoids shaping all of a large file to compute its initial scrollbar. A 7 px thumb, neutral tones, and immediate hover and drag states keep scrollbar input direct. The thumb has no timed color transition.

Phase 02.3 built selection rectangles from the anchor across the full selected span, repeated layout work during drag, and copied the cursor line for status display. Text primitives also reported editor-wide damage when selection-only updates replaced the renderer's weak reference. Phase 03 draws the visible selection and batches visible search backgrounds, keeps text damage stable when glyphs and viewport are unchanged, clips glyph work to Tiny Skia's paint region, and skips redundant drag updates when the native caret and viewport remain unchanged. Long status columns use a nearby byte checkpoint for scalar counts. Holding the pointer beyond the editor scrolls the native viewport on demand until reentry, release, focus loss, or the document edge. Selection leaves text revisions, document statistics, search results, and history intact.

Iced attempts per-monitor Windows DPI awareness and rasterizes at the physical scale. The UI retains Figtree Regular and uses 13 logical px for regular labels, 12 for secondary and menu labels, and 19 for headings. The original Windows screenshot did not establish the cause of text softness. The Windows smoke checklist describes native-size capture at four display scales.

## Find, Replace, and Go to Line

- Ctrl+F focuses the inline Find field and selects its existing query. A short, single-line editor selection can seed a newly opened panel. Ctrl+H opens with Replace expanded. F3 and Shift+F3 step through matches and wrap. Enter in Find advances. Escape follows the menu, dialog, and Find dismissal order.
- Literal search uses the active tab. Query and option changes update results. The tab ID and text revision invalidate stale offsets. A case-folded copy is reused between queries for the current revision and released on tab change or closing Find. Search highlights only the visible portion of the document. The current match uses a distinct fill. It is revealed in full when it fits the viewport, with panning on either axis. The editor caret stays in place.
- Case-insensitive search uses Unicode default full case folding. It maps expansions such as `ß` to ranges in the original UTF-8 and accepts only complete source scalars. It uses locale-independent rules, so Turkish locale-specific folding and canonical normalization are outside scope. Whole word requires a boundary at each edge using Unicode identifier-continuation characters, which include combining marks and underscores. It has no locale-specific segmentation or regular expressions.
- Replace uses the current match, and Replace all uses a stable set of nonoverlapping matches from the same revision. Both support an empty replacement and preserve the BOM and the line endings of unaffected text. Replace all is one undo step. Changes stay in the editor until explicitly saved.
- Ctrl+G opens Go to Line. It accepts positive logical lines, including line 1 in an empty document and the last empty line after a trailing newline. Successful navigation places the caret at the start of the line, reveals it, and focuses the editor.

## Performance and alpha limits

Windows targets are under 30 MB of idle RAM, under 300 ms cold startup, an executable under 15 MB, and near-zero idle CPU use. Tiny Skia avoids GPU initialization but repaints with the CPU. The editor keeps a text buffer, save baseline, and bounded snapshots and scans text on edits. Initial search, Replace all, and first shaping of an extremely long line can take longer on large documents. Iced retains layout for visited lines. Linux measurements give development comparisons only.

Custom caption controls use Iced widgets. The native Windows 11 Snap Layouts flyout on maximize-button hover and native screen-reader exposure for the custom controls are unavailable. Iced/Winit delegate normal movement and resizing to the OS. Windows edge Snap, keyboard Snap shortcuts, mixed-DPI monitor transitions, and taskbar work-area behavior require Windows desktop verification. Builds are unsigned, and this phase has no installer, crash recovery, autosave, session restoration, or live reload for external edits.

A Linux x86-64 release microbenchmark measured 200 pointer drags that each changed the caret, plus separate layout, selection geometry, and status-column calls at 900 × 500 logical px and a 15 px editor font. The many-line wrapped cases extended a selection anchored near the start while the viewport was near the end. Numbers are per-call means in microseconds and exclude window composition and first shaping.

| Input | Phase 02.3 action / layout / selection / status | Phase 03 action / layout / selection / status |
| --- | ---: | ---: |
| 4,200 bytes, 40 lines | 0.30 / 0.43 / 0.23 / 0.04 | 0.81 / 0.04 / 1.65 / 0.03 |
| 1,020,500 bytes, 6,500 lines | 2.41 / 6.51 / 822.43 / 0.56 | 0.31 / 0.04 / 2.19 / 0.03 |
| 10,205,000 bytes, 65,000 lines | 92.09 / 55.10 / 7,973.46 / 0.81 | 0.31 / 0.04 / 3.85 / 0.04 |
| 494,000 bytes, one unwrapped line | 1.25 / 0.79 / 0.43 / 522.58 | 0.90 / 0.04 / 0.34 / 0.09 |

In the paired release runs, the approximately 10 MB selection generated over 129,000 rectangles in Phase 02.3 and at most nine in Phase 03. These timings isolate CPU work in the editor. A separate eight-second Linux X11 idle sample with three blank tabs measured 6,620,968 executable bytes, 13,036 KiB RSS, and 90 ms of process CPU for Phase 02.3, and 6,824,016 bytes, 13,024 KiB RSS, and 150 ms for the Phase 03 highlight-batching build. Each idle measurement is one sample from the same host.

For a 10,595,000-byte Linux sample with 390,000 literal matches, the first Unicode-insensitive query spent 83.4 ms inside the search routine. The median of five queries reusing the folded document was 3.4 ms. In a separate Linux X11 single-run comparison with 39,000 matches, batching search backgrounds changed query-to-paint from 455 to 153 ms and drag-to-paint from 323 to 142 ms. These wall-clock samples include X11 input delivery, software painting, and screenshot polling. Cold startup and manual Windows desktop performance remain unmeasured.

## Roadmap

Measure startup, idle consumption, and executable size on Windows. Improve large-document history and refine unmeasured scroll distances. Evaluate full Linux support after the Windows foundation is validated.


### Stable Windows file associations

The stable Windows installer will offer mono.notepad as an available handler for `.txt`, `.log`, `.ini`, `.cfg`, `.conf`, and `.md`. It will expose these associations in **Open with** and **Windows Default Apps**. The initial registration excludes `.xml`, `.csv`, `.json`, `.yaml`, and `.yml`. Supported files can still be opened manually.

The launcher will accept one or more file arguments, including Unicode filenames and paths with spaces. It will open each supported file in a document tab and use the same validation and encoding rules as File → Open. The future **Integration** section will include a **Set as default** action that lets the user choose through Windows. Existing defaults and `UserChoice` entries remain under Windows and user control. Uninstallation will remove application-owned registration entries. Portable builds will run without automatic registry registration.

Association registration, argument handling for the shell, the installer, and the Integration section are future stable-release work.
