use crate::locale::text;
use crate::app::{Message, StatsHistory};
use crate::docker::containers::{ContainerInfo, ContainerOp, ContainerState, Health};
use crate::theme;
use crate::ui::charts;
use iced::widget::{
    button, column, container, horizontal_rule, row, scrollable, Space,
};
use iced::{Alignment, Color, Element, Length};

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

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ContainerSort { Name, State, Image }
impl ContainerSort { pub fn label(self)->&'static str {match self{Self::Name=>"Name",Self::State=>"State",Self::Image=>"Image"}} }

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
    import_path: &'a str,
    notice: Option<&'a str>,
    loading: bool,
    error: Option<&'a str>,
) -> Element<'a, Message> {
    let running = containers.iter().filter(|c| c.state.is_running()).count();
    let paused = containers
        .iter()
        .filter(|c| c.state == ContainerState::Paused)
        .count();
    let stopped = containers
        .iter()
        .filter(|c| !c.state.is_active())
        .count();
    let unhealthy = containers
        .iter()
        .filter(|c| c.health == Health::Unhealthy)
        .count();

    let title_badge = if unhealthy > 0 {
        Some(badge(
            format!("{unhealthy} UNHEALTHY"),
            theme::palette().status_error,
        ))
    } else {
        None
    };

    let mut title = row![text("Containers").size(26).color(theme::palette().text_primary)]
        .spacing(10)
        .align_y(Alignment::Center);
    if let Some(b) = title_badge {
        title = title.push(b);
    }

    let summary=column![title,text(format!("{} total  •  {running} running  •  {paused} paused  •  {stopped} stopped",containers.len())).size(13).color(theme::palette().text_muted)].spacing(4);
    let search_box=crate::locale::text_input("Search name, image, id…", search).on_input(Message::ContainerSearchChanged).padding(9).width(Length::Fixed(260.0)).style(theme::dark_input);
    let refresh=button(text("Refresh").size(13)).padding([9, 16]).style(theme::secondary_button).on_press(Message::RefreshContainers);
    let header=if crate::locale::is_rtl(){row![refresh,search_box,Space::with_width(Length::Fill),summary].spacing(10).align_y(Alignment::Center)}else{row![summary,Space::with_width(Length::Fill),search_box,refresh].spacing(10).align_y(Alignment::Center)};

    let mut filter_tabs = row![].spacing(6);
    let mut filter_options=StatusFilter::ALL.to_vec();
    if crate::locale::is_rtl(){filter_options.reverse();}
    for option in filter_options {
        let is_active = option == filter;
        filter_tabs = filter_tabs.push(
            button(text(option.label()).size(13))
                .padding([8, 13])
                .style(theme::nav_button(is_active))
                .on_press(Message::ContainerFilterChanged(option)),
        );
    }

    let view_toggle = row![
        view_mode_button("Cards", ViewMode::Cards, view_mode),
        view_mode_button("Table", ViewMode::Table, view_mode),
    ]
    .spacing(6);

    let query = search.trim().to_lowercase();
    let visible_ids:Vec<String>=containers.iter().filter(|c|filter.matches(c)&&(query.is_empty()||matches_query(c,&query))).map(|c|c.id.clone()).collect();
    let visible_selected=!visible_ids.is_empty()&&visible_ids.iter().all(|id|selected.contains(id));
    let select_visible=button(text(if visible_selected{"Deselect visible"}else{"Select visible"}).size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::SelectVisibleContainers(visible_ids));
    let sort_controls=row![text("Sort:").size(11).color(theme::palette().text_muted),sort_button(ContainerSort::Name,sort),sort_button(ContainerSort::State,sort),sort_button(ContainerSort::Image,sort)].spacing(5).align_y(Alignment::Center);
    let group_button=button(text(if grouped{"Grouped"}else{"Group by family"}).size(13)).padding([8, 12]).style(theme::nav_button(grouped)).on_press(Message::ContainerGroupingToggled);
    let (primary_controls,secondary_controls)=if crate::locale::is_rtl(){(row![view_toggle,Space::with_width(Length::Fill),filter_tabs].spacing(8).align_y(Alignment::Center),row![group_button,sort_controls,Space::with_width(Length::Fill),select_visible].spacing(8).align_y(Alignment::Center))}else{(row![filter_tabs,Space::with_width(Length::Fill),view_toggle].spacing(8).align_y(Alignment::Center),row![select_visible,Space::with_width(Length::Fill),sort_controls,group_button].spacing(8).align_y(Alignment::Center))};
    let toolbar=column![primary_controls,secondary_controls].spacing(8);

    let mut body = column![].spacing(14);
    if let Some(notice)=notice {body=body.push(text(notice).size(11).color(theme::palette().status_running));}

    if let Some(err) = error {
        body = body.push(
            container(
                row![
                    text(err).size(12).color(theme::palette().status_error),
                    Space::with_width(Length::Fill),
                    button(text("Dismiss").size(13))
                        .padding([8, 12])
                        .style(theme::secondary_button)
                        .on_press(Message::DismissOpError),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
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
            }),
        );
    }

    let mut filtered: Vec<&ContainerInfo> = containers
        .iter()
        .filter(|c| filter.matches(c) && (query.is_empty() || matches_query(c, &query)))
        .collect();
    filtered.sort_by(|a,b|{
        let group_order=if grouped{a.group.as_deref().unwrap_or("Ungrouped").cmp(b.group.as_deref().unwrap_or("Ungrouped"))}else{std::cmp::Ordering::Equal};
        group_order.then_with(||match sort{ContainerSort::Name=>a.name.to_lowercase().cmp(&b.name.to_lowercase()),ContainerSort::State=>a.state.label().cmp(b.state.label()).then(a.name.cmp(&b.name)),ContainerSort::Image=>a.image.to_lowercase().cmp(&b.image.to_lowercase()).then(a.name.cmp(&b.name))})
    });

    let content: Element<'a, Message> = if containers.is_empty() {
        if loading {
            info_card(
                "Loading containers…",
                "Fetching the container list from the Docker engine.",
                theme::palette().accent_cyan,
            )
        } else {
            info_card(
                "No containers found",
                "This Docker engine has no containers yet. Create one from the Images page (Phase 4) or with `docker run`.",
                theme::palette().text_muted,
            )
        }
    } else if filtered.is_empty() {
        info_card(
            "No matches",
            "No container matches the current search and filter.",
            theme::palette().text_muted,
        )
    } else {
        match view_mode {
            ViewMode::Cards => cards_grid(&filtered, stats, pending,selected,grouped),
            ViewMode::Table => table_view(&filtered, stats, pending,selected,grouped),
        }
    };

    let bulk=row![text(format!("{} selected",selected.len())).size(11).color(theme::palette().text_muted),button(text("Stop").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::BulkContainerAction(ContainerOp::Stop)),button(text("Restart").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::BulkContainerAction(ContainerOp::Restart)),button(text("Shutdown (30s)").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::BulkContainerAction(ContainerOp::Shutdown)),button(text("Pause").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::BulkContainerAction(ContainerOp::Pause)),button(text("Export selected .tar.gz").size(13)).padding([8, 12]).style(theme::primary_button).on_press(Message::BulkExportContainers)].spacing(6).align_y(Alignment::Center);
    let archive_path=crate::locale::text_input("Backup archive path (.dockforge.tar.gz)",import_path).on_input(Message::ContainerImportPathChanged).padding(7).width(Length::Fill).style(theme::dark_input);
    let import_button=button(text("Import archive").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::ImportContainerArchive);
    let import=if crate::locale::is_rtl(){row![import_button,archive_path].spacing(8).align_y(Alignment::Center)}else{row![archive_path,import_button].spacing(8).align_y(Alignment::Center)};
    body=body.push(bulk).push(import).push(content);

    column![header, toolbar, body]
        .spacing(16)
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_mode_button<'a>(label: &'a str, mode: ViewMode, current: ViewMode) -> Element<'a, Message> {
    button(text(label).size(13))
        .padding([8, 13])
        .style(theme::nav_button(mode == current))
        .on_press(Message::ContainerViewChanged(mode))
        .into()
}

