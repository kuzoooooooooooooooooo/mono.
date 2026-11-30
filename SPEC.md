# mono.notepad · Phase 04.1

Version **0.1.0-alpha.4.1** targets Windows 10 and Windows 11 x64. The editor supports creating, opening, editing, saving, switching, and closing text documents. Clipboard commands, per-tab history, word wrap, zoom, Find and Replace, and Go to Line work from the editor and menus. Linux remains a development platform.

## Architecture

| Path | Responsibility |
| --- | --- |
| `src/main.rs`, `src/lib.rs` | Executable entry point, Windows GUI subsystem, and Iced window configuration |
| `src/app.rs` | Tab and window lifecycle, close transactions, command dispatch, and menu state |
| `src/session.rs`, `src/app/recovery.rs` | Local recovery format, storage ownership, and session lifecycle |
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
- History caps each undo and redo stack at 100 entries or 4 MiB of stored payload, retaining at least one operation. Common changes store UTF-8 text and line-ending splices. Large or widely distributed changes can use shared before and after snapshots. Wrap and zoom apply across tabs. Zoom ranges from 50% to 200%.

## Window, menus, and tabs

- A 36 px custom title bar and 25 px status bar use Iced logical coordinates. Winit handles native drag, edge and corner resize, minimize, maximize and restore. Double-click the empty title region to toggle maximize. The Windows build embeds the original document icon in the executable.
- Click the document icon or press F10 for File, Edit, View, and Help. Arrow keys, Tab and Enter navigate menus. Escape and outside clicks dismiss them. Shift+F10 opens the active tab's context menu. Ctrl+Tab and Ctrl+Shift+Tab cycle tabs.
- Right-click a tab for Close tab, Close other tabs, Close tabs to the left, and Close tabs to the right. The clicked tab anchors these actions even when inactive. Middle-click closes one tab. Copy file path and Reveal in File Explorer require an on-disk path. The Linux development build opens the containing folder through the desktop opener.
- Close operations collect stable target IDs and present dirty-document prompts in tab order. All targeted tabs remain open until the prompts are resolved. Cancel keeps unsaved edits and restores the original selection. Successful saves remain on disk. Closing every tab creates a blank one.
- Tab overflow scrolls horizontally and leaves space for the plus, drag region, and caption controls. Status shows a one-based logical line and Unicode-scalar column at the caret.

## Appearance and editor preferences

- Settings is under File. Appearance has Dark, Light, and System plus an Animations on/off switch. Editor has a font family chooser and sizes 12, 13, 14, 15, 16, 18, 20, and 24 px. Session has an off-by-default Restore previous session switch and the description “Reopen tabs and unsaved drafts.”
- Dark, motion on, and 15 px are the defaults. The editor defaults to Consolas on Windows when installed and system monospace otherwise. Installed Cascadia Mono and Segoe UI are offered along with embedded Figtree and system monospace. A missing configured face falls back to system monospace. Zoom multiplies the base size independently. The Figtree UI font and document state are independent of the editor choices.
- The versioned `preferences.conf` lives under `%LOCALAPPDATA%\mono.notepad` on Windows, with `%APPDATA%` as a fallback, or under `$XDG_CONFIG_HOME/mono-notepad` on Linux, defaulting to `~/.config/mono-notepad`. Schema version 2 stores five preferences as text. Version 1 retains all earlier values and defaults recovery to off. Missing or unreadable files fall back to defaults. Invalid values use their defaults, and unsupported schema versions recover to the default configuration. Writes use a same-directory temporary file and atomic replacement. If the preferences file itself is open in the editor, settings changes stay in memory and the dialog reports the failed save.
- System mode reads the current per-user Windows app theme and watches registry notifications for changes. The watcher blocks between notifications. Linux currently uses Dark for System. Manual Windows desktop testing is required for live changes and picker appearance.
- Iced frame events drive short transitions only while active. Main and context menus open over 100 ms, cascading submenus open over 80 ms, and outgoing application, context, and submenu surfaces fade for 60 ms without accepting input. Settings option lists open over 80 ms and close immediately. Iced owns the option-list overlay lifecycle, so the selector border and fill settle after closure over 60 ms. Enabling the motion switch blends its colors over 100 ms. Disabling motion cancels all transitions. Tab and hover fills remain 80 ms, and the modal scrim remains 120 ms. Editor, theme switching, and toggle geometry are immediate.
- Settings ends after the Session switch. Preference storage and version access through Help → About are unchanged.
- Windows system appearance uses `windows-sys`, already present in the locked graph, as a direct Windows-only dependency. Upstream dependencies, the renderer, and the bundled font are otherwise unchanged.

