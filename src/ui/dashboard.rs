use crate::app::Message;
use crate::config::HostProfile;
use crate::docker::client::EngineSummary;
use crate::docker::containers::{ContainerInfo, ContainerState, Health};
use crate::locale::text;
use crate::theme;
use crate::ui::components::{self, hrow};
use crate::ui::icons;
use crate::ui::{ConnectionState, NavSection};
use iced::widget::{button, column, container};
use iced::{Alignment, Element, Length};

pub fn view<'a>(
    active_host: Option<&'a HostProfile>,
    conn_state: &'a ConnectionState,
    summary: Option<&'a EngineSummary>,
    containers: &'a [ContainerInfo],
    host_metrics: Option<&'a crate::host_monitor::HostMetrics>,
) -> Element<'a, Message> {
    let p = theme::palette();
    let host_name = active_host.map(|h| h.name.as_str()).unwrap_or("No Host");
    let host_uri = active_host.map(|h| h.endpoint.display_uri()).unwrap_or_default();

    let busy = matches!(
        conn_state,
        ConnectionState::Connecting | ConnectionState::Reconnecting(_)
    );

    let refresh_label: Element<'a, Message> = if busy {
        components::spinner(components::anim_phase(), 12.0, p.text_primary)
    } else {
        text(components::icon_label(icons::REFRESH, "Refresh"))
            .size(12)
            .into()
    };
    let refresh = button(refresh_label)
        .padding([8, 14])
        .style(theme::secondary_button)
        .on_press(Message::ReconnectActiveHost);
    let open = components::action_button(
        icons::CONTAINERS,
        "Open Containers",
        components::ButtonKind::Primary,
        Some(Message::Navigate(NavSection::Containers)),
    );

    let header = components::page_header(
        icons::DASHBOARD,
        "Dashboard",
        format!("{host_name}  •  {host_uri}"),
        vec![refresh.into(), open],
    );

    let content: Element<'a, Message> = match (conn_state, summary) {
        (ConnectionState::Disconnected(err), _) => components::panel(vec![
            hrow(
                10,
                vec![
                    components::icon_badge(icons::WARNING, p.status_error),
                    text("Connection Failed").size(17).color(p.status_error).into(),
                ],
            )
            .into(),
            text(err).size(12).color(p.text_muted).into(),
            hrow(
                8,
                vec![
                    components::action_button(
                        icons::REFRESH,
                        "Retry Connection",
                        components::ButtonKind::Primary,
                        Some(Message::ReconnectActiveHost),
                    ),
                    components::action_button(
                        icons::ADD,
                        "Add / Switch Host",
                        components::ButtonKind::Secondary,
                        Some(Message::OpenConnectModal),
                    ),
                ],
            )
            .into(),
        ]),
        (ConnectionState::Connecting, None) => components::panel(vec![
            text("Connecting to Docker Engine...")
                .size(15)
                .color(p.accent_cyan)
                .into(),
            components::loading_bar_auto(p.accent_cyan),
        ]),
        (_, Some(info)) => {
            let ram_gb = info.mem_total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
            let cards = hrow(
                12,
                vec![
                    components::stat_tile(
                        icons::CONTAINERS,
                        "RUNNING CONTAINERS",
                        info.containers_running.to_string(),
                        format!("of {} total", info.containers_total),
                        p.status_running,
                    ),
                    components::stat_tile(
                        icons::PAUSE,
                        "STOPPED / PAUSED",
                        format!("{} / {}", info.containers_stopped, info.containers_paused),
                        "Inactive workloads",
                        p.status_warning,
                    ),
                    components::stat_tile(
                        icons::IMAGES,
                        "Images",
                        info.images_count.to_string(),
                        "Local image cache",
                        p.accent_cyan,
                    ),
                    components::stat_tile(
                        icons::CPU,
                        "HOST RESOURCES",
                        format!("{} CPUs", info.cpus),
                        format!("{ram_gb:.1} GiB RAM"),
                        p.accent_indigo,
                    ),
                ],
            );

            let unhealthy = containers
                .iter()
                .filter(|c| c.health == Health::Unhealthy)
                .count();
            let restarting = containers
                .iter()
                .filter(|c| c.state == ContainerState::Restarting)
                .count();

            let mut content = column![cards].spacing(16);

            if unhealthy + restarting > 0 {
                let inspect = components::action_button(
                    icons::DETAILS,
                    "Inspect containers",
                    components::ButtonKind::Danger,
                    Some(Message::Navigate(NavSection::Containers)),
                );
                content = content.push(
                    container(
                        hrow(
                            12,
                            vec![
                                components::icon_badge(icons::WARNING, p.status_error),
                                column![
                                    text("CONTAINERS NEED ATTENTION")
                                        .size(10)
                                        .color(p.status_error),
                                    text(format!(
                                        "{unhealthy} unhealthy  •  {restarting} crash-looping"
                                    ))
                                    .size(12)
                                    .color(p.text_primary),
                                ]
                                .spacing(3)
                                .into(),
                                components::spacer(),
                                inspect,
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
                            radius: 12.0.into(),
                        },
                        ..Default::default()
                    }),
                );
            }

            content = content.push(components::section(
                "DOCKER ENGINE DETAILS",
                icons::INFO,
                vec![hrow(
                    18,
                    vec![
                        components::kv("Engine Name", info.name.clone()),
                        components::kv("Version", info.server_version.clone()),
                        components::kv("Operating System", info.os.clone()),
                        components::kv("Architecture", info.architecture.clone()),
                    ],
                )
                .into()],
            ));

            let host_card: Element<'a, Message> = if let Some(metrics) = host_metrics {
                let cpu_ratio = (metrics.cpu_percent / 100.0).clamp(0.0, 1.0);
                let mem_ratio = if metrics.memory_total > 0 {
                    metrics.memory_used as f32 / metrics.memory_total as f32
                } else {
                    0.0
                };
                let disk_ratio = if metrics.disk_total > 0 {
                    metrics.disk_used as f32 / metrics.disk_total as f32
                } else {
                    0.0
                };
                components::section(
                    "HOST HARDWARE & DISK",
                    icons::DISK,
                    vec![hrow(
                        12,
                        vec![
                            components::meter(
                                "CPU",
                                format!("{:.0}%", metrics.cpu_percent),
                                cpu_ratio,
                                p.accent_cyan,
                            ),
                            components::meter(
                                "MEMORY",
                                format!(
                                    "{} / {}",
                                    crate::ui::charts::format_bytes(metrics.memory_used),
                                    crate::ui::charts::format_bytes(metrics.memory_total)
                                ),
                                mem_ratio,
                                p.accent_indigo,
                            ),
                            components::meter(
                                "ROOT DISK",
                                format!(
                                    "{} / {}",
                                    crate::ui::charts::format_bytes(metrics.disk_used),
                                    crate::ui::charts::format_bytes(metrics.disk_total)
                                ),
                                disk_ratio,
                                p.status_warning,
                            ),
                        ],
                    )
                    .into()],
                )
            } else {
                components::section(
                    "HOST HARDWARE & DISK",
                    icons::DISK,
                    vec![
                        text("Reading host CPU, memory, and disk…")
                            .size(11)
                            .color(p.text_muted)
                            .into(),
                        components::loading_bar_auto(p.accent_indigo),
                    ],
                )
            };
            content = content.push(host_card);

            content.into()
        }
        _ => components::panel(vec![
            text("Waiting for Docker Engine data...")
                .size(13)
                .color(p.text_muted)
                .into(),
            components::loading_bar_auto(p.accent_cyan),
        ]),
    };

    let mut page = column![header].spacing(16).padding(24).width(Length::Fill).height(Length::Fill);
    if busy {
        page = page.push(components::loading_bar_auto(p.accent_cyan));
    }
    page.push(content).align_x(Alignment::Start).into()
}
