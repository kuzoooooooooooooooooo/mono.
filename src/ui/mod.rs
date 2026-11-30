pub(crate) mod chrome;
mod menus;
mod settings;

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
    if app.popup.is_some()
        || app
            .motion
            .popup
            .departures(std::time::Instant::now())
            .next()
            .is_some()
    {
        layout = layout.push(menus::overlay(app));
    }
    if let Some(notice) = app.notice() {
        let dialog = match notice {
            Notice::Settings(field) => settings::dialog(app, field),
            notice => prompt(app, notice),
        };
        layout = layout.push(dialog_overlay(app, dialog));
    }
    layout.into()
}

fn editor_area(app: &App) -> Element<'_, Message> {
    if app.wrap {
        return editor(app, None);
    }

    responsive(move |size| {
        let columns = app.document().longest_line() as f32;
        use crate::preferences::EditorFont;
        let width_factor = match app.preferences.editor_font {
            EditorFont::Figtree | EditorFont::SegoeUi => 1.0,
            _ => 0.65,
        };
        let width = (columns * editor_size(app) * width_factor + 32.0).max(size.width);
        scrollable(editor(app, Some(width)))
            .width(Fill)
            .height(Fill)
            .style(theme::scrollbar)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(8).spacing(0),
            ))
            .into()
    })
    .into()
}

fn editor_size(app: &App) -> f32 {
    app.preferences.font_size.pixels() * f32::from(app.zoom) / 100.0
}

fn editor(app: &App, width: Option<f32>) -> Element<'_, Message> {
    let document = app.document();
    let mut editor = text_editor::TextEditor::new(document.content())
        .id(EDITOR_ID)
        .font(app.preferences.editor_font.resolve())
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
            .style(|scheme| text::Style {
                color: Some(theme::tokens(scheme).primary)
            }),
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
        .style(|scheme| container::Style::default().color(theme::tokens(scheme).secondary))
        .into()
}

fn divider() -> iced::widget::Container<'static, Message> {
    divider_at_opacity(1.0)
}

fn divider_at_opacity(opacity: f32) -> iced::widget::Container<'static, Message> {
    container(Space::new())
        .width(Fill)
        .height(1)
        .style(move |scheme| {
            container::Style::default()
                .background(theme::fade_color(theme::tokens(scheme).border, opacity))
        })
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
        Notice::Settings(_) => unreachable!("settings uses its own dialog"),
        Notice::Error(message) => (
            "File or editor error",
            message.to_owned(),
            row![prompt_button("OK", Choice::Cancel, true)],
        ),
    };
    container(
        column![
            text(heading).size(18),
            container(
                scrollable(text(detail).size(12))
                    .style(theme::scrollbar)
                    .height(Length::Shrink)
            )
            .max_height(112),
            row![Space::new().width(Fill), actions.spacing(8)],
        ]
        .spacing(16),
    )
    .style(theme::panel)
    .padding(16)
    .width(420)
    .into()
}

fn dialog_overlay<'a>(app: &App, dialog: Element<'a, Message>) -> Element<'a, Message> {
    let weight = app.motion.scrim_weight(std::time::Instant::now());
    opaque(
        container(dialog)
            .width(Fill)
            .height(Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |scheme| {
                container::Style::default().background(Color::from_rgba(
                    0.0,
                    0.0,
                    0.0,
                    theme::tokens(scheme).scrim_alpha * weight,
                ))
            }),
    )
}

fn prompt_button(label: &str, choice: Choice, primary: bool) -> iced::widget::Button<'_, Message> {
    button(text(label).size(12))
        .padding([7, 12])
        .on_press(Message::Confirm(choice))
        .style(move |scheme, status| theme::action(scheme, primary, status))
}
