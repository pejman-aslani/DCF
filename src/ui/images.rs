use crate::app::Message;
use crate::docker::images::ImageInfo;
use crate::locale::{self, text};
use crate::theme;
use crate::ui::charts::format_bytes;
use crate::ui::components::{self, hrow};
use crate::ui::icons;
use iced::widget::{button, column, container, scrollable};
use iced::{Alignment, Element, Length};

#[derive(Default)]
pub struct ImagesState {
    pub images: Vec<ImageInfo>,
    pub loading: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub pull_input: String,
    pub pulling: bool,
    pub pull_status: String,
    pub pull_target: Option<String>,
    pub pull_epoch: u64,
    pub registry_username:String,
    pub registry_password:String,
    pub registry_server:String,
    pub service_kind:String,
    pub service_image:String,
    pub service_name:String,
    pub service_port:String,
    pub service_env:String,
    pub service_volumes:String,
    pub service_command:String,
}

pub fn view(state: &ImagesState) -> Element<'_, Message> {
    let p = theme::palette();
    let total_size: i64 = state.images.iter().map(|image| image.size).sum();

    let pull_input = locale::text_input("Pull image (e.g. nginx:latest)…", &state.pull_input)
        .on_input(Message::ImagePullInputChanged)
        .on_submit(Message::PullImage)
        .padding(8)
        .width(Length::Fixed(260.0))
        .style(theme::dark_input);
    let pull_button: Element<'_, Message> = if state.pulling {
        components::action_button(icons::IMPORT, "Pulling…", components::ButtonKind::Secondary, None)
    } else {
        components::action_button(icons::IMPORT, "Pull", components::ButtonKind::Primary, Some(Message::PullImage))
    };

    let header = components::page_header(
        icons::IMAGES,
        "Images",
        format!(
            "{} {}  •  {} {}",
            state.images.len(),
            locale::translate("Images"),
            format_bytes(total_size.max(0) as u64),
            locale::translate("total")
        ),
        vec![
            pull_input.into(),
            pull_button,
            components::action_button(icons::REMOVE, "Prune", components::ButtonKind::Secondary, Some(Message::PruneImages)),
            components::action_button(icons::REFRESH, "Refresh", components::ButtonKind::Secondary, Some(Message::RefreshImages)),
        ],
    );

    let mut body = column![].spacing(12);
    if state.loading || state.pulling {
        body = body.push(components::loading_bar_auto(p.accent_cyan));
    }

    let registry_guide = components::section(
        "DOCKER HUB / CUSTOM REGISTRY",
        icons::IMAGE,
        vec![
            text("Use redis:7 for Docker Hub, or registry.example.com/team/image:tag for a custom registry. Credentials are sent with this pull and are not saved.")
                .size(12)
                .color(p.text_muted)
                .into(),
            hrow(
                8,
                vec![
                    locale::text_input("Registry host (optional)", &state.registry_server)
                        .on_input(Message::RegistryServerChanged)
                        .padding(7)
                        .width(Length::Fill)
                        .style(theme::dark_input)
                        .into(),
                    locale::text_input("Username (optional)", &state.registry_username)
                        .on_input(Message::RegistryUsernameChanged)
                        .padding(7)
                        .width(Length::Fill)
                        .style(theme::dark_input)
                        .into(),
                    locale::text_input("Password / token (optional)", &state.registry_password)
                        .on_input(Message::RegistryPasswordChanged)
                        .padding(7)
                        .width(Length::Fill)
                        .secure(true)
                        .style(theme::dark_input)
                        .into(),
                ],
            )
            .into(),
        ],
    );

    let templates = hrow(
        6,
        vec![
            service_template("PostgreSQL", Message::QuickService("postgres".into())),
            service_template("MySQL", Message::QuickService("mysql".into())),
            service_template("MariaDB", Message::QuickService("mariadb".into())),
            service_template("Redis", Message::QuickService("redis".into())),
            service_template("MongoDB", Message::QuickService("mongo".into())),
            service_template("Nginx", Message::QuickService("nginx".into())),
            service_template("Caddy", Message::QuickService("caddy".into())),
            service_template("Traefik proxy", Message::QuickService("traefik".into())),
            service_template("Asterisk", Message::QuickService("asterisk".into())),
        ],
    );

    let service_form = components::section(
        "SERVICE TEMPLATES",
        icons::DATABASE,
        vec![
            text("Database presets use persistent named volumes and generate passwords when left blank. Published ports bind to loopback. Traefik Docker discovery requires adding the Docker socket mount explicitly.")
                .size(12)
                .color(p.text_muted)
                .into(),
            templates.into(),
            hrow(
                8,
                vec![
                    locale::text_input("Image", &state.service_image)
                        .on_input(Message::ServiceImageChanged)
                        .padding(7)
                        .width(Length::Fill)
                        .style(theme::dark_input)
                        .into(),
                    locale::text_input("Container name", &state.service_name)
                        .on_input(Message::ServiceNameChanged)
                        .padding(7)
                        .width(Length::Fill)
                        .style(theme::dark_input)
                        .into(),
                    locale::text_input("Host port", &state.service_port)
                        .on_input(Message::ServicePortChanged)
                        .padding(7)
                        .width(Length::Fixed(100.0))
                        .style(theme::dark_input)
                        .into(),
                    components::action_button(icons::SWAP, "Suggest port", components::ButtonKind::Secondary, Some(Message::SuggestServicePort)),
                    components::action_button(icons::WEB, "Open in browser", components::ButtonKind::Secondary, Some(Message::OpenServiceInBrowser)),
                ],
            )
            .into(),
            locale::text_input("Environment KEY=VALUE, comma separated", &state.service_env)
                .on_input(Message::ServiceEnvChanged)
                .padding(7)
                .style(theme::dark_input)
                .into(),
            locale::text_input("Volumes host:container (Traefik needs Docker socket)", &state.service_volumes)
                .on_input(Message::ServiceVolumesChanged)
                .padding(7)
                .style(theme::dark_input)
                .into(),
            locale::text_input("Command arguments, comma separated (Traefik template is preconfigured)", &state.service_command)
                .on_input(Message::ServiceCommandChanged)
                .padding(7)
                .style(theme::dark_input)
                .into(),
            hrow(
                8,
                vec![
                    text("Template selected: ").size(12).color(p.text_muted).into(),
                    iced::widget::text(if state.service_kind.is_empty() {
                        "—".to_string()
                    } else {
                        state.service_kind.clone()
                    })
                    .size(13)
                    .color(p.accent_cyan)
                    .into(),
                    components::spacer(),
                    components::action_button(icons::PLAY, "Build and launch", components::ButtonKind::Primary, Some(Message::LaunchService)),
                ],
            )
            .into(),
        ],
    );

    body = body.push(registry_guide);

    if state.pulling || !state.pull_status.is_empty() {
        body = body.push(components::banner(
            if state.pull_status.is_empty() {
                "Starting pull…".to_string()
            } else {
                state.pull_status.clone()
            },
            p.accent_cyan,
        ));
    }
    if let Some(notice) = &state.notice {
        body = body.push(components::banner(notice.clone(), p.status_running));
    }
    if let Some(err) = &state.error {
        body = body.push(components::banner(err.clone(), p.status_error));
    }

    if state.loading && state.images.is_empty() {
        body = body.push(loading_state("Loading images…"));
    } else if state.images.is_empty() {
        body = body.push(components::empty_state(
            icons::IMAGES,
            "No images found on this host.",
            "Pull an image from a registry to get started.",
            Some(components::action_button(
                icons::REFRESH,
                "Refresh",
                components::ButtonKind::Primary,
                Some(Message::RefreshImages),
            )),
        ));
    } else {
        let mut rows = column![].spacing(8);
        for image in &state.images {
            rows = rows.push(image_row(image));
        }
        body = body.push(rows);
    }

    body = body.push(service_form);

    column![
        header,
        scrollable(body).height(Length::Fill).width(Length::Fill)
    ]
    .spacing(14)
    .padding(24)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn service_template<'a>(label: &'a str, message: Message) -> Element<'a, Message> {
    button(text(label).size(13))
        .padding([7, 11])
        .style(theme::secondary_button)
        .on_press(message)
        .into()
}

