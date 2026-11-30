use std::sync::OnceLock;

use iced::overlay::menu;
use iced::widget::{button, container, pick_list, scrollable, text_editor, toggler};
use iced::{Background, Border, Color, Theme, color};

pub const UI_LINE_HEIGHT: iced::Pixels = iced::Pixels(18.0);
pub const UI_TEXT: u32 = 13;
pub const UI_SMALL: u32 = 12;

#[derive(Clone, Copy)]
pub struct Tokens {
    pub chrome: Color,
    pub editor: Color,
    pub menu: Color,
    pub active: Color,
    pub inactive: Color,
    pub hover: Color,
    pub border: Color,
    pub primary: Color,
    pub secondary: Color,
    pub muted: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub scroll_thumb: Color,
    pub scroll_hover: Color,
    pub scroll_active: Color,
    pub search_match: Color,
    pub search_current: Color,
    pub scrim_alpha: f32,
}

const DARK: Tokens = Tokens {
    chrome: color!(0x080808),
    editor: color!(0x0C0C0D),
    menu: color!(0x090909),
    active: color!(0x161616),
    inactive: color!(0x090909),
    hover: color!(0x181818),
    border: color!(0x222222),
    primary: color!(0xE0E0E0),
    secondary: color!(0x858585),
    muted: color!(0x797979),
    accent: color!(0xB5BDED),
    on_accent: color!(0x080808),
    scroll_thumb: color!(0x626268),
    scroll_hover: color!(0x83838A),
    scroll_active: color!(0xA0A0A8),
    search_match: color!(0x3B3848),
    search_current: color!(0x515B85),
    scrim_alpha: 0.62,
};

const LIGHT: Tokens = Tokens {
    chrome: color!(0xEEEEEF),
    editor: color!(0xFAFAFA),
    menu: Color::WHITE,
    active: Color::WHITE,
    inactive: color!(0xEEEEEF),
    hover: color!(0xE5E5E8),
    border: color!(0xDEDEE2),
    primary: color!(0x242428),
    secondary: color!(0x68686E),
    muted: color!(0x73737B),
    accent: color!(0x62699D),
    on_accent: Color::WHITE,
    scroll_thumb: color!(0x9999A1),
    scroll_hover: color!(0x76767E),
    scroll_active: color!(0x565660),
    search_match: color!(0xE9E2F1),
    search_current: color!(0xC2C9EA),
    scrim_alpha: 0.30,
};

pub fn tokens(theme: &Theme) -> Tokens {
    if theme.extended_palette().is_dark {
        DARK
    } else {
        LIGHT
    }
}

pub fn appearance(app: &crate::app::App) -> Theme {
    static MONO_LIGHT: OnceLock<Theme> = OnceLock::new();
    static MONO_DARK: OnceLock<Theme> = OnceLock::new();
    let (slot, name, base, colors) = if app.preferences.theme.is_light(app.system_light) {
        (&MONO_LIGHT, "mono. Light", Theme::Light, LIGHT)
    } else {
        (&MONO_DARK, "mono. Dark", Theme::Dark, DARK)
    };
    slot.get_or_init(|| {
        Theme::custom(
            name,
            iced::theme::Palette {
                background: colors.chrome,
                text: colors.primary,
                primary: colors.accent,
                ..base.palette()
            },
        )
    })
    .clone()
}

fn blend(a: Color, b: Color, progress: f32) -> Color {
    let channel = |a: f32, b: f32| a + (b - a) * progress;
    Color::from_rgba(
        channel(a.r, b.r),
        channel(a.g, b.g),
        channel(a.b, b.b),
        channel(a.a, b.a),
    )
}

pub fn editor_style(theme: &Theme, _: text_editor::Status) -> text_editor::Style {
    let colors = tokens(theme);
    text_editor::Style {
        background: colors.editor.into(),
        border: Border::default(),
        placeholder: colors.secondary,
        value: colors.primary,
        selection: Color {
            a: 0.30,
            ..colors.accent
        },
    }
}

pub fn small_secondary(theme: &Theme) -> Color {
    if theme.extended_palette().is_dark {
        color!(0x949494)
    } else {
        LIGHT.secondary
    }
}

pub fn fade_color(color: Color, opacity: f32) -> Color {
    Color {
        a: color.a * opacity,
        ..color
    }
}

pub fn fade_button(mut style: button::Style, opacity: f32) -> button::Style {
    if let Some(Background::Color(background)) = style.background {
        style.background = Some(fade_color(background, opacity).into());
    }
    style.border.color = fade_color(style.border.color, opacity);
    style.text_color = fade_color(style.text_color, opacity);
    style
}

pub fn panel(theme: &Theme) -> container::Style {
    popup_panel(theme, 1.0)
}

pub fn popup_panel(theme: &Theme, opacity: f32) -> container::Style {
    let colors = tokens(theme);
    container::Style::default()
        .background(fade_color(colors.menu, opacity))
        .border(outline(fade_color(colors.border, opacity), 6.0))
}

