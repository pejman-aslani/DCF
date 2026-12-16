//! Reusable flat-UI building blocks: page headers, cards, toolbars, pills,
//! animated loading indicators and RTL-aware row helpers.

use crate::app::Message;
use crate::locale::{self, text};
use crate::theme::{self, palette};
use crate::ui::icons;
use iced::border::Radius;
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Program, Stroke};
use iced::widget::{button, column, container, Space, TextInput};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};
use std::sync::atomic::{AtomicU32, Ordering};

// ---------------------------------------------------------------------------
// Animation clock
// ---------------------------------------------------------------------------

/// Global animation phase in the 0..1 range. A single `AnimationTick`
/// subscription advances it, so every animated widget stays in sync and no
/// extra state has to be threaded through the view signatures.
static ANIM_PHASE: AtomicU32 = AtomicU32::new(0);

pub fn set_anim_phase(value: f32) {
    ANIM_PHASE.store(value.to_bits(), Ordering::Relaxed);
}

pub fn anim_phase() -> f32 {
    f32::from_bits(ANIM_PHASE.load(Ordering::Relaxed))
}

/// Advances the shared animation clock and returns the new phase.
pub fn tick_anim() -> f32 {
    let next = (anim_phase() + 0.035).fract();
    set_anim_phase(next);
    next
}

// ---------------------------------------------------------------------------
// Layout helpers
// ---------------------------------------------------------------------------

pub fn is_rtl() -> bool {
    locale::is_rtl()
}

/// Builds a row whose visual order follows the active text direction.
pub fn hrow<'a>(spacing: u16, children: Vec<Element<'a, Message>>) -> iced::widget::Row<'a, Message> {
    hrow_aligned(spacing, Alignment::Center, children)
}

pub fn hrow_aligned<'a>(
    spacing: u16,
    align_y: Alignment,
    children: Vec<Element<'a, Message>>,
) -> iced::widget::Row<'a, Message> {
    let children: Vec<Element<'a, Message>> = if is_rtl() {
        children.into_iter().rev().collect()
    } else {
        children
    };
    iced::widget::Row::with_children(children)
        .spacing(spacing)
        .align_y(align_y)
}

pub fn spacer() -> Element<'static, Message> {
    Space::with_width(Length::Fill).into()
}

pub fn divider() -> Element<'static, Message> {
    container(Space::with_height(Length::Fixed(1.0)))
        .width(Length::Fill)
        .style(theme::divider_style)
        .into()
}

// ---------------------------------------------------------------------------
// Text primitives
// ---------------------------------------------------------------------------

pub fn kv<'a>(label: &str, value: impl Into<String>) -> Element<'a, Message> {
    let value = value.into();
    column![
        text(label).size(12).color(palette().text_muted),
        text(value).size(13).color(palette().text_primary),
    ]
    .spacing(2)
    .into()
}

// ---------------------------------------------------------------------------
// Surfaces
// ---------------------------------------------------------------------------

pub fn page_header<'a>(
    icon: &'static str,
    heading: &str,
    subtitle: impl Into<String>,
    actions: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let p = palette();
    let title_row = hrow(
        10,
        vec![
            icon_badge(icon, p.accent_cyan),
            text(heading).size(26).color(p.text_primary).into(),
        ],
    );
    let block = column![
        title_row,
        text(subtitle.into()).size(13).color(p.text_muted),
    ]
    .spacing(5)
    .align_x(if is_rtl() {
        Alignment::End
    } else {
        Alignment::Start
    });

    let mut children: Vec<Element<'a, Message>> = vec![block.into(), spacer()];
    children.extend(actions);

    hrow(12, children).width(Length::Fill).into()
}

pub fn icon_badge<'a>(icon: &'static str, color: Color) -> Element<'a, Message> {
    container(icons::icon(icon, 18.0, color))
        .padding([8, 9])
        .style(theme::chip_style(color))
        .into()
}

pub fn section<'a>(
    heading: &str,
    icon: &'static str,
    children: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let p = palette();
    let head = hrow(
        8,
        vec![
            icons::icon(icon, 16.0, p.text_muted),
            text(heading).size(12).color(p.text_muted).into(),
        ],
    );
    let mut body = column![head].spacing(10);
    for child in children {
        body = body.push(child);
    }
    container(body)
        .padding(16)
        .width(Length::Fill)
        .style(theme::elevated_card)
        .into()
}

pub fn panel<'a>(children: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut body = column![].spacing(10);
    for child in children {
        body = body.push(child);
    }
    container(body)
        .padding(16)
        .width(Length::Fill)
        .style(theme::surface_card)
        .into()
}

