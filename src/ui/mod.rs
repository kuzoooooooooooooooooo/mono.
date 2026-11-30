use iced::widget::text_editor::{self, Binding};
use iced::widget::{
    Space, button, column, container, mouse_area, opaque, responsive, row, scrollable, stack, text,
    tooltip,
};
use iced::{Alignment, Color, Element, Fill, Length, Padding};

use crate::app::{App, Choice, Command, DEFAULT_ZOOM, EDITOR_ID, Menu, Message, Notice, shortcut};
use crate::theme;

const MENU_HEIGHT: f32 = 36.0;

pub fn view(app: &App) -> Element<'_, Message> {
    let base = column![
        menu_bar(app),
        tabs(app),
        divider(),
        editor_area(app),
        divider(),
        status(app)
    ];
    if let Some(notice) = app.notice() {
        stack![base, prompt(app, notice)].into()
    } else if let Some(menu) = app.menu {
        let backdrop = column![
            Space::new().height(MENU_HEIGHT),
            mouse_area(Space::new().width(Fill).height(Fill))
                .on_press(Message::Command(Command::Dismiss)),
        ];
        stack![base, backdrop, menu_popup(app, menu)].into()
    } else {
        base.into()
    }
}

fn editor_area(app: &App) -> Element<'_, Message> {
    if app.wrap {
        return editor(app, None);
    }

    responsive(move |size| {
        let columns = app.document().longest_line() as f32;
        // Consolas and the Linux monospace are narrower than a full em.
        let width = (columns * editor_size(app) * 0.65 + 32.0).max(size.width);
        scrollable(editor(app, Some(width)))
            .width(Fill)
            .height(Fill)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(8).spacing(0),
            ))
            .into()
    })
    .into()
}

fn editor_size(app: &App) -> f32 {
    15.0 * f32::from(app.zoom) / 100.0
}

fn editor(app: &App, width: Option<f32>) -> Element<'_, Message> {
    let document = app.document();
    let mut editor = text_editor::TextEditor::new(document.content())
        .id(EDITOR_ID)
        .font(theme::editor_font())
        .size(editor_size(app))
        .padding([12, 16])
        .height(Fill)
        .wrapping(if app.wrap {
            text::Wrapping::WordOrGlyph
        } else {
            text::Wrapping::None
        })
        .style(theme::editor_style)
        .key_binding(|press| {
            if matches!(press.status, text_editor::Status::Focused { .. })
                && let Some(command) = shortcut(
                    &press.key,
                    &press.modified_key,
                    press.physical_key,
                    press.modifiers,
                )
            {
                return Some(Binding::Custom(Message::Command(command)));
            }
            Binding::from_key_press(press)
        });
    if !app.is_blocked() {
        editor = editor.on_action(Message::Editor);
    }

    if let Some(width) = width {
        editor = editor.width(width);
    }
    editor.into()
}

fn menu_bar(app: &App) -> Element<'_, Message> {
    let contents = [
        (Menu::File, "File"),
        (Menu::Edit, "Edit"),
        (Menu::View, "View"),
    ]
    .into_iter()
    .fold(
        row![].spacing(4).align_y(Alignment::Center),
        |row, (menu, label)| {
            row.push(
                button(text(label).size(13).center().width(Fill))
                    .width(48)
                    .height(28)
                    .padding(0)
                    .on_press(Message::ToggleMenu(menu))
                    .style(move |_, status| theme::control(app.menu == Some(menu), status)),
            )
        },
    );
    container(contents)
        .padding([0, 8])
        .width(Fill)
        .height(MENU_HEIGHT)
        .align_y(Alignment::Center)
        .into()
}

fn menu_popup(app: &App, menu: Menu) -> Element<'_, Message> {
    let selection = app
        .document()
        .content()
        .selection()
        .is_some_and(|selection| !selection.is_empty());
    let items: &[(&str, &str, Command, bool)] = match menu {
        Menu::File => &[
            ("New", "Ctrl+N", Command::New, true),
            ("Open…", "Ctrl+O", Command::Open, true),
            ("Save", "Ctrl+S", Command::Save, true),
            ("Save As…", "Ctrl+Shift+S", Command::SaveAs, true),
            ("Close tab", "Ctrl+W", Command::CloseTab, true),
        ],
        Menu::Edit => &[
            ("Undo", "Ctrl+Z", Command::Undo, app.document().can_undo()),
            ("Redo", "Ctrl+Y", Command::Redo, app.document().can_redo()),
            ("Cut", "Ctrl+X", Command::Cut, selection),
            ("Copy", "Ctrl+C", Command::Copy, selection),
            ("Paste", "Ctrl+V", Command::Paste, true),
            ("Select all", "Ctrl+A", Command::SelectAll, true),
        ],
        Menu::View => &[
            (
                if app.wrap {
                    "✓  Word wrap"
                } else {
                    "Word wrap"
                },
                "",
                Command::Wrap,
                true,
            ),
            ("Zoom in", "Ctrl++", Command::ZoomIn, app.zoom < 200),
            ("Zoom out", "Ctrl+−", Command::ZoomOut, app.zoom > 50),
            (
                "Reset zoom",
                "Ctrl+0",
                Command::ResetZoom,
                app.zoom != DEFAULT_ZOOM,
            ),
        ],
    };

    let items = items.iter().fold(
        column![].spacing(2),
        |column, &(name, keys, cmd, enabled)| {
            let label = row![
                text(name).size(13),
                Space::new().width(Fill),
                text(keys).size(12).color(theme::SECONDARY),
            ]
            .align_y(Alignment::Center);
            column.push(
                button(label)
                    .width(Fill)
                    .padding([6, 8])
                    .on_press_maybe(enabled.then_some(Message::Command(cmd)))
                    .style(|_, status| theme::control(false, status)),
            )
        },
    );
    let left = match menu {
        Menu::File => 8.0,
        Menu::Edit => 60.0,
        Menu::View => 112.0,
    };
    container(opaque(
        container(items).padding(4).width(224).style(theme::panel),
    ))
    .padding(Padding {
        top: MENU_HEIGHT,
        left,
        ..Padding::ZERO
    })
    .into()
}

