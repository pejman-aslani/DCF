use crate::app::Message;
use crate::docker::volumes::VolumeInfo;
use crate::locale::{self, text};
use crate::theme;
use crate::ui::charts::format_bytes;
use crate::ui::components::{self, hrow};
use crate::ui::icons;
use iced::widget::{column, container, scrollable};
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
    let p = theme::palette();
    let used_bytes: i64 = state
        .volumes
        .iter()
        .filter_map(|volume| volume.size_bytes)
        .sum();

    let header = components::page_header(
        icons::VOLUMES,
        "Volumes",
        format!(
            "{} {}  •  {} {}",
            state.volumes.len(),
            locale::translate("Volumes"),
            format_bytes(used_bytes.max(0) as u64),
            locale::translate("used")
        ),
        vec![
            components::action_button(icons::REMOVE, "Prune", components::ButtonKind::Secondary, Some(Message::PruneVolumes)),
            components::action_button(icons::REFRESH, "Refresh", components::ButtonKind::Secondary, Some(Message::RefreshVolumes)),
        ],
    );

    let create_button: Element<'_, Message> = if state.busy {
        components::action_button(icons::ADD, "Creating…", components::ButtonKind::Secondary, None)
    } else {
        components::action_button(icons::ADD, "Create", components::ButtonKind::Primary, Some(Message::CreateVolume))
    };
    let create_bar = hrow(
        8,
        vec![
            text("NEW VOLUME").size(11).color(p.text_muted).into(),
            locale::text_input("Volume name…", &state.new_name)
                .on_input(Message::VolumeNameChanged)
                .on_submit(Message::CreateVolume)
                .padding(7)
                .width(Length::Fixed(220.0))
                .style(theme::dark_input)
                .into(),
            locale::text_input("Driver (default: local)", &state.new_driver)
                .on_input(Message::VolumeDriverChanged)
                .padding(7)
                .width(Length::Fixed(170.0))
                .style(theme::dark_input)
                .into(),
            components::spacer(),
            create_button,
        ],
    );

    let mut body = column![].spacing(10);
    if state.loading || state.busy {
        body = body.push(components::loading_bar_auto(p.accent_cyan));
    }

    if let Some(notice) = &state.notice {
        body = body.push(components::banner(notice.clone(), p.status_running));
    }
    if let Some(err) = &state.error {
        body = body.push(components::banner(err.clone(), p.status_error));
    }

    if state.loading && state.volumes.is_empty() {
        body = body.push(loading_state("Loading volumes…"));
    } else if state.volumes.is_empty() {
        body = body.push(components::empty_state(
            icons::VOLUMES,
            "No volumes found on this host.",
            "Create a named volume to persist container data across restarts.",
            Some(components::action_button(
                icons::REFRESH,
                "Refresh",
                components::ButtonKind::Primary,
                Some(Message::RefreshVolumes),
            )),
        ));
    } else {
        let mut rows = column![].spacing(8);
        for volume in &state.volumes {
            rows = rows.push(volume_row(volume));
        }
        body = body.push(rows);
    }

    column![
        header,
        container(create_bar)
            .padding(10)
            .width(Length::Fill)
            .style(theme::toolbar_style),
        scrollable(body).height(Length::Fill).width(Length::Fill),
    ]
    .spacing(14)
    .padding(24)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn volume_row<'a>(volume: &'a VolumeInfo) -> Element<'a, Message> {
    let p = theme::palette();
    let size = volume
        .size_bytes
        .map(|bytes| format_bytes(bytes.max(0) as u64))
        .unwrap_or_else(|| "—".to_string());
    let refs = volume
        .ref_count
        .map(|count| count.to_string())
        .unwrap_or_else(|| "?".to_string());

    let usage_badge = if volume.in_use() {
        components::pill(format!("IN USE ({refs})"), p.status_running)
    } else if volume.ref_count.is_some() {
        components::pill("UNUSED", p.text_muted)
    } else {
        components::pill("UNKNOWN", p.text_muted)
    };

    container(
        hrow(
            10,
            vec![
                column![
                    hrow(
                        7,
                        vec![
                            text(&volume.name).size(14).color(p.text_primary).into(),
                            usage_badge,
                        ],
                    ),
                    hrow(
                        6,
                        vec![
                            text(format!("{} {}", crate::locale::translate("driver"), volume.driver))
                                .size(11)
                                .color(p.text_muted)
                                .into(),
                            text(format!("{} {size}", crate::locale::translate("size")))
                                .size(11)
                                .color(p.text_muted)
                                .into(),
                            text(format!("{} {}", crate::locale::translate("scope"), volume.scope))
                                .size(11)
                                .color(p.text_muted)
                                .into(),
                            text(format!(
                                "{} {}",
                                crate::locale::translate("created"),
                                volume.created_at.as_deref().unwrap_or("-")
                            ))
                            .size(11)
                            .color(p.text_muted)
                            .into(),
                        ],
                    ),
                    iced::widget::text(&volume.mountpoint)
                        .size(11)
                        .font(iced::Font::MONOSPACE)
                        .color(p.text_muted),
                    label_chips(&volume.labels),
                ]
                .spacing(4)
                .width(Length::Fill)
                .into(),
                components::action_button(
                    icons::BACKUP,
                    "Backup",
                    components::ButtonKind::Secondary,
                    Some(Message::BackupVolume(volume.name.clone())),
                ),
                components::action_button(
                    icons::REMOVE,
                    "Remove",
                    components::ButtonKind::Danger,
                    Some(Message::RemoveVolume(volume.name.clone())),
                ),
            ],
        )
        .align_y(Alignment::Center),
    )
    .padding(12)
    .width(Length::Fill)
    .style(theme::surface_card)
    .into()
}

fn label_chips(labels: &[(String, String)]) -> Element<'_, Message> {
    let p = theme::palette();
    if labels.is_empty() {
        return text("no labels").size(11).color(p.text_muted).into();
    }
    let mut chips = vec![];
    for (key, value) in labels.iter().take(5) {
        let short = key.rsplit('.').next().unwrap_or(key);
        chips.push(components::chip(format!("{short}={value}"), p.text_muted));
    }
    if labels.len() > 5 {
        chips.push(
            iced::widget::text(format!("+{} labels", labels.len() - 5))
                .size(11)
                .color(p.text_muted)
                .into(),
        );
    }
    hrow(5, chips).into()
}

fn loading_state<'a>(label: &str) -> Element<'a, Message> {
    let p = theme::palette();
    container(
        column![
            components::spinner(components::anim_phase(), 24.0, p.accent_cyan),
            text(label).size(14).color(p.text_primary),
            container(components::loading_bar_auto(p.accent_cyan)).width(Length::Fixed(220.0)),
        ]
        .spacing(10)
        .align_x(Alignment::Center),
    )
    .padding([32, 24])
    .width(Length::Fill)
    .center_x(Length::Fill)
    .style(theme::surface_card)
    .into()
}
