use crate::app::Message;
use crate::docker::audit::{AuditEntry, ExportFormat, FileChange};
use crate::docker::containers::ContainerInfo;
use crate::locale::{self, text};
use crate::theme;
use crate::ui::components::{self, hrow};
use crate::ui::icons;
use iced::widget::{column, container, scrollable};
use iced::{Alignment, Element, Length};

#[derive(Default)]
pub struct AuditState {
    pub entries: Vec<AuditEntry>,
    pub changes: Vec<FileChange>,
    pub diff_name: String,
    pub loading: bool,
    pub diff_loading: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
}

pub fn view<'a>(state: &'a AuditState, containers: &'a [ContainerInfo]) -> Element<'a, Message> {
    let p = theme::palette();

    let header = components::page_header(
        icons::AUDIT,
        "Audit & Changes",
        format!(
            "{} {}",
            state.entries.len(),
            locale::translate("recorded container changes")
        ),
        vec![
            components::action_button(icons::EXPORT, "Markdown", components::ButtonKind::Secondary, Some(Message::ExportAudit(ExportFormat::Markdown))),
            components::action_button(icons::EXPORT, "JSON", components::ButtonKind::Secondary, Some(Message::ExportAudit(ExportFormat::Json))),
            components::action_button(icons::EXPORT, "CSV", components::ButtonKind::Secondary, Some(Message::ExportAudit(ExportFormat::Csv))),
            components::action_button(icons::REFRESH, "Refresh", components::ButtonKind::Secondary, Some(Message::RefreshAudit)),
        ],
    );

    let mut body = column![].spacing(12);
    if state.loading || state.diff_loading {
        body = body.push(components::loading_bar_auto(p.accent_cyan));
    }
    if let Some(err) = &state.error {
        body = body.push(components::banner(err.clone(), p.status_error));
    }
    if let Some(note) = &state.notice {
        body = body.push(components::banner(note.clone(), p.status_running));
    }

    let mut diffs = column![].spacing(5);
    if state.diff_loading {
        diffs = diffs.push(
            hrow(
                7,
                vec![
                    components::spinner(components::anim_phase(), 11.0, p.accent_cyan),
                    text("Loading Docker container diff…").size(12).color(p.accent_cyan).into(),
                ],
            ),
        );
    } else if state.diff_name.is_empty() {
        diffs = diffs.push(
            text("Choose a container below to inspect added, changed, and deleted paths.")
                .size(12)
                .color(p.text_muted),
        );
    } else if state.changes.is_empty() {
        diffs = diffs.push(
            iced::widget::text(format!(
                "{} {}",
                locale::translate("No filesystem changes found for"),
                state.diff_name
            ))
            .size(12)
            .color(p.text_muted),
        );
    }
    for change in &state.changes {
        diffs = diffs.push(hrow(
            8,
            vec![
                change_badge(&change.kind),
                iced::widget::text(&change.path)
                    .size(12)
                    .font(iced::Font::MONOSPACE)
                    .color(p.text_primary)
                    .into(),
            ],
        ));
    }
    body = body.push(components::section(
        "FILESYSTEM DIFF",
        icons::FOLDER,
        vec![diffs.into()],
    ));

    let mut targets = column![].spacing(3);
    if containers.is_empty() {
        targets = targets.push(
            text("No containers available on this host.")
                .size(12)
                .color(p.text_muted),
        );
    }
    for c in containers {
        targets = targets.push(hrow(
            8,
            vec![
                column![
                    text(&c.name).size(13).color(p.text_primary),
                    text(&c.image).size(11).color(p.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill)
                .into(),
                components::action_button(
                    icons::SEARCH,
                    "Filesystem diff",
                    components::ButtonKind::Secondary,
                    Some(Message::InspectContainerDiff {
                        id: c.id.clone(),
                        name: c.name.clone(),
                    }),
                ),
            ],
        ));
    }
    body = body.push(components::section(
        "INSPECT A CONTAINER",
        icons::CONTAINERS,
        vec![container(scrollable(targets).height(Length::Fixed(150.0))).into()],
    ));

    let mut history = column![].spacing(4);
    if state.loading {
        history = history.push(
            hrow(
                7,
                vec![
                    components::spinner(components::anim_phase(), 11.0, p.accent_cyan),
                    text("Loading audit history…").size(12).color(p.accent_cyan).into(),
                ],
            ),
        );
    } else if state.entries.is_empty() {
        history = history.push(
            text("No changes recorded yet. DockForge records lifecycle events and configuration changes while connected.")
                .size(12)
                .color(p.text_muted),
        );
    }
    for entry in state.entries.iter().rev().take(250) {
        history = history.push(
            container(
                hrow(
                    8,
                    vec![
                        column![
                            hrow(
                                6,
                                vec![
                                    text(&entry.container_name).size(13).color(p.text_primary).into(),
                                    category_badge(&entry.category),
                                ],
                            ),
                            text(&entry.summary).size(12).color(p.text_muted),
                        ]
                        .spacing(3)
                        .width(Length::Fill)
                        .into(),
                        iced::widget::text(&entry.timestamp)
                            .size(11)
                            .color(p.text_muted)
                            .into(),
                    ],
                ),
            )
            .padding(8)
            .width(Length::Fill)
            .style(theme::elevated_card),
        );
    }
    body = body.push(components::section(
        "CHANGE HISTORY",
        icons::CLOCK,
        vec![scrollable(history).height(Length::Fixed(260.0)).into()],
    ));

    column![header, scrollable(body).height(Length::Fill)]
        .spacing(14)
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Start)
        .into()
}

fn change_badge(kind: &str) -> Element<'_, Message> {
    let color = change_color(kind);
    components::pill(kind, color)
}

fn category_badge(category: &str) -> Element<'_, Message> {
    components::pill(category, theme::palette().accent_indigo)
}

fn change_color(kind: &str) -> iced::Color {
    let lower = kind.to_ascii_lowercase();
    if lower.contains("add") || lower.contains("+") || lower.contains("create") {
        theme::palette().status_running
    } else if lower.contains("delet") || lower.contains("-") || lower.contains("remove") {
        theme::palette().status_error
    } else {
        theme::palette().status_warning
    }
}
