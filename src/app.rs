use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::keyboard::{self, Key, Modifiers, key};
use iced::widget::operation::focus;
use iced::widget::text_editor::{Action, Edit};
use iced::{Event, Subscription, Task, clipboard, event, window};

use crate::{editor::Document, platform};

pub const EDITOR_ID: &str = "document-editor";
pub const DEFAULT_ZOOM: u16 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    File,
    Edit,
    View,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
    CloseTab,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Wrap,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    Dismiss,
}

#[derive(Debug, Clone, Copy)]
pub enum Choice {
    Save,
    Discard,
    Cancel,
}

#[derive(Debug, Clone)]
pub enum Message {
    Command(Command),
    ToggleMenu(Menu),
    ActivateTab(u64),
    CloseTab(u64),
    Editor(Action),
    Pasted(u64, Option<String>),
    Picked(Option<PathBuf>),
    CloseWindow(window::Id),
    Confirm(Choice),
}

enum Close {
    Tab,
    Window { id: window::Id, discarded: Vec<u64> },
}

enum Prompt {
    Unsaved(Close),
    Error {
        message: String,
        resume: Option<Close>,
    },
}

enum Picker {
    Open,
    Save(Option<Close>),
}

pub enum Notice<'a> {
    Unsaved,
    Error(&'a str),
}

pub struct Tab {
    pub id: u64,
    pub document: Document,
}

