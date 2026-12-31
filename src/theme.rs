//! Bảng màu Sáng / Tối và các màu nhấn (mặc định: Tối, vàng #e8c15d).

use std::sync::RwLock;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;
use serde::{Deserialize, Serialize};

pub const CLOSE_RED: u32 = 0xc42b1c;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accent {
    #[default]
    Gold,
    Violet,
    Blue,
    Green,
    Rose,
}

impl Accent {
    pub const ALL: [Accent; 5] = [
        Accent::Gold,
        Accent::Violet,
        Accent::Blue,
        Accent::Green,
        Accent::Rose,
    ];

    /// (nền nút chính, nền khi rê chuột, chữ trên nút, chữ/viền nhấn)
    const fn shades(self, mode: Mode) -> (u32, u32, u32, u32) {
        match (self, mode) {
            (Accent::Gold, Mode::Dark) => (0xe8c15d, 0xf2d27d, 0x1c1704, 0xe8c15d),
            (Accent::Violet, Mode::Dark) => (0xa78bfa, 0xbca6fc, 0x1a1036, 0xb9a3fc),
            (Accent::Blue, Mode::Dark) => (0x6ea8fe, 0x8cbbfe, 0x06182f, 0x86b8ff),
            (Accent::Green, Mode::Dark) => (0x4cc38a, 0x6bd3a1, 0x05230f, 0x63d19c),
            (Accent::Rose, Mode::Dark) => (0xf28aa2, 0xf6a5b8, 0x330711, 0xf59ab0),
            (Accent::Gold, Mode::Light) => (0xe8c15d, 0xddb243, 0x231c02, 0x866400),
            (Accent::Violet, Mode::Light) => (0x6d3fd9, 0x5b2fc4, 0xffffff, 0x5f33c9),
            (Accent::Blue, Mode::Light) => (0x1f63d6, 0x1853b8, 0xffffff, 0x1a57c0),
            (Accent::Green, Mode::Light) => (0x11784c, 0x0d643f, 0xffffff, 0x0f6e45),
            (Accent::Rose, Mode::Light) => (0xc0264f, 0xa51d42, 0xffffff, 0xb0214a),
        }
    }

    pub fn swatch(self, mode: Mode) -> u32 {
        self.shades(mode).0
    }
}

/// Màu dạng 0xRRGGBB; các trường `*_soft` là 0xRRGGBBAA.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: u32,
    pub panel: u32,
    pub surface: u32,
    pub hover: u32,
    pub line: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_fill: u32,
    pub accent_hover: u32,
    pub on_accent: u32,
    pub accent_soft: u32,
    pub danger: u32,
    pub danger_soft: u32,
    pub warn: u32,
    pub warn_soft: u32,
}

impl Palette {
    const fn new(mode: Mode, accent: Accent) -> Self {
        let (accent_fill, accent_hover, on_accent, accent) = accent.shades(mode);
        let (bg, panel, surface, hover, line, text, muted, danger, warn) = match mode {
            Mode::Dark => (
                0x131210, 0x1a1916, 0x22201c, 0x2b2923, 0x36332b, 0xede9de, 0x9c9588, 0xec7b72,
                0xf0a04b,
            ),
            Mode::Light => (
                0xf1f1ee, 0xffffff, 0xf7f7f4, 0xebebe6, 0xd9d9d2, 0x1f1e1a, 0x65635a, 0xb42318,
                0x9a5200,
            ),
        };
        Self {
            bg,
            panel,
            surface,
            hover,
            line,
            text,
            muted,
            accent,
            accent_fill,
            accent_hover,
            on_accent,
            accent_soft: (accent << 8) | 0x24,
            danger,
            danger_soft: (danger << 8) | 0x1c,
            warn,
            warn_soft: (warn << 8) | 0x1c,
        }
    }
}

static ACTIVE: RwLock<Palette> = RwLock::new(Palette::new(Mode::Dark, Accent::Gold));

/// Bảng màu đang dùng.
pub fn palette() -> Palette {
    *ACTIVE.read().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Đổi bảng màu và nhuộm các component của gpui-kit (ô nhập, thanh trượt).
pub fn apply(mode: Mode, accent: Accent, cx: &mut App) {
    let p = Palette::new(mode, accent);
    *ACTIVE.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = p;
    let (component_mode, thumb) = match mode {
        Mode::Dark => (ThemeMode::Dark, p.text),
        Mode::Light => (ThemeMode::Light, p.panel),
    };
    Theme::change(component_mode, None, cx);
    Theme::update(cx, |theme| {
        let color = |hex: u32| -> Hsla { rgb(hex).into() };
        theme.background = color(p.bg);
        theme.foreground = color(p.text);
        theme.muted_foreground = color(p.muted);
        theme.border = color(p.line);
        theme.input = color(p.line);
        theme.primary = color(p.accent_fill);
        theme.primary_hover = color(p.accent_hover);
        theme.primary_active = color(p.accent_fill);
        theme.primary_foreground = color(p.on_accent);
        theme.ring = color(p.accent);
        theme.caret = color(p.accent);
        theme.selection = rgba((p.accent << 8) | 0x55).into();
        theme.slider_bar = color(p.accent_fill);
        theme.slider_thumb = color(thumb);
        theme.radius = px(8.);
    });
}
