use std::time::Instant;

use iced::advanced::{
    Clipboard, Layout, Shell, Widget, layout, mouse,
    renderer::{self, Renderer as _},
    widget::{Operation, Tree, tree},
};
use iced::keyboard::{self, Key, key};
use iced::widget::text_editor::{self, Action, Binding, Motion};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, window};
use iced_graphics::text::editor::{self, Viewport};

use crate::app::{App, EDITOR_ID, Message, shortcut};
use crate::editor::Document;
use crate::theme;

const GUTTER: f32 = 14.0;
const THUMB: f32 = 7.0;
const MIN_THUMB: f32 = 24.0;

pub fn area(app: &App) -> Element<'_, Message> {
    let document = app.document();
    let enabled = !app.is_blocked() && app.popup.is_none();
    let mut input = text_editor::TextEditor::new(document.content())
        .id(EDITOR_ID)
        .font(app.preferences.editor_font.resolve())
        .size(app.preferences.font_size.pixels() * f32::from(app.zoom) / 100.0)
        .padding([12, 16])
        .height(Length::Fill)
        .wrapping(if app.wrap {
            iced::widget::text::Wrapping::WordOrGlyph
        } else {
            iced::widget::text::Wrapping::None
        })
        .style(theme::editor_style)
        .key_binding(|press| {
            if !matches!(press.status, text_editor::Status::Focused { .. }) {
                return Binding::from_key_press(press);
            }
            if let Some(command) = shortcut(
                &press.key,
                &press.modified_key,
                press.physical_key,
                press.modifiers,
            ) {
                return Some(Binding::Custom(Message::Command(command)));
            }
            if press.modifiers.control()
                && let Key::Named(key::Named::Home | key::Named::End) = press.key
            {
                let motion = if press.key == Key::Named(key::Named::Home) {
                    Motion::DocumentStart
                } else {
                    Motion::DocumentEnd
                };
                return Some(Binding::Custom(Message::Editor(
                    if press.modifiers.shift() {
                        Action::Select(motion)
                    } else {
                        Action::Move(motion)
                    },
                )));
            }
            Binding::from_key_press(press)
        });
    if enabled {
        input = input
            .on_action(Message::Editor)
            .on_drag(|editor, point, delta| {
                editor
                    .drag(point, delta)
                    .then_some(Message::EditorSelectionChanged)
            });
    }
    if app.search.visible && !app.search.results.ranges.is_empty() {
        let results = &app.search.results;
        input = input.decorate(move |editor, renderer: &mut Renderer, scheme, bounds| {
            let colors = theme::tokens(scheme);
            let native = editor.buffer();
            let scroll = native.scroll().horizontal;
            let translation = bounds.position() - Point::ORIGIN;
            let ranges = &results.ranges;
            let mut matches = Vec::new();
            let mut current = Vec::new();
            for run in native.layout_runs() {
                let start = document.line_start(run.line_i);
                let visible = editor::visible_glyphs(&run, scroll, scroll + bounds.width);
                let Some(from) = visible.iter().map(|glyph| glyph.start).min() else {
                    continue;
                };
                let to = visible.iter().map(|glyph| glyph.end).max().unwrap_or(from);
                let first = ranges.before(start + from);
                for (index, range) in ranges
                    .iter()
                    .enumerate()
                    .skip(first)
                    .take_while(|(_, range)| range.start < start + to)
                {
                    let covered =
                        range.start.saturating_sub(start)..range.end.min(start + to) - start;
                    let target = if results.current == Some(index) {
                        &mut current
                    } else {
                        &mut matches
                    };
                    editor::visit_range(&run, scroll, bounds.width, covered, |region| {
                        if let Some(bounds) = bounds.intersection(&(region + translation)) {
                            target.push(bounds);
                        }
                    });
                }
            }
            renderer.fill_editor_highlights(matches, colors.search_match);
            renderer.fill_editor_highlights(current, colors.search_current);
        });
    }

    Element::new(EditorArea {
        input: input.into(),
        document,
        wrap: app.wrap,
        enabled,
        scroll_frame_at: app.scroll_frame_at(),
    })
}

struct EditorArea<'a> {
    input: Element<'a, Message>,
    document: &'a Document,
    wrap: bool,
    enabled: bool,
    scroll_frame_at: Option<Instant>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Vertical,
    Horizontal,
}

#[derive(Default)]
struct ScrollState {
    drag: Option<(Axis, f32)>,
    hover: Option<Axis>,
    shift: bool,
    selecting: bool,
}

#[derive(Clone, Copy)]
struct Bar {
    axis: Axis,
    track: Rectangle,
    thumb: Rectangle,
    maximum: f32,
}

