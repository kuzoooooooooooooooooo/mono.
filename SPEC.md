# mono.notepad · Phase 01

Version **0.1.0-alpha.1** targets Windows 10 and Windows 11 x64. The editor supports creating, opening, editing, saving, switching, and closing text documents. Clipboard commands, per-tab history, word wrap, and zoom work from the editor and menus. Linux is a development platform for this phase.

## Architecture

| Path | Responsibility |
| --- | --- |
| `src/main.rs`, `src/lib.rs` | Executable entry point, Windows GUI subsystem, and Iced window configuration |
| `src/app.rs` | Tab and window lifecycle, command dispatch, and open and save flows |
| `src/editor/` | Text state, history, encoding, line endings, and statistics |
| `src/platform/` | Native file pickers and file I/O |
| `src/ui/`, `src/theme/` | Widget layout and mono. visual styles |
| `assets/` | Reserved for mono. assets |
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

## Performance and alpha limits

Windows targets are under 30 MB of idle RAM, under 300 ms cold startup, an executable under 15 MB, and near-zero idle CPU use. Tiny Skia avoids GPU initialization but repaints with the CPU. The editor keeps a text buffer, save baseline, and bounded snapshots and scans text on edits, which can slow down large documents. Unwrapped lines have a horizontal scrollbar with estimated content width. Keyboard movement does not automatically pan the horizontal viewport.

Windows performance, native dialog behavior, system font fallback, and console suppression require a Windows smoke run. Builds are unsigned, and this phase has no installer, crash recovery, autosave, session restoration, or live reload for external edits.

## Roadmap

Measure startup, idle consumption, and executable size on Windows. Improve large-document history and no-wrap navigation. Evaluate search, remembered preferences, and full Linux support after the Windows foundation is validated.