## Session recovery

### Storage and persistence

- Recovery is optional and stores local unencrypted drafts. The Windows root is `%LOCALAPPDATA%\mono.notepad\recovery`, with the preferences directory as a fallback. Linux uses `$XDG_STATE_HOME/mono-notepad/recovery`, then `~/.local/state/mono-notepad/recovery`, then the preferences directory when needed.
- A process holds the OS lock in `owner.lock` for the active store. Other windows report that recovery is occupied and use the ordinary save prompts. They can open and edit files as usual. Restart after the owner closes to restore the shared session. The owning window can disable recovery and release the lock after cleaning.
- `current/session.tsv` uses version 1, with a header and one record per tab in display order. It contains the active tab ID, wrap, zoom, native path, cursor and selection anchor, first visible logical line and inner offset, and horizontal offset. The paths use hex-encoded Windows UTF-16LE or Unix native path bytes. Dirty records also carry BOM and preferred newline information, with each existing line ending retained in the draft bytes. Recovery uses an ordinary selection anchor. Undo, redo, transient search state, and render caches are omitted.
- Clean files reopen from disk and the editor clamps restored carets and viewports to current content. Open validates and loads all available tabs on the recovery worker at startup, including inactive clean tabs. This makes the restored tab strip accurate and can increase startup time and memory with many large files. The usual bounded layout cache still applies.
- The editor schedules a write after about 750 ms of inactivity and after at most 2 seconds of sustained changes when the worker is free. One write runs at a time. The worker streams UTF-8 through a buffer from shared immutable text and only writes changed drafts and required baselines. Each new blob is flushed before atomic manifest replacement. Before acknowledging an explicit close or window shutdown the worker verifies reused blobs by streaming their checksum, and regenerates invalid copies from live text. Retired blobs are removed after the commit is durable. Unix synchronizes directory metadata where required. The Windows implementation flushes files and uses same-directory replacement. OS and disk behavior still govern power-loss durability.

### Close, crashes, and external changes

- With an available store and recovery enabled, normal window close waits for the final commit. Failed commits offer Cancel or Review changes, which opens the existing Save, Discard, or Cancel workflow. Explicit dirty tab closes always ask. A successful explicit close commits the tab's exclusion before applying the close to the window.
- A crash or forced quit restores the last successful commit. Recent changes may be missing. Startup keeps readable entries when other rows or files fail. Damaged, unsupported, or interrupted copies are moved to `preserved-*/session` for manual recovery. If moving the data fails, the app reports the storage problem and leaves the current files in place. Copy drafts outside the recovery directory before opening them. The current store is cleaned when recovery is disabled, with unknown or unresolved copies preserved and cleanup failures reported. Turning it off leaves live drafts in the editor.
- A dirty file-backed draft retains its save baseline. Recovery compares the current on-disk bytes exactly and reports changed, redirected, missing, or inaccessible originals. Ordinary Save retains its external-modification protection and a recovered conflict routes to Save As. A missing or invalid baseline blocks a same-path save. Saving to another location requires the ordinary overwrite confirmation where applicable. Blob length and a checksum detect accidental damage. Original-file safety relies on exact comparison with the baseline. Recovery writes stay in the private recovery directory.

## Viewport and selection

