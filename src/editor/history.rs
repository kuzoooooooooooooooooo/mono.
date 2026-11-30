use std::{ops::Range, sync::Arc};

use iced::widget::text_editor::Cursor;

use super::encoding::{Buffer, Ending, Endings};

const DELTA_BYTES: usize = 256 * 1024;
const DELTA_LINES: usize = 128;

pub(super) struct History {
    pub(super) before_cursor: Cursor,
    pub(super) after_cursor: Cursor,
    change: Change,
}

enum Change {
    Delta {
        text: Splice<String>,
        endings: Option<Splice<Vec<Ending>>>,
    },
    Snapshot {
        before: Buffer,
        after: Buffer,
    },
}

struct Splice<T> {
    start: usize,
    before: T,
    after: T,
}

impl<T> Splice<T> {
    fn parts(&self, undo: bool) -> (&T, &T) {
        if undo {
            (&self.after, &self.before)
        } else {
            (&self.before, &self.after)
        }
    }
}

impl History {
    pub(super) fn new(
        before: Buffer,
        after: &Buffer,
        before_cursor: Cursor,
        after_cursor: Cursor,
    ) -> Self {
        let (start, old_end, new_end) = text_difference(&before.text, &after.text);
        let removed = &before.text[start..old_end];
        let added = &after.text[start..new_end];
        let change = if removed.len() + added.len() > DELTA_BYTES
            || memchr::memchr_iter(b'\n', removed.as_bytes())
                .chain(memchr::memchr_iter(b'\n', added.as_bytes()))
                .nth(DELTA_LINES)
                .is_some()
        {
            Change::Snapshot {
                before,
                after: after.clone(),
            }
        } else {
            let endings = ending_difference(&before.endings, &after.endings);
            Change::Delta {
                text: Splice {
                    start,
                    before: removed.into(),
                    after: added.into(),
                },
                endings,
            }
        };
        Self {
            before_cursor,
            after_cursor,
            change,
        }
    }

    pub(super) fn native_edit(&self, undo: bool) -> Option<(Range<usize>, &str)> {
        let Change::Delta { text, .. } = &self.change else {
            return None;
        };
        let (removed, inserted) = text.parts(undo);
        Some((text.start..text.start + removed.len(), inserted))
    }

    pub(super) fn apply(&self, current: &Buffer, undo: bool) -> Buffer {
        match &self.change {
            Change::Snapshot { before, after } => {
                if undo {
                    before.clone()
                } else {
                    after.clone()
                }
            }
            Change::Delta { text, endings } => {
                let (removed, inserted) = text.parts(undo);
                let mut new_text =
                    String::with_capacity(current.text.len() - removed.len() + inserted.len());
                new_text.push_str(&current.text[..text.start]);
                new_text.push_str(inserted);
                new_text.push_str(&current.text[text.start + removed.len()..]);
                let endings = endings.as_ref().map_or_else(
                    || current.endings.clone(),
                    |endings| {
                        let (removed, inserted) = endings.parts(undo);
                        current
                            .endings
                            .splice(endings.start, removed.len(), inserted)
                    },
                );
                Buffer {
                    text: Arc::new(new_text),
                    endings,
                }
            }
        }
    }

    pub(super) fn byte_size(&self) -> usize {
        match &self.change {
            Change::Snapshot { before, after } => {
                before.byte_size().saturating_add(after.byte_size())
            }
            Change::Delta { text, endings } => {
                text.before.len()
                    + text.after.len()
                    + endings
                        .as_ref()
                        .map_or(0, |endings| endings.before.len() + endings.after.len())
            }
        }
    }
}

fn text_difference(before: &str, after: &str) -> (usize, usize, usize) {
    let mut start = before
        .bytes()
        .zip(after.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !before.is_char_boundary(start) || !after.is_char_boundary(start) {
        start -= 1;
    }
    let mut tail = before[start..]
        .bytes()
        .rev()
        .zip(after[start..].bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !before.is_char_boundary(before.len() - tail)
        || !after.is_char_boundary(after.len() - tail)
    {
        tail -= 1;
    }
    (start, before.len() - tail, after.len() - tail)
}

fn ending_difference(before: &Endings, after: &Endings) -> Option<Splice<Vec<Ending>>> {
    if before == after {
        return None;
    }
    let start = before
        .iter(0..before.len())
        .zip(after.iter(0..after.len()))
        .take_while(|(a, b)| a == b)
        .count();
    let tail = before
        .iter(start..before.len())
        .rev()
        .zip(after.iter(start..after.len()).rev())
        .take_while(|(a, b)| a == b)
        .count();
    Some(Splice {
        start,
        before: before.iter(start..before.len() - tail).collect(),
        after: after.iter(start..after.len() - tail).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::text_editor::Position;

    #[test]
    fn single_unicode_edit_in_large_document_stores_only_the_delta() {
        let bulk = "hello world\n".repeat(400_000);
        let before = Buffer::parse(&(bulk.clone() + "é"));
        let after = Buffer::parse(&(bulk + "ê"));
        let cursor = Cursor {
            position: Position { line: 0, column: 0 },
            selection: None,
        };
        let change = History::new(before.clone(), &after, cursor, cursor);
        assert_eq!(change.byte_size(), "éê".len());
        assert_eq!(change.apply(&before, false).text, after.text);
        assert_eq!(change.apply(&after, true).text, before.text);
    }
}
