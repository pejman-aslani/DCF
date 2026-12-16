use crate::app::Message;
use crate::docker::containers::ContainerInfo;
use crate::docker::networks::{NetworkInfo, DRIVERS};
use crate::locale::{self, text};
use crate::theme;
use crate::ui::components::{self, hrow};
use crate::ui::icons;
use iced::widget::{button, column, container, scrollable, Space};
use iced::{Alignment, Element, Length};
use std::collections::{BTreeMap, HashMap};

#[derive(Default)]
pub struct NetworksState {
    pub networks: Vec<NetworkInfo>,
    pub loading: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub name: String,
    pub driver: String,
    pub subnet: String,
    pub gateway: String,
    pub ip_range: String,
    pub ipv6: bool,
    pub internal: bool,
    pub attachable: bool,
    pub busy: bool,
    pub selected: Option<String>,
    pub connect_container: String,
    pub connect_ip: String,
    pub connect_alias: String,
}

impl NetworksState {
    pub fn driver_or_default(&self) -> &str {
        if self.driver.is_empty() {
            "bridge"
        } else {
            &self.driver
        }
    }

    pub fn reset_connect_form(&mut self) {
        self.connect_container.clear();
        self.connect_ip.clear();
        self.connect_alias.clear();
    }
}

pub fn view<'a>(
    state: &'a NetworksState,
    containers: &'a [ContainerInfo],
) -> Element<'a, Message> {
    let p = theme::palette();
    let total_members: usize = state.networks.iter().map(|n| n.members.len()).sum();
    let header = components::page_header(
        icons::NETWORKS,
        "Networks",
        format!(
            "{} {}  •  {total_members} endpoint(s)",
            state.networks.len(),
            locale::translate("Networks")
        ),
        vec![
            components::action_button(icons::REMOVE, "Prune", components::ButtonKind::Secondary, Some(Message::PruneNetworks)),
            components::action_button(icons::REFRESH, "Refresh", components::ButtonKind::Secondary, Some(Message::RefreshNetworks)),
        ],
    );

    let mut body = column![].spacing(12);
    if state.loading || state.busy {
        body = body.push(components::loading_bar_auto(p.accent_cyan));
    }

    if let Some(notice) = &state.notice {
        body = body.push(components::banner(notice.clone(), p.status_running));
    }
    if let Some(err) = &state.error {
        body = body.push(components::banner(err.clone(), p.status_error));
    }

    let conflicts = port_conflicts(containers);
    if !conflicts.is_empty() {
        let mut lines = column![].spacing(3);
        for (port, names) in &conflicts {
            lines = lines.push(
                text(format!("{} {port} → {}", locale::translate("Port"), names.join(", ")))
                    .size(13)
                    .color(p.status_error),
            );
        }
        body = body.push(
            container(
                column![
                    hrow(
                        8,
                        vec![
                            icons::icon(icons::WARNING, 16.0, p.status_error),
                            text("PORT CONFLICTS DETECTED").size(12).color(p.status_error).into(),
                        ],
                    ),
                    text("More than one container publishes the same host port. Check the bindings before reconnecting or recreating containers.")
                        .size(13)
                        .color(p.text_muted),
                    lines,
                ]
                .spacing(6),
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
            }),
        );
    }

    let edges = container_edges(&state.networks);
    if !edges.is_empty() {
        let mut lines = column![].spacing(4);
        for (a, b, via) in &edges {
            lines = lines.push(hrow(
                8,
                vec![
                    text(a.clone()).size(13).color(p.text_primary).into(),
                    iced::widget::text("──").size(13).color(p.accent_indigo).into(),
                    text(via.clone()).size(13).color(p.accent_cyan).into(),
                    iced::widget::text("──").size(13).color(p.accent_indigo).into(),
                    text(b.clone()).size(13).color(p.text_primary).into(),
                ],
            ));
        }
        body = body.push(
            container(
                column![
                    text("CONTAINER CONNECTION GRAPH").size(12).color(p.text_muted),
                    text("Containers that share one or more networks can reach each other directly.")
                        .size(13)
                        .color(p.text_muted),
                    lines,
                ]
                .spacing(6),
            )
            .padding(12)
            .width(Length::Fill)
            .style(theme::elevated_card),
        );
    }

    if state.loading && state.networks.is_empty() {
        body = body.push(loading_state("Loading networks…"));
    } else if state.networks.is_empty() {
        body = body.push(components::empty_state(
            icons::NETWORKS,
            "No networks found on this host.",
            "Create a network to connect containers together.",
            Some(components::action_button(
                icons::REFRESH,
                "Refresh",
                components::ButtonKind::Primary,
                Some(Message::RefreshNetworks),
            )),
        ));
    } else {
        for network in &state.networks {
            body = body.push(network_card(network, state));
        }
    }

    column![
        header,
        create_form(state),
        container(scrollable(body).height(Length::Fill))
            .height(Length::Fill)
            .width(Length::Fill),
    ]
    .spacing(14)
    .padding(24)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn create_form<'a>(state: &'a NetworksState) -> Element<'a, Message> {
    let p = theme::palette();
    let mut drivers = vec![];
    for driver in DRIVERS {
        let active = state.driver_or_default() == driver;
        drivers.push(
            button(text(driver).size(13))
                .padding([7, 11])
                .style(theme::nav_button(active))
                .on_press(Message::NetworkDriverChanged(driver.to_string()))
                .into(),
        );
    }

    let toggles = hrow(
        5,
        vec![
            components::toggle_chip("IPv6", state.ipv6, Message::NetworkIpv6Toggled(!state.ipv6)),
            components::toggle_chip("Internal", state.internal, Message::NetworkInternalToggled(!state.internal)),
            components::toggle_chip("Attachable", state.attachable, Message::NetworkAttachableToggled(!state.attachable)),
        ],
    );

    let create: Element<'a, Message> = if state.busy {
        components::action_button(icons::ADD, "Creating…", components::ButtonKind::Secondary, None)
    } else {
        components::action_button(icons::ADD, "Create", components::ButtonKind::Primary, Some(Message::CreateNetwork))
    };

    container(
        column![
            text("CREATE NETWORK").size(11).color(p.text_muted),
            hrow(
                8,
                vec![
                    locale::text_input("Name…", &state.name)
                        .on_input(Message::NetworkNameChanged)
                        .on_submit(Message::CreateNetwork)
                        .padding(7)
                        .width(Length::Fixed(200.0))
                        .style(theme::dark_input)
                        .into(),
                    locale::text_input("Subnet (e.g. 172.28.0.0/16)", &state.subnet)
                        .on_input(Message::NetworkSubnetChanged)
                        .padding(7)
                        .width(Length::Fixed(190.0))
                        .style(theme::dark_input)
                        .into(),
                    locale::text_input("Gateway", &state.gateway)
                        .on_input(Message::NetworkGatewayChanged)
                        .padding(7)
                        .width(Length::Fixed(130.0))
                        .style(theme::dark_input)
                        .into(),
                    locale::text_input("IP range", &state.ip_range)
                        .on_input(Message::NetworkIpRangeChanged)
                        .padding(7)
                        .width(Length::Fixed(130.0))
                        .style(theme::dark_input)
                        .into(),
                ],
            ),
            hrow(
                8,
                vec![
                    text("DRIVER").size(11).color(p.text_muted).into(),
                    hrow(4, drivers).into(),
                    Space::with_width(Length::Fixed(8.0)).into(),
                    toggles.into(),
                    components::spacer(),
                    create,
                ],
            ),
        ]
        .spacing(8),
    )
    .padding(10)
    .width(Length::Fill)
    .style(theme::toolbar_style)
    .into()
}

