use crate::locale::text;
use crate::app::Message;
use crate::docker::images::ImageInfo;
use crate::theme;
use crate::ui::charts::format_bytes;
use iced::widget::{button, column, container, row, scrollable,  Space};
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
    let total_size: i64 = state.images.iter().map(|image| image.size).sum();

    let header = row![
        column![
            text("Images").size(26).color(theme::palette().text_primary),
            text(format!(
                "{} images  •  {} total",
                state.images.len(),
                format_bytes(total_size.max(0) as u64)
            ))
            .size(13)
            .color(theme::palette().text_muted),
        ]
        .spacing(4),
        Space::with_width(Length::Fill),
        crate::locale::text_input("Pull image (e.g. nginx:latest)…", &state.pull_input)
            .on_input(Message::ImagePullInputChanged)
            .on_submit(Message::PullImage)
            .padding(9)
            .width(Length::Fixed(280.0))
            .style(theme::dark_input),
        if state.pulling {
            button(text("Pulling…").size(13))
                .padding([9, 16])
                .style(theme::secondary_button)
        } else {
            button(text("Pull").size(13))
                .padding([9, 16])
                .style(theme::primary_button)
                .on_press(Message::PullImage)
        },
        button(text("Prune").size(13))
            .padding([9, 16])
            .style(theme::secondary_button)
            .on_press(Message::PruneImages),
        button(text("Refresh").size(13))
            .padding([9, 16])
            .style(theme::secondary_button)
            .on_press(Message::RefreshImages),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let registry_guide=container(column![text("DOCKER HUB / CUSTOM REGISTRY").size(10).color(theme::palette().text_muted),text("Use redis:7 for Docker Hub, or registry.example.com/team/image:tag for a custom registry. Credentials are sent with this pull and are not saved.").size(11).color(theme::palette().text_primary),row![crate::locale::text_input("Registry host (optional)",&state.registry_server).on_input(Message::RegistryServerChanged).padding(7).width(Length::Fill).style(theme::dark_input),crate::locale::text_input("Username (optional)",&state.registry_username).on_input(Message::RegistryUsernameChanged).padding(7).width(Length::Fill).style(theme::dark_input),crate::locale::text_input("Password / token (optional)",&state.registry_password).on_input(Message::RegistryPasswordChanged).padding(7).width(Length::Fill).secure(true).style(theme::dark_input)].spacing(8)].spacing(8)).padding(12).width(Length::Fill).style(theme::elevated_card);
    let service_form=container(column![text("SERVICE TEMPLATES").size(10).color(theme::palette().text_muted),text("Database presets use persistent named volumes and generate passwords when left blank. Published ports bind to loopback. Traefik Docker discovery requires adding the Docker socket mount explicitly.").size(10).color(theme::palette().text_muted),row![service_template("PostgreSQL",Message::QuickService("postgres".into())),service_template("MySQL",Message::QuickService("mysql".into())),service_template("MariaDB",Message::QuickService("mariadb".into())),service_template("Redis",Message::QuickService("redis".into())),service_template("MongoDB",Message::QuickService("mongo".into()))].spacing(6),row![service_template("Nginx",Message::QuickService("nginx".into())),service_template("Caddy",Message::QuickService("caddy".into())),service_template("Traefik proxy",Message::QuickService("traefik".into())),service_template("Asterisk",Message::QuickService("asterisk".into()))].spacing(6),row![crate::locale::text_input("Image",&state.service_image).on_input(Message::ServiceImageChanged).padding(7).width(Length::Fill).style(theme::dark_input),crate::locale::text_input("Container name",&state.service_name).on_input(Message::ServiceNameChanged).padding(7).width(Length::Fill).style(theme::dark_input),crate::locale::text_input("Host port",&state.service_port).on_input(Message::ServicePortChanged).padding(7).width(Length::Fixed(100.0)).style(theme::dark_input),button(text("Suggest port").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::SuggestServicePort),button(text("Open in browser").size(13)).padding([8, 12]).style(theme::secondary_button).on_press(Message::OpenServiceInBrowser)].spacing(8),crate::locale::text_input("Environment KEY=VALUE, comma separated",&state.service_env).on_input(Message::ServiceEnvChanged).padding(7).style(theme::dark_input),crate::locale::text_input("Volumes host:container (Traefik needs Docker socket)",&state.service_volumes).on_input(Message::ServiceVolumesChanged).padding(7).style(theme::dark_input),crate::locale::text_input("Command arguments, comma separated (Traefik template is preconfigured)",&state.service_command).on_input(Message::ServiceCommandChanged).padding(7).style(theme::dark_input),row![text("Template selected: ").size(10).color(theme::palette().text_muted),text(&state.service_kind).size(11).color(theme::palette().accent_cyan),Space::with_width(Length::Fill),button(text("Build and launch").size(13)).padding([8, 14]).style(theme::primary_button).on_press(Message::LaunchService)].align_y(Alignment::Center)].spacing(8)).padding(12).width(Length::Fill).style(theme::elevated_card);

    let mut body = column![].spacing(12);

    if state.pulling || !state.pull_status.is_empty() {
        body = body.push(
            container(
                text(if state.pull_status.is_empty() {
                    "Starting pull…"
                } else {
                    &state.pull_status
                })
                .size(11)
                .color(theme::palette().accent_cyan),
            )
            .padding([8, 12])
            .width(Length::Fill)
            .style(theme::elevated_card),
        );
    }

    if let Some(notice) = &state.notice {
        body = body.push(banner(notice.clone(), theme::palette().status_running));
    }
    if let Some(err) = &state.error {
        body = body.push(banner(err.clone(), theme::palette().status_error));
    }

    if state.loading && state.images.is_empty() {
        body = body.push(
            text("Loading images…")
                .size(13)
                .color(theme::palette().accent_cyan),
        );
    } else if state.images.is_empty() {
        body = body.push(
            text("No images found on this host.")
                .size(13)
                .color(theme::palette().text_muted),
        );
    }

    for image in &state.images {
        body = body.push(image_row(image));
    }

    column![
        header,
        registry_guide,
        service_form,
        scrollable(body).height(Length::Fill),
    ]
    .spacing(16)
    .padding(24)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn service_template<'a>(label:&'a str,message:Message)->Element<'a,Message>{button(text(label).size(13)).padding([8, 12]).style(theme::secondary_button).on_press(message).into()}

