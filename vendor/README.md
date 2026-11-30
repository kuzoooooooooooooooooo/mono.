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
Smooth scrolling feeds the ordinary viewport setter from Iced redraw
events before paint. The Tiny Skia engine fills opaque, borderless square
quads by writing fully covered pixel spans through the existing rectangular
clip. Fractional quad edges that intersect a repaint, transparency, shadows,
and borders use the antialiased path. Glyph rasterization, layout, and
Softbuffer presentation retain their normal paths.

The Cosmic Text patch shares immutable text slices and default attributes,
allocates line caches on demand, and tracks cached line slots in interactive
editors. Before a multi-line edit shifts line slots it releases affected
tracked layouts. Layout capacity estimates include shaped spans, words,
glyph vectors, and visual rows. At a 360-line or 4 MiB high-water mark the
cache evicts the farthest offscreen lines, targeting a 144-line margin
and at most 3 MiB, while holding the currently visible layout. Relayout
walks the tracked entries. No speculative layout is scheduled. The plain editor applies local history edits
through Cosmic Text and keeps its UTF-8, shaping, and wrapping semantics.
Review these changes when updating either upstream component.
