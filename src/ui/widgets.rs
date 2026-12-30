//! Khối dựng nhỏ dùng chung.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::*;

pub fn icon(path: &'static str, size: f32, color: u32) -> Svg {
    svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

/// Vùng bấm không viền, không nền. Người gọi tự thêm hover và on_click.
pub fn base(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap_1p5()
        .h(px(30.))
        .px_2p5()
        .rounded_md()
        .cursor_pointer()
}

/// `base` kèm nền khi rê chuột (đừng gọi `.hover` thêm lần nữa).
pub fn button(id: impl Into<ElementId>) -> Stateful<Div> {
    base(id).hover(|style| style.bg(rgb(HOVER)))
}

pub fn chip(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    button(id)
        .border_1()
        .border_color(rgb(if selected { GOLD } else { LINE }))
        .when(selected, |chip| {
            chip.bg(rgba(GOLD_SOFT)).text_color(rgb(GOLD))
        })
        .child(text.into())
}

pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(MUTED))
        .child(text.into())
}

pub fn section() -> Div {
    div().flex().flex_col().flex_none().gap_2()
}

pub fn card() -> Div {
    section()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(rgb(LINE))
        .bg(rgb(PANEL))
}

/// Hàng ngang đẩy hai đầu ra hai phía.
pub fn spread() -> Div {
    div().flex().items_center().justify_between().gap_2()
}
