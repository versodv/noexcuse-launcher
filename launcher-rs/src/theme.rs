use iced::gradient::Linear;
use iced::widget::{button, container, scrollable, text_input};
use iced::{Background, Border, Color, Gradient, Radians, Shadow, Theme, Vector};
use std::fs;
use std::path::Path;
use std::time::SystemTime;

/// Unified modern design language (Compact Pro + Vice Sunset geometry/hierarchy)
/// using the exact vibrant color palettes & gradients from NoExcuse Launcher + expanded palettes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePreset {
    pub id: &'static str,
    pub label: &'static str,
    /// Closest overlay theme ID written to theme_sync.ini for FG/SR [Home] menu
    pub overlay_id: &'static str,
    pub is_light: bool,
    pub bg_1: (u8, u8, u8),
    pub bg_2: (u8, u8, u8),
    pub bg_3: (u8, u8, u8),
    pub bg_sidebar: (u8, u8, u8),
    pub bg_surface: (u8, u8, u8),
    pub bg_elevated: (u8, u8, u8),
    pub border: (u8, u8, u8, u8),
    pub text_primary: (u8, u8, u8),
    pub text_muted: (u8, u8, u8),
    pub accent: (u8, u8, u8),
    pub accent_secondary: (u8, u8, u8),
    pub success: (u8, u8, u8),
    pub warning: (u8, u8, u8),
    pub danger: (u8, u8, u8),
}

