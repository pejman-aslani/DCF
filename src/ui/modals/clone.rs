use crate::locale::text;
use crate::app::Message;
use crate::docker::clone::ClonePreview;
use crate::theme;
use crate::ui::modals::{error_banner, muted, overlay, toggle};
use iced::widget::{
    button, column, container, horizontal_rule, row, scrollable, Space,
};
use iced::{Alignment, Element, Length};

#[derive(Debug, Clone)]
pub struct ClonePortDraft {
    pub container_port: String,
    pub current_host_port: Option<String>,
    pub host_port: String,
}

pub struct CloneState {
    pub source_id: String,
    pub source_name: String,
    pub preview: Option<ClonePreview>,
    pub name: String,
    pub snapshot: bool,
    pub start_after: bool,
    pub replicas:String,
    pub group:String,
    pub env_overrides:String,
    pub volume_overrides:String,
    pub fast_swap:bool,
    pub ports: Vec<ClonePortDraft>,
    pub loading: bool,
    pub busy: bool,
    pub error: Option<String>,
}

impl CloneState {
    pub fn new(source_id: String, source_name: String) -> Self {
        Self {
            name: format!("{source_name}-clone"),
            source_id,
            source_name,
            preview: None,
            snapshot: false,
            start_after: true,
            replicas:"1".into(), group:String::new(), env_overrides:String::new(), volume_overrides:String::new(), fast_swap:false,
            ports: Vec::new(),
            loading: true,
            busy: false,
            error: None,
        }
    }

    pub fn apply_preview(&mut self, preview: ClonePreview) {
        self.source_id = preview.source_id.clone();
        self.name = preview.default_name();
        self.ports = preview
            .ports
            .iter()
            .map(|port| ClonePortDraft {
                container_port: port.container_port.clone(),
                current_host_port: port.current_host_port.clone(),
                host_port: port
                    .suggested_host_port
                    .clone()
                    .or_else(|| port.current_host_port.clone())
                    .unwrap_or_default(),
            })
            .collect();
        self.preview = Some(preview);
        self.loading = false;
        self.error = None;
    }
}