// ---------------------------------------------------------------------------
// Status pills and chips
// ---------------------------------------------------------------------------

pub fn pill<'a>(label: impl Into<String>, color: Color) -> Element<'a, Message> {
    let label = label.into();
    container(text(label).size(11).color(color))
        .padding([3, 8])
        .style(theme::badge_style(color))
        .into()
}

pub fn chip<'a>(label: impl Into<String>, color: Color) -> Element<'a, Message> {
    let label = label.into();
    container(text(label).size(12).color(color))
        .padding([3, 7])
        .style(theme::chip_style(color))
        .into()
}

pub fn status_dot<'a>(color: Color, size: f32) -> Element<'a, Message> {
    container(Space::with_width(Length::Fixed(size)))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_| container::Style {
            background: Some(color.into()),
            border: iced::Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::from(size / 2.0),
            },
            ..Default::default()
        })
        .into()
}

pub fn banner<'a>(message: impl Into<String>, color: Color) -> Element<'a, Message> {
    let message = message.into();
    container(
        hrow(
            9,
            vec![
                icons::icon(
                    if color == palette().status_error {
                        icons::WARNING
                    } else {
                        icons::INFO
                    },
                    16.0,
                    color,
                ),
                text(message).size(13).color(color).into(),
            ],
        )
        .width(Length::Fill),
    )
    .padding([9, 12])
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(theme::with_alpha(color, 0.10).into()),
        border: iced::Border {
            color: theme::with_alpha(color, 0.40),
            width: 1.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    })
    .into()
}

pub fn empty_state<'a>(
    icon: &'static str,
    heading: &str,
    body: &str,
    action: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let p = palette();
    let mut content = column![
        icon_badge(icon, p.text_muted),
        text(heading).size(16).color(p.text_primary),
        text(body).size(13).color(p.text_muted),
    ]
    .spacing(8)
    .align_x(Alignment::Center);
    if let Some(action) = action {
        content = content.push(action);
    }
    container(content)
        .padding([34, 24])
        .width(Length::Fill)
        .center_x(Length::Fill)
        .style(theme::surface_card)
        .into()
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
    Success,
}

fn button_style(kind: ButtonKind) -> fn(&Theme, button::Status) -> button::Style {
    match kind {
        ButtonKind::Primary => theme::primary_button,
        ButtonKind::Secondary => theme::secondary_button,
        ButtonKind::Ghost => theme::ghost_button,
        ButtonKind::Danger => theme::danger_button,
        ButtonKind::Success => theme::success_button,
    }
}

/// Foreground color used for an icon inside a button of the given kind.
pub fn button_icon_color(kind: ButtonKind, enabled: bool) -> Color {
    let p = palette();
    match kind {
        ButtonKind::Primary => {
            let base = theme::contrast_text(p.accent_cyan);
            if enabled { base } else { theme::with_alpha(base, 0.6) }
        }
        ButtonKind::Success => {
            let base = theme::contrast_text(p.status_running);
            if enabled { base } else { theme::with_alpha(base, 0.6) }
        }
        ButtonKind::Secondary => {
            if enabled { p.text_primary } else { p.status_stopped }
        }
        ButtonKind::Ghost => {
            if enabled { p.text_muted } else { p.status_stopped }
        }
        ButtonKind::Danger => {
            if enabled {
                p.status_error
            } else {
                theme::with_alpha(p.status_error, 0.5)
            }
        }
    }
}

pub fn action_button<'a>(
    icon: &'static str,
    label: &str,
    kind: ButtonKind,
    message: Option<Message>,
) -> Element<'a, Message> {
    let content: Element<'a, Message> = if icon.is_empty() {
        text(label).size(13).into()
    } else {
        hrow(
            8,
            vec![
                icons::icon(icon, 17.0, button_icon_color(kind, message.is_some())),
                text(label).size(13).into(),
            ],
        )
        .into()
    };
    let b = button(content)
        .padding([10, 15])
        .style(button_style(kind));
    if let Some(message) = message {
        b.on_press(message).into()
    } else {
        b.into()
    }
}

pub fn icon_button<'a>(
    icon: &'static str,
    kind: ButtonKind,
    message: Option<Message>,
) -> Element<'a, Message> {
    let b = button(icons::icon(icon, 20.0, button_icon_color(kind, message.is_some())))
        .padding([9, 11])
        .style(button_style(kind));
    if let Some(message) = message {
        b.on_press(message).into()
    } else {
        b.into()
    }
}

/// An icon followed by a label, used inside custom styled buttons and tabs.
pub fn icon_text<'a>(
    icon: &'static str,
    label: &str,
    icon_color: Color,
    font_size: f32,
) -> Element<'a, Message> {
    hrow(
        7,
        vec![
            icons::icon(icon, font_size + 3.0, icon_color),
            text(label).size(font_size).into(),
        ],
    )
    .into()
}

