use crate::app::Message;
use crate::config::SourceBinding;
use crate::docker::containers::ContainerInfo;
use crate::docker::projects::{self, ProjectLanguage};
use crate::locale::{self, text};
use crate::theme;
use crate::ui::components::{self, hrow};
use crate::ui::icons;
use iced::widget::{column, container, scrollable};
use iced::{Element, Length};
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct SourceEditorState {
    pub container_id: String,
    pub container_name: String,
    pub path: String,
    pub dockerfile: String,
    pub image: String,
    pub build_args: String,
}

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
    pub source_editor: Option<SourceEditorState>,
    /// Container currently being rebuilt by a source upgrade.
    pub upgrading_id: Option<String>,
    pub upgrading_name: Option<String>,
}

pub fn view<'a>(
    state: &'a ProjectsState,
    containers: &'a [ContainerInfo],
    bindings: &'a HashMap<String, SourceBinding>,
    host_id: &'a str,
) -> Element<'a, Message> {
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
                .size(13)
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
                        .size(12)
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
                .size(13)
                .color(p.text_muted),
        );
    }
    for container in program_list {
        programs = programs.push(hrow(
            8,
            vec![
                column![
                    text(&container.name).size(13).color(p.text_primary),
                    text(&container.image).size(11).color(p.text_muted),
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
                .size(12)
                .font(iced::Font::MONOSPACE)
                .color(p.text_primary),
        );
    }
    if state.logs.is_empty() {
        output = output.push(
            text("Build logs will appear here.")
                .size(13)
                .color(p.text_muted),
        );
    }
    let build_output = container(
        column![
            text("BUILD OUTPUT").size(11).color(p.text_muted),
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
        if let Some(name) = &state.upgrading_name {
            body = body.push(components::banner(
                format!("Upgrading {name} from source…"),
                p.accent_cyan,
            ));
        }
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
    if let Some(editor) = source_editor_section(state, bindings, host_id) {
        body = body.push(editor);
    }
    body = body
        .push(source_sync_section(state, containers, bindings, host_id))
        .push(form)
        .push(build_output);

    container(scrollable(body).height(Length::Fill))
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn source_editor_section<'a>(
    state: &'a ProjectsState,
    bindings: &'a HashMap<String, SourceBinding>,
    host_id: &'a str,
) -> Option<Element<'a, Message>> {
    let editor = state.source_editor.as_ref()?;
    let p = theme::palette();
    let has_binding = bindings.contains_key(&format!("{host_id}:{}", editor.container_name));
    let heading = format!("{} · {}", locale::translate("SOURCE LINK"), editor.container_name);

    let mut actions: Vec<Element<'a, Message>> = vec![
        components::action_button(
            icons::CHECK,
            "Save source link",
            components::ButtonKind::Primary,
            Some(Message::SaveSourceBinding),
        ),
        components::action_button(
            icons::CLOSE,
            "Cancel",
            components::ButtonKind::Ghost,
            Some(Message::CloseSourceEditor),
        ),
    ];
    if has_binding {
        actions.push(components::action_button(
            icons::REMOVE,
            "Remove link",
            components::ButtonKind::Danger,
            Some(Message::ClearSourceBinding),
        ));
    }

    let children = vec![
        text(format!("Container: {}", editor.container_name))
            .size(12)
            .color(p.text_muted)
            .into(),
        field(
            "PROJECT DIRECTORY",
            "e.g. /home/user/my-app",
            &editor.path,
            Message::SourcePathChanged,
        ),
        hrow(
            12,
            vec![
                field(
                    "DOCKERFILE PATH (relative to project)",
                    "Dockerfile",
                    &editor.dockerfile,
                    Message::SourceDockerfileChanged,
                ),
                field(
                    "IMAGE TAG (optional)",
                    "dockforge/my-app:latest",
                    &editor.image,
                    Message::SourceImageChanged,
                ),
            ],
        )
        .into(),
        field(
            "BUILD ARGUMENTS (KEY=VALUE, one per line)",
            "NODE_ENV=production",
            &editor.build_args,
            Message::SourceBuildArgsChanged,
        ),
        hrow(8, actions).into(),
        text("Upgrade builds on this machine and recreates the container in place, preserving its published ports, mounts, environment, labels and networks.")
            .size(12)
            .color(p.text_muted)
            .into(),
    ];

    Some(components::section(&heading, icons::LINK, children))
}

fn source_sync_section<'a>(
    state: &'a ProjectsState,
    containers: &'a [ContainerInfo],
    bindings: &'a HashMap<String, SourceBinding>,
    host_id: &'a str,
) -> Element<'a, Message> {
    let p = theme::palette();
    let mut list = column![].spacing(7);

    let mut ordered: Vec<&ContainerInfo> = containers.iter().collect();
    ordered.sort_by(|a, b| {
        b.state
            .is_active()
            .cmp(&a.state.is_active())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    if ordered.is_empty() {
        list = list.push(
            text("No containers found on this host.")
                .size(13)
                .color(p.text_muted),
        );
    }

    for item in ordered {
        let binding = projects::resolve_source(item, bindings, host_id);
        let linked = binding.is_some();
        let upgrading = state.upgrading_id.as_deref() == Some(item.id.as_str());

        let mut title_items: Vec<Element<'a, Message>> = vec![
            text(&item.name).size(14).color(p.text_primary).into(),
        ];
        if item.is_program {
            title_items.push(components::pill("PROGRAM", p.accent_cyan));
        }
        let title = hrow(6, title_items);

        let detail = match &binding {
            Some(binding) => format!(
                "{}  ·  {}",
                truncate_path(&binding.path, 64),
                if binding.image.trim().is_empty() {
                    projects::default_image(&item.name)
                } else {
                    binding.image.clone()
                }
            ),
            None => "No project source linked".to_string(),
        };

        let mut actions: Vec<Element<'a, Message>> = vec![];
        if upgrading {
            actions.push(components::spinner(
                components::anim_phase(),
                14.0,
                p.accent_cyan,
            ));
            actions.push(text("Upgrading…").size(13).color(p.accent_cyan).into());
        } else {
            if linked {
                actions.push(components::action_button(
                    icons::UPGRADE,
                    "Upgrade",
                    components::ButtonKind::Primary,
                    Some(Message::UpgradeContainer(item.id.clone())),
                ));
            }
            actions.push(components::action_button(
                icons::LINK,
                if linked { "Edit source" } else { "Link source" },
                if linked {
                    components::ButtonKind::Ghost
                } else {
                    components::ButtonKind::Secondary
                },
                Some(Message::OpenSourceEditor {
                    id: item.id.clone(),
                    name: item.name.clone(),
                }),
            ));
        }

        list = list.push(
            container(hrow(
                10,
                vec![
                    icons::icon(
                        icons::FOLDER,
                        17.0,
                        if linked { p.accent_cyan } else { p.text_muted },
                    ),
                    column![title, text(detail).size(12).color(p.text_muted)]
                        .spacing(2)
                        .width(Length::Fill)
                        .into(),
                    hrow(6, actions).into(),
                ],
            ))
            .padding([9, 11])
            .width(Length::Fill)
            .style(theme::elevated_card),
        );
    }

    components::section(
        "SOURCE SYNC",
        icons::LINK,
        vec![
            text("Link a container to a local project directory. Upgrade rebuilds the image from source and replaces the container while keeping its ports, volumes, environment and networks.")
                .size(12)
                .color(p.text_muted)
                .into(),
            list.into(),
        ],
    )
}

fn truncate_path(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        let tail: String = value
            .chars()
            .skip(value.chars().count().saturating_sub(max.saturating_sub(1)))
            .collect();
        format!("…{tail}")
    }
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