The Iced TextEditor uses the native Cosmic Text buffer for both axes. Scrollbar travel maps to the scrollable area and the thumb reflects the viewport portion, subject to a 24 px minimum. A widget reserves a stable 14 px gutter and delegates text, focus, keyboard movement, and IME to the existing TextEditor. Wheel, track paging, thumb dragging, Page Up and Down, Ctrl+Home and Ctrl+End, and caret movement act on that viewport. Offsets remain with each tab and clamp after changes to layout. Shift+wheel pans unwrapped text horizontally. Word wrap clears the horizontal offset.

With Animations on, discrete wheel lines and scrollbar track paging move on input and follow a time-based ease-out toward one clamped target. Repeated input retains the frame clock, and reversals start from the displayed viewport. An Iced widget schedules redraws about 16.7 ms apart and advances the native viewport before the frame paints. A transition settles within its 100 ms deadline after the last input, subject to the next available redraw. The thumb tracks that viewport and scheduled scroll frames stop at the target. Pixel and fractional line input remain immediate, as do thumb dragging, selection and edge scrolling, keyboard movement, match reveals, and Go to Line. Iced exposes the wheel delta but cannot identify every input device, so a touchpad reporting whole-line steps follows the discrete path. Tab switches, layout changes, selection, and direct navigation cancel the transition at the displayed viewport.

The geometry index uses actual laid-out visual rows and widths for visited lines. Small documents are measured completely. For larger documents, unvisited lines contribute an estimate until Cosmic Text lays them out. A thumb can adjust as previously unmeasured lines come into view. The app avoids shaping all of a large file to compute its initial scrollbar. A 7 px thumb, neutral tones, and immediate hover and drag states keep scrollbar input direct. The thumb has no timed color transition. Cosmic Text keeps the shared immutable text and lazily allocated line layout. Editor cache eviction starts above 360 retained lines or 4 MiB of estimated shaping and layout capacity. It drops the farthest offscreen lines first until a 144-line margin and 3 MiB retention target are met. Visible lines stay available, including a single line that exceeds the byte budget on its own. Those estimates exclude allocator overhead and font-system caches.

Phase 02.3 built selection rectangles from the anchor across the full selected span, repeated layout work during drag, and copied the cursor line for status display. Text primitives also reported editor-wide damage when selection-only updates replaced the renderer's weak reference. Phase 03 draws the visible selection and batches visible search backgrounds, keeps text damage stable when glyphs and viewport are unchanged, clips glyph work to Tiny Skia's paint region, and skips redundant drag updates when the native caret and viewport remain unchanged. Long status columns use a nearby byte checkpoint for scalar counts. Holding the pointer beyond the editor scrolls the native viewport on demand until reentry, release, focus loss, or the document edge. Selection leaves text revisions, document statistics, search results, and history intact.

Iced attempts per-monitor Windows DPI awareness and rasterizes at the physical scale. The UI retains Figtree Regular and uses 13 logical px for regular labels, 12 for secondary and menu labels, and 19 for headings. The original Windows screenshot did not establish the cause of text softness. The Windows smoke checklist describes native-size capture at four display scales.

## Find, Replace, and Go to Line

- Ctrl+F focuses the inline Find field and selects its existing query. A short, single-line editor selection can seed a newly opened panel. Ctrl+H opens with Replace expanded. F3 and Shift+F3 step through matches and wrap. Enter in Find advances. Escape follows the menu, dialog, and Find dismissal order.
- Literal search uses the active tab. Query and option changes update results. The tab ID and text revision invalidate stale offsets. Short ASCII-insensitive queries read the original text directly. Unicode and long ASCII queries can reuse a folded copy for the current revision. The cache is released when Find closes, its query is cleared, or the active document changes. Match offsets use compact storage for documents fitting 32-bit byte positions. Search highlights only the visible portion of the document. The current match uses a distinct fill. It is revealed in full when it fits the viewport, with panning on either axis. The editor caret stays in place.
- Case-insensitive search uses Unicode default full case folding. It maps expansions such as `ß` to ranges in the original UTF-8 and accepts only complete source scalars. It uses locale-independent rules, so Turkish locale-specific folding and canonical normalization are outside scope. Whole word requires a boundary at each edge using Unicode identifier-continuation characters, which include combining marks and underscores. It has no locale-specific segmentation or regular expressions.
- Replace uses the current match, and Replace all uses a stable set of nonoverlapping matches from the same revision. Both support an empty replacement and preserve the BOM and the line endings of unaffected text. Replace all is one undo step. Changes stay in the editor until explicitly saved.
- Ctrl+G opens Go to Line. It accepts positive logical lines, including line 1 in an empty document and the last empty line after a trailing newline. Successful navigation places the caret at the start of the line, reveals it, and focuses the editor.

