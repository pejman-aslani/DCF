use crate::app::Message;
use crate::locale::text;
use crate::theme;
use crate::ui::components::{self, hrow};
use crate::ui::icons;
use crate::ui::modals::overlay;
use iced::widget::{column, container};
use iced::{Element, Length};

/// Destructive-action confirmation overlay (currently used for container removal).
pub fn view<'a>(container_id: &'a str, container_name: &'a str) -> Element<'a, Message> {
    let p = theme::palette();

    let header = hrow(
        10,
        vec![
            components::icon_badge(icons::WARNING, p.status_error),
            column![
                text("Remove container").size(17).color(p.text_primary),
                text(format!("{} \"{container_name}\"", crate::locale::translate("container")))
                    .size(10)
                    .color(p.text_muted),
            ]
            .spacing(2)
            .into(),
            components::spacer(),
            components::action_button(
                icons::CLOSE,
                "Close",
                components::ButtonKind::Ghost,
                Some(Message::CancelRemove),
            ),
        ],
    );

    let warning = container(
        hrow(
            9,
            vec![
                text(icons::WARNING).size(14).color(p.status_error).into(),
                column![
                    text("This action cannot be undone.").size(12).color(p.status_error),
                    text(format!(
                        "\"{container_name}\" will be force-removed. Running processes are killed and the container cannot be restored."
                    ))
                    .size(11)
                    .color(p.text_muted),
                    text("Images, volumes and networks are not affected.")
                        .size(11)
                        .color(p.text_muted),
                ]
                .spacing(3)
                .into(),
            ],
        )
        .width(Length::Fill),
    )
    .padding(12)
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(theme::with_alpha(p.status_error, 0.10).into()),
        border: iced::Border {
            color: theme::with_alpha(p.status_error, 0.45),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    });

    let footer = hrow(
        8,
        vec![
            components::spacer(),
            components::action_button(
                icons::CLOSE,
                "Cancel",
                components::ButtonKind::Secondary,
                Some(Message::CancelRemove),
            ),
            components::action_button(
                icons::REMOVE,
                "Remove",
                components::ButtonKind::Danger,
                Some(Message::ConfirmRemove(container_id.to_string())),
            ),
        ],
    );

    let card = container(
        column![header, warning, components::divider(), footer].spacing(12),
    )
    .padding(20)
    .width(Length::Fixed(460.0))
    .style(theme::surface_card);

    overlay(card.into())
}
