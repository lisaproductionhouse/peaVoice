//! Thiết lập và lịch sử bản ghi, lưu JSON trong %LOCALAPPDATA%\peaVoice.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    i18n::Lang,
    theme::{Accent, Mode},
};

pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir)
        .join("peaVoice")
}

/// Lần đầu chạy peaVoice: chuyển dữ liệu từ thư mục cũ `vieneu-gpui`.
pub fn migrate_old_data() {
    let new = data_dir();
    let old = new.with_file_name("vieneu-gpui");
    if new.exists() || !old.is_dir() || fs::rename(&old, &new).is_err() {
        return;
    }
    // Lịch sử và thiết lập lưu đường dẫn tuyệt đối nên phải đổi theo.
    let moved = |path: &Path| path.strip_prefix(&old).ok().map(|rest| new.join(rest));
    let mut history: Vec<Record> = read("history.json").unwrap_or_default();
    for record in &mut history {
        if let Some(path) = moved(&record.path) {
            record.path = path;
        }
    }
    save_history(&history);
    let mut config = Config::load();
    if let Some(path) = config.output_dir.as_deref().and_then(moved) {
        config.output_dir = Some(path);
        config.save();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub engine_path: Option<PathBuf>,
    pub model: String,
    pub gpu: bool,
    pub voice: String,
    pub speed: f32,
    pub custom_pauses: bool,
    pub sentence_ms: u32,
    pub paragraph_ms: u32,
    pub output_dir: Option<PathBuf>,
    /// Worker tự nhả model sau từng này giây không dùng.
    pub idle_timeout_secs: u64,
    pub denoise: bool,
    pub mode: Mode,
    pub accent: Accent,
    pub lang: Lang,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            engine_path: None,
            model: "base".into(),
            gpu: false,
            voice: "hai_dang".into(),
            speed: 1.0,
            custom_pauses: false,
            sentence_ms: 300,
            paragraph_ms: 700,
            output_dir: None,
            idle_timeout_secs: 120,
            denoise: true,
            mode: Mode::Dark,
            accent: Accent::Gold,
            lang: Lang::Vi,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        read("config.json").unwrap_or_default()
    }

    pub fn save(&self) {
        write("config.json", self);
    }

    pub fn output_dir(&self) -> PathBuf {
        self.output_dir
            .clone()
            .unwrap_or_else(|| data_dir().join("library"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    /// Thời điểm tạo, tính bằng mili giây từ Unix epoch.
    pub id: u64,
    pub title: String,
    pub voice: String,
    pub path: PathBuf,
    pub seconds: f32,
}

pub fn load_history() -> Vec<Record> {
    let mut history: Vec<Record> = read("history.json").unwrap_or_default();
    history.retain(|record| record.path.is_file());
    history
}

pub fn save_history(history: &[Record]) {
    write("history.json", history);
}

fn read<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_slice(&fs::read(data_dir().join(name)).ok()?).ok()
}

fn write<T: Serialize + ?Sized>(name: &str, value: &T) {
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    if let Ok(bytes) = serde_json::to_vec_pretty(value) {
        let _ = fs::write(dir.join(name), bytes);
    }
}
