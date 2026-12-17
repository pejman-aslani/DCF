use crate::locale::text;
use crate::app::Message;
use crate::config::{DockerEndpoint, HostProfile};
use crate::theme;
use crate::ui::components::{self, hrow, hrow_aligned};
use crate::ui::icons;
use crate::ui::modals::overlay;
use iced::widget::{button, column, container};
use iced::{Alignment, Element, Length};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointKind {
    Local,
    Tcp,
    Tls,
    Ssh,
}

#[derive(Debug, Clone)]
pub struct ConnectModalState {
    pub kind: EndpointKind,
    pub name: String,
    pub socket_path: String,
    pub tcp_url: String,
    pub ca_path: String,
    pub cert_path: String,
    pub key_path: String,
    pub ssh_user: String,
    pub ssh_host: String,
    pub ssh_port: String,
    pub ssh_key: String,
    pub ssh_remote_socket: String,
    pub error: Option<String>,
}

impl Default for ConnectModalState {
    fn default() -> Self {
        Self {
            kind: EndpointKind::Ssh,
            name: String::new(),
            socket_path: crate::config::local_socket_placeholder().to_string(),
            tcp_url: "tcp://127.0.0.1:2375".to_string(),
            ca_path: String::new(),
            cert_path: String::new(),
            key_path: String::new(),
            ssh_user: "root".to_string(),
            ssh_host: String::new(),
            ssh_port: "22".to_string(),
            ssh_key: String::new(),
            ssh_remote_socket: "/var/run/docker.sock".to_string(),
            error: None,
        }
    }
}

impl ConnectModalState {
    pub fn build_profile(&self) -> Result<HostProfile, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Host name is required".to_string());
        }

        let endpoint = match self.kind {
            EndpointKind::Local => DockerEndpoint::LocalSocket {
                path: PathBuf::from(self.socket_path.trim()),
            },
            EndpointKind::Tcp => {
                let url = self.tcp_url.trim();
                if url.is_empty() {
                    return Err("TCP URL is required".to_string());
                }
                DockerEndpoint::Tcp {
                    url: url.to_string(),
                }
            }
            EndpointKind::Tls => {
                let url = self.tcp_url.trim();
                if url.is_empty() {
                    return Err("TLS URL is required".to_string());
                }
                DockerEndpoint::Tls {
                    url: url.to_string(),
                    ca_path: PathBuf::from(self.ca_path.trim()),
                    cert_path: PathBuf::from(self.cert_path.trim()),
                    key_path: PathBuf::from(self.key_path.trim()),
                }
            }
            EndpointKind::Ssh => {
                let host = self.ssh_host.trim();
                let user = self.ssh_user.trim();
                if host.is_empty() || user.is_empty() {
                    return Err("SSH user and host are required".to_string());
                }
                let port = self
                    .ssh_port
                    .trim()
                    .parse::<u16>()
                    .map_err(|_| "Invalid SSH port".to_string())?;
                let key = self.ssh_key.trim();
                DockerEndpoint::Ssh {
                    user: user.to_string(),
                    host: host.to_string(),
                    port,
                    identity_file: if key.is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(key))
                    },
                    remote_socket: self.ssh_remote_socket.trim().to_string(),
                }
            }
        };

        Ok(HostProfile::new(name.to_string(), endpoint, true))
    }
}