pub const THEME_PRESETS: &[ThemePreset] = &[
    // --- Exact Original 8 Core Synced Themes (from ui/styles.css) ---
    ThemePreset {
        id: "vice",
        label: "Vice Sunset",
        overlay_id: "vice",
        is_light: false,
        bg_1: (18, 9, 31),
        bg_2: (34, 13, 54),
        bg_3: (11, 22, 44),
        bg_sidebar: (22, 11, 36),
        bg_surface: (28, 14, 44),
        bg_elevated: (54, 24, 78),
        border: (255, 110, 196, 60),
        text_primary: (252, 247, 255),
        text_muted: (200, 173, 214),
        accent: (255, 76, 166),
        accent_secondary: (52, 232, 255),
        success: (60, 230, 156),
        warning: (255, 184, 84),
        danger: (255, 92, 122),
    },
    ThemePreset {
        id: "fluent",
        label: "Fluent Glass",
        overlay_id: "fluent",
        is_light: false,
        bg_1: (16, 20, 28),
        bg_2: (23, 32, 46),
        bg_3: (13, 17, 24),
        bg_sidebar: (22, 27, 37),
        bg_surface: (28, 34, 46),
        bg_elevated: (44, 54, 72),
        border: (160, 190, 235, 46),
        text_primary: (243, 247, 252),
        text_muted: (176, 191, 214),
        accent: (82, 184, 255),
        accent_secondary: (108, 229, 232),
        success: (60, 230, 156),
        warning: (255, 184, 84),
        danger: (255, 92, 122),
    },
    ThemePreset {
        id: "tactical",
        label: "Tactical HUD",
        overlay_id: "tactical",
        is_light: false,
        bg_1: (12, 16, 18),
        bg_2: (19, 27, 31),
        bg_3: (10, 15, 14),
        bg_sidebar: (15, 22, 24),
        bg_surface: (20, 28, 31),
        bg_elevated: (32, 46, 49),
        border: (245, 180, 62, 58),
        text_primary: (244, 247, 245),
        text_muted: (166, 185, 180),
        accent: (245, 180, 62),
        accent_secondary: (56, 226, 152),
        success: (56, 226, 152),
        warning: (245, 180, 62),
        danger: (255, 92, 108),
    },
    ThemePreset {
        id: "minimal",
        label: "Minimal OLED",
        overlay_id: "minimal",
        is_light: false,
        bg_1: (0, 0, 0),
        bg_2: (7, 7, 12),
        bg_3: (0, 0, 0),
        bg_sidebar: (8, 8, 12),
        bg_surface: (14, 14, 20),
        bg_elevated: (28, 28, 40),
        border: (255, 255, 255, 32),
        text_primary: (255, 255, 255),
        text_muted: (168, 168, 190),
        accent: (168, 124, 255),
        accent_secondary: (56, 217, 255),
        success: (60, 230, 156),
        warning: (255, 184, 84),
        danger: (255, 92, 122),
    },
    ThemePreset {
        id: "compact",
        label: "Compact Pro",
        overlay_id: "compact",
        is_light: false,
        bg_1: (13, 16, 24),
        bg_2: (19, 24, 36),
        bg_3: (10, 13, 20),
        bg_sidebar: (15, 20, 30),
        bg_surface: (20, 26, 39),
        bg_elevated: (31, 41, 61),
        border: (96, 165, 250, 54),
        text_primary: (245, 248, 255),
        text_muted: (166, 182, 206),
        accent: (56, 189, 248),
        accent_secondary: (129, 140, 248),
        success: (52, 211, 153),
        warning: (251, 191, 36),
        danger: (255, 92, 122),
    },
    ThemePreset {
        id: "classic",
        label: "Classic",
        overlay_id: "classic",
        is_light: false,
        bg_1: (8, 12, 18),
        bg_2: (15, 23, 34),
        bg_3: (6, 10, 15),
        bg_sidebar: (10, 16, 24),
        bg_surface: (14, 22, 32),
        bg_elevated: (22, 36, 52),
        border: (34, 211, 238, 62),
        text_primary: (232, 247, 255),
        text_muted: (147, 181, 200),
        accent: (34, 211, 238),
        accent_secondary: (52, 211, 153),
        success: (52, 211, 153),
        warning: (251, 191, 36),
        danger: (255, 92, 122),
    },
    ThemePreset {
        id: "crimson",
        label: "Crimson",
        overlay_id: "crimson",
        is_light: false,
        bg_1: (18, 8, 10),
        bg_2: (36, 12, 19),
        bg_3: (15, 7, 8),
        bg_sidebar: (24, 10, 14),
        bg_surface: (32, 14, 20),
        bg_elevated: (56, 20, 30),
        border: (255, 76, 106, 62),
        text_primary: (255, 245, 246),
        text_muted: (212, 174, 182),
        accent: (255, 71, 105),
        accent_secondary: (255, 160, 82),
        success: (60, 230, 156),
        warning: (255, 209, 102),
        danger: (255, 71, 105),
    },
    ThemePreset {
        id: "light",
        label: "Minimal Light",
        overlay_id: "light",
        is_light: true,
        bg_1: (238, 242, 249),
        bg_2: (226, 232, 245),
        bg_3: (246, 248, 252),
        bg_sidebar: (235, 240, 249),
        bg_surface: (255, 255, 255),
        bg_elevated: (235, 240, 252),
        border: (30, 41, 72, 36),
        text_primary: (18, 24, 38),
        text_muted: (92, 104, 128),
        accent: (236, 56, 142),
        accent_secondary: (56, 148, 248),
        success: (24, 164, 104),
        warning: (212, 138, 22),
        danger: (220, 56, 72),
    },
    // --- Expanded Rich Palettes (Same Vibrant Gradient Architecture) ---
    ThemePreset {
        id: "aurora",
        label: "Aurora Violet",
        overlay_id: "aurora",
        is_light: false,
        bg_1: (13, 10, 28),
        bg_2: (26, 16, 52),
        bg_3: (9, 18, 36),
        bg_sidebar: (17, 13, 35),
        bg_surface: (24, 18, 48),
        bg_elevated: (38, 28, 72),
        border: (156, 108, 255, 60),
        text_primary: (246, 243, 255),
        text_muted: (172, 162, 210),
        accent: (156, 108, 255),
        accent_secondary: (56, 228, 232),
        success: (64, 224, 164),
        warning: (255, 192, 84),
        danger: (255, 92, 118),
    },
    ThemePreset {
        id: "emerald",
        label: "Emerald Carbon",
        overlay_id: "emerald",
        is_light: false,
        bg_1: (8, 16, 14),
        bg_2: (12, 30, 24),
        bg_3: (7, 14, 16),
        bg_sidebar: (11, 21, 18),
        bg_surface: (16, 30, 25),
        bg_elevated: (24, 46, 38),
        border: (16, 212, 148, 56),
        text_primary: (238, 252, 246),
        text_muted: (146, 182, 168),
        accent: (16, 212, 148),
        accent_secondary: (56, 226, 240),
        success: (52, 228, 146),
        warning: (246, 194, 72),
        danger: (244, 88, 96),
    },
    ThemePreset {
        id: "amber",
        label: "Amber Forge",
        overlay_id: "amber",
        is_light: false,
        bg_1: (18, 12, 9),
        bg_2: (34, 21, 13),
        bg_3: (15, 10, 9),
        bg_sidebar: (24, 16, 12),
        bg_surface: (33, 22, 16),
        bg_elevated: (52, 34, 24),
        border: (255, 164, 56, 58),
        text_primary: (254, 247, 238),
        text_muted: (196, 168, 144),
        accent: (255, 164, 56),
        accent_secondary: (255, 94, 110),
        success: (74, 216, 142),
        warning: (255, 196, 68),
        danger: (248, 86, 86),
    },
    ThemePreset {
        id: "sakura",
        label: "Sakura Dusk",
        overlay_id: "sakura",
        is_light: false,
        bg_1: (20, 10, 22),
        bg_2: (38, 16, 38),
        bg_3: (16, 12, 28),
        bg_sidebar: (26, 13, 28),
        bg_surface: (36, 18, 39),
        bg_elevated: (54, 28, 58),
        border: (255, 126, 182, 60),
        text_primary: (255, 244, 252),
        text_muted: (196, 160, 188),
        accent: (255, 126, 182),
        accent_secondary: (255, 186, 136),
        success: (84, 224, 164),
        warning: (255, 198, 96),
        danger: (255, 92, 118),
    },
];

