//! Trạng thái màn hình chính và các thao tác.

mod content;
mod settings;
mod sidebar;
mod toolbar;
mod widgets;

use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use futures::{StreamExt as _, channel::mpsc};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::{
    audio,
    config::{self, Config, Record},
    engine::{self, Engine, Job, Launch, Source, Voice},
    i18n::{self, Lang, fill, t},
    script::{self, Pauses},
    theme::{self, Accent, Mode},
};

const AUDIO_EXTENSIONS: [&str; 5] = ["wav", "mp3", "m4a", "ogg", "flac"];
const FFMPEG_INSTALL: &str = "winget install Gyan.FFmpeg";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Voices,
    Cloning,
}

pub struct AppView {
    engine: Engine,
    engine_path: Option<PathBuf>,
    config: Config,
    history: Vec<Record>,
    voices: Vec<Voice>,
    settings_open: bool,
    sample: Option<PathBuf>,
    has_ffmpeg: bool,
    tab: Tab,
    busy: bool,
    generating: bool,
    downloading: bool,
    cancelled: bool,
    status: SharedString,
    error: Option<SharedString>,
    playing: Option<u64>,
    play_epoch: u64,
    text: Entity<TextareaState>,
    file_name: Entity<InputState>,
    search: Entity<InputState>,
    clone_name: Entity<InputState>,
    speed: Entity<SliderState>,
    sentence: Entity<SliderState>,
    paragraph: Entity<SliderState>,
    input_subscriptions: [Subscription; 2],
    _subscriptions: Vec<Subscription>,
}

impl AppView {
    pub fn new(engine: Engine, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config = Config::load();
        let engine_path = engine::find_engine(config.engine_path.as_deref());
        let has_ffmpeg = engine::has_ffmpeg(engine_path.as_deref());

        let values = [
            "Xin chào, đây là peaVoice đang đọc ngay trên máy của bạn.".to_string(),
            String::new(),
            String::new(),
            String::new(),
        ];
        let (text, file_name, search, clone_name) = new_inputs(values, window, cx);
        let input_subscriptions = Self::watch_inputs(&text, &search, cx);

        let slider = |cx: &mut Context<Self>, min: f32, max: f32, step: f32, value: f32| {
            cx.new(|_| {
                SliderState::new()
                    .min(min)
                    .max(max)
                    .step(step)
                    .default_value(value)
            })
        };
        let speed = slider(cx, 0.5, 3.0, 0.05, config.speed);
        let sentence = slider(cx, 0.0, 2000.0, 50.0, config.sentence_ms as f32);
        let paragraph = slider(cx, 0.0, 4000.0, 50.0, config.paragraph_ms as f32);

        let subscriptions = vec![
            cx.subscribe(&speed, |this, _, event: &SliderEvent, cx| {
                if let SliderEvent::Change(value) = event {
                    this.config.speed = value.end();
                    cx.notify();
                }
            }),
            cx.subscribe(&sentence, |this, _, event: &SliderEvent, cx| {
                if let SliderEvent::Change(value) = event {
                    this.config.sentence_ms = value.end() as u32;
                    cx.notify();
                }
            }),
            cx.subscribe(&paragraph, |this, _, event: &SliderEvent, cx| {
                if let SliderEvent::Change(value) = event {
                    this.config.paragraph_ms = value.end() as u32;
                    cx.notify();
                }
            }),
        ];

        let mut view = Self {
            engine,
            engine_path,
            config,
            history: config::load_history(),
            voices: vec![Voice {
                id: "hai_dang".into(),
                name: "Hải Đăng".into(),
                detail: "Tự nhiên".into(),
                cloned: false,
            }],
            settings_open: false,
            sample: None,
            has_ffmpeg,
            tab: Tab::Voices,
            busy: false,
            generating: false,
            downloading: false,
            cancelled: false,
            status: t().ready.into(),
            error: None,
            playing: None,
            play_epoch: 0,
            text,
            file_name,
            search,
            clone_name,
            speed,
            sentence,
            paragraph,
            input_subscriptions,
            _subscriptions: subscriptions,
        };
        if view.engine_path.is_none() {
            view.error = Some(t().no_engine.into());
            view.settings_open = true;
        }
        view.refresh_voices(cx);
        view
    }

