use crate::app::Message;
use crate::config::{AppConfig, HostProfile, Language, ThemeVariant};
use crate::locale::text;
use crate::theme;
use crate::ui::components::{self, hrow};
use crate::ui::icons;
use iced::widget::{button, column, container, scrollable, Space};
use iced::{Alignment, Color, Element, Length};

const ALL_THEMES: [ThemeVariant; 4] = [
    ThemeVariant::DarkSlate,
    ThemeVariant::Nord,
    ThemeVariant::TokyoNight,
    ThemeVariant::HighContrastLight,
];

const ALL_LANGUAGES: [Language; 3] = [Language::English, Language::Persian, Language::Georgian];

pub fn view<'a>(
    config: &'a AppConfig,
    backup_dir_input: &'a str,
    notice: Option<&'a str>,
) -> Element<'a, Message> {
    let p = theme::palette();

    let header = components::page_header(
        icons::SETTINGS,
        "Settings",
        "Configure the DockForge workspace and appearance.",
        vec![],
    );

    let notice_banner = notice.map(|message| components::banner(message, p.status_running));

    // ------------------------------------------------------------ appearance --
    let theme_cards = hrow(
        10,
        ALL_THEMES
            .into_iter()
            .map(|variant| {
                container(theme_card(variant, variant == config.theme))
                    .width(Length::FillPortion(1))
                    .into()
            })
            .collect(),
    );

    let appearance = components::section(
        "Appearance",
        icons::APPEARANCE,
        vec![
            text("Pick a color theme. Changes apply immediately and are saved for the next launch.")
                .size(12)
                .color(p.text_muted)
                .into(),
            theme_cards.into(),
        ],
    );

    // -------------------------------------------------------------- language --
    let language_options = hrow(
        10,
        ALL_LANGUAGES
            .into_iter()
            .map(|language| {
                container(language_option(language, language == config.language))
                    .width(Length::FillPortion(1))
                    .into()
            })
            .collect(),
    );

    let language = components::section(
        "Language & typography",
        icons::LANGUAGE,
        vec![
            text("Choose the interface language. Persian uses the bundled Noto Sans Arabic font for complete glyph coverage.")
                .size(12)
                .color(p.text_muted)
                .into(),
            language_options.into(),
        ],
    );

    // ------------------------------------------------------------------ hosts --
    let can_remove = config.hosts.len() > 1;
    let mut host_rows = column![].spacing(8);
    for host in &config.hosts {
        host_rows = host_rows.push(host_row(
            host,
            host.id == config.active_host_id,
            can_remove,
        ));
    }

    let hosts = components::section(
        "Docker hosts",
        icons::COMPOSE,
        vec![
            hrow(
                8,
                vec![
                    text("Manage Docker Engine connections. The active host is used across every page.")
                        .size(12)
                        .color(p.text_muted)
                        .into(),
                    components::spacer(),
                    components::action_button(
                        icons::ADD,
                        "Add host",
                        components::ButtonKind::Secondary,
                        Some(Message::OpenConnectModal),
                    ),
                ],
            )
            .width(Length::Fill)
            .into(),
            host_rows.into(),
        ],
    );

    // -------------------------------------------------------------- workspace --
    let directory_input = crate::locale::text_input(
        "Leave empty to use the default directory",
        backup_dir_input,
    )
    .on_input(Message::SettingsBackupDirChanged)
    .on_submit(Message::SaveSettingsBackupDir)
    .padding(10)
    .width(Length::Fill)
    .style(theme::dark_input);

    let default_dir = crate::docker::backup::default_backup_dir().display().to_string();
    let workspace = components::section(
        "Backup & export directory",
        icons::FOLDER,
        vec![
            text("Archives, volume backups and exported logs are written here.")
                .size(12)
                .color(p.text_muted)
                .into(),
            text(format!("Default directory: {default_dir}"))
                .size(12)
                .color(p.text_muted)
                .into(),
            hrow(
                8,
                vec![
                    directory_input.into(),
                    components::action_button(
                        icons::CHECK,
                        "Save directory",
                        components::ButtonKind::Primary,
                        Some(Message::SaveSettingsBackupDir),
                    ),
                ],
            )
            .width(Length::Fill)
            .into(),
        ],
    );

    // ------------------------------------------------------------------ about --
    let about = components::section(
        "ABOUT DOCKFORGE",
        icons::INFO,
        vec![
            components::kv("Engine Name", "DockForge"),
            components::kv("Version", env!("CARGO_PKG_VERSION")),
            components::kv(
                "Configuration file",
                AppConfig::config_path().display().to_string(),
            ),
        ],
    );

    let mut page = column![header].spacing(14);
    if let Some(banner) = notice_banner {
        page = page.push(banner);
    }
    page = page.push(language).push(appearance).push(hosts).push(workspace).push(about);

    container(scrollable(page).height(Length::Fill))
        .padding(24)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn swatch(color: Color) -> Element<'static, Message> {
    container(Space::with_width(Length::Fixed(16.0)))
        .width(Length::Fixed(16.0))
        .height(Length::Fixed(16.0))
        .style(move |_| container::Style {
            background: Some(color.into()),
            border: iced::Border {
                color: theme::with_alpha(theme::palette().text_muted, 0.4),
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn theme_card(variant: ThemeVariant, active: bool) -> Element<'static, Message> {
    let p = theme::palette();
    let sw = theme::palette_for(variant);
    let swatches: Element<'static, Message> = hrow(
        6,
        vec![
            swatch(sw.bg_primary),
            swatch(sw.bg_surface),
            swatch(sw.accent_cyan),
            swatch(sw.status_running),
        ],
    )
    .into();
    let active_marker: Element<'static, Message> = if active {
        components::pill("Active", p.accent_cyan)
    } else {
        Space::with_width(Length::Fixed(0.0)).into()
    };
    let body = column![
        hrow(
            8,
            vec![
                text(variant.label().to_string())
                    .size(13)
                    .color(if active { p.accent_cyan } else { p.text_primary })
                    .into(),
                components::spacer(),
                active_marker,
            ],
        )
        .width(Length::Fill),
        swatches,
    ]
    .spacing(8);
    button(body)
        .width(Length::Fill)
        .padding(12)
        .style(theme::nav_button(active))
        .on_press(Message::SetTheme(variant))
        .into()
}

