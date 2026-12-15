use crate::app::Message;
use crate::docker::containers::ContainerInfo;
use crate::docker::projects::ProjectLanguage;
use crate::locale::{self, text};
use crate::theme;
use crate::ui::components::{self, hrow};
use crate::ui::icons;
use iced::widget::{column, container, scrollable};
use iced::{Element, Length};

#[derive(Default)]
pub struct ProjectsState {
    pub path: String,
    pub dockerfile: String,
    pub language: Option<ProjectLanguage>,
    pub name: String,
    pub image: String,
    pub build_args: String,
    pub ports: String,
    pub volumes: String,
    pub env: String,
    pub watch: bool,
    pub building: bool,
    pub logs: Vec<String>,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub rebuild_id: Option<String>,
}

pub fn view<'a>(state: &'a ProjectsState, containers: &'a [ContainerInfo]) -> Element<'a, Message> {
    let p = theme::palette();

    let header = components::page_header(
        icons::PROJECTS,
        "Build from project",
        "Create a PROGRAM container from a local project directory.",
        vec![components::action_button(
            icons::PLAY,
            "Build & Run",
            components::ButtonKind::Primary,
            if state.building { None } else { Some(Message::BuildProject) },
        )],
    );

    let detect = hrow(
        10,
        vec![
            components::action_button(
                icons::SEARCH,
                "Detect project",
                components::ButtonKind::Secondary,
                Some(Message::DetectProject),
            ),
            text(state.language.map(ProjectLanguage::label).unwrap_or("No project detected"))
                .size(11)
                .color(p.accent_cyan)
                .into(),
        ],
    );

    let watch_toggle: Element<'a, Message> = if state.watch {
        components::action_button(
            icons::CLOCK,
            "Watch mode: on",
            components::ButtonKind::Success,
            Some(Message::ProjectWatchToggled),
        )
    } else {
        components::action_button(
            icons::CLOCK,
            "Watch mode: off",
            components::ButtonKind::Secondary,
            Some(Message::ProjectWatchToggled),
        )
    };

    let form = components::section(
        "PROJECT",
        icons::FOLDER,
        vec![
            field("PROJECT DIRECTORY", "e.g. /home/user/my-app", &state.path, Message::ProjectPathChanged),
            detect.into(),
            field("DOCKERFILE PATH (relative to project)", "Dockerfile", &state.dockerfile, Message::ProjectDockerfileChanged),
            hrow(
                12,
                vec![
                    field("CONTAINER NAME", "my-program", &state.name, Message::ProjectNameChanged),
                    field("IMAGE TAG", "dockforge/my-app:latest", &state.image, Message::ProjectImageChanged),
                ],
            )
            .into(),
            field("BUILD ARGUMENTS (KEY=VALUE, one per line)", "NODE_ENV=production", &state.build_args, Message::ProjectBuildArgsChanged),
            hrow(
                12,
                vec![
                    field("PORTS (host:container, comma separated)", "8080:3000", &state.ports, Message::ProjectPortsChanged),
                    field("ENVIRONMENT (KEY=VALUE, one per line)", "APP_ENV=production", &state.env, Message::ProjectEnvChanged),
                ],
            )
            .into(),
            field("VOLUMES (host:container, comma separated)", "/host/data:/app/data", &state.volumes, Message::ProjectVolumesChanged),
            hrow(
                10,
                vec![
                    watch_toggle,
                    text("Rebuilds the PROGRAM container when source files change (checks every 5 seconds).")
                        .size(10)
                        .color(p.text_muted)
                        .into(),
                ],
            )
            .into(),
        ],
    );

    let mut programs = column![].spacing(6);
    let program_list: Vec<_> = containers.iter().filter(|c| c.is_program).collect();
    if program_list.is_empty() {
        programs = programs.push(
            text("No PROGRAM containers found on this host.")
                .size(11)
                .color(p.text_muted),
        );
    }
    for container in program_list {
        programs = programs.push(hrow(
            8,
            vec![
                column![
                    text(&container.name).size(12).color(p.text_primary),
                    text(&container.image).size(9).color(p.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill)
                .into(),
                components::action_button(
                    icons::RESTART,
                    "Load for rebuild",
                    components::ButtonKind::Secondary,
                    Some(Message::RebuildProgram(container.id.clone())),
                ),
            ],
        ));
    }

    let mut output = column![].spacing(4);
    for line in state.logs.iter().rev().take(120).rev() {
        output = output.push(
            iced::widget::text(line)
                .size(10)
                .font(iced::Font::MONOSPACE)
                .color(p.text_primary),
        );
    }
    if state.logs.is_empty() {
        output = output.push(
            text("Build logs will appear here.")
                .size(11)
                .color(p.text_muted),
        );
    }
    let build_output = container(
        column![
            text("BUILD OUTPUT").size(9).color(p.text_muted),
            scrollable(output).height(Length::Fixed(180.0)),
        ]
        .spacing(7),
    )
    .padding(12)
    .width(Length::Fill)
    .style(theme::inset_panel);

    let mut body = column![header].spacing(12);
    if state.building {
        body = body.push(components::loading_bar_auto(p.accent_cyan));
    }
    if let Some(error) = &state.error {
        body = body.push(components::banner(error.clone(), p.status_error));
    }
    if let Some(notice) = &state.notice {
        body = body.push(components::banner(notice.clone(), p.status_running));
    }
    body = body.push(components::section(
        "EXISTING PROGRAM CONTAINERS",
        icons::CONTAINERS,
        vec![programs.into()],
    ));
    body = body
        .push(form)
        .push(build_output);

    container(scrollable(body).height(Length::Fill))
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn field<'a>(
    label: &'static str,
    placeholder: &'static str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    components::field(
        label,
        locale::text_input(placeholder, value)
            .on_input(on_input)
            .padding(7)
            .style(theme::dark_input),
    )
}
