use std::f32::consts::FRAC_PI_2;

use iced::gradient::Linear;
use iced::overlay::menu;
use iced::theme::Palette;
use iced::widget::{
    button, checkbox, container, pick_list, progress_bar, scrollable, slider, text_input,
};
use iced::{color, Background, Border, Color, Gradient, Radians, Shadow, Theme, Vector};

// ── Paleta Cinema Studio Violet & Sunset ─────────────────────────────────────

pub const BG_TOP: Color = color!(0x0a0814);
pub const BG_BOTTOM: Color = color!(0x16102b);

pub const CARD_BG: Color = Color {
    r: 0.098,
    g: 0.075,
    b: 0.173,
    a: 0.80,
};
pub const CARD_BG_ELEVATED: Color = Color {
    r: 0.133,
    g: 0.102,
    b: 0.231,
    a: 0.88,
};
pub const CARD_BORDER: Color = Color {
    r: 0.655,
    g: 0.545,
    b: 0.980,
    a: 0.17,
};

pub const VIOLET: Color = color!(0x8b5cf6);
pub const VIOLET_LIGHT: Color = color!(0xa78bfa);
pub const MAGENTA: Color = color!(0xec4899);
pub const ROSE: Color = color!(0xf43f5e);
pub const CYAN: Color = color!(0x22d3ee);
pub const DISCORD: Color = color!(0x5865f2);
pub const WHATSAPP: Color = color!(0x25d366);
pub const AMBER: Color = color!(0xf59e0b);
pub const EMERALD: Color = color!(0x10b981);

pub const TEXT_PRIMARY: Color = color!(0xf8fafc);
pub const TEXT_SECONDARY: Color = color!(0xc4b5fd);
pub const TEXT_MUTED: Color = color!(0x94a3b8);
pub const TEXT_DIM: Color = color!(0x64748b);

pub const INPUT_BG: Color = Color {
    r: 0.055,
    g: 0.043,
    b: 0.102,
    a: 0.92,
};

pub fn studio_theme() -> Theme {
    Theme::custom(
        "Cinema Studio Violet & Sunset".to_string(),
        Palette {
            background: BG_TOP,
            text: TEXT_PRIMARY,
            primary: VIOLET,
            success: EMERALD,
            danger: ROSE,
        },
    )
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

pub fn linear_gradient(angle_rad: f32, start: Color, end: Color) -> Background {
    let grad = Linear::new(Radians(angle_rad))
        .add_stop(0.0, start)
        .add_stop(1.0, end);
    Background::Gradient(Gradient::Linear(grad))
}

pub fn linear_gradient_3(angle_rad: f32, a: Color, b: Color, c: Color) -> Background {
    let grad = Linear::new(Radians(angle_rad))
        .add_stop(0.0, a)
        .add_stop(0.52, b)
        .add_stop(1.0, c);
    Background::Gradient(Gradient::Linear(grad))
}

// ── Containers ───────────────────────────────────────────────────────────────

pub fn app_background(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(linear_gradient_3(
            0.55,
            BG_TOP,
            color!(0x100b21),
            BG_BOTTOM,
        )),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(CARD_BG)),
        border: Border {
            color: CARD_BORDER,
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.42,
            },
            offset: Vector::new(0.0, 8.0),
            blur_radius: 22.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn dock_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(linear_gradient(
            0.0,
            Color {
                r: 0.118,
                g: 0.086,
                b: 0.216,
                a: 0.94,
            },
            Color {
                r: 0.075,
                g: 0.055,
                b: 0.145,
                a: 0.96,
            },
        )),
        border: Border {
            color: with_alpha(VIOLET_LIGHT, 0.28),
            width: 1.0,
            radius: 16.0.into(),
        },
        shadow: Shadow {
            color: Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.55,
            },
            offset: Vector::new(0.0, 10.0),
            blur_radius: 28.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn warning_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(with_alpha(AMBER, 0.12))),
        border: Border {
            color: with_alpha(AMBER, 0.48),
            width: 1.2,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: with_alpha(AMBER, 0.14),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn dropzone_style(is_hovered: bool, has_media: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        if is_hovered {
            container::Style {
                background: Some(linear_gradient(
                    FRAC_PI_2,
                    with_alpha(VIOLET, 0.24),
                    with_alpha(CYAN, 0.20),
                )),
                border: Border {
                    color: CYAN,
                    width: 2.2,
                    radius: 16.0.into(),
                },
                shadow: Shadow {
                    color: with_alpha(CYAN, 0.42),
                    offset: Vector::new(0.0, 0.0),
                    blur_radius: 26.0,
                },
                text_color: Some(TEXT_PRIMARY),
            }
        } else if has_media {
            container::Style {
                background: Some(linear_gradient(
                    FRAC_PI_2,
                    with_alpha(CARD_BG_ELEVATED, 0.88),
                    with_alpha(CARD_BG, 0.84),
                )),
                border: Border {
                    color: with_alpha(CYAN, 0.30),
                    width: 1.0,
                    radius: 14.0.into(),
                },
                shadow: Shadow {
                    color: Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.38,
                    },
                    offset: Vector::new(0.0, 6.0),
                    blur_radius: 20.0,
                },
                text_color: Some(TEXT_PRIMARY),
            }
        } else {
            container::Style {
                background: Some(linear_gradient(
                    0.35,
                    with_alpha(VIOLET, 0.08),
                    with_alpha(MAGENTA, 0.05),
                )),
                border: Border {
                    color: with_alpha(VIOLET_LIGHT, 0.34),
                    width: 1.4,
                    radius: 16.0.into(),
                },
                shadow: Shadow {
                    color: with_alpha(VIOLET, 0.14),
                    offset: Vector::new(0.0, 6.0),
                    blur_radius: 22.0,
                },
                text_color: Some(TEXT_PRIMARY),
            }
        }
    }
}

