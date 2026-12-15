use crate::locale::text;
use crate::app::Message;
use crate::docker::logs::{LogFilter, LogLine, LogSource, LogTail};
use crate::theme;
use crate::ui::modals::{error_banner, muted, overlay, success_banner, toggle};
use iced::widget::text::Span;
use iced::widget::{
    button, column, container, horizontal_rule, rich_text, row, scrollable, Space,
};
use iced::{Alignment, Color, Element, Font, Length};

/// Identifier of the log body scrollable, used for auto-follow.
pub const SCROLL_ID: &str = "dockforge-logs-scroll";

pub struct LogsState {
    pub container_id: String,
    pub container_name: String,
    pub lines: Vec<LogLine>,
    pub filter: LogFilter,
    pub tail: LogTail,
    pub timestamps: bool,
    pub paused: bool,
    pub search: String,
    pub error: Option<String>,
    pub ended: bool,
    pub saved: Option<String>,
}

impl LogsState {
    pub fn new(container_id: String, container_name: String) -> Self {
        Self {
            container_id,
            container_name,
            lines: Vec::new(),
            filter: LogFilter::All,
            tail: LogTail::Lines500,
            timestamps: true,
            paused: false,
            search: String::new(),
            error: None,
            ended: false,
            saved: None,
        }
    }
}

pub fn view<'a>(state: &'a LogsState) -> Element<'a, Message> {
    let follow_label = if state.paused { "Follow" } else { "Pause" };
    let timestamps_label = if state.timestamps {
        "Timestamps: on"
    } else {
        "Timestamps: off"
    };

    let header = row![
        column![
            text(format!("Logs — {}", state.container_name))
                .size(18)
                .color(theme::palette().text_primary),
            text(format!(
                "{} lines buffered  •  {}",
                state.lines.len(),
                if state.ended {
                    "stream ended".to_string()
                } else if state.paused {
                    "paused — new output is discarded".to_string()
                } else {
                    "following".to_string()
                }
            ))
            .size(11)
            .color(theme::palette().text_muted),
        ]
        .spacing(3),
        Space::with_width(Length::Fill),
        button(text(follow_label).size(13))
            .padding([8, 12])
            .style(theme::nav_button(!state.paused))
            .on_press(Message::LogPauseToggled),
        button(text("Clear").size(13))
            .padding([8, 12])
            .style(theme::secondary_button)
            .on_press(Message::LogClear),
        button(text(timestamps_label).size(13))
            .padding([8, 12])
            .style(theme::secondary_button)
            .on_press(Message::LogTimestampsToggled(!state.timestamps)),
        button(text("Export .log").size(13))
            .padding([8, 12])
            .style(theme::secondary_button)
            .on_press(Message::ExportLogs),
        button(text("Close").size(13))
            .padding([8, 12])
            .style(theme::secondary_button)
            .on_press(Message::CloseLogs),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut tails = row![].spacing(6);
    for option in LogTail::ALL {
        tails = tails.push(
            button(text(option.label()).size(13))
                .padding([8, 12])
                .style(theme::nav_button(option == state.tail))
                .on_press(Message::LogTailChanged(option)),
        );
    }

    let mut filters = row![].spacing(6);
    for option in LogFilter::ALL {
        filters = filters.push(toggle(option.label(), option == state.filter, Message::LogFilterChanged(option)));
    }

    let controls = row![
        text("TAIL").size(9).color(theme::palette().text_muted),
        tails,
        Space::with_width(Length::Fixed(18.0)),
        text("STREAM").size(9).color(theme::palette().text_muted),
        filters,
        Space::with_width(Length::Fill),
        crate::locale::text_input("Search logs…", &state.search)
            .on_input(Message::LogSearchChanged)
            .padding(8)
            .width(Length::Fixed(260.0))
            .style(theme::dark_input),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut body = column![].spacing(10);

    if let Some(saved) = &state.saved {
        body = body.push(success_banner(saved.clone()));
    }
    if let Some(err) = &state.error {
        body = body.push(error_banner(err.clone()));
    }

    let query = state.search.trim().to_ascii_lowercase();
    let mut list = column![].spacing(1);
    let mut shown = 0usize;
    for line in &state.lines {
        if !line.source.passes(state.filter) {
            continue;
        }
        if !query.is_empty() && !line.plain.to_ascii_lowercase().contains(&query) {
            continue;
        }
        list = list.push(line_element(line, &query));
        shown += 1;
    }

    if shown == 0 {
        body = body.push(container(muted("No log lines to display yet.")).padding(18));
    } else {
        body = body.push(
            container(scrollable(list).id(scrollable::Id::new(SCROLL_ID)))
                .padding(10)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style {
                    background: Some(theme::palette().bg_primary.into()),
                    border: iced::Border {
                        color: theme::palette().border_subtle,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                }),
        );
    }

    let inner = column![header, horizontal_rule(1), controls, body]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill);

    let card = container(inner)
        .padding(18)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::surface_card);

    overlay(container(card).padding(26).into())
}

