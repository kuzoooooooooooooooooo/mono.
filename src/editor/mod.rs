mod encoding;
mod history;
pub mod search;

use std::collections::VecDeque;
use std::ops::Range;
use std::path::{Path, PathBuf};

use iced::widget::text_editor::{Action, Content, Cursor, Edit, Position};
use iced_graphics::text::{cosmic_text::Scroll, editor::Viewport};

use encoding::Buffer;
pub use encoding::EncodingError;
pub(crate) use encoding::Ending;
use history::History;

const HISTORY_STEPS: usize = 100;
const HISTORY_BYTES: usize = 4 * 1024 * 1024;

pub struct Document {
    content: Content,
    buffer: Buffer,
    saved: Buffer,
    baseline_epoch: u64,
    baseline_valid: bool,
    recovered_conflict: bool,
    path: Option<PathBuf>,
    has_bom: bool,
    preferred_ending: Ending,
    characters: usize,
    line_starts: LineStarts,
    column_checkpoints: Vec<(usize, usize)>,
    revision: u64,
    dirty: bool,
    undo: VecDeque<History>,
    redo: VecDeque<History>,
}

#[derive(Clone)]
pub(crate) struct RecoveryText {
    buffer: Buffer,
    bom: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct DraftFormat {
    pub bom: bool,
    pub preferred_ending: Ending,
}

impl RecoveryText {
    pub(crate) fn write_to(&self, writer: &mut impl std::io::Write) -> std::io::Result<()> {
        self.buffer.write_encoded(self.bom, writer)
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new(Buffer::parse(""), false, None)
    }
}

impl Document {
    pub fn from_bytes(path: PathBuf, bytes: &[u8]) -> Result<Self, EncodingError> {
        Self::from_owned_bytes(path, bytes.to_vec())
    }

    pub(crate) fn from_owned_bytes(path: PathBuf, bytes: Vec<u8>) -> Result<Self, EncodingError> {
        let (buffer, has_bom) = Buffer::decode(bytes)?;
        Ok(Self::new(buffer, has_bom, Some(path)))
    }

    fn new(buffer: Buffer, has_bom: bool, path: Option<PathBuf>) -> Self {
        let (line_starts, column_checkpoints) = index_lines(&buffer.text, buffer.lines());
        Self {
            content: content_for(&buffer),
            saved: buffer.clone(),
            baseline_epoch: 0,
            baseline_valid: true,
            recovered_conflict: false,
            preferred_ending: buffer.preferred_ending(),
            characters: buffer.text.chars().count(),
            line_starts,
            column_checkpoints,
            revision: 0,
            buffer,
            path,
            has_bom,
            dirty: false,
            undo: VecDeque::new(),
            redo: VecDeque::new(),
        }
    }

    pub fn content(&self) -> &Content {
        &self.content
    }

    #[cfg(test)]
    pub(crate) fn layout_for_test(
        &mut self,
        width: f32,
        height: f32,
        size: f32,
        wrap: iced::advanced::text::Wrapping,
    ) {
        use iced::advanced::text::{LineHeight, editor::Editor as _, highlighter::PlainText};
        self.content.with_editor_mut(|editor| {
            editor.update(
                iced::Size::new(width, height),
                iced::Font::MONOSPACE,
                iced::Pixels(size),
                LineHeight::Relative(1.3),
                wrap,
                &mut PlainText,
            );
        });
    }