impl Bar {
    fn new(axis: Axis, track: Rectangle, extent: f32, viewport: f32, offset: f32) -> Option<Self> {
        let maximum = extent - viewport;
        let length = axis.length(track.size());
        if maximum <= 0.5 || viewport <= 0.0 || length <= 0.0 {
            return None;
        }
        let thumb_length = (length * viewport / extent).clamp(MIN_THUMB.min(length), length);
        let start = (length - thumb_length) * (offset / maximum).clamp(0.0, 1.0);
        let thumb = match axis {
            Axis::Vertical => Rectangle {
                x: track.x + (GUTTER - THUMB) / 2.0,
                y: track.y + start,
                width: THUMB,
                height: thumb_length,
            },
            Axis::Horizontal => Rectangle {
                x: track.x + start,
                y: track.y + (GUTTER - THUMB) / 2.0,
                width: thumb_length,
                height: THUMB,
            },
        };
        Some(Self {
            axis,
            track,
            thumb,
            maximum,
        })
    }

    fn thumb_hit(self, point: Point) -> bool {
        self.track.contains(point)
            && self.axis.coord(point) >= self.axis.coord(self.thumb.position())
            && self.axis.coord(point)
                <= self.axis.coord(self.thumb.position()) + self.axis.length(self.thumb.size())
    }

    fn offset(self, point: Point, grab: f32) -> f32 {
        let thumb = self.axis.length(self.thumb.size());
        let travel = (self.axis.length(self.track.size()) - thumb).max(1.0);
        let offset = self.axis.coord(point) - self.axis.coord(self.track.position()) - thumb * grab;
        (offset / travel).clamp(0.0, 1.0) * self.maximum
    }
}

impl Axis {
    fn length(self, size: Size) -> f32 {
        match self {
            Self::Vertical => size.height,
            Self::Horizontal => size.width,
        }
    }

    fn coord(self, point: Point) -> f32 {
        match self {
            Self::Vertical => point.y,
            Self::Horizontal => point.x,
        }
    }
}

impl EditorArea<'_> {
    fn bars(&self, bounds: Rectangle, view: Viewport) -> [Option<Bar>; 2] {
        let vertical = Rectangle {
            x: bounds.x + bounds.width - GUTTER,
            y: bounds.y + 12.0,
            width: GUTTER,
            height: view.size.height,
        };
        let horizontal = Rectangle {
            x: bounds.x + 16.0,
            y: bounds.y + bounds.height - GUTTER,
            width: view.size.width,
            height: GUTTER,
        };
        [
            Bar::new(
                Axis::Vertical,
                vertical,
                view.content.height,
                view.size.height,
                view.offset.y,
            ),
            if self.wrap {
                None
            } else {
                Bar::new(
                    Axis::Horizontal,
                    horizontal,
                    view.content.width,
                    view.size.width,
                    view.offset.x,
                )
            },
        ]
    }
}

