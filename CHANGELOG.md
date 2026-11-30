# Changelog

## 0.1.0-alpha.4.1

- Reduced immediate and animated scroll paint costs by filling fully covered opaque rectangles directly through the existing clip. Tiny Skia retains its antialiased path for rounded, translucent, or partially covered edges.
- Started animated scrolling on input and advanced the native viewport before scheduled redraws. Repeated steps preserve the frame clock and reversals take effect on input.
- Added a retained layout byte budget and eviction hysteresis. Resizing visits cached line layouts when updating the editor's font geometry.
- Documented comparable Linux desktop measurements and a local Windows profiling procedure.

## 0.1.0-alpha.4

- Removed Close all tabs from the tab context menu. Close tab, Close other tabs, directional closes, and their confirmations remain available.
- Smooth discrete wheel input and scrollbar track clicks over 120 ms when Animations is on. Continuous wheel input, thumb dragging, caret movement, search navigation, and selection remain immediate.
- Added an optional Restore previous session setting, off by default. It reopens tabs in order and restores unsaved drafts, editor views, wrap, and zoom from local storage.
- Added atomic recovery commits with a single storage owner, partial recovery for damaged sessions, and recovery conflict handling for changed or missing originals.

## 0.1.0-alpha.3.1

- Shared clean UTF-8 text between the saved version, document, and native editor. Compact line records allocate shaping only as needed.
- Replaced the per-line viewport tree with compact measurements and a block tree, and bounded offscreen shaping retention.
- Stored ordinary history as reversible text and line-ending changes. Kept shared snapshots for bulk edits and preserved one-step Replace All undo.
- Compacted search offsets, eliminated the folded document copy for short ASCII queries, and released broad result buffers when they were no longer needed.
- Added the exact benchmark fixture generator, Windows process memory sampler, and memory measurements.

## 0.1.0-alpha.3

- Enlarged compact Figtree interface text by one logical pixel and removed the product tagline from About.
- Added native-view vertical and horizontal scrollbars, caret-following navigation, and per-tab viewport restoration.
- Added inline Unicode-aware Find and Replace, visible match highlighting, reversible Replace all, and logical Go to Line.
- Bounded drag selection to visible layout and redraw damage and batched visible search backgrounds. Added pointer-edge autoscroll and cached column lookup for long lines.
- Kept Iced 0.14 and Tiny Skia. Applied targeted local editor and renderer patches and added full Unicode case folding.

## 0.1.0-alpha.2.3

- Added in-place fades for application, cascading, and tab-context menus, plus Settings dropdown and toggle feedback.
- Removed the Settings footer and refined small-label contrast and line height.
- Documented the Windows DPI investigation and the stable file-association roadmap.

## 0.1.0-alpha.2.2

- Simplified tabs to the title, dirty indicator, and close control.
- Added local settings for Dark, Light, and System appearance, optional motion, editor font, and editor base size.
- Added subtle tab, menu-hover, and dialog-scrim transitions.

## 0.1.0-alpha.2.1

- Embedded Figtree Regular for the UI and included its upstream license.
- Refined the near-black palette and tightened both menus with flat hover states and a distinct keyboard focus outline.
- Removed Minimize and Maximize from View. The title bar retains its window controls.

## 0.1.0-alpha.2

- Unified the application menu, tabs, and window controls in a 36 px near-black title bar.
- Added an original application icon, keyboard-navigable cascading menus, and an About dialog.
- Added tab context actions, middle-click close, overflow scrolling, and batch confirmation that preserves drafts on cancellation.
- Added cursor line and column to the compact status bar.

## 0.1.0-alpha.1

- Added the native dark editor with tabs, UTF-8 file operations, and unsaved-change prompts.
- Added multiline editing, clipboard commands, history, word wrapping, zoom, and document statistics.
- Added Windows x64 CI with a downloadable executable and third-party notices.