fn sort_button<'a>(sort:ContainerSort,current:ContainerSort)->Element<'a,Message>{button(text(sort.label()).size(13)).padding([8, 12]).style(theme::nav_button(sort==current)).on_press(Message::ContainerSortChanged(sort)).into()}

fn matches_query(container: &ContainerInfo, query: &str) -> bool {
    container.name.to_lowercase().contains(query)
        || container.image.to_lowercase().contains(query)
        || container.id.to_lowercase().contains(query)
        || container.status.to_lowercase().contains(query)
        || container
            .ports
            .iter()
            .any(|port| port.label().contains(query))
}

fn info_card<'a>(title: &'a str, body: &'a str, accent: Color) -> Element<'a, Message> {
    container(
        column![
            text(title).size(16).color(accent),
            text(body).size(12).color(theme::palette().text_muted),
        ]
        .spacing(6),
    )
    .padding(20)
    .width(Length::Fill)
    .style(theme::surface_card)
    .into()
}

fn cards_grid<'a>(
    containers: &[&'a ContainerInfo],
    stats: &'a std::collections::HashMap<String, StatsHistory>,
    pending: &'a std::collections::HashMap<String, ContainerOp>,
    selected: &'a std::collections::HashSet<String>,
    grouped:bool,
) -> Element<'a, Message> {
    let mut grid = column![].spacing(14);
    let mut start=0;
    while start<containers.len(){
        let group=if grouped{containers[start].group.as_deref().unwrap_or("Ungrouped")}else{"Containers"};
        let mut end=start+1;
        while end<containers.len()&&(!grouped||containers[end].group.as_deref().unwrap_or("Ungrouped")==group){end+=1;}
        if grouped{grid=grid.push(text(format!("{}  ·  {}",group,end-start)).size(13).color(theme::palette().text_muted));}
        for chunk in containers[start..end].chunks(2) {
            let mut grid_row = row![].spacing(14);
            for container in chunk {
                let history = stats_for(container, stats);
                let busy = pending.get(&container.id).copied();
                grid_row = grid_row.push(container_card(container, history, busy,selected.contains(&container.id)));
            }
            if chunk.len() == 1 { grid_row = grid_row.push(Space::with_width(Length::Fill)); }
            grid = grid.push(grid_row);
        }
        start=end;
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
    selected:bool,
) -> Element<'a, Message> {
    let state_color = state_color(info.state);

    let mut title_row = row![
        button(text(if selected {"☑"} else {"☐"}).size(19).color(theme::palette().text_primary)).padding([3,6]).style(theme::secondary_button).on_press(Message::ContainerSelectionToggled(info.id.clone())),
        text("●").size(12).color(state_color),
        text(&info.name).size(18).color(theme::palette().text_primary),
        badge(info.state.label().to_string(), state_color),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if info.health != Health::None {
        title_row = title_row.push(badge(
            info.health.label().to_string(),
            health_color(info.health),
        ));
    }

    if info.state == ContainerState::Restarting {
        title_row = title_row.push(badge("CRASH LOOP".to_string(), theme::palette().status_error));
    }

    title_row = title_row
        .push(Space::with_width(Length::Fill))
        .push(
            text(format!("#{}", info.short_id()))
                .size(10)
                .color(theme::palette().text_muted),
        );

    let last_sample = stats.and_then(|s| s.last.as_ref());

    let subtitle = {
        let mut line = format!("{}  •  {}", info.image, info.status);
        if let Some(sample) = last_sample
            && sample.pids > 0
        {
            line.push_str(&format!("  •  {} procs", sample.pids));
        }
        text(line).size(11).color(theme::palette().text_muted)
    };
    let group_row = row![text("GROUP").size(9).color(theme::palette().text_muted), crate::locale::text_input("family / service group",info.group.as_deref().unwrap_or("")).on_input({let id=info.id.clone();move |value|Message::ContainerGroupChanged{id:id.clone(),value}}).on_submit(Message::SaveContainerGroup(info.id.clone())).padding(5).width(Length::Fill).style(theme::dark_input),button(text("Save group").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::SaveContainerGroup(info.id.clone()))].spacing(6).align_y(Alignment::Center);
    let recovery: Option<Element<'a,Message>> = if info.health==Health::Unhealthy || info.state==ContainerState::Restarting || info.state==ContainerState::Dead || info.state==ContainerState::Exited {
        let suggestion=recovery_suggestion(info);
        let action=if info.state.can_start(){Some(ContainerOp::Start)}else if info.state.is_active(){Some(ContainerOp::Restart)}else{None};
        let mut recovery_row: iced::widget::Row<'a, Message>=row![column![text("SUGGESTED RECOVERY").size(9).color(theme::palette().status_warning),text(suggestion).size(10).color(theme::palette().text_primary)].spacing(3),Space::with_width(Length::Fill)];
        if let Some(op)=action { recovery_row=recovery_row.push(button(text(if op==ContainerOp::Start{"Try Start"}else{"Try Restart"}).size(13)).padding([8, 12]).style(theme::primary_button).on_press(Message::ContainerAction{id:info.id.clone(),op})); }
        recovery_row=recovery_row.push(button(text("View logs").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::OpenLogs(info.id.clone())));
        Some(container(recovery_row.spacing(8).align_y(Alignment::Center)).padding(8).style(theme::elevated_card).into())
    } else { None };

    let cpu_percent = last_sample.map(|s| s.cpu_percent).unwrap_or(0.0);

    let cpu_gauge = charts::gauge(cpu_percent, theme::palette().accent_cyan, "CPU");

    let ram_tile = stats
        .and_then(|s| s.last.as_ref())
        .map(|sample| {
            metric_tile(
                "RAM",
                charts::format_bytes(sample.mem_used),
                format!(
                    "{:.0}% of {}",
                    sample.mem_percent,
                    charts::format_bytes(sample.mem_limit)
                ),
                stats.map(|s| s.mem.as_slice()).unwrap_or(&[]),
                theme::palette().accent_indigo,
                Some(100.0),
            )
        })
        .unwrap_or_else(|| metric_tile(
            "RAM",
            "—".to_string(),
            "no samples".to_string(),
            &[],
            theme::palette().accent_indigo,
            Some(100.0),
        ));

    let net_tile = stats
        .and_then(|s| s.last.as_ref())
        .map(|sample| {
            metric_tile(
                "NETWORK",
                format!("↓ {}", charts::format_rate(sample.net_rx_bps)),
                format!("↑ {}", charts::format_rate(sample.net_tx_bps)),
                stats.map(|s| s.net.as_slice()).unwrap_or(&[]),
                theme::palette().status_running,
                None,
            )
        })
        .unwrap_or_else(|| metric_tile(
            "NETWORK",
            "—".to_string(),
            "no samples".to_string(),
            &[],
            theme::palette().status_running,
            None,
        ));

    let metrics_row = row![
        cpu_gauge,
        column![ram_tile, net_tile].spacing(6).width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let ports_row = ports_row(info);
    let io_line: Element<'a, Message> = match last_sample {
        Some(sample) => text(format!(
            "block I/O  read {}  •  write {}",
            charts::format_rate(sample.blk_read_bps),
            charts::format_rate(sample.blk_write_bps)
        ))
        .size(9)
        .color(theme::palette().text_muted)
        .into(),
        None => Space::with_height(0).into(),
    };
    let actions = action_row(info, busy, false, false);
    let tools = tools_row(info);

    let mut content = column![title_row, subtitle, group_row].spacing(9);
    if let Some(recovery)=recovery { content=content.push(recovery); }
    content=content.push(horizontal_rule(1)).push(metrics_row).push(ports_row).push(io_line).push(actions).push(tools);

    container(content)
        .padding(16)
        .width(Length::Fill)
        .height(Length::Shrink)
        .style(theme::surface_card)
        .into()
}