impl Widget<Message, Theme, Renderer> for EditorArea<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ScrollState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ScrollState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(self.input.as_widget())]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.children[0].diff(self.input.as_widget());
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let bounds = limits.max();
        let gutter = Size::new(GUTTER, if self.wrap { 0.0 } else { GUTTER });
        let editor = self.input.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &limits.shrink(gutter),
        );
        layout::Node::with_children(bounds, vec![editor])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.input.as_widget_mut().operate(
                &mut tree.children[0],
                layout.children().next().expect("editor"),
                renderer,
                operation,
            );
        });
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        scheme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let colors = theme::tokens(scheme);
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                ..renderer::Quad::default()
            },
            colors.editor,
        );
        self.input.as_widget().draw(
            &tree.children[0],
            renderer,
            scheme,
            style,
            layout.children().next().expect("editor"),
            cursor,
            viewport,
        );
        let state = tree.state.downcast_ref::<ScrollState>();
        for bar in self
            .bars(bounds, self.document.viewport())
            .into_iter()
            .flatten()
        {
            let color = if state.drag.is_some_and(|(axis, _)| axis == bar.axis) {
                colors.scroll_active
            } else if state.hover == Some(bar.axis) {
                colors.scroll_hover
            } else {
                colors.scroll_thumb
            };
            renderer.fill_quad(
                renderer::Quad {
                    bounds: bar.thumb,
                    border: iced::Border::default().rounded(THUMB / 2.0),
                    ..renderer::Quad::default()
                },
                color,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<ScrollState>();
        let bounds = layout.bounds();
        let pointer = cursor.position();
        let view = self.document.viewport();
        if !self.enabled || matches!(event, Event::Window(window::Event::Unfocused)) {
            state.drag = None;
            state.hover = None;
            state.shift = false;
            state.selecting = false;
        } else if let Event::Window(window::Event::RedrawRequested(at)) = event {
            if let Some(next) = self.scroll_frame_at {
                if *at >= next {
                    // Winit processes widget messages before drawing this frame.
                    shell.publish(Message::ScrollFrame(*at));
                } else {
                    shell.request_redraw_at(next);
                }
            }
        } else {
            let bars = self.bars(bounds, view);
            let hovered = pointer.and_then(|point| {
                bars.into_iter()
                    .flatten()
                    .find(|bar| bar.track.contains(point))
            });
            let mut next = view.offset;
            match event {
                Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                    state.shift = modifiers.shift();
                }
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                    if hovered.is_some() =>
                {
                    let (Some(bar), Some(point)) = (hovered, pointer) else {
                        unreachable!()
                    };
                    if bar.thumb_hit(point) {
                        let grab = (bar.axis.coord(point) - bar.axis.coord(bar.thumb.position()))
                            / bar.axis.length(bar.thumb.size());
                        state.drag = Some((bar.axis, grab));
                        shell.publish(Message::InterruptScroll);
                    } else {
                        let direction =
                            (bar.axis.coord(point) - bar.axis.coord(bar.thumb.position())).signum();
                        let page = match bar.axis {
                            Axis::Vertical => Vector::new(0.0, direction * view.size.height),
                            Axis::Horizontal => Vector::new(direction * view.size.width, 0.0),
                        };
                        shell.publish(Message::EditorScrollBy(page, true));
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                    state.selecting = cursor.is_over(bounds);
                }
                Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    let axis = hovered.map(|bar| bar.axis);
                    if state.hover != axis {
                        state.hover = axis;
                        shell.request_redraw();
                    }
                    if let Some((axis, grab)) = state.drag
                        && let Some(bar) = bars.into_iter().flatten().find(|bar| bar.axis == axis)
                        && let Some(point) = pointer
                    {
                        match axis {
                            Axis::Vertical => next.y = bar.offset(point, grab),
                            Axis::Horizontal => next.x = bar.offset(point, grab),
                        }
                        shell.capture_event();
                    }
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                    if state.drag.take().is_some() =>
                {
                    shell.request_redraw();
                    shell.capture_event();
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    state.selecting = false;
                }
                Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                    let (distance, discrete) = match delta {
                        mouse::ScrollDelta::Lines { x, y } => (
                            Vector::new(*x, *y) * (view.line_height * 3.0),
                            (x.round() - x).abs() < 0.01 && (y.round() - y).abs() < 0.01,
                        ),
                        mouse::ScrollDelta::Pixels { x, y } => (Vector::new(*x, *y), false),
                    };
                    let delta = if state.shift && !self.wrap {
                        Vector::new(-distance.x - distance.y, 0.0)
                    } else {
                        distance * -1.0
                    };
                    shell.publish(Message::EditorScrollBy(delta, discrete && !state.selecting));
                    shell.capture_event();
                }
                _ => {}
            }
            next.x = next
                .x
                .clamp(0.0, (view.content.width - view.size.width).max(0.0));
            next.y = next
                .y
                .clamp(0.0, (view.content.height - view.size.height).max(0.0));
            if next != view.offset {
                shell.publish(Message::EditorScroll(next.x, next.y));
            }
            if shell.is_event_captured() {
                return;
            }
        }
        self.input.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().expect("editor"),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.enabled
            && self
                .bars(layout.bounds(), self.document.viewport())
                .into_iter()
                .flatten()
                .any(|bar| cursor.is_over(bar.track))
        {
            return mouse::Interaction::Pointer;
        }
        self.input.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().expect("editor"),
            cursor,
            viewport,
            renderer,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_thumb_maps_viewport_and_clamps_to_track() {
        let track = Rectangle {
            x: 0.0,
            y: 10.0,
            width: GUTTER,
            height: 200.0,
        };
        assert!(Bar::new(Axis::Vertical, track, 100.0, 200.0, 0.0).is_none());
        let bar = Bar::new(Axis::Vertical, track, 1000.0, 200.0, 400.0).unwrap();
        assert_eq!(bar.thumb.height, 40.0);
        assert_eq!(bar.thumb.y, 90.0);
        assert!(bar.thumb_hit(Point::new(0.5, 105.0)));
        assert_eq!(bar.offset(Point::new(9.0, 110.0), 0.5), 400.0);
        assert_eq!(bar.offset(Point::new(9.0, -40.0), 0.5), 0.0);
        assert_eq!(bar.offset(Point::new(9.0, 350.0), 0.5), 800.0);
        let tiny = Bar::new(Axis::Vertical, track, 10_000.0, 200.0, 0.0).unwrap();
        assert_eq!(tiny.thumb.height, MIN_THUMB);
    }
}
