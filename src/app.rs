mod menu;

pub use menu::*;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::keyboard::{self, Key, Modifiers, key};
use iced::widget::operation::focus;
use iced::widget::text_editor::{Action, Edit};
use iced::{Event, Size, Subscription, Task, clipboard, event, window};

use crate::{editor::Document, platform};

pub const EDITOR_ID: &str = "document-editor";
pub const DEFAULT_ZOOM: u16 = 100;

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
    About,
    NextTab(bool),
    CloseWindow,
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
    ToggleMenu,
    MenuKey(MenuKey),
    MenuHover(MenuAction),
    MenuChoose(MenuAction),
    TabMenu(u64, f32),
    TabScrolled(f32),
    WindowChanged(window::Id, Option<Size>),
    Maximized(bool),
    WindowControl(WindowControl),
    DismissPopup,
    ActivateTab(u64),
    CloseTab(u64),
    Editor(Action),
    Pasted(u64, Option<String>),
    Picked(Option<PathBuf>),
    CloseWindow(window::Id),
    Confirm(Choice),
}

#[derive(Debug, Clone, Copy)]
pub enum WindowControl {
    Drag,
    Resize(window::Direction),
    Minimize,
    Maximize,
    Close,
}

enum CloseTarget {
    Tabs(Vec<u64>),
    Window(window::Id),
}

struct Close {
    target: CloseTarget,
    original: u64,
    dirty: VecDeque<u64>,
}

