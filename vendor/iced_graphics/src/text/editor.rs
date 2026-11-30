//! Draw and edit text.
use crate::core::text::editor::{
    self, Action, Cursor, Direction, Edit, Motion, Position, Selection,
};
use crate::core::text::highlighter::{self, Highlighter};
use crate::core::text::{LineHeight, Wrapping};
use crate::core::{Font, Pixels, Point, Rectangle, Size, Vector};
use crate::text;

use cosmic_text::Edit as _;

use std::borrow::Cow;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

mod viewport;
use std::fmt;
use std::sync::{self, Arc, RwLock};
use viewport::Extents;

/// A multi-line text editor.
#[derive(Debug, PartialEq)]
pub struct Editor(Option<Arc<Internal>>);

struct Internal {
    editor: cosmic_text::Editor<'static>,
    selection: RwLock<Option<Selection>>,
    font: Font,
    bounds: Size,
    topmost_line_changed: Option<usize>,
    version: text::Version,
    needs_shape: bool,
    pending_reveal: Option<(Position, Position)>,
    pending_scroll: Option<cosmic_text::Scroll>,
    extents: Extents,
    render_id: Arc<()>,
    render_revision: u64,
}

impl Editor {
    /// Creates a new empty [`Editor`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Build editor lines as slices of the shared, immutable document.
    pub fn with_shared_text(source: Arc<String>, line_count: usize) -> Self {
        let mut buffer = cosmic_text::Buffer::new_empty(cosmic_text::Metrics {
            font_size: 1.0,
            line_height: 1.0,
        });

        buffer.track_editor_layouts();
        buffer.lines.reserve_exact(line_count);
        let attrs =
            Arc::new(cosmic_text::AttrsList::new(&cosmic_text::Attrs::new()));
        let make_line = |range, ending| {
            cosmic_text::BufferLine::from_shared(
                source.clone(),
                range,
                ending,
                attrs.clone(),
                cosmic_text::Shaping::Advanced,
            )
        };
        buffer.lines.extend(
            cosmic_text::LineIter::new(source.as_str())
                .map(|(range, ending)| make_line(range, ending)),
        );
        if buffer
            .lines
            .last()
            .is_none_or(|line| line.ending() != cosmic_text::LineEnding::None)
        {
            buffer.lines.push(make_line(
                source.len()..source.len(),
                cosmic_text::LineEnding::None,
            ));
        }
        let version = text::font_system()
            .read()
            .expect("Read font system")
            .version();
        Editor(Some(Arc::new(Internal {
            editor: cosmic_text::Editor::new(buffer),
            version,
            ..Default::default()
        })))
    }

    /// Serialize the normalized text in one pass without copying individual lines.
    pub fn plain_text(&self, capacity: usize) -> String {
        let mut text = String::with_capacity(capacity);
        for (index, line) in self.buffer().lines.iter().enumerate() {
            if index != 0 {
                text.push('\n');
            }
            text.push_str(line.text());
        }
        text
    }

    /// Replace a normalized range without rebuilding unrelated editor lines.
    pub fn replace_plain_range(
        &mut self,
        start: Position,
        end: Position,
        replacement: &str,
    ) {
        let cursor = |position: Position| {
            cosmic_text::Cursor::new(position.line, position.column)
        };
        self.with_internal_mut(|internal| {
            if start != end {
                internal.editor.delete_range(cursor(start), cursor(end));
            }
            if !replacement.is_empty() {
                let _ =
                    internal.editor.insert_at(cursor(start), replacement, None);
            }
            internal.topmost_line_changed = Some(start.line);
            internal.render_revision = internal.render_revision.wrapping_add(1);
            internal.needs_shape = true;
        });
    }

    /// Returns the buffer of the [`Editor`].
    pub fn buffer(&self) -> &cosmic_text::Buffer {
        buffer_from_editor(&self.internal().editor)
    }

    /// Creates a [`Weak`] reference to the [`Editor`].
    ///
    /// This is useful to avoid cloning the [`Editor`] when
    /// referential guarantees are unnecessary. For instance,
    /// when creating a rendering tree.
    pub fn downgrade(&self) -> Weak {
        let editor = self.internal();

        Weak {
            raw: Arc::downgrade(editor),
            bounds: editor.bounds,
            render_id: Arc::downgrade(&editor.render_id),
            render_revision: editor.render_revision,
        }
    }

    /// Current geometry in logical pixels, including provisionally measured content.
    pub fn viewport(&self) -> Viewport {
        let internal = self.internal();
        let buffer = self.buffer();
        let line_height = buffer.metrics().line_height;
        let (width, height) = internal.extents.size(line_height);
        Viewport {
            size: internal.bounds,
            content: Size::new(width, height),
            offset: Point::new(
                buffer.scroll().horizontal,
                internal.extents.offset(buffer.scroll(), line_height),
            ),
            line_height,
        }
    }

