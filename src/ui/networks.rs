use crate::locale::text;
use crate::app::Message;
use crate::docker::containers::ContainerInfo;
use crate::docker::networks::{DRIVERS, NetworkInfo};
use crate::theme;
use iced::widget::{button, column, container, row, scrollable,  Space};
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
    let total_members: usize = state.networks.iter().map(|n| n.members.len()).sum();
    let header = row![
        column![
            text("Networks").size(26).color(theme::palette().text_primary),
            text(format!(
                "{} networks  •  {total_members} container endpoint(s)",
                state.networks.len()
            ))
            .size(13)
            .color(theme::palette().text_muted),
        ]
        .spacing(4),
        Space::with_width(Length::Fill),
        button(text("Prune").size(13))
            .padding([9, 16])
            .style(theme::secondary_button)
            .on_press(Message::PruneNetworks),
        button(text("Refresh").size(13))
            .padding([9, 16])
            .style(theme::secondary_button)
            .on_press(Message::RefreshNetworks),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let create_box = create_form(state);

    let mut body = column![].spacing(12);

    if let Some(notice) = &state.notice {
        body = body.push(banner(notice.clone(), theme::palette().status_running));
    }
    if let Some(err) = &state.error {
        body = body.push(banner(err.clone(), theme::palette().status_error));
    }

    let conflicts = port_conflicts(containers);
    if !conflicts.is_empty() {
        let mut lines = column![].spacing(3);
        for (port, names) in &conflicts {
            lines = lines.push(
                text(format!("Port {port} → {}", names.join(", ")))
                    .size(11)
                    .color(theme::palette().status_error),
            );
        }
        body = body.push(
            container(
                column![
                    text("PORT CONFLICTS DETECTED")
                        .size(10)
                        .color(theme::palette().status_error),
                    text(
                        "More than one container publishes the same host port. Check the bindings before reconnecting or recreating containers.",
                    )
                    .size(11)
                    .color(theme::palette().text_muted),
                    lines,
                ]
                .spacing(6),
            )
            .padding(12)
            .width(Length::Fill)
            .style(|_| container::Style {
                background: Some(
                    iced::Color::from_rgba(
                        theme::palette().status_error.r,
                        theme::palette().status_error.g,
                        theme::palette().status_error.b,
                        0.10,
                    )
                    .into(),
                ),
                border: iced::Border {
                    color: iced::Color::from_rgba(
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

    let edges = container_edges(&state.networks);
    if !edges.is_empty() {
        let mut lines = column![].spacing(4);
        for (a, b, via) in &edges {
            lines = lines.push(
                row![
                    text(a.clone()).size(11).color(theme::palette().text_primary),
                    text("──").size(11).color(theme::palette().accent_indigo),
                    text(via.clone()).size(11).color(theme::palette().accent_cyan),
                    text("──").size(11).color(theme::palette().accent_indigo),
                    text(b.clone()).size(11).color(theme::palette().text_primary),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        body = body.push(
            container(
                column![
                    text("CONTAINER CONNECTION GRAPH")
                        .size(10)
                        .color(theme::palette().text_muted),
                    text("Containers that share one or more networks can reach each other directly.")
                        .size(11)
                        .color(theme::palette().text_muted),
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
        body = body.push(
            text("Loading networks…")
                .size(13)
                .color(theme::palette().accent_cyan),
        );
    } else if state.networks.is_empty() {
        body = body.push(
            text("No networks found on this host.")
                .size(13)
                .color(theme::palette().text_muted),
        );
    }

    for network in &state.networks {
        body = body.push(network_card(network, state));
    }

    column![
        header,
        create_box,
        scrollable(body).height(Length::Fill),
    ]
    .spacing(14)
    .padding(24)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn create_form<'a>(state: &'a NetworksState) -> Element<'a, Message> {
    let mut drivers = row![].spacing(6);
    for driver in DRIVERS {
        let active = state.driver_or_default() == driver;
        drivers = drivers.push(
            button(text(driver).size(13))
                .padding([8, 12])
                .style(theme::nav_button(active))
                .on_press(Message::NetworkDriverChanged(driver.to_string())),
        );
    }

    let toggles = row![
        toggle_chip("IPv6", state.ipv6, Message::NetworkIpv6Toggled(!state.ipv6)),
        toggle_chip("Internal", state.internal, Message::NetworkInternalToggled(!state.internal)),
        toggle_chip("Attachable", state.attachable, Message::NetworkAttachableToggled(!state.attachable)),
    ]
    .spacing(6);

    container(
        column![
            text("CREATE NETWORK").size(9).color(theme::palette().text_muted),
            row![
                crate::locale::text_input("Name…", &state.name)
                    .on_input(Message::NetworkNameChanged)
                    .on_submit(Message::CreateNetwork)
                    .padding(8)
                    .width(Length::Fixed(210.0))
                    .style(theme::dark_input),
                crate::locale::text_input("Subnet (e.g. 172.28.0.0/16)", &state.subnet)
                    .on_input(Message::NetworkSubnetChanged)
                    .padding(8)
                    .width(Length::Fixed(200.0))
                    .style(theme::dark_input),
                crate::locale::text_input("Gateway", &state.gateway)
                    .on_input(Message::NetworkGatewayChanged)
                    .padding(8)
                    .width(Length::Fixed(140.0))
                    .style(theme::dark_input),
                crate::locale::text_input("IP range", &state.ip_range)
                    .on_input(Message::NetworkIpRangeChanged)
                    .padding(8)
                    .width(Length::Fixed(140.0))
                    .style(theme::dark_input),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                text("DRIVER").size(9).color(theme::palette().text_muted),
                drivers,
                Space::with_width(Length::Fixed(10.0)),
                toggles,
                Space::with_width(Length::Fill),
                if state.busy {
                    button(text("Creating…").size(13))
                        .padding([8, 14])
                        .style(theme::secondary_button)
                } else {
                    button(text("Create").size(13))
                        .padding([8, 14])
                        .style(theme::primary_button)
                        .on_press(Message::CreateNetwork)
                },
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    )
    .padding(12)
    .width(Length::Fill)
    .style(theme::elevated_card)
    .into()
}

fn network_card<'a>(network: &'a NetworkInfo, state: &'a NetworksState) -> Element<'a, Message> {
    let mut info_chips = row![].spacing(6);
    info_chips = info_chips.push(chip(format!("driver {}", network.driver), theme::palette().accent_indigo));
    info_chips = info_chips.push(chip(format!("scope {}", network.scope), theme::palette().text_muted));
    if !network.subnet.is_empty() {
        info_chips = info_chips.push(chip(format!("subnet {}", network.subnet), theme::palette().accent_cyan));
    }
    if !network.gateway.is_empty() {
        info_chips = info_chips.push(chip(format!("gw {}", network.gateway), theme::palette().text_muted));
    }
    if !network.ip_range.is_empty() {
        info_chips = info_chips.push(chip(format!("range {}", network.ip_range), theme::palette().text_muted));
    }
    if network.ipv6 {
        info_chips = info_chips.push(chip("IPv6".to_string(), theme::palette().status_running));
    }
    if network.internal {
        info_chips = info_chips.push(chip("internal".to_string(), theme::palette().status_warning));
    }
    if network.attachable {
        info_chips = info_chips.push(chip("attachable".to_string(), theme::palette().status_running));
    }

    let is_selected = state.selected.as_deref() == Some(network.id.as_str());

    let header_row = row![
        column![
            row![
                text(&network.name).size(15).color(theme::palette().text_primary),
                text(format!("id {}", short_id(&network.id)))
                    .size(10)
                    .color(theme::palette().text_muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            info_chips,
        ]
        .spacing(6),
        Space::with_width(Length::Fill),
        button(text(if is_selected { "Close" } else { "Connect…" }).size(13))
            .padding([8, 12])
            .style(theme::nav_button(is_selected))
            .on_press(Message::SelectNetwork(network.id.clone())),
        if network.is_builtin() {
            button(text("Built-in").size(13))
                .padding([8, 12])
                .style(theme::secondary_button)
        } else {
            button(text("Remove").size(13))
                .padding([8, 12])
                .style(theme::danger_button)
                .on_press(Message::RemoveNetwork(network.id.clone()))
        },
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut content = column![header_row].spacing(10);

    if network.members.is_empty() {
        content = content.push(
            text("No containers connected.")
                .size(11)
                .color(theme::palette().text_muted),
        );
    } else {
        let mut members = column![].spacing(4);
        for member in &network.members {
            let ip = if member.ipv4.is_empty() {
                "no IPv4".to_string()
            } else {
                member.ipv4.clone()
            };
            let ipv6: Element<'_, Message> = if member.ipv6.is_empty() {
                Space::with_width(Length::FillPortion(2)).into()
            } else {
                text(member.ipv6.clone())
                    .size(11)
                    .font(iced::Font::MONOSPACE)
                    .color(theme::palette().text_muted)
                    .width(Length::FillPortion(2))
                    .into()
            };
            members = members.push(
                row![
                    text(&member.name)
                        .size(12)
                        .color(theme::palette().text_primary)
                        .width(Length::FillPortion(2)),
                    text(ip)
                        .size(11)
                        .font(iced::Font::MONOSPACE)
                        .color(theme::palette().accent_cyan)
                        .width(Length::FillPortion(2)),
                    ipv6,
                    button(text("Disconnect").size(13))
                        .padding([8, 12])
                        .style(theme::danger_button)
                        .on_press(Message::DisconnectFromNetwork {
                            network_id: network.id.clone(),
                            container: member.container_id.clone(),
                        }),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        content = content.push(members);
    }

    if is_selected {
        content = content.push(horizontal_divider());
        content = content.push(
            column![
                text("CONNECT CONTAINER").size(9).color(theme::palette().text_muted),
                row![
                    crate::locale::text_input("Container name or ID…", &state.connect_container)
                        .on_input(Message::ConnectContainerChanged)
                        .padding(8)
                        .width(Length::Fixed(220.0))
                        .style(theme::dark_input),
                    crate::locale::text_input("Static IPv4 (optional)", &state.connect_ip)
                        .on_input(Message::ConnectIpChanged)
                        .padding(8)
                        .width(Length::Fixed(180.0))
                        .style(theme::dark_input),
                    crate::locale::text_input("Aliases (comma separated)", &state.connect_alias)
                        .on_input(Message::ConnectAliasChanged)
                        .on_submit(Message::ConnectToNetwork(network.id.clone()))
                        .padding(8)
                        .width(Length::Fixed(220.0))
                        .style(theme::dark_input),
                    button(text("Connect").size(13))
                        .padding([8, 14])
                        .style(theme::primary_button)
                        .on_press(Message::ConnectToNetwork(network.id.clone())),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(6),
        );
    }

    container(content)
        .padding(14)
        .width(Length::Fill)
        .style(theme::surface_card)
        .into()
}

fn horizontal_divider<'a>() -> Element<'a, Message> {
    container(Space::with_height(1))
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(theme::palette().border_subtle.into()),
            ..Default::default()
        })
        .into()
}

fn chip(label: String, color: iced::Color) -> Element<'static, Message> {
    container(text(label).size(10).color(color))
        .padding([3, 8])
        .style(theme::elevated_card)
        .into()
}

fn toggle_chip<'a>(label: &'a str, active: bool, on_press: Message) -> Element<'a, Message> {
    button(text(label).size(13))
        .padding([8, 12])
        .style(theme::nav_button(active))
        .on_press(on_press)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docker::containers::{ContainerState, Health, PortMapping};
    use crate::docker::networks::NetworkMember;

    fn container(name: &str, ports: &[(u16, u16)]) -> ContainerInfo {
        ContainerInfo {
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