pub fn badge_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(with_alpha(accent, 0.16))),
        border: Border {
            color: with_alpha(accent, 0.50),
            width: 1.0,
            radius: 999.0.into(),
        },
        text_color: Some(mix(accent, Color::WHITE, 0.45)),
        ..Default::default()
    }
}

pub fn inner_box_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(INPUT_BG)),
        border: Border {
            color: with_alpha(VIOLET_LIGHT, 0.14),
            width: 1.0,
            radius: 10.0.into(),
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn brand_icon_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(linear_gradient(0.75, VIOLET, MAGENTA)),
        border: Border {
            color: with_alpha(Color::WHITE, 0.28),
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: with_alpha(MAGENTA, 0.38),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        },
        text_color: Some(Color::WHITE),
    }
}

pub fn bitrate_segment_style(accent: Color, radius_left: f32, radius_right: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(accent)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: iced::border::Radius {
                top_left: radius_left,
                top_right: radius_right,
                bottom_right: radius_right,
                bottom_left: radius_left,
            },
        },
        ..Default::default()
    }
}

pub fn bitrate_video_gradient_style(full_width: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(linear_gradient(FRAC_PI_2, VIOLET, CYAN)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: iced::border::Radius {
                top_left: 5.0,
                top_right: if full_width { 5.0 } else { 0.0 },
                bottom_right: if full_width { 5.0 } else { 0.0 },
                bottom_left: 5.0,
            },
        },
        ..Default::default()
    }
}

// ── Buttons ──────────────────────────────────────────────────────────────────