fn image_row<'a>(image: &'a ImageInfo) -> Element<'a, Message> {
    let tags: Vec<String> = if image.tags.is_empty() {
        vec!["<none>".to_string()]
    } else {
        image.tags.clone()
    };

    let mut tag_chips = row![].spacing(6);
    for tag in tags {
        tag_chips = tag_chips.push(
            container(text(tag).size(12).color(theme::palette().text_primary))
                .padding([3, 8])
                .style(theme::elevated_card),
        );
    }

    let created = chrono::DateTime::from_timestamp(image.created, 0)
        .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "-".to_string());

    let reference = image.reference();
    let dangling = image.is_dangling();

    container(
        row![
            column![
                tag_chips,
                row![
                    text(format!("ID {}", image.short_id()))
                        .size(10)
                        .color(theme::palette().text_muted),
                    text(format!("  •  {}", format_bytes(image.size.max(0) as u64)))
                        .size(10)
                        .color(theme::palette().text_muted),
                    text(format!("  •  created {created}"))
                        .size(10)
                        .color(theme::palette().text_muted),
                    text(format!("  •  {} container(s)", image.containers))
                        .size(10)
                        .color(theme::palette().text_muted),
                ],
            ]
            .spacing(6),
            Space::with_width(Length::Fill),
            if dangling {
                button(text("Run").size(13))
                    .padding([8, 12])
                    .style(theme::secondary_button)
            } else {
                button(text("Run").size(13))
                    .padding([8, 12])
                    .style(theme::primary_button)
                    .on_press(Message::RunImage(reference.clone()))
            },
            button(text("Remove").size(13))
                .padding([8, 12])
                .style(theme::danger_button)
                .on_press(Message::RemoveImage(reference.clone())),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::surface_card)
    .into()
}

fn banner<'a>(message: String, color: iced::Color) -> Element<'a, Message> {
    container(text(message).size(12).color(color))
        .padding([8, 12])
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(
                iced::Color::from_rgba(color.r, color.g, color.b, 0.12).into(),
            ),
            border: iced::Border {
                color: iced::Color::from_rgba(color.r, color.g, color.b, 0.5),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        })
        .into()
}
