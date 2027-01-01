//! Vùng chính: soạn văn bản, lưu thành, tạo giọng, bản ghi gần đây.

use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::widgets::{base, button, card, icon, label, spread};
use super::{AppView, file_label};

/// Thẻ chèn vào văn bản luôn là tiếng Việt vì engine chỉ hiểu dạng này.
const TAGS: [&str; 4] = ["[cười]", "[thở dài]", "[hắng giọng]", "[nghỉ 1s]"];
use crate::{
    config::Record,
    i18n::{fill, t},
    theme::palette,
};

impl AppView {
    pub(super) fn content(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap_3()
            .p_3()
            .when_some(self.error.clone(), |content, error| {
                content.child(self.error_banner(error, cx))
            })
            .child(self.editor(cx))
            .child(self.history_panel(cx))
    }

    fn error_banner(&self, error: SharedString, cx: &mut Context<Self>) -> Div {
        let p = palette();
        div()
            .flex()
            .flex_none()
            .items_start()
            .gap_2()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(p.danger))
            .bg(rgba(p.danger_soft))
            .text_color(rgb(p.danger))
            .child(
                div()
                    .id("error-text")
                    .flex_1()
                    .min_w_0()
                    .max_h(px(96.))
                    .overflow_y_scroll()
                    .child(error),
            )
            .child(
                button("dismiss")
                    .h(px(22.))
                    .child(icon("pv/x.svg", 12., p.danger))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.error = None;
                        cx.notify();
                    })),
            )
    }

    fn editor(&self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let s = t();
        let chars = self.text.read(cx).value().chars().count();
        let folder = match &self.config.output_dir {
            Some(dir) => file_label(dir),
            None => s.default_folder.to_string(),
        };
        card()
            .flex_1()
            .min_h_0()
            .child(
                spread()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .min_w_0()
                            .child(div().mr_2().child(label(s.text_title)))
                            .children(TAGS.into_iter().zip(s.tag_names).map(|(tag, name)| {
                                button(tag)
                                    .h(px(24.))
                                    .px_2()
                                    .text_xs()
                                    .border_1()
                                    .border_color(rgb(p.line))
                                    .child(icon("pv/plus.svg", 11., p.accent))
                                    .child(name)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.insert_tag(tag, window, cx)
                                    }))
                            })),
                    )
                    .child(
                        button("import")
                            .text_color(rgb(p.accent))
                            .child(icon("pv/upload.svg", 14., p.accent))
                            .child(s.import_txt)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.import_txt(window, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(120.))
                    .child(Textarea::new(&self.text).h(relative(1.))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon("pv/save.svg", 16., p.muted))
                    .child(div().text_color(rgb(p.muted)).child(s.save_as))
                    .child(
                        button("pick-dir")
                            .max_w(px(220.))
                            .border_1()
                            .border_color(rgb(p.line))
                            .child(icon("pv/folder.svg", 14., p.accent))
                            .child(div().min_w_0().truncate().child(folder))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.pick_output_dir(window, cx)
                            })),
                    )
                    .when(self.config.output_dir.is_some(), |row| {
                        row.child(
                            button("reset-dir")
                                .child(icon("pv/x.svg", 12., p.muted))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.config.output_dir = None;
                                    this.config.save();
                                    cx.notify();
                                })),
                        )
                    })
                    .child(div().text_color(rgb(p.muted)).child("/"))
                    .child(div().flex_1().min_w_0().child(Input::new(&self.file_name)))
                    .child(div().text_color(rgb(p.muted)).child(".wav")),
            )
            .child(
                spread()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.muted))
                            .child(fill(s.summary, &[&chars])),
                    )
                    .child(self.action_button(cx)),
            )
    }

    fn action_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette();
        let s = t();
        if self.generating || self.downloading {
            base("stop")
                .h(px(42.))
                .px_6()
                .border_1()
                .border_color(rgb(p.danger))
                .text_color(rgb(p.danger))
                .hover(move |style| style.bg(rgba(p.danger_soft)))
                .child(icon("pv/stop.svg", 14., p.danger))
                .child(s.stop)
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
        } else {
            base("generate")
                .h(px(42.))
                .px_6()
                .bg(rgb(p.accent_fill))
                .text_color(rgb(p.on_accent))
                .font_weight(FontWeight::SEMIBOLD)
                .hover(move |style| style.bg(rgb(p.accent_hover)))
                .when(self.busy, |b| b.opacity(0.5))
                .child(icon("pv/play.svg", 14., p.on_accent))
                .child(s.generate)
                .on_click(cx.listener(|this, _, window, cx| this.request_generate(window, cx)))
        }
    }

    fn history_panel(&self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let s = t();
        let dir = self.config.output_dir();
        let dir_label = dir.display().to_string();
        card()
            .h(px(232.))
            .child(
                spread()
                    .child(label(fill(s.recent_title, &[&self.history.len()])))
                    .child(
                        button("open-library")
                            .max_w(px(420.))
                            .text_xs()
                            .text_color(rgb(p.muted))
                            .child(icon("pv/folder.svg", 14., p.muted))
                            .child(div().min_w_0().truncate().child(dir_label))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                let _ = std::fs::create_dir_all(&dir);
                                cx.open_with_system(&dir);
                            })),
                    ),
            )
            .child(
                div()
                    .id("history")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when(self.history.is_empty(), |list| {
                        list.child(div().text_color(rgb(p.muted)).child(s.recent_empty))
                    })
                    .children(
                        self.history
                            .iter()
                            .map(|record| self.history_row(record, cx)),
                    ),
            )
    }

    fn history_row(&self, record: &Record, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let id = record.id;
        let key = id as usize;
        let playing = self.playing == Some(id);
        let seconds = record.seconds.round() as u64;
        let time = chrono::DateTime::from_timestamp_millis(id as i64)
            .map(|t| t.with_timezone(&chrono::Local).format("%d/%m %H:%M").to_string())
            .unwrap_or_default();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .py_1()
            .child(
                base(("play", key))
                    .size(px(32.))
                    .px_0()
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(if playing { p.accent } else { p.line }))
                    .hover(move |style| style.border_color(rgb(p.accent)))
                    .child(icon(
                        if playing { "pv/stop.svg" } else { "pv/play.svg" },
                        13.,
                        p.accent,
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| this.play(id, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(record.title.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.muted))
                            .truncate()
                            .child(format!(
                                "{} · {}:{:02} · {time}",
                                record.voice,
                                seconds / 60,
                                seconds % 60
                            )),
                    ),
            )
            .child(
                button(("reveal", key))
                    .child(icon("pv/folder.svg", 15., p.muted))
                    .on_click(cx.listener(move |this, _, _, cx| this.reveal(id, cx))),
            )
            .child(
                button(("delete", key))
                    .child(icon("pv/trash.svg", 15., p.muted))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.delete_record(id, window, cx)
                    })),
            )
    }
}
