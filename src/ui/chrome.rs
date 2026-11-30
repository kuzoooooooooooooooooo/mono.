use iced::advanced::{
    Clipboard, Layout, Shell, Widget, layout, mouse,
    renderer::{self, Renderer as _},
    widget::{Tree, tree},
};
use iced::widget::{Space, button, container, responsive, row, scrollable, stack, text};
use iced::{
    Alignment, Color, Element, Event, Fill, Length, Point, Rectangle, Renderer, Size, Theme, window,
};

use crate::app::{App, Command, Message, Tab, WindowControl};
use crate::theme;

pub const HEIGHT: f32 = 36.0;
pub const TAB_STRIP: &str = "title-tabs";
pub const TAB_LEFT: f32 = 44.0;
const TAB_HEIGHT: f32 = 26.0;
const TAB_EXTRAS: f32 = 45.0;
const ESTIMATED_TAB_GLYPH: f32 = 7.0;
const CAPTION_WIDTH: f32 = 42.0;
const PLUS_WIDTH: f32 = 28.0;
const DRAG_MIN: f32 = 48.0;
const RIGHT_INSET: f32 = 6.0;

pub fn tab_extent(tab: &Tab) -> f32 {
    let title = tab.document.title();
    let columns: u32 = title
        .chars()
        .map(|ch| if ch.len_utf8() > 2 { 2 } else { 1 })
        .sum();
    (TAB_EXTRAS + columns as f32 * ESTIMATED_TAB_GLYPH).clamp(84.0, 187.0) + 4.0
}

pub fn tab_strip_width(tabs: &[Tab], width: f32) -> f32 {
    let content: f32 = tabs.iter().map(tab_extent).sum();
    let available = width - (TAB_LEFT + PLUS_WIDTH + DRAG_MIN + 3.0 * CAPTION_WIDTH + RIGHT_INSET);
    content.min(available.max(0.0))
}

pub fn title_bar(app: &App) -> Element<'_, Message> {
    container(responsive(move |size| {
        let brand = icon_button(
            Glyph::Document,
            "Application menu (F10)",
            Message::ToggleMenu,
            28.0,
            false,
            app.popup
                .is_some_and(|popup| matches!(popup.kind, crate::app::PopupKind::Main { .. })),
        );
        let tabs = app.tabs.iter().enumerate().fold(
            row![].align_y(Alignment::Center).height(32),
            |row, (index, tab)| row.push(tab_view(app, index, tab)),
        );
        let strip = scrollable(tabs)
            .id(TAB_STRIP)
            .width(tab_strip_width(&app.tabs, size.width))
            .height(32)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(4).scroller_width(2),
            ))
            .on_scroll(|view| Message::TabScrolled(view.absolute_offset().x))
            .style(theme::scrollbar);
        row![
            Space::new().width(8),
            brand,
            Space::new().width(8),
            strip,
            icon_button(
                Glyph::Plus,
                "New tab (Ctrl+T)",
                Message::Command(Command::New),
                PLUS_WIDTH,
                false,
                false
            ),
            InputRegion::Drag.element(),
            caption(Glyph::Minimize, "Minimize", WindowControl::Minimize),
            caption(
                if app.maximized {
                    Glyph::Restore
                } else {
                    Glyph::Maximize
                },
                if app.maximized { "Restore" } else { "Maximize" },
                WindowControl::Maximize,
            ),
            caption(Glyph::Close, "Close window (Alt+F4)", WindowControl::Close),
            Space::new().width(RIGHT_INSET),
        ]
        .height(Fill)
        .align_y(Alignment::Center)
        .into()
    }))
    .height(HEIGHT)
    .width(Fill)
    .style(|scheme| container::Style::default().background(theme::tokens(scheme).chrome))
    .into()
}

