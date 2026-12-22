use std::f32::consts::FRAC_PI_2;

use iced::gradient::Linear;
use iced::overlay::menu;
use iced::theme::Palette;
use iced::widget::{
    button, checkbox, container, pick_list, progress_bar, scrollable, slider, text_input,
};
use iced::{color, Background, Border, Color, Gradient, Radians, Shadow, Theme};

// ── Paleta Minimalista Negro / Blanco / Gris ─────────────────────────────────

pub const BG_BASE: Color = color!(0x08080a);
pub const STAGE_BG: Color = color!(0x000000);
pub const CARD_BG: Color = color!(0x121215);
pub const CARD_BG_ELEVATED: Color = color!(0x1b1b20);
pub const BORDER_HAIRLINE: Color = color!(0x27272c);
pub const BORDER_STRONG: Color = color!(0x3f3f46);

pub const CTA_BG: Color = color!(0xfafafa);
pub const CTA_TEXT: Color = color!(0x09090b);
pub const SILVER: Color = color!(0xe4e4e7);

pub const TEXT_PRIMARY: Color = color!(0xfafafa);
pub const TEXT_SECONDARY: Color = color!(0xd4d4d8);
pub const TEXT_MUTED: Color = color!(0xa1a1aa);
pub const TEXT_DIM: Color = color!(0x71717a);

pub const INPUT_BG: Color = color!(0x0c0c0f);

// Acentos funcionales estrictos
pub const SUCCESS: Color = color!(0x22c55e);
pub const ERROR: Color = color!(0xef4444);

pub fn studio_theme() -> Theme {
    Theme::custom(
        "ClipCut Monochrome Studio".to_string(),
        Palette {
            background: BG_BASE,
            text: TEXT_PRIMARY,
            primary: CTA_BG,
            success: SUCCESS,
            danger: ERROR,
        },
    )
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn linear_gradient(angle_rad: f32, start: Color, end: Color) -> Background {
    let grad = Linear::new(Radians(angle_rad))
        .add_stop(0.0, start)
        .add_stop(1.0, end);
    Background::Gradient(Gradient::Linear(grad))
}

// ── Containers ───────────────────────────────────────────────────────────────

pub fn app_background(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_BASE)),
        text_color: Some(TEXT_PRIMARY),
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(CARD_BG)),
        border: Border {
            color: BORDER_HAIRLINE,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn stage_style(is_hovered: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(if is_hovered {
            color!(0x141418)
        } else {
            STAGE_BG
        })),
        border: Border {
            color: if is_hovered {
                CTA_BG
            } else {
                BORDER_HAIRLINE
            },
            width: if is_hovered { 1.6 } else { 1.0 },
            radius: 12.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn dock_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(CARD_BG_ELEVATED)),
        border: Border {
            color: BORDER_STRONG,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn notice_box_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(INPUT_BG)),
        border: Border {
            color: BORDER_HAIRLINE,
            width: 1.0,
            radius: 8.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_SECONDARY),
    }
}

pub fn warning_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(with_alpha(ERROR, 0.10))),
        border: Border {
            color: with_alpha(ERROR, 0.55),
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn inner_box_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(INPUT_BG)),
        border: Border {
            color: BORDER_HAIRLINE,
            width: 1.0,
            radius: 8.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn badge_neutral_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(CARD_BG_ELEVATED)),
        border: Border {
            color: BORDER_HAIRLINE,
            width: 1.0,
            radius: 6.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(TEXT_SECONDARY),
    }
}

pub fn badge_accent_style(accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(with_alpha(accent, 0.12))),
        border: Border {
            color: with_alpha(accent, 0.48),
            width: 1.0,
            radius: 6.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(accent),
    }
}

pub fn badge_inverted_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(CTA_BG)),
        border: Border {
            color: CTA_BG,
            width: 1.0,
            radius: 6.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(CTA_TEXT),
    }
}

pub fn brand_icon_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(CTA_BG)),
        border: Border {
            color: CTA_BG,
            width: 1.0,
            radius: 9.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(CTA_TEXT),
    }
}

pub fn bitrate_video_bar_style(full_width: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(linear_gradient(FRAC_PI_2, color!(0xd4d4d8), CTA_BG)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: iced::border::Radius {
                top_left: 4.0,
                top_right: if full_width { 4.0 } else { 0.0 },
                bottom_right: if full_width { 4.0 } else { 0.0 },
                bottom_left: 4.0,
            },
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

pub fn bitrate_audio_bar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color!(0x3f3f46))),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: iced::border::Radius {
                top_left: 0.0,
                top_right: 4.0,
                bottom_right: 4.0,
                bottom_left: 0.0,
            },
        },
        shadow: Shadow::default(),
        ..Default::default()
    }
}