pub struct App {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub menu: Option<Menu>,
    pub wrap: bool,
    pub zoom: u16,
    next_id: u64,
    prompt: Option<Prompt>,
    picker: Option<Picker>,
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let mut app = Self {
            tabs: Vec::new(),
            active: 0,
            menu: None,
            wrap: true,
            zoom: DEFAULT_ZOOM,
            next_id: 0,
            prompt: None,
            picker: None,
        };
        app.add_document(Document::default());
        (app, focus(EDITOR_ID))
    }

    pub fn document(&self) -> &Document {
        &self.tabs[self.active].document
    }

    fn document_mut(&mut self) -> &mut Document {
        &mut self.tabs[self.active].document
    }

    pub fn notice(&self) -> Option<Notice<'_>> {
        match self.prompt.as_ref()? {
            Prompt::Unsaved(_) => Some(Notice::Unsaved),
            Prompt::Error { message, .. } => Some(Notice::Error(message)),
        }
    }

    pub fn is_blocked(&self) -> bool {
        self.prompt.is_some() || self.picker.is_some()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        event::listen_with(|event, status, id| match event {
            Event::Window(window::Event::CloseRequested) => Some(Message::CloseWindow(id)),
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modified_key,
                physical_key,
                modifiers,
                repeat,
                ..
            }) if !repeat && status == event::Status::Ignored => {
                shortcut(&key, &modified_key, physical_key, modifiers).map(Message::Command)
            }
            _ => None,
        })
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        if self.picker.is_some() {
            return match message {
                Message::Picked(path) => self.picked(path),
                _ => Task::none(),
            };
        }
        if self.prompt.is_some() {
            return match message {
                Message::Confirm(choice) => self.confirm(choice),
                Message::Command(Command::Dismiss) => self.confirm(Choice::Cancel),
                _ => Task::none(),
            };
        }

        match message {
            Message::Command(command) => self.command(command),
            Message::ToggleMenu(menu) => {
                self.menu = if self.menu == Some(menu) {
                    None
                } else {
                    Some(menu)
                };
                Task::none()
            }
            Message::ActivateTab(id) => {
                if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
                    self.activate(index);
                }
                focus(EDITOR_ID)
            }
            Message::CloseTab(id) => self.close_tab(id),
            Message::Editor(action) => {
                if let Err(error) = self.document_mut().perform(action) {
                    return self.show_error("Could not edit document", error, None);
                }
                Task::none()
            }
            Message::Pasted(id, Some(text)) if self.tabs[self.active].id == id => {
                if let Err(error) = self
                    .document_mut()
                    .perform(Action::Edit(Edit::Paste(Arc::new(text))))
                {
                    return self.show_error("Could not paste text", error, None);
                }
                focus(EDITOR_ID)
            }
            Message::CloseWindow(id) => {
                self.menu = None;
                self.check_window_close(id, Vec::new())
            }
            Message::Picked(_) | Message::Confirm(_) | Message::Pasted(..) => Task::none(),
        }
    }

    fn command(&mut self, command: Command) -> Task<Message> {
        let menu_was_open = self.menu.take().is_some();
        match command {
            Command::New => self.add_document(Document::default()),
            Command::Open => {
                self.picker = Some(Picker::Open);
                return window::latest().then(|id| match id {
                    Some(id) => window::run(id, platform::pick_file).map(Message::Picked),
                    None => Task::done(Message::Picked(None)),
                });
            }
            Command::Save | Command::SaveAs => {
                return self.save_current(command == Command::SaveAs, None);
            }
            Command::CloseTab => return self.close_tab(self.tabs[self.active].id),
            Command::Undo => self.document_mut().undo(),
            Command::Redo => self.document_mut().redo(),
            Command::Copy | Command::Cut => {
                let selection = self.document().content().selection();
                if let Some(selection) = selection.filter(|text| !text.is_empty()) {
                    if command == Command::Cut
                        && let Err(error) = self.document_mut().perform(Action::Edit(Edit::Delete))
                    {
                        return self.show_error("Could not cut text", error, None);
                    }
                    return clipboard::write(selection).chain(focus(EDITOR_ID));
                }
            }
            Command::Paste => {
                let id = self.tabs[self.active].id;
                return clipboard::read()
                    .map(move |text| Message::Pasted(id, text))
                    .chain(focus(EDITOR_ID));
            }
            Command::SelectAll => {
                let _ = self.document_mut().perform(Action::SelectAll);
            }
            Command::Wrap => self.wrap = !self.wrap,
            Command::ZoomIn => self.zoom = (self.zoom + 10).min(200),
            Command::ZoomOut => self.zoom = self.zoom.saturating_sub(10).max(50),
            Command::ResetZoom => self.zoom = DEFAULT_ZOOM,
            Command::Dismiss if !menu_was_open => return Task::none(),
            Command::Dismiss => {}
        }
        focus(EDITOR_ID)
    }

    fn add_document(&mut self, document: Document) {
        self.tabs.push(Tab {
            id: self.next_id,
            document,
        });
        self.next_id += 1;
        self.activate(self.tabs.len() - 1);
    }

    fn activate(&mut self, index: usize) {
        if index != self.active {
            self.document_mut().invalidate_render_cache();
            self.active = index;
        }
    }

    fn picked(&mut self, path: Option<PathBuf>) -> Task<Message> {
        match (self.picker.take(), path) {
            (Some(Picker::Open), Some(path)) => match self.open(&path) {
                Ok(()) => focus(EDITOR_ID),
                Err(error) => {
                    self.show_error(format!("Could not open {}", path.display()), error, None)
                }
            },
            (Some(Picker::Save(continue_close)), Some(path)) => {
                self.write_document(&path, continue_close)
            }
            (Some(Picker::Save(Some(intent))), None) => {
                self.prompt = Some(Prompt::Unsaved(intent));
                Task::none()
            }
            _ => focus(EDITOR_ID),
        }
    }

    fn open(&mut self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let path = platform::open_path(path)?;
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.document.path() == Some(&path))
        {
            self.activate(index);
            return Ok(());
        }

        let document = Document::from_bytes(path.clone(), &platform::read(&path)?)?;
        let active = self.document();
        if active.path().is_none() && !active.is_dirty() && !active.can_undo() && !active.can_redo()
        {
            self.tabs[self.active] = Tab {
                id: self.next_id,
                document,
            };
            self.next_id += 1;
        } else {
            self.add_document(document);
        }
        Ok(())
    }

    fn save_current(&mut self, save_as: bool, continue_close: Option<Close>) -> Task<Message> {
        let current = self.document().path().map(Path::to_path_buf);
        if !save_as && let Some(path) = &current {
            return self.write_document(path, continue_close);
        }

        self.picker = Some(Picker::Save(continue_close));
        window::latest().then(move |id| match id {
            Some(id) => {
                let current = current.clone();
                window::run(id, move |window| {
                    platform::pick_save_path(window, current.as_deref())
                })
                .map(Message::Picked)
            }
            None => Task::done(Message::Picked(None)),
        })
    }

    fn write_document(&mut self, path: &Path, continue_close: Option<Close>) -> Task<Message> {
        match self.write(path) {
            Ok(()) => match continue_close {
                Some(intent) => self.finish_close(intent),
                None => focus(EDITOR_ID),
            },
            Err(error) => self.show_error(
                format!("Could not save {}", path.display()),
                error,
                continue_close,
            ),
        }
    }

    fn write(&mut self, path: &Path) -> std::io::Result<()> {
        let is_current_path = self.document().path() == Some(path);
        let path = platform::save_path(path)?;
        if is_current_path && self.document().path() != Some(&path) {
            return Err(std::io::Error::other(
                "The file path changed on disk. Use Save As.",
            ));
        }
        if self
            .tabs
            .iter()
            .enumerate()
            .any(|(index, tab)| index != self.active && tab.document.path() == Some(&path))
        {
            return Err(std::io::Error::other(
                "This file is already open in another tab.",
            ));
        }

        let document = self.document_mut();
        let expected = if document.path() == Some(&path) {
            Some(document.saved_bytes())
        } else if path.try_exists()? {
            // Only the Save As picker can supply a different path, and it asks
            // for confirmation before returning an existing destination.
            Some(platform::read(&path)?)
        } else {
            None
        };
        platform::save(&path, &document.bytes(), expected.as_deref())?;
        document.mark_saved(path);
        Ok(())
    }

    fn close_tab(&mut self, id: u64) -> Task<Message> {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return Task::none();
        };

        if self.tabs[index].document.is_dirty() {
            self.activate(index);
            self.prompt = Some(Prompt::Unsaved(Close::Tab));
            Task::none()
        } else {
            self.remove_tab(index);
            focus(EDITOR_ID)
        }
    }

    fn remove_tab(&mut self, index: usize) {
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.add_document(Document::default());
        } else if index < self.active {
            self.active -= 1;
        } else {
            self.active = self.active.min(self.tabs.len() - 1);
        }
    }

    fn check_window_close(&mut self, id: window::Id, discarded: Vec<u64>) -> Task<Message> {
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.document.is_dirty() && !discarded.contains(&tab.id))
        {
            self.activate(index);
            self.prompt = Some(Prompt::Unsaved(Close::Window { id, discarded }));
            Task::none()
        } else {
            window::close(id)
        }
    }

    fn confirm(&mut self, choice: Choice) -> Task<Message> {
        match self.prompt.take() {
            Some(Prompt::Unsaved(intent)) => match choice {
                Choice::Save => self.save_current(false, Some(intent)),
                Choice::Discard => self.finish_close(intent),
                Choice::Cancel => focus(EDITOR_ID),
            },
            Some(Prompt::Error {
                resume: Some(intent),
                ..
            }) => {
                self.prompt = Some(Prompt::Unsaved(intent));
                Task::none()
            }
            _ => focus(EDITOR_ID),
        }
    }

    fn finish_close(&mut self, intent: Close) -> Task<Message> {
        match intent {
            Close::Tab => {
                self.remove_tab(self.active);
                focus(EDITOR_ID)
            }
            Close::Window { id, mut discarded } => {
                if self.document().is_dirty() {
                    discarded.push(self.tabs[self.active].id);
                }
                self.check_window_close(id, discarded)
            }
        }
    }

    fn show_error(
        &mut self,
        summary: impl std::fmt::Display,
        error: impl std::fmt::Display,
        resume: Option<Close>,
    ) -> Task<Message> {
        self.prompt = Some(Prompt::Error {
            message: format!("{summary}\n\n{error}"),
            resume,
        });
        Task::none()
    }
}