enum Prompt {
    Unsaved(Close),
    About,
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
    About,
    Error(&'a str),
}

pub struct Tab {
    pub id: u64,
    pub document: Document,
}

pub struct App {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub popup: Option<Popup>,
    pub maximized: bool,
    pub tab_scroll: f32,
    size: Size,
    window: Option<window::Id>,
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
            popup: None,
            maximized: false,
            tab_scroll: 0.0,
            size: Size::new(1000.0, 700.0),
            window: None,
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
            Prompt::About => Some(Notice::About),
            Prompt::Error { message, .. } => Some(Notice::Error(message)),
        }
    }

    pub fn is_blocked(&self) -> bool {
        self.prompt.is_some() || self.picker.is_some()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        event::listen_with(|event, status, id| match event {
            Event::Window(window::Event::Opened { size, .. } | window::Event::Resized(size)) => {
                Some(Message::WindowChanged(id, Some(size)))
            }
            Event::Window(window::Event::Rescaled(_)) => Some(Message::WindowChanged(id, None)),
            Event::Window(window::Event::Unfocused) => Some(Message::DismissPopup),
            Event::Window(window::Event::CloseRequested) => Some(Message::CloseWindow(id)),
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modified_key,
                physical_key,
                modifiers,
                repeat,
                ..
            }) if !repeat && status == event::Status::Ignored => {
                shortcut(&key, &modified_key, physical_key, modifiers)
                    .map(Message::Command)
                    .or_else(|| menu_key(&key, modifiers))
            }
            _ => None,
        })
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowChanged(id, size) => {
                if let Some(size) = size {
                    self.size = size;
                }
                self.window = Some(id);
                return window::is_maximized(id).map(Message::Maximized);
            }
            Message::Maximized(maximized) => {
                self.maximized = maximized;
                return Task::none();
            }
            Message::TabScrolled(x) => {
                self.tab_scroll = x;
                return Task::none();
            }
            _ => {}
        }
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
            Message::ToggleMenu => self.toggle_menu(false),
            Message::MenuKey(key) => self.navigate_menu(key),
            Message::MenuHover(action) => self.select_menu_item(action, false),
            Message::MenuChoose(action) => self.choose_menu(action, false),
            Message::TabMenu(id, x) => {
                if self.tab_index(id).is_some() {
                    self.popup = Some(Popup::tab(id, x));
                }
                Task::none()
            }
            Message::DismissPopup if self.popup.is_some() => self.command(Command::Dismiss),
            Message::WindowControl(control) => self.window_control(control),
            Message::ActivateTab(id) => {
                self.popup = None;
                if let Some(index) = self.tab_index(id) {
                    self.activate(index);
                }
                self.restore_focus()
            }
            Message::CloseTab(id) => self.tab_action(id, TabAction::Close),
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
                self.restore_focus()
            }
            Message::CloseWindow(id) => {
                self.popup = None;
                self.begin_close(CloseTarget::Window(id))
            }
            Message::Picked(_)
            | Message::Confirm(_)
            | Message::Pasted(..)
            | Message::DismissPopup
            | Message::WindowChanged(..)
            | Message::Maximized(_)
            | Message::TabScrolled(_) => Task::none(),
        }
    }

    fn command(&mut self, command: Command) -> Task<Message> {
        let menu_was_open = self.popup.take().is_some();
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
            Command::CloseTab => {
                return self.tab_action(self.tabs[self.active].id, TabAction::Close);
            }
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
                    return clipboard::write(selection).chain(self.restore_focus());
                }
            }
            Command::Paste => {
                let id = self.tabs[self.active].id;
                return clipboard::read()
                    .map(move |text| Message::Pasted(id, text))
                    .chain(self.restore_focus());
            }
            Command::SelectAll => {
                let _ = self.document_mut().perform(Action::SelectAll);
            }
            Command::Wrap => self.wrap = !self.wrap,
            Command::ZoomIn => self.zoom = (self.zoom + 10).min(200),
            Command::ZoomOut => self.zoom = self.zoom.saturating_sub(10).max(50),
            Command::ResetZoom => self.zoom = DEFAULT_ZOOM,
            Command::NextTab(backward) => {
                let count = self.tabs.len();
                let index = if backward {
                    (self.active + count - 1) % count
                } else {
                    (self.active + 1) % count
                };
                self.activate(index);
            }
            Command::CloseWindow => return self.window_control(WindowControl::Close),
            Command::About => {
                self.prompt = Some(Prompt::About);
                return Task::none();
            }
            Command::Dismiss if !menu_was_open => return Task::none(),
            Command::Dismiss => {}
        }
        self.restore_focus()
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
                Ok(()) => self.restore_focus(),
                Err(error) => {
                    self.show_error(format!("Could not open {}", path.display()), error, None)
                }
            },
            (Some(Picker::Save(continue_close)), Some(path)) => {
                self.write_document(&path, continue_close)
            }
            (Some(Picker::Save(Some(intent))), None) => {
                self.prompt = Some(Prompt::Unsaved(intent));
                self.ensure_active_tab_visible()
            }
            _ => self.restore_focus(),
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
                Some(intent) => self.continue_close(intent),
                None => self.restore_focus(),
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

    fn tab_index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    fn window_control(&mut self, control: WindowControl) -> Task<Message> {
        let Some(id) = self.window else {
            return Task::none();
        };
        match control {
            WindowControl::Drag => window::drag(id),
            WindowControl::Resize(direction) => window::drag_resize(id, direction),
            WindowControl::Minimize => window::minimize(id, true),
            WindowControl::Maximize => {
                window::toggle_maximize(id).chain(window::is_maximized(id).map(Message::Maximized))
            }
            WindowControl::Close => {
                self.popup = None;
                self.begin_close(CloseTarget::Window(id))
            }
        }
    }

    fn ensure_active_tab_visible(&self) -> Task<Message> {
        use crate::ui::chrome::{TAB_STRIP, tab_extent, tab_strip_width};
        use iced::widget::{operation::scroll_to, scrollable::AbsoluteOffset};

        let start: f32 = self.tabs[..self.active].iter().map(tab_extent).sum();
        let end = start + tab_extent(&self.tabs[self.active]);
        let width = tab_strip_width(&self.tabs, self.size.width);
        let x = self
            .tab_scroll
            .clamp((end - width).max(0.0), start.max(end - width));
        if (x - self.tab_scroll).abs() > 0.5 {
            scroll_to(
                TAB_STRIP,
                AbsoluteOffset {
                    x: Some(x),
                    y: None,
                },
            )
        } else {
            Task::none()
        }
    }

    fn restore_focus(&self) -> Task<Message> {
        Task::batch([focus(EDITOR_ID), self.ensure_active_tab_visible()])
    }

    fn tab_action(&mut self, id: u64, action: TabAction) -> Task<Message> {
        let Some(index) = self.tab_index(id) else {
            return self.restore_focus();
        };
        match action {
            TabAction::CopyPath | TabAction::Reveal => {
                let Some(path) = self.tabs[index].document.path() else {
                    return self.restore_focus();
                };
                if action == TabAction::CopyPath {
                    return clipboard::write(
                        platform::friendly_path(path).to_string_lossy().into_owned(),
                    )
                    .chain(self.restore_focus());
                }
                if let Err(error) = platform::reveal(path) {
                    return self.show_error("Could not reveal file", error, None);
                }
                self.restore_focus()
            }
            close => {
                let ids = self
                    .tabs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, tab)| close.includes(i, index).then_some(tab.id))
                    .collect::<Vec<_>>();
                if ids.is_empty() {
                    return self.restore_focus();
                }
                self.begin_close(CloseTarget::Tabs(ids))
            }
        }
    }

    fn begin_close(&mut self, target: CloseTarget) -> Task<Message> {
        let dirty = self
            .tabs
            .iter()
            .filter_map(|tab| {
                let targeted = match &target {
                    CloseTarget::Tabs(ids) => ids.contains(&tab.id),
                    CloseTarget::Window(_) => true,
                };
                (targeted && tab.document.is_dirty()).then_some(tab.id)
            })
            .collect();
        self.continue_close(Close {
            target,
            original: self.tabs[self.active].id,
            dirty,
        })
    }

    fn continue_close(&mut self, mut intent: Close) -> Task<Message> {
        if let Some(next) = intent.dirty.pop_front()
            && let Some(index) = self.tab_index(next)
        {
            self.activate(index);
            self.prompt = Some(Prompt::Unsaved(intent));
            return self.ensure_active_tab_visible();
        }

        match intent.target {
            CloseTarget::Window(id) => window::close(id),
            CloseTarget::Tabs(ids) => {
                let old_index = self.tab_index(intent.original).unwrap_or(self.active);
                let surviving_index = self.tabs[..old_index]
                    .iter()
                    .filter(|tab| !ids.contains(&tab.id))
                    .count();
                self.document_mut().invalidate_render_cache();
                self.tabs.retain(|tab| !ids.contains(&tab.id));
                self.active = surviving_index.min(self.tabs.len().saturating_sub(1));
                if self.tabs.is_empty() {
                    self.add_document(Document::default());
                }
                self.restore_focus()
            }
        }
    }

    fn confirm(&mut self, choice: Choice) -> Task<Message> {
        match self.prompt.take() {
            Some(Prompt::Unsaved(intent)) => match choice {
                Choice::Save => self.save_current(false, Some(intent)),
                Choice::Discard => self.continue_close(intent),
                Choice::Cancel => {
                    if let Some(index) = self.tab_index(intent.original) {
                        self.activate(index);
                    }
                    self.restore_focus()
                }
            },
            Some(Prompt::Error {
                resume: Some(intent),
                ..
            }) => {
                self.prompt = Some(Prompt::Unsaved(intent));
                self.ensure_active_tab_visible()
            }
            _ => self.restore_focus(),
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

    if *key == Key::Named(key::Named::Tab) {
        return Some(Command::NextTab(mods.shift()));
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

#[cfg(test)]
mod tab_tests {
    use super::*;

    fn tabs(count: usize) -> App {
        let (mut app, _) = App::boot();
        for _ in 1..count {
            app.add_document(Document::default());
        }
        app
    }

    fn ids(app: &App) -> Vec<u64> {
        app.tabs.iter().map(|tab| tab.id).collect()
    }

    fn edit(app: &mut App, index: usize, character: char) {
        app.activate(index);
        let _ = app.update(Message::Editor(Action::Edit(Edit::Insert(character))));
    }

    fn context(app: &mut App, id: u64, action: TabAction) {
        let _ = app.update(Message::TabMenu(id, 100.0));
        let _ = app.update(Message::MenuChoose(MenuAction::Tab(action)));
    }

    fn resolve(app: &mut App, choice: Choice) {
        let _ = app.update(Message::Confirm(choice));
    }

    #[test]
    fn close_left_and_right_use_the_inactive_clicked_tab() {
        for (action, expected) in [
            (TabAction::Left, vec![1, 2, 3]),
            (TabAction::Right, vec![0, 1]),
        ] {
            let mut app = tabs(4);
            assert_eq!(app.tabs[app.active].id, 3);
            context(&mut app, 1, action);
            assert_eq!(ids(&app), expected);
            assert!(app.notice().is_none());
        }
    }

    #[test]
    fn close_others_keeps_the_clicked_tab_and_its_unsaved_edits() {
        let mut app = tabs(4);
        edit(&mut app, 1, 'b');
        edit(&mut app, 3, 'd');
        context(&mut app, 1, TabAction::Others);
        assert!(matches!(app.notice(), Some(Notice::Unsaved)));
        assert_eq!(ids(&app), [0, 1, 2, 3]);
        resolve(&mut app, Choice::Discard);
        assert_eq!(ids(&app), [1]);
        assert_eq!(app.document().bytes(), b"b");
        assert!(app.document().is_dirty());
    }

    #[test]
    fn close_all_resolves_every_prompt_before_replacing_tabs_with_one_blank() {
        let mut app = tabs(3);
        edit(&mut app, 0, 'a');
        edit(&mut app, 2, 'c');
        context(&mut app, 1, TabAction::All);
        assert_eq!(app.tabs[app.active].id, 0);
        resolve(&mut app, Choice::Discard);
        assert_eq!(app.tabs[app.active].id, 2);
        assert_eq!(ids(&app), [0, 1, 2]);
        assert_eq!(app.tabs[0].document.bytes(), b"a");
        resolve(&mut app, Choice::Discard);
        assert_eq!(ids(&app), [3]);
        assert!(!app.document().is_dirty());
        assert!(app.document().bytes().is_empty());
    }

    #[test]
    fn cancel_after_discard_preserves_all_tabs_and_the_original_selection() {
        let mut app = tabs(4);
        edit(&mut app, 0, 'a');
        edit(&mut app, 2, 'c');
        app.activate(3);
        context(&mut app, 3, TabAction::Left);
        resolve(&mut app, Choice::Discard);
        resolve(&mut app, Choice::Cancel);

        assert_eq!(ids(&app), [0, 1, 2, 3]);
        assert_eq!(app.tabs[app.active].id, 3);
        assert_eq!(app.tabs[0].document.bytes(), b"a");
        assert_eq!(app.tabs[2].document.bytes(), b"c");
        assert!(app.tabs[0].document.is_dirty());
        assert!(app.tabs[2].document.is_dirty());
        assert!(app.notice().is_none());
    }

    #[test]
    fn cancel_after_saving_preserves_tabs_and_keeps_the_saved_baseline() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("notes.txt");
        std::fs::write(&path, b"before").unwrap();
        let mut app = tabs(1);
        app.open(&path).unwrap();
        edit(&mut app, 0, '!');
        app.add_document(Document::default());
        edit(&mut app, 1, 'b');
        let existing = ids(&app);
        context(&mut app, existing[1], TabAction::All);
        resolve(&mut app, Choice::Save);
        assert_eq!(ids(&app), existing);
        assert_eq!(std::fs::read(&path).unwrap(), b"!before");

        resolve(&mut app, Choice::Save);
        assert!(app.picker.is_some());
        let _ = app.update(Message::Picked(None));
        assert!(matches!(app.notice(), Some(Notice::Unsaved)));
        resolve(&mut app, Choice::Cancel);
        assert_eq!(ids(&app), existing);
        assert!(!app.tabs[0].document.is_dirty());
        assert!(app.tabs[1].document.is_dirty());
        assert_eq!(app.tabs[1].document.bytes(), b"b");
    }

    #[test]
    fn unavailable_directions_and_stale_context_ids_leave_tabs_alone() {
        let mut app = tabs(1);
        for action in [
            TabAction::Others,
            TabAction::Left,
            TabAction::Right,
            TabAction::CopyPath,
            TabAction::Reveal,
        ] {
            assert!(
                app.tab_items(0)
                    .iter()
                    .any(|item| item.action == MenuAction::Tab(action) && !item.enabled)
            );
            context(&mut app, 0, action);
        }
        let _ = app.update(Message::DismissPopup);
        context(&mut app, 999, TabAction::All);
        assert_eq!(ids(&app), [0]);
        assert!(app.notice().is_none());
    }

    #[test]
    fn menu_keyboard_skips_disabled_items_and_opens_about() {
        let mut app = tabs(1);
        let _ = app.update(Message::ToggleMenu);
        let _ = app.update(Message::MenuHover(MenuAction::Category(Category::File)));
        assert!(!app.popup.unwrap().keyboard_focus);
        let _ = app.update(Message::DismissPopup);
        let _ = app.update(Message::MenuKey(MenuKey::Open));
        assert!(app.popup.unwrap().keyboard_focus);
        let _ = app.update(Message::MenuKey(MenuKey::Next(false)));
        let _ = app.update(Message::MenuKey(MenuKey::Right));
        assert_eq!(
            app.popup.unwrap().selected,
            Some(MenuAction::Command(Command::Paste))
        );
        let _ = app.update(Message::MenuKey(MenuKey::Left));
        for _ in 0..2 {
            let _ = app.update(Message::MenuKey(MenuKey::Next(false)));
        }
        let _ = app.update(Message::MenuKey(MenuKey::Right));
        let _ = app.update(Message::MenuKey(MenuKey::Enter));
        assert!(matches!(app.notice(), Some(Notice::About)));
    }
}