pub fn primary_cta_button(_theme: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(linear_gradient(FRAC_PI_2, VIOLET, MAGENTA)),
            text_color: Color::WHITE,
            border: Border {
                color: with_alpha(Color::WHITE, 0.25),
                width: 1.0,
                radius: 12.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(MAGENTA, 0.42),
                offset: Vector::new(0.0, 5.0),
                blur_radius: 18.0,
            },
        },
        button::Status::Hovered => button::Style {
            background: Some(linear_gradient(
                FRAC_PI_2,
                mix(VIOLET, Color::WHITE, 0.14),
                mix(MAGENTA, Color::WHITE, 0.14),
            )),
            text_color: Color::WHITE,
            border: Border {
                color: with_alpha(Color::WHITE, 0.42),
                width: 1.0,
                radius: 12.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(MAGENTA, 0.62),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 24.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(linear_gradient(
                FRAC_PI_2,
                mix(VIOLET, Color::BLACK, 0.18),
                mix(MAGENTA, Color::BLACK, 0.18),
            )),
            text_color: with_alpha(Color::WHITE, 0.92),
            border: Border {
                color: with_alpha(Color::WHITE, 0.18),
                width: 1.0,
                radius: 12.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(VIOLET, 0.30),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 10.0,
            },
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(with_alpha(VIOLET, 0.22))),
            text_color: with_alpha(TEXT_MUTED, 0.65),
            border: Border {
                color: with_alpha(VIOLET_LIGHT, 0.15),
                width: 1.0,
                radius: 12.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn secondary_button(_theme: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(with_alpha(VIOLET_LIGHT, 0.12))),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: with_alpha(VIOLET_LIGHT, 0.32),
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(with_alpha(VIOLET_LIGHT, 0.22))),
            text_color: Color::WHITE,
            border: Border {
                color: VIOLET_LIGHT,
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(VIOLET, 0.28),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 12.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(with_alpha(VIOLET, 0.26))),
            text_color: Color::WHITE,
            border: Border {
                color: VIOLET,
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(with_alpha(TEXT_DIM, 0.12))),
            text_color: with_alpha(TEXT_MUTED, 0.55),
            border: Border {
                color: with_alpha(TEXT_DIM, 0.18),
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn accent_action_button(accent: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(with_alpha(accent, 0.18))),
            text_color: mix(accent, Color::WHITE, 0.45),
            border: Border {
                color: with_alpha(accent, 0.55),
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(with_alpha(accent, 0.30))),
            text_color: Color::WHITE,
            border: Border {
                color: accent,
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow {
                color: with_alpha(accent, 0.32),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 12.0,
            },
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(with_alpha(accent, 0.40))),
            text_color: Color::WHITE,
            border: Border {
                color: accent,
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(with_alpha(TEXT_DIM, 0.12))),
            text_color: with_alpha(TEXT_MUTED, 0.5),
            border: Border {
                color: with_alpha(TEXT_DIM, 0.18),
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn chip_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(if active {
                with_alpha(CYAN, 0.20)
            } else {
                with_alpha(Color::WHITE, 0.05)
            })),
            text_color: if active { CYAN } else { TEXT_MUTED },
            border: Border {
                color: if active {
                    with_alpha(CYAN, 0.65)
                } else {
                    with_alpha(VIOLET_LIGHT, 0.18)
                },
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(if active {
                with_alpha(CYAN, 0.28)
            } else {
                with_alpha(VIOLET_LIGHT, 0.15)
            })),
            text_color: Color::WHITE,
            border: Border {
                color: if active {
                    CYAN
                } else {
                    with_alpha(VIOLET_LIGHT, 0.50)
                },
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(with_alpha(VIOLET, 0.28))),
            text_color: Color::WHITE,
            border: Border {
                color: VIOLET_LIGHT,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(with_alpha(Color::WHITE, 0.02))),
            text_color: with_alpha(TEXT_DIM, 0.6),
            border: Border {
                color: with_alpha(TEXT_DIM, 0.14),
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn preset_card_button(
    accent: Color,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        if selected {
            match status {
                button::Status::Hovered => button::Style {
                    background: Some(linear_gradient(
                        0.7,
                        with_alpha(accent, 0.28),
                        with_alpha(CARD_BG_ELEVATED, 0.94),
                    )),
                    text_color: Color::WHITE,
                    border: Border {
                        color: mix(accent, Color::WHITE, 0.22),
                        width: 1.8,
                        radius: 12.0.into(),
                    },
                    shadow: Shadow {
                        color: with_alpha(accent, 0.42),
                        offset: Vector::new(0.0, 4.0),
                        blur_radius: 16.0,
                    },
                },
                _ => button::Style {
                    background: Some(linear_gradient(
                        0.7,
                        with_alpha(accent, 0.22),
                        with_alpha(CARD_BG_ELEVATED, 0.92),
                    )),
                    text_color: Color::WHITE,
                    border: Border {
                        color: accent,
                        width: 1.6,
                        radius: 12.0.into(),
                    },
                    shadow: Shadow {
                        color: with_alpha(accent, 0.30),
                        offset: Vector::new(0.0, 4.0),
                        blur_radius: 14.0,
                    },
                },
            }
        } else {
            match status {
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(with_alpha(accent, 0.11))),
                    text_color: TEXT_PRIMARY,
                    border: Border {
                        color: with_alpha(accent, 0.55),
                        width: 1.1,
                        radius: 12.0.into(),
                    },
                    shadow: Shadow {
                        color: with_alpha(accent, 0.16),
                        offset: Vector::new(0.0, 3.0),
                        blur_radius: 10.0,
                    },
                },
                button::Status::Pressed => button::Style {
                    background: Some(Background::Color(with_alpha(accent, 0.18))),
                    text_color: Color::WHITE,
                    border: Border {
                        color: accent,
                        width: 1.2,
                        radius: 12.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Disabled => button::Style {
                    background: Some(Background::Color(with_alpha(CARD_BG, 0.5))),
                    text_color: with_alpha(TEXT_DIM, 0.6),
                    border: Border {
                        color: with_alpha(CARD_BORDER, 0.1),
                        width: 1.0,
                        radius: 12.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Active => button::Style {
                    background: Some(Background::Color(Color {
                        r: 0.082,
                        g: 0.063,
                        b: 0.149,
                        a: 0.72,
                    })),
                    text_color: TEXT_PRIMARY,
                    border: Border {
                        color: with_alpha(VIOLET_LIGHT, 0.16),
                        width: 1.0,
                        radius: 12.0.into(),
                    },
                    shadow: Shadow::default(),
                },
            }
        }
    }
}

// ── Inputs, Pick List, Checkbox, Slider, Progress Bar, Scrollable ────────────

pub fn text_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Active => with_alpha(VIOLET_LIGHT, 0.24),
        text_input::Status::Hovered => with_alpha(VIOLET_LIGHT, 0.48),
        text_input::Status::Focused => CYAN,
        text_input::Status::Disabled => with_alpha(TEXT_DIM, 0.16),
    };
    text_input::Style {
        background: Background::Color(INPUT_BG),
        border: Border {
            color: border_color,
            width: if matches!(status, text_input::Status::Focused) {
                1.4
            } else {
                1.0
            },
            radius: 9.0.into(),
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_DIM,
        value: TEXT_PRIMARY,
        selection: with_alpha(VIOLET, 0.45),
    }
}

pub fn pick_list_style(_theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let border_color = match status {
        pick_list::Status::Active => with_alpha(VIOLET_LIGHT, 0.28),
        pick_list::Status::Hovered => with_alpha(CYAN, 0.65),
        pick_list::Status::Opened => CYAN,
    };
    pick_list::Style {
        text_color: TEXT_PRIMARY,
        placeholder_color: TEXT_DIM,
        handle_color: VIOLET_LIGHT,
        background: Background::Color(INPUT_BG),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 9.0.into(),
        },
    }
}

pub fn pick_list_menu_style(_theme: &Theme) -> menu::Style {
    menu::Style {
        background: Background::Color(color!(0x140e28)),
        border: Border {
            color: with_alpha(VIOLET_LIGHT, 0.35),
            width: 1.0,
            radius: 10.0.into(),
        },
        text_color: TEXT_PRIMARY,
        selected_text_color: Color::WHITE,
        selected_background: linear_gradient(FRAC_PI_2, with_alpha(VIOLET, 0.72), with_alpha(MAGENTA, 0.55)),
    }
}

pub fn checkbox_style(_theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    match status {
        checkbox::Status::Active { is_checked } | checkbox::Status::Hovered { is_checked } => {
            let hovered = matches!(status, checkbox::Status::Hovered { .. });
            checkbox::Style {
                background: if is_checked {
                    linear_gradient(0.7, VIOLET, MAGENTA)
                } else {
                    Background::Color(INPUT_BG)
                },
                icon_color: Color::WHITE,
                border: Border {
                    color: if is_checked {
                        VIOLET_LIGHT
                    } else if hovered {
                        CYAN
                    } else {
                        with_alpha(VIOLET_LIGHT, 0.35)
                    },
                    width: 1.3,
                    radius: 5.0.into(),
                },
                text_color: Some(if hovered { Color::WHITE } else { TEXT_PRIMARY }),
            }
        }
        checkbox::Status::Disabled { is_checked } => checkbox::Style {
            background: Background::Color(if is_checked {
                with_alpha(VIOLET, 0.3)
            } else {
                with_alpha(INPUT_BG, 0.5)
            }),
            icon_color: with_alpha(Color::WHITE, 0.5),
            border: Border {
                color: with_alpha(TEXT_DIM, 0.25),
                width: 1.0,
                radius: 5.0.into(),
            },
            text_color: Some(TEXT_DIM),
        },
    }
}

pub fn slider_style(accent: Color) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |_theme: &Theme, status: slider::Status| {
        let is_active = matches!(status, slider::Status::Hovered | slider::Status::Dragged);
        slider::Style {
            rail: slider::Rail {
                backgrounds: (
                    linear_gradient(FRAC_PI_2, VIOLET, accent),
                    Background::Color(with_alpha(Color::WHITE, 0.12)),
                ),
                width: 5.0,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 999.0.into(),
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle {
                    radius: if is_active { 8.5 } else { 7.0 },
                },
                background: Background::Color(if is_active {
                    Color::WHITE
                } else {
                    mix(accent, Color::WHITE, 0.3)
                }),
                border_width: 2.2,
                border_color: accent,
            },
        }
    }
}

pub fn progress_bar_style(_theme: &Theme) -> progress_bar::Style {
    progress_bar::Style {
        background: Background::Color(with_alpha(Color::WHITE, 0.09)),
        bar: linear_gradient_3(FRAC_PI_2, VIOLET, MAGENTA, CYAN),
        border: Border {
            color: with_alpha(VIOLET_LIGHT, 0.18),
            width: 1.0,
            radius: 999.0.into(),
        },
    }
}

pub fn scrollable_style(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let scroller_color = match status {
        scrollable::Status::Active => with_alpha(VIOLET_LIGHT, 0.25),
        scrollable::Status::Hovered { .. } => with_alpha(VIOLET_LIGHT, 0.45),
        scrollable::Status::Dragged { .. } => CYAN,
    };
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            color: scroller_color,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 999.0.into(),
            },
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
    }
}
