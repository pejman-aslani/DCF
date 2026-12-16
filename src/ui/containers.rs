use crate::app::{Message, StatsHistory};
use crate::docker::containers::{ContainerInfo, ContainerOp, ContainerState, Health};
use crate::locale::{self, text};
use crate::theme;
use crate::ui::charts;
use crate::ui::components::{self, hrow, hrow_aligned};
use crate::ui::icons;
use iced::widget::{button, column, container, scrollable, text_input, Space};
use iced::{Alignment, Border, Color, Element, Length};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusFilter {
    All,
    Running,
    Paused,
    Stopped,
}

impl StatusFilter {
    pub const ALL: [StatusFilter; 4] = [
        StatusFilter::All,
        StatusFilter::Running,
        StatusFilter::Paused,
        StatusFilter::Stopped,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Running => "Running",
            Self::Paused => "Paused",
            Self::Stopped => "Stopped",
        }
    }

    pub fn matches(self, container: &ContainerInfo) -> bool {
        match self {
            Self::All => true,
            Self::Running => container.state.is_running(),
            Self::Paused => container.state == ContainerState::Paused,
            Self::Stopped => !container.state.is_active(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Cards,
    Table,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerSort {
    Name,
    State,
    Image,
}

impl ContainerSort {
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::State => "State",
            Self::Image => "Image",
        }
    }
}

pub fn view<'a>(
    containers: &'a [ContainerInfo],
    search: &'a str,
    filter: StatusFilter,
    view_mode: ViewMode,
    sort: ContainerSort,
    grouped: bool,
    stats: &'a std::collections::HashMap<String, StatsHistory>,
    pending: &'a std::collections::HashMap<String, ContainerOp>,
    selected: &'a std::collections::HashSet<String>,
    bulk_group: &'a str,
    import_path: &'a str,
    import_open: bool,
    notice: Option<&'a str>,
    loading: bool,
    error: Option<&'a str>,
    upgrading: Option<&'a str>,
) -> Element<'a, Message> {
    let p = theme::palette();
    let running = containers.iter().filter(|c| c.state.is_running()).count();
    let paused = containers
        .iter()
        .filter(|c| c.state == ContainerState::Paused)
        .count();
    let stopped = containers.iter().filter(|c| !c.state.is_active()).count();
    let unhealthy = containers
        .iter()
        .filter(|c| c.health == Health::Unhealthy)
        .count();

    // ---------------------------------------------------------------- header --
    let search_box = locale::text_input("Search containers, images, ports…", search)
        .on_input(Message::ContainerSearchChanged)
        .padding(8)
        .width(Length::Fixed(280.0))
        .style(theme::dark_input);

    let refresh_label: Element<'a, Message> = if loading {
        hrow(
            7,
            vec![
                components::spinner(components::anim_phase(), 12.0, p.text_primary),
                text("Refresh").size(13).into(),
            ],
        )
        .into()
    } else {
        components::icon_text(icons::REFRESH, "Refresh", p.text_primary, 13.0)
    };
    let refresh = button(refresh_label)
        .padding([8, 14])
        .style(theme::secondary_button)
        .on_press(Message::RefreshContainers);

    let header = components::page_header(
        icons::CONTAINERS,
        "Containers",
        "Manage container lifecycle, resources and recovery.",
        vec![search_box.into(), refresh.into()],
    );

    // ------------------------------------------------------------- stat chips --
    let mut chips = vec![
        filter_chip("Running", running, p.status_running, StatusFilter::Running, filter),
        filter_chip("Paused", paused, p.status_warning, StatusFilter::Paused, filter),
        filter_chip("Stopped", stopped, p.status_stopped, StatusFilter::Stopped, filter),
        filter_chip("total", containers.len(), p.text_muted, StatusFilter::All, filter),
    ];
    if unhealthy > 0 {
        chips.push(stat_pill("unhealthy", unhealthy, p.status_error));
    }
    let chips = hrow(7, chips);

    // ---------------------------------------------------------------- toolbar --
    let mut filter_tabs = vec![];
    for option in StatusFilter::ALL {
        let active = option == filter;
        filter_tabs.push(
            button(text(option.label()).size(13))
                .padding([6, 11])
                .style(theme::nav_button(active))
                .on_press(Message::ContainerFilterChanged(option))
                .into(),
        );
    }
    let filter_tabs = hrow(4, filter_tabs);

    let view_toggle = hrow(
        4,
        vec![
            view_mode_button(icons::GRID, "Cards", ViewMode::Cards, view_mode),
            view_mode_button(icons::TABLE, "Table", ViewMode::Table, view_mode),
        ],
    );

    let query = search.trim().to_lowercase();
    let visible_ids: Vec<String> = containers
        .iter()
        .filter(|c| filter.matches(c) && (query.is_empty() || matches_query(c, &query)))
        .map(|c| c.id.clone())
        .collect();
    let visible_selected = !visible_ids.is_empty() && visible_ids.iter().all(|id| selected.contains(id));
    let select_visible = components::action_button(
        icons::CHECK,
        if visible_selected { "Deselect visible" } else { "Select visible" },
        components::ButtonKind::Ghost,
        Some(Message::SelectVisibleContainers(visible_ids)),
    );

    let sort_controls = hrow(
        4,
        vec![
            text("Sort by").size(12).color(p.text_muted).into(),
            sort_button(ContainerSort::Name, sort),
            sort_button(ContainerSort::State, sort),
            sort_button(ContainerSort::Image, sort),
        ],
    );

    let group_button = button(components::icon_text(
        icons::GROUP,
        if grouped { "Grouped" } else { "Group by family" },
        if grouped { p.accent_cyan } else { p.text_muted },
        13.0,
    ))
    .padding([6, 11])
    .style(theme::nav_button(grouped))
    .on_press(Message::ContainerGroupingToggled);

    let import_toggle = components::action_button(
        icons::IMPORT,
        if import_open { "Hide import" } else { "Show import" },
        components::ButtonKind::Ghost,
        Some(Message::ToggleContainerImport),
    );

    let toolbar_row1 = hrow(10, vec![filter_tabs.into(), components::spacer(), view_toggle.into()]);
    let toolbar_row2 = hrow(
        10,
        vec![
            group_button.into(),
            sort_controls.into(),
            components::spacer(),
            import_toggle,
            select_visible,
        ],
    );
    let toolbar = container(column![toolbar_row1, toolbar_row2].spacing(9))
        .padding(10)
        .width(Length::Fill)
        .style(theme::toolbar_style);

    // ---------------------------------------------------------------- banners --
    let mut body = column![].spacing(10).height(Length::Fill);

    if loading {
        body = body.push(components::loading_bar_auto(p.accent_cyan));
    }

    if let Some(notice) = notice {
        body = body.push(components::banner(notice, p.status_running));
    }

    if let Some(err) = error {
        body = body.push(
            container(
                hrow(
                    9,
                    vec![
                        icons::icon(icons::WARNING, 16.0, p.status_error),
                        text(err).size(13).color(p.status_error).into(),
                        components::spacer(),
                        components::action_button(
                            icons::CLOSE,
                            "Dismiss",
                            components::ButtonKind::Ghost,
                            Some(Message::DismissOpError),
                        ),
                    ],
                )
                .width(Length::Fill),
            )
            .padding([8, 12])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(theme::with_alpha(p.status_error, 0.10).into()),
                border: Border {
                    color: theme::with_alpha(p.status_error, 0.45),
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..Default::default()
            }),
        );
    }

    // ------------------------------------------------------------ bulk actions --
    if !selected.is_empty() {
        let group_input = text_input("Assign selected to group…", bulk_group)
            .on_input(Message::BulkContainerGroupChanged)
            .on_submit(Message::BulkAssignContainerGroup)
            .padding(6)
            .width(Length::Fixed(190.0))
            .style(theme::dark_input);
        let bulk = hrow(
            6,
            vec![
                components::pill(
                    format!("{} {}", selected.len(), locale::translate("selected")),
                    p.accent_cyan,
                ),
                components::action_button(icons::STOP, "Stop", components::ButtonKind::Secondary, Some(Message::BulkContainerAction(ContainerOp::Stop))),
                components::action_button(icons::RESTART, "Restart", components::ButtonKind::Secondary, Some(Message::BulkContainerAction(ContainerOp::Restart))),
                components::action_button(icons::STOP, "Shutdown (30s)", components::ButtonKind::Secondary, Some(Message::BulkContainerAction(ContainerOp::Shutdown))),
                components::action_button(icons::PAUSE, "Pause", components::ButtonKind::Secondary, Some(Message::BulkContainerAction(ContainerOp::Pause))),
                group_input.into(),
                components::action_button(icons::GROUP, "Assign group", components::ButtonKind::Secondary, Some(Message::BulkAssignContainerGroup)),
                components::spacer(),
                components::action_button(icons::EXPORT, "Export selected", components::ButtonKind::Primary, Some(Message::BulkExportContainers)),
                components::action_button(icons::CLOSE, "Clear selection", components::ButtonKind::Ghost, Some(Message::SelectVisibleContainers(selected.iter().cloned().collect()))),
            ],
        );
        body = body.push(
            container(bulk)
                .padding([8, 10])
                .width(Length::Fill)
                .style(theme::elevated_card),
        );
    }

    // ---------------------------------------------------------------- import --
    if import_open {
        let archive_path = locale::text_input(
            "Backup archive path (.dockforge.tar.gz)",
            import_path,
        )
        .on_input(Message::ContainerImportPathChanged)
        .padding(7)
        .width(Length::Fill)
        .style(theme::dark_input);
        let import_button = components::action_button(
            icons::IMPORT,
            "Import archive",
            components::ButtonKind::Secondary,
            Some(Message::ImportContainerArchive),
        );
        body = body.push(
            container(
                hrow(8, vec![archive_path.into(), import_button]),
            )
            .padding(10)
            .width(Length::Fill)
            .style(theme::elevated_card),
        );
    }

    // ---------------------------------------------------------------- content --
    let mut filtered: Vec<&ContainerInfo> = containers
        .iter()
        .filter(|c| filter.matches(c) && (query.is_empty() || matches_query(c, &query)))
        .collect();
    filtered.sort_by(|a, b| {
        let group_order = if grouped {
            group_name(a).cmp(&group_name(b))
        } else {
            std::cmp::Ordering::Equal
        };
        group_order.then_with(|| match sort {
            ContainerSort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            ContainerSort::State => a
                .state
                .label()
                .cmp(b.state.label())
                .then(a.name.cmp(&b.name)),
            ContainerSort::Image => a
                .image
                .to_lowercase()
                .cmp(&b.image.to_lowercase())
                .then(a.name.cmp(&b.name)),
        })
    });

    let content: Element<'a, Message> = if containers.is_empty() {
        if loading {
            loading_state()
        } else {
            components::empty_state(
                icons::CONTAINERS,
                "No containers yet",
                "This Docker engine has no containers yet. Pull an image and run your first container.",
                Some(components::action_button(
                    icons::REFRESH,
                    "Refresh",
                    components::ButtonKind::Primary,
                    Some(Message::RefreshContainers),
                )),
            )
        }
    } else if filtered.is_empty() {
        components::empty_state(
            icons::SEARCH,
            "No matches",
            "No containers match the current search and filter.",
            None,
        )
    } else {
        match view_mode {
            ViewMode::Cards => cards_grid(&filtered, stats, pending, selected, grouped, upgrading),
            ViewMode::Table => table_view(&filtered, stats, pending, selected, grouped, upgrading),
        }
    };

    body = body.push(content);

    column![header, chips, toolbar, body]
        .spacing(14)
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

