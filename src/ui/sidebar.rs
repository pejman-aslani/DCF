use crate::app::Message;
use crate::config::HostProfile;
use crate::docker::client::EngineSummary;
use crate::locale::text;
use crate::theme;
use crate::ui::components::{self, hrow, hrow_aligned};
use crate::ui::icons;
use crate::ui::{ConnectionState, NavSection};
use iced::widget::{button, column, container, scrollable, Space};
use iced::{Alignment, Element, Length};

pub fn view<'a>(
    hosts: &'a [HostProfile],
    active_host_id: &'a str,
    conn_state: &'a ConnectionState,
    active_section: NavSection,
    summary: Option<&'a EngineSummary>,
) -> Element<'a, Message> {
    let p = theme::palette();

    // ---------------------------------------------------------------- brand --
    let mark = container(text("DF").size(15).color(p.bg_primary))
        .padding([7, 9])
        .style(move |_| container::Style {
            background: Some(p.accent_cyan.into()),
            border: iced::Border {
                color: p.accent_cyan,
                width: 0.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        });
    let brand_name = column![
        text("DockForge").size(18).color(p.text_primary),
        text("Docker Manager").size(12).color(p.text_muted),
    ]
    .spacing(1);
    let brand = hrow(10, vec![mark.into(), brand_name.into()]);

    // --------------------------------------------------------------- status --
    let (status_label, status_color) = match conn_state {
        ConnectionState::Connected => ("Connected".to_string(), p.status_running),
        ConnectionState::Connecting => ("Connecting...".to_string(), p.status_warning),
        ConnectionState::Reconnecting(n) => (format!("Reconnecting ({n})"), p.status_warning),
        ConnectionState::Disconnected(_) => ("Disconnected".to_string(), p.status_error),
    };
    let status_marker: Element<'a, Message> = if matches!(
        conn_state,
        ConnectionState::Connecting | ConnectionState::Reconnecting(_)
    ) {
        components::spinner(components::anim_phase(), 11.0, status_color)
    } else {
        components::status_dot(status_color, 6.0)
    };
    let status_badge = container(
        hrow(
            7,
            vec![status_marker, text(status_label).size(12).color(status_color).into()],
        ),
    )
    .padding([4, 9])
    .style(theme::badge_style(status_color));

    // ---------------------------------------------------------------- hosts --
    let host_label = text("HOSTS").size(12).color(p.text_muted);
    let add_host = components::icon_button(icons::ADD, components::ButtonKind::Ghost, Some(Message::OpenConnectModal));
    let host_header = hrow(8, vec![host_label.into(), components::spacer(), add_host]);

    let mut host_list = column![].spacing(3);
    for host in hosts {
        let is_active = host.id == active_host_id;
        let dot = components::status_dot(if is_active { p.accent_cyan } else { p.status_stopped }, 6.0);
        let labels = column![
            text(&host.name).size(14).color(if is_active { p.text_primary } else { p.text_muted }),
            text(host.endpoint.display_uri()).size(12).color(p.text_muted),
        ]
        .spacing(2)
        .width(Length::Fill);
        let content = hrow(8, vec![dot, labels.into()]);
        let btn = button(content)
            .width(Length::Fill)
            .padding([9, 12])
            .style(theme::nav_button(is_active))
            .on_press(Message::SelectHost(host.id.clone()));
        host_list = host_list.push(host_line(btn.into(), is_active));
    }

    // ------------------------------------------------------------- navigation --
    let nav_items = [
        (NavSection::Dashboard, icons::DASHBOARD, "Dashboard"),
        (NavSection::Containers, icons::CONTAINERS, "Containers"),
        (NavSection::Images, icons::IMAGES, "Images"),
        (NavSection::Volumes, icons::VOLUMES, "Volumes"),
        (NavSection::Networks, icons::NETWORKS, "Networks"),
        (NavSection::Projects, icons::PROJECTS, "Projects"),
        (NavSection::Audit, icons::AUDIT, "Audit & Changes"),
        (NavSection::Developer, icons::DEVELOPER, "Developer Tools"),
        (NavSection::Settings, icons::SETTINGS, "Settings"),
    ];

    let mut nav_col = column![].spacing(2);
    for (section, icon, label) in nav_items {
        let is_active = section == active_section;
        let glyph = container(icons::icon(icon, 20.0, if is_active {
            p.accent_cyan
        } else {
            p.text_muted
        }))
        .width(Length::Fixed(26.0))
        .center_x(Length::Fixed(26.0))
        .center_y(Length::Fixed(26.0));
        let label = text(label)
            .size(14)
            .width(Length::Fill)
            .color(if is_active { p.text_primary } else { p.text_muted });
        let content = hrow(9, vec![glyph.into(), label.into()]);
        let btn = button(content)
            .width(Length::Fill)
            .padding([10, 12])
            .style(theme::nav_button(is_active))
            .on_press(Message::Navigate(section));
        nav_col = nav_col.push(host_line(btn.into(), is_active));
    }

    // --------------------------------------------------------------- footer --
    let footer = if let Some(info) = summary {
        let ram_gb = info.mem_total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
        container(
            column![
                text("ENGINE SUMMARY").size(11).color(p.text_muted),
                components::divider(),
                summary_row("Running", info.containers_running.to_string(), p.status_running),
                summary_row("CPUs / RAM", format!("{}c / {:.1} GiB", info.cpus, ram_gb), p.text_primary),
                summary_row("Images", info.images_count.to_string(), p.text_primary),
            ]
            .spacing(6),
        )
        .padding(10)
        .style(theme::elevated_card)
    } else {
        container(text("No engine data").size(13).color(p.text_muted))
            .padding(10)
            .style(theme::elevated_card)
    };

    let content = column![
        brand,
        status_badge,
        components::divider(),
        host_header,
        scrollable(host_list).height(Length::Shrink),
        components::divider(),
        text("WORKSPACE").size(11).color(p.text_muted),
        nav_col,
        Space::with_height(Length::Fill),
        footer,
    ]
    .spacing(10)
    .padding(14)
    .width(Length::Fixed(240.0))
    .height(Length::Fill);

    container(content)
        .style(theme::sidebar_style)
        .height(Length::Fill)
        .into()
}

/// Wraps a navigation row with a leading accent strip when active. The helper
/// uses a direction-aware row so the strip stays on the leading edge in RTL.
fn host_line<'a>(button: Element<'a, Message>, active: bool) -> Element<'a, Message> {
    let strip: Element<'a, Message> = if active {
        container(Space::with_width(Length::Fixed(3.0)))
            .width(Length::Fixed(3.0))
            .height(Length::Fixed(28.0))
            .style(theme::accent_line(theme::palette().accent_cyan))
            .into()
    } else {
        Space::with_width(Length::Fixed(3.0)).into()
    };
    hrow_aligned(0, Alignment::Center, vec![strip, button]).width(Length::Fill).into()
}

fn summary_row<'a>(label: &str, value: String, color: iced::Color) -> Element<'a, Message> {
    hrow_aligned(
        6,
        Alignment::Center,
        vec![
            text(label).size(12).color(theme::palette().text_muted).into(),
            components::spacer(),
            iced::widget::text(value).size(12).color(color).into(),
        ],
    )
    .into()
}
