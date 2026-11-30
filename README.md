# mono.notepad

mono.notepad is a lightweight native text editor from mono. for 64-bit Windows 10 and Windows 11. Version **0.1.0-alpha.3** includes document tabs, multiline editing, UTF-8 file open and save, undo and redo, clipboard commands, word wrap, zoom, Find and Replace, Go to Line, and native-view scrollbars.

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
