use crate::locale::text;
pub mod backup;
pub mod clone;
pub mod confirm;
pub mod connect;
pub mod detail;
pub mod logs;

use crate::app::Message;
use crate::theme;
use iced::widget::{button, container};
use iced::{Color, Element, Length};

/// Centers a modal card above a dimmed backdrop.
pub fn overlay<'a>(card: Element<'a, Message>) -> Element<'a, Message> {
    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(|_| container::Style {
            background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.68).into()),
            ..Default::default()
        })
        .into()
}

/// A small toggle chip used for modal options and tab strips.
pub fn toggle<'a>(label: &'a str, active: bool, on_press: Message) -> Element<'a, Message> {
    button(text(label).size(14))
        .padding([8, 12])
        .style(theme::nav_button(active))
        .on_press(on_press)
        .into()
}

/// Label/value block used across the detail and backup modals.
pub fn info<'a>(label: &'a str, value: impl Into<String>) -> Element<'a, Message> {
    let value = value.into();
    iced::widget::column![
        text(label).size(11).color(theme::palette().text_muted),
        text(value).size(13).color(theme::palette().text_primary),
    ]
    .spacing(2)
    .into()
}

pub fn muted(value: impl Into<String>) -> Element<'static, Message> {
    let value = value.into();
    text(value).size(13).color(theme::palette().text_muted).into()
}

pub fn error_banner(message: impl Into<String>) -> Element<'static, Message> {
    let message = message.into();
    container(text(message).size(13).color(theme::palette().status_error))
        .padding([8, 12])
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(
                Color::from_rgba(
                    theme::palette().status_error.r,
                    theme::palette().status_error.g,
                    theme::palette().status_error.b,
                    0.12,
                )
                .into(),
            ),
            border: iced::Border {
                color: Color::from_rgba(
                    theme::palette().status_error.r,
                    theme::palette().status_error.g,
                    theme::palette().status_error.b,
                    0.5,
                ),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        })
        .into()
}

pub fn success_banner(message: impl Into<String>) -> Element<'static, Message> {
    let message = message.into();
    container(text(message).size(13).color(theme::palette().status_running))
        .padding([8, 12])
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(
                Color::from_rgba(
                    theme::palette().status_running.r,
                    theme::palette().status_running.g,
                    theme::palette().status_running.b,
                    0.12,
                )
                .into(),
            ),
            border: iced::Border {
                color: Color::from_rgba(
                    theme::palette().status_running.r,
                    theme::palette().status_running.g,
                    theme::palette().status_running.b,
                    0.5,
                ),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        })
        .into()
}
