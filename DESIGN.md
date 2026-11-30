# mono. design

**mono.notepad** · Just you and your words.

The window uses native decorations and opens at 1000 × 700 logical pixels. A full-width editor sits between two compact navigation rows and a status strip. Surfaces are flat, with fine borders and a single accent color for emphasis.

| Role | Color |
| --- | --- |
| Window background | `#101012` |
| Editor background | `#111113` |
| Secondary surface | `#19191C` |
| Elevated surface | `#252529` |
| Border | `#303034` |
| Primary text | `#F1F1F3` |
| Secondary text | `#929297` |
| Accent | `#B5BDED` |

## Typography and spacing

Use the Iced system sans-serif font for chrome at 13 px, 12 px for statistics and shortcut hints, and 18 px for dialog titles. Use Consolas on Windows and the system monospace on Linux for the editor. The editor defaults to 15 px at 100% zoom and uses font fallback and advanced shaping for Unicode text.

Use a 4 px and 8 px spacing grid. The navigation rows use compact controls with 4 px corner radii. Menus and confirmation panels use 8 px radii. The editor has 12 px vertical padding and 16 px horizontal padding.

## Components

- **Menu bar.** File, Edit, and View organize the editor commands. Menus show shortcut hints and disable unavailable actions.
- **Tabs.** The active tab uses a bordered secondary surface and accent label. A dot marks a modified document. Each tab has a close control and the row scrolls when it overflows. The plus button remains visible.
- **Editor.** Keep the view aligned with the text. Style the selection with the accent color at reduced opacity. Word wrap starts enabled. Zoom changes the editor font without resizing the surrounding controls.
- **Status bar.** Show logical lines, Unicode character count, encoding, and zoom. Keep encoding and zoom on the right.
- **Dialogs.** Opening and saving use native file pickers. Prompts dim the window and keep the active document visible. The accent marks the Save action, and Cancel preserves the current editing state.
