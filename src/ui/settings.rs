use crate::app::Message;
use crate::config::{AppConfig, Language};
use crate::locale::text;
use crate::theme;
use crate::ui::components::{self, hrow};
use crate::ui::icons;
use iced::widget::{column, container};
use iced::{Alignment, Element, Length};

pub fn view(config: &AppConfig) -> Element<'_, Message> {
    let p = theme::palette();

    let header = components::page_header(
        icons::SETTINGS,
        "Settings",
        "Configure the DockForge workspace and appearance.",
        vec![],
    );

    let language = components::section(
        "Language & typography",
        icons::LANGUAGE,
        vec![
            text("Choose the interface language. Persian uses the bundled Noto Sans Arabic font for complete glyph coverage.")
                .size(10)
                .color(p.text_muted)
                .into(),
            hrow(
                10,
                vec![
                    setting_value("Current language", language_name(config.language)),
                    components::spacer(),
                    components::action_button(
                        icons::SWAP,
                        "Change language",
                        components::ButtonKind::Primary,
                        Some(Message::CycleLanguage),
                    ),
                ],
            )
            .into(),
        ],
    );

    let appearance = components::section(
        "Appearance",
        icons::APPEARANCE,
        vec![
            text("Switch the color theme without restarting the application.")
                .size(10)
                .color(p.text_muted)
                .into(),
            hrow(
                10,
                vec![
                    setting_value("Current theme", config.theme.label()),
                    components::spacer(),
                    components::action_button(
                        icons::SWAP,
                        "Change theme",
                        components::ButtonKind::Primary,
                        Some(Message::CycleTheme),
                    ),
                ],
            )
            .into(),
        ],
    );

    let about = components::section(
        "ABOUT DOCKFORGE",
        icons::INFO,
        vec![
            components::kv("Engine Name", "DockForge"),
            components::kv("Version", env!("CARGO_PKG_VERSION")),
        ],
    );

    column![
        header,
        iced::widget::scrollable(
            column![language, appearance, about].spacing(14)
        )
        .height(Length::Fill)
    ]
    .spacing(14)
    .padding(24)
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::Start)
    .into()
}

fn setting_value<'a>(label: &'a str, value: &'a str) -> Element<'a, Message> {
    let p = theme::palette();
    container(
        column![
            text(label).size(9).color(p.text_muted),
            iced::widget::text(value).size(13).color(p.text_primary),
        ]
        .spacing(3),
    )
    .padding([7, 11])
    .style(theme::elevated_card)
    .into()
}

fn language_name(language: Language) -> &'static str {
    match language {
        Language::English => "English",
        Language::Persian => "فارسی",
        Language::Georgian => "ქართული",
    }
}