## Performance and alpha limits

Windows targets are under 30 MB of idle RAM, under 300 ms cold startup, an executable under 15 MB, and near-zero idle CPU use. Tiny Skia avoids GPU initialization but repaints with the CPU. The editor keeps a text buffer and save baseline. Common edits use reversible history deltas and large edits can retain shared snapshots. Edits still scan contiguous text for statistics and exact dirty detection. Initial search, Replace all, and first shaping of an extremely long line can take longer on large documents. The editor retains visible layout and a nearby scrolling margin. Linux measurements give development comparisons only.

Custom caption controls use Iced widgets. The native Windows 11 Snap Layouts flyout on maximize-button hover and native screen-reader exposure for the custom controls are unavailable. Iced/Winit delegate normal movement and resizing to the OS. Windows edge Snap, keyboard Snap shortcuts, mixed-DPI monitor transitions, and taskbar work-area behavior require Windows desktop verification. Builds are unsigned. The stable roadmap covers the installer and file associations. External changes are detected at recovery and save time.

A Linux x86-64 release microbenchmark measured 200 pointer drags that each changed the caret, plus separate layout, selection geometry, and status-column calls at 900 × 500 logical px and a 15 px editor font. The many-line wrapped cases extended a selection anchored near the start while the viewport was near the end. Numbers are per-call means in microseconds and exclude window composition and first shaping.

| Input | Phase 02.3 action / layout / selection / status | Phase 03 action / layout / selection / status |
| --- | ---: | ---: |
| 4,200 bytes, 40 lines | 0.30 / 0.43 / 0.23 / 0.04 | 0.81 / 0.04 / 1.65 / 0.03 |
| 1,020,500 bytes, 6,500 lines | 2.41 / 6.51 / 822.43 / 0.56 | 0.31 / 0.04 / 2.19 / 0.03 |
| 10,205,000 bytes, 65,000 lines | 92.09 / 55.10 / 7,973.46 / 0.81 | 0.31 / 0.04 / 3.85 / 0.04 |
| 494,000 bytes, one unwrapped line | 1.25 / 0.79 / 0.43 / 522.58 | 0.90 / 0.04 / 0.34 / 0.09 |

In the paired release runs, the approximately 10 MB selection generated over 129,000 rectangles in Phase 02.3 and at most nine in Phase 03. These timings isolate CPU work in the editor. A separate eight-second Linux X11 idle sample with three blank tabs measured 6,620,968 executable bytes, 13,036 KiB RSS, and 90 ms of process CPU for Phase 02.3, and 6,824,016 bytes, 13,024 KiB RSS, and 150 ms for the Phase 03 highlight-batching build. Each idle measurement is one sample from the same host.

For a 10,595,000-byte Linux sample with 390,000 literal matches, the first Unicode-insensitive query spent 83.4 ms inside the search routine. The median of five queries reusing the folded document was 3.4 ms. In a separate Linux X11 single-run comparison with 39,000 matches, batching search backgrounds changed query-to-paint from 455 to 153 ms and drag-to-paint from 323 to 142 ms. These wall-clock samples include X11 input delivery, software painting, and screenshot polling. Cold startup and manual Windows desktop performance remain unmeasured.

## Phase 03.1 memory profile

