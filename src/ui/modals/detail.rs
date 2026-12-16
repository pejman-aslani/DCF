use crate::locale::text;
use crate::app::Message;
use crate::docker::containers::{
    ContainerDetail, ContainerState, Health, HealthcheckInfo, RestartPolicyKind,
};
use crate::theme;
use crate::ui::components::{self, hrow, hrow_aligned};
use crate::ui::icons;
use crate::ui::modals::{error_banner, info, muted, overlay, success_banner};
use iced::widget::{
    button, column, container, horizontal_rule, scrollable, Space,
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
    let p = theme::palette();
    let id = state.container_id.clone();

    let header_actions = hrow(
        6,
        vec![
            components::action_button(
                icons::LOGS,
                "Live logs",
                components::ButtonKind::Secondary,
                Some(Message::OpenLogs(id.clone())),
            ),
            components::action_button(
                icons::CLONE,
                "Clone",
                components::ButtonKind::Secondary,
                Some(Message::OpenClone(id.clone())),
            ),
            components::action_button(
                icons::BACKUP,
                "Backup",
                components::ButtonKind::Secondary,
                Some(Message::OpenBackup(id.clone())),
            ),
            components::action_button(
                icons::CLOSE,
                "Close",
                components::ButtonKind::Ghost,
                Some(Message::CloseDetail),
            ),
        ],
    );

    let mut title_items: Vec<Element<'a, Message>> = vec![
        components::icon_badge(icons::DETAILS, p.accent_cyan),
        column![
            text(&state.container_name).size(19).color(p.text_primary),
            iced::widget::text(format!("container #{}", short_id(&state.container_id)))
                .size(12)
                .color(p.text_muted),
        ]
        .spacing(2)
        .into(),
    ];
    if let Some(detail) = &state.detail {
        title_items.push(components::pill(detail.state.label(), state_color(detail.state)));
    }
    let title = hrow(10, title_items);

    let header = hrow(
        12,
        vec![title.into(), components::spacer(), header_actions.into()],
    );

    let mut body = column![].spacing(12);

    if state.loading {
        body = body.push(components::loading_bar_auto(p.accent_cyan));
        body = body.push(
            hrow(
                8,
                vec![
                    components::spinner(components::anim_phase(), 13.0, p.accent_cyan),
                    text("Inspecting container…").size(13).color(p.accent_cyan).into(),
                ],
            ),
        );
    }

    if let Some(notice) = &state.notice {
        body = body.push(success_banner(notice.clone()));
    }

    if let Some(err) = &state.error {
        body = body.push(error_banner(err.clone()));
    }

    let mut tabs = vec![];
    for tab in DetailTab::ALL {
        let tab_icon = match tab {
            DetailTab::Overview => icons::TABLE,
            DetailTab::Terminal => icons::TERMINAL,
        };
        let tab_color = if tab == state.tab { p.accent_cyan } else { p.text_muted };
        tabs.push(
            button(components::icon_text(tab_icon, tab.label(), tab_color, 13.0))
            .padding([7, 12])
            .style(theme::nav_button(tab == state.tab))
            .on_press(Message::DetailTabChanged(tab))
            .into(),
        );
    }
    let tabs = hrow(5, tabs);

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
    let p = theme::palette();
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
                .size(13)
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

    let mut controls = hrow(
        8,
        vec![crate::locale::text_input("Command (e.g. ls -la)…", &exec.input)
            .on_input(Message::ExecInputChanged)
            .on_submit(Message::SubmitExec)
            .padding(8)
            .style(theme::dark_input)
            .into()],
    );
    if exec.running {
        controls = controls.push(container(hrow(
            7,
            vec![
                components::spinner(components::anim_phase(), 11.0, p.status_warning),
                text("Running…").size(13).color(p.status_warning).into(),
            ],
        )));
    } else {
        controls = controls.push(components::action_button(
            icons::PLAY,
            "Run",
            components::ButtonKind::Primary,
            Some(Message::SubmitExec),
        ));
    }

    let mut status_items: Vec<Element<'_, Message>> =
        vec![muted("Press Enter to run  •  ↑/↓ command history")];
    if let Some(code) = exec.exit_code {
        status_items.push(
            iced::widget::text(format!("{}: {code}", crate::locale::translate("Last exit")))
                .size(12)
                .color(if code == 0 {
                    p.status_running
                } else {
                    p.status_warning
                })
                .into(),
        );
    }
    let status = hrow(10, status_items);

    let content = column![transcript_view, controls, status].spacing(8);

    let mut wrapper = column![].spacing(8).height(Length::Fill);
    if let Some(err) = &exec.error {
        wrapper = wrapper.push(error_banner(err.clone()));
    }
    wrapper = wrapper.push(element_header("EXEC TERMINAL")).push(content);

    wrapper.into()
}