    fn watch_inputs(
        text: &Entity<TextareaState>,
        search: &Entity<InputState>,
        cx: &mut Context<Self>,
    ) -> [Subscription; 2] {
        [
            cx.subscribe(text, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(search, |_, _, _: &InputEvent, cx| cx.notify()),
        ]
    }

    fn set_language(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<Self>) {
        if self.config.lang == lang {
            return;
        }
        self.config.lang = lang;
        self.config.save();
        i18n::set(lang);
        // Tạo lại ô nhập để đổi chữ gợi ý, giữ nguyên nội dung đang gõ.
        let values = [
            self.text.read(cx).value().to_string(),
            self.file_name.read(cx).value().to_string(),
            self.search.read(cx).value().to_string(),
            self.clone_name.read(cx).value().to_string(),
        ];
        (self.text, self.file_name, self.search, self.clone_name) = new_inputs(values, window, cx);
        self.input_subscriptions = Self::watch_inputs(&self.text, &self.search, cx);
        if !self.busy {
            self.status = t().ready.into();
        }
        self.error = self.engine_path.is_none().then(|| t().no_engine.into());
        cx.notify();
    }

    fn set_theme(&mut self, mode: Mode, accent: Accent, cx: &mut Context<Self>) {
        self.config.mode = mode;
        self.config.accent = accent;
        self.config.save();
        theme::apply(mode, accent, cx);
        cx.notify();
    }

    fn launch(&self) -> Option<Launch> {
        Some(Launch {
            exe: self.engine_path.clone()?,
            model: self.config.model.clone(),
            gpu: self.config.gpu,
            idle_secs: self.config.idle_timeout_secs,
        })
    }

    fn require_launch(&mut self, cx: &mut Context<Self>) -> Option<Launch> {
        let launch = self.launch();
        if launch.is_none() {
            self.warn(t().no_engine, cx);
        }
        launch
    }

    fn warn(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.error = Some(message.into());
        cx.notify();
    }

    fn fail(&mut self, error: anyhow::Error) {
        self.status = t().failed.into();
        self.error = Some(format!("{error:#}").into());
    }

    fn selected_voice(&self) -> Option<&Voice> {
        self.voices.iter().find(|v| v.id == self.config.voice)
    }

    /// Tệp mẫu đang chọn không phải WAV mà máy lại chưa có ffmpeg.
    fn needs_ffmpeg(&self) -> bool {
        !self.has_ffmpeg
            && self
                .sample
                .as_deref()
                .is_some_and(|sample| !has_extension(sample, &["wav"]))
    }

    fn check_ffmpeg(&mut self, cx: &mut Context<Self>) {
        self.has_ffmpeg = engine::has_ffmpeg(self.engine_path.as_deref());
        self.status = if self.has_ffmpeg {
            t().ffmpeg_found
        } else {
            t().ffmpeg_still_missing
        }
        .into();
        cx.notify();
    }

    fn copy_ffmpeg_command(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(FFMPEG_INSTALL.to_string()));
        self.status = t().command_copied.into();
        cx.notify();
    }

    fn refresh_voices(&mut self, cx: &mut Context<Self>) {
        let Some(launch) = self.launch() else {
            return;
        };
        background(
            cx,
            move |_| engine::list_voices(&launch),
            |this, result, cx| match result {
                Ok(voices) if !voices.is_empty() => {
                    if !voices.iter().any(|v| v.id == this.config.voice) {
                        let fallback = voices.iter().find(|v| v.id == "hai_dang");
                        this.config.voice = fallback.unwrap_or(&voices[0]).id.clone();
                    }
                    this.voices = voices;
                }
                Ok(_) => this.warn(t().no_voices, cx),
                Err(error) => {
                    this.warn(fill(t().voices_failed, &[&format!("{error:#}")]), cx)
                }
            },
        );
    }