fn recovery_suggestion(info:&ContainerInfo)->&'static str {
    let status=info.status.to_ascii_lowercase();
    if info.health==Health::Unhealthy {"Healthcheck failed. Inspect recent logs, verify required services and environment, then restart."}
    else if status.contains("137") || status.contains("oom") {"Likely memory pressure (exit 137/OOM). Check memory limits and recent logs before restarting."}
    else if status.contains("port") || status.contains("address already in use") {"A host port may already be occupied. Review published ports, change the mapping, then retry."}
    else if info.state==ContainerState::Restarting {"Container is restarting repeatedly. Inspect logs and healthcheck before retrying."}
    else if info.state==ContainerState::Dead {"Container is dead. Inspect logs and configuration; recreate it from its image if needed."}
    else {"Container exited. Inspect logs and configuration, then try starting it again."}
}

fn tools_row<'a>(info: &'a ContainerInfo) -> Element<'a, Message> {
    let id = info.id.clone();
    row![
        tool_button("Details", Message::OpenDetail(id.clone())),
        tool_button("Logs", Message::OpenLogs(id.clone())),
        tool_button("Clone", Message::OpenClone(id.clone())),
        tool_button("Backup", Message::OpenBackup(id.clone())),
        tool_button("Networks", Message::ManageContainerNetworks(id.clone())),
        tool_button("Change ports", Message::ChangeContainerPorts(id)),
    ]
    .spacing(6)
    .into()
}

