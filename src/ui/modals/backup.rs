use crate::locale::text;
use crate::app::Message;
use crate::docker::backup::{BackupReport, RestoreReport};
use crate::theme;
use crate::ui::charts::format_bytes;
use crate::ui::modals::{error_banner, muted, overlay, success_banner, toggle};
use iced::widget::{
    button, column, container, horizontal_rule, row, scrollable, Space,
};
use iced::{Alignment, Element, Length};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupMode {
    Full,
    Quick,
}

impl BackupMode {
    pub const ALL: [BackupMode; 2] = [BackupMode::Full, BackupMode::Quick];

    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "Full (.dockforge.tar.gz)",
            Self::Quick => "Quick export (.tar)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Full => {
                "Commits the container image, stores inspect metadata and optionally archives volume contents."
            }
            Self::Quick => {
                "Streams the current container filesystem to a plain .tar file. Configuration and volumes are not included."
            }
        }
    }
}

pub struct BackupState {
    pub container_id: String,
    pub container_name: String,
    pub mode: BackupMode,
    pub include_volumes: bool,
    pub destination: String,
    pub busy: bool,
    pub report: Option<BackupReport>,
    pub error: Option<String>,
    pub restore_path: String,
    pub restore_preview: Option<String>,
    pub restore_busy: bool,
    pub restore_report: Option<RestoreReport>,
    pub restore_error: Option<String>,
    pub archives: Vec<PathBuf>,
}

impl BackupState {
    pub fn new(container_id: String, container_name: String, destination: String) -> Self {
        let archives = scan_archives(Path::new(&destination));
        Self {
            container_id,
            container_name,
            mode: BackupMode::Full,
            include_volumes: true,
            destination,
            busy: false,
            report: None,
            error: None,
            restore_path: String::new(),
            restore_preview: None,
            restore_busy: false,
            restore_report: None,
            restore_error: None,
            archives,
        }
    }

    pub fn refresh_archives(&mut self) {
        self.archives = scan_archives(Path::new(&self.destination));
    }
}

fn scan_archives(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_name()?.to_string_lossy();
            if name.ends_with(".dockforge.tar.gz") || name.ends_with(".tar") {
                let modified = entry
                    .metadata()
                    .and_then(|metadata| metadata.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                Some((modified, path))
            } else {
                None
            }
        })
        .collect();

    files.sort_by(|a, b| b.0.cmp(&a.0));
    files.into_iter().take(6).map(|(_, path)| path).collect()
}

pub fn view<'a>(state: &'a BackupState) -> Element<'a, Message> {
    let header = row![
        column![
            text("Backup & restore").size(19).color(theme::palette().text_primary),
            text(format!("Container \"{}\"", state.container_name))
                .size(11)
                .color(theme::palette().text_muted),
        ]
        .spacing(3),
        Space::with_width(Length::Fill),
        button(text("Close").size(13))
            .padding([8, 12])
            .style(theme::secondary_button)
            .on_press(Message::CloseBackup),
    ]
    .align_y(Alignment::Center);

    let mut modes = row![].spacing(6);
    for mode in BackupMode::ALL {
        modes = modes.push(toggle(mode.label(), mode == state.mode, Message::BackupModeChanged(mode)));
    }

    let mut backup_section = column![
        text("CREATE BACKUP").size(9).color(theme::palette().text_muted),
        modes,
        muted(state.mode.description()),
        toggle(
            if state.include_volumes {
                "Include volumes: on"
            } else {
                "Include volumes: off"
            },
            state.include_volumes,
            Message::BackupIncludeVolumesToggled(!state.include_volumes),
        ),
        column![
            text("DESTINATION DIRECTORY").size(9).color(theme::palette().text_muted),
            crate::locale::text_input("/path/to/backup", &state.destination)
                .on_input(Message::BackupDestinationChanged)
                .padding(8)
                .style(theme::dark_input),
        ]
        .spacing(5),
    ]
    .spacing(10);

    if let Some(report) = &state.report {
        backup_section = backup_section.push(success_banner(format!(
            "Backup written: {} ({}, {} volume(s))",
            report.path.display(),
            format_bytes(report.bytes),
            report.volumes
        )));
        for warning in &report.warnings {
            backup_section = backup_section.push(
                text(warning.clone())
                    .size(10)
                    .color(theme::palette().status_warning),
            );
        }
    }
    if let Some(err) = &state.error {
        backup_section = backup_section.push(error_banner(err.clone()));
    }

    backup_section = backup_section.push(
        row![
            Space::with_width(Length::Fill),
            if state.busy {
                button(text("Creating backup…").size(13))
                    .padding([8, 14])
                    .style(theme::secondary_button)
            } else {
                button(text("Create backup").size(13))
                    .padding([8, 14])
                    .style(theme::primary_button)
                    .on_press(Message::SubmitBackup)
            },
        ]
        .align_y(Alignment::Center),
    );

    let mut recent = row![].spacing(6);
    if state.archives.is_empty() {
        recent = recent.push(muted("No archives found in the destination directory."));
    } else {
        for archive in &state.archives {
            let label = archive
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| archive.display().to_string());
            recent = recent.push(
                button(text(truncate(&label, 42)).size(13))
                    .padding([8, 12])
                    .style(theme::secondary_button)
                    .on_press(Message::RestorePathChanged(archive.display().to_string())),
            );
        }
    }

    let mut restore_section = column![
        text("RESTORE").size(9).color(theme::palette().text_muted),
        muted("Select or type the path of a .dockforge.tar.gz archive. The image is imported and a new container is created from the saved configuration."),
        crate::locale::text_input("/path/to/backup.dockforge.tar.gz", &state.restore_path)
            .on_input(Message::RestorePathChanged)
            .padding(8)
            .style(theme::dark_input),
        if let Some(preview) = &state.restore_preview {
            muted(preview.clone())
        } else {
            Space::with_height(0).into()
        },
        recent,
    ]
    .spacing(9);

    if let Some(report) = &state.restore_report {
        restore_section = restore_section.push(success_banner(format!(
            "Restored \"{}\" ({}) • {} volume(s) • {}",
            report.name,
            report.image,
            report.volumes_restored,
            if report.started { "started" } else { "not started" }
        )));
    }
    if let Some(err) = &state.restore_error {
        restore_section = restore_section.push(error_banner(err.clone()));
    }

    restore_section = restore_section.push(
        row![
            Space::with_width(Length::Fill),
            if state.restore_busy {
                button(text("Restoring…").size(13))
                    .padding([8, 14])
                    .style(theme::secondary_button)
            } else {
                button(text("Restore archive").size(13))
                    .padding([8, 14])
                    .style(theme::primary_button)
                    .on_press(Message::SubmitRestore)
            },
        ]
        .align_y(Alignment::Center),
    );

    let body = column![
        container(backup_section.spacing(10))
            .padding(14)
            .width(Length::Fill)
            .style(theme::elevated_card),
        container(restore_section.spacing(9))
            .padding(14)
            .width(Length::Fill)
            .style(theme::elevated_card),
    ]
    .spacing(14);

    let card = container(
        column![
            header,
            horizontal_rule(1),
            scrollable(body).height(Length::Fill),
        ]
        .spacing(14)
        .height(Length::Fill),
    )
    .padding(22)
    .width(Length::Fill)
    .height(Length::Fill)
    .max_width(700.0)
    .max_height(720.0)
    .style(theme::surface_card);

    overlay(card.into())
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