// ---------------------------------------------------------------------------
// Checkbox
// ---------------------------------------------------------------------------

const CHECKBOX_SIZE: f32 = 22.0;

/// A bare, comfortably sized checkbox. Clicking anywhere on the control
/// triggers `message`.
fn check_mark<'a>(checked: bool, color: Color) -> Element<'a, Message> {
    if checked {
        icons::icon(icons::CHECK, 15.0, color)
    } else {
        Space::with_width(Length::Fixed(0.0)).into()
    }
}

pub fn checkbox<'a>(checked: bool, message: Message) -> Element<'a, Message> {
    let p = palette();
    let boxed = container(check_mark(checked, p.bg_primary))
        .width(Length::Fixed(CHECKBOX_SIZE))
        .height(Length::Fixed(CHECKBOX_SIZE))
        .center_x(Length::Fixed(CHECKBOX_SIZE))
        .center_y(Length::Fixed(CHECKBOX_SIZE))
        .style(move |_| container::Style {
            background: Some(if checked { p.accent_cyan } else { p.bg_primary }.into()),
            border: iced::Border {
                color: if checked { p.accent_cyan } else { p.text_muted },
                width: 1.5,
                radius: 6.0.into(),
            },
            ..Default::default()
        });
    button(boxed)
        .padding(3)
        .style(theme::ghost_button)
        .on_press(message)
        .into()
}

/// A checkbox with an inline label. The whole row is the click target and
/// highlights when checked, matching the larger control scale used across
/// the app.
pub fn checkbox_labeled<'a>(label: &str, checked: bool, message: Message) -> Element<'a, Message> {
    let p = palette();
    let boxed = container(check_mark(checked, p.bg_primary))
        .width(Length::Fixed(CHECKBOX_SIZE))
        .height(Length::Fixed(CHECKBOX_SIZE))
        .center_x(Length::Fixed(CHECKBOX_SIZE))
        .center_y(Length::Fixed(CHECKBOX_SIZE))
        .style(move |_| container::Style {
            background: Some(if checked { p.accent_cyan } else { p.bg_primary }.into()),
            border: iced::Border {
                color: if checked { p.accent_cyan } else { p.text_muted },
                width: 1.5,
                radius: 6.0.into(),
            },
            ..Default::default()
        });
    button(
        hrow(9, vec![
            boxed.into(),
            text(label).size(13).color(if checked { p.text_primary } else { p.text_muted }).into(),
        ]),
    )
    .padding([7, 10])
    .style(theme::nav_button(checked))
    .on_press(message)
    .into()
}

// ---------------------------------------------------------------------------
// Form field
// ---------------------------------------------------------------------------

pub fn field<'a>(label: &str, input: TextInput<'a, Message>) -> Element<'a, Message> {
    column![
        text(label).size(12).color(palette().text_muted),
        input.style(theme::dark_input),
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

pub fn toggle_chip<'a>(label: &str, active: bool, message: Message) -> Element<'a, Message> {
    checkbox_labeled(label, active, message)
}

// ---------------------------------------------------------------------------
// Metric tiles
// ---------------------------------------------------------------------------

pub fn stat_tile<'a>(
    icon: &'static str,
    label: &str,
    value: impl Into<String>,
    detail: impl Into<String>,
    accent: Color,
) -> Element<'a, Message> {
    let p = palette();
    let value = value.into();
    let detail = detail.into();
    container(
        column![
            hrow(
                8,
                vec![
                    icon_badge(icon, accent),
                    text(label).size(12).color(p.text_muted).into(),
                ],
            ),
            text(value).size(24).color(accent),
            text(detail).size(12).color(p.text_muted),
        ]
        .spacing(6),
    )
    .padding(14)
    .width(Length::Fill)
    .style(theme::surface_card)
    .into()
}

pub fn meter<'a>(
    label: &str,
    value: impl Into<String>,
    ratio: f32,
    color: Color,
) -> Element<'a, Message> {
    let p = palette();
    container(
        column![
            hrow(
                8,
                vec![
                    text(label).size(12).color(p.text_muted).into(),
                    spacer(),
                    text(value.into()).size(13).color(p.text_primary).into(),
                ],
            ),
            progress_bar(ratio, color),
        ]
        .spacing(7),
    )
    .padding(12)
    .width(Length::Fill)
    .style(theme::elevated_card)
    .into()
}

// ---------------------------------------------------------------------------
// Animated indicators
// ---------------------------------------------------------------------------