fn tool_button<'a>(label: &'a str, message: Message) -> Element<'a, Message> {
    button(text(label).size(13))
        .padding([8, 12])
        .style(theme::secondary_button)
        .on_press(message)
        .into()
}

fn metric_tile<'a>(
    label: &'a str,
    value: String,
    detail: String,
    data: &'a [f32],
    color: Color,
    max: Option<f32>,
) -> Element<'a, Message> {
    container(
        column![
            row![
                text(label).size(9).color(theme::palette().text_muted),
                Space::with_width(Length::Fill),
                text(value).size(12).color(color),
                text(format!("  {detail}")).size(9).color(theme::palette().text_muted),
            ]
            .align_y(Alignment::Center),
            charts::sparkline(data, color, max),
        ]
        .spacing(1),
    )
    .into()
}

fn ports_row<'a>(info: &'a ContainerInfo) -> Element<'a, Message> {
    if info.ports.is_empty() {
        let command = if info.command.is_empty() {
            "no published ports".to_string()
        } else {
            format!("cmd: {}", truncate(&info.command, 52))
        };
        return text(command).size(10).color(theme::palette().text_muted).into();
    }

    let mut chips = row![].spacing(5);
    for port in info.ports.iter().take(4) {
        chips = chips.push(
            container(text(port.label()).size(10).color(theme::palette().text_muted))
                .padding([2, 6])
                .style(theme::elevated_card),
        );
    }
    if info.ports.len() > 4 {
        chips = chips.push(
            text(format!("+{}", info.ports.len() - 4))
                .size(10)
                .color(theme::palette().text_muted),
        );
    }
    chips.into()
}

