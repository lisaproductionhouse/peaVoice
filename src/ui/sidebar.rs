//! Cột trái vừa một màn hình: model, giọng / nhân bản, tốc độ, ngắt nghỉ.
//! Chỉ danh sách giọng cuộn bên trong.

use std::path::Path;

use gpui_kit::component::input::Input;
use gpui_kit::component::slider::Slider;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::widgets::{base, button, chip, icon, label, section, spread};
use super::{AppView, FFMPEG_INSTALL, Tab, file_label};
use crate::{
    i18n::{fill, t},
    script,
    theme::palette,
};

const SPEEDS: [f32; 5] = [0.75, 1.0, 1.25, 1.5, 2.0];

impl AppView {
    pub(super) fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let source = match self.tab {
            Tab::Voices => self.voice_section(cx),
            Tab::Cloning => self.clone_section(cx),
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_3()
            .w(px(304.))
            .h_full()
            .p_3()
            .overflow_hidden()
            .bg(rgb(p.panel))
            .border_r_1()
            .border_color(rgb(p.line))
            .child(self.model_section(cx))
            .child(source)
            .child(self.speed_section(cx))
            .child(self.pause_section(cx))
    }

    fn model_section(&self, cx: &mut Context<Self>) -> Div {
        let s = t();
        let models = [
            ("base", "Turbo"),
            ("enhanced", "Enhanced"),
            ("q8", s.q8_lite),
            ("nano", "Nano"),
        ];
        section()
            .gap_1p5()
            .child(label(s.model))
            .child(div().flex().gap_1().children(models.map(|(id, name)| {
                chip(id, name, self.config.model == id)
                    .flex_1()
                    .px_1()
                    .text_xs()
                    .on_click(cx.listener(move |this, _, _, cx| this.set_model(id, cx)))
            })))
    }

