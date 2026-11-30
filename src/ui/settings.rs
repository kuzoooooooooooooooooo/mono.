use iced::widget::{Space, button, column, container, pick_list, row, text, toggler};
use iced::{Alignment, Element, Fill};
use std::time::Instant;

use crate::app::{App, Choice, Message};
use crate::preferences::{EditorFont, PreferenceChange, SettingsField, ThemeMode};
use crate::theme;

pub fn dialog(app: &App, focus: Option<SettingsField>) -> Element<'_, Message> {
    use SettingsField::*;

    let prefs = app.preferences;
    let now = Instant::now();
    let theme_picker = select(
        app,
        Theme,
        &ThemeMode::OPTIONS[..],
        prefs.theme,
        PreferenceChange::Theme,
        focus == Some(Theme),
    );

    let toggle_weight = app.motion.toggle_weight(now);
    let animate = switch(
        prefs.animations,
        focus == Some(Animations),
        toggle_weight,
        PreferenceChange::Animations,
    );
    let restore = switch(
        prefs.restore_session,
        focus == Some(RestoreSession),
        1.0,
        PreferenceChange::RestoreSession,
    );

    let font = select(
        app,
        Font,
        EditorFont::available(),
        prefs.editor_font.effective(),
        PreferenceChange::Font,
        focus == Some(Font),
    );
    let font_size = select(
        app,
        FontSize,
        &crate::preferences::FontSize::OPTIONS[..],
        prefs.font_size,
        PreferenceChange::FontSize,
        focus == Some(FontSize),
    );

    let close = button(
        text("Close")
            .size(theme::UI_TEXT)
            .line_height(theme::UI_LINE_HEIGHT),
    )
    .padding([4, 10])
    .on_press(Message::Confirm(Choice::Cancel))
    .style(move |scheme, status| {
        let mut style = theme::action(scheme, false, status);
        if focus == Some(Close) {
            style.border.color = theme::tokens(scheme).accent;
        }
        style
    });

    let mut content = column![
        row![text("Settings").size(19), Space::new().width(Fill), close].align_y(Alignment::Center),
        column![
            secondary("APPEARANCE"),
            field("Theme", Some("Application color scheme"), theme_picker),
            field("Animations", Some("Subtle interface transitions"), animate),
        ]
        .spacing(6),
        super::divider(),
        column![
            secondary("EDITOR"),
            field("Font family", None, font),
            field("Font size", None, font_size),
        ]
        .spacing(6),
        super::divider(),
        column![
            secondary("SESSION"),
            field(
                "Restore previous session",
                Some("Reopen tabs and unsaved drafts"),
                restore
            ),
        ]
        .spacing(6),
    ]
    .spacing(12);
    if let Some(error) = &app.preferences_error {
        content = content
            .push(text(format!("Could not store preferences. {error}")).size(theme::UI_TEXT));
    }
    container(content)
        .padding(16)
        .width(440)
        .style(theme::panel)
        .into()
}

fn switch(
    value: bool,
    focused: bool,
    weight: f32,
    change: fn(bool) -> PreferenceChange,
) -> Element<'static, Message> {
    row![
        text(if value { "On" } else { "Off" })
            .size(theme::UI_TEXT)
            .line_height(theme::UI_LINE_HEIGHT),
        toggler(value)
            .size(16)
            .on_toggle(move |value| Message::Preference(change(value)))
            .style(move |scheme, status| {
                let mut style = theme::toggle(scheme, status, weight);
                if focused {
                    style.background_border_color = theme::tokens(scheme).accent;
                }
                style
            }),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn field<'a>(
    label: &'a str,
    description: Option<&'a str>,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    let mut labels = column![
        text(label)
            .size(theme::UI_TEXT)
            .line_height(theme::UI_LINE_HEIGHT)
    ]
    .spacing(2);
    if let Some(description) = description {
        labels = labels.push(secondary(description));
    }
    row![labels, Space::new().width(Fill), control]
        .align_y(Alignment::Center)
        .into()
}

fn secondary(label: &str) -> iced::widget::Text<'_> {
    text(label)
        .size(theme::UI_SMALL)
        .line_height(theme::UI_LINE_HEIGHT)
        .style(|scheme| text::Style {
            color: Some(theme::small_secondary(scheme)),
        })
}

fn select<'a, T: ToString + Copy + PartialEq + 'a>(
    app: &App,
    field: SettingsField,
    options: &'a [T],
    value: T,
    change: fn(T) -> PreferenceChange,
    focused: bool,
) -> Element<'a, Message> {
    let now = Instant::now();
    let opacity = app.motion.dropdown_opacity(field, now);
    let closing = app.motion.dropdown_closing_weight(field, now);
    pick_list(options, Some(value), move |value| {
        Message::DropdownSelect(field, change(value))
    })
    .on_open(Message::DropdownState(field, true))
    .on_close(Message::DropdownState(field, false))
    .text_size(theme::UI_TEXT)
    .text_line_height(theme::UI_LINE_HEIGHT)
    .padding([4, 8])
    .width(158)
    .style(move |scheme, status| {
        let mut style = theme::dropdown(scheme, status, closing);
        if focused {
            style.border.color = theme::tokens(scheme).accent;
        }
        style
    })
    .menu_style(move |scheme| theme::dropdown_menu(scheme, opacity))
    .into()
}
