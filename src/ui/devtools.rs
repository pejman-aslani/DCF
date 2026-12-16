use crate::app::Message;
use crate::docker::devtools::ComposeAction;
use crate::locale::{self, text};
use crate::theme;
use crate::ui::components::{self, hrow};
use crate::ui::icons;
use iced::widget::{column, container, scrollable};
use iced::{Alignment, Element, Length};

#[derive(Default)]
pub struct DevToolsState {
    pub project_dir: String,
    pub env_text: String,
    pub env_file: String,
    pub profile_name: String,
    pub env_profiles: std::collections::HashMap<String, String>,
    pub mask_env: bool,
    pub busy: bool,
    pub compose_output: String,
    pub disk_summary: String,
    pub notice: Option<String>,
    pub error: Option<String>,
}

pub fn view(state: &DevToolsState) -> Element<'_, Message> {
    let p = theme::palette();

    let header = components::page_header(
        icons::DEVELOPER,
        "Developer tools",
        "Environment files, Compose stacks, and Docker disk cleanup",
        vec![components::action_button(
            icons::DISK,
            "Inspect disk",
            components::ButtonKind::Secondary,
            Some(Message::RefreshDiskUsage),
        )],
    );

    let mut body = column![header].spacing(12);
    if state.busy {
        body = body.push(components::loading_bar_auto(p.accent_cyan));
    }
    if let Some(error) = &state.error {
        body = body.push(components::banner(error.clone(), p.status_error));
    }
    if let Some(notice) = &state.notice {
        body = body.push(components::banner(notice.clone(), p.status_running));
    }

    let profiles = hrow(
        5,
        vec![
            components::action_button(
                icons::ADD,
                "Save profile",
                components::ButtonKind::Secondary,
                Some(Message::SaveEnvProfile),
            ),
            profile_button("Dev"),
            profile_button("Staging"),
            profile_button("Prod"),
        ],
    );

    let mask_toggle: Element<'_, Message> = if state.mask_env {
        components::action_button(
            icons::APPEARANCE,
            "Show",
            components::ButtonKind::Secondary,
            Some(Message::ToggleEnvMask),
        )
    } else {
        components::action_button(
            icons::APPEARANCE,
            "Mask",
            components::ButtonKind::Secondary,
            Some(Message::ToggleEnvMask),
        )
    };

    let env = components::section(
        "ENVIRONMENT PROFILES (.env)",
        icons::COMPOSE,
        vec![
            hrow(
                8,
                vec![
                    locale::text_input("Profile name", &state.profile_name)
                        .on_input(Message::EnvProfileNameChanged)
                        .padding(7)
                        .width(Length::Fixed(170.0))
                        .style(theme::dark_input)
                        .into(),
                    profiles.into(),
                    components::spacer(),
                    mask_toggle,
                ],
            )
            .into(),
            locale::text_input("KEY=VALUE pairs separated by commas", &state.env_text)
                .on_input(Message::EnvTextChanged)
                .padding(8)
                .style(theme::dark_input)
                .secure(state.mask_env)
                .into(),
            hrow(
                7,
                vec![
                    locale::text_input(".env file path", &state.env_file)
                        .on_input(Message::EnvFilePathChanged)
                        .padding(7)
                        .width(Length::Fill)
                        .style(theme::dark_input)
                        .into(),
                    components::action_button(
                        icons::IMPORT,
                        "Import",
                        components::ButtonKind::Secondary,
                        Some(Message::ImportEnvFile),
                    ),
                    components::action_button(
                        icons::EXPORT,
                        "Export",
                        components::ButtonKind::Secondary,
                        Some(Message::ExportEnvFile),
                    ),
                ],
            )
            .into(),
        ],
    );

    let compose = components::section(
        "DOCKER COMPOSE STACK",
        icons::COMPOSE,
        vec![
            locale::text_input(
                "Project directory containing compose.yaml",
                &state.project_dir,
            )
            .on_input(Message::DevProjectDirChanged)
            .padding(7)
            .style(theme::dark_input)
            .into(),
            hrow(
                5,
                vec![
                    compose_button("Up", ComposeAction::Up),
                    compose_button("Down", ComposeAction::Down),
                    compose_button("Status", ComposeAction::Ps),
                    compose_button("Recent logs", ComposeAction::Logs),
                ],
            )
            .into(),
            container(
                iced::widget::text(if state.compose_output.is_empty() {
                    locale::translate("Compose command output appears here.")
                } else {
                    state.compose_output.clone()
                })
                .size(12)
                .font(iced::Font::MONOSPACE)
                .color(p.text_primary),
            )
            .padding(10)
            .width(Length::Fill)
            .style(theme::inset_panel)
            .into(),
        ],
    );

    let disk = components::section(
        "SMART DISK CLEANER",
        icons::DISK,
        vec![
            text("Review Docker image, container, volume, and build-cache usage before pruning unused resources.")
                .size(12)
                .color(p.text_muted)
                .into(),
            container(
                iced::widget::text(if state.disk_summary.is_empty() {
                    locale::translate("No Docker disk report loaded.")
                } else {
                    state.disk_summary.clone()
                })
                .size(12)
                .color(p.text_primary),
            )
            .padding(10)
            .width(Length::Fill)
            .style(theme::inset_panel)
            .into(),
            hrow(
                8,
                vec![
                    components::action_button(
                        icons::REMOVE,
                        "Prune unused Docker resources",
                        components::ButtonKind::Danger,
                        Some(Message::PruneDockerDisk),
                    ),
                    components::action_button(
                        icons::REFRESH,
                        "Inspect disk",
                        components::ButtonKind::Secondary,
                        Some(Message::RefreshDiskUsage),
                    ),
                ],
            )
            .into(),
        ],
    );

    body = body.push(env).push(compose).push(disk);

    container(scrollable(body).height(Length::Fill))
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Start)
        .into()
}

fn profile_button(label: &'static str) -> Element<'static, Message> {
    components::action_button(
        icons::FOLDER,
        label,
        components::ButtonKind::Ghost,
        Some(Message::LoadEnvProfile(label.into())),
    )
}

fn compose_button(label: &'static str, action: ComposeAction) -> Element<'static, Message> {
    components::action_button(
        icons::PLAY,
        label,
        components::ButtonKind::Secondary,
        Some(Message::ComposeAction(action)),
    )
}