    /// The native logical top line and pixel offsets, including an unmounted tab.
    pub fn scroll_bookmark(&self) -> cosmic_text::Scroll {
        self.internal()
            .pending_scroll
            .unwrap_or_else(|| self.buffer().scroll())
    }

    /// Apply a saved native bookmark after the first layout supplies real bounds.
    pub fn request_scroll_bookmark(&mut self, scroll: cosmic_text::Scroll) {
        self.with_internal_mut(|internal| {
            internal.pending_scroll = Some(scroll)
        });
    }

    /// Scroll without moving the caret or changing the selection.
    pub fn scroll_to(&mut self, horizontal: f32, vertical: f32) {
        let view = self.viewport();
        let horizontal = horizontal
            .clamp(0.0, (view.content.width - view.size.width).max(0.0));
        let vertical = vertical
            .clamp(0.0, (view.content.height - view.size.height).max(0.0));
        if view.offset == Point::new(horizontal, vertical)
            || view.size.height <= 0.0
        {
            return;
        }
        let mut fonts = text::font_system().write().expect("Write font system");
        self.with_internal_mut(|internal| {
            let buffer = buffer_mut_from_editor(&mut internal.editor);
            let mut scroll = buffer.scroll();
            if view.offset.y != vertical {
                let (line, offset) =
                    internal.extents.locate(vertical, view.line_height);
                (scroll.line, scroll.vertical) = (line, offset);
            }
            scroll.horizontal = horizontal;
            buffer.set_scroll(scroll);
            if view.offset.y != vertical {
                buffer.shape_until_scroll(fonts.raw(), false);
                internal.extents.observe_visible(buffer);
                buffer.trim_editor_layouts();
                let (width, _) = internal.extents.size(view.line_height);
                let mut scroll = buffer.scroll();
                scroll.horizontal =
                    scroll.horizontal.min((width - view.size.width).max(0.0));
                buffer.set_scroll(scroll);
            }
        });
    }

    /// Return the real bounds of normal, word, or line selection.
    pub fn selection_bounds(&self) -> Option<(Position, Position)> {
        let position = |cursor: cosmic_text::Cursor| Position {
            line: cursor.line,
            column: cursor.index,
        };
        self.internal()
            .editor
            .selection_bounds()
            .map(|(start, end)| (position(start), position(end)))
    }

    /// Reveal the range on the next layout without moving the editing cursor.
    pub fn request_reveal(&mut self, start: Position, end: Position) {
        self.with_internal_mut(|internal| {
            internal.pending_reveal = Some((start, end));
        });
    }

    fn reveal(&mut self, start: Position, end: Position) {
        let view = self.viewport();
        let mut fonts = text::font_system().write().expect("Write font system");
        self.with_internal_mut(|internal| {
            internal.pending_reveal = None;
            let buffer = buffer_mut_from_editor(&mut internal.editor);
            let mut scroll = buffer.scroll();
            if start.line.abs_diff(scroll.line)
                > (view.size.height / view.line_height) as usize + 1
            {
                scroll.line = start.line;
                scroll.vertical = 0.0;
                buffer.set_scroll(scroll);
            }
            let first = cosmic_text::Cursor::new_with_affinity(
                start.line,
                start.column,
                cosmic_text::Affinity::After,
            );
            buffer.shape_until_cursor(fonts.raw(), first, false);
            if start != end && start.line == end.line {
                let first_scroll = buffer.scroll();
                let last = cosmic_text::Cursor::new_with_affinity(
                    end.line,
                    end.column,
                    cosmic_text::Affinity::Before,
                );
                buffer.shape_until_cursor(fonts.raw(), last, false);
                let horizontal = buffer.scroll().horizontal;
                let first_is_visible = buffer.layout_runs().any(|run| {
                    run.line_i == start.line
                        && run.line_top + run.line_height > 0.0
                        && run.line_top < view.size.height
                        && caret_x(&run, first, horizontal, view.size.width)
                            .is_some_and(|x| {
                                (horizontal..=horizontal + view.size.width)
                                    .contains(&x)
                            })
                });
                if !first_is_visible {
                    // When the full match exceeds the viewport, show its start.
                    buffer.set_scroll(first_scroll);
                    buffer.shape_until_scroll(fonts.raw(), false);
                }
            }
            internal.extents.observe_visible(buffer);
            buffer.trim_editor_layouts();
            let (width, _) = internal.extents.size(view.line_height);
            let mut scroll = buffer.scroll();
            scroll.horizontal = scroll
                .horizontal
                .clamp(0.0, (width - view.size.width).max(0.0));
            buffer.set_scroll(scroll);
        });
    }