pub fn view<'a>(state: &'a ConnectModalState) -> Element<'a, Message> {
    let p = theme::palette();

    let tabs = hrow(
        6,
        vec![
            tab_btn("SSH", EndpointKind::Ssh, state.kind),
            tab_btn("TCP", EndpointKind::Tcp, state.kind),
            tab_btn("TLS (mTLS)", EndpointKind::Tls, state.kind),
            tab_btn("Local Socket", EndpointKind::Local, state.kind),
        ],
    );

    let name_input = column![
        text("Display Name").size(13).color(theme::palette().text_muted),
        crate::locale::text_input("e.g. Production Server", &state.name)
            .on_input(Message::ConnectNameChanged)
            .padding(10)
            .style(theme::dark_input),
    ]
    .spacing(4);

    let fields: Element<'a, Message> = match state.kind {
        EndpointKind::Local => column![
            text("Unix Socket Path").size(13).color(theme::palette().text_muted),
            crate::locale::text_input(crate::config::local_socket_placeholder(), &state.socket_path)
                .on_input(Message::ConnectSocketChanged)
                .padding(10)
                .style(theme::dark_input),
        ]
        .spacing(4)
        .into(),
        EndpointKind::Tcp => column![
            text("Docker TCP URL").size(13).color(theme::palette().text_muted),
            crate::locale::text_input("tcp://192.168.1.50:2375", &state.tcp_url)
                .on_input(Message::ConnectTcpUrlChanged)
                .padding(10)
                .style(theme::dark_input),
        ]
        .spacing(4)
        .into(),
        EndpointKind::Tls => column![
            text("Docker HTTPS URL").size(13).color(theme::palette().text_muted),
            crate::locale::text_input("https://docker.example.com:2376", &state.tcp_url)
                .on_input(Message::ConnectTcpUrlChanged)
                .padding(10)
                .style(theme::dark_input),
            text("CA Certificate (ca.pem)")
                .size(13)
                .color(theme::palette().text_muted),
            crate::locale::text_input("/path/to/ca.pem", &state.ca_path)
                .on_input(Message::ConnectCaChanged)
                .padding(10)
                .style(theme::dark_input),
            text("Client Certificate (cert.pem)")
                .size(13)
                .color(theme::palette().text_muted),
            crate::locale::text_input("/path/to/cert.pem", &state.cert_path)
                .on_input(Message::ConnectCertChanged)
                .padding(10)
                .style(theme::dark_input),
            text("Client Key (key.pem)")
                .size(13)
                .color(theme::palette().text_muted),
            crate::locale::text_input("/path/to/key.pem", &state.key_path)
                .on_input(Message::ConnectKeyChanged)
                .padding(10)
                .style(theme::dark_input),
        ]
        .spacing(6)
        .into(),
        EndpointKind::Ssh => column![
            hrow_aligned(
                8,
                Alignment::Start,
                vec![
                    column![
                        text("SSH User").size(13).color(theme::palette().text_muted),
                        crate::locale::text_input("root", &state.ssh_user)
                            .on_input(Message::ConnectSshUserChanged)
                            .padding(10)
                            .style(theme::dark_input),
                    ]
                    .spacing(4)
                    .width(Length::FillPortion(2))
                    .into(),
                    column![
                        text("Host / IP").size(13).color(theme::palette().text_muted),
                        crate::locale::text_input("10.0.0.12", &state.ssh_host)
                            .on_input(Message::ConnectSshHostChanged)
                            .padding(10)
                            .style(theme::dark_input),
                    ]
                    .spacing(4)
                    .width(Length::FillPortion(4))
                    .into(),
                    column![
                        text("Port").size(13).color(theme::palette().text_muted),
                        crate::locale::text_input("22", &state.ssh_port)
                            .on_input(Message::ConnectSshPortChanged)
                            .padding(10)
                            .style(theme::dark_input),
                    ]
                    .spacing(4)
                    .width(Length::FillPortion(1))
                    .into(),
                ],
            ),
            text("Identity File (optional, e.g. ~/.ssh/id_ed25519)")
                .size(13)
                .color(theme::palette().text_muted),
            crate::locale::text_input("Leave empty for ssh-agent / default key", &state.ssh_key)
                .on_input(Message::ConnectSshKeyChanged)
                .padding(10)
                .style(theme::dark_input),
            text("Remote Docker Socket")
                .size(13)
                .color(theme::palette().text_muted),
            crate::locale::text_input("/var/run/docker.sock", &state.ssh_remote_socket)
                .on_input(Message::ConnectSshRemoteSocketChanged)
                .padding(10)
                .style(theme::dark_input),
        ]
        .spacing(6)
        .into(),
    };

    let err_view: Option<Element<'a, Message>> = state
        .error
        .as_ref()
        .map(|err| components::banner(err.clone(), p.status_error));

    let header = hrow(
        10,
        vec![
            components::icon_badge(icons::CONNECT, p.accent_cyan),
            column![
                text("Add Docker Host").size(19).color(p.text_primary),
                text("Connect to a local socket, TCP/TLS endpoint, or a host over SSH.")
                    .size(12)
                    .color(p.text_muted),
            ]
            .spacing(2)
            .into(),
            components::spacer(),
            components::action_button(
                icons::CLOSE,
                "Close",
                components::ButtonKind::Ghost,
                Some(Message::CloseConnectModal),
            ),
        ],
    );

    let footer = hrow(
        8,
        vec![
            components::spacer(),
            components::action_button(
                icons::CLOSE,
                "Cancel",
                components::ButtonKind::Secondary,
                Some(Message::CloseConnectModal),
            ),
            components::action_button(
                icons::CHECK,
                "Save & Connect",
                components::ButtonKind::Primary,
                Some(Message::SubmitConnectModal),
            ),
        ],
    );

    let mut content = column![header, components::divider(), tabs, name_input, fields];
    if let Some(err_view) = err_view {
        content = content.push(err_view);
    }
    content = content.push(components::divider()).push(footer);

    let card = container(content.spacing(12))
        .padding(20)
        .width(Length::Fixed(540.0))
        .style(theme::surface_card);

    overlay(card.into())
}

fn tab_btn<'a>(label: &'a str, kind: EndpointKind, current: EndpointKind) -> Element<'a, Message> {
    button(text(label).size(13))
        .padding([7, 12])
        .style(theme::nav_button(kind == current))
        .on_press(Message::ConnectKindChanged(kind))
        .into()
}