// ── Buttons (con feedback táctil blanco/negro) ──────────────────────────────

pub fn primary_cta_button(_theme: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(CTA_BG)),
            text_color: CTA_TEXT,
            border: Border {
                color: CTA_BG,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(color!(0xe4e4e7))),
            text_color: CTA_TEXT,
            border: Border {
                color: Color::WHITE,
                width: 1.2,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(color!(0xa1a1aa))),
            text_color: CTA_TEXT,
            border: Border {
                color: color!(0xa1a1aa),
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(CARD_BG)),
            text_color: TEXT_DIM,
            border: Border {
                color: BORDER_HAIRLINE,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn secondary_button(_theme: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(CARD_BG_ELEVATED)),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: BORDER_HAIRLINE,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(color!(0x27272c))),
            text_color: Color::WHITE,
            border: Border {
                color: SILVER,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(CTA_BG)),
            text_color: CTA_TEXT,
            border: Border {
                color: CTA_BG,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(INPUT_BG)),
            text_color: TEXT_DIM,
            border: Border {
                color: BORDER_HAIRLINE,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn success_button(_theme: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(with_alpha(SUCCESS, 0.14))),
            text_color: SUCCESS,
            border: Border {
                color: with_alpha(SUCCESS, 0.55),
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(SUCCESS)),
            text_color: CTA_TEXT,
            border: Border {
                color: SUCCESS,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(color!(0x16a34a))),
            text_color: CTA_TEXT,
            border: Border {
                color: color!(0x16a34a),
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(INPUT_BG)),
            text_color: TEXT_DIM,
            border: Border {
                color: BORDER_HAIRLINE,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        },
    }
}

