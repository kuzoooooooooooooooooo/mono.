# mono.notepad

mono.notepad is a lightweight native text editor from mono. for 64-bit Windows 10 and Windows 11. Version **0.1.0-alpha.3.1** includes document tabs, multiline editing, UTF-8 file open and save, undo and redo, clipboard commands, word wrap, zoom, Find and Replace, Go to Line, and native-view scrollbars.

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

Open **File → Settings** to choose the theme, optional animations, editor font, and base font size. Preferences are applied immediately and stored locally.

Use **Ctrl+F** to find and **Ctrl+H** to expand Replace. F3 and Shift+F3 navigate matches. **Ctrl+G** jumps to a one-based logical line. Escape dismisses the active menu, dialog, or Find panel.

Use **View → Word wrap** to switch between wrapping and horizontal scrolling. Scroll by wheel, dragging a thumb, or clicking a scrollbar track. Use Shift+wheel to pan horizontally in unwrapped text. The dot on a tab marks unsaved changes. Closing a modified tab or the window prompts you to save, discard, or cancel.

Existing UTF-8 files keep their BOM and line endings. New files use UTF-8 without a BOM and CRLF line endings. Text that fails UTF-8 validation or contains NUL characters is rejected.

## Compare memory on Windows

Use the same Windows session, window size and scaling, editor font and zoom, wrap setting, focus state, and action timing for each run. Start a fresh Phase 03, Phase 03.1, or Windows Notepad process with one blank document. Keep a blank tab open after closing the test file if the editor would otherwise exit. Repeat each run three times when practical. Leave the fixture unchanged and close the other editors before starting the next run.

Generate the fixture with `python tools/generate-memory-fixture.py` or use the existing owner fixture. Verify it with PowerShell.

```powershell
Get-FileHash .\sample-plain-5mb.txt -Algorithm SHA256
Get-Process mono-notepad,Notepad -ErrorAction SilentlyContinue | Select-Object Id, ProcessName
.\tools\Measure-NotepadMemory.ps1 -ProcessId 1234 -Label "Phase 03.1" -CsvPath phase-03.1.csv
```

The file is 5,242,880 bytes with 298,938 logical lines. Its SHA-256 is `daad58b316d89983074fda92caee805c95cb292f13036ca6688f0dac552aff4e`. Use the editor's own PID from Task Manager's **Details** tab if more than one Notepad process appears. Follow the prompts and switch to the editor for each sampling window. If a stage is unavailable in Windows Notepad, record it as unavailable when comparing runs.

The sampler uses Windows PowerShell and built-in process counters. Working set reports resident physical pages, including shared pages. Private working set reports resident private pages when the system exposes that counter. Private bytes report private committed memory, and the lifetime peak reports the highest working set since launch. The sampled peak covers one stage at 100 ms intervals. CPU values are process CPU time. Compare the same counter across builds and use one fresh process per run. [Sampler](tools/Measure-NotepadMemory.ps1)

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