fn action_row<'a>(
    info: &'a ContainerInfo,
    busy: Option<ContainerOp>,
    compact: bool,
    with_tools: bool,
) -> Element<'a, Message> {
    let id = info.id.clone();

    if let Some(op) = busy {
        return container(
            text(format!("{}…", op.verb()))
                .size(11)
                .color(theme::palette().status_warning),
        )
        .padding([4, 10])
        .style(theme::badge_style(theme::palette().status_warning))
        .into();
    }

    if compact {
        let mut actions=row![].spacing(4).align_y(Alignment::Center);
        if info.state.can_start(){actions=actions.push(icon_action("▶",id.clone(),ContainerOp::Start,true));}
        if info.state.can_stop(){actions=actions.push(icon_action("■",id.clone(),ContainerOp::Stop,false));}
        if info.state.is_active(){actions=actions.push(icon_action("↻",id.clone(),ContainerOp::Restart,false));}
        if info.state.can_pause(){actions=actions.push(icon_action("Ⅱ",id.clone(),ContainerOp::Pause,false));}else if info.state.can_unpause(){actions=actions.push(icon_action("▶",id.clone(),ContainerOp::Unpause,true));}
        actions=actions.push(button(text("×").size(17).color(theme::palette().status_error)).padding([2,6]).style(theme::secondary_button).on_press(Message::RequestRemove(id)));
        return actions.into();
    }

    let padding = if compact { [4, 9] } else { [5, 11] };
    let mut actions = row![].spacing(6);

    if with_tools {
        actions = actions
            .push(tool_button("Details", Message::OpenDetail(id.clone())))
            .push(tool_button("Logs", Message::OpenLogs(id.clone())));
    }

    if info.state.can_start() {
        actions = actions.push(
        button(text("Start").size(15))
                .padding(padding)
                .style(theme::primary_button)
                .on_press(Message::ContainerAction {
                    id: id.clone(),
                    op: ContainerOp::Start,
                }),
        );
    }

    if info.state.can_stop() {
        actions = actions.push(
        button(text("Stop").size(15))
                .padding(padding)
                .style(theme::secondary_button)
                .on_press(Message::ContainerAction {
                    id: id.clone(),
                    op: ContainerOp::Stop,
                }),
        );
    }

    if info.state.is_active() {
        actions = actions.push(
        button(text("Restart").size(15))
                .padding(padding)
                .style(theme::secondary_button)
                .on_press(Message::ContainerAction {
                    id: id.clone(),
                    op: ContainerOp::Restart,
                }),
        );
    }

    if info.state.can_pause() {
        actions = actions.push(
        button(text("Pause").size(15))
                .padding(padding)
                .style(theme::secondary_button)
                .on_press(Message::ContainerAction {
                    id: id.clone(),
                    op: ContainerOp::Pause,
                }),
        );
    } else if info.state.can_unpause() {
        actions = actions.push(
        button(text("Resume").size(15))
                .padding(padding)
                .style(theme::primary_button)
                .on_press(Message::ContainerAction {
                    id: id.clone(),
                    op: ContainerOp::Unpause,
                }),
        );
    }

    actions = actions
        .push(Space::with_width(Length::Fill))
        .push(
        button(text("Remove").size(15))
                .padding(padding)
                .style(theme::danger_button)
                .on_press(Message::RequestRemove(id)),
        );

    actions.into()
}

