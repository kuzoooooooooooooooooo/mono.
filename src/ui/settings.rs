use iced::widget::{Space, button, column, container, pick_list, row, text, toggler};
use iced::{Alignment, Element, Fill};

use crate::app::{App, Choice, Message};
use crate::preferences::{EditorFont, PreferenceChange, SettingsField, ThemeMode};
use crate::theme;

pub fn dialog(app: &App, focus: Option<SettingsField>) -> Element<'_, Message> {
    use SettingsField::*;

    let prefs = app.preferences;
    let theme_picker = select(
        &ThemeMode::OPTIONS[..],
        prefs.theme,
        PreferenceChange::Theme,
        focus == Some(Theme),
    );

    let animate = row![
        text(if prefs.animations { "On" } else { "Off" }).size(12),
        toggler(prefs.animations)
            .size(16)
            .on_toggle(|value| Message::Preference(PreferenceChange::Animations(value)))
            .style(move |scheme, status| {
                let mut style = theme::toggle(scheme, status);
                if focus == Some(Animations) {
                    style.background_border_color = theme::tokens(scheme).accent;
                }
                style
            }),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let font = select(
        EditorFont::available(),
        prefs.editor_font.effective(),
        PreferenceChange::Font,
        focus == Some(Font),
    );
    let font_size = select(
        &crate::preferences::FontSize::OPTIONS[..],
        prefs.font_size,
        PreferenceChange::FontSize,
        focus == Some(FontSize),
    );

    let close = button(text("Close").size(12))
        .padding([4, 10])
        .on_press(Message::Confirm(Choice::Cancel))
        .style(move |scheme, status| {
            let mut style = theme::action(scheme, false, status);
            if focus == Some(Close) {
                style.border.color = theme::tokens(scheme).accent;
            }
            style
        });

    let footer = row![
        secondary("Preferences stored locally."),
        Space::new().width(Fill),
        secondary(env!("CARGO_PKG_VERSION")),
    ];
    let mut content = column![
        row![text("Settings").size(18), Space::new().width(Fill), close].align_y(Alignment::Center),
        column![
            secondary("APPEARANCE"),
            field("Theme", Some("Application color scheme"), theme_picker),
            field(
                "Animations",
                Some("Subtle interface transitions"),
                animate.into()
            ),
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
        footer,
    ]
    .spacing(12);
    if let Some(error) = &app.preferences_error {
        content = content.push(text(format!("Could not store preferences. {error}")).size(12));
    }
    container(content)
        .padding(16)
        .width(440)
        .style(theme::panel)
        .into()
}

fn field<'a>(
    label: &'a str,
    description: Option<&'a str>,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    let mut labels = column![text(label).size(12)].spacing(2);
    if let Some(description) = description {
        labels = labels.push(secondary(description));
    }
    row![labels, Space::new().width(Fill), control]
        .align_y(Alignment::Center)
        .into()
}

fn secondary(label: &str) -> iced::widget::Text<'_> {
    text(label).size(11).style(|scheme| text::Style {
        color: Some(theme::tokens(scheme).secondary),
    })
}

fn select<'a, T: ToString + Copy + PartialEq + 'a>(
    options: &'a [T],
    value: T,
    change: fn(T) -> PreferenceChange,
    focused: bool,
) -> Element<'a, Message> {
    pick_list(options, Some(value), move |value| {
        Message::Preference(change(value))
    })
    .text_size(12)
    .padding([4, 8])
    .width(148)
    .menu_height(172)
    .style(move |scheme, status| {
        let mut style = theme::dropdown(scheme, status);
        if focused {
            style.border.color = theme::tokens(scheme).accent;
        }
        style
    })
    .menu_style(theme::dropdown_menu)
    .into()
}
