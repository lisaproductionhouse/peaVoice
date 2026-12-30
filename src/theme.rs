//! Bảng màu tối, điểm nhấn vàng #e8c15d.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

pub const BG: u32 = 0x131210;
pub const PANEL: u32 = 0x1a1916;
pub const SURFACE: u32 = 0x22201c;
pub const HOVER: u32 = 0x2b2923;
pub const LINE: u32 = 0x36332b;
pub const TEXT: u32 = 0xede9de;
pub const MUTED: u32 = 0x9c9588;
pub const GOLD: u32 = 0xe8c15d;
pub const GOLD_HOVER: u32 = 0xf2d27d;
pub const GOLD_SOFT: u32 = 0xe8c15d24; // RGBA
pub const ON_GOLD: u32 = 0x1c1704;
pub const DANGER: u32 = 0xec7b72;
pub const DANGER_SOFT: u32 = 0xec7b721f; // RGBA
pub const CLOSE_RED: u32 = 0xc42b1c;

/// Nhuộm các component của gpui-kit (ô nhập, thanh trượt) theo bảng màu trên.
pub fn apply(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        let color = |hex: u32| -> Hsla { rgb(hex).into() };
        theme.background = color(BG);
        theme.foreground = color(TEXT);
        theme.muted_foreground = color(MUTED);
        theme.border = color(LINE);
        theme.input = color(LINE);
        theme.primary = color(GOLD);
        theme.primary_hover = color(GOLD_HOVER);
        theme.primary_active = color(GOLD);
        theme.primary_foreground = color(ON_GOLD);
        theme.ring = color(GOLD);
        theme.caret = color(GOLD);
        theme.selection = rgba(0xe8c15d55).into();
        theme.slider_bar = color(GOLD);
        theme.slider_thumb = color(TEXT);
        theme.radius = px(8.);
    });
}
