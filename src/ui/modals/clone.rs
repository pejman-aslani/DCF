use crate::app::Message;
use crate::docker::clone::ClonePreview;
use crate::locale::text;
use crate::theme;
use crate::ui::components::{self, hrow};
use crate::ui::icons;
use crate::ui::modals::{error_banner, muted, overlay, toggle};
use iced::widget::{column, container, scrollable};
use iced::{Element, Length};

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
    let p = theme::palette();

    let header = hrow(
        10,
        vec![
            components::icon_badge(icons::CLONE, p.accent_cyan),
            column![
                text("Clone container").size(18).color(p.text_primary),
                text(format!(
                    "Create a copy of \"{}\" with its configuration, ports and mounts.",
                    state.source_name
                ))
                .size(12)
                .color(p.text_muted),
            ]
            .spacing(3)
            .into(),
            components::spacer(),
            components::action_button(icons::CLOSE, "Close", components::ButtonKind::Secondary, Some(Message::CloseClone)),
        ],
    );

    let mut body = column![].spacing(12);

    if state.loading {
        body = body.push(
            container(
                column![
                    hrow(
                        8,
                        vec![
                            components::spinner(components::anim_phase(), 14.0, p.accent_cyan),
                            text("Reading container configuration…")
                                .size(13)
                                .color(p.accent_cyan)
                                .into(),
                        ],
                    ),
                    components::loading_bar_auto(p.accent_cyan),
                ]
                .spacing(8),
            )
            .padding(10)
            .width(Length::Fill)
            .style(theme::elevated_card),
        );
    }

    if let Some(err) = &state.error {
        body = body.push(error_banner(err.clone()));
    }

    body = body.push(components::field(
        "NEW NAME",
        crate::locale::text_input("container-clone", &state.name)
            .on_input(Message::CloneNameChanged)
            .padding(8)
            .style(theme::dark_input),
    ));

    body = body.push(
        hrow(
            8,
            vec![
                toggle(
                    "Fast swap: replace source after replacement starts",
                    state.fast_swap,
                    Message::CloneFastSwapToggled(!state.fast_swap),
                ),
                components::spacer(),
            ],
        ),
    );
    if state.fast_swap {
        body = body.push(muted("The source is stopped only when the replacement is ready. If startup fails, DockForge attempts to restart the source."));
    } else {
        body = body.push(hrow(
            10,
            vec![
                components::field(
                    "CLONES",
                    crate::locale::text_input("1", &state.replicas)
                        .on_input(Message::CloneReplicasChanged)
                        .padding(7)
                        .width(Length::Fixed(80.0))
                        .style(theme::dark_input),
                ),
                components::field(
                    "FAMILY / GROUP",
                    crate::locale::text_input("optional", &state.group)
                        .on_input(Message::CloneGroupChanged)
                        .padding(7)
                        .style(theme::dark_input),
                ),
            ],
        ));
    }
    body = body.push(components::field(
        "ENVIRONMENT OVERRIDES (KEY=VALUE)",
        crate::locale::text_input("KEY=value, OTHER=value", &state.env_overrides)
            .on_input(Message::CloneEnvChanged)
            .padding(7)
            .style(theme::dark_input),
    ));
    body = body.push(components::field(
        "ADDITIONAL VOLUME MOUNTS (host:container)",
        crate::locale::text_input("/host/path:/container/path", &state.volume_overrides)
            .on_input(Message::CloneVolumesChanged)
            .padding(7)
            .style(theme::dark_input),
    ));

    if let Some(preview) = &state.preview {
        body = body.push(
            hrow(
                18,
                vec![
                    components::kv("SOURCE IMAGE", preview.image.clone()),
                    components::kv(
                        "SOURCE STATE",
                        if preview.running { "running" } else { "stopped" },
                    ),
                ],
            ),
        );
    }

    body = body.push(
        column![
            text("MODE").size(11).color(p.text_muted),
            hrow(
                8,
                vec![
                    toggle("Clean clone", !state.snapshot, Message::CloneSnapshotToggled(false)),
                    toggle("Snapshot clone", state.snapshot, Message::CloneSnapshotToggled(true)),
                ],
            ),
            muted(if state.snapshot {
                "Commits the current filesystem to a new dockforge/snapshot image, then creates the clone from it. The source is paused briefly during the commit."
            } else {
                "Creates the clone from the original image. Changes made inside the running container are not included."
            }),
        ]
        .spacing(8),
    );

    if state.fast_swap {
        body = body.push(muted("Fast swap always starts the replacement before removing the old container."));
    } else {
        body = body.push(hrow(
            8,
            vec![
                toggle(
                    if state.start_after { "Start immediately: on" } else { "Start immediately: off" },
                    state.start_after,
                    Message::CloneStartToggled(!state.start_after),
                ),
                components::spacer(),
            ],
        ));
    }

    if !state.ports.is_empty() {
        let mut port_rows = column![].spacing(5);
        for (index, port) in state.ports.iter().enumerate() {
            let current = port
                .current_host_port
                .as_deref()
                .map(|value| format!("{} {value}", crate::locale::translate("currently")))
                .unwrap_or_else(|| crate::locale::translate("unpublished"));

            port_rows = port_rows.push(hrow(
                8,
                vec![
                    text(format!("{} {}", crate::locale::translate("container"), port.container_port))
                        .size(12)
                        .color(p.text_primary)
                        .width(Length::Fixed(150.0))
                        .into(),
                    text("host port").size(11).color(p.text_muted).into(),
                    crate::locale::text_input("auto", &port.host_port)
                        .on_input(move |value| Message::ClonePortChanged { index, value })
                        .padding(6)
                        .width(Length::Fixed(100.0))
                        .style(theme::dark_input)
                        .into(),
                    text(current).size(11).color(p.text_muted).into(),
                ],
            ));
        }

        body = body.push(components::section(
            "HOST PORT MAPPING",
            icons::PORTS,
            vec![
                muted("Free host ports are suggested automatically. Leave a field empty to keep it unpublished."),
                scrollable(port_rows).height(Length::Fixed(150.0)).into(),
            ],
        ));
    }

    let footer = hrow(
        8,
        vec![
            components::spacer(),
            components::action_button(icons::CLOSE, "Cancel", components::ButtonKind::Secondary, Some(Message::CloseClone)),
            if state.busy {
                components::action_button(icons::CLONE, "Creating clone…", components::ButtonKind::Secondary, None)
            } else {
                components::action_button(icons::CLONE, "Create clone", components::ButtonKind::Primary, Some(Message::SubmitClone))
            },
        ],
    );

    let card = container(
        column![
            header,
            components::divider(),
            scrollable(body).height(Length::Fill),
            footer
        ]
        .spacing(12)
        .height(Length::Fill),
    )
    .padding(18)
    .width(Length::Fill)
    .height(Length::Fill)
    .max_width(640.0)
    .max_height(700.0)
    .style(theme::surface_card);

    overlay(card.into())
}
