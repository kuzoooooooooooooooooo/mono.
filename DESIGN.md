# mono. design

mono.notepad opens at 1000 × 700 logical pixels. A single 36 px title bar holds the document icon and application menu, tabs, new tab button, drag space, and window controls. A 24 px status bar leaves the rest of the window to the editor.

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

Dark is the default. Both palettes use the same layout, marks, and controls. The modal scrim reaches 62% black in Dark and 30% in Light. The editor selection uses the active accent at 30% opacity.

Use locally embedded Figtree Regular at 12 logical px for general labels and tabs, and 11 logical px for menu labels and shortcuts. Iced uses system font fallback for Ukrainian and other Cyrillic text, symbols, and emoji. The editor uses Consolas on Windows. The editor defaults to 15 logical px and uses advanced shaping and system font fallback. Keep its padding at 12 px vertically and 16 px horizontally.

The local app mark is an outlined document with a lavender line. The executable and taskbar use a rasterized version of the same mark. Caption icons fit a 16 px box. Use flat surfaces, one-pixel borders, and 4–6 px corner radii.

- **Title bar.** The unused space between the plus and window controls is the drag region. Reserve frame edges and corners for native resize requests. Double-clicking the drag region toggles maximize and restore.
- **Tabs.** Tabs use a filename and close button, with a small accent dot on unsaved documents. A filled surface marks the active tab. A contextual outline identifies the clicked tab without selecting it. Ellipsized titles have tooltips. The tab strip scrolls while the plus and window controls stay visible.
- **Menus.** Use 22 px rows, 2 px row gaps, 3 px popup padding, and corner radii of 3 px for rows and 6 px for popups. Align shortcut labels to the right and keep disabled actions readable. Use flat hover and selection fills and reserve the lavender outline for keyboard focus. Hover or activate a category to show its commands. Escape and outside clicks dismiss menus.
- **Status.** Place the cursor location first, then logical line and character counts. Encoding and zoom align to the right.
- **Prompts.** Dim the editor while asking about unsaved changes. Show the affected tab and preserve drafts until every confirmation in the operation is resolved.

## Settings and motion

File → Settings contains Appearance and Editor. Appearance uses the theme dropdown and a single animation switch. Editor uses font family and base size dropdowns. Changes apply immediately and the version sits in the footer. Tab or Up and Down select controls. Left and Right change values. Escape closes the dialog.

Animate active tab fills and menu hover fills over 80 ms. The dialog surface and controls appear immediately, and its scrim fades in over 120 ms. Preserve the keyboard outline throughout a transition. The Animations switch cancels scheduled transitions when disabled. Menu opening and closing, whole-dialog fades, the toggle itself, and theme changes are instant. Editing and scrolling remain immediate.

## Visual reference and font license

Menu density, typography, and flat surfaces draw inspiration from [towavue at revision 03cd154](https://github.com/sheetau/towavue/tree/03cd15474508801f6c384d3c0a3d64113b15d25d/crates/towavue-app). The layout and styles are implemented in Iced with the existing mono.notepad icon.

The bundled [Figtree Regular](assets/fonts/Figtree-Regular.ttf) is the original static TTF from [Figtree v2.0.3](https://github.com/erikdkennedy/figtree/tree/be6cb018f2f93a9b1195f3dfd077123f718c65f8/fonts/ttf), copyright 2022 The Figtree Project Authors. It is distributed with the [SIL Open Font License 1.1 and copyright notice](assets/fonts/OFL-Figtree.txt).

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
