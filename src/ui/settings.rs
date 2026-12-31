//! Bảng nhỏ dưới thanh công cụ: Sáng/Tối, màu nhấn, ngôn ngữ.

use gpui_kit::*;

use super::AppView;
use super::widgets::{base, card, chip, label};
use crate::{
    i18n::{Lang, t},
    theme::{Accent, Mode, palette},
};

impl AppView {
    /// Lớp phủ bên dưới thanh công cụ: bấm ra ngoài bảng là đóng.
    pub(super) fn settings_overlay(&self, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .top(px(40.))
            .left_0()
            .right_0()
            .bottom_0()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.settings_open = false;
                    cx.notify();
                }),
            )
            .child(self.settings_panel(cx))
    }

    fn settings_panel(&self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let s = t();
        let mode = self.config.mode;
        let accent_name = s.accent_names[self.config.accent as usize];
        card()
            .absolute()
            .top(px(6.))
            .right(px(8.))
            .w(px(264.))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(label(s.theme))
            .child(div().flex().gap_1().children(
                [(Mode::Dark, s.dark), (Mode::Light, s.light)].map(|(choice, name)| {
                    chip(("mode", choice as usize), name, mode == choice)
                        .flex_1()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_theme(choice, this.config.accent, cx)
                        }))
                }),
            ))
            .child(label(format!("{}: {accent_name}", s.accent)))
            .child(div().flex().justify_between().children(Accent::ALL.map(|accent| {
                let selected = accent == self.config.accent;
                base(("accent", accent as usize))
                    .size(px(32.))
                    .px_0()
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(if selected { p.text } else { p.panel }))
                    .child(
                        div()
                            .size(px(20.))
                            .rounded_full()
                            .bg(rgb(accent.swatch(mode))),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_theme(this.config.mode, accent, cx)
                    }))
            })))
            .child(label(s.language))
            .child(div().flex().gap_1().children(Lang::ALL.map(|lang| {
                chip(("lang", lang as usize), lang.code(), lang == self.config.lang)
                    .flex_1()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_language(lang, window, cx)
                    }))
            })))
    }
}
