use crate::locale::text;
use crate::app::Message;
use crate::docker::volumes::VolumeInfo;
use crate::theme;
use crate::ui::charts::format_bytes;
use iced::widget::{button, column, container, row, scrollable,  Space};
use iced::{Alignment, Element, Length};

#[derive(Default)]
pub struct VolumesState {
    pub volumes: Vec<VolumeInfo>,
    pub loading: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub new_name: String,
    pub new_driver: String,
    pub busy: bool,
}

pub fn view(state: &VolumesState) -> Element<'_, Message> {
    let used_bytes: i64 = state
        .volumes
        .iter()
        .filter_map(|volume| volume.size_bytes)
        .sum();

    let header = row![
        column![
            text("Volumes").size(26).color(theme::palette().text_primary),
            text(format!(
                "{} volumes  •  {} used",
                state.volumes.len(),
                format_bytes(used_bytes.max(0) as u64)
            ))
            .size(13)
            .color(theme::palette().text_muted),
        ]
        .spacing(4),
        Space::with_width(Length::Fill),
        button(text("Prune").size(13))
            .padding([9, 16])
            .style(theme::secondary_button)
            .on_press(Message::PruneVolumes),
        button(text("Refresh").size(13))
            .padding([9, 16])
            .style(theme::secondary_button)
            .on_press(Message::RefreshVolumes),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let create_bar = row![
        text("NEW VOLUME").size(9).color(theme::palette().text_muted),
        crate::locale::text_input("Volume name…", &state.new_name)
            .on_input(Message::VolumeNameChanged)
            .on_submit(Message::CreateVolume)
            .padding(8)
            .width(Length::Fixed(220.0))
            .style(theme::dark_input),
        crate::locale::text_input("Driver (default: local)", &state.new_driver)
            .on_input(Message::VolumeDriverChanged)
            .padding(8)
            .width(Length::Fixed(170.0))
            .style(theme::dark_input),
        if state.busy {
            button(text("Creating…").size(13))
                .padding([8, 14])
                .style(theme::secondary_button)
        } else {
            button(text("Create").size(13))
                .padding([8, 14])
                .style(theme::primary_button)
                .on_press(Message::CreateVolume)
        },
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut body = column![].spacing(12);

    if let Some(notice) = &state.notice {
        body = body.push(banner(notice.clone(), theme::palette().status_running));
    }
    if let Some(err) = &state.error {
        body = body.push(banner(err.clone(), theme::palette().status_error));
    }

    if state.loading && state.volumes.is_empty() {
        body = body.push(
            text("Loading volumes…")
                .size(13)
                .color(theme::palette().accent_cyan),
        );
    } else if state.volumes.is_empty() {
        body = body.push(
            text("No volumes found on this host.")
                .size(13)
                .color(theme::palette().text_muted),
        );
    }

    for volume in &state.volumes {
        body = body.push(volume_row(volume));
    }

    column![
        header,
        container(create_bar)
            .padding(12)
            .width(Length::Fill)
            .style(theme::elevated_card),
        scrollable(body).height(Length::Fill),
    ]
    .spacing(14)
    .padding(24)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn volume_row<'a>(volume: &'a VolumeInfo) -> Element<'a, Message> {
    let size = volume
        .size_bytes
        .map(|bytes| format_bytes(bytes.max(0) as u64))
        .unwrap_or_else(|| "unknown".to_string());
    let refs = volume
        .ref_count
        .map(|count| count.to_string())
        .unwrap_or_else(|| "?".to_string());

    let usage_badge = if volume.in_use() {
        badge(format!("IN USE ({refs})"), theme::palette().status_running)
    } else if volume.ref_count.is_some() {
        badge("UNUSED".to_string(), theme::palette().text_muted)
    } else {
        badge("UNKNOWN".to_string(), theme::palette().text_muted)
    };

    container(
        row![
            column![
                row![
                    text(&volume.name).size(14).color(theme::palette().text_primary),
                    usage_badge,
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                row![
                    text(format!("driver {}", volume.driver))
                        .size(10)
                        .color(theme::palette().text_muted),
                    text(format!("  •  size {size}"))
                        .size(10)
                        .color(theme::palette().text_muted),
                    text(format!("  •  scope {}", volume.scope))
                        .size(10)
                        .color(theme::palette().text_muted),
                    text(format!(
                        "  •  created {}",
                        volume.created_at.as_deref().unwrap_or("-")
                    ))
                    .size(10)
                    .color(theme::palette().text_muted),
                ],
                text(&volume.mountpoint)
                    .size(10)
                    .font(iced::Font::MONOSPACE)
                    .color(theme::palette().text_muted),
                label_chips(&volume.labels),
            ]
            .spacing(5)
            .width(Length::Fill),
            button(text("Backup").size(13))
                .padding([8, 12])
                .style(theme::secondary_button)
                .on_press(Message::BackupVolume(volume.name.clone())),
            button(text("Remove").size(13))
                .padding([8, 12])
                .style(theme::danger_button)
                .on_press(Message::RemoveVolume(volume.name.clone())),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::surface_card)
    .into()
}

fn label_chips(labels:&[(String,String)]) -> Element<'_,Message> {
    let mut chips=row![].spacing(5);
    if labels.is_empty() { return text("no labels").size(9).color(theme::palette().text_muted).into(); }
    for (key,value) in labels.iter().take(5) {
        let short=key.rsplit('.').next().unwrap_or(key);
        chips=chips.push(container(text(format!("{short}={value}")).size(9).color(theme::palette().text_muted)).padding([2,5]).style(theme::elevated_card));
    }
    if labels.len()>5 { chips=chips.push(text(format!("+{} labels",labels.len()-5)).size(9).color(theme::palette().text_muted)); }
    chips.into()
}

fn badge(label: String, color: iced::Color) -> Element<'static, Message> {
    container(text(label).size(9).color(color))
        .padding([3, 7])
        .style(theme::badge_style(color))
        .into()
}

fn banner<'a>(message: String, color: iced::Color) -> Element<'a, Message> {
    container(text(message).size(12).color(color))
        .padding([8, 12])
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(iced::Color::from_rgba(color.r, color.g, color.b, 0.12).into()),
            border: iced::Border {
                color: iced::Color::from_rgba(color.r, color.g, color.b, 0.5),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        })
        .into()
}