// ---------------------------------------------------------------------------
// Small controls
// ---------------------------------------------------------------------------

fn filter_chip<'a>(
    label: &'a str,
    count: usize,
    color: Color,
    filter: StatusFilter,
    current: StatusFilter,
) -> Element<'a, Message> {
    let content = hrow(
        6,
        vec![
            components::status_dot(color, 6.0),
            iced::widget::text(count.to_string()).size(13).color(color).into(),
            text(label).size(12).color(theme::palette().text_muted).into(),
        ],
    );
    button(content)
        .padding([5, 9])
        .style(theme::nav_button(filter == current))
        .on_press(Message::ContainerFilterChanged(filter))
        .into()
}

fn stat_pill<'a>(label: &str, count: usize, color: Color) -> Element<'a, Message> {
    container(
        hrow(
            6,
            vec![
                components::status_dot(color, 6.0),
                iced::widget::text(count.to_string()).size(13).color(color).into(),
                text(label).size(12).color(color).into(),
            ],
        ),
    )
    .padding([5, 9])
    .style(theme::badge_style(color))
    .into()
}

fn view_mode_button<'a>(
    icon: &'static str,
    label: &'a str,
    mode: ViewMode,
    current: ViewMode,
) -> Element<'a, Message> {
    let p = theme::palette();
    button(components::icon_text(
        icon,
        label,
        if mode == current { p.accent_cyan } else { p.text_muted },
        13.0,
    ))
    .padding([6, 11])
    .style(theme::nav_button(mode == current))
    .on_press(Message::ContainerViewChanged(mode))
    .into()
}

