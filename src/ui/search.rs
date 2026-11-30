use iced::widget::{Space, button, column, container, row, text, text_input};
use iced::{Alignment, Element, Fill, Length};

use crate::app::{App, Choice, Command, FIND_INPUT, GOTO_INPUT, Message, SearchMessage};
use crate::editor::logical_line;
use crate::theme;

pub fn panel(app: &App) -> Element<'_, Message> {
    let find = &app.search;
    let count = find.results.ranges.len();
    let ready = find.results.current.is_some();
    let count_label = find.results.current.map_or_else(
        || {
            if find.query.is_empty() {
                "0 matches".to_owned()
            } else {
                "No matches".to_owned()
            }
        },
        |current| format!("{} of {count}", current + 1),
    );
    let options = find.options;
    let input = field("Find text", &find.query, SearchMessage::Query)
        .id(FIND_INPUT)
        .on_submit(Message::Search(SearchMessage::Step(false)));
    let first = row![
        icon(
            if find.expanded { "⌄" } else { "›" },
            if find.expanded {
                "Collapse Replace"
            } else {
                "Expand Replace"
            },
            Some(SearchMessage::Expand),
            false
        ),
        input,
        icon(
            "Aa",
            "Match case",
            Some(SearchMessage::MatchCase),
            options.case_sensitive
        ),
        icon(
            "Ab",
            "Whole word",
            Some(SearchMessage::WholeWord),
            options.whole_word
        ),
        container(
            text(count_label)
                .size(theme::UI_SMALL)
                .wrapping(iced::widget::text::Wrapping::None)
                .color(theme::tokens(&theme::appearance(app)).secondary)
        )
        .width(112)
        .align_x(Alignment::Center),
        icon(
            "↑",
            "Previous match (Shift+F3)",
            ready.then_some(SearchMessage::Step(true)),
            false
        ),
        icon(
            "↓",
            "Next match (F3)",
            ready.then_some(SearchMessage::Step(false)),
            false
        ),
        icon("×", "Close Find (Esc)", Some(SearchMessage::Close), false),
    ]
    .align_y(Alignment::Center)
    .spacing(4);
    let mut contents = column![first].spacing(4);
    if find.expanded {
        let replace = field(
            "Replace with",
            &find.replacement,
            SearchMessage::Replacement,
        );
        let replace = if ready {
            replace.on_submit(Message::Search(SearchMessage::Apply(false)))
        } else {
            replace
        };
        contents = contents.push(
            row![
                Space::new().width(30),
                replace,
                control(
                    "Replace",
                    ready.then_some(Message::Search(SearchMessage::Apply(false)))
                ),
                control(
                    "Replace all",
                    ready.then_some(Message::Search(SearchMessage::Apply(true)))
                ),
            ]
            .align_y(Alignment::Center)
            .spacing(4),
        );
    }
    column![
        container(contents)
            .padding([5, 10])
            .width(Fill)
            .style(|scheme| container::Style::default().background(theme::tokens(scheme).chrome)),
        super::divider(),
    ]
    .into()
}

pub fn goto(app: &App) -> Element<'_, Message> {
    let lines = app.document().line_count();
    let valid = logical_line(&app.search.line, lines).is_some();
    let limit = if lines == 1 {
        "1 line".to_owned()
    } else {
        format!("1–{lines} · {lines} lines")
    };
    let go = Message::Search(SearchMessage::Go);
    let input = field("Line number", &app.search.line, SearchMessage::Line).id(GOTO_INPUT);
    let input = if valid {
        input.on_submit(go.clone())
    } else {
        input
    };
    container(
        column![
            text("Go to Line").size(19),
            row![input, text(limit).size(theme::UI_SMALL)]
                .align_y(Alignment::Center)
                .spacing(10),
            row![
                Space::new().width(Fill),
                control("Cancel", Some(Message::Confirm(Choice::Cancel))),
                control("Go", valid.then_some(go)),
            ]
            .spacing(6),
        ]
        .spacing(10),
    )
    .width(340)
    .padding(16)
    .style(theme::panel)
    .into()
}

fn field<'a>(
    placeholder: &str,
    value: &str,
    changed: fn(String) -> SearchMessage,
) -> iced::widget::TextInput<'a, Message> {
    text_input(placeholder, value)
        .on_input(move |value| Message::Search(changed(value)))
        .on_escape(Message::Command(Command::Dismiss))
        .size(theme::UI_TEXT)
        .padding([4, 8])
        .width(Fill)
        .style(|scheme, status| {
            let colors = theme::tokens(scheme);
            iced::widget::text_input::Style {
                background: colors.editor.into(),
                border: iced::Border {
                    color: match status {
                        iced::widget::text_input::Status::Focused { .. } => colors.accent,
                        iced::widget::text_input::Status::Hovered => colors.muted,
                        _ => colors.border,
                    },
                    width: 1.0,
                    radius: 4.0.into(),
                },
                icon: colors.secondary,
                placeholder: colors.secondary,
                value: colors.primary,
                selection: colors.search_current,
            }
        })
}

fn control(label: &str, message: Option<Message>) -> iced::widget::Button<'_, Message> {
    button(
        text(label)
            .size(theme::UI_TEXT)
            .line_height(theme::UI_LINE_HEIGHT),
    )
    .padding([3, 9])
    .on_press_maybe(message)
    .style(|scheme, status| theme::action(scheme, false, status))
}

fn icon<'a>(
    label: &'a str,
    hint: &'a str,
    command: Option<SearchMessage>,
    selected: bool,
) -> Element<'a, Message> {
    super::hint(
        button(text(label).size(theme::UI_TEXT).align_x(Alignment::Center))
            .width(Length::Fixed(28.0))
            .height(Length::Fixed(24.0))
            .padding(0)
            .on_press_maybe(command.map(Message::Search))
            .style(move |scheme, status| theme::action(scheme, selected, status)),
        hint,
    )
    .into()
}
