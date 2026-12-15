use crate::locale::text;
use crate::app::Message;
use crate::docker::containers::{
    ContainerDetail, ContainerState, Health, HealthcheckInfo, RestartPolicyKind,
};
use crate::theme;
use crate::ui::modals::{error_banner, info, muted, overlay, success_banner};
use iced::widget::{
    button, column, container, horizontal_rule, row, scrollable, Space,
};
use iced::{Alignment, Color, Element, Length};

/// Identifier of the terminal transcript scrollable, used for auto-scroll.
pub const TERMINAL_SCROLL_ID: &str = "dockforge-terminal-scroll";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailTab {
    Overview,
    Terminal,
}

impl DetailTab {
    pub const ALL: [DetailTab; 2] = [DetailTab::Overview, DetailTab::Terminal];

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Terminal => "Exec Terminal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecLineKind {
    Command,
    Output,
    Meta,
    Error,
}

#[derive(Debug, Clone)]
pub struct ExecLine {
    pub kind: ExecLineKind,
    pub text: String,
}

#[derive(Debug, Default)]
pub struct ExecState {
    pub lines: Vec<ExecLine>,
    pub input: String,
    pub history: Vec<String>,
    pub history_pos: Option<usize>,
    pub running: bool,
    pub exit_code: Option<i64>,
    pub error: Option<String>,
    /// Command currently streamed by the subscription; bump `epoch` to restart it.
    pub active_command: Option<String>,
    pub epoch: u64,
}

impl ExecState {
    pub fn push_line(&mut self, kind: ExecLineKind, text: impl Into<String>) {
        self.lines.push(ExecLine {
            kind,
            text: text.into(),
        });
        // Keep memory bounded for long sessions.
        let max = 2000;
        if self.lines.len() > max {
            let excess = self.lines.len() - max;
            self.lines.drain(0..excess);
        }
    }

    pub fn finish(&mut self, exit_code: Option<i64>) {
        self.running = false;
        self.exit_code = exit_code;
        self.active_command = None;
        match exit_code {
            Some(code) if code != 0 => {
                self.push_line(ExecLineKind::Error, format!("[exit {code}]"));
            }
            Some(code) => {
                self.push_line(ExecLineKind::Meta, format!("[exit {code}]"));
            }
            None => {
                self.push_line(ExecLineKind::Meta, "[finished]");
            }
        }
    }
}

pub struct DetailState {
    pub container_id: String,
    pub container_name: String,
    pub detail: Option<ContainerDetail>,
    pub loading: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub restart_kind: RestartPolicyKind,
    pub retry_count: String,
    pub saving_policy: bool,
    pub tab: DetailTab,
    pub exec: ExecState,
}

impl DetailState {
    pub fn new(container_id: String, container_name: String) -> Self {
        Self {
            container_id,
            container_name,
            detail: None,
            loading: true,
            error: None,
            notice: None,
            restart_kind: RestartPolicyKind::No,
            retry_count: "0".to_string(),
            saving_policy: false,
            tab: DetailTab::Overview,
            exec: ExecState::default(),
        }
    }

    pub fn apply(&mut self, detail: ContainerDetail) {
        self.restart_kind = detail.restart.kind;
        self.retry_count = detail.restart.maximum_retry_count.max(0).to_string();
        self.detail = Some(detail);
        self.loading = false;
        self.error = None;
    }
}