    /// Extend a pointer selection. Returns whether the caret, range or viewport changed.
    pub fn drag(&mut self, position: Point, scroll_by: Vector) -> bool {
        let before = self.buffer().scroll();
        if scroll_by != Vector::ZERO {
            let view = self.viewport();
            self.scroll_to(
                view.offset.x + scroll_by.x,
                view.offset.y + scroll_by.y,
            );
        }
        let changed_scroll = before != self.buffer().scroll();
        let Some(cursor) = self.hit(position) else {
            return changed_scroll;
        };
        let editor = &self.internal().editor;
        if cursor == editor.cursor() {
            return changed_scroll;
        }
        let anchor = match editor.selection() {
            cosmic_text::Selection::None => editor.cursor(),
            cosmic_text::Selection::Normal(cursor)
            | cosmic_text::Selection::Line(cursor)
            | cosmic_text::Selection::Word(cursor) => cursor,
        };
        self.with_internal_mut(|internal| {
            let editor = &mut internal.editor;
            editor.set_cursor(cursor);
            editor.set_selection(
                if (anchor.line, anchor.index) == (cursor.line, cursor.index) {
                    cosmic_text::Selection::None
                } else {
                    cosmic_text::Selection::Normal(anchor)
                },
            );
        });
        true
    }

    fn hit(&self, position: Point) -> Option<cosmic_text::Cursor> {
        let buffer = self.buffer();
        let bounds = self.internal().bounds;
        let y = position.y.clamp(0.0, (bounds.height - 0.1).max(0.0));
        let x =
            position.x.clamp(0.0, bounds.width) + buffer.scroll().horizontal;
        let mut last = None;
        for run in buffer.layout_runs() {
            if y < run.line_top + run.line_height {
                return Some(hit_run(&run, x));
            }
            last = Some(run);
        }
        last.map(|run| hit_run(&run, x))
    }

    fn internal(&self) -> &Arc<Internal> {
        self.0
            .as_ref()
            .expect("Editor should always be initialized")
    }

    fn with_internal_mut<T>(
        &mut self,
        f: impl FnOnce(&mut Internal) -> T,
    ) -> T {
        let editor =
            self.0.take().expect("Editor should always be initialized");

        // TODO: Handle multiple strong references somehow
        let mut internal = Arc::try_unwrap(editor)
            .expect("Editor cannot have multiple strong references");

        let old_cursor = internal.editor.cursor();
        let old_selection = internal.editor.selection();
        let old_scroll = buffer_from_editor(&internal.editor).scroll();
        let old_revision = internal.render_revision;
        let result = f(&mut internal);
        if old_scroll != buffer_from_editor(&internal.editor).scroll() {
            internal.render_revision = internal.render_revision.wrapping_add(1);
        }
        if old_cursor != internal.editor.cursor()
            || old_selection != internal.editor.selection()
            || old_revision != internal.render_revision
        {
            let _ = internal
                .selection
                .get_mut()
                .expect("Write to cursor cache")
                .take();
        }

        self.0 = Some(Arc::new(internal));

        result
    }
}

impl editor::Editor for Editor {
    type Font = Font;

    fn with_text(text: &str) -> Self {
        Self::with_shared_text(
            Arc::new(text.to_owned()),
            text.matches(['\r', '\n']).count() + 1,
        )
    }

    fn is_empty(&self) -> bool {
        let buffer = self.buffer();

        buffer.lines.is_empty()
            || (buffer.lines.len() == 1 && buffer.lines[0].text().is_empty())
    }