fn language_option(language: Language, active: bool) -> Element<'static, Message> {
    let p = theme::palette();
    let body = column![
        text(language_name(language))
            .size(14)
            .color(if active { p.accent_cyan } else { p.text_primary }),
        text(language_native(language))
            .size(12)
            .color(p.text_muted),
    ]
    .spacing(3)
    .width(Length::Fill);
    button(body)
        .width(Length::Fill)
        .padding(12)
        .style(theme::nav_button(active))
        .on_press(Message::SetLanguage(language))
        .into()
}

fn host_row<'a>(
    host: &'a HostProfile,
    active: bool,
    can_remove: bool,
) -> Element<'a, Message> {
    let p = theme::palette();
    let active_pill: Element<'a, Message> = if active {
        components::pill("Active host", p.accent_cyan)
    } else {
        components::action_button(
            icons::CHECK,
            "Use host",
            components::ButtonKind::Secondary,
            Some(Message::SelectHost(host.id.clone())),
        )
    };
    let remove_message = if !active && can_remove {
        Some(Message::RemoveHost(host.id.clone()))
    } else {
        None
    };

    let details = column![
        hrow(
            8,
            vec![
                text(host.name.as_str())
                    .size(14)
                    .color(p.text_primary)
                    .into(),
                active_pill,
            ],
        ),
        text(host.endpoint.display_uri())
            .size(12)
            .color(p.text_muted),
    ]
    .spacing(3)
    .width(Length::Fill);

    let controls = hrow(
        8,
        vec![
            components::checkbox_labeled(
                "Auto-reconnect",
                host.auto_reconnect,
                Message::ToggleHostAutoReconnect(host.id.clone()),
            ),
            components::action_button(
                icons::REMOVE,
                "Remove",
                components::ButtonKind::Danger,
                remove_message,
            ),
        ],
    );

    container(
        hrow(
            12,
            vec![
                components::status_dot(
                    if active { p.accent_cyan } else { p.status_stopped },
                    8.0,
                ),
                details.into(),
                controls.into(),
            ],
        )
        .width(Length::Fill)
        .align_y(Alignment::Center),
    )
    .padding(12)
    .width(Length::Fill)
    .style(theme::elevated_card)
    .into()
}

fn language_name(language: Language) -> &'static str {
    match language {
        Language::English => "English",
        Language::Persian => "Persian",
        Language::Georgian => "Georgian",
    }
}

fn language_native(language: Language) -> &'static str {
    match language {
        Language::English => "Default interface language",
        Language::Persian => "Right-to-left interface",
        Language::Georgian => "Georgian interface",
    }
}