pub fn view<'a>(state: &'a DetailState) -> Element<'a, Message> {
    let id = state.container_id.clone();

    let mut header_actions = row![].spacing(6);
    header_actions = header_actions
        .push(
            button(text("Live logs").size(13))
                .padding([8, 12])
                .style(theme::secondary_button)
                .on_press(Message::OpenLogs(id.clone())),
        )
        .push(
            button(text("Clone").size(13))
                .padding([8, 12])
                .style(theme::secondary_button)
                .on_press(Message::OpenClone(id.clone())),
        )
        .push(
            button(text("Backup").size(13))
                .padding([8, 12])
                .style(theme::secondary_button)
                .on_press(Message::OpenBackup(id.clone())),
        )
        .push(
            button(text("Close").size(13))
                .padding([8, 12])
                .style(theme::secondary_button)
                .on_press(Message::CloseDetail),
        );

    let title = column![
        row![
            text(&state.container_name)
                .size(20)
                .color(theme::palette().text_primary),
            if let Some(detail) = &state.detail {
                badge(
                    detail.state.label().to_string(),
                    state_color(detail.state),
                )
            } else {
                Space::with_width(0).into()
            },
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text(format!("container #{}", short_id(&state.container_id)))
            .size(11)
            .color(theme::palette().text_muted),
    ]
    .spacing(3);

    let header = row![title, Space::with_width(Length::Fill), header_actions]
        .align_y(Alignment::Center);

    let mut body = column![].spacing(16);

    if state.loading {
        body = body.push(
            text("Inspecting container…")
                .size(13)
                .color(theme::palette().accent_cyan),
        );
    }

    if let Some(notice) = &state.notice {
        body = body.push(success_banner(notice.clone()));
    }

    if let Some(err) = &state.error {
        body = body.push(error_banner(err.clone()));
    }

    let mut tabs = row![].spacing(6);
    for tab in DetailTab::ALL {
        tabs = tabs.push(
            button(text(tab.label()).size(13))
                .padding([8, 12])
                .style(theme::nav_button(tab == state.tab))
                .on_press(Message::DetailTabChanged(tab)),
        );
    }

    match state.tab {
        DetailTab::Overview => {
            if let Some(detail) = &state.detail {
                if detail.is_crash_loop() {
                    body = body.push(crash_loop_banner(detail));
                }

                body = body.push(overview(detail));
                body = body.push(ports_section(detail));
                body = body.push(mounts_section(detail));
                body = body.push(env_section(detail));
                body = body.push(restart_policy_section(state, detail));
                body = body.push(healthcheck_section(detail));
            }
        }
        DetailTab::Terminal => {
            body = body.push(terminal_section(state));
        }
    }

    let body_element: Element<'_, Message> = match state.tab {
        DetailTab::Overview => scrollable(body).height(Length::Fill).into(),
        DetailTab::Terminal => body.height(Length::Fill).into(),
    };

    let card = container(
        column![
            header,
            horizontal_rule(1),
            tabs,
            body_element,
        ]
        .spacing(14)
        .height(Length::Fill),
    )
    .padding(22)
    .width(Length::Fill)
    .height(Length::Fill)
    .max_width(860.0)
    .max_height(760.0)
    .style(theme::surface_card);

    overlay(card.into())
}

fn terminal_section(state: &DetailState) -> Element<'_, Message> {
    let exec = &state.exec;

    let mut transcript = column![].spacing(2);
    if exec.lines.is_empty() {
        transcript = transcript.push(muted(
            "Run a command inside the container. Bash is used when present, otherwise /bin/sh.",
        ));
    }
    for line in &exec.lines {
        let color = match line.kind {
            ExecLineKind::Command => theme::palette().accent_cyan,
            ExecLineKind::Output => theme::palette().text_primary,
            ExecLineKind::Meta => theme::palette().text_muted,
            ExecLineKind::Error => theme::palette().status_error,
        };
        transcript = transcript.push(
            text(line.text.clone())
                .size(11)
                .font(iced::Font::MONOSPACE)
                .color(color),
        );
    }

    let transcript_view: Element<'_, Message> = container(
        scrollable(transcript)
            .id(scrollable::Id::new(TERMINAL_SCROLL_ID))
            .height(Length::Fill),
    )
    .padding(12)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_| container::Style {
        background: Some(theme::palette().bg_primary.into()),
        border: iced::Border {
            color: theme::palette().border_subtle,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    })
    .into();

    let mut controls = row![].spacing(8).align_y(Alignment::Center);
    controls = controls.push(
        crate::locale::text_input("Command (e.g. ls -la)…", &exec.input)
            .on_input(Message::ExecInputChanged)
            .on_submit(Message::SubmitExec)
            .padding(8)
            .style(theme::dark_input),
    );
    controls = controls.push(if exec.running {
        button(text("Running…").size(13))
            .padding([8, 14])
            .style(theme::secondary_button)
    } else {
        button(text("Run").size(13))
            .padding([8, 14])
            .style(theme::primary_button)
            .on_press(Message::SubmitExec)
    });

    let mut status = row![].spacing(10).align_y(Alignment::Center);
    status = status.push(muted("Press Enter to run  •  ↑/↓ command history"));
    if let Some(code) = exec.exit_code {
        status = status.push(text(format!("last exit: {code}")).size(10).color(
            if code == 0 {
                theme::palette().status_running
            } else {
                theme::palette().status_warning
            },
        ));
    }

    let content = column![transcript_view, controls, status].spacing(8);

    let mut wrapper = column![].spacing(8).height(Length::Fill);
    if let Some(err) = &exec.error {
        wrapper = wrapper.push(error_banner(err.clone()));
    }
    wrapper = wrapper.push(element_header("EXEC TERMINAL")).push(content);

    wrapper.into()
}