    fn select_voice(&mut self, id: String, cx: &mut Context<Self>) {
        self.config.voice = id;
        self.sample = None;
        self.config.save();
        cx.notify();
    }

    /// Đổi model, GPU hay đường dẫn thì phải khởi động lại worker.
    fn apply_engine_change(&mut self, cx: &mut Context<Self>) {
        self.config.save();
        self.engine.release();
        self.refresh_voices(cx);
        cx.notify();
    }

    fn set_model(&mut self, model: &str, cx: &mut Context<Self>) {
        if self.busy || self.config.model == model {
            return;
        }
        self.config.model = model.to_string();
        self.apply_engine_change(cx);
    }

    fn toggle_gpu(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.config.gpu = !self.config.gpu;
        self.apply_engine_change(cx);
    }

    fn set_speed(&mut self, value: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.config.speed = value;
        self.speed
            .update(cx, |state, cx| state.set_value(value, window, cx));
        self.config.save();
        cx.notify();
    }

    fn toggle_pauses(&mut self, cx: &mut Context<Self>) {
        self.config.custom_pauses = !self.config.custom_pauses;
        self.config.save();
        cx.notify();
    }

    fn insert_tag(&mut self, tag: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.text.update(cx, |state, cx| {
            state.focus(window, cx);
            state.insert(tag, window, cx);
        });
        cx.notify();
    }

