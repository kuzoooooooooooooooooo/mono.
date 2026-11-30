use iced::widget::{
    Space, button, column, container, mouse_area, opaque, responsive, row, stack, text,
};
use iced::{Alignment, Element, Fill, Padding};

use crate::app::{App, Category, MenuAction, MenuItem, Message, Popup, PopupKind, categories};
use crate::theme;

const TOP: f32 = super::chrome::HEIGHT + 1.0;
const INSET: f32 = 6.0;
const ROOT_WIDTH: f32 = 108.0;
const MENU_WIDTH: f32 = 212.0;
const ROW_HEIGHT: f32 = 22.0;
const ROW_GAP: f32 = 2.0;
const PANEL_PADDING: f32 = 3.0;

pub fn overlay(app: &App, popup: Popup) -> Element<'_, Message> {
    responsive(move |size| {
        let backdrop = mouse_area(Space::new().width(Fill).height(Fill))
            .on_press(Message::DismissPopup)
            .on_right_press(Message::DismissPopup)
            .on_middle_press(Message::DismissPopup);
        let mut layers = stack![backdrop];
        match popup.kind {
            PopupKind::Main { category } => {
                layers = layers.push(position(
                    panel(app, categories(), ROOT_WIDTH, popup, category),
                    INSET,
                    TOP,
                ));
                if let Some(category) = category {
                    let items = app.commands(category);
                    let top = TOP + PANEL_PADDING + category as u8 as f32 * (ROW_HEIGHT + ROW_GAP);
                    let max_top = size.height - items.len() as f32 * (ROW_HEIGHT + ROW_GAP)
                        + ROW_GAP
                        - 2.0 * PANEL_PADDING
                        - INSET;
                    layers = layers.push(position(
                        panel(app, items, MENU_WIDTH, popup, None),
                        INSET + ROOT_WIDTH - 2.0,
                        top.min(max_top).max(INSET),
                    ));
                }
            }
            PopupKind::Tab { id, x } => {
                let items = app.tab_items(id);
                let left = x.clamp(INSET, (size.width - MENU_WIDTH - INSET).max(INSET));
                layers = layers.push(position(
                    panel(app, items, MENU_WIDTH, popup, None),
                    left,
                    TOP,
                ));
            }
        }
        layers.into()
    })
    .into()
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
) -> Element<'a, Message> {
    let mut rows = column![].width(Fill).spacing(ROW_GAP);
    for item in items {
        if item.separator_before {
            rows = rows.push(container(super::divider()).padding([1, 5]));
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
            text(item.label).size(11),
            Space::new().width(Fill),
            text(trailing).size(11).style(move |scheme| text::Style {
                color: Some(if enabled {
                    theme::tokens(scheme).secondary
                } else {
                    theme::tokens(scheme).muted
                }),
            }),
        ]
        .align_y(Alignment::Center);
        let button = button(container(label).center_y(Fill))
            .padding([0, 6])
            .width(Fill)
            .height(ROW_HEIGHT)
            .on_press_maybe(enabled.then_some(Message::MenuChoose(action)))
            .style(move |scheme, status| {
                theme::menu_item(scheme, selected, weight, focused, parent, status)
            });
        rows = if enabled {
            rows.push(mouse_area(button).on_enter(Message::MenuHover(action)))
        } else {
            rows.push(button)
        };
    }
    opaque(
        container(rows)
            .width(width)
            .padding(PANEL_PADDING)
            .style(theme::panel),
    )
}
