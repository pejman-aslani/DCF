use iced::widget::{button, container, text_input};
use iced::{Border, Color, Shadow, Theme, Vector};
use crate::config::ThemeVariant;
use std::sync::atomic::{AtomicU8,Ordering};

#[derive(Debug,Clone,Copy)] pub struct Palette {pub bg_primary:Color,pub bg_surface:Color,pub bg_elevated:Color,pub border_subtle:Color,pub text_primary:Color,pub text_muted:Color,pub accent_cyan:Color,pub accent_indigo:Color,pub status_running:Color,pub status_warning:Color,pub status_error:Color,pub status_stopped:Color}
static VARIANT:AtomicU8=AtomicU8::new(0);
pub fn set_variant(value:ThemeVariant){VARIANT.store(value as u8,Ordering::Relaxed);}
pub fn palette()->Palette {
    let dark=Palette{bg_primary:Color::from_rgb(0.051,0.067,0.090),bg_surface:Color::from_rgb(0.086,0.106,0.133),bg_elevated:Color::from_rgb(0.122,0.161,0.216),border_subtle:Color::from_rgb(0.188,0.212,0.239),text_primary:Color::from_rgb(0.941,0.965,0.988),text_muted:Color::from_rgb(0.545,0.580,0.620),accent_cyan:Color::from_rgb(0.98,0.48,0.16),accent_indigo:Color::from_rgb(0.95,0.63,0.30),status_running:Color::from_rgb(0.204,0.827,0.600),status_warning:Color::from_rgb(0.984,0.749,0.141),status_error:Color::from_rgb(0.973,0.443,0.443),status_stopped:Color::from_rgb(0.420,0.447,0.502)};
    match VARIANT.load(Ordering::Relaxed){
        1=>Palette{bg_primary:Color::from_rgb(0.18,0.20,0.25),bg_surface:Color::from_rgb(0.22,0.25,0.31),bg_elevated:Color::from_rgb(0.27,0.31,0.38),border_subtle:Color::from_rgb(0.35,0.40,0.47),text_primary:Color::from_rgb(0.90,0.92,0.94),text_muted:Color::from_rgb(0.65,0.70,0.75),accent_cyan:Color::from_rgb(0.98,0.55,0.22),accent_indigo:Color::from_rgb(0.96,0.68,0.36),..dark},
        2=>Palette{bg_primary:Color::from_rgb(0.09,0.07,0.16),bg_surface:Color::from_rgb(0.13,0.10,0.21),bg_elevated:Color::from_rgb(0.19,0.15,0.29),border_subtle:Color::from_rgb(0.29,0.23,0.40),text_primary:Color::from_rgb(0.91,0.89,0.96),text_muted:Color::from_rgb(0.64,0.61,0.74),accent_cyan:Color::from_rgb(0.99,0.53,0.19),accent_indigo:Color::from_rgb(0.97,0.69,0.35),..dark},
        3=>Palette{bg_primary:Color::from_rgb(0.97,0.97,0.98),bg_surface:Color::from_rgb(1.0,1.0,1.0),bg_elevated:Color::from_rgb(0.90,0.92,0.95),border_subtle:Color::from_rgb(0.72,0.75,0.79),text_primary:Color::from_rgb(0.10,0.12,0.15),text_muted:Color::from_rgb(0.32,0.36,0.40),accent_cyan:Color::from_rgb(0.78,0.29,0.04),accent_indigo:Color::from_rgb(0.70,0.34,0.08),status_running:Color::from_rgb(0.05,0.42,0.25),status_warning:Color::from_rgb(0.55,0.36,0.00),status_error:Color::from_rgb(0.65,0.10,0.10),status_stopped:Color::from_rgb(0.35,0.37,0.40)},
        _=>dark,
    }
}

pub fn dark_theme() -> Theme {
    let p=palette();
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

pub fn surface_card(_theme: &Theme) -> container::Style {
    let p=palette();
    container::Style {
        background: Some(p.bg_surface.into()),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 12.0,
        },
        text_color: Some(p.text_primary),
    }
}

pub fn elevated_card(_theme: &Theme) -> container::Style {
    let p=palette();
    container::Style {
        background: Some(p.bg_elevated.into()),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 8.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(p.text_primary),
    }
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    let p=palette();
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

pub fn badge_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Color::from_rgba(color.r, color.g, color.b, 0.15).into()),
        border: Border {
            color: Color::from_rgba(color.r, color.g, color.b, 0.45),
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(color),
    }
}

pub fn nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let p=palette();
        let (bg, foreground) = match status {
            button::Status::Hovered => (mix(p.bg_elevated,p.text_muted,0.18),p.text_primary),
            button::Status::Pressed => (p.bg_elevated,p.text_primary),
            _ if active => (p.bg_elevated,p.text_primary),
            _ => (Color::TRANSPARENT,p.text_primary),
        };

        button::Style {
            background: Some(bg.into()),
            text_color: foreground,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

pub fn primary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let p=palette();
    let bg = match status {
        button::Status::Hovered => mix(p.accent_cyan,Color::WHITE,0.10),
        button::Status::Pressed => mix(p.accent_cyan,Color::BLACK,0.14),
        _ => p.accent_cyan,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: contrast_text(bg),
        border: Border {
            color: mix(bg,Color::BLACK,0.18),
            width: 1.0,
            radius: 8.0.into(),
        },
        shadow: Shadow::default(),
    }
}

pub fn secondary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let p=palette();
    let bg = match status {
        button::Status::Hovered => p.bg_elevated,
        button::Status::Pressed => mix(p.bg_surface,p.bg_elevated,0.70),
        button::Status::Disabled => p.bg_primary,
        button::Status::Active => p.bg_surface,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: p.text_primary,
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: 8.0.into(),
        },
        shadow: Shadow::default(),
    }
}

pub fn danger_button(_theme: &Theme, status: button::Status) -> button::Style {
    let p=palette();
    let bg = match status {
        button::Status::Hovered => mix(p.status_error,Color::WHITE,0.10),
        button::Status::Pressed => mix(p.status_error,Color::BLACK,0.12),
        button::Status::Active => p.status_error,
        button::Status::Disabled => mix(p.bg_surface,p.status_error,0.28),
    };
    button::Style {
        background: Some(bg.into()),
        text_color: contrast_text(bg),
        border: Border {
            color: p.status_error,
            width: 1.4,
            radius: 8.0.into(),
        },
        shadow: Shadow::default(),
    }
}

fn mix(a:Color,b:Color,amount:f32)->Color {Color::from_rgba(a.r+(b.r-a.r)*amount,a.g+(b.g-a.g)*amount,a.b+(b.b-a.b)*amount,1.0)}
fn contrast_text(background:Color)->Color{let luminance=0.2126*background.r+0.7152*background.g+0.0722*background.b;if luminance>0.52{Color::from_rgb(0.05,0.07,0.10)}else{Color::WHITE}}

pub fn dark_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let p=palette();
    let border_color = match status {
        text_input::Status::Focused => p.accent_cyan,
        text_input::Status::Hovered => p.text_muted,
        _ => p.border_subtle,
    };
    text_input::Style {
        background: p.bg_primary.into(),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 8.0.into(),
        },
        icon: p.text_muted,
        placeholder: p.text_muted,
        value: p.text_primary,
        selection: Color::from_rgba(p.accent_cyan.r, p.accent_cyan.g, p.accent_cyan.b, 0.35),
    }
}
