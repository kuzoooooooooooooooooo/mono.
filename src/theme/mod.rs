use iced::widget::{button, container, scrollable, text_editor};
use iced::{Background, Border, Color, Font, Theme, color};

pub const CHROME: Color = color!(0x080808);
pub const EDITOR: Color = color!(0x0C0C0D);
pub const MENU: Color = color!(0x090909);
pub const ACTIVE: Color = color!(0x161616);
pub const HOVER: Color = color!(0x181818);
pub const BORDER: Color = color!(0x222222);
pub const PRIMARY: Color = color!(0xE0E0E0);
pub const SECONDARY: Color = color!(0x858585);
pub const MUTED: Color = color!(0x797979);
pub const ACCENT: Color = color!(0xB5BDED);

pub fn dark(_: &crate::app::App) -> Theme {
    Theme::custom(
        "mono.",
        iced::theme::Palette {
            background: CHROME,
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
        .background(MENU)
        .border(outline(BORDER, 6.0))
}

pub fn tab(active: bool, context: bool) -> container::Style {
    let background = if active { ACTIVE } else { MENU };
    let border = if context { ACCENT } else { BORDER };
    container::Style::default()
        .background(background)
        .border(outline(border, 5.0))
}

fn outline(color: Color, radius: f32) -> Border {
    Border {
        color,
        radius: radius.into(),
        width: 1.0,
    }
}

fn control(status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Pressed => ACTIVE,
        button::Status::Hovered => HOVER,
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: Some(Background::Color(background)),
        text_color: if status == button::Status::Disabled {
            MUTED
        } else {
            PRIMARY
        },
        border: Border {
            radius: 4.0.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

pub fn icon_button(active: bool, danger: bool, status: button::Status) -> button::Style {
    let mut style = control(status);
    let interactive = matches!(status, button::Status::Hovered | button::Status::Pressed);
    if danger && interactive {
        style.background = Some(color!(0xA52B36).into());
    } else if active && !interactive {
        style.background = Some(ACTIVE.into());
    }
    style
}

pub fn tab_label(active: bool, status: button::Status) -> button::Style {
    let mut style = control(status);
    if !active && status == button::Status::Active {
        style.text_color = SECONDARY;
    }
    style
}

pub fn menu_item(
    selected: bool,
    keyboard_focus: bool,
    parent: bool,
    status: button::Status,
) -> button::Style {
    let mut style = control(status);
    style.border.radius = 3.0.into();
    if selected || parent {
        let fill = if selected { HOVER } else { ACTIVE };
        style.background = Some(fill.into());
    }
    if keyboard_focus {
        style.border = outline(ACCENT, 3.0);
    }
    style
}

pub fn scrollbar(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    style.horizontal_rail.background = None;
    style.horizontal_rail.scroller.background = SECONDARY.into();
    style
}

pub fn action(primary: bool, status: button::Status) -> button::Style {
    let mut style = control(status);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    if primary {
        style.background = Some(if hovered { PRIMARY } else { ACCENT }.into());
        style.text_color = CHROME;
    } else {
        style.background = Some(if hovered { HOVER } else { ACTIVE }.into());
        style.border = outline(BORDER, 4.0);
    }
    style
}