The owner reported 6.8 MB for an empty Windows process and, with the exact 5 MiB fixture, 134.4 MB for Phase 03, 39.2 MB for Phase 03.1, and 106.1 MB for Windows Notepad. Phase 03.1 met the under-50 MB target in the owner's Windows Task Manager test. The Linux data below use different counters.

The exact fixture has 5,242,880 bytes, 298,938 logical lines, 298,937 LF separators, and SHA-256 `daad58b316d89983074fda92caee805c95cb292f13036ca6688f0dac552aff4e`. It has no BOM or final newline. [Fixture generator](tools/generate-memory-fixture.py)

### Allocation breakdown

A Linux x86-64 release probe counted live Rust allocation requests after warming fonts with a small document. It excluded the fixture bytes read by the probe, GUI surfaces, allocation rounding and fragmentation, and allocator-reserved pages. Peaks count coexisting Rust requests during growth or temporary copies. The desktop RSS samples include process pages and are reported separately.

- Cosmic Text's record was 248 bytes, including 120 bytes of default attributes and inline cache state. The 524,288-slot capacity reserved 124 MiB of requested line storage, of which 70.7 MiB was the initialized records. Separate line strings requested another 4.7 MiB before allocator overhead.
- Phase 03.1 uses 56-byte records. The 298,938 exact slots request 16.0 MiB. Lines share UTF-8 backing storage and an attributes list and allocate layout state lazily. Editing materializes affected lines. The editor can retain the original backing allocation while untouched lines still refer to it.
- Viewport storage fell from 16.0 to 2.53 MiB. Compact line measurements have exact logical indices and summaries over 64-line blocks. Jumps use the block tree and inspect at most one block. Previously visited measurements remain after glyph eviction.
- The clean normalized document and saved state share text with native line slices. LF files reuse the file-read allocation and uniform line endings use a kind and count. The 32-bit line starts use 1.14 MiB on the fixture, with a native-width fallback for larger byte positions. Column checkpoints are allocated only for long lines.
- On the warm ASCII probe, dropping the document left about 3 KiB of additional live requests. Desktop RSS can remain higher after closure due to resident pages retained by the allocator, fonts, and renderer. A 1000 × 700 32-bit frame itself is 2.67 MiB before alpha masks and compositor buffers. Process RSS alone does not attribute retained pages to these components.

| Exact fixture stage, live Rust heap in MiB | Phase 03 | Phase 03.1 |
| --- | ---: | ---: |
| Native editor constructed | 128.7 | 21.0 |
| Native editor with viewport laid out | 144.8 | 23.6 |
| Native editor after 240 scrollbar jumps | 177.1 | 24.3 |
| Document and saved state constructed, including native editor | 143.5 | 22.1 |
| Find active with 287,442 results | 156.5 | 26.1 |
| Find closed | 143.5 | 22.1 |
| One character edited | 152.3 | 27.1 |
| Undo live | 152.3 | 22.1 |
| Undo request peak | 342.4 | 32.1 |
| Document opening request peak | 199.6 | 22.1 |

The same probe took 349.7 ms and 235.4 ms for 240 jumps, 89 and 90 µs for 200 already-laid-out drag updates, and 9.28 and 6.65 ms for the first ASCII query. This excludes OS input and rendering latency. Layout can be recomputed when returning outside the cache margin. Very long individual lines still need their own shaping and glyph storage. Wide Unicode queries, dirty text revisions, and bulk history can temporarily use additional memory.

The warm probe also advanced from top to bottom in overlapping viewports. Phase 03 retained 298,938 shaped lines and 1,416.5 MiB of live requests. Phase 03.1 retained 150 shaped lines and 24.2 MiB. The synthetic sweep took 15.4 and 20.6 seconds, respectively. Eviction adds work when revisiting lines and trades cache throughput for bounded memory. This sweep measures continuous shaping without OS presentation or human input.

### Linux desktop benchmarks