    fn line(&self, index: usize) -> Option<editor::Line<'_>> {
        self.buffer().lines.get(index).map(|line| editor::Line {
            text: Cow::Borrowed(line.text()),
            ending: match line.ending() {
                cosmic_text::LineEnding::Lf => editor::LineEnding::Lf,
                cosmic_text::LineEnding::CrLf => editor::LineEnding::CrLf,
                cosmic_text::LineEnding::Cr => editor::LineEnding::Cr,
                cosmic_text::LineEnding::LfCr => editor::LineEnding::LfCr,
                cosmic_text::LineEnding::None => editor::LineEnding::None,
            },
        })
    }

    fn line_count(&self) -> usize {
        self.buffer().lines.len()
    }

    fn copy(&self) -> Option<String> {
        self.internal().editor.copy_selection()
    }

    fn selection(&self) -> editor::Selection {
        let internal = self.internal();

        if let Ok(Some(cursor)) = internal.selection.read().as_deref() {
            return cursor.clone();
        }

        let caret = internal.editor.cursor();
        let buffer = buffer_from_editor(&internal.editor);
        let horizontal = buffer.scroll().horizontal;

        let cursor =
            if let Some((start, end)) = internal.editor.selection_bounds() {
                let mut regions = Vec::new();
                for run in buffer.layout_runs() {
                    if !(start.line..=end.line).contains(&run.line_i) {
                        continue;
                    }
                    let from = if run.line_i == start.line {
                        start.index
                    } else {
                        0
                    };
                    let to = if run.line_i == end.line {
                        end.index
                    } else {
                        run.text.len()
                    };
                    visit_range(
                        &run,
                        horizontal,
                        internal.bounds.width,
                        from..to,
                        |region| {
                            regions.push(region);
                        },
                    );
                }
                Selection::Range(regions)
            } else {
                let position = buffer
                    .layout_runs()
                    .filter(|run| run.line_i == caret.line)
                    .find_map(|run| {
                        caret_x(&run, caret, horizontal, internal.bounds.width)
                            .map(|x| Point::new(x - horizontal, run.line_top))
                    })
                    .unwrap_or(Point::new(-1.0, -buffer.metrics().line_height));
                Selection::Caret(position)
            };

        *internal.selection.write().expect("Write to cursor cache") =
            Some(cursor.clone());

        cursor
    }

    fn cursor(&self) -> Cursor {
        let editor = &self.internal().editor;

        let position = {
            let cursor = editor.cursor();

            Position {
                line: cursor.line,
                column: cursor.index,
            }
        };

        let selection = match editor.selection() {
            cosmic_text::Selection::None => None,
            cosmic_text::Selection::Normal(cursor)
            | cosmic_text::Selection::Line(cursor)
            | cosmic_text::Selection::Word(cursor) => Some(Position {
                line: cursor.line,
                column: cursor.index,
            }),
        };

        Cursor {
            position,
            selection,
        }
    }

    fn perform(&mut self, action: Action) {
        match action {
            Action::Click(position) => {
                if let Some(cursor) = self.hit(position) {
                    self.with_internal_mut(|internal| {
                        internal
                            .editor
                            .set_selection(cosmic_text::Selection::None);
                        internal.editor.set_cursor(cursor);
                    });
                }
                return;
            }
            Action::Drag(position) => {
                let _ = self.drag(position, Vector::ZERO);
                return;
            }
            Action::Scroll { lines } if self.internal().bounds.height > 0.0 => {
                let view = self.viewport();
                self.scroll_to(
                    view.offset.x,
                    view.offset.y + lines as f32 * view.line_height,
                );
                return;
            }
            _ => {}
        }
        let mut font_system =
            text::font_system().write().expect("Write font system");

        self.with_internal_mut(|internal| {
            let editor = &mut internal.editor;
            // Before the first layout, keyboard-only callers can still move within the current line.
            if internal.bounds.height <= 0.0
                && matches!(action, Action::Move(_) | Action::Select(_))
            {
                let line = editor.cursor().line;
                let _ = buffer_mut_from_editor(editor)
                    .line_layout(font_system.raw(), line);
            }

            match action {
                // Motion events
                Action::Move(motion) => {
                    if let Some((start, end)) = editor.selection_bounds() {
                        editor.set_selection(cosmic_text::Selection::None);

                        match motion {
                            // These motions are performed as-is even when a selection
                            // is present
                            Motion::Home
                            | Motion::End
                            | Motion::DocumentStart
                            | Motion::DocumentEnd => {
                                editor.action(
                                    font_system.raw(),
                                    cosmic_text::Action::Motion(to_motion(
                                        motion,
                                    )),
                                );
                            }
                            // Other motions simply move the cursor to one end of the selection
                            _ => editor.set_cursor(match motion.direction() {
                                Direction::Left => start,
                                Direction::Right => end,
                            }),
                        }
                    } else {
                        editor.action(
                            font_system.raw(),
                            cosmic_text::Action::Motion(to_motion(motion)),
                        );
                    }
                }

                // Selection events
                Action::Select(motion) => {
                    let cursor = editor.cursor();

                    if editor.selection_bounds().is_none() {
                        editor.set_selection(cosmic_text::Selection::Normal(
                            cursor,
                        ));
                    }

                    editor.action(
                        font_system.raw(),
                        cosmic_text::Action::Motion(to_motion(motion)),
                    );

                    // Deselect if selection matches cursor position
                    if let Some((start, end)) = editor.selection_bounds()
                        && start.line == end.line
                        && start.index == end.index
                    {
                        editor.set_selection(cosmic_text::Selection::None);
                    }
                }
                Action::SelectWord => {
                    let cursor = editor.cursor();

                    editor.set_selection(cosmic_text::Selection::Word(cursor));
                }
                Action::SelectLine => {
                    let cursor = editor.cursor();

                    editor.set_selection(cosmic_text::Selection::Line(cursor));
                }
                Action::SelectAll => {
                    let buffer = buffer_from_editor(editor);

                    if buffer.lines.len() > 1
                        || buffer
                            .lines
                            .first()
                            .is_some_and(|line| !line.text().is_empty())
                    {
                        let cursor = editor.cursor();

                        editor.set_selection(cosmic_text::Selection::Normal(
                            cosmic_text::Cursor {
                                line: 0,
                                index: 0,
                                ..cursor
                            },
                        ));

                        editor.action(
                            font_system.raw(),
                            cosmic_text::Action::Motion(
                                cosmic_text::Motion::BufferEnd,
                            ),
                        );
                    }
                }

                // Editing events
                Action::Edit(edit) => {
                    internal.render_revision =
                        internal.render_revision.wrapping_add(1);
                    let topmost_line_before_edit = editor
                        .selection_bounds()
                        .map(|(start, _)| start)
                        .unwrap_or_else(|| editor.cursor())
                        .line;

                    match edit {
                        Edit::Insert(c) => {
                            editor.action(
                                font_system.raw(),
                                cosmic_text::Action::Insert(c),
                            );
                        }
                        Edit::Paste(text) => {
                            editor.insert_string(&text, None);
                        }
                        Edit::Indent => {
                            editor.action(
                                font_system.raw(),
                                cosmic_text::Action::Indent,
                            );
                        }
                        Edit::Unindent => {
                            editor.action(
                                font_system.raw(),
                                cosmic_text::Action::Unindent,
                            );
                        }
                        Edit::Enter => {
                            editor.action(
                                font_system.raw(),
                                cosmic_text::Action::Enter,
                            );
                        }
                        Edit::Backspace => {
                            editor.action(
                                font_system.raw(),
                                cosmic_text::Action::Backspace,
                            );
                        }
                        Edit::Delete => {
                            editor.action(
                                font_system.raw(),
                                cosmic_text::Action::Delete,
                            );
                        }
                    }

                    let cursor = editor.cursor();
                    let selection_start = editor
                        .selection_bounds()
                        .map(|(start, _)| start)
                        .unwrap_or(cursor);

                    internal.topmost_line_changed = Some(
                        selection_start.line.min(topmost_line_before_edit),
                    );
                }

                Action::Click(_) | Action::Drag(_) | Action::Scroll { .. } => {}
            }
            internal.needs_shape = true;
        });
    }

    fn move_to(&mut self, cursor: Cursor) {
        self.with_internal_mut(|internal| {
            internal.needs_shape = true;
            internal.editor.set_selection(cosmic_text::Selection::None);
            // TODO: Expose `Affinity`
            internal.editor.set_cursor(cosmic_text::Cursor {
                line: cursor.position.line,
                index: cursor.position.column,
                affinity: cosmic_text::Affinity::Before,
            });

            if let Some(selection) = cursor.selection {
                internal
                    .editor
                    .set_selection(cosmic_text::Selection::Normal(
                        cosmic_text::Cursor {
                            line: selection.line,
                            index: selection.column,
                            affinity: cosmic_text::Affinity::Before,
                        },
                    ));
            }
        });
    }

    fn bounds(&self) -> Size {
        self.internal().bounds
    }

    fn min_bounds(&self) -> Size {
        let internal = self.internal();

        let (bounds, _has_rtl) =
            text::measure(buffer_from_editor(&internal.editor));

        bounds
    }

    fn update(
        &mut self,
        new_bounds: Size,
        new_font: Font,
        new_size: Pixels,
        new_line_height: LineHeight,
        new_wrapping: Wrapping,
        new_highlighter: &mut impl Highlighter,
    ) {
        let known = self.internal();
        let metrics = self.buffer().metrics();
        let new_line_height = new_line_height.to_absolute(new_size);
        let new_wrap = text::to_wrap(new_wrapping);
        let font_version = text::font_system()
            .read()
            .expect("Read font system")
            .version();
        let font_changed =
            known.font != new_font || known.version != font_version;
        let size_changed = new_size.0 != metrics.font_size
            || new_line_height.0 != metrics.line_height;
        let wrap_changed = new_wrap != self.buffer().wrap();
        let bounds_changed = new_bounds != known.bounds;
        let extents_changed = known.extents.is_empty()
            || known.topmost_line_changed.is_some()
            || font_changed
            || size_changed
            || wrap_changed
            || (new_wrap != cosmic_text::Wrap::None
                && known.bounds.width != new_bounds.width);
        if !known.needs_shape
            && !bounds_changed
            && !extents_changed
            && known.pending_reveal.is_none()
            && known.pending_scroll.is_none()
        {
            return;
        }

        self.with_internal_mut(|internal| {
            let mut fonts =
                text::font_system().write().expect("Write font system");
            let buffer = buffer_mut_from_editor(&mut internal.editor);
            if font_changed {
                let attrs = Arc::new(cosmic_text::AttrsList::new(
                    &text::to_attributes(new_font),
                ));
                for line in &mut buffer.lines {
                    line.reset();
                    let _ = line.set_shared_attrs(attrs.clone());
                }
                internal.version = fonts.version();
                internal.font = new_font;
                internal.topmost_line_changed = Some(0);
            }
            if bounds_changed || size_changed {
                buffer.set_metrics_and_size(
                    fonts.raw(),
                    cosmic_text::Metrics::new(new_size.0, new_line_height.0),
                    Some(new_bounds.width),
                    Some(new_bounds.height),
                );
                internal.bounds = new_bounds;
            }
            if wrap_changed {
                buffer.set_wrap(fonts.raw(), new_wrap);
            }

            if let Some(line) = internal.topmost_line_changed.take() {
                new_highlighter.change_line(line);
            }

            if new_bounds.height > 0.0
                && let Some(mut bookmark) = internal.pending_scroll.take()
            {
                bookmark.line =
                    bookmark.line.min(buffer.lines.len().saturating_sub(1));
                let rows = buffer
                    .line_layout(fonts.raw(), bookmark.line)
                    .map_or(1, |lines| lines.len().max(1));
                bookmark.vertical = bookmark
                    .vertical
                    .min((rows as f32 * new_line_height.0 - 0.01).max(0.0));
                buffer.set_scroll(bookmark);
                buffer.shape_until_scroll(fonts.raw(), false);
                internal.needs_shape = false;
            } else if internal.needs_shape {
                let scroll = buffer.scroll();
                let caret_line = internal.editor.cursor().line;
                let visible =
                    (new_bounds.height / new_line_height.0).ceil() as usize + 1;
                // Avoid shaping every line between distant jumps such as Find and Ctrl+End.
                if caret_line.abs_diff(scroll.line) > visible {
                    let buffer = buffer_mut_from_editor(&mut internal.editor);
                    buffer.set_scroll(cosmic_text::Scroll {
                        line: caret_line,
                        vertical: 0.0,
                        horizontal: scroll.horizontal,
                    });
                }
                internal.editor.shape_as_needed(fonts.raw(), false);
                internal.needs_shape = false;
            } else if bounds_changed || extents_changed {
                buffer.shape_until_scroll(fonts.raw(), false);
            }
            let buffer = buffer_mut_from_editor(&mut internal.editor);
            if extents_changed {
                internal.extents.reset(buffer, fonts.raw());
            }
            internal.extents.observe_visible(buffer);
            buffer.trim_editor_layouts();
            let (width, _) = internal.extents.size(new_line_height.0);
            let mut scroll = buffer.scroll();
            scroll.horizontal = scroll
                .horizontal
                .clamp(0.0, (width - new_bounds.width).max(0.0));
            buffer.set_scroll(scroll);
            if font_changed || size_changed || bounds_changed || wrap_changed {
                internal.render_revision =
                    internal.render_revision.wrapping_add(1);
            }
        });
        if new_bounds.height > 0.0
            && let Some((start, end)) = self.internal().pending_reveal
        {
            self.reveal(start, end);
        }
    }

    fn highlight<H: Highlighter>(
        &mut self,
        font: Self::Font,
        highlighter: &mut H,
        format_highlight: impl Fn(&H::Highlight) -> highlighter::Format<Self::Font>,
    ) {
        let internal = self.internal();
        let buffer = buffer_from_editor(&internal.editor);

        let current_line = highlighter.current_line();
        if current_line == usize::MAX {
            return;
        }
        let scroll = buffer.scroll();
        let mut window = (internal.bounds.height / buffer.metrics().line_height)
            .ceil() as i32;

        let last_visible_line = buffer.lines[scroll.line..]
            .iter()
            .enumerate()
            .find_map(|(i, line)| {
                let visible_lines = line
                    .layout_opt()
                    .as_ref()
                    .expect("Line layout should be cached")
                    .len() as i32;

                if window > visible_lines {
                    window -= visible_lines;
                    None
                } else {
                    Some(scroll.line + i)
                }
            })
            .unwrap_or(buffer.lines.len().saturating_sub(1));

        if current_line > last_visible_line {
            return;
        }

        let editor =
            self.0.take().expect("Editor should always be initialized");

        let mut internal = Arc::try_unwrap(editor)
            .expect("Editor cannot have multiple strong references");

        let mut font_system =
            text::font_system().write().expect("Write font system");

        let attributes = text::to_attributes(font);

        for line in &mut buffer_mut_from_editor(&mut internal.editor).lines
            [current_line..=last_visible_line]
        {
            let mut list = cosmic_text::AttrsList::new(&attributes);

            for (range, highlight) in highlighter.highlight_line(line.text()) {
                let format = format_highlight(&highlight);

                if format.color.is_some() || format.font.is_some() {
                    list.add_span(
                        range,
                        &cosmic_text::Attrs {
                            color_opt: format.color.map(text::to_color),
                            ..if let Some(font) = format.font {
                                text::to_attributes(font)
                            } else {
                                attributes.clone()
                            }
                        },
                    );
                }
            }

            let _ = line.set_attrs_list(list);
        }

        internal.editor.shape_as_needed(font_system.raw(), false);
        internal.render_revision = internal.render_revision.wrapping_add(1);

        self.0 = Some(Arc::new(internal));
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self(Some(Arc::new(Internal::default())))
    }
}

