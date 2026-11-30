# mono. design

mono.notepad opens at 1000 × 700 logical pixels. A single 36 px title bar holds the document icon and application menu, tabs, new tab button, drag space, and window controls. A 25 px status bar leaves the rest of the window to the editor.

| Role | Dark | Light |
| --- | --- | --- |
| Window chrome | `#080808` | `#EEEEEF` |
| Editor | `#0C0C0D` | `#FAFAFA` |
| Menu and dialog surface | `#090909` | `#FFFFFF` |
| Active tab | `#161616` | `#FFFFFF` |
| Inactive tab | `#090909` | `#EEEEEF` |
| Hover | `#181818` | `#E5E5E8` |
| Borders | `#222222` | `#DEDEE2` |
| Primary text | `#E0E0E0` | `#242428` |
| Secondary text | `#858585` | `#68686E` |
| Muted text | `#797979` | `#73737B` |
| Product accent | `#B5BDED` | `#62699D` |
| Text on accent | `#080808` | `#FFFFFF` |

Dark is the default. Both palettes use the same layout, marks, and controls. The modal scrim reaches 62% black in Dark and 30% in Light. The editor selection uses the active accent at 30% opacity. Search matches use a muted fill with a stronger lavender fill for the active result.

Use locally embedded Figtree Regular at 13 logical px for general labels, status text, and tabs, and 12 logical px for descriptions, menu labels, and shortcuts. Dialog headings are 19 px. Iced uses system font fallback for Ukrainian and other Cyrillic text, symbols, and emoji. The editor uses Consolas on Windows. The editor defaults to 15 logical px and uses advanced shaping and system font fallback. Keep its padding at 12 px vertically and 16 px horizontally.

The local app mark is an outlined document with a lavender line. The executable and taskbar use a rasterized version of the same mark. Caption icons fit a 16 px box. Use flat surfaces, one-pixel borders, and 4–6 px corner radii.

- **Title bar.** The unused space between the plus and window controls is the drag region. Reserve frame edges and corners for native resize requests. Double-clicking the drag region toggles maximize and restore.
- **Tabs.** Tabs use a filename and close button, with a small accent dot on unsaved documents. A filled surface marks the active tab. A contextual outline identifies the clicked tab without selecting it. Ellipsized titles have tooltips. The tab strip scrolls while the plus and window controls stay visible.
- **Menus.** Use 22 px rows, 2 px row gaps, 3 px popup padding, and corner radii of 3 px for rows and 6 px for popups. Align shortcut labels to the right and keep disabled actions readable. Use flat hover and selection fills and reserve the lavender outline for keyboard focus. Hover or activate a category to show its commands. Escape and outside clicks dismiss menus. The tab context menu groups Close tab, Close other tabs, Close tabs to the left, and Close tabs to the right above the separator, followed by Copy file path and Reveal in File Explorer.
- **Status.** Place the cursor location first, then logical line and character counts. Encoding and zoom align to the right.
- **Prompts.** Dim the editor while asking about unsaved changes. Show the affected tab and preserve drafts until every confirmation in the operation is resolved.

## Settings and motion

File → Settings contains Appearance, Editor, and Session. Appearance uses the theme dropdown and an Animations switch. Editor uses font family and base size dropdowns. Session uses an identical On/Off switch for Restore previous session with the description “Reopen tabs and unsaved drafts.” Changes apply immediately. Tab or Up and Down select controls. Left and Right change values. Escape closes the dialog. Settings ends after the session switch, with an inline error if saving fails. Keep the footer absent unless the owner requests it. Help → About mono.notepad shows the version and primary brand slogan. The former product tagline was removed and should stay absent.

| Transition | Duration |
| --- | --- |
| Application and tab-context menu opening | 100 ms |
| Cascading submenu and Settings dropdown opening | 80 ms |
| Application, cascading, and tab-context menu closing | 60 ms |
| Settings dropdown control settling after dismissal | 60 ms |
| Active tab and menu hover fills | 80 ms |
| Dialog scrim opening | 120 ms |
| Animations switch color when enabled | 100 ms |
| Discrete wheel and scrollbar track paging | Up to 100 ms after the last input |

Menu transitions fade the surface, borders, rows, and glyph alpha in place. They retain the existing layout and rasterization. The active menu accepts input immediately. A disappearing menu is draw-only. Reopening the same surface can resume from the current opacity. The Settings option list closes immediately because Iced removes its overlay on dismissal. The control settles separately. The toggle thumb changes position immediately, and switching animations off cancels all motion immediately. There is no offscreen text scaling or animation timer.

Recovery uses the existing prompt surface for startup warnings or a failed final commit. The app shows a short progress message while restoring tabs or finishing a close transaction. A status tooltip exposes background persistence warnings.

## Editor scrollbars and navigation

Use a 7 px rounded gray thumb in a 14 px interaction gutter. Leave the track transparent and vary thumb contrast on hover and while dragging. Keep the right gutter stable, and reserve the bottom gutter in unwrapped mode. The scrollbars appear on overflow and follow the editor's native offsets. Thumb feedback and dragging are immediate. With Animations on, discrete wheel input and track pages start moving on input and ease toward the current target while the thumb follows the displayed text. Caret, search, and selection navigation remain immediate.

Find sits below the title bar. It uses a query field, Aa and Ab toggles, a match counter, and previous, next, and close controls. Replace expands into a second compact row. Keep focus in the query or replacement field while updating matches. Go to Line uses a small modal with a positive logical line number and the current line count.

## Small UI text

Settings labels and descriptions, collapsed choices, and menu rows use an 18 logical px line height. Small secondary text in Dark uses `#949494` for contrast. Figtree Regular and its existing weight remain the interface font. Verify the larger labels at native capture resolution on Windows at 100%, 125%, 150%, and 200%. Keep the configurable editor size at 15 logical px by default.

## Visual reference and font license

Menu density, typography, and flat surfaces draw inspiration from [towavue at revision 03cd154](https://github.com/sheetau/towavue/tree/03cd15474508801f6c384d3c0a3d64113b15d25d/crates/towavue-app). The layout and styles are implemented in Iced with the existing mono.notepad icon.

The bundled [Figtree Regular](assets/fonts/Figtree-Regular.ttf) is the original static TTF from [Figtree v2.0.3](https://github.com/erikdkennedy/figtree/tree/be6cb018f2f93a9b1195f3dfd077123f718c65f8/fonts/ttf), copyright 2022 The Figtree Project Authors. It is distributed with the [SIL Open Font License 1.1 and copyright notice](assets/fonts/OFL-Figtree.txt).

## mono. identity

| Role | Text |
| --- | --- |
| Brand | mono. |
| Primary slogan | Small apps. No bloat. |
| Secondary slogan | Designed to be different. |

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
