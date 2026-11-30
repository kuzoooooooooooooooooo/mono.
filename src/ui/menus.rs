use iced::widget::{
    Space, button, column, container, mouse_area, opaque, responsive, row, stack, text,
};
use iced::{Alignment, Element, Fill, Padding, Size};
use std::time::Instant;

use crate::app::{
    App, Category, MenuAction, MenuItem, Message, Panel, Popup, PopupKind, categories,
};
use crate::theme;

const TOP: f32 = super::chrome::HEIGHT + 1.0;
const INSET: f32 = 6.0;
const ROOT_WIDTH: f32 = 108.0;
const MENU_WIDTH: f32 = 224.0;
const ROW_HEIGHT: f32 = 22.0;
const ROW_GAP: f32 = 2.0;
const PANEL_PADDING: f32 = 3.0;

pub fn overlay(app: &App) -> Element<'_, Message> {
    responsive(move |size| {
        let now = Instant::now();
        let mut layers = stack![Space::new().width(Fill).height(Fill)];
        if app.popup.is_some() {
            layers = layers.push(
                mouse_area(Space::new().width(Fill).height(Fill))
                    .on_press(Message::DismissPopup)
                    .on_right_press(Message::DismissPopup)
                    .on_middle_press(Message::DismissPopup),
            );
        }
        for (kind, previous, opacity) in app.motion.popup.departures(now) {
            layers = layers.push(surface(app, kind, previous, size, opacity, false));
        }
        if let Some(popup) = app.popup {
            match popup.kind {
                PopupKind::Main { category } => {
                    let opacity = app.motion.popup.opacity(Panel::Main, now);
                    layers = layers.push(surface(app, Panel::Main, popup, size, opacity, true));
                    if let Some(category) = category {
                        let kind = Panel::Submenu(category);
                        let opacity = app.motion.popup.opacity(kind, now);
                        layers = layers.push(surface(app, kind, popup, size, opacity, true));
                    }
                }
                PopupKind::Tab { id, .. } => {
                    let kind = Panel::Context(id);
                    let opacity = app.motion.popup.opacity(kind, now);
                    layers = layers.push(surface(app, kind, popup, size, opacity, true));
                }
            }
        }
        layers.into()
    })
    .into()
}

fn surface(
    app: &App,
    kind: Panel,
    popup: Popup,
    size: Size,
    opacity: f32,
    interactive: bool,
) -> Element<'_, Message> {
    let (items, width, x, y, category) = match kind {
        Panel::Main => {
            let PopupKind::Main { category } = popup.kind else {
                unreachable!()
            };
            (categories().into(), ROOT_WIDTH, INSET, TOP, category)
        }
        Panel::Submenu(category) => {
            let items = app.commands(category);
            let y = TOP + PANEL_PADDING + category as u8 as f32 * (ROW_HEIGHT + ROW_GAP);
            let max_top = size.height - items.len() as f32 * (ROW_HEIGHT + ROW_GAP) + ROW_GAP
                - 2.0 * PANEL_PADDING
                - INSET;
            (
                items,
                MENU_WIDTH,
                INSET + ROOT_WIDTH - 2.0,
                y.min(max_top).max(INSET),
                None,
            )
        }
        Panel::Context(_) => {
            let PopupKind::Tab {
                x, availability, ..
            } = popup.kind
            else {
                unreachable!()
            };
            let x = x.clamp(INSET, (size.width - MENU_WIDTH - INSET).max(INSET));
            (availability.items(), MENU_WIDTH, x, TOP, None)
        }
    };
    let surface = panel(app, items, width, popup, category, opacity, interactive);
    position(surface, x, y)
}

fn position(element: Element<'_, Message>, left: f32, top: f32) -> Element<'_, Message> {
    container(element)
        .padding(Padding {
            top,
            left,
            ..Padding::ZERO
        })
        .into()
}

fn panel<'a>(
    app: &App,
    items: impl IntoIterator<Item = MenuItem>,
    width: f32,
    popup: Popup,
    category: Option<Category>,
    opacity: f32,
    interactive: bool,
) -> Element<'a, Message> {
    let mut rows = column![].width(Fill).spacing(ROW_GAP);
    for item in items {
        if item.separator_before {
            rows = rows.push(container(super::divider_at_opacity(opacity)).padding([1, 5]));
        }
        let is_category = matches!(item.action, MenuAction::Category(_));
        let parent = category.is_some_and(|category| item.action == MenuAction::Category(category));
        let trailing = if is_category { "›" } else { item.shortcut };
        let action = item.action;
        let enabled = item.enabled;
        let selected = popup.selected == Some(action) && enabled;
        let focused = selected && popup.keyboard_focus;
        let weight = app.motion.menu_weight(action, std::time::Instant::now());
        let label = row![
            text(item.label)
                .size(theme::UI_SMALL)
                .line_height(theme::UI_LINE_HEIGHT),
            Space::new().width(Fill),
            text(trailing)
                .size(theme::UI_SMALL)
                .line_height(theme::UI_LINE_HEIGHT)
                .style(move |scheme| text::Style {
                    color: Some(theme::fade_color(
                        if enabled {
                            theme::small_secondary(scheme)
                        } else {
                            theme::tokens(scheme).muted
                        },
                        opacity
                    )),
                }),
        ]
        .align_y(Alignment::Center);
        let button = button(container(label).center_y(Fill))
            .padding([0, 6])
            .width(Fill)
            .height(ROW_HEIGHT)
            .on_press_maybe((interactive && enabled).then_some(Message::MenuChoose(action)))
            .style(move |scheme, status| {
                let status = if !interactive && enabled {
                    button::Status::Active
                } else {
                    status
                };
                theme::fade_button(
                    theme::menu_item(scheme, selected, weight, focused, parent, status),
                    opacity,
                )
            });
        rows = if interactive && enabled {
            rows.push(mouse_area(button).on_enter(Message::MenuHover(action)))
        } else {
            rows.push(button)
        };
    }
    let content = container(rows)
        .width(width)
        .padding(PANEL_PADDING)
        .style(move |scheme| theme::popup_panel(scheme, opacity));
    if interactive {
        opaque(content)
    } else {
        content.into()
    }
}