fn sort_button<'a>(sort: ContainerSort, current: ContainerSort) -> Element<'a, Message> {
    button(text(sort.label()).size(13))
        .padding([6, 10])
        .style(theme::nav_button(sort == current))
        .on_press(Message::ContainerSortChanged(sort))
        .into()
}

fn loading_state<'a>() -> Element<'a, Message> {
    let p = theme::palette();
    container(
        column![
            components::spinner(components::anim_phase(), 26.0, p.accent_cyan),
            text("Loading containers…").size(15).color(p.text_primary),
            text("Fetching containers from the Docker engine…")
                .size(13)
                .color(p.text_muted),
            container(components::loading_bar_auto(p.accent_cyan))
                .width(Length::Fixed(230.0)),
        ]
        .spacing(10)
        .align_x(Alignment::Center),
    )
    .padding([40, 24])
    .width(Length::Fill)
    .center_x(Length::Fill)
    .style(theme::surface_card)
    .into()
}

fn matches_query(container: &ContainerInfo, query: &str) -> bool {
    container.name.to_lowercase().contains(query)
        || container.image.to_lowercase().contains(query)
        || container.id.to_lowercase().contains(query)
        || container.status.to_lowercase().contains(query)
        || container.ports.iter().any(|port| port.label().contains(query))
}

fn group_name(container: &ContainerInfo) -> String {
    container
        .group
        .as_deref()
        .unwrap_or("Ungrouped")
        .to_lowercase()
}