pub fn view<'a>(state: &'a CloneState) -> Element<'a, Message> {
    let header = row![
        column![
            text("Clone container").size(19).color(theme::palette().text_primary),
            text(format!(
                "Create a copy of \"{}\" with its configuration, ports and mounts.",
                state.source_name
            ))
            .size(11)
            .color(theme::palette().text_muted),
        ]
        .spacing(3),
        Space::with_width(Length::Fill),
        button(text("Close").size(13))
            .padding([8, 12])
            .style(theme::secondary_button)
            .on_press(Message::CloseClone),
    ]
    .align_y(Alignment::Center);

    let mut body = column![].spacing(14);

    if state.loading {
        body = body.push(
            text("Reading container configuration…")
                .size(12)
                .color(theme::palette().accent_cyan),
        );
    }

    if let Some(err) = &state.error {
        body = body.push(error_banner(err.clone()));
    }

    body = body.push(
        column![
            text("NEW NAME").size(9).color(theme::palette().text_muted),
            crate::locale::text_input("container-clone", &state.name)
                .on_input(Message::CloneNameChanged)
                .padding(9)
                .style(theme::dark_input),
        ]
        .spacing(5),
    );

    body=body.push(row![toggle("Fast swap: replace source after replacement starts",state.fast_swap,Message::CloneFastSwapToggled(!state.fast_swap)),Space::with_width(Length::Fill)].align_y(Alignment::Center));
    if state.fast_swap { body=body.push(muted("The source is stopped only when the replacement is ready. If startup fails, DockForge attempts to restart the source.")); }
    else { body=body.push(row![column![text("CLONES").size(9).color(theme::palette().text_muted),crate::locale::text_input("1",&state.replicas).on_input(Message::CloneReplicasChanged).padding(8).width(Length::Fixed(80.0)).style(theme::dark_input)].spacing(4),column![text("FAMILY / GROUP").size(9).color(theme::palette().text_muted),crate::locale::text_input("optional",&state.group).on_input(Message::CloneGroupChanged).padding(8).width(Length::Fill).style(theme::dark_input)].spacing(4)].spacing(10)); }
    body=body.push(column![text("ENVIRONMENT OVERRIDES (KEY=VALUE)").size(9).color(theme::palette().text_muted),crate::locale::text_input("KEY=value, OTHER=value",&state.env_overrides).on_input(Message::CloneEnvChanged).padding(8).style(theme::dark_input)].spacing(4));
    body=body.push(column![text("ADDITIONAL VOLUME MOUNTS (host:container)").size(9).color(theme::palette().text_muted),crate::locale::text_input("/host/path:/container/path",&state.volume_overrides).on_input(Message::CloneVolumesChanged).padding(8).style(theme::dark_input)].spacing(4));

    if let Some(preview) = &state.preview {
        body = body.push(
            row![
                column![
                    text("SOURCE IMAGE").size(9).color(theme::palette().text_muted),
                    text(&preview.image).size(12).color(theme::palette().text_primary),
                ]
                .spacing(2)
                .width(Length::Fill),
                column![
                    text("SOURCE STATE").size(9).color(theme::palette().text_muted),
                    text(if preview.running { "running" } else { "stopped" })
                        .size(12)
                        .color(if preview.running {
                            theme::palette().status_running
                        } else {
                            theme::palette().text_muted
                        }),
                ]
                .spacing(2),
            ]
            .spacing(20),
        );
    }

    body = body.push(
        column![
            text("MODE").size(9).color(theme::palette().text_muted),
            row![
                toggle("Clean clone", !state.snapshot, Message::CloneSnapshotToggled(false)),
                toggle("Snapshot clone", state.snapshot, Message::CloneSnapshotToggled(true)),
            ]
            .spacing(8),
            muted(if state.snapshot {
                "Commits the current filesystem to a new dockforge/snapshot image, then creates the clone from it. The source is paused briefly during the commit."
            } else {
                "Creates the clone from the original image. Changes made inside the running container are not included."
            }),
        ]
        .spacing(8),
    );

    if state.fast_swap {
        body=body.push(muted("Fast swap always starts the replacement before removing the old container."));
    } else {
        body = body.push(
            row![
                toggle(
                    if state.start_after { "Start immediately: on" } else { "Start immediately: off" },
                    state.start_after,
                    Message::CloneStartToggled(!state.start_after),
                ),
                Space::with_width(Length::Fill),
            ].align_y(Alignment::Center),
        );
    }

    if !state.ports.is_empty() {
        let mut port_rows = column![].spacing(6);
        for (index, port) in state.ports.iter().enumerate() {
            let current = port
                .current_host_port
                .as_deref()
                .map(|value| format!("currently {value}"))
                .unwrap_or_else(|| "unpublished".to_string());

            port_rows = port_rows.push(
                row![
                    text(format!("container {}", port.container_port))
                        .size(11)
                        .color(theme::palette().text_primary)
                        .width(Length::Fixed(170.0)),
                    text("host port")
                        .size(10)
                        .color(theme::palette().text_muted),
                    crate::locale::text_input("auto", &port.host_port)
                        .on_input(move |value| Message::ClonePortChanged { index, value })
                        .padding(7)
                        .width(Length::Fixed(100.0))
                        .style(theme::dark_input),
                    text(current).size(10).color(theme::palette().text_muted),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }

        body = body.push(
            container(
                column![
                    text("HOST PORT MAPPING").size(9).color(theme::palette().text_muted),
                    muted("Free host ports are suggested automatically. Leave a field empty to keep it unpublished."),
                    scrollable(port_rows).height(Length::Fixed(150.0)),
                ]
                .spacing(8),
            )
            .padding(12)
            .width(Length::Fill)
            .style(theme::elevated_card),
        );
    }

    let footer = row![
        Space::with_width(Length::Fill),
        button(text("Cancel").size(13))
            .padding([8, 16])
            .style(theme::secondary_button)
            .on_press(Message::CloseClone),
        if state.busy {
            button(text("Creating clone…").size(13))
                .padding([8, 18])
                .style(theme::secondary_button)
        } else {
            button(text("Create clone").size(13))
                .padding([8, 18])
                .style(theme::primary_button)
                .on_press(Message::SubmitClone)
        },
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let card = container(
        column![
            header,
            horizontal_rule(1),
            scrollable(body).height(Length::Fill),
            footer
        ]
        .spacing(14)
        .height(Length::Fill),
    )
    .padding(22)
    .width(Length::Fill)
    .height(Length::Fill)
    .max_width(640.0)
    .max_height(720.0)
    .style(theme::surface_card);

    overlay(card.into())
}