impl PartialEq for Internal {
    fn eq(&self, other: &Self) -> bool {
        self.font == other.font
            && self.bounds == other.bounds
            && buffer_from_editor(&self.editor).metrics()
                == buffer_from_editor(&other.editor).metrics()
    }
}

impl Default for Internal {
    fn default() -> Self {
        Self {
            editor: cosmic_text::Editor::new(cosmic_text::Buffer::new_empty(
                cosmic_text::Metrics {
                    font_size: 1.0,
                    line_height: 1.0,
                },
            )),
            selection: RwLock::new(None),
            font: Font::default(),
            bounds: Size::ZERO,
            topmost_line_changed: None,
            version: text::Version::default(),
            needs_shape: false,
            pending_reveal: None,
            pending_scroll: None,
            extents: Extents::default(),
            render_id: Arc::new(()),
            render_revision: 0,
        }
    }
}

impl fmt::Debug for Internal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Internal")
            .field("font", &self.font)
            .field("bounds", &self.bounds)
            .finish()
    }
}

/// A weak reference to an [`Editor`].
#[derive(Debug, Clone)]
pub struct Weak {
    raw: sync::Weak<Internal>,
    /// The bounds of the [`Editor`].
    pub bounds: Size,
    render_id: sync::Weak<()>,
    render_revision: u64,
}