// ---------------------------------------------------------------------------
// Card grid
// ---------------------------------------------------------------------------

fn cards_grid<'a>(
    containers: &[&'a ContainerInfo],
    stats: &'a std::collections::HashMap<String, StatsHistory>,
    pending: &'a std::collections::HashMap<String, ContainerOp>,
    selected: &'a std::collections::HashSet<String>,
    grouped: bool,
    upgrading: Option<&'a str>,
) -> Element<'a, Message> {
    let mut grid = column![].spacing(12);
    let mut start = 0;
    while start < containers.len() {
        let group = if grouped {
            containers[start].group.as_deref().unwrap_or("Ungrouped")
        } else {
            "Containers"
        };
        let mut end = start + 1;
        while end < containers.len() && (!grouped || containers[end].group.as_deref().unwrap_or("Ungrouped") == group) {
            end += 1;
        }
        if grouped {
            grid = grid.push(
                container(
                    hrow(
                        8,
                        vec![
                            icons::icon(icons::GROUP, 15.0, theme::palette().accent_indigo),
                            text(format!("{}  ·  {}", locale::translate(group), end - start))
                                .size(13)
                                .color(theme::palette().text_muted)
                                .into(),
                        ],
                    ),
                )
                .padding([4, 2]),
            );
        }
        for chunk in containers[start..end].chunks(2) {
            let mut children: Vec<Element<'a, Message>> = vec![];
            for info in chunk {
                let history = stats_for(info, stats);
                let busy = pending.get(&info.id).copied();
                children.push(container_card(
                    info,
                    history,
                    busy,
                    selected.contains(&info.id),
                    info.source_path.as_ref().is_some_and(|path| !path.trim().is_empty()),
                    upgrading == Some(info.id.as_str()),
                ));
            }
            if chunk.len() == 1 {
                children.push(Space::with_width(Length::Fill).into());
            }
            let grid_row = hrow_aligned(12, Alignment::Start, children);
            grid = grid.push(grid_row);
        }
        start = end;
    }

    scrollable(grid)
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}

fn stats_for<'a>(
    container: &ContainerInfo,
    stats: &'a std::collections::HashMap<String, StatsHistory>,
) -> Option<&'a StatsHistory> {
    if container.state.is_active() {
        stats.get(&container.id).filter(|s| s.last.is_some())
    } else {
        None
    }
}

