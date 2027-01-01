//! Thanh công cụ kiêm thanh tiêu đề.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::widgets::{base, button, icon};
use super::{AppView, Tab};
use crate::{
    i18n::t,
    theme::{CLOSE_RED, palette},
};

/// Cạnh của logo trên thanh tiêu đề.
const LOGO_SIZE: f32 = 24.0;

impl AppView {
    pub(super) fn toolbar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let s = t();
        let maximize_icon = if window.is_maximized() {
            "pv/restore.svg"
        } else {
            "pv/square.svg"
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .h(px(40.))
            .bg(rgb(p.panel))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                drag_area()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .child(img(logo_for(window.scale_factor())).size(px(LOGO_SIZE)))
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::BOLD)
                            .child("peaVoice"),
                    ),
            )
            .child(self.tab_button("tab-voices", s.tab_voices, Tab::Voices, cx))
            .child(self.tab_button("tab-cloning", s.tab_cloning, Tab::Cloning, cx))
            .child(drag_area().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .max_w(px(300.))
                    .px_2()
                    .text_xs()
                    .text_color(rgb(p.muted))
                    .when(self.busy, |status| {
                        status.child(
                            div()
                                .size(px(7.))
                                .flex_none()
                                .rounded_full()
                                .bg(rgb(p.accent)),
                        )
                    })
                    .child(div().min_w_0().truncate().child(self.status.clone())),
            )
            .child(
                button("settings")
                    .child(icon("pv/sliders.svg", 15., p.muted))
                    .child(self.config.lang.code())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings_open = !this.settings_open;
                        cx.notify();
                    })),
            )
            .child(
                button("free-ram")
                    .border_1()
                    .border_color(rgb(p.line))
                    .mr_2()
                    .child(icon("pv/chip.svg", 14., p.accent))
                    .child(s.free_ram)
                    .on_click(cx.listener(|this, _, _, cx| this.free_ram(cx))),
            )
            .child(
                div()
                    .flex()
                    .h_full()
                    .child(window_control("min", "pv/minus.svg", WindowControlArea::Min))
                    .child(window_control("max", maximize_icon, WindowControlArea::Max))
                    .child(window_control("close", "pv/x.svg", WindowControlArea::Close)),
            )
    }

    fn tab_button(
        &self,
        id: &'static str,
        name: &'static str,
        tab: Tab,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette();
        let active = self.tab == tab;
        button(id)
            .text_color(rgb(if active { p.accent } else { p.muted }))
            .when(active, |b| {
                b.bg(rgba(p.accent_soft)).font_weight(FontWeight::SEMIBOLD)
            })
            .child(name)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.tab = tab;
                this.settings_open = false;
                cx.notify();
            }))
    }
}

/// Chọn cỡ logo khớp mật độ màn hình để nét nhất.
fn logo_for(scale: f32) -> &'static str {
    match (LOGO_SIZE * scale).ceil() as u32 {
        0..=24 => "pv/logo-24.png",
        25..=32 => "pv/logo-32.png",
        33..=48 => "pv/logo-48.png",
        _ => "pv/logo-64.png",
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
    let p = palette();
    let close = matches!(area, WindowControlArea::Close);
    base(id)
        .group(id)
        .w(px(44.))
        .h_full()
        .rounded_none()
        .window_control_area(area)
        .hover(move |style| style.bg(rgb(if close { CLOSE_RED } else { p.hover })))
        .when(!cfg!(windows), |control| {
            control.on_click(move |_, window, _| match area {
                WindowControlArea::Min => window.minimize_window(),
                WindowControlArea::Max => window.zoom_window(),
                _ => window.remove_window(),
            })
        })
        .child(icon(path, 14., p.text).when(close, |x| {
            // Dấu X trắng trên nền đỏ, kể cả ở giao diện sáng.
            x.group_hover(id, |style| style.text_color(rgb(0xffffff)))
        }))
}
