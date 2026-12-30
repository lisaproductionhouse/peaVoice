//! Vùng chính: soạn văn bản, lưu thành, tạo giọng, bản ghi gần đây.

use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::widgets::{base, button, card, icon, label, spread};
use super::{AppView, file_label};
use crate::{config::Record, theme::*};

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
        div()
            .flex()
            .flex_none()
            .items_start()
            .gap_2()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(DANGER))
            .bg(rgba(DANGER_SOFT))
            .text_color(rgb(DANGER))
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
                    .child(icon("vn/x.svg", 12., DANGER))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.error = None;
                        cx.notify();
                    })),
            )
    }

    fn editor(&self, cx: &mut Context<Self>) -> Div {
        let chars = self.text.read(cx).value().chars().count();
        let folder = match &self.config.output_dir {
            Some(dir) => file_label(dir),
            None => "Thư mục chính".to_string(),
        };
        card()
            .flex_1()
            .min_h_0()
            .child(
                spread().child(label("VĂN BẢN")).child(
                    button("import")
                        .text_color(rgb(GOLD))
                        .child(icon("vn/upload.svg", 14., GOLD))
                        .child("Nhập từ tệp .txt")
                        .on_click(cx.listener(|this, _, window, cx| this.import_txt(window, cx))),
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
                    .child(icon("vn/save.svg", 16., MUTED))
                    .child(div().text_color(rgb(MUTED)).child("Lưu thành"))
                    .child(
                        button("pick-dir")
                            .max_w(px(220.))
                            .border_1()
                            .border_color(rgb(LINE))
                            .child(icon("vn/folder.svg", 14., GOLD))
                            .child(div().min_w_0().truncate().child(folder))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.pick_output_dir(window, cx)
                            })),
                    )
                    .when(self.config.output_dir.is_some(), |row| {
                        row.child(
                            button("reset-dir")
                                .child(icon("vn/x.svg", 12., MUTED))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.config.output_dir = None;
                                    this.config.save();
                                    cx.notify();
                                })),
                        )
                    })
                    .child(div().text_color(rgb(MUTED)).child("/"))
                    .child(div().flex_1().min_w_0().child(Input::new(&self.file_name)))
                    .child(div().text_color(rgb(MUTED)).child(".wav")),
            )
            .child(
                spread()
                    .child(div().text_xs().text_color(rgb(MUTED)).child(format!(
                        "{chars} ký tự · tự lưu vào bản ghi gần đây · chạy trên máy"
                    )))
                    .child(self.action_button(cx)),
            )
    }

    fn action_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        if self.generating {
            base("stop")
                .h(px(42.))
                .px_6()
                .border_1()
                .border_color(rgb(DANGER))
                .text_color(rgb(DANGER))
                .hover(|style| style.bg(rgba(DANGER_SOFT)))
                .child(icon("vn/stop.svg", 14., DANGER))
                .child("Dừng")
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
        } else {
            base("generate")
                .h(px(42.))
                .px_6()
                .bg(rgb(GOLD))
                .text_color(rgb(ON_GOLD))
                .font_weight(FontWeight::SEMIBOLD)
                .hover(|style| style.bg(rgb(GOLD_HOVER)))
                .when(self.busy, |b| b.opacity(0.5))
                .child(icon("vn/play.svg", 14., ON_GOLD))
                .child("Tạo và phát")
                .on_click(cx.listener(|this, _, _, cx| this.generate(cx)))
        }
    }

    fn history_panel(&self, cx: &mut Context<Self>) -> Div {
        let dir = self.config.output_dir();
        let dir_label = dir.display().to_string();
        card()
            .h(px(232.))
            .child(
                spread()
                    .child(label(format!("BẢN GHI GẦN ĐÂY ({})", self.history.len())))
                    .child(
                        button("open-library")
                            .max_w(px(420.))
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(icon("vn/folder.svg", 14., MUTED))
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
                        list.child(
                            div()
                                .text_color(rgb(MUTED))
                                .child("Chưa có bản ghi nào. Bấm “Tạo và phát” để bắt đầu."),
                        )
                    })
                    .children(
                        self.history
                            .iter()
                            .map(|record| self.history_row(record, cx)),
                    ),
            )
    }

    fn history_row(&self, record: &Record, cx: &mut Context<Self>) -> Div {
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
                    .border_color(rgb(if playing { GOLD } else { LINE }))
                    .hover(|style| style.border_color(rgb(GOLD)))
                    .child(icon(
                        if playing { "vn/stop.svg" } else { "vn/play.svg" },
                        13.,
                        GOLD,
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
                            .text_color(rgb(MUTED))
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
                    .child(icon("vn/folder.svg", 15., MUTED))
                    .on_click(cx.listener(move |this, _, _, cx| this.reveal(id, cx))),
            )
            .child(
                button(("delete", key))
                    .child(icon("vn/trash.svg", 15., MUTED))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.delete_record(id, window, cx)
                    })),
            )
    }
}