fn container_card<'a>(
    info: &'a ContainerInfo,
    stats: Option<&'a StatsHistory>,
    busy: Option<ContainerOp>,
    selected: bool,
    has_source: bool,
    is_upgrading: bool,
) -> Element<'a, Message> {
    let p = theme::palette();
    let primary_text = p.text_primary;
    let state_color = state_color(info.state);

    // Title line ---------------------------------------------------------------
    let mut title_items: Vec<Element<'a, Message>> = vec![
        components::checkbox(selected, Message::ContainerSelectionToggled(info.id.clone())),
        components::status_dot(state_color, 7.0),
        button(text(&info.name).size(16).color(p.text_primary))
            .padding(0)
            .style(move |_, _| button::Style {
                background: None,
                text_color: primary_text,
                border: Border::default(),
                shadow: Default::default(),
            })
            .on_press(Message::OpenDetail(info.id.clone()))
            .into(),
        components::pill(info.state.label(), state_color),
    ];
    if info.health != Health::None {
        title_items.push(components::pill(info.health.label(), health_color(info.health)));
    }
    if info.state == ContainerState::Restarting {
        title_items.push(components::pill("CRASH LOOP", p.status_error));
    }
    title_items.push(components::spacer());
    title_items.push(
        iced::widget::text(format!("#{}", info.short_id()))
            .size(12)
            .color(p.text_muted)
            .into(),
    );
    let title_row = hrow_aligned(7, Alignment::Center, title_items);

    // Subtitle -----------------------------------------------------------------
    let last_sample = stats.and_then(|s| s.last.as_ref());
    let mut subtitle = format!("{}  •  {}", info.image, info.status);
    if let Some(sample) = last_sample
        && sample.pids > 0
    {
        subtitle.push_str(&format!("  •  {} {}", sample.pids, locale::translate("procs")));
    }
    let subtitle = text(subtitle).size(12).color(p.text_muted);

    // Metrics ------------------------------------------------------------------
    let cpu_percent = last_sample.map(|s| s.cpu_percent).unwrap_or(0.0);
    let ram_tile = match last_sample {
        Some(sample) => metric_tile(
            "RAM",
            charts::format_bytes(sample.mem_used),
            format!("{:.0}%", sample.mem_percent),
            stats.map(|s| s.mem.as_slice()).unwrap_or(&[]),
            p.accent_indigo,
            Some(100.0),
        ),
        None => metric_tile(
            "RAM",
            "—".to_string(),
            locale::translate("no samples"),
            &[],
            p.accent_indigo,
            Some(100.0),
        ),
    };
    let net_tile = match last_sample {
        Some(sample) => metric_tile(
            "NETWORK",
            format!("↓ {}", charts::format_rate(sample.net_rx_bps)),
            format!("↑ {}", charts::format_rate(sample.net_tx_bps)),
            stats.map(|s| s.net.as_slice()).unwrap_or(&[]),
            p.status_running,
            None,
        ),
        None => metric_tile(
            "NETWORK",
            "—".to_string(),
            locale::translate("no samples"),
            &[],
            p.status_running,
            None,
        ),
    };
    let io_line: Option<Element<'a, Message>> = match last_sample {
        Some(sample) => Some(
            text(format!(
                "{}  ·  R {}  ·  W {}",
                locale::translate("block I/O"),
                charts::format_rate(sample.blk_read_bps),
                charts::format_rate(sample.blk_write_bps)
            ))
            .size(11)
            .color(p.text_muted)
            .into(),
        ),
        None => None,
    };
    let metrics = hrow_aligned(
        12,
        Alignment::Center,
        vec![
            charts::gauge(cpu_percent, p.accent_cyan, "CPU"),
            column![ram_tile, net_tile].spacing(6).width(Length::Fill).into(),
        ],
    );

    // Group --------------------------------------------------------------------
    let group_input = locale::text_input("family / service group", info.group.as_deref().unwrap_or(""))
        .on_input({
            let id = info.id.clone();
            move |value| Message::ContainerGroupChanged {
                id: id.clone(),
                value,
            }
        })
        .on_submit(Message::SaveContainerGroup(info.id.clone()))
        .padding(5)
        .width(Length::Fill)
        .style(theme::dark_input);
    let group_row = hrow(
        6,
        vec![
            text("GROUP").size(11).color(p.text_muted).into(),
            group_input.into(),
            components::action_button(
                icons::CHECK,
                "Save group",
                components::ButtonKind::Ghost,
                Some(Message::SaveContainerGroup(info.id.clone())),
            ),
        ],
    );

    // Recovery -----------------------------------------------------------------
    let recovery: Option<Element<'a, Message>> = if info.health == Health::Unhealthy
        || matches!(
            info.state,
            ContainerState::Restarting | ContainerState::Dead | ContainerState::Exited
        ) {
        let suggestion = recovery_suggestion(info);
        let action = if info.state.can_start() {
            Some(ContainerOp::Start)
        } else if info.state.is_active() {
            Some(ContainerOp::Restart)
        } else {
            None
        };
        let mut items: Vec<Element<'a, Message>> = vec![
            column![
                text("SUGGESTED RECOVERY").size(11).color(p.status_warning),
                text(suggestion).size(12).color(p.text_primary),
            ]
            .spacing(3)
            .into(),
            components::spacer(),
        ];
        if let Some(op) = action {
            items.push(components::action_button(
                icons::PLAY,
                if op == ContainerOp::Start { "Try Start" } else { "Try Restart" },
                components::ButtonKind::Primary,
                Some(Message::ContainerAction { id: info.id.clone(), op }),
            ));
        }
        items.push(components::action_button(
            icons::LOGS,
            "View logs",
            components::ButtonKind::Secondary,
            Some(Message::OpenLogs(info.id.clone())),
        ));
        Some(
            container(hrow(8, items))
                .padding(8)
                .width(Length::Fill)
                .style(theme::elevated_card)
                .into(),
        )
    } else {
        None
    };

    // Footer -------------------------------------------------------------------
    let ports = ports_row(info);
    let actions = action_row(info, busy, true, false, has_source, is_upgrading);
    let tools = tools_row(info, has_source);

    let mut content = column![title_row, subtitle, metrics, ports].spacing(7);
    if let Some(io_line) = io_line {
        content = content.push(io_line);
    }
    content = content.push(group_row);
    if let Some(recovery) = recovery {
        content = content.push(recovery);
    }
    content = content.push(components::divider()).push(actions).push(tools);

    container(content)
        .padding(14)
        .width(Length::Fill)
        .height(Length::Shrink)
        .style(move |_| container::Style {
            background: Some(p.bg_surface.into()),
            border: Border {
                color: if selected { p.accent_cyan } else { p.border_subtle },
                width: 1.0,
                radius: 12.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn recovery_suggestion(info: &ContainerInfo) -> &'static str {
    let status = info.status.to_ascii_lowercase();
    if info.health == Health::Unhealthy {
        "Healthcheck failed. Inspect recent logs, verify required services and environment, then restart."
    } else if status.contains("137") || status.contains("oom") {
        "Likely memory pressure (exit 137/OOM). Check memory limits and recent logs before restarting."
    } else if status.contains("port") || status.contains("address already in use") {
        "A host port may already be occupied. Review published ports, change the mapping, then retry."
    } else if info.state == ContainerState::Restarting {
        "Container is restarting repeatedly. Inspect logs and healthcheck before retrying."
    } else if info.state == ContainerState::Dead {
        "Container is dead. Inspect logs and configuration; recreate it from its image if needed."
    } else {
        "Container exited. Inspect logs and configuration, then try starting it again."
    }
}

fn tools_row<'a>(info: &'a ContainerInfo, has_source: bool) -> Element<'a, Message> {
    let id = info.id.clone();
    let top = hrow(
        5,
        vec![
            components::action_button(icons::DETAILS, "Details", components::ButtonKind::Ghost, Some(Message::OpenDetail(id.clone()))),
            components::action_button(icons::LOGS, "Logs", components::ButtonKind::Ghost, Some(Message::OpenLogs(id.clone()))),
            components::action_button(icons::CLONE, "Clone", components::ButtonKind::Ghost, Some(Message::OpenClone(id.clone()))),
            components::action_button(
                icons::LINK,
                if has_source { "Edit source" } else { "Link source" },
                components::ButtonKind::Ghost,
                Some(Message::OpenSourceEditor { id: id.clone(), name: info.name.clone() }),
            ),
        ],
    );
    let bottom = hrow(
        5,
        vec![
            components::action_button(icons::BACKUP, "Backup", components::ButtonKind::Ghost, Some(Message::OpenBackup(id.clone()))),
            components::action_button(icons::NETWORKS, "Networks", components::ButtonKind::Ghost, Some(Message::ManageContainerNetworks(id.clone()))),
            components::action_button(icons::PORTS, "Change ports", components::ButtonKind::Ghost, Some(Message::ChangeContainerPorts(id))),
        ],
    );
    column![top, bottom].spacing(2).into()
}

