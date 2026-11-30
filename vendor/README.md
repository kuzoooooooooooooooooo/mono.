# Iced editor integration

These directories contain the published sources of iced_widget 0.14.2,
iced_graphics 0.14.0, and iced_tiny_skia 0.14.1 under the MIT license in
ICED-LICENSE. The Iced 0.14 TextEditor, Cosmic Text, and Tiny Skia remain
the editor and renderer. Cargo applies local changes to the same package
versions. The application-specific changes are limited to the editor's
content and widget, plus Tiny Skia's editor glyph drawing and batched match backgrounds.

The local changes expose the existing viewport, allow background decorations
and selection edge scrolling, and reduce redundant text drawing during
selection. Review these changes when updating Iced. Fira Sans is included with
the original iced_graphics source and retains its license in the fonts folder.
