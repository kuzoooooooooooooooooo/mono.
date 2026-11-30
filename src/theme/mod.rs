use iced::widget::{button, container, text_editor};
use iced::{Background, Border, Color, Font, Theme, color};

pub const BACKGROUND: Color = color!(0x101012);
pub const EDITOR: Color = color!(0x111113);
pub const SURFACE: Color = color!(0x19191C);
pub const ELEVATED: Color = color!(0x252529);
pub const BORDER: Color = color!(0x303034);
pub const PRIMARY: Color = color!(0xF1F1F3);
pub const SECONDARY: Color = color!(0x929297);
pub const ACCENT: Color = color!(0xB5BDED);

pub fn dark(_: &crate::app::App) -> Theme {
    Theme::custom(
        "mono.",
        iced::theme::Palette {
            background: BACKGROUND,
            text: PRIMARY,
            primary: ACCENT,
            ..Theme::Dark.palette()
        },
    )
}

pub fn editor_font() -> Font {
    if cfg!(windows) {
        Font::with_name("Consolas")
    } else {
        Font::MONOSPACE
    }
}

pub fn editor_style(_: &Theme, _: text_editor::Status) -> text_editor::Style {
    text_editor::Style {
        background: EDITOR.into(),
        border: Border::default(),
        placeholder: SECONDARY,
        value: PRIMARY,
        selection: Color { a: 0.30, ..ACCENT },
    }
}

pub fn panel(_: &Theme) -> container::Style {
    container::Style::default()
        .background(ELEVATED)
        .border(Border {
            color: BORDER,
            width: 1.0,
            radius: 8.0.into(),
        })
}

pub fn control(active: bool, status: button::Status) -> button::Style {
    let fill = match status {
        button::Status::Pressed => BORDER,
        button::Status::Hovered => ELEVATED,
        _ if active => SURFACE,
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: Some(Background::Color(fill)),
        text_color: match status {
            button::Status::Disabled => SECONDARY,
            _ if active => ACCENT,
            _ => PRIMARY,
        },
        border: Border {
            radius: 4.0.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

pub fn action(primary: bool, status: button::Status) -> button::Style {
    let mut style = control(false, status);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    if primary {
        style.background = Some(if hovered { PRIMARY } else { ACCENT }.into());
        style.text_color = BACKGROUND;
    } else {
        style.background = Some(if hovered { BORDER } else { SURFACE }.into());
        style.border.color = BORDER;
        style.border.width = 1.0;
    }
    style
}