fn metric_tile<'a>(
    label: &'a str,
    value: String,
    detail: String,
    data: &'a [f32],
    color: Color,
    max: Option<f32>,
) -> Element<'a, Message> {
    let p = theme::palette();
    container(
        column![
            hrow(
                6,
                vec![
                    text(label).size(11).color(p.text_muted).into(),
                    components::spacer(),
                    iced::widget::text(value).size(13).color(color).into(),
                    iced::widget::text(detail).size(11).color(p.text_muted).into(),
                ],
            ),
            charts::sparkline(data, color, max),
        ]
        .spacing(1),
    )
    .into()
}

fn ports_row<'a>(info: &'a ContainerInfo) -> Element<'a, Message> {
    let p = theme::palette();
    if info.ports.is_empty() {
        let command = if info.command.is_empty() {
            locale::translate("no published ports")
        } else {
            format!("{} {}", locale::translate("cmd:"), truncate(&info.command, 52))
        };
        return text(command).size(11).color(p.text_muted).into();
    }

    let mut chips = vec![];
    for port in info.ports.iter().take(4) {
        chips.push(components::chip(port.label(), p.text_muted));
    }
    if info.ports.len() > 4 {
        chips.push(
            iced::widget::text(format!("+{}", info.ports.len() - 4))
                .size(11)
                .color(p.text_muted)
                .into(),
        );
    }
    hrow(5, chips).into()
}