fn tabs(app: &App) -> Element<'_, Message> {
    let tabs = app.tabs.iter().enumerate().fold(
        row![].spacing(4).align_y(Alignment::Center),
        |row, (index, tab)| {
            let document = &tab.document;
            let mut title = document.title();
            if document.is_dirty() {
                title.insert_str(0, "●  ");
            }
            let full_title = document
                .path()
                .map_or_else(|| title.clone(), |path| path.display().to_string());
            let is_active = app.active == index;
            let label = button(
                text(short_title(&title))
                    .size(13)
                    .wrapping(text::Wrapping::None),
            )
            .on_press(Message::ActivateTab(tab.id))
            .padding([4, 8])
            .style(move |_, status| theme::control(is_active, status));
            let close = icon_button("×", "Close tab", Message::CloseTab(tab.id));
            row.push(
                container(row![hint(label, full_title), close].align_y(Alignment::Center))
                    .padding([2, 4])
                    .style(move |_| {
                        if is_active {
                            container::Style::default()
                                .background(theme::SURFACE)
                                .border(iced::Border {
                                    color: theme::BORDER,
                                    width: 1.0,
                                    radius: 4.0.into(),
                                })
                        } else {
                            container::Style::default()
                        }
                    }),
            )
        },
    );

    let scroller =
        scrollable(tabs)
            .width(Fill)
            .height(36)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(3).scroller_width(3),
            ));
    let new_tab = icon_button("+", "New tab (Ctrl+T)", Message::Command(Command::New));
    container(
        row![scroller, new_tab]
            .spacing(8)
            .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .width(Fill)
    .style(|_| container::Style::default().background(theme::EDITOR))
    .into()
}

fn icon_button<'a>(icon: &'a str, label: &'a str, message: Message) -> Element<'a, Message> {
    hint(
        button(text(icon).size(16).center().width(Fill).height(Fill))
            .width(24)
            .height(24)
            .padding(0)
            .on_press(message)
            .style(|_, status| theme::control(false, status)),
        label,
    )
    .into()
}

fn hint<'a>(
    content: impl Into<Element<'a, Message>>,
    label: impl Into<String>,
) -> iced::widget::Tooltip<'a, Message> {
    tooltip(
        content,
        text(label.into()).size(12),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .padding(6)
    .style(theme::panel)
}

fn short_title(title: &str) -> String {
    let mut chars = title.chars();
    let mut short: String = chars.by_ref().take(24).collect();
    if chars.next().is_some() {
        short.push('…');
    }
    short
}

fn status(app: &App) -> Element<'_, Message> {
    let document = app.document();
    let lines = document.line_count();
    let characters = document.character_count();
    let encoding = if document.has_bom() {
        "UTF-8 BOM"
    } else {
        "UTF-8"
    };
    let stats = row![
        text(format!(
            "{lines} {}",
            if lines == 1 { "line" } else { "lines" }
        ))
        .size(12),
        text(format!(
            "{characters} {}",
            if characters == 1 {
                "character"
            } else {
                "characters"
            }
        ))
        .size(12),
        Space::new().width(Fill),
        text(encoding).size(12),
        text(format!("{}%", app.zoom)).size(12),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    container(stats)
        .width(Fill)
        .height(28)
        .align_y(Alignment::Center)
        .padding([0, 12])
        .style(|_| container::Style::default().color(theme::SECONDARY))
        .into()
}

fn divider() -> iced::widget::Container<'static, Message> {
    container(Space::new())
        .width(Fill)
        .height(1)
        .style(|_| container::Style::default().background(theme::BORDER))
}

fn prompt<'a>(app: &App, notice: Notice<'a>) -> Element<'a, Message> {
    let (heading, detail, actions) = match notice {
        Notice::Unsaved => (
            "Save changes?",
            format!(
                "Save your changes to {} before closing?",
                app.document().title()
            ),
            row![
                prompt_button("Cancel", Choice::Cancel, false),
                prompt_button("Discard", Choice::Discard, false),
                prompt_button("Save", Choice::Save, true),
            ],
        ),
        Notice::Error(message) => (
            "File or editor error",
            message.to_owned(),
            row![prompt_button("OK", Choice::Cancel, true)],
        ),
    };
    let dialog = container(
        column![
            text(heading).size(18),
            container(scrollable(text(detail).size(14)).height(Length::Shrink)).max_height(112),
            row![Space::new().width(Fill), actions.spacing(8)],
        ]
        .spacing(16),
    )
    .style(theme::panel)
    .padding(20)
    .width(420);
    opaque(
        container(dialog)
            .width(Fill)
            .height(Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(|_| {
                container::Style::default().background(Color::from_rgba(0.0, 0.0, 0.0, 0.62))
            }),
    )
}

fn prompt_button(label: &str, choice: Choice, primary: bool) -> iced::widget::Button<'_, Message> {
    button(text(label).size(13))
        .padding([7, 12])
        .on_press(Message::Confirm(choice))
        .style(move |_, status| theme::action(primary, status))
}
