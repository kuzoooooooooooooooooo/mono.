use iced::Task;
use iced::widget::operation::{focus, select_all};

use crate::editor::search::{Options, Results};

use super::{App, EDITOR_ID, Message, Prompt};

pub const FIND_INPUT: &str = "find-query";
pub const GOTO_INPUT: &str = "goto-line";

#[derive(Debug, Clone)]
pub enum SearchMessage {
    Query(String),
    Replacement(String),
    Expand,
    MatchCase,
    WholeWord,
    Step(bool),
    Apply(bool),
    Close,
    Line(String),
    Go,
}

#[derive(Default)]
pub struct Search {
    pub visible: bool,
    pub expanded: bool,
    pub query: String,
    pub replacement: String,
    pub options: Options,
    pub results: Results,
    pub line: String,
    key: Option<(u64, u64)>,
}

impl App {
    pub(super) fn show_find(&mut self, replace: bool) -> Task<Message> {
        if !self.search.visible {
            if let Some(query) = self.document().selected_query().map(str::to_owned) {
                self.search.query = query;
            }
            self.search.visible = true;
            self.recompute_matches();
            self.reveal_match();
        }
        self.search.expanded |= replace;
        focus(FIND_INPUT).chain(select_all(FIND_INPUT))
    }

    pub(super) fn show_goto(&mut self) -> Task<Message> {
        self.search.line = self.document().cursor_position().0.to_string();
        self.prompt = Some(Prompt::GoToLine);
        focus(GOTO_INPUT).chain(select_all(GOTO_INPUT))
    }

    pub(super) fn sync_search(&mut self) {
        if !self.search.visible {
            return;
        }
        let tab = &self.tabs[self.active];
        if self.search.key != Some((tab.id, tab.document.revision())) {
            self.recompute_matches();
        }
    }

    fn recompute_matches(&mut self) {
        let tab = &self.tabs[self.active];
        let document = &tab.document;
        let key = (tab.id, document.revision());
        let search = &mut self.search;
        if search.key != Some(key) {
            search.results.clear();
            search.key = Some(key);
        }
        search.results.update(
            document.text(),
            &search.query,
            search.options,
            document.cursor_offset(),
        );
    }

    fn reveal_match(&mut self) {
        if let Some(range) = self.search.results.active() {
            self.document_mut().reveal(range);
        }
    }

    pub(super) fn find_step(&mut self, backward: bool) -> Task<Message> {
        if !self.search.visible {
            return self.show_find(false);
        }
        self.sync_search();
        self.search.results.step(backward);
        self.reveal_match();
        Task::none()
    }

    pub(super) fn search_message(&mut self, message: SearchMessage) -> Task<Message> {
        match message {
            SearchMessage::Line(value) => self.search.line = value,
            SearchMessage::Go => {
                let line = self.search.line.clone();
                if self.document_mut().goto_line(&line) {
                    self.prompt = None;
                    return focus(EDITOR_ID);
                }
            }
            SearchMessage::Close => {
                self.search.visible = false;
                self.search.results.clear();
                self.search.key = None;
                return focus(EDITOR_ID);
            }
            SearchMessage::Expand => self.search.expanded = !self.search.expanded,
            SearchMessage::Replacement(value) => self.search.replacement = value,
            SearchMessage::Step(backward) => return self.find_step(backward),
            SearchMessage::Apply(all) => {
                self.sync_search();
                let tab = &mut self.tabs[self.active];
                let result = if all {
                    tab.document
                        .replace(self.search.results.ranges.iter(), &self.search.replacement)
                } else {
                    tab.document
                        .replace(self.search.results.active(), &self.search.replacement)
                };
                match result {
                    Ok(true) => self.recompute_matches(),
                    Ok(false) if !all => return self.find_step(false),
                    Ok(false) => {}
                    Err(error) => return self.show_error("Could not replace text", error, None),
                }
            }
            SearchMessage::Query(value) => {
                self.search.query = value;
                self.recompute_matches();
                self.reveal_match();
            }
            SearchMessage::MatchCase | SearchMessage::WholeWord => {
                if matches!(message, SearchMessage::MatchCase) {
                    self.search.options.case_sensitive = !self.search.options.case_sensitive;
                } else {
                    self.search.options.whole_word = !self.search.options.whole_word;
                }
                self.recompute_matches();
                self.reveal_match();
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Command;
    use crate::editor::Document;
    use iced::widget::text_editor::{Action, Edit, Motion};

    fn message(app: &mut App, message: SearchMessage) {
        let _ = app.update(Message::Search(message));
    }

    #[test]
    fn query_cache_tracks_tab_and_edit_revision_and_ignores_selection() {
        let (mut app, _) = App::boot();
        app.add_document(Document::from_bytes("ab.txt".into(), b"a-a").unwrap());
        let first = app.tabs[app.active].id;
        let _ = app.update(Message::Command(Command::Find));
        message(&mut app, SearchMessage::Query("a".into()));
        assert_eq!(
            app.search.results.ranges.iter().collect::<Vec<_>>(),
            [0..1, 2..3]
        );
        message(&mut app, SearchMessage::Step(false));
        let cached = app.search.results.ranges.allocation();
        let _ = app.update(Message::Editor(Action::Select(Motion::Right)));
        let _ = app.update(Message::EditorSelectionChanged);
        assert_eq!(app.search.results.ranges.allocation(), cached);
        assert_eq!(app.search.results.current, Some(1));
        assert!(!app.document().can_undo());

        let _ = app.update(Message::Editor(Action::Edit(Edit::Insert('x'))));
        assert_eq!(app.document().text(), "x-a");
        assert_eq!(
            app.search.results.ranges.iter().collect::<Vec<_>>(),
            std::slice::from_ref(&(2..3))
        );
        app.add_document(Document::from_bytes("other.txt".into(), "🙂a".as_bytes()).unwrap());
        app.sync_search();
        assert_eq!(
            app.search.results.ranges.iter().collect::<Vec<_>>(),
            std::slice::from_ref(&(4..5))
        );
        let _ = app.update(Message::ActivateTab(first));
        assert_eq!(
            app.search.results.ranges.iter().collect::<Vec<_>>(),
            std::slice::from_ref(&(2..3))
        );
    }

    #[test]
    fn replace_current_refreshes_offsets_and_preserves_the_other_occurrence() {
        let (mut app, _) = App::boot();
        app.add_document(
            Document::from_bytes("letters.txt".into(), "🙂 Кіт КІТ".as_bytes()).unwrap(),
        );
        let _ = app.update(Message::Command(Command::Replace));
        message(&mut app, SearchMessage::Query("кіт".into()));
        message(&mut app, SearchMessage::Replacement("cat".into()));
        message(&mut app, SearchMessage::Apply(false));
        assert_eq!(app.document().text(), "🙂 cat КІТ");
        assert_eq!(
            app.search.results.ranges.iter().collect::<Vec<_>>(),
            std::slice::from_ref(&(9..15))
        );
        let _ = app.update(Message::Command(Command::Undo));
        assert_eq!(
            app.search.results.ranges.iter().collect::<Vec<_>>(),
            [5..11, 12..18]
        );
        assert!(!app.document().is_dirty());
    }
}