fn line_element<'a>(line: &'a LogLine, query: &str) -> Element<'a, Message> {
    let mut spans: Vec<Span<'a, Message, Font>> = Vec::new();

    if let Some(timestamp) = &line.timestamp {
        spans.push(
            Span::new(timestamp.as_str())
                .size(11)
                .font(Font::MONOSPACE)
                .color(theme::palette().text_muted),
        );
        spans.push(Span::new(" ").font(Font::MONOSPACE));
    }

    let source_color = match line.source {
        LogSource::Stderr => theme::palette().status_error,
        LogSource::Stdout => theme::palette().status_running,
        LogSource::Console => theme::palette().accent_cyan,
    };
    spans.push(
        Span::new(format!("{} ", line.source.label()))
            .size(10)
            .font(Font::MONOSPACE)
            .color(source_color),
    );

    if line.segments.is_empty() {
        push_text(&mut spans, &line.plain, None, false, query);
    } else {
        for segment in &line.segments {
            push_text(
                &mut spans,
                &segment.text,
                segment.color,
                segment.bold,
                query,
            );
        }
    }

    rich_text(spans)
        .size(12)
        .font(Font::MONOSPACE)
        .width(Length::Fill)
        .into()
}

/// Splits a fragment on the case-insensitive search needle, applying a
/// warning-colored background to every match.
fn push_text<'a>(
    spans: &mut Vec<Span<'a, Message, Font>>,
    text: &'a str,
    color: Option<Color>,
    bold: bool,
    query: &str,
) {
    if text.is_empty() {
        return;
    }

    let color = color.unwrap_or(theme::palette().text_primary);
    let font = if bold {
        Font {
            weight: iced::font::Weight::Bold,
            ..Font::MONOSPACE
        }
    } else {
        Font::MONOSPACE
    };

    if query.is_empty() {
        spans.push(Span::new(text).font(font).size(12).color(color));
        return;
    }

    let haystack = text.to_ascii_lowercase();
    let needle = query.to_ascii_lowercase();
    let mut cursor = 0usize;

    while let Some(offset) = haystack[cursor..].find(&needle) {
        let start = cursor + offset;
        let end = start + needle.len();

        if start > cursor {
            spans.push(
                Span::new(&text[cursor..start])
                    .font(font)
                    .size(12)
                    .color(color),
            );
        }

        spans.push(
            Span::new(&text[start..end])
                .font(font)
                .size(12)
                .color(theme::palette().bg_primary)
                .background(Color::from_rgb(0.98, 0.75, 0.14)),
        );

        cursor = end;
    }

    if cursor < text.len() {
        spans.push(
            Span::new(&text[cursor..])
                .font(font)
                .size(12)
                .color(color),
        );
    }
}
