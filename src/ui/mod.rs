pub(crate) mod chrome;
mod editor;
mod menus;
mod search;
mod settings;

use iced::widget::{
    Space, button, column, container, opaque, row, scrollable, stack, text, tooltip,
};
use iced::{Alignment, Color, Element, Fill, Length};

use crate::app::{App, Choice, Message, Notice};
use crate::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let mut body = column![chrome::title_bar(app), divider()];
    if app.search.visible {
        body = body.push(search::panel(app));
    }
    let mut layout = stack![
        body.push(editor::area(app))
            .push(divider())
            .push(status(app))
    ];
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
            Notice::GoToLine => search::goto(app),
            notice => prompt(app, notice),
        };
        layout = layout.push(dialog_overlay(app, dialog));
    }
    layout.into()
}

fn hint<'a>(
    content: impl Into<Element<'a, Message>>,
    label: impl Into<String>,
) -> iced::widget::Tooltip<'a, Message> {
    tooltip(
        content,
        text(label.into()).size(theme::UI_TEXT),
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
    let mut stats = row![
        text(format!("Ln {line}, Col {column}"))
            .size(theme::UI_TEXT)
            .style(|scheme| text::Style {
                color: Some(theme::tokens(scheme).primary)
            }),
        text(format!(
            "{lines} {}",
            if lines == 1 { "line" } else { "lines" }
        ))
        .size(theme::UI_TEXT),
        text(format!(
            "{characters} {}",
            if characters == 1 {
                "character"
            } else {
                "characters"
            }
        ))
        .size(theme::UI_TEXT),
        Space::new().width(Fill),
        text(encoding).size(theme::UI_TEXT),
        text(format!("{}%", app.zoom)).size(theme::UI_TEXT),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    if let Some(warning) = app.recovery_warning() {
        stats = stats.push(hint(
            text("Session recovery notice").size(theme::UI_SMALL),
            warning,
        ));
    }

    container(stats)
        .width(Fill)
        .height(25)
        .align_y(Alignment::Center)
        .padding([0, 12])
        .style(|scheme| container::Style::default().color(theme::tokens(scheme).secondary))
        .into()
}

fn divider<'a>() -> iced::widget::Container<'a, Message> {
    divider_at_opacity(1.0)
}

fn divider_at_opacity<'a>(opacity: f32) -> iced::widget::Container<'a, Message> {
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
                "Version {}\n\nSmall apps. No bloat.",
                env!("CARGO_PKG_VERSION")
            ),
            row![prompt_button("OK", Choice::Cancel, true)],
        ),
        Notice::RecoveryProgress(message) => (message, String::new(), row![]),
        Notice::RecoveryDetails(message) => (
            "Session recovery",
            message.to_owned(),
            row![prompt_button("OK", Choice::Cancel, true)],
        ),
        Notice::RecoveryCloseFailed(message) => (
            "Could not save the session",
            message.to_owned(),
            row![
                prompt_button("Cancel", Choice::Cancel, false),
                prompt_button("Review changes", Choice::Discard, true),
            ],
        ),
        Notice::Settings(_) | Notice::GoToLine => unreachable!("handled by the dialog view"),
        Notice::Error(message) => (
            "File or editor error",
            message.to_owned(),
            row![prompt_button("OK", Choice::Cancel, true)],
        ),
    };
    container(
        column![
            text(heading).size(19),
            container(
                scrollable(text(detail).size(theme::UI_TEXT))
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
    button(text(label).size(theme::UI_TEXT))
        .padding([7, 12])
        .on_press(Message::Confirm(choice))
        .style(move |scheme, status| theme::action(scheme, primary, status))
}
