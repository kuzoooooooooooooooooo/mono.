use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::text_editor::{Action, Edit, Motion};
use mono_notepad::editor::{Document, EncodingError};

fn open(text: &[u8]) -> Document {
    Document::from_bytes(PathBuf::from("memo.txt"), text).unwrap()
}

fn edit(doc: &mut Document, action: Action) {
    doc.perform(action).unwrap();
}

#[test]
fn empty_document_starts_clean() {
    let doc = Document::default();
    assert_eq!(doc.title(), "Untitled");
    assert_eq!(doc.path(), None);
    assert_eq!(doc.line_count(), 1);
    assert_eq!(doc.character_count(), 0);
    assert!(!doc.is_dirty());
    assert!(!doc.can_undo());
    assert!(!doc.can_redo());
}

#[test]
fn round_trips_encoding_and_line_endings_byte_for_byte() {
    for input in [
        "",
        "\u{feff}",
        "Привет, мир! 🙂",
        "alpha\nbeta\n",
        "alpha\r\nbeta\r\n",
        "alpha\rbeta\r",
        "\u{feff}а\r\nб\nв\r",
        "\n\r\r\n",
    ] {
        let doc = open(input.as_bytes());
        assert_eq!(doc.bytes(), input.as_bytes());
        assert_eq!(doc.has_bom(), input.starts_with('\u{feff}'));
        assert!(!doc.is_dirty());
    }
}

#[test]
fn rejects_unsupported_encodings_and_nul() {
    for (bytes, expected) in [
        (&b"\xff\xfeA\0"[..], EncodingError::InvalidUtf8),
        (&b"\xfe\xff\0A"[..], EncodingError::InvalidUtf8),
        (&b"\xc3\x28"[..], EncodingError::InvalidUtf8),
        (&b"A\0B\0"[..], EncodingError::NullCharacter),
    ] {
        assert_eq!(
            Document::from_bytes("test.txt".into(), bytes).err(),
            Some(expected)
        );
    }
}

#[test]
fn edits_keep_utf8_bom_and_surviving_mixed_line_endings() {
    let mut doc = open("\u{feff}один\r\nдва\nтри\rчетыре".as_bytes());
    edit(&mut doc, Action::Edit(Edit::Insert('Я')));
    edit(&mut doc, Action::Edit(Edit::Enter));
    assert_eq!(
        doc.bytes(),
        "\u{feff}Я\r\nодин\r\nдва\nтри\rчетыре".as_bytes()
    );

    doc.undo();
    doc.undo();
    assert!(!doc.is_dirty());
    assert_eq!(doc.bytes(), doc.saved_bytes());
    doc.redo();
    doc.redo();
    assert!(doc.is_dirty());
}

#[test]
fn inserting_among_blank_lines_keeps_the_original_separator_order() {
    let mut doc = open(b"first\r\n\n\rmore");
    edit(&mut doc, Action::Move(Motion::DocumentStart));
    edit(&mut doc, Action::Move(Motion::End));
    edit(&mut doc, Action::Edit(Edit::Enter));
    assert_eq!(doc.bytes(), b"first\r\n\r\n\n\rmore");
}

#[test]
fn dirty_state_tracks_the_last_successful_save() {
    let mut doc = open(b"alpha");
    edit(&mut doc, Action::Edit(Edit::Insert('!')));
    assert!(doc.is_dirty());
    let saved_path = PathBuf::from("saved.txt");
    doc.mark_saved(saved_path.clone());
    assert_eq!(doc.path(), Some(saved_path.as_path()));
    assert!(!doc.is_dirty());

    doc.undo();
    assert!(doc.is_dirty());
    doc.redo();
    assert!(!doc.is_dirty());

    doc.undo();
    edit(&mut doc, Action::Edit(Edit::Insert('x')));
    assert!(doc.is_dirty());
    assert!(!doc.can_redo());
}

#[test]
fn new_documents_paste_multiline_unicode_and_report_live_stats() {
    let mut doc = Document::default();
    let input = "Привет\n🌙\r\n";
    edit(&mut doc, Action::Edit(Edit::Paste(Arc::new(input.into()))));
    assert_eq!(doc.bytes(), "Привет\r\n🌙\r\n".as_bytes());
    assert_eq!(doc.line_count(), 3);
    assert_eq!(doc.character_count(), 9);

    doc.undo();
    assert_eq!(doc.character_count(), 0);
    assert!(!doc.is_dirty());
    doc.redo();
    assert_eq!(doc.line_count(), 3);
}

#[test]
fn ignored_edits_and_rejected_paste_do_not_change_the_document() {
    let mut doc = Document::default();
    edit(&mut doc, Action::Edit(Edit::Backspace));
    assert_eq!(
        doc.perform(Action::Edit(Edit::Paste(Arc::new("A\0B".into())))),
        Err(EncodingError::NullCharacter)
    );
    assert_eq!(doc.bytes(), b"");
    assert!(!doc.is_dirty());
    assert!(!doc.can_undo());
}

#[test]
fn cursor_column_counts_unicode_scalars_on_the_logical_line() {
    let mut doc = Document::default();
    assert_eq!(doc.cursor_position(), (1, 1));
    doc.perform(Action::Edit(Edit::Paste(Arc::new("Привет\n中é🙂".into()))))
        .unwrap();
    assert_eq!(doc.cursor_position(), (2, 4));
}
