use crate::locale::text;
use crate::app::Message;
use crate::config::HostProfile;
use crate::docker::client::EngineSummary;
use crate::theme;
use crate::ui::{ConnectionState, NavSection};
use iced::widget::{button, column, container, horizontal_rule, row, scrollable,  Space};
use iced::{Alignment, Element, Length};

pub fn view<'a>(
    hosts: &'a [HostProfile],
    active_host_id: &'a str,
    conn_state: &'a ConnectionState,
    active_section: NavSection,
    summary: Option<&'a EngineSummary>,
) -> Element<'a, Message> {
    let brand_icon=container(text("DF").size(15).color(theme::palette().bg_primary))
            .padding([6, 9])
            .style(|_| container::Style {
                background: Some(theme::palette().accent_cyan.into()),
                border: iced::Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
    let brand_name=column![
            text("DockForge").size(18).color(theme::palette().text_primary),
            text("Docker Manager").size(11).color(theme::palette().text_muted),
        ].spacing(1);
    let brand=if crate::locale::is_rtl(){row![Space::with_width(Length::Fill),brand_name,brand_icon].spacing(10).align_y(Alignment::Center)}else{row![brand_icon,brand_name].spacing(10).align_y(Alignment::Center)};

    let (status_label, status_color) = match conn_state {
        ConnectionState::Connected => ("Connected".to_string(), theme::palette().status_running),
        ConnectionState::Connecting => ("Connecting...".to_string(), theme::palette().status_warning),
        ConnectionState::Reconnecting(n) => (format!("Reconnecting ({n})"), theme::palette().status_warning),
        ConnectionState::Disconnected(_) => ("Disconnected".to_string(), theme::palette().status_error),
    };

    let status_badge = container(text(status_label).size(11).color(status_color))
        .padding([4, 10])
        .style(theme::badge_style(status_color));

    let add_host=button(text("+ Add").size(13))
            .padding([8, 12])
            .style(theme::secondary_button)
            .on_press(Message::OpenConnectModal);
    let host_label=text("HOSTS").size(12).color(theme::palette().text_muted);
    let host_header=if crate::locale::is_rtl(){row![add_host,Space::with_width(Length::Fill),host_label].align_y(Alignment::Center)}else{row![host_label,Space::with_width(Length::Fill),add_host].align_y(Alignment::Center)};

    let mut host_list = column![].spacing(4);
    for host in hosts {
        let is_active = host.id == active_host_id;
        let label = column![
            text(&host.name).size(13),
            text(host.endpoint.display_uri())
                .size(10)
                .color(theme::palette().text_muted),
        ]
        .spacing(2).align_x(if crate::locale::is_rtl(){iced::alignment::Horizontal::Right}else{iced::alignment::Horizontal::Left});

        let btn = button(label)
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::nav_button(is_active))
            .on_press(Message::SelectHost(host.id.clone()));
        host_list = host_list.push(btn);
    }

    let nav_items = [
        (NavSection::Dashboard, "◫", "Dashboard"),
        (NavSection::Containers, "▣", "Containers"),
        (NavSection::Images, "◈", "Images"),
        (NavSection::Volumes, "◉", "Volumes"),
        (NavSection::Networks, "⌘", "Networks"),
        (NavSection::Projects, "▤", "Projects"),
        (NavSection::Audit, "≋", "Audit & Changes"),
        (NavSection::Developer, "⌘", "Developer Tools"),
        (NavSection::Settings, "⚙", "Settings"),
    ];

    let mut nav_col = column![].spacing(4);
    for (section, icon, label) in nav_items {
        let is_active = section == active_section;
        let icon=text(icon).size(19).width(Length::Fixed(30.0)).color(if is_active {theme::palette().text_primary}else{theme::palette().text_muted});
        let label=text(label).size(14).width(Length::Fill).wrapping(iced::widget::text::Wrapping::Word).align_x(if crate::locale::is_rtl(){iced::alignment::Horizontal::Right}else{iced::alignment::Horizontal::Left});
        let nav_content=if crate::locale::is_rtl(){row![label,icon].spacing(6).align_y(Alignment::Center)}else{row![icon,label].spacing(6).align_y(Alignment::Center)};
        let btn = button(nav_content)
            .width(Length::Fill)
            .padding([10, 12])
            .style(theme::nav_button(is_active))
            .on_press(Message::Navigate(section));
        nav_col = nav_col.push(btn);
    }

    let footer_stats = if let Some(info) = summary {
        let ram_gb = info.mem_total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
        container(
            column![
                text("ENGINE SUMMARY").size(10).color(theme::palette().text_muted),
                row![
                    text("Running").size(12).color(theme::palette().text_muted),
                    Space::with_width(Length::Fill),
                    text(info.containers_running.to_string())
                        .size(12)
                        .color(theme::palette().status_running),
                ],
                row![
                    text("CPUs / RAM").size(12).color(theme::palette().text_muted),
                    Space::with_width(Length::Fill),
                    text(format!("{}c / {:.1}G", info.cpus, ram_gb))
                        .size(12)
                        .color(theme::palette().text_primary),
                ],
            ]
            .spacing(6),
        )
        .padding(12)
        .style(theme::elevated_card)
    } else {
        container(text("No engine data").size(12).color(theme::palette().text_muted))
            .padding(12)
            .style(theme::elevated_card)
    };

    let content = column![
        brand,
        status_badge,
        horizontal_rule(1),
        host_header,
        scrollable(host_list).height(Length::Shrink),
        horizontal_rule(1),
        text("WORKSPACE").size(11).color(theme::palette().text_muted),
        nav_col,
        Space::with_height(Length::Fill),
        footer_stats,
    ]
    .spacing(12)
    .padding(16)
    .width(Length::Fixed(240.0))
    .height(Length::Fill)
    .align_x(if crate::locale::is_rtl(){iced::alignment::Horizontal::Right}else{iced::alignment::Horizontal::Left});

    container(content)
        .style(theme::sidebar_style)
        .height(Length::Fill)
        .into()
}