impl Weak {
    /// Tries to update the reference into an [`Editor`].
    pub fn upgrade(&self) -> Option<Editor> {
        self.raw.upgrade().map(Some).map(Editor)
    }
}

impl PartialEq for Weak {
    fn eq(&self, other: &Self) -> bool {
        self.render_id.ptr_eq(&other.render_id)
            && self.render_revision == other.render_revision
            && self.bounds == other.bounds
    }
}

/// Geometry of the editor's native text viewport in logical pixels.
#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    /// Dimensions of the clipped text viewport.
    pub size: Size,
    /// Measured and estimated content extents.
    pub content: Size,
    /// Offset into the native document layout.
    pub offset: Point,
    /// Height of one unwrapped line.
    pub line_height: f32,
}

/// Narrow a visual glyph run to the horizontal region being painted.
/// Cosmic Text lays out glyphs in visual order, descending in RTL runs.
pub fn visible_glyphs<'a>(
    run: &cosmic_text::LayoutRun<'a>,
    left: f32,
    right: f32,
) -> &'a [cosmic_text::LayoutGlyph] {
    let glyphs = run.glyphs;
    let (start, end) = if run.rtl {
        (
            glyphs.partition_point(|glyph| glyph.x > right),
            glyphs.partition_point(|glyph| glyph.x + glyph.w >= left),
        )
    } else {
        (
            glyphs.partition_point(|glyph| glyph.x + glyph.w < left),
            glyphs.partition_point(|glyph| glyph.x <= right),
        )
    };
    &glyphs[start.min(end)..end]
}