The same Debian x86-64 host ran the two release builds with Xorg, a 1000 × 700 window, default 15 px monospace and wrap enabled except for the long single-line test. A scripted picker selected local fixtures. The open interval runs from the picker handing off the path to the first changed tab frame. RSS is sampled from `/proc` approximately every 14 ms during settling and may miss shorter peaks. Values show the median and range across three runs per build for the first opening of the exact file and its edit cycle.

| Exact 5 MiB fixture, RSS MiB | Phase 03 | Phase 03.1 |
| --- | ---: | ---: |
| Before opening | 12.7 (12.7–16.6) | 12.6 (12.6–14.7) |
| Peak sampled while opening | 122.6 (122.5–123.4) | 38.4 (38.4–39.4) |
| Settled after opening | 122.6 (122.5–123.4) | 38.4 (38.4–39.4) |
| After scrollbar drag | 126.5 (126.3–127.3) | 39.2 (39.2–39.6) |
| Find active | 139.9 (139.7–140.7) | 41.9 (41.8–42.8) |
| Find closed | 135.5 (135.3–136.3) | 39.7 (39.6–40.6) |
| After inserting one character | 138.2 (138.0–139.0) | 44.2 (44.1–44.6) |
| Undo peak sampled | 213.4 (213.2–214.2) | 40.3 (40.3–40.7) |
| After undo | 142.7 (142.5–143.5) | 40.3 (40.3–40.7) |
| Redo peak sampled | 228.9 (228.7–229.2) | 45.3 (45.3–45.7) |
| After closing | 56.8 (37.4–57.0) | 17.2 (17.2–17.6) |

Median open-to-first-paint was 483 ms (283–593) against 167 ms (110–213). Both builds used a median 60 ms of process CPU over about three seconds with a focused blank document. The executables were 6,824,872 and 6,863,480 bytes. An isolated Replace All run on the fixture sampled peaks of 243.0 and 44.8 MiB. Its undo sampled peaks of 241.6 and 60.0 MiB, and its redo sampled 241.6 and 60.8 MiB. Those stages still include whole-document work for a widely distributed operation.

| Additional fixture or state, settled RSS MiB | Phase 03 | Phase 03.1 |
| --- | ---: | ---: |
| Empty document | 12.7 | 12.6 |
| Small UTF-8 | 14.4 | 14.2 |
| 1 MiB numbered Unicode and Cyrillic lines | 22.4 | 16.6 |
| 10 MiB varied lines | 75.1 | 28.4 |
| 174 KB single unwrapped line, fresh process | 58.6 | 58.4 |
| 50 MiB varied lines | 210.3 | 113.7 |
| 5 MiB and 10 MiB open together after the 50 MiB case | 181.7 | 69.6 |
| Closed after three repeated 5 MiB cycles in that process | 85.2 | 69.6 |