pub const ACCENT_SWATCHES: &[(&str, &str)] = &[
    ("Default", ""),
    ("Vice Pink", "#FF4CA6"),
    ("Sky Blue", "#38BDF8"),
    ("Cyber Cyan", "#22D3EE"),
    ("OLED Violet", "#A87CFF"),
    ("Tactical Gold", "#F5B43E"),
    ("Emerald", "#38E298"),
    ("Crimson", "#FF4769"),
];

pub fn find_preset(id: &str) -> &'static ThemePreset {
    THEME_PRESETS
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(id))
        .unwrap_or(&THEME_PRESETS[0])
}

#[derive(Debug, Clone, Copy)]
pub struct ResolvedTheme {
    pub preset: &'static ThemePreset,
    pub bg_1: Color,
    pub bg_2: Color,
    pub bg_3: Color,
    pub bg_sidebar: Color,
    pub bg_surface: Color,
    pub bg_elevated: Color,
    pub border: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_secondary: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub radius: f32,
}

impl ResolvedTheme {
    pub fn build(theme_id: &str, accent_hex: &str, radius: f32, surface_opacity: u8) -> Self {
        let preset = find_preset(theme_id);
        let alpha = (surface_opacity.clamp(60, 100) as f32) / 100.0;
        let accent = parse_hex_color(accent_hex).unwrap_or_else(|| rgb(preset.accent));

        Self {
            preset,
            bg_1: rgb(preset.bg_1),
            bg_2: rgb(preset.bg_2),
            bg_3: rgb(preset.bg_3),
            bg_sidebar: rgba(preset.bg_sidebar, 0.94),
            bg_surface: rgba(preset.bg_surface, alpha * 0.88),
            bg_elevated: rgba(preset.bg_elevated, 0.92),
            border: rgba_u8(preset.border),
            text_primary: rgb(preset.text_primary),
            text_muted: rgb(preset.text_muted),
            accent,
            accent_secondary: rgb(preset.accent_secondary),
            success: rgb(preset.success),
            warning: rgb(preset.warning),
            danger: rgb(preset.danger),
            radius: radius.clamp(4.0, 20.0),
        }
    }

    pub fn to_iced_theme(&self) -> Theme {
        Theme::custom(
            format!("NoExcuse-{}", self.preset.id),
            iced::theme::Palette {
                background: self.bg_1,
                text: self.text_primary,
                primary: self.accent,
                success: self.success,
                danger: self.danger,
            },
        )
    }

    /// Rich diagonal ambient gradient background matching original CSS (--bg-1 -> --bg-2 -> --bg-3)
    #[allow(dead_code)]
    pub fn root_background(&self) -> Background {
        Background::Gradient(Gradient::Linear(
            Linear::new(Radians(2.35))
                .add_stop(0.0, self.bg_2)
                .add_stop(0.55, self.bg_1)
                .add_stop(1.0, self.bg_3),
        ))
    }

    pub fn sidebar_style(&self) -> container::Style {
        container::Style {
            background: Some(Background::Color(Color {
                a: if self.preset.is_light { 0.78 } else { 0.74 },
                ..self.bg_sidebar
            })),
            border: Border::default(),
            ..Default::default()
        }
    }

    /// Borderless theme-matched smoked glass card (depth via surface fill, ZERO outline border)
    pub fn card_style(&self) -> container::Style {
        let fill = if self.preset.is_light {
            Color::from_rgba(1.0, 1.0, 1.0, 0.78)
        } else {
            Color { a: 0.66, ..self.bg_surface }
        };
        container::Style {
            background: Some(Background::Color(fill)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 14.0.into(),
            },
            shadow: Shadow::default(),
            ..Default::default()
        }
    }

    pub fn elevated_card_style(&self) -> container::Style {
        let fill = if self.preset.is_light {
            Color::from_rgba(1.0, 1.0, 1.0, 0.84)
        } else {
            Color { a: 0.66, ..self.bg_surface }
        };
        container::Style {
            background: Some(Background::Color(fill)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 12.0.into(),
            },
            ..Default::default()
        }
    }

    /// 100% opaque theme-matched frosted glass drawer gradient (zero ghost bleed-through)
    pub fn drawer_background(&self) -> Background {
        let blend = |a: Color, b: Color, t: f32| Color {
            r: a.r + (b.r - a.r) * t,
            g: a.g + (b.g - a.g) * t,
            b: a.b + (b.b - a.b) * t,
            a: 1.0,
        };
        let top_c = blend(self.bg_2, self.accent, if self.preset.is_light { 0.05 } else { 0.09 });
        let mid_c = Color { a: 1.0, ..self.bg_1 };
        let bot_c = blend(self.bg_3, self.accent_secondary, if self.preset.is_light { 0.04 } else { 0.07 });
        Background::Gradient(Gradient::Linear(
            Linear::new(Radians(2.45))
                .add_stop(0.0, top_c)
                .add_stop(0.52, mid_c)
                .add_stop(1.0, bot_c),
        ))
    }