fn element_header<'a>(label: &'a str) -> Element<'a, Message> {
    text(label).size(9).color(theme::palette().text_muted).into()
}

fn overview<'a>(detail: &'a ContainerDetail) -> Element<'a, Message> {
    let started = detail.started_at.clone().unwrap_or_else(|| "—".to_string());
    let command = if detail.command.is_empty() {
        "—".to_string()
    } else {
        truncate(&detail.command, 80)
    };

    container(
        column![
            section_title("OVERVIEW"),
            row![
                info("Image", detail.image.clone()),
                info("Network", detail.network_mode.clone()),
            ]
            .spacing(20),
            row![
                info("Name", detail.name.clone()),
                info("Container ID", detail.short_id()),
                info("PID", detail.pid.to_string()),
                info("Exit code", detail.exit_code.to_string()),
            ]
            .spacing(20),
            info("Command", command),
            info("Started at", started),
        ]
        .spacing(10),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::elevated_card)
    .into()
}

fn ports_section<'a>(detail: &'a ContainerDetail) -> Element<'a, Message> {
    let content: Element<'a, Message> = if detail.ports.is_empty() {
        muted("No published ports.")
    } else {
        let mut chips = row![].spacing(6);
        for port in &detail.ports {
            chips = chips.push(
                container(text(port.label()).size(11).color(theme::palette().text_muted))
                    .padding([3, 8])
                    .style(theme::elevated_card),
            );
        }
        chips.into()
    };

    container(column![section_title("PORTS"), content].spacing(8))
        .padding(14)
        .width(Length::Fill)
        .style(theme::elevated_card)
        .into()
}

fn mounts_section<'a>(detail: &'a ContainerDetail) -> Element<'a, Message> {
    let content: Element<'a, Message> = if detail.mounts.is_empty() {
        muted("No mounts.")
    } else {
        let mut rows = column![].spacing(6);
        for mount in &detail.mounts {
            let source = mount
                .name
                .clone()
                .unwrap_or_else(|| mount.source.clone());
            rows = rows.push(
                row![
                    text(mount.kind.to_uppercase())
                        .size(9)
                        .color(theme::palette().accent_indigo)
                        .width(Length::Fixed(70.0)),
                    text(source)
                        .size(11)
                        .color(theme::palette().text_primary)
                        .width(Length::FillPortion(3)),
                    text("→")
                        .size(11)
                        .color(theme::palette().text_muted),
                    text(mount.destination.clone())
                        .size(11)
                        .color(theme::palette().text_muted)
                        .width(Length::FillPortion(3)),
                    text(if mount.read_write { "rw" } else { "ro" })
                        .size(9)
                        .color(if mount.read_write {
                            theme::palette().status_running
                        } else {
                            theme::palette().status_warning
                        }),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        rows.into()
    };

    container(column![section_title("MOUNTS"), content].spacing(8))
        .padding(14)
        .width(Length::Fill)
        .style(theme::elevated_card)
        .into()
}

fn env_section<'a>(detail: &'a ContainerDetail) -> Element<'a, Message> {
    let content: Element<'a, Message> = if detail.env.is_empty() {
        muted("No environment variables.")
    } else {
        let mut lines = column![].spacing(3);
        for entry in detail.env.iter().take(60) {
            lines = lines.push(
                text(truncate(entry, 120))
                    .size(10)
                    .font(iced::Font::MONOSPACE)
                    .color(theme::palette().text_muted),
            );
        }
        scrollable(lines).height(Length::Fixed(110.0)).into()
    };

    container(column![section_title("ENVIRONMENT"), content].spacing(8))
        .padding(14)
        .width(Length::Fill)
        .style(theme::elevated_card)
        .into()
}

