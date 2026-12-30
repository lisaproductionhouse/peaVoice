//! Thanh công cụ kiêm thanh tiêu đề.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::widgets::{base, button, icon};
use super::{AppView, Tab};
use crate::theme::*;

impl AppView {
    pub(super) fn toolbar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let maximize_icon = if window.is_maximized() {
            "vn/restore.svg"
        } else {
            "vn/square.svg"
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .h(px(40.))
            .bg(rgb(PANEL))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(
                drag_area()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .child(icon("vn/wave.svg", 18., GOLD))
                    .child(div().font_weight(FontWeight::BOLD).child("VieNeu")),
            )
            .child(self.tab_button("Giọng nói", Tab::Voices, cx))
            .child(self.tab_button("Voice Cloning", Tab::Cloning, cx))
            .child(drag_area().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .max_w(px(320.))
                    .px_2()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .when(self.busy, |status| {
                        status.child(div().size(px(7.)).flex_none().rounded_full().bg(rgb(GOLD)))
                    })
                    .child(div().min_w_0().truncate().child(self.status.clone())),
            )
            .child(
                button("free-ram")
                    .border_1()
                    .border_color(rgb(LINE))
                    .mr_2()
                    .child(icon("vn/chip.svg", 14., GOLD))
                    .child("Giải phóng RAM")
                    .on_click(cx.listener(|this, _, _, cx| this.free_ram(cx))),
            )
            .child(
                div()
                    .flex()
                    .h_full()
                    .child(window_control("min", "vn/minus.svg", WindowControlArea::Min))
                    .child(window_control("max", maximize_icon, WindowControlArea::Max))
                    .child(window_control("close", "vn/x.svg", WindowControlArea::Close)),
            )
    }

    fn tab_button(&self, name: &'static str, tab: Tab, cx: &mut Context<Self>) -> Stateful<Div> {
        let active = self.tab == tab;
        button(name)
            .text_color(rgb(if active { GOLD } else { MUTED }))
            .when(active, |b| {
                b.bg(rgba(GOLD_SOFT)).font_weight(FontWeight::SEMIBOLD)
            })
            .child(name)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.tab = tab;
                this.voices_open = false;
                cx.notify();
            }))
    }
}

fn drag_area() -> Div {
    div()
        .h_full()
        .window_control_area(WindowControlArea::Drag)
        .when(!cfg!(windows), |area| {
            area.on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
        })
}

/// Nút cửa sổ không viền; trên Windows hệ điều hành tự xử lý theo `WindowControlArea`.
fn window_control(
    id: &'static str,
    path: &'static str,
    area: WindowControlArea,
) -> Stateful<Div> {
    let close = matches!(area, WindowControlArea::Close);
    base(id)
        .w(px(44.))
        .h_full()
        .rounded_none()
        .window_control_area(area)
        .hover(move |style| style.bg(rgb(if close { CLOSE_RED } else { HOVER })))
        .when(!cfg!(windows), |control| {
            control.on_click(move |_, window, _| match area {
                WindowControlArea::Min => window.minimize_window(),
                WindowControlArea::Max => window.zoom_window(),
                _ => window.remove_window(),
            })
        })
        .child(icon(path, 14., TEXT))
}