fn icon_action<'a>(icon:&'a str,id:String,op:ContainerOp,primary:bool)->Element<'a,Message>{button(text(icon).size(16).color(theme::palette().text_primary)).padding([3,6]).style(if primary{theme::primary_button}else{theme::secondary_button}).on_press(Message::ContainerAction{id,op}).into()}

fn table_view<'a>(
    containers: &[&'a ContainerInfo],
    stats: &'a std::collections::HashMap<String, StatsHistory>,
    pending: &'a std::collections::HashMap<String, ContainerOp>,
    selected:&'a std::collections::HashSet<String>,
    grouped:bool,
) -> Element<'a, Message> {
    let header = table_row(
        vec![
            (table_header("NAME"), Length::FillPortion(3)),
            (table_header("IMAGE"), Length::FillPortion(3)),
            (table_header("FAMILY"), Length::FillPortion(2)),
            (table_header("STATE"), Length::FillPortion(2)),
            (table_header("CPU"), Length::FillPortion(1)),
            (table_header("MEMORY"), Length::FillPortion(2)),
            (table_header("PORTS"), Length::FillPortion(2)),
            (table_header("ACTIONS"), Length::FillPortion(3)),
        ],
        true,
    );

    let mut rows = column![].spacing(6);
    let mut active_group=String::new();
    for c in containers {
        let group=c.group.as_deref().unwrap_or("Ungrouped");
        if grouped&&active_group!=group{active_group=group.to_string();rows=rows.push(container(text(format!("{}  ·  {}",group,containers.iter().filter(|item|item.group.as_deref().unwrap_or("Ungrouped")==group).count())).size(12).color(theme::palette().accent_cyan)).padding([8,10]).width(Length::Fill).style(theme::elevated_card));}
        let history = stats_for(c, stats);
        let cpu = history
            .and_then(|s| s.last.as_ref())
            .map(|s| format!("{:.1}%", s.cpu_percent))
            .unwrap_or_else(|| "—".to_string());
        let mem = history
            .and_then(|s| s.last.as_ref())
            .map(|s| {
                format!(
                    "{} ({:.0}%)",
                    charts::format_bytes(s.mem_used),
                    s.mem_percent
                )
            })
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

        let name_cell: Element<'a, Message> = row![button(text(if selected.contains(&c.id){"☑"}else{"☐"}).size(19).color(theme::palette().text_primary)).padding([2,5]).style(theme::secondary_button).on_press(Message::ContainerSelectionToggled(c.id.clone())),column![
            button(text(&c.name).size(16).color(theme::palette().text_primary)).padding(0).style(|_,_|iced::widget::button::Style {background:None,text_color:theme::palette().text_primary,border:iced::Border::default(),shadow:Default::default()}).on_press(Message::OpenDetail(c.id.clone())),
            text(format!("#{}", c.short_id()))
                .size(11)
                .color(theme::palette().text_muted),
        ]]
        .spacing(1)
        .into();
        let image_cell: Element<'a, Message> = text(truncate(&c.image, 34))
            .size(12)
            .color(theme::palette().text_muted)
            .into();
        let group_cell:Element<'a,Message>=text(c.group.as_deref().unwrap_or("—")).size(11).color(theme::palette().accent_indigo).into();
        let state_cell: Element<'a, Message> = badge(c.state.label().to_string(), state_color);
        let cpu_cell: Element<'a, Message> = text(cpu).size(12).color(theme::palette().accent_cyan).into();
        let mem_cell: Element<'a, Message> = text(mem).size(12).color(theme::palette().text_primary).into();
        let ports_cell: Element<'a, Message> = text(ports).size(11).color(theme::palette().text_muted).into();
        let actions_cell = action_row(c, pending.get(&c.id).copied(), true, false);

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
        ));
    }

    column![header, scrollable(rows).height(Length::Fill)]
        .spacing(8)
        .height(Length::Fill)
        .into()
}

fn table_header(label: &str) -> Element<'_, Message> {
    text(label).size(12).color(theme::palette().text_muted).into()
}

fn table_row(cells: Vec<(Element<'_, Message>, Length)>, is_header: bool) -> Element<'_, Message> {
    let mut cells=cells;
    if crate::locale::is_rtl(){cells.reverse();}
    let mut row = row![].spacing(4).align_y(Alignment::Center).padding([5, 6]);
    for (cell, width) in cells {
        row = row.push(container(cell).width(width));
    }

    let style = if is_header {
        container::Style {
            background: Some(theme::palette().bg_elevated.into()),
            border: iced::Border {
                color: theme::palette().border_subtle,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    } else {
        container::Style {
            background: Some(theme::palette().bg_surface.into()),
            border: iced::Border {
                color: theme::palette().border_subtle,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    };

    container(row).width(Length::Fill).style(move |_| style).into()
}

fn badge(label: String, color: Color) -> Element<'static, Message> {
    container(text(label).size(9).color(color))
        .padding([3, 7])
        .style(theme::badge_style(color))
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
