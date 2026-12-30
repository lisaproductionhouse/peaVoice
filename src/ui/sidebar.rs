//! Cột trái: model, giọng / nhân bản, thẻ chèn, tốc độ, ngắt nghỉ.

use gpui_kit::component::input::Input;
use gpui_kit::component::slider::Slider;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::widgets::{base, button, chip, icon, label, section, spread};
use super::{AppView, Tab, file_label};
use crate::{script, theme::*};

const MODELS: [(&str, &str); 4] = [
    ("base", "Turbo"),
    ("enhanced", "Enhanced"),
    ("q8", "Q8 nhẹ"),
    ("nano", "Nano"),
];
const TAGS: [(&str, &str); 4] = [
    ("Cười", "[cười]"),
    ("Thở dài", "[thở dài]"),
    ("Hắng giọng", "[hắng giọng]"),
    ("Nghỉ 1s", "[nghỉ 1s]"),
];
const SPEEDS: [f32; 5] = [0.75, 1.0, 1.25, 1.5, 2.0];

impl AppView {
    pub(super) fn sidebar(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let source = match self.tab {
            Tab::Voices => self.voice_section(cx),
            Tab::Cloning => self.clone_section(cx),
        };
        div()
            .id("sidebar")
            .flex()
            .flex_col()
            .flex_none()
            .gap_4()
            .w(px(304.))
            .h_full()
            .p_3()
            .overflow_y_scroll()
            .bg(rgb(PANEL))
            .border_r_1()
            .border_color(rgb(LINE))
            .child(self.model_section(cx))
            .child(source)
            .child(self.tag_section(cx))
            .child(self.speed_section(cx))
            .child(self.pause_section(cx))
    }

