mod app;
pub mod editor;
mod platform;
mod preferences;
mod session;
mod theme;
mod ui;

pub fn run() -> iced::Result {
    iced::application(app::App::boot, app::App::update, ui::view)
        .title("mono.notepad")
        .font(include_bytes!("../assets/fonts/Figtree-Regular.ttf").as_slice())
        .default_font(iced::Font::with_name("Figtree"))
        .window(iced::window::Settings {
            size: iced::Size::new(1000.0, 700.0),
            min_size: Some(iced::Size::new(480.0, 320.0)),
            exit_on_close_request: false,
            decorations: false,
            icon: iced::window::icon::from_rgba(
                include_bytes!("../assets/mono-notepad.rgba").to_vec(),
                32,
                32,
            )
            .ok(),
            ..Default::default()
        })
        .theme(theme::appearance)
        .subscription(app::App::subscription)
        .run()
}