fn restart_policy_section<'a>(
    state: &'a DetailState,
    detail: &'a ContainerDetail,
) -> Element<'a, Message> {
    let mut kinds = row![].spacing(6);
    for kind in RestartPolicyKind::ALL {
        kinds = kinds.push(
            button(text(kind.label()).size(13))
                .padding([8, 12])
                .style(theme::nav_button(kind == state.restart_kind))
                .on_press(Message::DetailRestartKindChanged(kind)),
        );
    }

    let mut controls = row![].spacing(10).align_y(Alignment::Center);
    if state.restart_kind == RestartPolicyKind::OnFailure {
        controls = controls
            .push(text("Max retries").size(11).color(theme::palette().text_muted))
            .push(
                crate::locale::text_input("0", &state.retry_count)
                    .on_input(Message::DetailRetryCountChanged)
                    .padding(7)
                    .width(Length::Fixed(90.0))
                    .style(theme::dark_input),
            );
    }
    controls = controls.push(Space::with_width(Length::Fill));

    if state.saving_policy {
        controls = controls.push(
            text("Applying…")
                .size(11)
                .color(theme::palette().status_warning),
        );
    } else {
        controls = controls.push(
            button(text("Apply policy").size(13))
                .padding([8, 14])
                .style(theme::primary_button)
                .on_press(Message::ApplyRestartPolicy),
        );
    }

    container(
        column![
            section_title("RESTART POLICY"),
            kinds,
            muted(state.restart_kind.description()),
            row![
                info("Restart count", detail.restart.restart_count.to_string()),
                info(
                    "Max retry count",
                    detail.restart.maximum_retry_count.to_string()
                ),
            ]
            .spacing(20),
            controls,
        ]
        .spacing(10),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::elevated_card)
    .into()
}

fn healthcheck_section<'a>(detail: &'a ContainerDetail) -> Element<'a, Message> {
    let Some(health) = &detail.healthcheck else {
        return container(
            column![
                section_title("HEALTHCHECK"),
                muted("No healthcheck configured for this container."),
            ]
            .spacing(8),
        )
        .padding(14)
        .width(Length::Fill)
        .style(theme::elevated_card)
        .into();
    };

    container(
        column![
            section_title("HEALTHCHECK"),
            row![
                badge(
                    health.status.label().to_string(),
                    health_color(health.status)
                ),
                muted(health.test_label()),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            row![
                info("Interval", format_ns(health.interval_ns)),
                info("Timeout", format_ns(health.timeout_ns)),
                info("Start period", format_ns(health.start_period_ns)),
                info("Retries", option_i64(health.retries)),
                info("Failing streak", health.failing_streak.to_string()),
            ]
            .spacing(18),
            checks_list(health),
        ]
        .spacing(10),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::elevated_card)
    .into()
}

fn checks_list<'a>(health: &'a HealthcheckInfo) -> Element<'a, Message> {
    if health.checks.is_empty() {
        return muted("No probe results yet.").into();
    }

    let mut rows = column![].spacing(4);
    for (index, check) in health.checks.iter().enumerate() {
        let color = if check.exit_code == 0 {
            theme::palette().status_running
        } else {
            theme::palette().status_error
        };
        let output = truncate(&check.output.replace('\n', " ⏎ "), 160);
        rows = rows.push(
            row![
                text(format!("#{}", health.checks.len() - index))
                    .size(9)
                    .color(theme::palette().text_muted)
                    .width(Length::Fixed(24.0)),
                text(format!("exit {}", check.exit_code))
                    .size(9)
                    .color(color)
                    .width(Length::Fixed(54.0)),
                text(check.start.clone())
                    .size(9)
                    .color(theme::palette().text_muted)
                    .width(Length::Fixed(150.0)),
                text(output).size(10).color(theme::palette().text_muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    rows.into()
}

fn crash_loop_banner<'a>(detail: &'a ContainerDetail) -> Element<'a, Message> {
    let reason = if detail.state == ContainerState::Restarting {
        "The container is currently stuck restarting."
    } else if detail.restart.looks_like_crash_loop(detail.state) {
        "The restart counter indicates repeated automatic restarts."
    } else {
        "The last healthcheck failed."
    };

    container(
        column![
            text("CRASH LOOP / UNHEALTHY")
                .size(11)
                .color(theme::palette().status_error),
            text(reason).size(12).color(theme::palette().text_muted),
            text("Inspect the live logs and healthcheck output below before restarting.")
                .size(11)
                .color(theme::palette().text_muted),
        ]
        .spacing(3),
    )
    .padding([10, 14])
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
    })
    .into()
}

fn section_title<'a>(label: &'a str) -> Element<'a, Message> {
    text(label).size(9).color(theme::palette().text_muted).into()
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

fn format_ns(value: Option<i64>) -> String {
    match value {
        Some(ns) if ns > 0 => {
            let seconds = ns as f64 / 1_000_000_000.0;
            if seconds >= 60.0 {
                format!("{:.1}m", seconds / 60.0)
            } else {
                format!("{seconds:.0}s")
            }
        }
        _ => "—".to_string(),
    }
}

fn option_i64(value: Option<i64>) -> String {
    value.map(|v| v.to_string()).unwrap_or_else(|| "—".to_string())
}

fn short_id(id: &str) -> &str {
    &id[..id.len().min(12)]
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
