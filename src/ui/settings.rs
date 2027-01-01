//! Bảng tuỳ chọn dưới thanh công cụ: vieneu.exe, giao diện, màu nhấn, ngôn ngữ.

use gpui_kit::*;

use super::AppView;
use super::widgets::{base, button, card, chip, label};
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
        let engine = self.engine_path.as_ref().map_or_else(
            || s.engine_missing.to_string(),
            |path| path.display().to_string(),
        );
        card()
            .absolute()
            .top(px(6.))
            .right(px(8.))
            .w(px(300.))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(label("vieneu.exe"))
            .child(div().text_xs().text_color(rgb(p.muted)).child(engine))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(
                        button("pick-engine")
                            .flex_1()
                            .border_1()
                            .border_color(rgb(p.line))
                            .child(s.choose)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.pick_engine(window, cx)
                            })),
                    )
                    .child(
                        button("download")
                            .flex_1()
                            .border_1()
                            .border_color(rgb(p.line))
                            .child(s.download_model)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings_open = false;
                                this.download(false, cx);
                            })),
                    ),
            )
            .child(
                chip("gpu", s.gpu, self.config.gpu)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_gpu(cx))),
            )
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