    pub fn text(&self) -> &str {
        &self.buffer.text
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn viewport(&self) -> Viewport {
        self.content
            .with_editor(iced_graphics::text::Editor::viewport)
    }

    pub fn scroll_to(&mut self, x: f32, y: f32) {
        self.content
            .with_editor_mut(|editor| editor.scroll_to(x, y));
    }

    pub(crate) fn bookmark(&self) -> Scroll {
        self.content
            .with_editor(iced_graphics::text::Editor::scroll_bookmark)
    }

    pub(crate) fn restore_view(&mut self, cursor: Cursor, scroll: Scroll) {
        let clamp = |position: Position| {
            let line = position.line.min(self.line_count() - 1);
            let start = self.line_start(line);
            let end = self
                .line_starts
                .get(line + 1)
                .map_or(self.text().len(), |next| next - 1);
            let mut column = position.column.min(end - start);
            while !self.text().is_char_boundary(start + column) {
                column -= 1;
            }
            Position { line, column }
        };
        self.content.move_to(Cursor {
            position: clamp(cursor.position),
            selection: cursor.selection.map(clamp),
        });
        self.content
            .with_editor_mut(|editor| editor.request_scroll_bookmark(scroll));
    }

    pub(crate) fn recover_draft(
        path: Option<PathBuf>,
        bytes: Vec<u8>,
        baseline: Option<Vec<u8>>,
        conflict: bool,
        format: DraftFormat,
    ) -> Result<Self, EncodingError> {
        let buffer = Buffer::decode_with_bom(bytes, format.bom)?;
        let mut document = Self::new(buffer, format.bom, path);
        document.preferred_ending = format.preferred_ending;
        let baseline = baseline.and_then(|bytes| Buffer::decode_with_bom(bytes, format.bom).ok());
        document.baseline_valid = document.path.is_none() || baseline.is_some();
        document.saved = baseline.unwrap_or_else(|| Buffer::parse(""));
        document.dirty = true;
        document.recovered_conflict = conflict || !document.baseline_valid;
        Ok(document)
    }

    pub(crate) fn recovery_text(&self) -> RecoveryText {
        RecoveryText {
            buffer: self.buffer.clone(),
            bom: self.has_bom,
        }
    }

    pub(crate) fn draft_format(&self) -> DraftFormat {
        DraftFormat {
            bom: self.has_bom,
            preferred_ending: self.preferred_ending,
        }
    }

    pub(crate) fn recovery_baseline(&self) -> Option<RecoveryText> {
        (self.path.is_some() && self.baseline_valid).then(|| RecoveryText {
            buffer: self.saved.clone(),
            bom: self.has_bom,
        })
    }

    pub(crate) fn baseline_epoch(&self) -> u64 {
        self.baseline_epoch
    }

    pub(crate) fn baseline_valid(&self) -> bool {
        self.baseline_valid
    }

    pub(crate) fn recovered_conflict(&self) -> bool {
        self.recovered_conflict
    }

    pub fn reveal(&mut self, range: Range<usize>) {
        let start = self.position_of(range.start);
        let end = self.position_of(range.end);
        self.content
            .with_editor_mut(|editor| editor.request_reveal(start, end));
    }

    pub fn goto_line(&mut self, input: &str) -> bool {
        let Some(line) = logical_line(input, self.line_count()) else {
            return false;
        };
        self.content.move_to(Cursor {
            position: Position { line, column: 0 },
            selection: None,
        });
        true
    }

    pub fn has_selection(&self) -> bool {
        self.content.with_editor(|editor| {
            editor
                .selection_bounds()
                .is_some_and(|(start, end)| start != end)
        })
    }

    pub fn selected_query(&self) -> Option<&str> {
        let (start, end) = self
            .content
            .with_editor(iced_graphics::text::Editor::selection_bounds)?;
        let start = self.offset_of(start);
        let end = self.offset_of(end);
        let text = self.text().get(start..end)?;
        (text.len() <= 1024 && !text.is_empty() && !text.contains('\n')).then_some(text)
    }

    pub fn cursor_offset(&self) -> usize {
        self.offset_of(self.content.cursor().position)
    }

    pub fn line_start(&self, line: usize) -> usize {
        self.line_starts.get(line).unwrap_or(self.text().len())
    }

    fn offset_of(&self, position: Position) -> usize {
        (self.line_start(position.line) + position.column).min(self.text().len())
    }

    fn position_of(&self, offset: usize) -> Position {
        let line = self.line_starts.position_of(offset);
        Position {
            line,
            column: offset - self.line_start(line),
        }
    }

    pub(crate) fn replace(
        &mut self,
        ranges: impl IntoIterator<Item = Range<usize>>,
        replacement: &str,
    ) -> Result<bool, EncodingError> {
        if replacement.contains('\0') {
            return Err(EncodingError::NullCharacter);
        }
        let mut ranges = ranges.into_iter().peekable();
        let Some(first) = ranges.peek() else {
            return Ok(false);
        };
        let first = first.start;
        let normalized;
        let replacement = if replacement.contains('\r') {
            normalized = Buffer::parse(replacement);
            &normalized.text
        } else {
            replacement
        };
        let new = self
            .buffer
            .replaced(ranges, replacement, self.preferred_ending);
        if new == self.buffer {
            return Ok(false);
        }
        let cursor = self.content.cursor();
        let target_byte = first + replacement.len();
        let previous = self.buffer.clone();
        let mut history = History::new(previous, &new, cursor, cursor);
        if let Some((range, text)) = history.native_edit(false) {
            self.edit_native(range, text);
        } else {
            self.content = content_for(&new);
        }
        self.buffer = new;
        self.refresh_stats();
        let after = Cursor {
            position: self.position_of(target_byte),
            selection: None,
        };
        self.content.move_to(after);
        history.after_cursor = after;
        push_history(&mut self.undo, history);
        self.redo.clear();
        Ok(true)
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn cursor_position(&self) -> (usize, usize) {
        let cursor = self.content.cursor().position;
        let start = self.line_start(cursor.line);
        let offset = self.offset_of(cursor);
        let checkpoint = self
            .column_checkpoints
            .partition_point(|&(byte, _)| byte <= offset);
        let (start, column) = self.column_checkpoints[..checkpoint]
            .last()
            .copied()
            .filter(|&(byte, _)| byte >= start)
            .unwrap_or((start, 0));
        let column = self
            .text()
            .get(start..offset)
            .map_or(column, |tail| column + tail.chars().count());
        (cursor.line + 1, column + 1)
    }

    pub fn title(&self) -> String {
        self.path().and_then(Path::file_name).map_or_else(
            || "Untitled".into(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn has_bom(&self) -> bool {
        self.has_bom
    }

    pub fn line_count(&self) -> usize {
        self.buffer.lines()
    }

    pub fn character_count(&self) -> usize {
        self.characters
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.buffer.encode(self.has_bom)
    }

    pub fn saved_bytes(&self) -> Vec<u8> {
        self.saved.encode(self.has_bom)
    }

    pub fn mark_saved(&mut self, path: PathBuf) {
        self.path = Some(path);
        self.saved = self.buffer.clone();
        self.baseline_epoch = self.baseline_epoch.wrapping_add(1);
        self.baseline_valid = true;
        self.recovered_conflict = false;
        self.dirty = false;
    }

    pub fn perform(&mut self, action: Action) -> Result<(), EncodingError> {
        let action = match action {
            Action::Edit(Edit::Insert('\0')) => return Err(EncodingError::NullCharacter),
            Action::Edit(Edit::Paste(text)) if text.contains('\0') => {
                return Err(EncodingError::NullCharacter);
            }
            Action::Edit(Edit::Paste(text)) if text.contains('\r') => {
                Action::Edit(Edit::Paste(Buffer::parse(&text).text))
            }
            action => action,
        };
        if !action.is_edit() {
            self.content.perform(action);
            return Ok(());
        }

        let cursor = self.content.cursor();
        let capacity = self.buffer.text.len().saturating_add(match &action {
            Action::Edit(Edit::Paste(text)) => text.len(),
            _ => 4,
        });
        self.content.perform(action);
        let text = self
            .content
            .with_editor(|editor| editor.plain_text(capacity));
        if text != *self.buffer.text {
            let caret = byte_offset(&text, self.content.cursor().position);
            let new = self.buffer.edited(text, caret, self.preferred_ending);
            let buffer = std::mem::replace(&mut self.buffer, new);
            let after = self.content.cursor();
            push_history(
                &mut self.undo,
                History::new(buffer, &self.buffer, cursor, after),
            );
            self.redo.clear();
            self.refresh_stats();
        }
        Ok(())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some(mut change) = self.undo.pop_back() {
            change.after_cursor = self.content.cursor();
            self.restore(&change, true);
            push_history(&mut self.redo, change);
        }
    }

    pub fn redo(&mut self) {
        if let Some(mut change) = self.redo.pop_back() {
            change.before_cursor = self.content.cursor();
            self.restore(&change, false);
            push_history(&mut self.undo, change);
        }
    }

    fn edit_native(&mut self, range: Range<usize>, replacement: &str) {
        if range.is_empty() && replacement.is_empty() {
            return;
        }
        let start = self.position_of(range.start);
        let end = self.position_of(range.end);
        self.content
            .with_editor_mut(|editor| editor.replace_plain_range(start, end, replacement));
    }

    fn restore(&mut self, change: &History, undo: bool) {
        let updated = change.apply(&self.buffer, undo);
        if let Some((range, replacement)) = change.native_edit(undo) {
            self.edit_native(range, replacement);
        } else {
            self.content = content_for(&updated);
        }
        self.buffer = updated;
        self.content.move_to(if undo {
            change.before_cursor
        } else {
            change.after_cursor
        });
        self.refresh_stats();
    }

    fn refresh_stats(&mut self) {
        self.characters = self.buffer.text.chars().count();
        (self.line_starts, self.column_checkpoints) =
            index_lines(&self.buffer.text, self.buffer.lines());
        self.revision = self.revision.wrapping_add(1);
        self.dirty = !self.baseline_valid || self.buffer != self.saved;
        if !self.dirty {
            self.buffer = self.saved.clone();
        }
    }
}

pub fn logical_line(input: &str, line_count: usize) -> Option<usize> {
    let input = input.trim();
    if input.is_empty() || !input.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    input
        .parse::<usize>()
        .ok()?
        .checked_sub(1)
        .filter(|line| *line < line_count)
}

fn content_for(buffer: &Buffer) -> Content {
    Content::from_editor(iced_graphics::text::Editor::with_shared_text(
        buffer.text.clone(),
        buffer.lines(),
    ))
}

enum LineStarts {
    Compact(Vec<u32>),
    Wide(Vec<usize>),
}

impl LineStarts {
    fn get(&self, index: usize) -> Option<usize> {
        match self {
            Self::Compact(starts) => starts.get(index).map(|start| *start as usize),
            Self::Wide(starts) => starts.get(index).copied(),
        }
    }

    fn position_of(&self, offset: usize) -> usize {
        let count = match self {
            Self::Compact(starts) => starts.partition_point(|start| (*start as usize) <= offset),
            Self::Wide(starts) => starts.partition_point(|start| *start <= offset),
        };
        count.saturating_sub(1)
    }
}

fn index_lines(text: &str, count: usize) -> (LineStarts, Vec<(usize, usize)>) {
    let mut starts = if u32::try_from(text.len()).is_ok() {
        LineStarts::Compact(Vec::with_capacity(count))
    } else {
        LineStarts::Wide(Vec::with_capacity(count))
    };
    let mut checkpoints = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        match &mut starts {
            LineStarts::Compact(starts) => starts.push(start as u32),
            LineStarts::Wide(starts) => starts.push(start),
        }
        if line.len() > 512 {
            let mut last = 0;
            for (column, (byte, _)) in line.char_indices().enumerate() {
                if byte - last >= 512 {
                    checkpoints.push((start + byte, column));
                    last = byte;
                }
            }
        }
        start += line.len() + 1;
    }
    (starts, checkpoints)
}

fn byte_offset(text: &str, position: Position) -> usize {
    let start = if position.line == 0 {
        0
    } else {
        text.match_indices('\n')
            .nth(position.line - 1)
            .map_or(text.len(), |(i, _)| i + 1)
    };
    (start + position.column).min(text.len())
}

fn push_history(history: &mut VecDeque<History>, change: History) {
    history.push_back(change);
    let mut bytes: usize = history.iter().map(History::byte_size).sum();
    while history.len() > 1 && (history.len() > HISTORY_STEPS || bytes > HISTORY_BYTES) {
        if let Some(state) = history.pop_front() {
            bytes -= state.byte_size();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::text::Wrapping;
    use iced::{Point, Vector};

    fn document(text: &str) -> Document {
        Document::from_bytes("notes.txt".into(), text.as_bytes()).unwrap()
    }

    fn layout(document: &mut Document, width: f32, height: f32, size: f32, wrap: Wrapping) {
        document.layout_for_test(width, height, size, wrap);
    }

    #[test]
    fn clean_document_shares_text_and_reuses_the_saved_version_after_undo() {
        let mut document = document("Київ\nsecond\n");
        assert!(std::sync::Arc::ptr_eq(
            &document.buffer.text,
            &document.saved.text
        ));
        let original = document.saved.text.clone();
        document.goto_line("2");
        document
            .perform(Action::Select(iced::widget::text_editor::Motion::Right))
            .unwrap();
        let before = document.content.cursor();
        document.perform(Action::Edit(Edit::Insert('é'))).unwrap();
        let after = document.content.cursor();
        assert_eq!(document.text(), "Київ\néecond\n");
        document.undo();
        assert!(std::sync::Arc::ptr_eq(&document.buffer.text, &original));
        assert_eq!(document.content.cursor(), before);
        assert_eq!(document.content.text(), document.text());
        document.redo();
        assert_eq!(document.content.cursor(), after);
        assert_eq!(document.content.text(), document.text());
    }

    #[test]
    fn viewport_jumps_release_distant_layouts_and_keep_block_geometry() {
        let source = "word ".repeat(24) + "\n";
        let mut document = document(&source.repeat(4000));
        layout(&mut document, 170.0, 90.0, 15.0, Wrapping::WordOrGlyph);
        for step in 0u16..120 {
            let view = document.viewport();
            document.scroll_to(
                0.0,
                (view.content.height - view.size.height) * f32::from(step) / 119.0,
            );
        }
        document.content.with_editor(|editor| {
            assert!(editor.buffer().scroll().line > 3900);
            let resident = editor
                .buffer()
                .lines
                .iter()
                .filter(|line| line.shape_opt().is_some())
                .count();
            assert!(resident <= 360, "{resident}");
        });
        document.scroll_to(0.0, 0.0);
        assert_eq!(document.viewport().offset, Point::ORIGIN);
        document.content.with_editor(|editor| {
            assert_eq!(editor.buffer().layout_runs().next().unwrap().line_i, 0);
        });
    }

    #[test]
    fn scroll_cache_evicts_large_line_allocations_even_at_a_small_line_count() {
        let source = "long text ".repeat(5500) + "\n";
        let mut document = document(&source.repeat(7));
        layout(&mut document, 150.0, 20.0, 15.0, Wrapping::None);
        for row in 1..5 {
            let before = document.viewport();
            document.scroll_to(0.0, row as f32 * before.line_height);
        }
        document.content.with_editor(|editor| {
            let buffer = editor.buffer();
            assert_eq!(buffer.scroll().line, 4);
            assert!(buffer.lines[4].shape_opt().is_some());
            assert!(buffer.lines[0].shape_opt().is_none());
        });
        document.scroll_to(40.0, 0.0);
        document.content.with_editor(|editor| {
            assert_eq!(editor.buffer().scroll().line, 0);
            assert!(editor.buffer().lines[0].shape_opt().is_some());
        });
        assert!(!document.is_dirty() && document.revision() == 0);
    }

    #[test]
    fn mixed_endings_and_bom_survive_replace_all_and_undo_redo() {
        let original = "\u{feff}Київ\r\nA\rКИЇВ\n\nfoo Kyiv\r";
        let mut document = document(original);
        let mut results = search::Results::default();
        results.update(document.text(), "київ", search::Options::default(), 0);
        assert!(
            document
                .replace(results.ranges.iter(), "місто\nclose")
                .unwrap()
        );
        let replaced = "\u{feff}місто\r\nclose\r\nA\rмісто\r\nclose\n\nfoo Kyiv\r";
        assert_eq!(document.bytes(), replaced.as_bytes());
        assert_eq!(document.saved_bytes(), original.as_bytes());
        assert!(document.is_dirty());
        assert!(document.has_bom());
        document.undo();
        assert_eq!(document.bytes(), original.as_bytes());
        assert!(!document.is_dirty() && !document.can_undo());
        document.redo();
        assert_eq!(document.bytes(), replaced.as_bytes());
    }

    #[test]
    fn bulk_replace_can_undo_and_redo_without_touching_saved_bytes() {
        let original = "\u{feff}".to_owned() + &"old Київ\r\nunaffected\n".repeat(200);
        let expected = original.replace("old", "new");
        let mut document = document(&original);
        let mut results = search::Results::default();
        results.update(document.text(), "old", search::Options::default(), 0);
        assert!(document.replace(results.ranges.iter(), "new").unwrap());
        assert!(document.is_dirty());
        assert_eq!(document.bytes(), expected.as_bytes());
        assert_eq!(document.saved_bytes(), original.as_bytes());
        document.undo();
        assert!(!document.can_undo() && !document.is_dirty());
        assert_eq!(document.bytes(), original.as_bytes());
        document.redo();
        assert_eq!(document.bytes(), expected.as_bytes());
    }

    #[test]
    fn replacement_is_literal_on_the_original_matches_and_supports_deletion() {
        let mut document = document("aaaa\rthree\n🙂!");
        let mut results = search::Results::default();
        results.update(document.text(), "aa", search::Options::default(), 0);
        assert!(document.replace(results.ranges.iter(), "aaa").unwrap());
        assert_eq!(document.bytes(), "aaaaaa\rthree\n🙂!".as_bytes());
        results.clear();
        results.update(document.text(), "🙂", search::Options::default(), 0);
        assert!(document.replace(results.ranges.iter(), "").unwrap());
        assert_eq!(document.bytes(), b"aaaaaa\rthree\n!");
        assert_eq!(document.cursor_offset(), "aaaaaa\nthree\n".len());
        assert_eq!(document.replace([], "unused"), Ok(false));
        assert_eq!(
            document.replace(std::iter::once(0..1), "\0"),
            Err(EncodingError::NullCharacter)
        );
    }

    #[test]
    fn logical_line_validation_handles_empty_documents_trailing_lines_and_wrapping() {
        let mut empty = Document::default();
        assert!(empty.goto_line("1"));
        assert!(!empty.goto_line("2"));
        let mut document = document("wrap me around this viewport please\nlast\n");
        layout(&mut document, 50.0, 40.0, 15.0, Wrapping::WordOrGlyph);
        for invalid in [
            "",
            "-1",
            "0",
            "4",
            "3.0",
            "+1",
            "999999999999999999999999999",
        ] {
            assert!(!document.goto_line(invalid), "{invalid}");
        }
        assert!(document.goto_line(" 3 "));
        layout(&mut document, 50.0, 40.0, 15.0, Wrapping::WordOrGlyph);
        assert_eq!(document.cursor_position(), (3, 1));
        assert!(document.viewport().offset.y > 0.0);
        assert!(!document.is_dirty() && !document.can_undo());
    }

    #[test]
    fn viewport_counts_visual_rows_and_keeps_tab_scroll_independent() {
        let mut first = document(&("word ".repeat(100) + "\nend"));
        let mut second = document("two words");
        layout(&mut first, 105.0, 60.0, 15.0, Wrapping::WordOrGlyph);
        layout(&mut second, 105.0, 60.0, 15.0, Wrapping::WordOrGlyph);
        let before = first.viewport();
        assert!(before.content.height > before.line_height * 10.0);
        first.scroll_to(10000.0, 10000.0);
        assert_eq!(second.viewport().offset, Point::ORIGIN);
        assert_eq!(first.viewport().offset.x, 0.0);
        assert!(
            (first.viewport().offset.y - (before.content.height - before.size.height)).abs() < 1.0
        );
        layout(&mut first, 1000.0, 700.0, 12.0, Wrapping::WordOrGlyph);
        assert_eq!(first.viewport().offset, Point::ORIGIN);
        layout(&mut first, 115.0, 80.0, 20.0, Wrapping::None);
        assert!(first.viewport().content.width > 3000.0);
        first.scroll_to(200.0, 50.0);
        layout(&mut second, 90.0, 70.0, 22.0, Wrapping::None);
        assert!(first.viewport().offset.x > 100.0);
        assert_eq!(second.viewport().offset, Point::ORIGIN);
    }

    #[test]
    fn drag_only_updates_visible_geometry_and_keeps_text_and_history() {
        let original = ("Київ and Україна with emoji 🙂\n").repeat(3000);
        let mut document = document(&original);
        layout(&mut document, 260.0, 110.0, 15.0, Wrapping::WordOrGlyph);
        let revision = document.revision();
        let characters = document.character_count();
        let before = document
            .content
            .with_editor(iced_graphics::text::Editor::downgrade);
        document
            .perform(Action::Click(Point::new(0.0, 2.0)))
            .unwrap();
        let changed = document
            .content
            .with_editor_mut(|editor| editor.drag(Point::new(120.0, 69.0), Vector::ZERO));
        assert!(changed);
        assert!(document.has_selection());
        assert_eq!(
            document
                .content
                .with_editor(iced_graphics::text::Editor::downgrade),
            before
        );
        assert!(
            !document
                .content
                .with_editor_mut(|editor| editor.drag(Point::new(120.0, 69.0), Vector::ZERO))
        );
        document.content.with_editor_mut(|editor| {
            editor.drag(Point::new(200.0, 123.0), Vector::new(0.0, 300.0))
        });
        assert!(document.viewport().offset.y > 0.0);
        assert_eq!(document.revision(), revision);
        assert_eq!(document.character_count(), characters);
        assert_eq!(document.text(), original);
        assert!(!document.can_undo() && !document.is_dirty());
    }

    #[test]
    fn reveal_scrolls_a_long_line_without_moving_the_editor_caret() {
        let mut document = document(&("Київ ".repeat(400) + "match\n"));
        layout(&mut document, 200.0, 140.0, 15.0, Wrapping::None);
        let start = document.text().find("match").unwrap();
        let end = start + "match".len();
        document.reveal(start..end);
        layout(&mut document, 200.0, 140.0, 15.0, Wrapping::None);
        assert!(document.viewport().offset.x > 1000.0);
        document.content.with_editor(|editor| {
            let line = editor.buffer().layout_runs().next().unwrap();
            let view = editor.viewport();
            let glyphs = line
                .glyphs
                .iter()
                .filter(|glyph| (start..end).contains(&glyph.start));
            let mut count = 0;
            for glyph in glyphs {
                assert!(glyph.x >= view.offset.x);
                assert!(glyph.x + glyph.w <= view.offset.x + view.size.width + 0.01);
                count += 1;
            }
            assert!(count >= 5);
        });
        assert_eq!(document.cursor_position(), (1, 1));
        assert_eq!(document.revision(), 0);
        document
            .perform(Action::Move(iced::widget::text_editor::Motion::DocumentEnd))
            .unwrap();
        layout(&mut document, 200.0, 140.0, 15.0, Wrapping::None);
        assert_eq!(document.cursor_position(), (2, 1));
        assert_eq!(document.viewport().offset.x, 0.0);
    }
}