fn tab_view<'a>(app: &'a App, index: usize, tab: &'a Tab) -> Element<'a, Message> {
    let active = app.active == index;
    let context = matches!(app.popup, Some(popup) if matches!(popup.kind, crate::app::PopupKind::Tab { id, .. } if id == tab.id));
    let title = tab.document.title();
    let extent = tab_extent(tab);
    let max_columns = ((extent - TAB_EXTRAS) / ESTIMATED_TAB_GLYPH).min(22.0) as usize;
    let mut label_content = row![].spacing(4).align_y(Alignment::Center);
    if tab.document.is_dirty() {
        label_content = label_content.push(Element::new(Icon(Glyph::Dirty)));
    }
    let label_content = label_content.push(
        text(abbreviate(&title, max_columns))
            .size(theme::UI_TEXT)
            .wrapping(text::Wrapping::None),
    );
    let label = button(
        container(label_content)
            .height(Fill)
            .align_y(Alignment::Center),
    )
    .height(Fill)
    .width(Fill)
    .padding([0, 5])
    .on_press(Message::ActivateTab(tab.id))
    .style(move |scheme, status| theme::tab_label(scheme, active, status));
    let full_title = tab.document.path().map_or_else(
        || title.clone(),
        |path| crate::platform::friendly_path(path).display().to_string(),
    );
    let label: Element<'_, _> = if app.popup.is_none() {
        super::hint(label, full_title).into()
    } else {
        label.into()
    };
    let close = icon_button(
        Glyph::Close,
        "Close tab",
        Message::CloseTab(tab.id),
        22.0,
        false,
        false,
    );
    let weight = app
        .motion
        .tab_weight(tab.id, active, std::time::Instant::now());
    let content = container(row![label, close].align_y(Alignment::Center))
        .padding([0, 3])
        .height(TAB_HEIGHT)
        .width(extent - 4.0)
        .clip(true)
        .style(move |scheme| theme::tab(scheme, weight, context));
    row![
        stack![
            content,
            InputRegion::Tab {
                id: tab.id,
                scroll: app.tab_scroll
            }
            .element(),
        ],
        Space::new().width(4),
    ]
    .into()
}

fn abbreviate(title: &str, max_columns: usize) -> String {
    let mut columns = 0;
    let mut label = String::new();
    for ch in title.chars() {
        columns += if ch.len_utf8() > 2 { 2 } else { 1 };
        if columns > max_columns {
            label.push('…');
            break;
        }
        label.push(ch);
    }
    label
}

fn caption(icon: Glyph, label: &'static str, control: WindowControl) -> Element<'static, Message> {
    icon_button(
        icon,
        label,
        Message::WindowControl(control),
        CAPTION_WIDTH,
        matches!(control, WindowControl::Close),
        false,
    )
}

fn icon_button(
    glyph: Glyph,
    title: &'static str,
    message: Message,
    width: f32,
    danger: bool,
    active: bool,
) -> Element<'static, Message> {
    super::hint(
        button(container(Element::new(Icon(glyph))).center(Fill))
            .width(width)
            .height(if width == 22.0 { 22.0 } else { 26.0 })
            .padding(0)
            .on_press(message)
            .style(move |scheme, status| theme::icon_button(scheme, active, danger, status)),
        title,
    )
    .into()
}

#[derive(Clone, Copy)]
enum Glyph {
    Document,
    Dirty,
    Plus,
    Minimize,
    Maximize,
    Restore,
    Close,
}

struct Icon(Glyph);

impl Icon {
    fn width(&self) -> f32 {
        if matches!(self.0, Glyph::Dirty) {
            8.0
        } else {
            16.0
        }
    }
}

impl Widget<Message, Theme, Renderer> for Icon {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.width()), Length::Fixed(16.0))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.width(), 16.0))
    }

    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        scheme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let p = layout.position();
        let color = style.text_color;
        let colors = theme::tokens(scheme);
        let mut rect = |x, y, width, height, fill: Color| {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: p.x.round() + x,
                        y: p.y.round() + y,
                        width,
                        height,
                    },
                    ..renderer::Quad::default()
                },
                fill,
            );
        };
        match self.0 {
            Glyph::Document => {
                let ink = colors.primary;
                rect(4.0, 2.0, 6.0, 1.0, ink);
                rect(4.0, 3.0, 1.0, 10.0, ink);
                rect(4.0, 13.0, 8.0, 1.0, ink);
                rect(11.0, 5.0, 1.0, 8.0, ink);
                rect(9.0, 3.0, 1.0, 3.0, ink);
                rect(10.0, 4.0, 1.0, 1.0, ink);
                rect(10.0, 5.0, 1.0, 1.0, ink);
                rect(6.0, 8.0, 4.0, 1.0, colors.accent);
                rect(6.0, 10.0, 3.0, 1.0, ink);
            }
            Glyph::Dirty => {
                rect(2.0, 6.0, 4.0, 1.0, colors.accent);
                rect(1.0, 7.0, 6.0, 2.0, colors.accent);
                rect(2.0, 9.0, 4.0, 1.0, colors.accent);
            }
            Glyph::Plus => {
                rect(3.0, 7.0, 10.0, 1.0, color);
                rect(7.5, 2.5, 1.0, 10.0, color);
            }
            Glyph::Minimize => rect(3.0, 8.0, 10.0, 1.0, color),
            Glyph::Maximize => {
                rect(3.0, 3.0, 10.0, 1.0, color);
                rect(3.0, 12.0, 10.0, 1.0, color);
                rect(3.0, 4.0, 1.0, 8.0, color);
                rect(12.0, 4.0, 1.0, 8.0, color);
            }
            Glyph::Restore => {
                rect(5.0, 2.0, 8.0, 1.0, color);
                rect(12.0, 3.0, 1.0, 8.0, color);
                rect(3.0, 5.0, 8.0, 1.0, color);
                rect(3.0, 13.0, 8.0, 1.0, color);
                rect(3.0, 6.0, 1.0, 7.0, color);
                rect(10.0, 6.0, 1.0, 7.0, color);
            }
            Glyph::Close => {
                for step in 0..8 {
                    let offset = step as f32;
                    rect(4.0 + offset, 4.0 + offset, 1.2, 1.2, color);
                    rect(11.0 - offset, 4.0 + offset, 1.2, 1.2, color);
                }
            }
        }
    }
}