fn action_row<'a>(
    info: &'a ContainerInfo,
    busy: Option<ContainerOp>,
    compact: bool,
    with_tools: bool,
    has_source: bool,
    is_upgrading: bool,
) -> Element<'a, Message> {
    let p = theme::palette();
    let id = info.id.clone();

    if is_upgrading {
        return container(
            hrow(
                7,
                vec![
                    components::spinner(components::anim_phase(), 11.0, p.accent_cyan),
                    text("Upgrading…")
                        .size(13)
                        .color(p.accent_cyan)
                        .into(),
                ],
            ),
        )
        .padding([4, 9])
        .style(theme::badge_style(p.accent_cyan))
        .into();
    }

    if let Some(op) = busy {
        return container(
            hrow(
                7,
                vec![
                    components::spinner(components::anim_phase(), 11.0, p.status_warning),
                    text(format!("{}…", locale::translate(op.verb())))
                        .size(13)
                        .color(p.status_warning)
                        .into(),
                ],
            ),
        )
        .padding([4, 9])
        .style(theme::badge_style(p.status_warning))
        .into();
    }

    if compact {
        let mut items: Vec<Element<'a, Message>> = vec![];
        if info.state.can_start() {
            items.push(icon_action(icons::PLAY, id.clone(), ContainerOp::Start, true));
        }
        if info.state.can_stop() {
            items.push(icon_action(icons::STOP, id.clone(), ContainerOp::Stop, false));
        }
        if info.state.is_active() {
            items.push(icon_action(icons::RESTART, id.clone(), ContainerOp::Restart, false));
        }
        if info.state.can_pause() {
            items.push(icon_action(icons::PAUSE, id.clone(), ContainerOp::Pause, false));
        } else if info.state.can_unpause() {
            items.push(icon_action(icons::PLAY, id.clone(), ContainerOp::Unpause, true));
        }
        if has_source {
            items.push(
                button(icons::icon(icons::UPGRADE, 17.0, p.accent_cyan))
                    .padding([5, 8])
                    .style(theme::secondary_button)
                    .on_press(Message::UpgradeContainer(id.clone()))
                    .into(),
            );
        } else {
            items.push(
                button(icons::icon(icons::LINK, 16.0, p.text_muted))
                    .padding([5, 8])
                    .style(theme::ghost_button)
                    .on_press(Message::OpenSourceEditor {
                        id: id.clone(),
                        name: info.name.clone(),
                    })
                    .into(),
            );
        }
        items.push(
            button(icons::icon(icons::REMOVE, 17.0, p.status_error))
                .padding([5, 8])
                .style(theme::ghost_button)
                .on_press(Message::RequestRemove(id))
                .into(),
        );
        return hrow(3, items).into();
    }

    let mut items: Vec<Element<'a, Message>> = vec![];
    if with_tools {
        items.push(components::action_button(icons::DETAILS, "Details", components::ButtonKind::Secondary, Some(Message::OpenDetail(id.clone()))));
        items.push(components::action_button(icons::LOGS, "Logs", components::ButtonKind::Secondary, Some(Message::OpenLogs(id.clone()))));
    }
    if info.state.can_start() {
        items.push(components::action_button(icons::PLAY, "Start", components::ButtonKind::Primary, Some(Message::ContainerAction { id: id.clone(), op: ContainerOp::Start })));
    }
    if info.state.can_stop() {
        items.push(components::action_button(icons::STOP, "Stop", components::ButtonKind::Secondary, Some(Message::ContainerAction { id: id.clone(), op: ContainerOp::Stop })));
    }
    if info.state.is_active() {
        items.push(components::action_button(icons::RESTART, "Restart", components::ButtonKind::Secondary, Some(Message::ContainerAction { id: id.clone(), op: ContainerOp::Restart })));
    }
    if info.state.can_pause() {
        items.push(components::action_button(icons::PAUSE, "Pause", components::ButtonKind::Secondary, Some(Message::ContainerAction { id: id.clone(), op: ContainerOp::Pause })));
    } else if info.state.can_unpause() {
        items.push(components::action_button(icons::PLAY, "Resume", components::ButtonKind::Primary, Some(Message::ContainerAction { id: id.clone(), op: ContainerOp::Unpause })));
    }
    if has_source {
        items.push(components::action_button(icons::UPGRADE, "Upgrade", components::ButtonKind::Secondary, Some(Message::UpgradeContainer(id.clone()))));
    }
    items.push(components::spacer());
    items.push(components::action_button(icons::REMOVE, "Remove", components::ButtonKind::Danger, Some(Message::RequestRemove(id))));
    hrow(6, items).into()
}

fn icon_action<'a>(icon: &'static str, id: String, op: ContainerOp, primary: bool) -> Element<'a, Message> {
    let kind = if primary {
        components::ButtonKind::Primary
    } else {
        components::ButtonKind::Secondary
    };
    button(icons::icon(icon, 17.0, components::button_icon_color(kind, true)))
        .padding([6, 8])
        .style(if primary {
            theme::primary_button as fn(&iced::Theme, button::Status) -> button::Style
        } else {
            theme::secondary_button
        })
        .on_press(Message::ContainerAction { id, op })
        .into()
}

// ---------------------------------------------------------------------------
// Table view
// ---------------------------------------------------------------------------