/// Visit clipped, contiguous regions of a selected byte range in one visual run.
pub fn visit_range(
    run: &cosmic_text::LayoutRun<'_>,
    horizontal: f32,
    width: f32,
    range: Range<usize>,
    mut visit: impl FnMut(Rectangle),
) {
    if range.is_empty() {
        return;
    }
    let mut region: Option<Rectangle> = None;
    for glyph in visible_glyphs(run, horizontal, horizontal + width) {
        let left = (glyph.x - horizontal).max(0.0);
        let right = (glyph.x + glyph.w - horizontal).min(width);
        if glyph.start < range.end && glyph.end > range.start && right > left {
            if let Some(current) = &mut region
                && left <= current.x + current.width + 0.5
                && right + 0.5 >= current.x
            {
                let end = right.max(current.x + current.width);
                current.x = current.x.min(left);
                current.width = end - current.x;
                continue;
            }
            if let Some(previous) = region.replace(Rectangle {
                x: left,
                y: run.line_top,
                width: right - left,
                height: run.line_height,
            }) {
                visit(previous);
            }
        }
    }
    if let Some(region) = region {
        visit(region);
    }
}

fn hit_run(run: &cosmic_text::LayoutRun<'_>, x: f32) -> cosmic_text::Cursor {
    use cosmic_text::{Affinity, Cursor};
    let Some(first) = run.glyphs.first() else {
        return Cursor::new(run.line_i, 0);
    };
    let glyph = if run.rtl {
        let index = run.glyphs.partition_point(|glyph| glyph.x > x);
        run.glyphs
            .get(index)
            .unwrap_or_else(|| run.glyphs.last().expect("nonempty run"))
    } else {
        let index = run.glyphs.partition_point(|glyph| glyph.x + glyph.w < x);
        run.glyphs
            .get(index)
            .unwrap_or_else(|| run.glyphs.last().expect("nonempty run"))
    };
    if glyph.w <= 0.0 {
        return Cursor::new(run.line_i, first.start);
    }
    let cluster = &run.text[glyph.start..glyph.end];
    let count = cluster.graphemes(true).count().max(1);
    let part = ((x - glyph.x) / glyph.w).clamp(0.0, 1.0) * count as f32;
    let logical = if glyph.level.is_rtl() {
        count as f32 - part
    } else {
        part
    };
    let edge = logical.round() as usize;
    let index = cluster
        .grapheme_indices(true)
        .nth(edge)
        .map_or(glyph.end, |(offset, _)| glyph.start + offset);
    let affinity = if index == glyph.start {
        Affinity::After
    } else {
        Affinity::Before
    };
    Cursor::new_with_affinity(run.line_i, index, affinity)
}

