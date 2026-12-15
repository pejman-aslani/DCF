use crate::locale::text;
use crate::app::Message;
use crate::theme;
use iced::widget::{button, column, container, row,  Space};
use iced::{Alignment, Element, Length};

/// Destructive-action confirmation overlay (currently used for container removal).
pub fn view<'a>(container_id: &'a str, container_name: &'a str) -> Element<'a, Message> {
    let card = container(
        column![
            row![
                text("Remove container").size(19).color(theme::palette().text_primary),
                Space::with_width(Length::Fill),
                button(text("Close").size(13))
                    .padding([8, 12])
                    .style(theme::secondary_button)
                    .on_press(Message::CancelRemove),
            ]
            .align_y(Alignment::Center),
            text(format!(
                "\"{container_name}\" will be force-removed. Running processes are killed and the container cannot be restored."
            ))
            .size(13)
            .color(theme::palette().text_muted),
            text("Images, volumes and networks are not affected.")
                .size(12)
                .color(theme::palette().text_muted),
            row![
                Space::with_width(Length::Fill),
                button(text("Cancel").size(13))
                    .padding([9, 16])
                    .style(theme::secondary_button)
                    .on_press(Message::CancelRemove),
                button(text("Remove").size(13))
                    .padding([9, 18])
                    .style(theme::danger_button)
                    .on_press(Message::ConfirmRemove(container_id.to_string())),
            ]
            .spacing(10),
        ]
        .spacing(14),
    )
    .padding(24)
    .width(Length::Fixed(440.0))
    .style(theme::surface_card);

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(|_| container::Style {
            background: Some(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.65).into()),
            ..Default::default()
        })
        .into()
}