fn table_view<'a>(
    containers: &[&'a ContainerInfo],
    stats: &'a std::collections::HashMap<String, StatsHistory>,
    pending: &'a std::collections::HashMap<String, ContainerOp>,
    selected: &'a std::collections::HashSet<String>,
    grouped: bool,
    upgrading: Option<&'a str>,
) -> Element<'a, Message> {
    let p = theme::palette();
    let primary_text = p.text_primary;
    let header = table_row(
        vec![
            (hrow(6, vec![components::checkbox(!containers.is_empty() && containers.iter().all(|c| selected.contains(&c.id)), Message::SelectVisibleContainers(containers.iter().map(|c|c.id.clone()).collect())), table_header("NAME")]).into(), Length::FillPortion(3)),
            (table_header("IMAGE"), Length::FillPortion(3)),
            (table_header("FAMILY"), Length::FillPortion(2)),
            (table_header("STATE"), Length::FillPortion(2)),
            (table_header("CPU"), Length::FillPortion(1)),
            (table_header("MEMORY"), Length::FillPortion(2)),
            (table_header("PORTS"), Length::FillPortion(2)),
            (table_header("ACTIONS"), Length::FillPortion(3)),
        ],
        true,
        false,
    );

    let mut rows = column![].spacing(4);
    let mut active_group = String::new();
    for (index, c) in containers.iter().enumerate() {
        let group = c.group.as_deref().unwrap_or("Ungrouped");
        if grouped && active_group != group {
            active_group = group.to_string();
            rows = rows.push(
                container(
                    hrow(
                        7,
                        vec![
                            icons::icon(icons::GROUP, 14.0, p.accent_indigo),
                            text(format!(
                                "{}  ·  {}",
                                locale::translate(group),
                                containers.iter().filter(|item| item.group.as_deref().unwrap_or("Ungrouped") == group).count()
                            ))
                            .size(13)
                            .color(p.accent_indigo)
                            .into(),
                        ],
                    ),
                )
                .padding([6, 10])
                .width(Length::Fill)
                .style(theme::elevated_card),
            );
        }
        let history = stats_for(c, stats);
        let cpu = history
            .and_then(|s| s.last.as_ref())
            .map(|s| format!("{:.1}%", s.cpu_percent))
            .unwrap_or_else(|| "—".to_string());
        let mem = history
            .and_then(|s| s.last.as_ref())
            .map(|s| format!("{} ({:.0}%)", charts::format_bytes(s.mem_used), s.mem_percent))
            .unwrap_or_else(|| "—".to_string());
        let ports = if c.ports.is_empty() {
            "—".to_string()
        } else {
            c.ports
                .iter()
                .take(2)
                .map(|p| p.label())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let state_color = state_color(c.state);

        let name_cell: Element<'a, Message> = hrow(
            6,
            vec![
                components::checkbox(selected.contains(&c.id), Message::ContainerSelectionToggled(c.id.clone())),
                column![
                    button(text(&c.name).size(14).color(p.text_primary))
                        .padding(0)
                        .style(move |_, _| button::Style {
                            background: None,
                            text_color: primary_text,
                            border: Border::default(),
                            shadow: Default::default(),
                        })
                        .on_press(Message::OpenDetail(c.id.clone())),
                    iced::widget::text(format!("#{}", c.short_id()))
                        .size(11)
                        .color(p.text_muted),
                ]
                .spacing(1)
                .into(),
            ],
        )
        .into();
        let image_cell: Element<'a, Message> = text(truncate(&c.image, 34)).size(13).color(p.text_muted).into();
        let group_cell: Element<'a, Message> = text(c.group.as_deref().unwrap_or("—")).size(12).color(p.accent_indigo).into();
        let state_cell: Element<'a, Message> = components::pill(c.state.label(), state_color);
        let cpu_cell: Element<'a, Message> = iced::widget::text(cpu).size(13).color(p.accent_cyan).into();
        let mem_cell: Element<'a, Message> = iced::widget::text(mem).size(13).color(p.text_primary).into();
        let ports_cell: Element<'a, Message> = iced::widget::text(ports).size(12).color(p.text_muted).into();
        let actions_cell = action_row(
            c,
            pending.get(&c.id).copied(),
            true,
            false,
            c.source_path.as_ref().is_some_and(|path| !path.trim().is_empty()),
            upgrading == Some(c.id.as_str()),
        );

        rows = rows.push(table_row(
            vec![
                (name_cell, Length::FillPortion(3)),
                (image_cell, Length::FillPortion(3)),
                (group_cell, Length::FillPortion(2)),
                (state_cell, Length::FillPortion(2)),
                (cpu_cell, Length::FillPortion(1)),
                (mem_cell, Length::FillPortion(2)),
                (ports_cell, Length::FillPortion(2)),
                (actions_cell, Length::FillPortion(3)),
            ],
            false,
            index % 2 == 1,
        ));
    }

    column![header, scrollable(rows).height(Length::Fill)]
        .spacing(6)
        .height(Length::Fill)
        .into()
}

fn table_header(label: &str) -> Element<'_, Message> {
    text(label).size(12).color(theme::palette().text_muted).into()
}

fn table_row(
    cells: Vec<(Element<'_, Message>, Length)>,
    is_header: bool,
    striped: bool,
) -> Element<'_, Message> {
    let p = theme::palette();
    let mut cells = cells;
    if locale::is_rtl() {
        cells.reverse();
    }
    let mut row = iced::widget::row![].spacing(4).align_y(Alignment::Center).padding([7, 8]);
    for (cell, width) in cells {
        row = row.push(container(cell).width(width));
    }

    let background = if is_header {
        p.bg_elevated
    } else if striped {
        p.bg_primary
    } else {
        p.bg_surface
    };
    container(row)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(background.into()),
            border: Border {
                color: if is_header { p.border_subtle } else { theme::with_alpha(p.border_subtle, 0.55) },
                width: 1.0,
                radius: if is_header { 9.0.into() } else { 8.0.into() },
            },
            ..Default::default()
        })
        .into()
}

fn state_color(state: ContainerState) -> Color {
    match state {
        ContainerState::Running => theme::palette().status_running,
        ContainerState::Paused | ContainerState::Restarting => theme::palette().status_warning,
        ContainerState::Dead => theme::palette().status_error,
        _ => theme::palette().status_stopped,
    }
}

fn health_color(health: Health) -> Color {
    match health {
        Health::Healthy => theme::palette().status_running,
        Health::Unhealthy => theme::palette().status_error,
        Health::Starting => theme::palette().status_warning,
        Health::None => theme::palette().text_muted,
    }
}

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        let mut out: String = value.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
