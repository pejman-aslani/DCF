use crate::config::ThemeVariant;
use iced::widget::{button, container, text_input};
use iced::{Border, Color, Shadow, Theme};
use std::sync::atomic::{AtomicU8, Ordering};

/// Flat design palette. Every surface is a single solid fill with a crisp
/// 1px border — no gradients, no elevation shadows.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_primary: Color,
    pub bg_surface: Color,
    pub bg_elevated: Color,
    pub border_subtle: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub accent_cyan: Color,
    pub accent_indigo: Color,
    pub status_running: Color,
    pub status_warning: Color,
    pub status_error: Color,
    pub status_stopped: Color,
}

static VARIANT: AtomicU8 = AtomicU8::new(0);

pub fn set_variant(value: ThemeVariant) {
    VARIANT.store(value as u8, Ordering::Relaxed);
}

pub fn palette() -> Palette {
    let variant = match VARIANT.load(Ordering::Relaxed) {
        1 => ThemeVariant::Nord,
        2 => ThemeVariant::TokyoNight,
        3 => ThemeVariant::HighContrastLight,
        _ => ThemeVariant::DarkSlate,
    };
    palette_for(variant)
}

/// Palette for an arbitrary theme variant, used for previews in Settings.
pub fn palette_for(variant: ThemeVariant) -> Palette {
    let dark = Palette {
        bg_primary: Color::from_rgb(0.043, 0.055, 0.075),
        bg_surface: Color::from_rgb(0.071, 0.090, 0.118),
        bg_elevated: Color::from_rgb(0.098, 0.125, 0.165),
        border_subtle: Color::from_rgb(0.145, 0.184, 0.235),
        text_primary: Color::from_rgb(0.910, 0.937, 0.969),
        text_muted: Color::from_rgb(0.541, 0.600, 0.671),
        accent_cyan: Color::from_rgb(0.980, 0.478, 0.161),
        accent_indigo: Color::from_rgb(0.961, 0.651, 0.290),
        status_running: Color::from_rgb(0.180, 0.831, 0.529),
        status_warning: Color::from_rgb(0.961, 0.722, 0.239),
        status_error: Color::from_rgb(1.000, 0.361, 0.361),
        status_stopped: Color::from_rgb(0.420, 0.467, 0.533),
    };
    match variant {
        ThemeVariant::Nord => Palette {
            bg_primary: Color::from_rgb(0.180, 0.204, 0.251),
            bg_surface: Color::from_rgb(0.220, 0.251, 0.310),
            bg_elevated: Color::from_rgb(0.271, 0.310, 0.376),
            border_subtle: Color::from_rgb(0.361, 0.404, 0.471),
            text_primary: Color::from_rgb(0.925, 0.941, 0.957),
            text_muted: Color::from_rgb(0.678, 0.729, 0.780),
            accent_cyan: Color::from_rgb(0.980, 0.545, 0.220),
            accent_indigo: Color::from_rgb(0.961, 0.678, 0.361),
            status_running: Color::from_rgb(0.639, 0.796, 0.600),
            status_warning: Color::from_rgb(0.922, 0.796, 0.545),
            status_error: Color::from_rgb(0.749, 0.380, 0.416),
            status_stopped: Color::from_rgb(0.420, 0.467, 0.533),
        },
        ThemeVariant::TokyoNight => Palette {
            bg_primary: Color::from_rgb(0.071, 0.055, 0.118),
            bg_surface: Color::from_rgb(0.110, 0.090, 0.176),
            bg_elevated: Color::from_rgb(0.157, 0.129, 0.243),
            border_subtle: Color::from_rgb(0.251, 0.208, 0.369),
            text_primary: Color::from_rgb(0.902, 0.882, 0.961),
            text_muted: Color::from_rgb(0.639, 0.608, 0.741),
            accent_cyan: Color::from_rgb(0.988, 0.529, 0.188),
            accent_indigo: Color::from_rgb(0.973, 0.690, 0.349),
            status_running: Color::from_rgb(0.620, 0.808, 0.549),
            status_warning: Color::from_rgb(0.878, 0.686, 0.407),
            status_error: Color::from_rgb(0.965, 0.373, 0.435),
            status_stopped: Color::from_rgb(0.416, 0.376, 0.518),
        },
        ThemeVariant::HighContrastLight => Palette {
            bg_primary: Color::from_rgb(0.961, 0.969, 0.980),
            bg_surface: Color::from_rgb(1.0, 1.0, 1.0),
            bg_elevated: Color::from_rgb(0.910, 0.929, 0.953),
            border_subtle: Color::from_rgb(0.741, 0.769, 0.808),
            text_primary: Color::from_rgb(0.075, 0.094, 0.129),
            text_muted: Color::from_rgb(0.353, 0.396, 0.451),
            accent_cyan: Color::from_rgb(0.788, 0.306, 0.051),
            accent_indigo: Color::from_rgb(0.698, 0.408, 0.110),
            status_running: Color::from_rgb(0.043, 0.494, 0.278),
            status_warning: Color::from_rgb(0.545, 0.376, 0.000),
            status_error: Color::from_rgb(0.698, 0.110, 0.110),
            status_stopped: Color::from_rgb(0.373, 0.408, 0.451),
        },
        _ => dark,
    }
}