struct LoadingBar {
    phase: f32,
    color: Color,
}

impl Program<Message> for LoadingBar {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let width = bounds.width.max(1.0);
        let height = bounds.height.max(1.0);
        let radius = Radius::from(height / 2.0);

        let track = Path::rounded_rectangle(Point::new(0.0, 0.0), Size::new(width, height), radius);
        frame.fill(
            &track,
            theme::with_alpha(theme::palette().border_subtle, 0.75),
        );

        let segment = (width * 0.34).clamp(24.0, width);
        let t = self.phase.rem_euclid(1.0);
        let eased = t * t * (3.0 - 2.0 * t);
        let x = -segment + (width + segment) * eased;
        let bar = Path::rounded_rectangle(Point::new(x, 0.0), Size::new(segment, height), radius);
        frame.fill(&bar, self.color);

        vec![frame.into_geometry()]
    }
}

/// An indeterminate, smoothly animated loading bar.
pub fn loading_bar<'a>(phase: f32, color: Color) -> Element<'a, Message> {
    Canvas::new(LoadingBar { phase, color })
        .width(Length::Fill)
        .height(Length::Fixed(4.0))
        .into()
}

/// Loading bar driven by the shared animation clock.
pub fn loading_bar_auto<'a>(color: Color) -> Element<'a, Message> {
    loading_bar(anim_phase(), color)
}

/// A thin bar that shows a known completion ratio.
pub fn progress_bar<'a>(ratio: f32, color: Color) -> Element<'a, Message> {
    Canvas::new(ProgressBar {
        ratio: ratio.clamp(0.0, 1.0),
        color,
    })
    .width(Length::Fill)
    .height(Length::Fixed(4.0))
    .into()
}

struct ProgressBar {
    ratio: f32,
    color: Color,
}

impl Program<Message> for ProgressBar {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let width = bounds.width.max(1.0);
        let height = bounds.height.max(1.0);
        let radius = Radius::from(height / 2.0);

        let track = Path::rounded_rectangle(Point::new(0.0, 0.0), Size::new(width, height), radius);
        frame.fill(
            &track,
            theme::with_alpha(theme::palette().border_subtle, 0.75),
        );

        if self.ratio > 0.0 {
            let filled = Path::rounded_rectangle(
                Point::new(0.0, 0.0),
                Size::new(width * self.ratio, height),
                radius,
            );
            frame.fill(&filled, self.color);
        }

        vec![frame.into_geometry()]
    }
}

struct Spinner {
    phase: f32,
    color: Color,
}

impl Program<Message> for Spinner {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let stroke = (bounds.width.min(bounds.height) / 9.0).clamp(1.5, 3.0);
        let radius = (bounds.width.min(bounds.height) / 2.0 - stroke).max(2.0);

        let track = Path::circle(center, radius);
        frame.stroke(
            &track,
            Stroke {
                style: theme::with_alpha(theme::palette().border_subtle, 0.9).into(),
                width: stroke,
                ..Stroke::default()
            },
        );

        let start = self.phase.rem_euclid(1.0) * std::f32::consts::TAU;
        let arc = Path::new(|builder| {
            builder.arc(canvas::path::Arc {
                center,
                radius,
                start_angle: iced::Radians(start),
                end_angle: iced::Radians(start + std::f32::consts::PI * 1.25),
            });
        });
        frame.stroke(
            &arc,
            Stroke {
                style: self.color.into(),
                width: stroke,
                line_cap: canvas::LineCap::Round,
                ..Stroke::default()
            },
        );

        vec![frame.into_geometry()]
    }
}

pub fn spinner<'a>(phase: f32, size: f32, color: Color) -> Element<'a, Message> {
    Canvas::new(Spinner { phase, color })
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

struct Pulse {
    phase: f32,
    color: Color,
}

impl Program<Message> for Pulse {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let base = bounds.width.min(bounds.height) / 2.0 - 1.0;
        let pulse = (self.phase.rem_euclid(1.0) * std::f32::consts::TAU).sin() * 0.5 + 0.5;

        let halo = Path::circle(center, (base * (0.6 + 0.4 * pulse)).max(1.0));
        frame.fill(&halo, theme::with_alpha(self.color, 0.22));
        let dot = Path::circle(center, base * 0.45);
        frame.fill(&dot, self.color);

        vec![frame.into_geometry()]
    }
}

/// A gently pulsing status dot, used for live streams.
pub fn pulse_dot<'a>(phase: f32, size: f32, color: Color) -> Element<'a, Message> {
    Canvas::new(Pulse { phase, color })
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

// ---------------------------------------------------------------------------
// Misc
// ---------------------------------------------------------------------------