fn element_header<'a>(label: &'a str) -> Element<'a, Message> {
    text(label).size(11).color(theme::palette().text_muted).into()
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
            hrow_aligned(
                20,
                Alignment::Start,
                vec![
                    info("Image", detail.image.clone()),
                    info("Network", detail.network_mode.clone()),
                ],
            ),
            hrow_aligned(
                20,
                Alignment::Start,
                vec![
                    info("Name", detail.name.clone()),
                    info("Container ID", detail.short_id()),
                    info("PID", detail.pid.to_string()),
                    info("Exit code", detail.exit_code.to_string()),
                ],
            ),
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
        let chips: Vec<Element<'_, Message>> = detail
            .ports
            .iter()
            .map(|port| {
                container(text(port.label()).size(13).color(theme::palette().text_muted))
                    .padding([3, 8])
                    .style(theme::elevated_card)
                    .into()
            })
            .collect();
        hrow(6, chips).into()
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
        let arrow = if components::is_rtl() { "←" } else { "→" };
        for mount in &detail.mounts {
            let source = mount
                .name
                .clone()
                .unwrap_or_else(|| mount.source.clone());
            rows = rows.push(hrow(
                8,
                vec![
                    text(mount.kind.to_uppercase())
                        .size(11)
                        .color(theme::palette().accent_indigo)
                        .width(Length::Fixed(70.0))
                        .into(),
                    text(source)
                        .size(13)
                        .color(theme::palette().text_primary)
                        .width(Length::FillPortion(3))
                        .into(),
                    text(arrow)
                        .size(13)
                        .color(theme::palette().text_muted)
                        .into(),
                    text(mount.destination.clone())
                        .size(13)
                        .color(theme::palette().text_muted)
                        .width(Length::FillPortion(3))
                        .into(),
                    text(if mount.read_write { "rw" } else { "ro" })
                        .size(11)
                        .color(if mount.read_write {
                            theme::palette().status_running
                        } else {
                            theme::palette().status_warning
                        })
                        .into(),
                ],
            ));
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
                    .size(12)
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
    let kinds = hrow(
        6,
        RestartPolicyKind::ALL
            .iter()
            .map(|&kind| {
                button(text(kind.label()).size(14))
                    .padding([8, 12])
                    .style(theme::nav_button(kind == state.restart_kind))
                    .on_press(Message::DetailRestartKindChanged(kind))
                    .into()
            })
            .collect(),
    );

    let mut controls_items: Vec<Element<'_, Message>> = Vec::new();
    if state.restart_kind == RestartPolicyKind::OnFailure {
        controls_items.push(
            text("Max retries")
                .size(13)
                .color(theme::palette().text_muted)
                .into(),
        );
        controls_items.push(
            crate::locale::text_input("0", &state.retry_count)
                .on_input(Message::DetailRetryCountChanged)
                .padding(7)
                .width(Length::Fixed(90.0))
                .style(theme::dark_input)
                .into(),
        );
    }
    controls_items.push(Space::with_width(Length::Fill).into());

    if state.saving_policy {
        controls_items.push(
            hrow(
                6,
                vec![
                    components::spinner(
                        components::anim_phase(),
                        11.0,
                        theme::palette().status_warning,
                    ),
                    text("Applying…")
                        .size(13)
                        .color(theme::palette().status_warning)
                        .into(),
                ],
            )
            .into(),
        );
    } else {
        controls_items.push(
            button(text("Apply policy").size(14))
                .padding([8, 14])
                .style(theme::primary_button)
                .on_press(Message::ApplyRestartPolicy)
                .into(),
        );
    }
    let controls = hrow(10, controls_items);

    container(
        column![
            section_title("RESTART POLICY"),
            kinds,
            muted(state.restart_kind.description()),
            hrow_aligned(
                20,
                Alignment::Start,
                vec![
                    info("Restart count", detail.restart.restart_count.to_string()),
                    info(
                        "Max retry count",
                        detail.restart.maximum_retry_count.to_string(),
                    ),
                ],
            ),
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
            hrow(
                10,
                vec![
                    badge(
                        health.status.label().to_string(),
                        health_color(health.status),
                    ),
                    muted(health.test_label()),
                ],
            ),
            hrow_aligned(
                18,
                Alignment::Start,
                vec![
                    info("Interval", format_ns(health.interval_ns)),
                    info("Timeout", format_ns(health.timeout_ns)),
                    info("Start period", format_ns(health.start_period_ns)),
                    info("Retries", option_i64(health.retries)),
                    info("Failing streak", health.failing_streak.to_string()),
                ],
            ),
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
        rows = rows.push(hrow(
            8,
            vec![
                iced::widget::text(format!("#{}", health.checks.len() - index))
                    .size(11)
                    .color(theme::palette().text_muted)
                    .width(Length::Fixed(24.0))
                    .into(),
                iced::widget::text(format!("{} {}", crate::locale::translate("exit"), check.exit_code))
                    .size(11)
                    .color(color)
                    .width(Length::Fixed(54.0))
                    .into(),
                iced::widget::text(check.start.clone())
                    .size(11)
                    .color(theme::palette().text_muted)
                    .width(Length::Fixed(150.0))
                    .into(),
                iced::widget::text(output)
                    .size(12)
                    .color(theme::palette().text_muted)
                    .into(),
            ],
        ));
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
                .size(13)
                .color(theme::palette().status_error),
            text(reason).size(13).color(theme::palette().text_muted),
            text("Inspect the live logs and healthcheck output below before restarting.")
                .size(13)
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
    text(label).size(11).color(theme::palette().text_muted).into()
}

fn badge(label: String, color: Color) -> Element<'static, Message> {
    container(text(label).size(11).color(color))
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