fn caret_x(
    run: &cosmic_text::LayoutRun<'_>,
    caret: cosmic_text::Cursor,
    horizontal: f32,
    width: f32,
) -> Option<f32> {
    if run.glyphs.is_empty() {
        return (caret.index == 0).then_some(0.0);
    }
    let mut fallback = None;
    for glyph in visible_glyphs(run, horizontal - 1.0, horizontal + width + 1.0)
    {
        if !(glyph.start..=glyph.end).contains(&caret.index) {
            continue;
        }
        let rtl = glyph.level.is_rtl();
        let fraction = if caret.index == glyph.start {
            0.0
        } else if caret.index == glyph.end {
            1.0
        } else {
            let cluster = &run.text[glyph.start..glyph.end];
            cluster[..caret.index - glyph.start].graphemes(true).count() as f32
                / cluster.graphemes(true).count().max(1) as f32
        };
        let x = glyph.x + glyph.w * if rtl { 1.0 - fraction } else { fraction };
        if (caret.index != glyph.end
            && caret.affinity == cosmic_text::Affinity::After)
            || (caret.index != glyph.start
                && caret.affinity == cosmic_text::Affinity::Before)
        {
            return Some(x);
        }
        fallback = Some(x);
    }
    fallback
}

fn to_motion(motion: Motion) -> cosmic_text::Motion {
    match motion {
        Motion::Left => cosmic_text::Motion::Left,
        Motion::Right => cosmic_text::Motion::Right,
        Motion::Up => cosmic_text::Motion::Up,
        Motion::Down => cosmic_text::Motion::Down,
        Motion::WordLeft => cosmic_text::Motion::LeftWord,
        Motion::WordRight => cosmic_text::Motion::RightWord,
        Motion::Home => cosmic_text::Motion::Home,
        Motion::End => cosmic_text::Motion::End,
        Motion::PageUp => cosmic_text::Motion::PageUp,
        Motion::PageDown => cosmic_text::Motion::PageDown,
        Motion::DocumentStart => cosmic_text::Motion::BufferStart,
        Motion::DocumentEnd => cosmic_text::Motion::BufferEnd,
    }
}

fn buffer_from_editor<'a, 'b>(
    editor: &'a impl cosmic_text::Edit<'b>,
) -> &'a cosmic_text::Buffer
where
    'b: 'a,
{
    match editor.buffer_ref() {
        cosmic_text::BufferRef::Owned(buffer) => buffer,
        cosmic_text::BufferRef::Borrowed(buffer) => buffer,
        cosmic_text::BufferRef::Arc(buffer) => buffer,
    }
}

fn buffer_mut_from_editor<'a, 'b>(
    editor: &'a mut impl cosmic_text::Edit<'b>,
) -> &'a mut cosmic_text::Buffer
where
    'b: 'a,
{
    match editor.buffer_ref_mut() {
        cosmic_text::BufferRef::Owned(buffer) => buffer,
        cosmic_text::BufferRef::Borrowed(buffer) => buffer,
        cosmic_text::BufferRef::Arc(_buffer) => unreachable!(),
    }
}