pub enum InputRegion {
    Drag,
    Frame,
    Tab { id: u64, scroll: f32 },
}

#[derive(Default)]
struct Press {
    origin: Option<Point>,
    click: Option<mouse::Click>,
}

impl InputRegion {
    pub fn element(self) -> Element<'static, Message> {
        Element::new(self)
    }
}

impl Widget<Message, Theme, Renderer> for InputRegion {
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Press>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Press::default())
    }

    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let point = cursor
            .position()
            .filter(|p| layout.bounds().contains(*p) && viewport.contains(*p));
        let state = tree.state.downcast_mut::<Press>();
        let message = match self {
            Self::Tab { id, scroll } => match (event, point) {
                (Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)), Some(p)) => {
                    Some(Message::TabMenu(*id, p.x - *scroll))
                }
                (Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)), Some(_)) => {
                    Some(Message::CloseTab(*id))
                }
                _ => None,
            },
            Self::Frame => match (event, point) {
                (Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), Some(p)) => {
                    edge(layout.bounds(), p)
                        .map(|direction| Message::WindowControl(WindowControl::Resize(direction)))
                }
                _ => None,
            },
            Self::Drag => match (event, point) {
                (Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), Some(p)) => {
                    let click = mouse::Click::new(p, mouse::Button::Left, state.click);
                    state.click = Some(click);
                    shell.capture_event();
                    if click.kind() == mouse::click::Kind::Double {
                        state.origin = None;
                        Some(Message::WindowControl(WindowControl::Maximize))
                    } else {
                        state.origin = Some(p);
                        None
                    }
                }
                (Event::Mouse(mouse::Event::CursorMoved { position }), _) => {
                    if state
                        .origin
                        .is_some_and(|start| start.distance(*position) >= 4.0)
                    {
                        state.origin = None;
                        state.click = None;
                        Some(Message::WindowControl(WindowControl::Drag))
                    } else {
                        None
                    }
                }
                (
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                    | Event::Window(window::Event::Unfocused),
                    _,
                ) => {
                    state.origin = None;
                    None
                }
                _ => None,
            },
        };

        if let Some(message) = message {
            shell.publish(message);
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        use mouse::Interaction as Cursor;
        use window::Direction::*;
        if !matches!(self, Self::Frame) {
            return Cursor::None;
        }
        match cursor
            .position_over(layout.bounds())
            .and_then(|p| edge(layout.bounds(), p))
        {
            Some(East | West) => Cursor::ResizingHorizontally,
            Some(North | South) => Cursor::ResizingVertically,
            Some(NorthEast | SouthWest) => Cursor::ResizingDiagonallyUp,
            Some(NorthWest | SouthEast) => Cursor::ResizingDiagonallyDown,
            None => Cursor::None,
        }
    }
}

fn edge(bounds: Rectangle, point: Point) -> Option<window::Direction> {
    use window::Direction::*;

    const EDGE: f32 = 5.0;
    let horizontal = if point.x < bounds.x + EDGE {
        Some(West)
    } else if point.x >= bounds.x + bounds.width - EDGE {
        Some(East)
    } else {
        None
    };
    let vertical = if point.y < bounds.y + EDGE {
        Some(North)
    } else if point.y >= bounds.y + bounds.height - EDGE {
        Some(South)
    } else {
        None
    };
    match (horizontal, vertical) {
        (Some(East), Some(North)) => Some(NorthEast),
        (Some(West), Some(North)) => Some(NorthWest),
        (Some(East), Some(South)) => Some(SouthEast),
        (Some(West), Some(South)) => Some(SouthWest),
        (horizontal, vertical) => horizontal.or(vertical),
    }
}