pub fn chip_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        if active {
            match status {
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(Color::WHITE)),
                    text_color: CTA_TEXT,
                    border: Border {
                        color: Color::WHITE,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Pressed => button::Style {
                    background: Some(Background::Color(color!(0xd4d4d8))),
                    text_color: CTA_TEXT,
                    border: Border {
                        color: color!(0xd4d4d8),
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Disabled => button::Style {
                    background: Some(Background::Color(BORDER_HAIRLINE)),
                    text_color: TEXT_DIM,
                    border: Border {
                        color: BORDER_HAIRLINE,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Active => button::Style {
                    background: Some(Background::Color(CTA_BG)),
                    text_color: CTA_TEXT,
                    border: Border {
                        color: CTA_BG,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
            }
        } else {
            match status {
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(CARD_BG_ELEVATED)),
                    text_color: Color::WHITE,
                    border: Border {
                        color: SILVER,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Pressed => button::Style {
                    background: Some(Background::Color(CTA_BG)),
                    text_color: CTA_TEXT,
                    border: Border {
                        color: CTA_BG,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Disabled => button::Style {
                    background: Some(Background::Color(INPUT_BG)),
                    text_color: TEXT_DIM,
                    border: Border {
                        color: color!(0x1f1f24),
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Active => button::Style {
                    background: Some(Background::Color(INPUT_BG)),
                    text_color: TEXT_MUTED,
                    border: Border {
                        color: BORDER_HAIRLINE,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    shadow: Shadow::default(),
                },
            }
        }
    }
}

pub fn preset_card_button(
    selected: bool,
    is_whatsapp: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let active_border = if is_whatsapp { SUCCESS } else { CTA_BG };
        if selected {
            match status {
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(color!(0x222228))),
                    text_color: Color::WHITE,
                    border: Border {
                        color: if is_whatsapp { SUCCESS } else { Color::WHITE },
                        width: 1.4,
                        radius: 9.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                _ => button::Style {
                    background: Some(Background::Color(CARD_BG_ELEVATED)),
                    text_color: Color::WHITE,
                    border: Border {
                        color: active_border,
                        width: 1.3,
                        radius: 9.0.into(),
                    },
                    shadow: Shadow::default(),
                },
            }
        } else {
            match status {
                button::Status::Hovered => button::Style {
                    background: Some(Background::Color(color!(0x18181d))),
                    text_color: Color::WHITE,
                    border: Border {
                        color: if is_whatsapp {
                            with_alpha(SUCCESS, 0.65)
                        } else {
                            SILVER
                        },
                        width: 1.0,
                        radius: 9.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Pressed => button::Style {
                    background: Some(Background::Color(CARD_BG_ELEVATED)),
                    text_color: Color::WHITE,
                    border: Border {
                        color: active_border,
                        width: 1.2,
                        radius: 9.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Disabled => button::Style {
                    background: Some(Background::Color(INPUT_BG)),
                    text_color: TEXT_DIM,
                    border: Border {
                        color: color!(0x1f1f24),
                        width: 1.0,
                        radius: 9.0.into(),
                    },
                    shadow: Shadow::default(),
                },
                button::Status::Active => button::Style {
                    background: Some(Background::Color(INPUT_BG)),
                    text_color: TEXT_PRIMARY,
                    border: Border {
                        color: BORDER_HAIRLINE,
                        width: 1.0,
                        radius: 9.0.into(),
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
        text_input::Status::Active => BORDER_HAIRLINE,
        text_input::Status::Hovered => BORDER_STRONG,
        text_input::Status::Focused => CTA_BG,
        text_input::Status::Disabled => color!(0x1f1f24),
    };
    text_input::Style {
        background: Background::Color(INPUT_BG),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 7.0.into(),
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_DIM,
        value: TEXT_PRIMARY,
        selection: with_alpha(CTA_BG, 0.28),
    }
}

pub fn pick_list_style(_theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let border_color = match status {
        pick_list::Status::Active => BORDER_HAIRLINE,
        pick_list::Status::Hovered => SILVER,
        pick_list::Status::Opened => CTA_BG,
    };
    pick_list::Style {
        text_color: TEXT_PRIMARY,
        placeholder_color: TEXT_DIM,
        handle_color: SILVER,
        background: Background::Color(INPUT_BG),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 7.0.into(),
        },
    }
}

pub fn pick_list_menu_style(_theme: &Theme) -> menu::Style {
    menu::Style {
        background: Background::Color(CARD_BG_ELEVATED),
        border: Border {
            color: BORDER_STRONG,
            width: 1.0,
            radius: 8.0.into(),
        },
        text_color: TEXT_PRIMARY,
        selected_text_color: CTA_TEXT,
        selected_background: Background::Color(CTA_BG),
    }
}

pub fn checkbox_style(_theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    match status {
        checkbox::Status::Active { is_checked } | checkbox::Status::Hovered { is_checked } => {
            let hovered = matches!(status, checkbox::Status::Hovered { .. });
            checkbox::Style {
                background: if is_checked {
                    Background::Color(CTA_BG)
                } else {
                    Background::Color(INPUT_BG)
                },
                icon_color: CTA_TEXT,
                border: Border {
                    color: if is_checked || hovered {
                        CTA_BG
                    } else {
                        BORDER_STRONG
                    },
                    width: 1.2,
                    radius: 4.0.into(),
                },
                text_color: Some(if hovered || is_checked {
                    TEXT_PRIMARY
                } else {
                    TEXT_SECONDARY
                }),
            }
        }
        checkbox::Status::Disabled { is_checked } => checkbox::Style {
            background: Background::Color(if is_checked {
                BORDER_STRONG
            } else {
                INPUT_BG
            }),
            icon_color: TEXT_DIM,
            border: Border {
                color: BORDER_HAIRLINE,
                width: 1.0,
                radius: 4.0.into(),
            },
            text_color: Some(TEXT_DIM),
        },
    }
}

pub fn slider_style(_theme: &Theme, status: slider::Status) -> slider::Style {
    let is_active = matches!(status, slider::Status::Hovered | slider::Status::Dragged);
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(if is_active { Color::WHITE } else { SILVER }),
                Background::Color(BORDER_HAIRLINE),
            ),
            width: 4.0,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 2.0.into(),
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle {
                radius: if is_active { 7.5 } else { 6.0 },
            },
            background: Background::Color(CTA_BG),
            border_width: 1.5,
            border_color: BG_BASE,
        },
    }
}

pub fn progress_bar_style(is_done: bool) -> impl Fn(&Theme) -> progress_bar::Style {
    move |_theme: &Theme| progress_bar::Style {
        background: Background::Color(INPUT_BG),
        bar: Background::Color(if is_done { SUCCESS } else { CTA_BG }),
        border: Border {
            color: BORDER_HAIRLINE,
            width: 1.0,
            radius: 3.0.into(),
        },
    }
}

pub fn scrollable_style(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let scroller_color = match status {
        scrollable::Status::Active => color!(0x2e2e35),
        scrollable::Status::Hovered { .. } => color!(0x52525b),
        scrollable::Status::Dragged { .. } => SILVER,
    };
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            color: scroller_color,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 4.0.into(),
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