    fn voice_section(&self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let s = t();
        let current = self
            .selected_voice()
            .map_or_else(|| self.config.voice.clone(), |v| v.name.clone());
        section()
            .flex_1()
            .min_h_0()
            .gap_1p5()
            .child(
                spread()
                    .child(label(fill(s.voices_title, &[&self.voices.len()])))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.accent))
                                    .child(current),
                            )
                            .child(
                                button("refresh")
                                    .h(px(22.))
                                    .child(icon("pv/refresh.svg", 14., p.muted))
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.refresh_voices(cx)),
                                    ),
                            ),
                    ),
            )
            .child(Input::new(&self.search))
            .child(self.voice_list(cx))
    }

    fn voice_list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette();
        let s = t();
        let query = script::search_key(&self.search.read(cx).value());
        div()
            .id("voice-list")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.surface))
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
                            s.cloned_voice.to_string()
                        } else {
                            v.detail.clone()
                        };
                        button(SharedString::from(format!("voice-{}", v.id)))
                            .justify_between()
                            .when(v.id == self.config.voice, |b| {
                                b.bg(rgba(p.accent_soft)).text_color(rgb(p.accent))
                            })
                            .child(div().truncate().child(v.name.clone()))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .text_color(rgb(p.muted))
                                    .child(note),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_voice(id.clone(), cx)
                            }))
                    }),
            )
    }

    fn clone_section(&self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let s = t();
        let sample = self.sample.as_deref().map(file_label);
        let sample_line = if self.needs_ffmpeg() {
            p.warn
        } else if sample.is_some() {
            p.accent
        } else {
            p.line
        };
        let clones: Vec<_> = self.voices.iter().filter(|v| v.cloned).collect();
        section()
            .flex_1()
            .min_h_0()
            .gap_1p5()
            .child(label(s.sample_title))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .child(
                        base("pick-sample")
                            .flex_1()
                            .min_w_0()
                            .h(px(44.))
                            .px_3()
                            .border_1()
                            .border_dashed()
                            .border_color(rgb(sample_line))
                            .hover(move |style| style.bg(rgb(p.hover)))
                            .child(icon("pv/mic.svg", 16., p.accent))
                            .child(
                                div().min_w_0().truncate().child(
                                    sample
                                        .clone()
                                        .unwrap_or_else(|| s.pick_sample.to_string()),
                                ),
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| this.pick_sample(window, cx)),
                            ),
                    )
                    .when(sample.is_some(), |row| {
                        row.child(
                            button("clear-sample")
                                .child(icon("pv/x.svg", 12., p.muted))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.sample = None;
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .when(self.needs_ffmpeg(), |section| {
                section.child(self.ffmpeg_warning(cx))
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .child(div().flex_1().min_w_0().child(Input::new(&self.clone_name)))
                    .child(
                        base("save-clone")
                            .border_1()
                            .border_color(rgb(p.accent))
                            .text_color(rgb(p.accent))
                            .hover(move |style| style.bg(rgba(p.accent_soft)))
                            .child(s.save_voice)
                            .on_click(cx.listener(|this, _, _, cx| this.save_clone(cx))),
                    ),
            )
            .child(
                chip("denoise", s.denoise, self.config.denoise)
                    .h(px(24.))
                    .text_xs()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.config.denoise = !this.config.denoise;
                        this.config.save();
                        cx.notify();
                    })),
            )
            .child(label(fill(s.saved_voices, &[&clones.len()])))
            .child(
                div()
                    .id("clone-list")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap_1()
                    .overflow_y_scroll()
                    .children(clones.into_iter().map(|voice| {
                        let selected = self.sample.is_none() && voice.id == self.config.voice;
                        let (pick, remove) = (voice.id.clone(), voice.clone());
                        div()
                            .flex()
                            .flex_none()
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
                                    .child(icon("pv/trash.svg", 14., p.muted))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.delete_clone(remove.clone(), window, cx)
                                    })),
                            )
                    })),
            )
    }

    fn ffmpeg_warning(&self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let s = t();
        let extension = self
            .sample
            .as_deref()
            .and_then(Path::extension)
            .map(|ext| ext.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let action = |id: &'static str, text: &'static str| {
            button(id)
                .h(px(24.))
                .text_xs()
                .border_1()
                .border_color(rgb(p.line))
                .child(text)
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_1()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(p.warn))
            .bg(rgba(p.warn_soft))
            .text_xs()
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_1p5()
                    .child(icon("pv/warn.svg", 14., p.warn))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.warn))
                            .child(fill(s.ffmpeg_warning, &[&extension])),
                    ),
            )
            .child(s.ffmpeg_help)
            .child(div().font_family("Consolas").child(FFMPEG_INSTALL))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(
                        action("copy-ffmpeg", s.copy_command).on_click(
                            cx.listener(|this, _, _, cx| this.copy_ffmpeg_command(cx)),
                        ),
                    )
                    .child(
                        action("check-ffmpeg", s.check_again)
                            .on_click(cx.listener(|this, _, _, cx| this.check_ffmpeg(cx))),
                    ),
            )
    }

    fn speed_section(&self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let s = t();
        section()
            .gap_1p5()
            .child(
                spread().child(label(s.speed_title)).child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.accent))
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
                    .text_color(rgb(p.muted))
                    .child(s.slow)
                    .child(s.fast),
            )
    }

    fn pause_section(&self, cx: &mut Context<Self>) -> Div {
        let s = t();
        let custom = self.config.custom_pauses;
        let mode = if custom {
            s.pauses_custom
        } else {
            s.pauses_default
        };
        // Nhãn và thanh trượt cùng một hàng để không làm cột dài thêm.
        let row = |text: String, slider: Slider| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .child(div().w(px(140.)).flex_none().child(text))
                .child(div().flex_1().child(slider))
        };
        section()
            .gap_1p5()
            .child(
                spread().child(label(s.pauses_title)).child(
                    chip("pauses", mode, custom)
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_pauses(cx))),
                ),
            )
            .when(custom, |section| {
                let sentence = format!("{:.2}", self.config.sentence_ms as f32 / 1000.);
                let paragraph = format!("{:.2}", self.config.paragraph_ms as f32 / 1000.);
                section
                    .child(row(
                        fill(s.sentence_gap, &[&sentence]),
                        Slider::new(&self.sentence),
                    ))
                    .child(row(
                        fill(s.paragraph_gap, &[&paragraph]),
                        Slider::new(&self.paragraph),
                    ))
            })
    }
}