pub fn with_alpha(color: Color, alpha: f32) -> Color {
    Color::from_rgba(color.r, color.g, color.b, alpha)
}

pub fn dark_theme() -> Theme {
    let p = palette();
    Theme::custom(
        "DockForge".to_string(),
        iced::theme::Palette {
            background: p.bg_primary,
            text: p.text_primary,
            primary: p.accent_cyan,
            success: p.status_running,
            danger: p.status_error,
        },
    )
}

// ---------------------------------------------------------------------------
// Surfaces
// ---------------------------------------------------------------------------

/// The canonical flat card: solid surface, hairline border, no shadow.
pub fn surface_card(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(p.bg_surface.into()),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(p.text_primary),
    }
}

/// A slightly lighter card used for nested panels and inputs.
pub fn elevated_card(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(p.bg_elevated.into()),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(p.text_primary),
    }
}

/// Recessed panel for logs, terminals and code blocks.
pub fn inset_panel(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(p.bg_primary.into()),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(p.text_primary),
    }
}

/// Toolbar strip that groups filters and search controls.
pub fn toolbar_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(p.bg_surface.into()),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(p.text_primary),
    }
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    let p = palette();
    container::Style {
        background: Some(p.bg_surface.into()),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 0.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(p.text_primary),
    }
}

/// Small tinted capsule for statuses and labels.
pub fn badge_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(with_alpha(color, 0.14).into()),
        border: Border {
            color: with_alpha(color, 0.42),
            width: 1.0,
            radius: 20.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(color),
    }
}

/// Borderless tinted chip used inside toolbars and metadata rows.
pub fn chip_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(with_alpha(color, 0.10).into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(color),
    }
}

/// A thin vertical accent strip used for active navigation rows.
pub fn accent_line(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(color.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 2.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(color),
    }
}

pub fn divider_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(palette().border_subtle.into()),
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

pub fn nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let p = palette();
        let (bg, foreground) = match status {
            button::Status::Hovered => (
                if active {
                    with_alpha(p.accent_cyan, 0.18)
                } else {
                    with_alpha(p.text_primary, 0.06)
                },
                p.text_primary,
            ),
            button::Status::Pressed => (with_alpha(p.text_primary, 0.10), p.text_primary),
            button::Status::Disabled => (Color::TRANSPARENT, p.status_stopped),
            _ if active => (with_alpha(p.accent_cyan, 0.14), p.accent_cyan),
            _ => (Color::TRANSPARENT, p.text_muted),
        };

        button::Style {
            background: Some(bg.into()),
            text_color: foreground,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 9.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

pub fn primary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let bg = match status {
        button::Status::Hovered => mix(p.accent_cyan, Color::WHITE, 0.10),
        button::Status::Pressed => mix(p.accent_cyan, Color::BLACK, 0.14),
        button::Status::Disabled => with_alpha(p.accent_cyan, 0.30),
        _ => p.accent_cyan,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: if matches!(status, button::Status::Disabled) {
            with_alpha(contrast_text(bg), 0.7)
        } else {
            contrast_text(bg)
        },
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 9.0.into(),
        },
        shadow: Shadow::default(),
    }
}

