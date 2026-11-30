# mono. design

mono.notepad opens at 1000 × 700 logical pixels. A single 36 px title bar holds the document icon and application menu, tabs, new tab button, drag space, and window controls. A 24 px status bar leaves the rest of the window to the editor.

| Role | Color |
| --- | --- |
| Window chrome | `#050506` |
| Editor | `#0C0C0D` |
| Menu surface | `#111113` |
| Active tab | `#202023` |
| Hover | `#252529` |
| Borders | `#242426` |
| Primary text | `#E8E8EB` |
| Secondary text | `#929297` |
| Muted text | `#777780` |
| Product accent | `#B5BDED` |

Use a system sans-serif for controls and Consolas on Windows for the editor. The editor defaults to 15 logical px and uses advanced shaping and system font fallback. Keep its padding at 12 px vertically and 16 px horizontally.

The local app mark is an outlined document with a lavender line. The executable and taskbar use a rasterized version of the same mark. Caption icons fit a 16 px box. Use flat surfaces, one-pixel borders, and 4–6 px corner radii.

- **Title bar.** The unused space between the plus and window controls is the drag region. Reserve frame edges and corners for native resize requests. Double-clicking the drag region toggles maximize and restore.
- **Tabs.** A filled surface marks the active tab, and lavender marks unsaved changes. A contextual outline identifies the clicked tab without selecting it. Ellipsized titles have tooltips. The tab strip scrolls while the plus and window controls stay visible.
- **Menus.** Use 26 px rows, trailing shortcut labels, muted disabled actions, and a lavender outline on the selected row. Hover or activate a category to show its commands. Escape and outside clicks dismiss menus.
- **Status.** Place the cursor location first, then logical line and character counts. Encoding and zoom align to the right.
- **Prompts.** Dim the editor while asking about unsaved changes. Show the affected tab and preserve drafts until every confirmation in the operation is resolved.

## mono. identity

| Role | Text |
| --- | --- |
| Brand | mono. |
| Primary slogan | Small apps. No bloat. |
| Secondary slogan | Designed to be different. |
| mono.notepad tagline | Just you and your words. |

### Official manifesto

Software should feel invisible.

Fast to open. Easy to use. Hard to replace.

- No unnecessary features.
- No forced accounts.
- No ads. No tracking.
- No telemetry.
- Your data stays yours.
- Your computer. Your control.

### Privacy

Operate locally. Do not add telemetry, automatic crash reporting, analytics, tracking, unnecessary network requests, or remote assets.
