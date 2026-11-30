# Iced editor integration

These directories contain the published Iced sources for iced_widget 0.14.2,
iced_graphics 0.14.0, and iced_tiny_skia 0.14.1 under the MIT license in
ICED-LICENSE. They also contain Cosmic Text 0.15.0 under its MIT and
Apache-2.0 licenses in cosmic-text. Cargo patches the same published package
versions. Fira Sans retains its license in iced_graphics/fonts.

The local Iced changes expose the native editor viewport, support selection
edge scrolling, batch visible find highlights, and reduce redundant glyph
drawing. The viewport index stores compact line measurements and summaries
for 64-line blocks. It retains measurements when the editor drops glyphs.
The editor exposes the native first visible line and its pixel offsets.
Recovery defers applying those offsets until font metrics and viewport
dimensions are known, then clamps them and preserves the independent caret.
Smooth scrolling feeds the ordinary viewport setter from Iced frame events
in the app. The vendored frame and glyph cache policies remain in use.

The Cosmic Text patch shares immutable text slices and default attributes,
allocates line caches on demand, and tracks cached line slots in interactive
editors. Before a multi-line edit shifts line slots it releases affected
tracked layouts. Layouts outside the viewport's nearby margin are released
after shaping and measurement. The plain editor applies local history edits
through Cosmic Text and keeps its UTF-8, shaping, and wrapping semantics.
Review these changes when updating either upstream component.