pub fn tab(theme: &Theme, active_weight: f32, context: bool) -> container::Style {
    let colors = tokens(theme);
    let background = blend(colors.inactive, colors.active, active_weight);
    let border = if context {
        colors.accent
    } else {
        colors.border
    };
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

fn control(colors: Tokens, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Pressed => colors.active,
        button::Status::Hovered => colors.hover,
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: Some(Background::Color(background)),
        text_color: if status == button::Status::Disabled {
            colors.muted
        } else {
            colors.primary
        },
        border: Border {
            radius: 4.0.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

pub fn icon_button(
    theme: &Theme,
    active: bool,
    danger: bool,
    status: button::Status,
) -> button::Style {
    let colors = tokens(theme);
    let mut style = control(colors, status);
    let interactive = matches!(status, button::Status::Hovered | button::Status::Pressed);
    if danger && interactive {
        style.background = Some(color!(0xA52B36).into());
        style.text_color = Color::WHITE;
    } else if active && !interactive {
        style.background = Some(colors.active.into());
    }
    style
}

pub fn tab_label(theme: &Theme, active: bool, status: button::Status) -> button::Style {
    let colors = tokens(theme);
    let mut style = control(colors, status);
    if !active && status == button::Status::Active {
        style.text_color = colors.secondary;
    }
    style
}

pub fn menu_item(
    theme: &Theme,
    selected: bool,
    weight: f32,
    keyboard_focus: bool,
    parent: bool,
    status: button::Status,
) -> button::Style {
    let colors = tokens(theme);
    let mut style = control(colors, status);
    style.border.radius = 3.0.into();
    if selected || parent {
        let fill = if selected {
            blend(colors.menu, colors.hover, weight)
        } else {
            colors.active
        };
        style.background = Some(fill.into());
    }
    if keyboard_focus {
        style.border = outline(colors.accent, 3.0);
    }
    style
}

pub fn scrollbar(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let colors = tokens(theme);
    let mut style = scrollable::default(theme, status);
    style.horizontal_rail.background = None;
    style.horizontal_rail.scroller.background = colors.secondary.into();
    style.vertical_rail.background = None;
    style.vertical_rail.scroller.background = colors.secondary.into();
    style
}

pub fn action(theme: &Theme, primary: bool, status: button::Status) -> button::Style {
    let colors = tokens(theme);
    let mut style = control(colors, status);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    if primary {
        let background = if hovered {
            blend(colors.accent, colors.on_accent, 0.10)
        } else {
            colors.accent
        };
        style.background = Some(background.into());
        style.text_color = colors.on_accent;
    } else {
        style.background = Some(if hovered { colors.hover } else { colors.active }.into());
        style.border = outline(colors.border, 4.0);
    }
    style
}

pub fn dropdown(theme: &Theme, status: pick_list::Status, closing: f32) -> pick_list::Style {
    let colors = tokens(theme);
    let active = matches!(
        status,
        pick_list::Status::Hovered | pick_list::Status::Opened { .. }
    );
    pick_list::Style {
        text_color: colors.primary,
        placeholder_color: colors.muted,
        handle_color: colors.secondary,
        background: if active {
            colors.hover
        } else {
            blend(colors.editor, colors.hover, closing)
        }
        .into(),
        border: outline(
            if active {
                colors.accent
            } else {
                blend(colors.border, colors.accent, closing)
            },
            4.0,
        ),
    }
}

pub fn dropdown_menu(theme: &Theme, opacity: f32) -> menu::Style {
    let colors = tokens(theme);
    menu::Style {
        background: fade_color(colors.menu, opacity).into(),
        border: outline(fade_color(colors.border, opacity), 6.0),
        text_color: fade_color(colors.primary, opacity),
        selected_text_color: fade_color(colors.primary, opacity),
        selected_background: fade_color(colors.hover, opacity).into(),
        shadow: Default::default(),
    }
}

pub fn toggle(theme: &Theme, status: toggler::Status, weight: f32) -> toggler::Style {
    let colors = tokens(theme);
    let (enabled, hover) = match status {
        toggler::Status::Active { is_toggled } | toggler::Status::Disabled { is_toggled } => {
            (is_toggled, false)
        }
        toggler::Status::Hovered { is_toggled } => (is_toggled, true),
    };
    let mut style = toggler::default(theme, status);
    style.background = if enabled {
        blend(colors.hover, colors.accent, weight)
    } else {
        colors.hover
    }
    .into();
    style.background_border_color = if hover { colors.accent } else { colors.border };
    style.background_border_width = 1.0;
    style.foreground = if enabled {
        blend(colors.secondary, colors.on_accent, weight)
    } else {
        colors.secondary
    }
    .into();
    style.padding_ratio = 0.20;
    style
}
