//! Khối dựng nhỏ dùng chung.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::palette;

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
    let hover = palette().hover;
    base(id).hover(move |style| style.bg(rgb(hover)))
}

pub fn chip(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    let p = palette();
    button(id)
        .border_1()
        .border_color(rgb(if selected { p.accent } else { p.line }))
        .when(selected, |chip| {
            chip.bg(rgba(p.accent_soft)).text_color(rgb(p.accent))
        })
        .child(text.into())
}

pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette().muted))
        .child(text.into())
}

pub fn section() -> Div {
    div().flex().flex_col().flex_none().gap_2()
}

pub fn card() -> Div {
    let p = palette();
    section()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(rgb(p.line))
        .bg(rgb(p.panel))
}

/// Hàng ngang đẩy hai đầu ra hai phía.
pub fn spread() -> Div {
    div().flex().items_center().justify_between().gap_2()
}