    fn import_txt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        pick_path(window, cx, false, |this, path, window, cx| {
            this.load_txt(&path, window, cx)
        });
    }

    fn load_txt(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let content = std::fs::read(path)
            .ok()
            .and_then(|bytes| script::decode_text(&bytes));
        match content {
            Some(content) => {
                self.error = None;
                self.text
                    .update(cx, |state, cx| state.set_value(content, window, cx));
                cx.notify();
            }
            None => self.warn(t().bad_text_file, cx),
        }
    }

    fn pick_engine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        pick_path(window, cx, false, |this, path, _, cx| {
            this.engine_path = Some(path.clone());
            this.config.engine_path = Some(path);
            this.has_ffmpeg = engine::has_ffmpeg(this.engine_path.as_deref());
            this.error = None;
            this.apply_engine_change(cx);
        });
    }

    fn pick_output_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        pick_path(window, cx, true, |this, path, _, _| {
            this.config.output_dir = Some(path);
            this.config.save();
        });
    }

    fn pick_sample(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        pick_path(window, cx, false, |this, path, window, cx| {
            if !has_extension(&path, &AUDIO_EXTENSIONS) {
                return this.warn(t().bad_audio_type, cx);
            }
            if this.clone_name.read(cx).value().trim().is_empty() {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                this.clone_name
                    .update(cx, |state, cx| state.set_value(stem, window, cx));
            }
            // Dò lại ffmpeg ngay lúc chọn để cảnh báo sớm.
            this.has_ffmpeg = engine::has_ffmpeg(this.engine_path.as_deref());
            this.sample = Some(path);
        });
    }

    fn save_clone(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(sample) = self.sample.clone() else {
            return self.warn(t().need_sample, cx);
        };
        let Some(launch) = self.require_launch(cx) else {
            return;
        };
        let mut name = self.clone_name.read(cx).value().trim().to_string();
        if name.is_empty() {
            name = t().my_voice.into();
        }
        let mut base_id = script::slugify(&name);
        if base_id.is_empty() {
            base_id = "giong_clone".into();
        }
        // Không đè lên giọng đang có.
        let mut id = base_id.clone();
        let mut n = 2;
        while self.voices.iter().any(|v| v.id == id) {
            id = format!("{base_id}_{n}");
            n += 1;
        }
        let denoise = self.config.denoise;
        let saved = id.clone();
        self.busy = true;
        self.error = None;
        self.status = t().saving_voice.into();
        background(
            cx,
            move |_| engine::enroll(&launch, &sample, &id, &name, denoise),
            move |this, result, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        this.status = t().voice_saved.into();
                        this.sample = None;
                        this.config.voice = saved;
                        this.config.save();
                        this.refresh_voices(cx);
                    }
                    Err(error) => this.fail(error),
                }
            },
        );
        cx.notify();
    }

    fn delete_clone(&mut self, voice: Voice, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(launch) = self.require_launch(cx) else {
            return;
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            t().delete_voice_title,
            Some(&voice.name),
            &[t().delete, t().cancel],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if !matches!(answer.await, Ok(0)) {
                return;
            }
            let _ = this.update(cx, |_, cx| {
                let id = voice.id;
                background(
                    cx,
                    move |_| engine::delete_voice(&launch, &id),
                    |this, result, cx| match result {
                        Ok(()) => this.refresh_voices(cx),
                        Err(error) => this.fail(error),
                    },
                );
            });
        })
        .detach();
    }

    /// Tải model đang chọn; `then_generate` thì tạo giọng luôn khi tải xong.
    fn download(&mut self, then_generate: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(launch) = self.require_launch(cx) else {
            return;
        };
        self.busy = true;
        self.downloading = true;
        self.cancelled = false;
        self.error = None;
        self.status = t().downloading.into();
        let engine = self.engine.clone();
        background(
            cx,
            move |progress| {
                engine.download(&launch, &mut |line| progress(line.to_string()))
            },
            move |this, result, cx| {
                this.busy = false;
                this.downloading = false;
                match result {
                    Ok(()) => {
                        this.status = t().downloaded.into();
                        this.refresh_voices(cx);
                        if then_generate {
                            this.generate(cx);
                        }
                    }
                    Err(_) if this.cancelled => this.status = t().stopped.into(),
                    Err(error) => this.fail(error),
                }
            },
        );
        cx.notify();
    }

    /// Bấm "Tạo và phát": model chưa tải thì hỏi trước.
    fn request_generate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        match self.launch() {
            Some(launch) if !engine::model_installed(&launch.exe, &launch.model) => {
                self.offer_download(window, cx)
            }
            _ => self.generate(cx),
        }
    }

    fn offer_download(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let s = t();
        let title = fill(s.model_missing_title, &[&model_name(&self.config.model)]);
        let detail = if self.config.model == "enhanced" {
            s.enhanced_detail
        } else {
            s.model_missing_detail
        };
        // "Cứ tạo thử" phòng khi model nằm ở chỗ app không dò ra.
        let answer = window.prompt(
            PromptLevel::Info,
            &title,
            Some(detail),
            &[s.download_now, s.try_anyway, s.cancel],
            cx,
        );
        cx.spawn(async move |this, cx| {
            let Ok(choice) = answer.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| match choice {
                0 => this.download(true, cx),
                1 => this.generate(cx),
                _ => {}
            });
        })
        .detach();
    }

    fn generate(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let text = self.text.read(cx).value().to_string();
        let pauses = if self.config.custom_pauses {
            Pauses {
                split_sentences: true,
                sentence_ms: self.config.sentence_ms,
                paragraph_ms: self.config.paragraph_ms,
            }
        } else {
            Pauses::AUTO
        };
        let plan = script::plan(&text, pauses);
        if plan.scenes.is_empty() {
            return self.warn(t().need_text, cx);
        }
        let selected = self.selected_voice();
        let voice_name = selected.map_or_else(|| self.config.voice.clone(), |v| v.name.clone());
        let is_clone = selected.is_some_and(|v| v.cloned);
        let sample = self.sample.clone();
        let (source, voice) = match (self.tab, sample) {
            (Tab::Cloning, Some(sample)) => {
                let label = fill(t().sample_label, &[&file_label(&sample)]);
                (Source::Sample(sample), label)
            }
            (Tab::Cloning, None) if !is_clone => {
                return self.warn(t().need_clone_source, cx);
            }
            _ => (Source::Voice(self.config.voice.clone()), voice_name),
        };
        let Some(launch) = self.require_launch(cx) else {
            return;
        };
        let dir = self.config.output_dir();
        if let Err(error) = std::fs::create_dir_all(&dir) {
            return self.warn(fill(t().folder_failed, &[&error]), cx);
        }
        let id = now_millis();
        let name = self.file_name.read(cx).value().to_string();
        let record = Record {
            id,
            title: script::title_of(&text, 90),
            voice,
            path: script::output_path(&dir, &name, &text),
            seconds: 0.0,
        };
        let job = Job {
            launch,
            plan,
            source,
            speed: self.config.speed,
            work_dir: config::data_dir().join("tmp").join(id.to_string()),
        };
        self.stop_playback();
        self.busy = true;
        self.generating = true;
        self.cancelled = false;
        self.error = None;
        self.status = t().preparing.into();
        self.config.save();
        let engine = self.engine.clone();
        background(
            cx,
            move |progress| {
                let result = engine.synthesize(&job, progress).and_then(|clip| {
                    audio::write_wav(&record.path, &clip)?;
                    Ok(Record {
                        seconds: clip.seconds(),
                        ..record
                    })
                });
                let _ = std::fs::remove_dir_all(&job.work_dir);
                result
            },
            |this, result, cx| {
                this.busy = false;
                this.generating = false;
                match result {
                    Ok(record) => {
                        let id = record.id;
                        this.status =
                            fill(t().saved_file, &[&file_label(&record.path)]).into();
                        this.history.insert(0, record);
                        this.history.truncate(200);
                        config::save_history(&this.history);
                        this.play(id, cx);
                    }
                    Err(_) if this.cancelled => this.status = t().stopped.into(),
                    Err(error) => this.fail(error),
                }
            },
        );
        cx.notify();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.cancelled = true;
        self.engine.cancel();
        self.status = t().stopping.into();
        cx.notify();
    }

    fn free_ram(&mut self, cx: &mut Context<Self>) {
        let released = if self.generating {
            self.cancelled = true;
            self.engine.cancel()
        } else {
            self.engine.release()
        };
        self.status = if released {
            t().ram_freed
        } else {
            t().ram_idle
        }
        .into();
        cx.notify();
    }

    /// Phát bản ghi; bấm lại vào bản đang phát thì dừng.
    fn play(&mut self, id: u64, cx: &mut Context<Self>) {
        let was_playing = self.playing == Some(id);
        self.stop_playback();
        let found = self
            .history
            .iter()
            .find(|r| r.id == id)
            .map(|r| (r.path.clone(), r.seconds));
        if let (false, Some((path, seconds))) = (was_playing, found) {
            match audio::play(&path) {
                Ok(()) => {
                    self.playing = Some(id);
                    let epoch = self.play_epoch;
                    let length = Duration::from_secs_f32(seconds.max(0.1) + 0.3);
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(length).await;
                        let _ = this.update(cx, |this, cx| {
                            if this.play_epoch == epoch {
                                this.playing = None;
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                }
                Err(error) => self.warn(fill(t().play_failed, &[&error]), cx),
            }
        }
        cx.notify();
    }

    fn stop_playback(&mut self) {
        audio::stop();
        self.playing = None;
        self.play_epoch += 1;
    }

    fn reveal(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(record) = self.history.iter().find(|r| r.id == id) {
            cx.reveal_path(&record.path);
        }
    }

    fn delete_record(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(record) = self.history.iter().find(|r| r.id == id) else {
            return;
        };
        let detail = record.path.display().to_string();
        let answer = window.prompt(
            PromptLevel::Warning,
            t().delete_record_title,
            Some(&detail),
            &[t().delete, t().cancel],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if matches!(answer.await, Ok(0)) {
                let _ = this.update(cx, |this, cx| this.remove_record(id, cx));
            }
        })
        .detach();
    }

    fn remove_record(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(index) = self.history.iter().position(|r| r.id == id) else {
            return;
        };
        if self.playing == Some(id) {
            self.stop_playback();
        }
        let record = self.history.remove(index);
        if let Err(error) = std::fs::remove_file(&record.path) {
            if error.kind() != std::io::ErrorKind::NotFound {
                self.warn(fill(t().delete_failed, &[&error]), cx);
            }
        }
        config::save_history(&self.history);
        cx.notify();
    }
}

impl Drop for AppView {
    fn drop(&mut self) {
        self.config.save();
        audio::stop();
        self.engine.cancel();
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette();
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(p.bg))
            .text_color(rgb(p.text))
            .text_sm()
            // Kéo thả tệp .txt vào cửa sổ để nhập.
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                if let Some(path) = paths.paths().iter().find(|p| has_extension(p, &["txt"])) {
                    this.load_txt(path, window, cx);
                }
            }))
            .child(self.toolbar(window, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(cx))
                    .child(self.content(cx)),
            )
            .when(self.settings_open, |root| {
                root.child(self.settings_overlay(cx))
            })
    }
}