    fn model_section(&self, cx: &mut Context<Self>) -> Div {
        let engine = self.engine_path.as_ref().map_or_else(
            || "Chưa tìm thấy vieneu.exe".to_string(),
            |path| path.display().to_string(),
        );
        section()
            .child(
                spread().child(label("MODEL")).child(
                    button("download")
                        .h(px(22.))
                        .text_xs()
                        .text_color(rgb(GOLD))
                        .child("Tải model")
                        .on_click(cx.listener(|this, _, _, cx| this.download(cx))),
                ),
            )
            .child(div().flex().gap_1().children(MODELS.map(|(id, name)| {
                chip(id, name, self.config.model == id)
                    .flex_1()
                    .px_1()
                    .text_xs()
                    .on_click(cx.listener(move |this, _, _, cx| this.set_model(id, cx)))
            })))
            .child(
                chip("gpu", "Tăng tốc GPU NVIDIA", self.config.gpu)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_gpu(cx))),
            )
            .child(
                spread()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(div().flex_1().min_w_0().truncate().child(engine))
                    .child(
                        button("pick-engine")
                            .h(px(22.))
                            .child("Chọn…")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.pick_engine(window, cx)
                            })),
                    ),
            )
    }

    fn voice_section(&self, cx: &mut Context<Self>) -> Div {
        let voice = self.selected_voice();
        let name = voice.map_or_else(|| self.config.voice.clone(), |v| v.name.clone());
        let detail = voice.map_or_else(String::new, |v| v.detail.clone());
        section()
            .child(
                spread()
                    .child(label(format!("GIỌNG NÓI ({})", self.voices.len())))
                    .child(
                        button("refresh")
                            .h(px(22.))
                            .child(icon("vn/refresh.svg", 14., MUTED))
                            .on_click(cx.listener(|this, _, _, cx| this.refresh_voices(cx))),
                    ),
            )
            .child(
                base("voice-trigger")
                    .h(px(48.))
                    .px_3()
                    .justify_between()
                    .border_1()
                    .border_color(rgb(LINE))
                    .bg(rgb(SURFACE))
                    .hover(|style| style.border_color(rgb(GOLD)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(name),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(MUTED))
                                    .truncate()
                                    .child(detail),
                            ),
                    )
                    .child(icon("vn/down.svg", 16., MUTED))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.voices_open = !this.voices_open;
                        cx.notify();
                    })),
            )
            .when(self.voices_open, |s| {
                s.child(Input::new(&self.search)).child(self.voice_list(cx))
            })
    }

    fn voice_list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let query = script::search_key(&self.search.read(cx).value());
        div()
            .id("voice-list")
            .flex()
            .flex_col()
            .max_h(px(240.))
            .overflow_y_scroll()
            .children(
                self.voices
                    .iter()
                    .filter(|v| {
                        let haystack = format!("{} {} {}", v.name, v.id, v.detail);
                        query.is_empty() || script::search_key(&haystack).contains(&query)
                    })
                    .map(|v| {
                        let id = v.id.clone();
                        let note = if v.cloned {
                            "Giọng clone".to_string()
                        } else {
                            v.detail.clone()
                        };
                        button(SharedString::from(format!("voice-{}", v.id)))
                            .justify_between()
                            .when(v.id == self.config.voice, |b| {
                                b.bg(rgba(GOLD_SOFT)).text_color(rgb(GOLD))
                            })
                            .child(div().truncate().child(v.name.clone()))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .text_color(rgb(MUTED))
                                    .child(note),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_voice(id.clone(), cx)
                            }))
                    }),
            )
    }

    fn clone_section(&self, cx: &mut Context<Self>) -> Div {
        let sample = self.sample.as_deref().map(file_label);
        let clones: Vec<_> = self.voices.iter().filter(|v| v.cloned).collect();
        section()
            .child(label("GIỌNG MẪU"))
            .child(
                base("pick-sample")
                    .h(px(48.))
                    .px_3()
                    .border_1()
                    .border_dashed()
                    .border_color(rgb(if sample.is_some() { GOLD } else { LINE }))
                    .hover(|style| style.bg(rgb(HOVER)))
                    .child(icon("vn/mic.svg", 16., GOLD))
                    .child(
                        div().min_w_0().truncate().child(
                            sample
                                .clone()
                                .unwrap_or_else(|| "Chọn tệp mẫu 3–5 giây".into()),
                        ),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.pick_sample(window, cx))),
            )
            .when(sample.is_some(), |s| {
                s.child(
                    button("clear-sample")
                        .h(px(22.))
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child("Bỏ tệp mẫu")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sample = None;
                            cx.notify();
                        })),
                )
            })
            .child(Input::new(&self.clone_name))
            .child(
                chip("denoise", "Khử nhiễu khi lưu", self.config.denoise).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.config.denoise = !this.config.denoise;
                        this.config.save();
                        cx.notify();
                    },
                )),
            )
            .child(
                base("save-clone")
                    .border_1()
                    .border_color(rgb(GOLD))
                    .text_color(rgb(GOLD))
                    .hover(|style| style.bg(rgba(GOLD_SOFT)))
                    .child("Lưu giọng")
                    .on_click(cx.listener(|this, _, _, cx| this.save_clone(cx))),
            )
            .child(label(format!("GIỌNG ĐÃ LƯU ({})", clones.len())))
            .children(clones.into_iter().map(|voice| {
                let selected = self.sample.is_none() && voice.id == self.config.voice;
                let (pick, remove) = (voice.id.clone(), voice.clone());
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        chip(
                            SharedString::from(format!("clone-{}", voice.id)),
                            voice.name.clone(),
                            selected,
                        )
                        .flex_1()
                        .min_w_0()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_voice(pick.clone(), cx)
                        })),
                    )
                    .child(
                        button(SharedString::from(format!("remove-{}", voice.id)))
                            .child(icon("vn/trash.svg", 14., MUTED))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.delete_clone(remove.clone(), window, cx)
                            })),
                    )
            }))
    }

    fn tag_section(&self, cx: &mut Context<Self>) -> Div {
        section().child(label("CHÈN VÀO CÂU")).child(
            div()
                .flex()
                .flex_wrap()
                .gap_1p5()
                .children(TAGS.map(|(name, tag)| {
                    button(tag)
                        .border_1()
                        .border_color(rgb(LINE))
                        .child(icon("vn/plus.svg", 12., GOLD))
                        .child(name)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.insert_tag(tag, window, cx)
                        }))
                })),
        )
    }

    fn speed_section(&self, cx: &mut Context<Self>) -> Div {
        section()
            .child(
                spread().child(label("TỐC ĐỘ ĐỌC")).child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(GOLD))
                        .child(format!("{:.2}×", self.config.speed)),
                ),
            )
            .child(div().flex().gap_1().children(SPEEDS.map(|speed| {
                chip(
                    SharedString::from(format!("speed-{speed}")),
                    format!("{speed}×"),
                    (self.config.speed - speed).abs() < 0.01,
                )
                .flex_1()
                .px_0()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_speed(speed, window, cx)
                }))
            })))
            .child(Slider::new(&self.speed))
            .child(
                spread()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child("Chậm 0.5×")
                    .child("Nhanh 3×"),
            )
    }

    fn pause_section(&self, cx: &mut Context<Self>) -> Div {
        let custom = self.config.custom_pauses;
        let mode = if custom { "Tuỳ chỉnh" } else { "Mặc định" };
        section()
            .child(
                spread().child(label("NGẮT NGHỈ")).child(
                    chip("pauses", mode, custom)
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_pauses(cx))),
                ),
            )
            .when(custom, |s| {
                let sentence = self.config.sentence_ms as f32 / 1000.;
                let paragraph = self.config.paragraph_ms as f32 / 1000.;
                s.child(format!("Giữa câu: {sentence:.2}s"))
                    .child(Slider::new(&self.sentence))
                    .child(format!("Giữa đoạn: {paragraph:.2}s"))
                    .child(Slider::new(&self.paragraph))
            })
    }
}