fn image_row<'a>(image: &'a ImageInfo) -> Element<'a, Message> {
    let p = theme::palette();
    let tags: Vec<String> = if image.tags.is_empty() {
        vec!["<none>".to_string()]
    } else {
        image.tags.clone()
    };

    let mut tag_chips = vec![];
    for tag in tags {
        tag_chips.push(components::chip(tag, p.text_primary));
    }
    let tag_chips = hrow(5, tag_chips);

    let created = chrono::DateTime::from_timestamp(image.created, 0)
        .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "-".to_string());

    let reference = image.reference();
    let dangling = image.is_dangling();

    let run = if dangling {
        components::action_button(icons::PLAY, "Run", components::ButtonKind::Secondary, None)
    } else {
        components::action_button(
            icons::PLAY,
            "Run",
            components::ButtonKind::Primary,
            Some(Message::RunImage(reference.clone())),
        )
    };

    container(
        hrow(
            10,
            vec![
                column![
                    tag_chips,
                    hrow(
                        6,
                        vec![
                            text(format!("{} {}", crate::locale::translate("ID"), image.short_id()))
                                .size(11)
                                .color(p.text_muted)
                                .into(),
                            iced::widget::text(format_bytes(image.size.max(0) as u64))
                                .size(11)
                                .color(p.text_muted)
                                .into(),
                            iced::widget::text(created)
                                .size(11)
                                .color(p.text_muted)
                                .into(),
                            text(format!(
                                "{} {}",
                                image.containers,
                                crate::locale::translate("container(s)")
                            ))
                            .size(11)
                            .color(p.text_muted)
                            .into(),
                        ],
                    ),
                ]
                .spacing(5)
                .width(Length::Fill)
                .into(),
                run,
                components::action_button(
                    icons::REMOVE,
                    "Remove",
                    components::ButtonKind::Danger,
                    Some(Message::RemoveImage(reference)),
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
