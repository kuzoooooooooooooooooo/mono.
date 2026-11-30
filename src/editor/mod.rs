mod encoding;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::widget::text_editor::{Action, Content, Cursor, Edit, Position};

pub use encoding::EncodingError;
use encoding::{Buffer, Ending};

const HISTORY_STEPS: usize = 100;
const HISTORY_BYTES: usize = 4 * 1024 * 1024;

pub struct Document {
    content: Content,
    buffer: Buffer,
    saved: Buffer,
    path: Option<PathBuf>,
    has_bom: bool,
    preferred_ending: Ending,
    characters: usize,
    longest_line: usize,
    dirty: bool,
    undo: VecDeque<Snapshot>,
    redo: VecDeque<Snapshot>,
}

struct Snapshot {
    buffer: Buffer,
    cursor: Cursor,
}

impl Default for Document {
    fn default() -> Self {
        Self::new(Buffer::parse(""), false, None)
    }
}

impl Document {
    pub fn from_bytes(path: PathBuf, bytes: &[u8]) -> Result<Self, EncodingError> {
        let (buffer, has_bom) = Buffer::decode(bytes)?;
        Ok(Self::new(buffer, has_bom, Some(path)))
    }

    fn new(buffer: Buffer, has_bom: bool, path: Option<PathBuf>) -> Self {
        Self {
            content: Content::with_text(&buffer.text),
            saved: buffer.clone(),
            preferred_ending: buffer.preferred_ending(),
            characters: buffer.text.chars().count(),
            longest_line: longest_line(&buffer.text),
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

    pub(crate) fn invalidate_render_cache(&mut self) {
        // Tiny Skia can treat two live Iced 0.14 editor buffers with the
        // same dimensions and font as equal. A zero scroll expires the old
        // buffer's rendering reference while preserving its text and view.
        self.content.perform(Action::Scroll { lines: 0 });
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn cursor_position(&self) -> (usize, usize) {
        let cursor = self.content.cursor().position;
        let column = self.content.line(cursor.line).map_or(0, |line| {
            line.text
                .char_indices()
                .take_while(|(offset, _)| *offset < cursor.column)
                .count()
        });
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

    pub fn longest_line(&self) -> usize {
        self.longest_line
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
        self.dirty = false;
    }

    pub fn perform(&mut self, action: Action) -> Result<(), EncodingError> {
        let action = match action {
            Action::Edit(Edit::Insert('\0')) => return Err(EncodingError::NullCharacter),
            Action::Edit(Edit::Paste(text)) if text.contains('\0') => {
                return Err(EncodingError::NullCharacter);
            }
            Action::Edit(Edit::Paste(text)) if text.contains('\r') => {
                Action::Edit(Edit::Paste(Arc::new(Buffer::parse(&text).text)))
            }
            action => action,
        };
        if !action.is_edit() {
            self.content.perform(action);
            return Ok(());
        }

        let cursor = self.content.cursor();
        self.content.perform(action);
        let text = self.content.text();
        if text != self.buffer.text {
            let caret = byte_offset(&text, self.content.cursor().position);
            let new = self.buffer.edited(text, caret, self.preferred_ending);
            let buffer = std::mem::replace(&mut self.buffer, new);
            push_history(&mut self.undo, Snapshot { buffer, cursor });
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
        if let Some(snapshot) = self.undo.pop_back() {
            let previous = self.restore(snapshot);
            push_history(&mut self.redo, previous);
        }
    }

    pub fn redo(&mut self) {
        if let Some(snapshot) = self.redo.pop_back() {
            let previous = self.restore(snapshot);
            push_history(&mut self.undo, previous);
        }
    }

    fn restore(&mut self, snapshot: Snapshot) -> Snapshot {
        let cursor = self.content.cursor();
        self.content = Content::with_text(&snapshot.buffer.text);
        self.content.move_to(snapshot.cursor);
        let buffer = std::mem::replace(&mut self.buffer, snapshot.buffer);
        self.refresh_stats();
        Snapshot { buffer, cursor }
    }

    fn refresh_stats(&mut self) {
        self.characters = self.buffer.text.chars().count();
        self.longest_line = longest_line(&self.buffer.text);
        self.dirty = self.buffer != self.saved;
    }
}

fn longest_line(text: &str) -> usize {
    text.split('\n')
        .map(|line| {
            // Allow room for tab stops and wide glyphs in the unwrapped view.
            line.chars()
                .map(|ch| match ch {
                    '\t' => 8,
                    ch if ch.len_utf8() <= 2 => 1,
                    _ => 2,
                })
                .sum()
        })
        .max()
        .unwrap_or_default()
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

fn push_history(history: &mut VecDeque<Snapshot>, snapshot: Snapshot) {
    history.push_back(snapshot);
    let mut bytes: usize = history.iter().map(|state| state.buffer.byte_size()).sum();
    while history.len() > 1 && (history.len() > HISTORY_STEPS || bytes > HISTORY_BYTES) {
        if let Some(state) = history.pop_front() {
            bytes -= state.buffer.byte_size();
        }
    }
}