    /// Borderless inner smoked-glass card layered over the Drawer surface
    pub fn drawer_inner_card_style(&self) -> container::Style {
        let fill = if self.preset.is_light {
            Color::from_rgba(1.0, 1.0, 1.0, 0.78)
        } else {
            Color { a: 0.85, ..self.bg_surface }
        };
        container::Style {
            background: Some(Background::Color(fill)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 14.0.into(),
            },
            ..Default::default()
        }
    }

    pub fn activity_bar_style(&self) -> container::Style {
        container::Style {
            background: Some(Background::Color(Color { a: 0.90, ..self.bg_sidebar })),
            border: Border::default(),
            ..Default::default()
        }
    }

    pub fn primary_button(&self, status: button::Status) -> button::Style {
        let bg = match status {
            button::Status::Hovered => brighten(self.accent, 0.09),
            button::Status::Pressed => brighten(self.accent, -0.08),
            button::Status::Disabled => Color { a: 0.35, ..self.accent },
            _ => self.accent,
        };
        let txt = if is_bright(self.accent) {
            Color::from_rgb8(14, 16, 22)
        } else {
            Color::WHITE
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: txt,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: (self.radius * 0.75).max(8.0).into(),
            },
            ..Default::default()
        }
    }

    pub fn secondary_button(&self, status: button::Status) -> button::Style {
        let bg = if self.preset.is_light {
            match status {
                button::Status::Hovered => Color::from_rgba(0.0, 0.0, 0.0, 0.08),
                button::Status::Pressed => Color::from_rgba(0.0, 0.0, 0.0, 0.12),
                button::Status::Disabled => Color::from_rgba(0.0, 0.0, 0.0, 0.03),
                _ => Color::from_rgba(1.0, 1.0, 1.0, 0.82),
            }
        } else {
            match status {
                button::Status::Hovered => Color { a: 0.92, ..self.bg_elevated },
                button::Status::Pressed => Color { a: 1.0, ..self.bg_elevated },
                button::Status::Disabled => Color { a: 0.30, ..self.bg_elevated },
                _ => Color { a: 0.56, ..self.bg_elevated },
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if matches!(status, button::Status::Disabled) {
                self.text_muted
            } else {
                self.text_primary
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }

    pub fn nav_button(&self, active: bool, status: button::Status) -> button::Style {
        let background = if active {
            Some(Background::Gradient(Gradient::Linear(
                Linear::new(Radians(2.35))
                    .add_stop(0.0, Color { a: 0.34, ..self.accent })
                    .add_stop(1.0, Color { a: 0.16, ..self.accent_secondary }),
            )))
        } else if matches!(status, button::Status::Hovered) {
            Some(Background::Color(Color { a: 0.45, ..self.bg_elevated }))
        } else {
            None
        };
        button::Style {
            background,
            text_color: if active { self.text_primary } else { self.text_muted },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 12.0.into(),
            },
            shadow: if active {
                Shadow {
                    color: Color { a: 0.18, ..self.accent },
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 14.0,
                }
            } else {
                Shadow::default()
            },
            ..Default::default()
        }
    }

    pub fn text_input_style(&self, status: text_input::Status) -> text_input::Style {
        let bg = match status {
            text_input::Status::Focused => Color { a: 0.86, ..self.bg_elevated },
            text_input::Status::Hovered => Color { a: 0.76, ..self.bg_elevated },
            _ => Color { a: 0.70, ..self.bg_surface },
        };
        text_input::Style {
            background: Background::Color(bg),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 10.0.into(),
            },
            icon: self.text_muted,
            placeholder: self.text_muted,
            value: self.text_primary,
            selection: Color { a: 0.35, ..self.accent },
        }
    }

    pub fn scrollable_style(&self, status: scrollable::Status) -> scrollable::Style {
        let scroller_color = match status {
            scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => {
                Color { a: 0.70, ..self.accent }
            }
            _ => Color { a: 0.35, ..self.text_muted },
        };
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                color: scroller_color,
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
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
}

/// Generates a buttery-smooth, dithered GPU texture mathematically matching CSS `.ambient-bg`:
///   radial-gradient(60% 55% at 18% 12%, accent @ 26%, transparent 70%)
///   radial-gradient(50% 50% at 88% 18%, accent_2 @ 20%, transparent 70%)
///   radial-gradient(55% 45% at 55% 95%, accent_3 @ 14%, transparent 70%)
///   linear-gradient(145deg, bg_1, bg_2 55%, bg_3)
/// Hardware bilinear filtering in wgpu upscales 320x180 with zero rings and zero banding.
pub fn generate_ambient_bg_handle(rt: ResolvedTheme) -> iced::widget::image::Handle {
    const W: u32 = 320;
    const H: u32 = 180;
    let mut pixels = vec![0u8; (W * H * 4) as usize];

    // 145deg in CSS (0deg = up, clockwise) => unit vector (sin 145°, -cos 145°) = (0.5736, 0.8192)
    let dx = 0.5735764_f32;
    let dy = 0.81915206_f32;
    let max_proj = dx + dy; // normalized [0..1] along box diagonal

    let intensity = if rt.preset.is_light { 0.48 } else { 1.0 };

    let over = |dst: (f32, f32, f32), src: Color, alpha: f32| -> (f32, f32, f32) {
        let a = alpha.clamp(0.0, 1.0);
        let inv = 1.0 - a;
        (
            src.r * a + dst.0 * inv,
            src.g * a + dst.1 * inv,
            src.b * a + dst.2 * inv,
        )
    };

    for y in 0..H {
        let v = (y as f32 + 0.5) / (H as f32);
        for x in 0..W {
            let u = (x as f32 + 0.5) / (W as f32);

            // 1) Base linear-gradient(145deg, bg_1 0%, bg_2 55%, bg_3 100%)
            let t = ((u * dx + v * dy) / max_proj).clamp(0.0, 1.0);
            let mut c = if t <= 0.55 {
                let k = t / 0.55;
                (
                    rt.bg_1.r + (rt.bg_2.r - rt.bg_1.r) * k,
                    rt.bg_1.g + (rt.bg_2.g - rt.bg_1.g) * k,
                    rt.bg_1.b + (rt.bg_2.b - rt.bg_1.b) * k,
                )
            } else {
                let k = (t - 0.55) / 0.45;
                (
                    rt.bg_2.r + (rt.bg_3.r - rt.bg_2.r) * k,
                    rt.bg_2.g + (rt.bg_3.g - rt.bg_2.g) * k,
                    rt.bg_2.b + (rt.bg_3.b - rt.bg_2.b) * k,
                )
            };

            // 2) Bottom-to-top compositing matching CSS layer order
            // Glow 3: 55% 45% at 55% 95%, warning @ 14%, transparent 70%
            let d3 = (((u - 0.55) / 0.55).powi(2) + ((v - 0.95) / 0.45).powi(2)).sqrt();
            if d3 < 0.70 {
                let f = 1.0 - (d3 / 0.70);
                c = over(c, rt.warning, 0.14 * intensity * f);
            }

            // Glow 2: 50% 50% at 88% 18%, accent_secondary @ 20%, transparent 70%
            let d2 = (((u - 0.88) / 0.50).powi(2) + ((v - 0.18) / 0.50).powi(2)).sqrt();
            if d2 < 0.70 {
                let f = 1.0 - (d2 / 0.70);
                c = over(c, rt.accent_secondary, 0.20 * intensity * f);
            }

            // Glow 1: 60% 55% at 18% 12%, accent @ 26%, transparent 70%
            let d1 = (((u - 0.18) / 0.60).powi(2) + ((v - 0.12) / 0.55).powi(2)).sqrt();
            if d1 < 0.70 {
                let f = 1.0 - (d1 / 0.70);
                c = over(c, rt.accent, 0.26 * intensity * f);
            }

            // Subtle interleaved gradient noise dithering to prevent 8-bit color banding
            let ign = ((52.9829189_f32
                * ((0.06711056_f32 * x as f32 + 0.00583715_f32 * y as f32).fract()))
            .fract()
                - 0.5)
                / 255.0;

            let idx = ((y * W + x) * 4) as usize;
            pixels[idx] = ((c.0 + ign).clamp(0.0, 1.0) * 255.0).round() as u8;
            pixels[idx + 1] = ((c.1 + ign).clamp(0.0, 1.0) * 255.0).round() as u8;
            pixels[idx + 2] = ((c.2 + ign).clamp(0.0, 1.0) * 255.0).round() as u8;
            pixels[idx + 3] = 255;
        }
    }

    iced::widget::image::Handle::from_rgba(W, H, pixels)
}

/// Recolors the exact original `assets/noexcuse.ico` pixel-for-pixel to match the active theme's
/// `accent` -> `accent_secondary` gradient while preserving 100% of the original geometry,
/// stroke weight, proportions, and specular glow.
pub fn generate_recolored_logo_handle(rt: ResolvedTheme) -> Option<iced::widget::image::Handle> {
    let (mut rgba, w, h) = crate::tray::decode_app_icon_rgba()?;
    let wf = w.max(1) as f32;
    let hf = h.max(1) as f32;

    for y in 0..h {
        let ny = (y as f32 + 0.5) / hf;
        for x in 0..w {
            let nx = (x as f32 + 0.5) / wf;
            let idx = ((y * w + x) * 4) as usize;
            let a = rgba[idx + 3];
            if a == 0 {
                continue;
            }
            let r = rgba[idx] as f32 / 255.0;
            let g = rgba[idx + 1] as f32 / 255.0;
            let b = rgba[idx + 2] as f32 / 255.0;

            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let delta = max_c - min_c;
            let sat = if max_c > 0.001 { delta / max_c } else { 0.0 };

            // Original icon flows from warm pink/orange on the left (high R) to cyan/blue on the right (high B/G)
            let hue_t = if delta > 0.05 {
                let blue_cyan = (b.max(g) - r + 1.0) * 0.5;
                (blue_cyan * 0.65 + (nx * 0.65 + ny * 0.35) * 0.35).clamp(0.0, 1.0)
            } else {
                (nx * 0.65 + ny * 0.35).clamp(0.0, 1.0)
            };

            let target = Color {
                r: rt.accent.r + (rt.accent_secondary.r - rt.accent.r) * hue_t,
                g: rt.accent.g + (rt.accent_secondary.g - rt.accent.g) * hue_t,
                b: rt.accent.b + (rt.accent_secondary.b - rt.accent.b) * hue_t,
                a: 1.0,
            };

            // Preserve dark interior background tone & bright highlights faithfully
            let bg_tint = if rt.preset.is_light { rt.bg_2 } else { rt.bg_1 };
            let (nr, ng, nb) = if max_c < 0.24 && sat < 0.55 {
                let scale = (max_c / 0.18).clamp(0.35, 1.35);
                (
                    (bg_tint.r * scale).clamp(0.0, 1.0),
                    (bg_tint.g * scale).clamp(0.0, 1.0),
                    (bg_tint.b * scale).clamp(0.0, 1.0),
                )
            } else {
                // Blend between white specular core (when original pixel is bright & low-sat) and theme gradient
                let color_mix = (sat * 1.15).clamp(0.0, 1.0);
                let cr = 1.0 + (target.r - 1.0) * color_mix;
                let cg = 1.0 + (target.g - 1.0) * color_mix;
                let cb = 1.0 + (target.b - 1.0) * color_mix;
                // Scale by original pixel brightness (preserving anti-aliased edges and glow)
                let lum_boost = (max_c * 1.05).clamp(0.0, 1.0);
                (
                    (cr * lum_boost).clamp(0.0, 1.0),
                    (cg * lum_boost).clamp(0.0, 1.0),
                    (cb * lum_boost).clamp(0.0, 1.0),
                )
            };

            rgba[idx] = (nr * 255.0).round() as u8;
            rgba[idx + 1] = (ng * 255.0).round() as u8;
            rgba[idx + 2] = (nb * 255.0).round() as u8;
        }
    }

    Some(iced::widget::image::Handle::from_rgba(w, h, rgba))
}

/// Loads a game cover image from disk, cleanly center-fits it to a crisp 2:3 portrait texture,
/// and applies smooth anti-aliased rounded corners to the RGBA alpha channel (so GPU image
/// quads never have harsh 90-degree rectangular corners).
pub fn load_rounded_cover_handle(
    path: &Path,
    target_w: u32,
    target_h: u32,
    radius_px: f32,
    round_bottom: bool,
) -> Option<iced::widget::image::Handle> {
    let img = image::open(path).ok()?;
    let resized = img.resize_to_fill(
        target_w,
        target_h,
        image::imageops::FilterType::Triangle,
    );
    let mut rgba = resized.to_rgba8();
    let (w, h) = rgba.dimensions();
    let r = radius_px.min((w.min(h) as f32) * 0.45);

    for y in 0..h {
        let fy = y as f32 + 0.5;
        let in_top = fy < r;
        let in_bot = round_bottom && fy > (h as f32 - r);
        if !in_top && !in_bot {
            continue;
        }
        let cy = if in_top { r } else { h as f32 - r };
        for x in 0..w {
            let fx = x as f32 + 0.5;
            let in_left = fx < r;
            let in_right = fx > (w as f32 - r);
            if !in_left && !in_right {
                continue;
            }
            let cx = if in_left { r } else { w as f32 - r };
            let dist = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            if dist > r - 0.5 {
                let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
                let p = rgba.get_pixel_mut(x, y);
                p.0[3] = ((p.0[3] as f32) * cov).round() as u8;
            }
        }
    }

    Some(iced::widget::image::Handle::from_rgba(w, h, rgba.into_raw()))
}

/// Sleek gradient preview bar for Customize theme cards (bg_2 -> accent -> accent_secondary)
pub fn preset_preview_gradient(preset: &ThemePreset) -> Background {
    Background::Gradient(Gradient::Linear(
        Linear::new(Radians(2.15))
            .add_stop(0.0, rgb(preset.bg_2))
            .add_stop(0.52, rgb(preset.accent))
            .add_stop(1.0, rgb(preset.accent_secondary)),
    ))
}

pub fn rgb(c: (u8, u8, u8)) -> Color {
    Color::from_rgb8(c.0, c.1, c.2)
}

pub fn rgba(c: (u8, u8, u8), a: f32) -> Color {
    Color::from_rgba8(c.0, c.1, c.2, a)
}

pub fn rgba_u8(c: (u8, u8, u8, u8)) -> Color {
    Color::from_rgba8(c.0, c.1, c.2, (c.3 as f32) / 255.0)
}

pub fn parse_hex_color(hex: &str) -> Option<Color> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(Color::from_rgb8(r, g, b))
}

