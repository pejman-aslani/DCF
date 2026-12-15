use crate::app::Message;
use iced::widget::canvas::{
    self, Canvas, Frame, Geometry, Path, Program, Stroke, Text,
};
use iced::widget::canvas::path::Arc;
use iced::{
    Color, Element, Length, Point, Radians, Rectangle, Renderer, Theme, mouse,
};

/// A compact filled line chart used for live CPU / RAM / network history.
pub struct Sparkline<'a> {
    pub data: &'a [f32],
    pub color: Color,
    /// Fixed upper bound of the Y axis. When `None` the axis auto-scales.
    pub max: Option<f32>,
}

impl Sparkline<'_> {
    fn resolved_max(&self) -> f32 {
        match self.max {
            Some(max) => max.max(0.0001),
            None => {
                let peak = self.data.iter().copied().fold(0.0f32, f32::max);
                (peak * 1.25).max(0.25)
            }
        }
    }
}

impl Program<Message> for Sparkline<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        _renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(_renderer, bounds.size());
        let width = bounds.width.max(1.0);
        let height = bounds.height.max(1.0);

        // Subtle baseline so empty charts still read as a chart.
        let baseline = Path::line(Point::new(0.0, height - 0.5), Point::new(width, height - 0.5));
        frame.stroke(
            &baseline,
            Stroke {
                style: Color::from_rgba(1.0, 1.0, 1.0, 0.06).into(),
                width: 1.0,
                ..Stroke::default()
            },
        );

        if self.data.len() < 2 {
            return vec![frame.into_geometry()];
        }

        let max = self.resolved_max();
        let step = width / (self.data.len() - 1) as f32;
        let points: Vec<Point> = self
            .data
            .iter()
            .enumerate()
            .map(|(index, value)| {
                let ratio = (value / max).clamp(0.0, 1.0);
                Point::new(index as f32 * step, height - ratio * (height - 3.0) - 1.5)
            })
            .collect();

        let area = Path::new(|builder| {
            builder.move_to(Point::new(0.0, height));
            builder.line_to(points[0]);
            for point in &points[1..] {
                builder.line_to(*point);
            }
            builder.line_to(Point::new(width, height));
            builder.close();
        });

        frame.fill(
            &area,
            Color {
                a: 0.16,
                ..self.color
            },
        );

        let line = Path::new(|builder| {
            builder.move_to(points[0]);
            for point in &points[1..] {
                builder.line_to(*point);
            }
        });

        frame.stroke(
            &line,
            Stroke {
                style: self.color.into(),
                width: 1.6,
                line_cap: canvas::LineCap::Round,
                line_join: canvas::LineJoin::Round,
                ..Stroke::default()
            },
        );

        // Highlight the newest sample.
        if let Some(last) = points.last() {
            let dot = Path::circle(*last, 2.4);
            frame.fill(&dot, self.color);
        }

        vec![frame.into_geometry()]
    }
}

/// A 270° ring gauge with the current percentage rendered in the middle.
pub struct Gauge {
    /// Value in the 0..=1 range.
    pub ratio: f32,
    pub color: Color,
    pub caption: String,
}

impl Program<Message> for Gauge {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        _renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(_renderer, bounds.size());
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let radius = (bounds.width.min(bounds.height) / 2.0 - 5.0).max(4.0);

        let start = Radians(std::f32::consts::PI * 0.75);
        let sweep = std::f32::consts::PI * 1.5;
        let ratio = self.ratio.clamp(0.0, 1.0);

        let track = Path::new(|builder| {
            builder.arc(Arc {
                center,
                radius,
                start_angle: start,
                end_angle: Radians(start.0 + sweep),
            });
        });
        frame.stroke(
            &track,
            Stroke {
                style: Color::from_rgba(1.0, 1.0, 1.0, 0.08).into(),
                width: 5.0,
                line_cap: canvas::LineCap::Round,
                ..Stroke::default()
            },
        );

        if ratio > 0.0 {
            let progress = Path::new(|builder| {
                builder.arc(Arc {
                    center,
                    radius,
                    start_angle: start,
                    end_angle: Radians(start.0 + sweep * ratio),
                });
            });
            frame.stroke(
                &progress,
                Stroke {
                    style: self.color.into(),
                    width: 5.0,
                    line_cap: canvas::LineCap::Round,
                    ..Stroke::default()
                },
            );
        }

        frame.fill_text(Text {
            content: format!("{:.0}%", ratio * 100.0),
            position: Point::new(center.x, center.y - 2.0),
            color: crate::theme::palette().text_primary,
            size: 13.0.into(),
            horizontal_alignment: iced::alignment::Horizontal::Center,
            vertical_alignment: iced::alignment::Vertical::Center,
            ..Text::default()
        });

        if !self.caption.is_empty() {
            frame.fill_text(Text {
                content: self.caption.clone(),
                position: Point::new(center.x, center.y + 11.0),
                color: crate::theme::palette().text_muted,
                size: 8.0.into(),
                horizontal_alignment: iced::alignment::Horizontal::Center,
                vertical_alignment: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        }

        vec![frame.into_geometry()]
    }
}

pub fn sparkline<'a>(data: &'a [f32], color: Color, max: Option<f32>) -> Element<'a, Message> {
    Canvas::new(Sparkline { data, color, max })
        .width(Length::Fill)
        .height(Length::Fixed(30.0))
        .into()
}

pub fn gauge(value_percent: f32, color: Color, caption: &str) -> Element<'_, Message> {
    Canvas::new(Gauge {
        ratio: value_percent / 100.0,
        color,
        caption: caption.to_string(),
    })
    .width(Length::Fixed(58.0))
    .height(Length::Fixed(58.0))
    .into()
}

/// Formats a per-second byte rate for compact display.
pub fn format_rate(bps: f64) -> String {
    let bps = bps.max(0.0);
    if bps >= 1024.0 * 1024.0 {
        format!("{:.1} MB/s", bps / (1024.0 * 1024.0))
    } else if bps >= 1024.0 {
        format!("{:.1} KB/s", bps / 1024.0)
    } else {
        format!("{bps:.0} B/s")
    }
}

/// Formats a byte quantity with binary units.
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;

    let bytes = bytes as f64;
    if bytes >= GIB {
        format!("{:.2} GiB", bytes / GIB)
    } else if bytes >= MIB {
        format!("{:.1} MiB", bytes / MIB)
    } else if bytes >= KIB {
        format!("{:.0} KiB", bytes / KIB)
    } else {
        format!("{bytes:.0} B")
    }
}
