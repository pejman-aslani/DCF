use crate::locale::text;
use crate::app::Message;
use crate::config::HostProfile;
use crate::docker::client::EngineSummary;
use crate::docker::containers::{ContainerInfo, ContainerState, Health};
use crate::theme;
use crate::ui::{ConnectionState, NavSection};
use iced::widget::{button, column, container, row,  Space};
use iced::{Alignment, Color, Element, Length};

fn stat_card<'a>(title: &'a str, value: String, subtitle: String, accent: Color) -> Element<'a, Message> {
    container(
        column![
            text(title).size(12).color(theme::palette().text_muted),
            text(value).size(28).color(accent),
            text(subtitle).size(12).color(theme::palette().text_muted),
        ]
        .spacing(6),
    )
    .padding(18)
    .width(Length::Fill)
    .style(theme::surface_card)
    .into()
}

pub fn view<'a>(
    active_host: Option<&'a HostProfile>,
    conn_state: &'a ConnectionState,
    summary: Option<&'a EngineSummary>,
    containers: &'a [ContainerInfo],
    host_metrics: Option<&'a crate::host_monitor::HostMetrics>,
) -> Element<'a, Message> {
    let host_name = active_host.map(|h| h.name.as_str()).unwrap_or("No Host");
    let host_uri = active_host
        .map(|h| h.endpoint.display_uri())
        .unwrap_or_default();

    let header = row![
        column![
            text("Dashboard").size(26).color(theme::palette().text_primary),
            text(format!("{host_name}  •  {host_uri}"))
                .size(13)
                .color(theme::palette().text_muted),
        ]
        .spacing(4),
        Space::with_width(Length::Fill),
        button(text("Refresh").size(13))
            .padding([8, 16])
            .style(theme::secondary_button)
            .on_press(Message::ReconnectActiveHost),
        button(text("Open Containers").size(13))
            .padding([8, 16])
            .style(theme::primary_button)
            .on_press(Message::Navigate(NavSection::Containers)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let body: Element<'a, Message> = match (conn_state, summary) {
        (ConnectionState::Disconnected(err), _) => container(
            column![
                text("Connection Failed").size(18).color(theme::palette().status_error),
                text(err).size(13).color(theme::palette().text_muted),
                row![
                    button(text("Retry Connection").size(13))
                        .padding([8, 16])
                        .style(theme::primary_button)
                        .on_press(Message::ReconnectActiveHost),
                    button(text("Add / Switch Host").size(13))
                        .padding([8, 16])
                        .style(theme::secondary_button)
                        .on_press(Message::OpenConnectModal),
                ]
                .spacing(10),
            ]
            .spacing(12),
        )
        .padding(24)
        .width(Length::Fill)
        .style(theme::surface_card)
        .into(),
        (ConnectionState::Connecting, None) => container(
            text("Connecting to Docker Engine...")
                .size(16)
                .color(theme::palette().accent_cyan),
        )
        .padding(24)
        .width(Length::Fill)
        .style(theme::surface_card)
        .into(),
        (_, Some(info)) => {
            let ram_gb = info.mem_total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
            let cards_row = row![
                stat_card(
                    "RUNNING CONTAINERS",
                    info.containers_running.to_string(),
                    format!("of {} total", info.containers_total),
                    theme::palette().status_running,
                ),
                stat_card(
                    "STOPPED / PAUSED",
                    format!("{} / {}", info.containers_stopped, info.containers_paused),
                    "Inactive workloads".to_string(),
                    theme::palette().status_warning,
                ),
                stat_card(
                    "IMAGES",
                    info.images_count.to_string(),
                    "Local image cache".to_string(),
                    theme::palette().accent_cyan,
                ),
                stat_card(
                    "HOST RESOURCES",
                    format!("{} CPUs", info.cpus),
                    format!("{:.1} GiB RAM", ram_gb),
                    theme::palette().accent_indigo,
                ),
            ]
            .spacing(14);

            let unhealthy = containers
                .iter()
                .filter(|container| container.health == Health::Unhealthy)
                .count();
            let restarting = containers
                .iter()
                .filter(|container| container.state == ContainerState::Restarting)
                .count();

            let warning = if unhealthy + restarting > 0 {
                Some(
                    container(
                        row![
                            column![
                                text("CONTAINERS NEED ATTENTION")
                                    .size(11)
                                    .color(theme::palette().status_error),
                                text(format!(
                                    "{unhealthy} unhealthy  •  {restarting} crash-looping",
                                ))
                                .size(13)
                                .color(theme::palette().text_primary),
                            ]
                            .spacing(3),
                            Space::with_width(Length::Fill),
                            button(text("Inspect containers").size(13))
                                .padding([8, 14])
                                .style(theme::danger_button)
                                .on_press(Message::Navigate(NavSection::Containers)),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .padding(16)
                    .width(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(
                            Color::from_rgba(
                                theme::palette().status_error.r,
                                theme::palette().status_error.g,
                                theme::palette().status_error.b,
                                0.1,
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
                            radius: 10.0.into(),
                        },
                        ..Default::default()
                    }),
                )
            } else {
                None
            };

            let engine_card = container(
                column![
                    text("DOCKER ENGINE DETAILS")
                        .size(12)
                        .color(theme::palette().text_muted),
                    row![
                        column![
                            text("Engine Name").size(11).color(theme::palette().text_muted),
                            text(&info.name).size(14).color(theme::palette().text_primary),
                        ]
                        .width(Length::Fill),
                        column![
                            text("Version").size(11).color(theme::palette().text_muted),
                            text(&info.server_version)
                                .size(14)
                                .color(theme::palette().accent_cyan),
                        ]
                        .width(Length::Fill),
                        column![
                            text("Operating System").size(11).color(theme::palette().text_muted),
                            text(&info.os).size(14).color(theme::palette().text_primary),
                        ]
                        .width(Length::Fill),
                        column![
                            text("Architecture").size(11).color(theme::palette().text_muted),
                            text(&info.architecture).size(14).color(theme::palette().text_primary),
                        ]
                        .width(Length::Fill),
                    ]
                    .spacing(16),
                ]
                .spacing(12),
            )
            .padding(20)
            .width(Length::Fill)
            .style(theme::surface_card);

            let mut body = column![cards_row].spacing(16);
            if let Some(warning) = warning {
                body = body.push(warning);
            }
            let host_card = if let Some(metrics)=host_metrics {
                container(column![text("HOST HARDWARE & DISK").size(12).color(theme::palette().text_muted),row![stat_card("CPU",format!("{:.0}%",metrics.cpu_percent),"Host processor usage".into(),theme::palette().accent_cyan),stat_card("MEMORY",format!("{} / {}",crate::ui::charts::format_bytes(metrics.memory_used),crate::ui::charts::format_bytes(metrics.memory_total)),"Host RAM in use".into(),theme::palette().accent_indigo),stat_card("ROOT DISK",format!("{} / {}",crate::ui::charts::format_bytes(metrics.disk_used),crate::ui::charts::format_bytes(metrics.disk_total)),"Filesystem / usage".into(),theme::palette().status_warning)].spacing(12)].spacing(10)).padding(16).width(Length::Fill).style(theme::surface_card)
            } else { container(text("Reading host CPU, memory, and disk…").size(12).color(theme::palette().text_muted)).padding(16).width(Length::Fill).style(theme::surface_card) };
            body.push(engine_card).push(host_card).into()
        }
        _ => container(text("Waiting for Docker Engine data...").size(14))
            .padding(24)
            .width(Length::Fill)
            .style(theme::surface_card)
            .into(),
    };

    column![header, body]
        .spacing(20)
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