pub fn shortcut(
    key: &Key,
    modified: &Key,
    physical: key::Physical,
    mods: Modifiers,
) -> Option<Command> {
    if *key == Key::Named(key::Named::Escape) {
        return Some(Command::Dismiss);
    }
    if !mods.control() || mods.alt() || mods.logo() {
        return None;
    }

    match (key.to_latin(physical), mods.shift()) {
        (Some('n' | 't'), false) => Some(Command::New),
        (Some('o'), false) => Some(Command::Open),
        (Some('s'), false) => Some(Command::Save),
        (Some('s'), true) => Some(Command::SaveAs),
        (Some('w'), false) => Some(Command::CloseTab),
        (Some('z'), false) => Some(Command::Undo),
        (Some('y'), false) | (Some('z'), true) => Some(Command::Redo),
        (Some('a'), false) => Some(Command::SelectAll),
        (Some('c'), false) => Some(Command::Copy),
        (Some('x'), false) => Some(Command::Cut),
        (Some('v'), false) => Some(Command::Paste),
        _ => match (key.as_ref(), modified.as_ref(), physical) {
            (_, Key::Character("+" | "="), _)
            | (_, _, key::Physical::Code(key::Code::NumpadAdd)) => Some(Command::ZoomIn),
            (Key::Character("-"), _, _)
            | (_, _, key::Physical::Code(key::Code::NumpadSubtract)) => Some(Command::ZoomOut),
            (Key::Character("0"), _, _) => Some(Command::ResetZoom),
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insert(app: &mut App, character: char) {
        let _ = app.update(Message::Editor(Action::Edit(Edit::Insert(character))));
    }

    #[test]
    fn closing_a_dirty_tab_requires_an_explicit_choice() {
        let (mut app, _) = App::boot();
        insert(&mut app, 'a');
        let id = app.tabs[0].id;
        let _ = app.update(Message::CloseTab(id));
        assert!(matches!(app.notice(), Some(Notice::Unsaved)));

        let _ = app.update(Message::Confirm(Choice::Cancel));
        assert_eq!(app.tabs[0].id, id);
        assert_eq!(app.document().bytes(), b"a");

        let _ = app.update(Message::CloseTab(id));
        let _ = app.update(Message::Confirm(Choice::Discard));
        assert_ne!(app.tabs[0].id, id);
        assert!(app.document().bytes().is_empty());
    }

    #[test]
    fn canceling_window_close_keeps_all_dirty_documents() {
        let (mut app, _) = App::boot();
        insert(&mut app, 'a');
        let _ = app.update(Message::Command(Command::New));
        insert(&mut app, 'b');

        let _ = app.update(Message::CloseWindow(window::Id::unique()));
        assert_eq!(app.document().bytes(), b"a");
        let _ = app.update(Message::Confirm(Choice::Discard));
        assert_eq!(app.document().bytes(), b"b");
        let _ = app.update(Message::Confirm(Choice::Cancel));

        assert!(app.notice().is_none());
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.tabs[0].document.bytes(), b"a");
        assert_eq!(app.tabs[1].document.bytes(), b"b");
        assert!(app.tabs.iter().all(|tab| tab.document.is_dirty()));
    }

    #[test]
    fn saving_then_closing_keeps_the_new_bytes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("memo.txt");
        std::fs::write(&path, b"before").unwrap();
        let (mut app, _) = App::boot();
        app.open(&path).unwrap();
        insert(&mut app, 'x');
        let _ = app.update(Message::CloseTab(app.tabs[0].id));
        let _ = app.update(Message::Confirm(Choice::Save));
        assert!(app.notice().is_none());
        assert!(app.document().path().is_none());
        assert_eq!(std::fs::read(path).unwrap(), b"xbefore");
    }

    #[cfg(unix)]
    #[test]
    fn save_refuses_a_file_path_redirected_after_open() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("memo.txt");
        let other = directory.path().join("other.txt");
        std::fs::write(&path, b"before").unwrap();
        std::fs::write(&other, b"keep").unwrap();
        let (mut app, _) = App::boot();
        app.open(&path).unwrap();
        insert(&mut app, 'x');

        std::fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(&other, &path).unwrap();
        let _ = app.update(Message::Command(Command::Save));

        assert!(matches!(app.notice(), Some(Notice::Error(_))));
        assert!(app.document().is_dirty());
        assert_eq!(std::fs::read(other).unwrap(), b"keep");
    }
}
