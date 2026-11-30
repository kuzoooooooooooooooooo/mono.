pub(crate) mod chrome;
mod menus;

use iced::widget::text_editor::{self, Binding};
use iced::widget::{
    Space, button, column, container, opaque, responsive, row, scrollable, stack, text, tooltip,
};
use iced::{Alignment, Color, Element, Fill, Length};

use crate::app::{App, Choice, EDITOR_ID, Message, Notice, shortcut};
use crate::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let mut layout = stack![column![
        chrome::title_bar(app),
        divider(),
        editor_area(app),
        divider(),
        status(app)
    ]];
    if !app.maximized && app.notice().is_none() && app.popup.is_none() {
        layout = layout.push(chrome::InputRegion::Frame.element());
    }
    if let Some(notice) = app.notice() {
        layout = layout.push(prompt(app, notice));
    } else if let Some(popup) = app.popup {
        layout = layout.push(menus::overlay(app, popup));
    }
    layout.into()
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
    if !app.is_blocked() && app.popup.is_none() {
        editor = editor.on_action(Message::Editor);
    }

    if let Some(width) = width {
        editor = editor.width(width);
    }
    editor.into()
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
    .delay(std::time::Duration::from_millis(420))
    .padding(6)
    .style(theme::panel)
}

fn status(app: &App) -> Element<'_, Message> {
    let document = app.document();
    let (line, column) = document.cursor_position();
    let lines = document.line_count();
    let characters = document.character_count();
    let encoding = if document.has_bom() {
        "UTF-8 BOM"
    } else {
        "UTF-8"
    };
    let stats = row![
        text(format!("Ln {line}, Col {column}"))
            .size(12)
            .color(theme::PRIMARY),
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
        .height(24)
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
        Notice::About => (
            "mono.notepad",
            format!(
                "Version {}\n\nSmall apps. No bloat.\nJust you and your words.",
                env!("CARGO_PKG_VERSION")
            ),
            row![prompt_button("OK", Choice::Cancel, true)],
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
    .padding(16)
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