/// Các ô nhập với chữ gợi ý theo ngôn ngữ hiện tại.
/// Thứ tự: văn bản, tên tệp, tìm giọng, tên giọng clone.
fn new_inputs(
    [text, file_name, search, clone_name]: [String; 4],
    window: &mut Window,
    cx: &mut Context<AppView>,
) -> (
    Entity<TextareaState>,
    Entity<InputState>,
    Entity<InputState>,
    Entity<InputState>,
) {
    let s = t();
    let text = cx.new(|cx| {
        TextareaState::new(window, cx)
            .placeholder(s.text_placeholder)
            .default_value(text)
    });
    let file_name = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(s.file_placeholder)
            .default_value(file_name)
    });
    let search = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(s.search_voice)
            .default_value(search)
    });
    let clone_name = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(s.clone_name)
            .default_value(clone_name)
    });
    (text, file_name, search, clone_name)
}

enum Message<T> {
    Status(String),
    Done(T),
}

/// Chạy việc nặng trên luồng riêng; `done` được gọi lại trên luồng giao diện.
fn background<T: Send + 'static>(
    cx: &mut Context<AppView>,
    work: impl FnOnce(&mut dyn FnMut(String)) -> T + Send + 'static,
    done: impl FnOnce(&mut AppView, T, &mut Context<AppView>) + 'static,
) {
    let (sender, mut receiver) = mpsc::unbounded();
    std::thread::spawn(move || {
        let status = sender.clone();
        let result = work(&mut |text| {
            let _ = status.unbounded_send(Message::Status(text));
        });
        let _ = sender.unbounded_send(Message::Done(result));
    });
    cx.spawn(async move |this, cx| {
        while let Some(message) = receiver.next().await {
            match message {
                Message::Status(text) => {
                    let _ = this.update(cx, |this, cx| {
                        this.status = text.into();
                        cx.notify();
                    });
                }
                Message::Done(result) => {
                    let _ = this.update(cx, |this, cx| {
                        done(this, result, cx);
                        cx.notify();
                    });
                    break;
                }
            }
        }
    })
    .detach();
}

/// Mở hộp thoại chọn tệp hoặc thư mục rồi gọi `then` với đường dẫn đã chọn.
fn pick_path(
    window: &mut Window,
    cx: &mut Context<AppView>,
    directory: bool,
    then: impl FnOnce(&mut AppView, PathBuf, &mut Window, &mut Context<AppView>) + 'static,
) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: !directory,
        directories: directory,
        multiple: false,
        prompt: None,
    });
    cx.spawn_in(window, async move |this, cx| {
        let Ok(Ok(Some(paths))) = paths.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        let _ = this.update_in(cx, |this, window, cx| {
            then(this, path, window, cx);
            cx.notify();
        });
    })
    .detach();
}

fn model_name(id: &str) -> &'static str {
    match id {
        "enhanced" => "Enhanced",
        "q8" => "Q8",
        "nano" => "Nano",
        _ => "Turbo",
    }
}

fn has_extension(path: &Path, allowed: &[&str]) -> bool {
    path.extension()
        .is_some_and(|ext| allowed.iter().any(|a| ext.eq_ignore_ascii_case(a)))
}

fn file_label(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}