fn brighten(c: Color, delta: f32) -> Color {
    Color {
        r: (c.r + delta).clamp(0.0, 1.0),
        g: (c.g + delta).clamp(0.0, 1.0),
        b: (c.b + delta).clamp(0.0, 1.0),
        a: c.a,
    }
}

fn is_bright(c: Color) -> bool {
    (0.299 * c.r + 0.587 * c.g + 0.114 * c.b) > 0.68
}

/// Bidirectional ThemeSync state for `%LOCALAPPDATA%\NoExcuseLauncher\theme_sync.ini`
#[derive(Debug, Default)]
pub struct ThemeSyncState {
    pub last_modified: Option<SystemTime>,
    pub last_seq: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeSyncUpdate {
    pub sync_enabled: bool,
    pub theme: String,
}

#[derive(Debug, Clone)]
pub struct ThemeSyncDisk {
    pub sync_enabled: bool,
    pub theme: String,
    pub updated_by: String,
    pub seq: i32,
}

impl ThemeSyncState {
    pub fn write(&mut self, path: &Path, sync_enabled: bool, theme_id: &str) {
        let cur = read_theme_sync(path);
        let overlay_id = find_preset(theme_id).overlay_id;

        if let Some(ref disk) = cur {
            let theme_matches = if sync_enabled {
                disk.theme.eq_ignore_ascii_case(overlay_id)
            } else {
                true
            };
            let owner_matches = disk.updated_by.eq_ignore_ascii_case("launcher");
            if disk.sync_enabled == sync_enabled && theme_matches && (owner_matches || !sync_enabled) {
                self.last_seq = self.last_seq.max(disk.seq);
                self.last_modified = fs::metadata(path)
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .or(Some(SystemTime::UNIX_EPOCH));
                return;
            }
        }

        let cur_seq = cur.as_ref().map(|d| d.seq).unwrap_or(0);
        let next_seq = cur_seq.max(self.last_seq) + 1;
        let theme_to_write = if sync_enabled {
            overlay_id.to_string()
        } else {
            cur.as_ref()
                .map(|d| d.theme.as_str())
                .filter(|t| !t.is_empty())
                .unwrap_or(overlay_id)
                .to_string()
        };

        let content = format!(
            "[ThemeSync]\r\nSyncEnabled={}\r\nTheme={}\r\nUpdatedBy=launcher\r\nSeq={}\r\n",
            if sync_enabled { 1 } else { 0 },
            theme_to_write,
            next_seq
        );
        if fs::write(path, content).is_ok() {
            self.last_seq = next_seq;
            self.last_modified = fs::metadata(path)
                .ok()
                .and_then(|m| m.modified().ok())
                .or(Some(SystemTime::UNIX_EPOCH));
        }
    }