The additional matrix uses one run per build and later cases can reflect allocator pages retained from earlier ones. The nearly unchanged fresh long-line result isolates the cost of laying out and caching one unusually large visual line. Windows working set and private memory can be sampled using the built-in counters. [Windows benchmark instructions](README.md#compare-memory-on-windows)

## Phase 04 release benchmark

Three fresh Linux x86-64 X11 release runs per build at a 1000 × 700 window and 100% scaling. Each opened the exact Phase 03.1 fixture described above. Whole-process RSS includes resident shared pages. Stage peaks use samples about 10 ms apart and can miss shorter excursions. The wheel train sent 40 downward wheel steps over about 0.7 seconds with Animations on. The edit stage typed one character and waited 1.8 seconds. In the recovery-on runs this included writing the draft and its baseline. Both test files and the untitled draft were opened before recording the matched three-tab state.

| RSS in MiB, median | Phase 03.1 | Phase 04 off | Phase 04 on |
| --- | ---: | ---: | ---: |
| Empty idle RSS | 12.62 | 12.75 | 12.95 |
| Peak opening RSS | 38.39 | 38.52 | 38.66 |
| Settled open RSS | 38.39 | 38.52 | 38.67 |
| Peak wheel train RSS | 38.77 | 39.12 | 39.20 |
| Peak edit and recovery-window RSS | 43.97 | 44.19 | 44.30 |
| Settled after closing the large tab RSS | 15.58 | 15.93 | 16.04 |
| Matched three-tab state RSS | 41.58 | 41.72 | 41.92 |
| Three tabs restored in a fresh process RSS | — | — | 37.59 |

The median process CPU times in table order were 60, 50, 60 ms over the 3-second empty idle sample and 780, 900, 920 ms during the 1.3-second wheel sample. The subsequent wheel settle sample recorded 0 ms median CPU time with recovery on. Linux release executables were 6,863,480 bytes for Phase 03.1 and 7,002,016 bytes for Phase 04. These measurements describe the Linux builds. The owner's subsequent Windows Task Manager test measured 40.2 MB for Phase 04 with the same file. The owner confirmed Phase 04 selection, tab menu, recovery, and viewport restoration, and reported severe wheel stutter with Animations both on and off.

## Phase 04.1 scrolling investigation

### Method

The unmodified Phase 03.1 and 04 release binaries were compared with Phase 04.1 on Linux x86-64 X11, using a 1000 × 700 window at 100% scale. Each combination used three fresh processes and the exact 5 MiB fixture with 298,938 logical lines and the SHA-256 listed in the memory profile above. The input cases sent six isolated wheel steps, 45 steps at 30 Hz, 90 steps at 90 Hz with a reversal, and a 120-step back-and-forth sweep. XTest injected the steps and XDamage observed window updates from the X server. The instrumented builds received 90 Iced deltas for the 45-step XTest sequence. All builds used identical injection. These observations end at the X11 window surface and include repeated copies that can leave the same pixels on screen.

Temporary release probes timed widget delivery, application dispatch, viewport changes, shaping and layout, extent updates, cache eviction, damage diffing, Tiny Skia painting, Softbuffer acquisition and submission, and recovery work separately. The desktop measurements use ordinary release binaries. The shipped application contains no probe code.

### Confirmed costs on Linux

- The editor's opaque background used Tiny Skia's masked antialiased quad path over most of the damaged window. Phase 04 spent a median **26.0 ms** drawing quads during the 30 Hz immediate run, out of **28.3 ms** for the renderer. Text drawing took **1.88 ms**, including glyph lookup, placement, clipping, and blending. Background clearing took **0.23 ms**, mask updates **0.08 ms**, and damage comparison and Softbuffer submission each took about **0.01 ms** on this host. The matching Phase 04.1 run spent **0.77 ms** on quads and **3.96 ms** in the renderer. The change writes fully opaque pixel spans only where rectangular coverage is known. Antialiased edges, text, overlays, highlights, and platform presentation use their existing paths.
- Phase 04 immediate viewport work took a median **0.14 ms** for shaping and layout, **0.0013 ms** for observed extents, and under **0.001 ms** to evict layouts. It performed no document rewrite. During the repeated reversal sweep, **516 of 7,680** layout visits missed the Phase 04 cache. Phase 04.1 incurred **240 of 7,680** misses on the same immediate sweep. The larger retained neighborhood and the byte budget trade some nearby memory for reuse and release unusually expensive offscreen lines earlier. The first forward sweep incurred 270 misses in both builds. The cache performs no speculative layout.
- Phase 04 restarted the easing curve on each detent and advanced through the application frame subscription after the prior paint. Phase 04.1 starts on input and updates the viewport in the editor's scheduled redraw, before paint. Repeated input changes one target and keeps the timing of the next frame. The application still submits the existing buffer on expose and other native redraws. Full-buffer submission preserves platform expose handling.
- During scrolling in a dirty Phase 04.1 session, the median timing around each recovery signature check and queue pump ranked below **0.001 ms**. The initial edit produced two blobs in one **36.16 ms** worker operation. Later viewport commits wrote zero blobs and took **1.76–2.11 ms** on the worker. Final close verified the existing blobs and committed with zero new copies. Recovery metadata retains the same debounce and atomic replacement.

### Exact 5 MiB results

Isolated latency is time from an injected wheel step to the first observed X11 window update. Intervals are pooled across three 90 Hz reversal bursts and listed as median, 95th percentile, 99th percentile, and longest. Counts over 33.3 ms describe delayed X11 window updates. CPU is median process CPU over the roughly 1.13-second burst and the 1.5-second idle sample. RSS is median Linux resident memory.

| Phase | Animations / recovery | Isolated update, ms | Burst gaps, ms | Gaps over 33.3 ms | Burst CPU, ms | Empty / open RSS, MiB | Idle CPU, ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 03.1 | Off / Off | 32.36 | 28.68 / 32.76 / 41.89 / 57.5 | 5/104 | 1040.0 | 12.68 / 38.45 | 0.0 |
| 04 | Off / Off | 30.52 | 28.13 / 31.02 / 33.73 / 33.76 | 2/109 | 1050.0 | 12.75 / 38.52 | 0.0 |
| 04 | Off / On | 33.68 | 28.93 / 33.36 / 36.71 / 38.0 | 6/106 | 1050.0 | 13.04 / 38.75 | 0.0 |
| 04 | On / Off | 2.29 | 27.94 / 76.51 / 87.27 / 95.14 | 20/109 | 1110.0 | 12.85 / 38.62 | 30.0 |
| 04.1 | Off / Off | 5.51 | 10.89 / 16.01 / 27.14 / 36.81 | 2/280 | 310.0 | 12.82 / 38.59 | 0.0 |
| 04.1 | Off / On | 5.8 | 10.85 / 20.26 / 32.98 / 37.04 | 2/265 | 310.0 | 12.97 / 38.69 | 0.0 |
| 04.1 | On / Off | 4.36 | 7.57 / 14.49 / 17.32 / 19.83 | 0/434 | 250.0 | 12.8 / 38.56 | 10.0 |
| 04.1 | On / On | 5.41 | 7.66 / 15.31 / 17.31 / 34.09 | 1/409 | 250.0 | 13.01 / 38.73 | 0.0 |


The Phase 04 animation path can submit an unchanged frame immediately on input, so that row records submission latency only. A single additional pass covered a small file, 1 MiB of Ukrainian and Cyrillic text with emoji, 10 MiB of mixed text, 50 MiB of mostly short lines, long wrapped text, and a very long unwrapped line. Variable layouts, dense highlights, and the largest files can still use most of one CPU core during a synthetic burst. The 90 Hz burst intentionally exceeds a 60 Hz display's frame budget. The renderer's X11 submission times exclude monitor scanout and Windows DWM scheduling. The Linux release executable was 7,008,328 bytes, compared with 7,002,016 bytes in Phase 04 and 6,863,480 bytes in Phase 03.1. The owner-provided Windows figures above refer to earlier builds. Phase 04.1 requires the owner's Windows desktop acceptance pass. [Windows smoke procedure](tests/windows-smoke.md#phase-041-scrolling-performance)

## Roadmap

Measure startup, idle consumption, and executable size on Windows. Improve large-document history and refine unmeasured scroll distances. Evaluate full Linux support after the Windows foundation is validated.


### Stable Windows file associations

The stable Windows installer will offer mono.notepad as an available handler for `.txt`, `.log`, `.ini`, `.cfg`, `.conf`, and `.md`. It will expose these associations in **Open with** and **Windows Default Apps**. The initial registration excludes `.xml`, `.csv`, `.json`, `.yaml`, and `.yml`. Supported files can still be opened manually.

The launcher will accept one or more file arguments, including Unicode filenames and paths with spaces. It will open each supported file in a document tab and use the same validation and encoding rules as File → Open. The future **Integration** section will include a **Set as default** action that lets the user choose through Windows. Existing defaults and `UserChoice` entries remain under Windows and user control. Uninstallation will remove application-owned registration entries. Portable builds will run without automatic registry registration.

Association registration, argument handling for the shell, the installer, and the Integration section are future stable-release work.