fn network_card<'a>(network: &'a NetworkInfo, state: &'a NetworksState) -> Element<'a, Message> {
    let p = theme::palette();
    let mut info_chips = vec![
        components::chip(format!("driver {}", network.driver), p.accent_indigo),
        components::chip(format!("scope {}", network.scope), p.text_muted),
    ];
    if !network.subnet.is_empty() {
        info_chips.push(components::chip(format!("subnet {}", network.subnet), p.accent_cyan));
    }
    if !network.gateway.is_empty() {
        info_chips.push(components::chip(format!("gateway {}", network.gateway), p.text_muted));
    }
    if !network.ip_range.is_empty() {
        info_chips.push(components::chip(format!("range {}", network.ip_range), p.text_muted));
    }
    if network.ipv6 {
        info_chips.push(components::chip("IPv6", p.status_running));
    }
    if network.internal {
        info_chips.push(components::chip("internal", p.status_warning));
    }
    if network.attachable {
        info_chips.push(components::chip("attachable", p.status_running));
    }

    let is_selected = state.selected.as_deref() == Some(network.id.as_str());

    let connect_toggle = button(text(if is_selected { "Close" } else { "Connect" }).size(13))
        .padding([7, 11])
        .style(theme::nav_button(is_selected))
        .on_press(Message::SelectNetwork(network.id.clone()));
    let remove: Element<'a, Message> = if network.is_builtin() {
        components::action_button(icons::LOCK, "Built-in", components::ButtonKind::Secondary, None)
    } else {
        components::action_button(
            icons::REMOVE,
            "Remove",
            components::ButtonKind::Danger,
            Some(Message::RemoveNetwork(network.id.clone())),
        )
    };

    let header_row = hrow(
        8,
        vec![
            column![
                hrow(
                    8,
                    vec![
                        text(&network.name).size(15).color(p.text_primary).into(),
                        text(format!("{} {}", crate::locale::translate("id"), short_id(&network.id)))
                            .size(11)
                            .color(p.text_muted)
                            .into(),
                    ],
                ),
                hrow(5, info_chips),
            ]
            .spacing(5)
            .into(),
            components::spacer(),
            connect_toggle.into(),
            remove,
        ],
    );

    let mut content = column![header_row].spacing(10);

    if network.members.is_empty() {
        content = content.push(text("No containers connected.").size(13).color(p.text_muted));
    } else {
        let mut members = column![].spacing(4);
        for member in &network.members {
            let ip = if member.ipv4.is_empty() {
                locale::translate("no IPv4")
            } else {
                member.ipv4.clone()
            };
            let ipv6: Element<'_, Message> = if member.ipv6.is_empty() {
                Space::with_width(Length::FillPortion(2)).into()
            } else {
                iced::widget::text(member.ipv6.clone())
                    .size(12)
                    .font(iced::Font::MONOSPACE)
                    .color(p.text_muted)
                    .width(Length::FillPortion(2))
                    .into()
            };
            members = members.push(hrow(
                8,
                vec![
                    components::status_dot(p.status_running, 6.0),
                    text(&member.name)
                        .size(13)
                        .color(p.text_primary)
                        .width(Length::FillPortion(2))
                        .into(),
                    iced::widget::text(ip)
                        .size(12)
                        .font(iced::Font::MONOSPACE)
                        .color(p.accent_cyan)
                        .width(Length::FillPortion(2))
                        .into(),
                    ipv6,
                    components::action_button(
                        icons::CLOSE,
                        "Disconnect",
                        components::ButtonKind::Danger,
                        Some(Message::DisconnectFromNetwork {
                            network_id: network.id.clone(),
                            container: member.container_id.clone(),
                        }),
                    ),
                ],
            ));
        }
        content = content.push(members);
    }

    if is_selected {
        content = content.push(components::divider());
        content = content.push(
            column![
                text("CONNECT CONTAINER").size(11).color(p.text_muted),
                hrow(
                    8,
                    vec![
                        locale::text_input("Container name or ID…", &state.connect_container)
                            .on_input(Message::ConnectContainerChanged)
                            .padding(7)
                            .width(Length::Fixed(210.0))
                            .style(theme::dark_input)
                            .into(),
                        locale::text_input("Static IPv4 (optional)", &state.connect_ip)
                            .on_input(Message::ConnectIpChanged)
                            .padding(7)
                            .width(Length::Fixed(170.0))
                            .style(theme::dark_input)
                            .into(),
                        locale::text_input("Aliases (comma separated)", &state.connect_alias)
                            .on_input(Message::ConnectAliasChanged)
                            .on_submit(Message::ConnectToNetwork(network.id.clone()))
                            .padding(7)
                            .width(Length::Fixed(210.0))
                            .style(theme::dark_input)
                            .into(),
                        components::action_button(
                            icons::CONNECT,
                            "Connect",
                            components::ButtonKind::Primary,
                            Some(Message::ConnectToNetwork(network.id.clone())),
                        ),
                    ],
                ),
            ]
            .spacing(6),
        );
    }

    container(content)
        .padding(12)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(p.bg_surface.into()),
            border: iced::Border {
                color: if is_selected { p.accent_cyan } else { p.border_subtle },
                width: 1.0,
                radius: 12.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn short_id(id: &str) -> &str {
    &id[..id.len().min(12)]
}

/// Groups published host ports that appear on more than one container.
fn port_conflicts(containers: &[ContainerInfo]) -> Vec<(u16, Vec<String>)> {
    let mut by_port: HashMap<u16, Vec<String>> = HashMap::new();
    for container in containers {
        let mut seen = Vec::new();
        for port in &container.ports {
            if let Some(public) = port.public
                && !seen.contains(&public)
            {
                seen.push(public);
                by_port
                    .entry(public)
                    .or_default()
                    .push(container.name.clone());
            }
        }
    }

    let mut conflicts: Vec<(u16, Vec<String>)> = by_port
        .into_iter()
        .filter(|(_, names)| {
            let mut unique = names.clone();
            unique.sort();
            unique.dedup();
            unique.len() > 1
        })
        .map(|(port, mut names)| {
            names.sort();
            names.dedup();
            (port, names)
        })
        .collect();
    conflicts.sort_by_key(|(port, _)| *port);
    conflicts
}

/// Lists pairs of containers that share at least one network.
fn container_edges(networks: &[NetworkInfo]) -> Vec<(String, String, String)> {
    let mut shared: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();

    for network in networks {
        let names: Vec<&str> = network.members.iter().map(|m| m.name.as_str()).collect();
        for i in 0..names.len() {
            for j in (i + 1)..names.len() {
                let pair = if names[i] <= names[j] {
                    (names[i].to_string(), names[j].to_string())
                } else {
                    (names[j].to_string(), names[i].to_string())
                };
                shared
                    .entry(pair)
                    .or_default()
                    .push(network.name.clone());
            }
        }
    }

    shared
        .into_iter()
        .map(|((a, b), mut nets)| {
            nets.sort();
            nets.dedup();
            (a, b, nets.join(", "))
        })
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docker::containers::{ContainerState, Health, PortMapping};
    use crate::docker::networks::NetworkMember;

    fn container(name: &str, ports: &[(u16, u16)]) -> ContainerInfo {
        ContainerInfo {
            source_path: None,
            source_dockerfile: None,
            source_build_args: None,
            source_image: None,
            id: format!("id-{name}"),
            name: name.to_string(),
            image: "img".to_string(),
            command: String::new(),
            state: ContainerState::Running,
            status: String::new(),
            health: Health::None,
            ports: ports
                .iter()
                .map(|(private, public)| PortMapping {
                    private: *private,
                    public: Some(*public),
                })
                .collect(),
            is_program: false,
            group: None,
        }
    }

    fn network(name: &str, members: &[&str]) -> NetworkInfo {
        NetworkInfo {
            id: format!("net-{name}"),
            name: name.to_string(),
            driver: "bridge".to_string(),
            scope: "local".to_string(),
            subnet: String::new(),
            gateway: String::new(),
            ip_range: String::new(),
            ipv6: false,
            internal: false,
            attachable: false,
            members: members
                .iter()
                .map(|member| NetworkMember {
                    container_id: format!("id-{member}"),
                    name: member.to_string(),
                    ipv4: String::new(),
                    ipv6: String::new(),
                })
                .collect(),
        }
    }

    #[test]
    fn detects_shared_host_port() {
        let containers = vec![
            container("web", &[(80, 8080)]),
            container("api", &[(80, 8080)]),
            container("db", &[(5432, 5432)]),
        ];
        let conflicts = port_conflicts(&containers);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].0, 8080);
        assert_eq!(conflicts[0].1, vec!["api".to_string(), "web".to_string()]);
    }

    #[test]
    fn ignores_single_port_use() {
        let containers = vec![container("web", &[(80, 8080)])];
        assert!(port_conflicts(&containers).is_empty());
    }

    #[test]
    fn lists_shared_network_edges() {
        let networks = vec![
            network("frontend", &["api", "web"]),
            network("backend", &["api", "db"]),
            network("both", &["api", "web"]),
        ];
        let edges = container_edges(&networks);
        assert_eq!(
            edges,
            vec![
                ("api".to_string(), "db".to_string(), "backend".to_string()),
                (
                    "api".to_string(),
                    "web".to_string(),
                    "both, frontend".to_string()
                ),
            ]
        );
    }
}