pub fn secondary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let bg = match status {
        button::Status::Hovered => p.bg_elevated,
        button::Status::Pressed => mix(p.bg_surface, p.bg_elevated, 0.70),
        button::Status::Disabled => p.bg_primary,
        _ => p.bg_surface,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: if matches!(status, button::Status::Disabled) {
            p.status_stopped
        } else {
            p.text_primary
        },
        border: Border {
            color: if matches!(status, button::Status::Disabled) {
                with_alpha(p.border_subtle, 0.5)
            } else {
                p.border_subtle
            },
            width: 1.0,
            radius: 9.0.into(),
        },
        shadow: Shadow::default(),
    }
}

pub fn ghost_button(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let bg = match status {
        button::Status::Hovered => with_alpha(p.text_primary, 0.06),
        button::Status::Pressed => with_alpha(p.text_primary, 0.10),
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: if matches!(status, button::Status::Disabled) {
            p.status_stopped
        } else {
            p.text_muted
        },
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 9.0.into(),
        },
        shadow: Shadow::default(),
    }
}

pub fn danger_button(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let bg = match status {
        button::Status::Hovered => with_alpha(p.status_error, 0.20),
        button::Status::Pressed => with_alpha(p.status_error, 0.28),
        button::Status::Disabled => with_alpha(p.status_error, 0.06),
        _ => with_alpha(p.status_error, 0.12),
    };
    button::Style {
        background: Some(bg.into()),
        text_color: if matches!(status, button::Status::Disabled) {
            with_alpha(p.status_error, 0.5)
        } else {
            p.status_error
        },
        border: Border {
            color: with_alpha(p.status_error, 0.42),
            width: 1.0,
            radius: 9.0.into(),
        },
        shadow: Shadow::default(),
    }
}

pub fn success_button(_theme: &Theme, status: button::Status) -> button::Style {
    let p = palette();
    let bg = match status {
        button::Status::Hovered => mix(p.status_running, Color::WHITE, 0.10),
        button::Status::Pressed => mix(p.status_running, Color::BLACK, 0.12),
        button::Status::Disabled => with_alpha(p.status_running, 0.30),
        _ => p.status_running,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: contrast_text(bg),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 9.0.into(),
        },
        shadow: Shadow::default(),
    }
}

fn mix(a: Color, b: Color, amount: f32) -> Color {
    Color::from_rgba(
        a.r + (b.r - a.r) * amount,
        a.g + (b.g - a.g) * amount,
        a.b + (b.b - a.b) * amount,
        1.0,
    )
}

pub fn contrast_text(background: Color) -> Color {
    let luminance = 0.2126 * background.r + 0.7152 * background.g + 0.0722 * background.b;
    if luminance > 0.52 {
        Color::from_rgb(0.05, 0.07, 0.10)
    } else {
        Color::WHITE
    }
}

// ---------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------

pub fn dark_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let p = palette();
    let (border_color, width) = match status {
        text_input::Status::Focused => (p.accent_cyan, 1.5),
        text_input::Status::Hovered => (p.text_muted, 1.0),
        text_input::Status::Disabled => (with_alpha(p.border_subtle, 0.5), 1.0),
        _ => (p.border_subtle, 1.0),
    };
    text_input::Style {
        background: p.bg_primary.into(),
        border: Border {
            color: border_color,
            width,
            radius: 8.0.into(),
        },
        icon: p.text_muted,
        placeholder: p.text_muted,
        value: p.text_primary,
        selection: with_alpha(p.accent_cyan, 0.35),
    }
}
