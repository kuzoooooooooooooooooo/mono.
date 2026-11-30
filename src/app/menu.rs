use iced::Task;
use iced::keyboard::{Key, Modifiers, key::Named};

use super::{App, Command, DEFAULT_ZOOM, Message};
use crate::ui::chrome::{TAB_LEFT, tab_extent, tab_strip_width};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    File,
    Edit,
    View,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabAction {
    Close,
    Others,
    Left,
    Right,
    All,
    CopyPath,
    Reveal,
}

impl TabAction {
    pub(super) fn includes(self, index: usize, target: usize) -> bool {
        match self {
            Self::Close => index == target,
            Self::Others => index != target,
            Self::Left => index < target,
            Self::Right => index > target,
            Self::All => true,
            Self::CopyPath | Self::Reveal => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    Category(Category),
    Command(Command),
    Tab(TabAction),
}

#[derive(Debug, Clone, Copy)]
pub enum MenuKey {
    Open,
    Context,
    Next(bool),
    Right,
    Left,
    Enter,
}

#[derive(Debug, Clone, Copy)]
pub enum PopupKind {
    Main {
        category: Option<Category>,
    },
    Tab {
        id: u64,
        x: f32,
        availability: TabAvailability,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct Popup {
    pub kind: PopupKind,
    pub selected: Option<MenuAction>,
    pub keyboard_focus: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct TabAvailability {
    left: bool,
    right: bool,
    has_path: bool,
}

impl TabAvailability {
    pub fn items(self) -> Vec<MenuItem> {
        let item =
            |label, action, enabled| MenuItem::new(label, "", MenuAction::Tab(action), enabled);
        let mut copy_path = item("Copy file path", TabAction::CopyPath, self.has_path);
        copy_path.separator_before = true;
        vec![
            item("Close tab", TabAction::Close, true),
            item(
                "Close other tabs",
                TabAction::Others,
                self.left || self.right,
            ),
            item("Close tabs to the left", TabAction::Left, self.left),
            item("Close tabs to the right", TabAction::Right, self.right),
            item("Close all tabs", TabAction::All, true),
            copy_path,
            item("Reveal in File Explorer", TabAction::Reveal, self.has_path),
        ]
    }
}

pub struct MenuItem {
    pub label: &'static str,
    pub shortcut: &'static str,
    pub action: MenuAction,
    pub enabled: bool,
    pub separator_before: bool,
}

impl MenuItem {
    fn new(label: &'static str, shortcut: &'static str, action: MenuAction, enabled: bool) -> Self {
        Self {
            label,
            shortcut,
            action,
            enabled,
            separator_before: false,
        }
    }
}

pub fn categories() -> [MenuItem; 4] {
    [
        (Category::File, "File"),
        (Category::Edit, "Edit"),
        (Category::View, "View"),
        (Category::Help, "Help"),
    ]
    .map(|(category, label)| MenuItem::new(label, "", MenuAction::Category(category), true))
}

impl App {
    pub fn commands(&self, category: Category) -> Vec<MenuItem> {
        let document = self.document();
        let item = |label, shortcut, command, enabled| {
            MenuItem::new(label, shortcut, MenuAction::Command(command), enabled)
        };
        match category {
            Category::File => vec![
                item("New tab", "Ctrl+N / Ctrl+T", Command::New, true),
                item("Open…", "Ctrl+O", Command::Open, true),
                item("Save", "Ctrl+S", Command::Save, true),
                item("Save As…", "Ctrl+Shift+S", Command::SaveAs, true),
                item("Close tab", "Ctrl+W", Command::CloseTab, true),
                item("Settings…", "", Command::Settings, true),
                item("Close window", "Alt+F4", Command::CloseWindow, true),
            ],
            Category::Edit => {
                let has_selection = document.has_selection();
                vec![
                    item("Undo", "Ctrl+Z", Command::Undo, document.can_undo()),
                    item("Redo", "Ctrl+Y", Command::Redo, document.can_redo()),
                    item("Cut", "Ctrl+X", Command::Cut, has_selection),
                    item("Copy", "Ctrl+C", Command::Copy, has_selection),
                    item("Paste", "Ctrl+V", Command::Paste, true),
                    item("Select all", "Ctrl+A", Command::SelectAll, true),
                    {
                        let mut find = item("Find…", "Ctrl+F", Command::Find, true);
                        find.separator_before = true;
                        find
                    },
                    item(
                        "Find next",
                        "F3",
                        Command::FindNext(false),
                        self.search.results.current.is_some(),
                    ),
                    item(
                        "Find previous",
                        "Shift+F3",
                        Command::FindNext(true),
                        self.search.results.current.is_some(),
                    ),
                    item("Replace…", "Ctrl+H", Command::Replace, true),
                    item("Go to line…", "Ctrl+G", Command::GoToLine, true),
                ]
            }
            Category::View => vec![
                item(
                    if self.wrap {
                        "✓   Word wrap"
                    } else {
                        "     Word wrap"
                    },
                    "",
                    Command::Wrap,
                    true,
                ),
                item("Zoom in", "Ctrl++", Command::ZoomIn, self.zoom < 200),
                item("Zoom out", "Ctrl+−", Command::ZoomOut, self.zoom > 50),
                item(
                    "Reset zoom",
                    "Ctrl+0",
                    Command::ResetZoom,
                    self.zoom != DEFAULT_ZOOM,
                ),
            ],
            Category::Help => vec![item("About mono.notepad", "", Command::About, true)],
        }
    }

    fn tab_availability(&self, id: u64) -> Option<TabAvailability> {
        let index = self.tab_index(id)?;
        Some(TabAvailability {
            left: index > 0,
            right: index + 1 < self.tabs.len(),
            has_path: self.tabs[index].document.path().is_some(),
        })
    }

    pub fn tab_items(&self, id: u64) -> Vec<MenuItem> {
        self.tab_availability(id)
            .map_or_else(Vec::new, TabAvailability::items)
    }

    pub(super) fn tab_popup(&self, id: u64, x: f32) -> Option<Popup> {
        Some(Popup {
            kind: PopupKind::Tab {
                id,
                x,
                availability: self.tab_availability(id)?,
            },
            selected: None,
            keyboard_focus: false,
        })
    }

    pub(super) fn toggle_menu(&mut self, keyboard_focus: bool) -> Task<Message> {
        if matches!(
            self.popup,
            Some(Popup {
                kind: PopupKind::Main { .. },
                ..
            })
        ) {
            return self.command(Command::Dismiss);
        }
        self.popup = Some(Popup {
            kind: PopupKind::Main { category: None },
            selected: Some(MenuAction::Category(Category::File)),
            keyboard_focus,
        });
        Task::none()
    }

    pub(super) fn select_menu_item(
        &mut self,
        action: MenuAction,
        keyboard_focus: bool,
    ) -> Task<Message> {
        if let Some(popup) = &mut self.popup {
            if let (PopupKind::Main { category }, MenuAction::Category(next)) =
                (&mut popup.kind, action)
            {
                *category = Some(next);
            }
            popup.selected = Some(action);
            popup.keyboard_focus = keyboard_focus;
        }
        Task::none()
    }

    pub(super) fn choose_menu(
        &mut self,
        action: MenuAction,
        keyboard_focus: bool,
    ) -> Task<Message> {
        let Some(popup) = self.popup else {
            return Task::none();
        };
        match (popup.kind, action) {
            (PopupKind::Main { .. }, MenuAction::Category(category)) => {
                self.enter_category(category, keyboard_focus)
            }
            (
                PopupKind::Main {
                    category: Some(category),
                },
                MenuAction::Command(command),
            ) if self
                .commands(category)
                .iter()
                .any(|item| item.action == action && item.enabled) =>
            {
                self.command(command)
            }
            (PopupKind::Tab { id, .. }, MenuAction::Tab(action)) => {
                if self
                    .tab_items(id)
                    .iter()
                    .any(|item| item.action == MenuAction::Tab(action) && item.enabled)
                {
                    self.popup = None;
                    return self.tab_action(id, action);
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    pub(super) fn navigate_menu(&mut self, key: MenuKey) -> Task<Message> {
        match key {
            MenuKey::Open => return self.toggle_menu(true),
            MenuKey::Context => {
                let tab_left: f32 = self.tabs[..self.active].iter().map(tab_extent).sum();
                let strip_width = tab_strip_width(&self.tabs, self.size.width);
                let x = TAB_LEFT + (tab_left - self.tab_scroll).clamp(0.0, strip_width);
                self.popup = self.tab_popup(self.tabs[self.active].id, x);
                if let Some(popup) = &mut self.popup {
                    popup.selected = Some(MenuAction::Tab(TabAction::Close));
                    popup.keyboard_focus = true;
                }
                return Task::none();
            }
            _ => {}
        }

        let Some(popup) = self.popup else {
            return Task::none();
        };
        match key {
            MenuKey::Enter => {
                if let Some(action) = popup.selected {
                    return self.choose_menu(action, true);
                }
            }
            MenuKey::Right => {
                if let Some(MenuAction::Category(category)) = popup.selected {
                    return self.enter_category(category, true);
                }
            }
            MenuKey::Left => match popup.kind {
                PopupKind::Main {
                    category: Some(category),
                } => {
                    self.popup = Some(Popup {
                        kind: PopupKind::Main { category: None },
                        selected: Some(MenuAction::Category(category)),
                        keyboard_focus: true,
                    });
                }
                PopupKind::Tab { .. } => return self.command(Command::Dismiss),
                _ => {}
            },
            MenuKey::Next(backward) => {
                let options = match (popup.kind, popup.selected) {
                    (PopupKind::Tab { id, .. }, _) => self.tab_items(id),
                    (
                        PopupKind::Main {
                            category: Some(category),
                        },
                        Some(MenuAction::Command(_)),
                    ) => self.commands(category),
                    (PopupKind::Main { .. }, _) => categories().into(),
                };
                let enabled = options
                    .iter()
                    .filter(|item| item.enabled)
                    .map(|item| item.action)
                    .collect::<Vec<_>>();
                if !enabled.is_empty() {
                    let current = enabled
                        .iter()
                        .position(|action| Some(*action) == popup.selected);
                    let next = match (current, backward) {
                        (Some(index), true) => (index + enabled.len() - 1) % enabled.len(),
                        (Some(index), false) => (index + 1) % enabled.len(),
                        (None, true) => enabled.len() - 1,
                        (None, false) => 0,
                    };
                    return self.select_menu_item(enabled[next], true);
                }
            }
            MenuKey::Open | MenuKey::Context => unreachable!(),
        };
        Task::none()
    }

    fn enter_category(&mut self, category: Category, keyboard_focus: bool) -> Task<Message> {
        let selected = self
            .commands(category)
            .into_iter()
            .find(|item| item.enabled)
            .map(|item| item.action);
        self.popup = Some(Popup {
            kind: PopupKind::Main {
                category: Some(category),
            },
            selected,
            keyboard_focus,
        });
        Task::none()
    }
}

pub fn menu_key(key: &Key, modifiers: Modifiers) -> Option<Message> {
    let key = match key {
        Key::Named(Named::F10) if modifiers.shift() => MenuKey::Context,
        Key::Named(Named::F10) => MenuKey::Open,
        Key::Named(Named::ContextMenu) => MenuKey::Context,
        Key::Named(Named::ArrowUp) => MenuKey::Next(true),
        Key::Named(Named::ArrowDown) => MenuKey::Next(false),
        Key::Named(Named::Tab) => MenuKey::Next(modifiers.shift()),
        Key::Named(Named::ArrowLeft) => MenuKey::Left,
        Key::Named(Named::ArrowRight) => MenuKey::Right,
        Key::Named(Named::Enter | Named::Space) => MenuKey::Enter,
        _ => return None,
    };
    Some(Message::MenuKey(key))
}