    pub fn poll(&mut self, path: &Path) -> Option<ThemeSyncUpdate> {
        let disk = read_theme_sync(path)?;
        let mtime = fs::metadata(path)
            .ok()
            .and_then(|m| m.modified().ok())
            .or(Some(SystemTime::UNIX_EPOCH));

        let resolved_theme = if disk.theme.is_empty() {
            String::new()
        } else {
            find_preset(&disk.theme).id.to_string()
        };

        let is_launcher = disk.updated_by.eq_ignore_ascii_case("launcher");

        if self.last_seq == 0 && self.last_modified.is_none() {
            self.last_seq = disk.seq;
            self.last_modified = mtime;
            if !is_launcher {
                return Some(ThemeSyncUpdate {
                    sync_enabled: disk.sync_enabled,
                    theme: resolved_theme,
                });
            }
            if !disk.sync_enabled {
                return Some(ThemeSyncUpdate {
                    sync_enabled: false,
                    theme: String::new(),
                });
            }
            return None;
        }

        if disk.seq != self.last_seq && (disk.seq > self.last_seq || !is_launcher) {
            self.last_seq = disk.seq;
            self.last_modified = mtime;
            return Some(ThemeSyncUpdate {
                sync_enabled: disk.sync_enabled,
                theme: if is_launcher {
                    String::new()
                } else {
                    resolved_theme
                },
            });
        }
        None
    }
}

pub fn read_theme_sync(path: &Path) -> Option<ThemeSyncDisk> {
    let raw_text = fs::read_to_string(path).ok()?;
    let text = raw_text.strip_prefix('\u{feff}').unwrap_or(&raw_text);
    let mut in_section = false;
    let mut sync_enabled = true;
    let mut theme = String::new();
    let mut updated_by = String::new();
    let mut seq = 0i32;

    for raw_line in text.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_section = line[1..line.len() - 1].trim().eq_ignore_ascii_case("ThemeSync");
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            if k.eq_ignore_ascii_case("SyncEnabled") {
                sync_enabled = v != "0" && !v.eq_ignore_ascii_case("false");
            } else if k.eq_ignore_ascii_case("Theme") {
                theme = v.to_string();
            } else if k.eq_ignore_ascii_case("UpdatedBy") {
                updated_by = v.to_string();
            } else if k.eq_ignore_ascii_case("Seq") {
                seq = v.parse().unwrap_or(0);
            }
        }
    }

    Some(ThemeSyncDisk {
        sync_enabled,
        theme,
        updated_by,
        seq,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn make_temp_file(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "noexcuse_theme_test_{label}_{}_{}",
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("theme_sync.ini")
    }

    #[test]
    fn startup_launcher_owned_file_does_not_bump_or_trigger() {
        let path = make_temp_file("startup_launcher");
        fs::write(
            &path,
            "[ThemeSync]\r\nSyncEnabled=1\r\nTheme=vice\r\nUpdatedBy=launcher\r\nSeq=7\r\n",
        )
        .unwrap();

        let mut st = ThemeSyncState::default();
        assert_eq!(st.poll(&path), None);
        assert_eq!(st.last_seq, 7);

        // Writing matching values must NOT bump Seq
        st.write(&path, true, "vice");
        let disk = read_theme_sync(&path).unwrap();
        assert_eq!(disk.seq, 7);

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn startup_overlay_owned_file_returns_update_once() {
        let path = make_temp_file("startup_overlay");
        fs::write(
            &path,
            "[ThemeSync]\r\nSyncEnabled=1\r\nTheme=crimson\r\nUpdatedBy=overlay\r\nSeq=4\r\n",
        )
        .unwrap();

        let mut st = ThemeSyncState::default();
        assert_eq!(
            st.poll(&path),
            Some(ThemeSyncUpdate {
                sync_enabled: true,
                theme: "crimson".to_string(),
            })
        );
        assert_eq!(st.last_seq, 4);
        assert_eq!(st.poll(&path), None);

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn bidirectional_sync_and_disable_preserves_theme() {
        let path = make_temp_file("bidir");
        let mut st = ThemeSyncState::default();

        // Launcher writes initial enabled theme
        st.write(&path, true, "fluent");
        let d1 = read_theme_sync(&path).unwrap();
        assert_eq!(d1.seq, 1);
        assert!(d1.sync_enabled);
        assert_eq!(d1.theme, "fluent");
        assert_eq!(st.poll(&path), None);

        // Overlay updates to tactical
        fs::write(
            &path,
            "[ThemeSync]\r\nSyncEnabled=1\r\nTheme=tactical\r\nUpdatedBy=overlay\r\nSeq=2\r\n",
        )
        .unwrap();
        assert_eq!(
            st.poll(&path),
            Some(ThemeSyncUpdate {
                sync_enabled: true,
                theme: "tactical".to_string(),
            })
        );

        // Launcher disables sync -> preserves "tactical" on disk and bumps Seq to 3
        st.write(&path, false, "crimson");
        let d3 = read_theme_sync(&path).unwrap();
        assert_eq!(d3.seq, 3);
        assert!(!d3.sync_enabled);
        assert_eq!(d3.theme, "tactical");
        assert_eq!(d3.updated_by, "launcher");

        // Repeated disabled write must be a no-op (Seq stays 3)
        st.write(&path, false, "vice");
        let d3_again = read_theme_sync(&path).unwrap();
        assert_eq!(d3_again.seq, 3);

        // Overlay toggles sync off/on with higher seq -> poll detects SyncEnabled change
        fs::write(
            &path,
            "[ThemeSync]\r\nSyncEnabled=1\r\nTheme=minimal\r\nUpdatedBy=overlay\r\nSeq=4\r\n",
        )
        .unwrap();
        assert_eq!(
            st.poll(&path),
            Some(ThemeSyncUpdate {
                sync_enabled: true,
                theme: "minimal".to_string(),
            })
        );

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn fg_sync_to_free_preserves_updated_by_launcher_and_is_detected() {
        let path = make_temp_file("sync_to_free");
        let mut st = ThemeSyncState::default();

        // Launcher enables sync at Seq=1
        st.write(&path, true, "vice");
        assert_eq!(st.last_seq, 1);
        assert_eq!(st.poll(&path), None);

        // FG [Home] toggles SYNC -> FREE: writes SyncEnabled=0 and bumps Seq=2, leaving UpdatedBy=launcher
        fs::write(
            &path,
            "[ThemeSync]\r\nSyncEnabled=0\r\nTheme=vice\r\nUpdatedBy=launcher\r\nSeq=2\r\n",
        )
        .unwrap();
        assert_eq!(
            st.poll(&path),
            Some(ThemeSyncUpdate {
                sync_enabled: false,
                theme: String::new(),
            })
        );
        assert_eq!(st.last_seq, 2);
        assert_eq!(st.poll(&path), None);

        // Offline startup with SyncEnabled=0 & UpdatedBy=launcher also picks up disabled state without bumping Seq
        let mut fresh = ThemeSyncState::default();
        assert_eq!(
            fresh.poll(&path),
            Some(ThemeSyncUpdate {
                sync_enabled: false,
                theme: String::new(),
            })
        );
        assert_eq!(fresh.last_seq, 2);
        assert_eq!(fresh.poll(&path), None);

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
