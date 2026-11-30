# mono.notepad

mono.notepad is a lightweight native text editor from mono. for 64-bit Windows 10 and Windows 11. Version **0.1.0-alpha.4.1** includes document tabs, multiline editing, UTF-8 file open and save, undo and redo, clipboard commands, word wrap, zoom, Find and Replace, Go to Line, native-view scrollbars, and optional local session recovery.

## Download the Windows build

1. Sign in to GitHub and open the repository’s [Actions tab](https://github.com/kuzoooooooooooooooooo/mono./actions).
2. Select **Windows x64 build** and open a successful run for the branch or commit you want.
3. Under **Artifacts**, download **mono-notepad-windows-x64**.
4. Extract the ZIP and double-click **mono-notepad.exe**.

The executable runs on Windows x64 without Rust, Cargo, Git, or VS Code. Access to the repository and an unexpired workflow artifact are required.

## Use the editor

| Keys | Action |
| --- | --- |
| Ctrl+N or Ctrl+T | New document tab |
| Ctrl+O | Open |
| Ctrl+S | Save |
| Ctrl+Shift+S | Save As |
| Ctrl+W | Close tab |
| Ctrl+Z or Ctrl+Y | Undo or redo |
| Ctrl+A | Select all |
| Ctrl+C, Ctrl+X or Ctrl+V | Copy, cut or paste |
| Ctrl+Plus, Ctrl+Minus or Ctrl+0 | Zoom in, zoom out or reset |

Click the document icon or press F10 to open the application menu. Right-click a tab or press Shift+F10 for tab actions. Middle-click closes a tab, and Ctrl+Tab cycles tabs.

Open **File → Settings** to choose the theme, optional animations, editor font, base font size, and session recovery. Preferences are applied immediately and stored locally.

Use **Ctrl+F** to find and **Ctrl+H** to expand Replace. F3 and Shift+F3 navigate matches. **Ctrl+G** jumps to a one-based logical line. Escape dismisses the active menu, dialog, or Find panel.

Use **View → Word wrap** to switch between wrapping and horizontal scrolling. The wheel and scrollbar track clicks scroll smoothly with Animations enabled. Touchpad input reported as pixels or fractional wheel lines, thumb dragging, and caret and selection movement stay immediate. Use Shift+wheel to pan horizontally in unwrapped text. The dot on a tab marks unsaved changes. Closing a modified tab always offers Save, Discard, and Cancel.

Existing UTF-8 files keep their BOM and line endings. New files use UTF-8 without a BOM and CRLF line endings. Text that fails UTF-8 validation or contains NUL characters is rejected.

## Restore tabs and drafts

Turn on **File → Settings → Session → Restore previous session** to reopen tabs and unsaved drafts on the next launch. A normal window close waits for recovery to finish. With the setting off, or when recovery storage is unavailable, the window uses the usual unsaved-change prompts. A forced quit can recover work through the last successful recovery write. The editor keeps undo, redo, and Find history in memory for the current launch.

**Recovery copies contain unencrypted text.** On Windows they live in `%LOCALAPPDATA%\mono.notepad\recovery` with the preferences directory as a fallback. On Linux they live in `$XDG_STATE_HOME/mono-notepad/recovery`, usually `~/.local/state/mono-notepad/recovery`. The app leaves original files untouched during recovery. When the original has changed or disappeared, use **Save As** to write the recovered draft to a different location.

One process at a time owns recovery. Other instances still work and use regular save prompts. Turning recovery off preserves open tabs and edits and removes recovery data the app can safely identify. If the app reports unresolved copies, copy the indicated draft files to a separate folder before opening them. The app reserves its recovery directory for internal writes. [Storage and conflict behavior](SPEC.md#session-recovery)

## Compare memory on Windows

Use the same Windows session, window size and scaling, editor font and zoom, wrap setting, focus state, and action timing for each run. Start each run with a fresh process and one blank document. Compare Phase 03 and Windows Notepad for historical context, and compare Phase 03.1, Phase 04, and Phase 04.1 using both recovery and animation settings. Keep a blank tab open after closing the test file if the editor would otherwise exit. Repeat each run three times when practical. Leave the fixture unchanged and close the other editors before starting the next run.

Generate the fixture with `python tools/generate-memory-fixture.py` or use the existing owner fixture. Verify it with PowerShell.

```powershell
Get-FileHash .\sample-plain-5mb.txt -Algorithm SHA256
Get-Process mono-notepad,Notepad -ErrorAction SilentlyContinue | Select-Object Id, ProcessName
.\tools\Measure-NotepadMemory.ps1 -ProcessId 1234 -Label "Phase 03.1" -CsvPath phase-03.1.csv
```

The file is 5,242,880 bytes with 298,938 logical lines. Its SHA-256 is `daad58b316d89983074fda92caee805c95cb292f13036ca6688f0dac552aff4e`. Use the editor's own PID from Task Manager's **Details** tab if more than one Notepad process appears. Follow the prompts and switch to the editor for each sampling window. If a stage is unavailable in Windows Notepad, record it as unavailable when comparing runs.

For the recovery-on run, capture the wheel train, change a character, and allow the recovery write to finish before recording settled memory. Close the large tab while keeping a blank one, then measure startup with two clean files and an untitled draft restored. The owner measured 39.2 MB in Task Manager for Phase 03.1 and 40.2 MB for Phase 04 with the exact fixture. [Phase 04.1 scrolling investigation](SPEC.md#phase-041-scrolling-investigation)

The sampler uses Windows PowerShell and built-in process counters. Working set reports resident physical pages, including shared pages. Private working set reports resident private pages when the system exposes that counter. Private bytes report private committed memory, and the lifetime peak reports the highest working set since launch. The sampled peak covers one stage at 100 ms intervals. CPU values are process CPU time. Compare the same counter across builds and use one fresh process per run. [Sampler](tools/Measure-NotepadMemory.ps1)

## Profile scrolling on Windows

Use the [scrolling smoke procedure](tests/windows-smoke.md#phase-041-scrolling-performance) with the Windows x64 builds from Actions. Run immediate scrolling first and repeat with the same viewport, display scale and refresh rate, mouse, recovery setting, and fixture. Optional Windows Performance Recorder traces stay on the local machine. CI builds the executable and runs automated tests. Desktop acceptance is a separate pass.

## Develop

Use stable Rust and Cargo. On Windows, install the MSVC C++ build tools and Windows SDK.

```sh
cargo run --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Linux builds are suitable for development and require an X11 or Wayland session, system fonts, and either an XDG desktop portal or Zenity for file pickers.

See [SPEC.md](SPEC.md) for architecture and alpha limitations, [DESIGN.md](DESIGN.md) for the visual system, and [Windows smoke tests](tests/windows-smoke.md) for manual validation. The Windows artifact includes [third-party notices](THIRD_PARTY_NOTICES.txt).
