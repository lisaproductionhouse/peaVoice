//! Cầu nối tới vieneu.exe:
//! - `vieneu worker` (JSON-lines qua stdin/stdout) giữ model trong RAM để tạo giọng.
//! - CLI `voices`, `clone`, `download` cho phần còn lại.

use std::{
    collections::{HashSet, VecDeque},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use anyhow::{Context as _, Result, anyhow, bail};
use serde_json::{Map, Value, json};

use crate::{
    audio::{self, Clip},
    i18n::{fill, t},
    script::Plan,
};

pub const EXE_NAME: &str = if cfg!(windows) {
    "vieneu.exe"
} else {
    "vieneu"
};
/// Giới hạn số đoạn trong một yêu cầu gửi worker.
const MAX_SCENES: usize = 60;

#[derive(Debug, Clone, PartialEq)]
pub struct Voice {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub cloned: bool,
}

/// Cách khởi chạy vieneu.exe.
#[derive(Debug, Clone, PartialEq)]
pub struct Launch {
    pub exe: PathBuf,
    pub model: String,
    pub gpu: bool,
    pub idle_secs: u64,
}

impl Launch {
    fn command(&self) -> Command {
        let mut command = Command::new(&self.exe);
        // models/ và voices/ mặc định nằm cạnh vieneu.exe.
        if let Some(dir) = self.exe.parent() {
            command.current_dir(dir);
        }
        command.env("VIENEU_MODEL", &self.model);
        if self.gpu {
            command.env("VIENEU_DEVICE", "gpu");
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        command
    }
}

pub enum Source {
    /// Tên, slug hoặc id giọng.
    Voice(String),
    /// Tệp mẫu để nhân bản dùng ngay, không lưu.
    Sample(PathBuf),
}

pub struct Job {
    pub launch: Launch,
    pub plan: Plan,
    pub source: Source,
    pub speed: f32,
    pub work_dir: PathBuf,
}

type Log = Arc<Mutex<VecDeque<String>>>;

struct Session {
    launch: Launch,
    stdin: ChildStdin,
    lines: mpsc::Receiver<String>,
    log: Log,
}

#[derive(Default)]
struct Shared {
    session: Mutex<Option<Session>>,
    /// Khoá riêng để tắt được worker trong khi một tác vụ đang chờ kết quả.
    child: Mutex<Option<Child>>,
    download: Mutex<Option<Child>>,
    cancelled: AtomicBool,
}

#[derive(Clone, Default)]
pub struct Engine(Arc<Shared>);

impl Engine {
    /// Tắt worker để trả lại RAM. Trả về `true` nếu đang có tiến trình chạy.
    pub fn release(&self) -> bool {
        let Some(mut child) = lock(&self.0.child).take() else {
            return false;
        };
        let running = matches!(child.try_wait(), Ok(None));
        let _ = child.kill();
        let _ = child.wait();
        running
    }

    /// Dừng tác vụ đang chạy (tạo giọng hoặc tải model).
    pub fn cancel(&self) -> bool {
        self.0.cancelled.store(true, Ordering::SeqCst);
        if let Some(mut download) = lock(&self.0.download).take() {
            let _ = download.kill();
            let _ = download.wait();
        }
        self.release()
    }

    /// `vieneu download` cho model đang chọn, báo từng dòng tiến trình.
    pub fn download(&self, launch: &Launch, on_line: &mut dyn FnMut(&str)) -> Result<()> {
        let mut command = launch.command();
        command.arg("download");
        if launch.model != "base" {
            command.arg("--model").arg(&launch.model);
        }
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| fill(t().spawn_failed, &[&launch.exe.display()]))?;
        let stdout = child.stdout.take().context("no stdout pipe")?;
        let stderr = child.stderr.take().context("no stderr pipe")?;
        *lock(&self.0.download) = Some(child);
        let (sender, lines) = mpsc::channel::<String>();
        let other = sender.clone();
        thread::spawn(move || each_line(stdout, |line| drop(sender.send(line))));
        thread::spawn(move || each_line(stderr, |line| drop(other.send(line))));
        let mut last = String::new();
        for line in lines {
            on_line(&line);
            last = line;
        }
        // Đã bị `cancel` lấy mất thì coi như người dùng dừng.
        let Some(mut child) = lock(&self.0.download).take() else {
            bail!(t().stopped);
        };
        if !child.wait()?.success() {
            bail!("{}", fill(t().download_failed, &[&last]));
        }
        Ok(())
    }

    /// Tạo giọng cho cả kế hoạch, ghép các đoạn và quãng nghỉ thành một clip.
    pub fn synthesize(&self, job: &Job, progress: &mut dyn FnMut(String)) -> Result<Clip> {
        self.0.cancelled.store(false, Ordering::SeqCst);
        let total = job.plan.scenes.len();
        let mut clip = Clip {
            rate: 0,
            samples: Vec::new(),
        };
        for (index, batch) in job.plan.scenes.chunks(MAX_SCENES).enumerate() {
            let dir = job.work_dir.join(index.to_string());
            fs::create_dir_all(&dir)?;
            let scenes: Vec<Value> = batch.iter().map(|s| json!({ "narration": s.text })).collect();
            let mut request = json!({
                "id": index.to_string(),
                "directory": dir.to_string_lossy(),
                "scenes": scenes,
            });
            match &job.source {
                Source::Voice(voice) => request["voice"] = json!(voice),
                Source::Sample(path) => request["referenceAudio"] = json!(path.to_string_lossy()),
            }
            let mut done = index * MAX_SCENES;
            let step = |done: usize| fill(t().segment, &[&(done + 1).min(total), &total]);
            progress(step(done));
            self.request(&job.launch, &request, &mut |kind| match kind {
                "loading" => progress(t().loading_model.into()),
                "loaded" => progress(step(done)),
                "scene" => {
                    done += 1;
                    progress(step(done));
                }
                _ => {}
            })?;

            let files = scene_files(&dir)?;
            if files.len() < batch.len() {
                bail!("{}", fill(t().missing_segments, &[&files.len(), &batch.len()]));
            }
            for (file, scene) in files.iter().zip(batch) {
                let part = audio::read_wav(file)?;
                if clip.rate == 0 {
                    clip.rate = part.rate;
                    clip.samples = audio::silence(job.plan.lead_ms, part.rate);
                } else if clip.rate != part.rate {
                    bail!("mismatched sample rates");
                }
                let voiced = audio::trim_silence(&part.samples, part.rate);
                clip.samples
                    .extend(audio::time_stretch(voiced, part.rate, job.speed));
                clip.samples
                    .extend(audio::silence(scene.pause_ms, part.rate));
            }
        }
        Ok(clip)
    }

    fn is_running(&self) -> bool {
        lock(&self.0.child)
            .as_mut()
            .is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }

    /// Gửi một yêu cầu và chờ tới `complete`.
    fn request(
        &self,
        launch: &Launch,
        request: &Value,
        on_event: &mut dyn FnMut(&str),
    ) -> Result<()> {
        let mut slot = lock(&self.0.session);
        let reusable = slot.as_ref().is_some_and(|s| s.launch == *launch) && self.is_running();
        if !reusable {
            self.release();
            *slot = Some(self.start(launch)?);
        }
        let result = match slot.as_mut() {
            Some(_) if self.0.cancelled.load(Ordering::SeqCst) => Err(anyhow!(t().stopped)),
            Some(session) => session.run(request, on_event),
            None => Err(anyhow!("worker not started")),
        };
        if result.is_err() {
            *slot = None;
            self.release();
        }
        result
    }

    fn start(&self, launch: &Launch) -> Result<Session> {
        let mut command = launch.command();
        command
            .arg("worker")
            .arg("--idle-timeout")
            .arg(launch.idle_secs.to_string());
        if launch.model != "base" {
            command.arg("--model").arg(&launch.model);
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| fill(t().spawn_failed, &[&launch.exe.display()]))?;
        let stdin = child.stdin.take().context("no stdin pipe")?;
        let stdout = child.stdout.take().context("no stdout pipe")?;
        let stderr = child.stderr.take().context("no stderr pipe")?;
        *lock(&self.0.child) = Some(child);

        let (sender, lines) = mpsc::channel();
        thread::spawn(move || each_line(stdout, |line| drop(sender.send(line))));
        let log = Log::default();
        let sink = Arc::clone(&log);
        thread::spawn(move || {
            each_line(stderr, |line| {
                let mut log = lock(&sink);
                if log.len() == 20 {
                    log.pop_front();
                }
                log.push_back(line);
            })
        });
        Ok(Session {
            launch: launch.clone(),
            stdin,
            lines,
            log,
        })
    }
}

impl Session {
    fn run(&mut self, request: &Value, on_event: &mut dyn FnMut(&str)) -> Result<()> {
        writeln!(self.stdin, "{request}").context(t().worker_rejected)?;
        self.stdin.flush().context(t().worker_rejected)?;
        loop {
            let Ok(line) = self.lines.recv() else {
                thread::sleep(Duration::from_millis(150)); // chờ stderr ghi nốt
                let log: Vec<String> = lock(&self.log).iter().cloned().collect();
                bail!("{}", fill(t().worker_exited, &[&log.join("\n")]));
            };
            let Ok(event) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            match event_kind(&event) {
                Some("complete") => return Ok(()),
                Some("error") => bail!("{}", error_message(&event)),
                Some(kind) => on_event(kind),
                None => {}
            }
        }
    }
}

/// Tìm vieneu.exe: đường dẫn đã chọn, VIENEU_EXE, cạnh app, thư mục `vieneu`, PATH.
pub fn find_engine(configured: Option<&Path>) -> Option<PathBuf> {
    let app_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.to_path_buf()));
    let roots = app_dir.into_iter().chain(std::env::current_dir().ok());
    let in_path: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).collect())
        .unwrap_or_default();
    configured
        .map(Path::to_path_buf)
        .into_iter()
        .chain(std::env::var_os("VIENEU_EXE").map(PathBuf::from))
        .chain(roots.flat_map(|root| [root.join(EXE_NAME), root.join("vieneu").join(EXE_NAME)]))
        .chain(in_path.into_iter().map(|dir| dir.join(EXE_NAME)))
        .find(|path| path.is_file())
        .and_then(|path| std::path::absolute(path).ok())
}

/// ffmpeg mà vieneu.exe sẽ tìm thấy (cần cho tệp mẫu không phải WAV):
/// VIENEU_FFMPEG_PATH, thư mục runtime/, cạnh vieneu.exe, hoặc PATH.
pub fn has_ffmpeg(engine: Option<&Path>) -> bool {
    let name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    if std::env::var_os("VIENEU_FFMPEG_PATH").is_some_and(|path| Path::new(&path).is_file()) {
        return true;
    }
    let home = std::env::var_os("VIENEU_HOME").map(PathBuf::from);
    let exe_dir = engine.and_then(Path::parent).map(Path::to_path_buf);
    let mut dirs: Vec<PathBuf> = home
        .iter()
        .chain(exe_dir.iter())
        .map(|dir| dir.join("runtime"))
        .collect();
    dirs.extend(exe_dir);
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    dirs.iter().any(|dir| dir.join(name).is_file())
}

/// Thư mục chứa models/, voices/ của vieneu.exe.
fn vieneu_home(exe: &Path) -> Option<PathBuf> {
    std::env::var_os("VIENEU_HOME")
        .map(PathBuf::from)
        .or_else(|| exe.parent().map(Path::to_path_buf))
}

/// Model đã tải chưa, dò theo tên tệp trong `models/`.
pub fn model_installed(exe: &Path, model: &str) -> bool {
    let Some(models) = vieneu_home(exe).map(|home| home.join("models")) else {
        return true;
    };
    let mut files = Vec::new();
    collect_files(&models, 4, &mut files);
    files.iter().any(|file| {
        let relative = file.strip_prefix(&models).unwrap_or(file);
        is_model_file(&relative.to_string_lossy().to_lowercase(), model)
    })
}

/// `path` tính từ models/, chữ thường.
fn is_model_file(path: &str, model: &str) -> bool {
    match model {
        "q8" => path.ends_with(".gguf"),
        "nano" => path.ends_with("voices_v3_nano.json") || path.contains("v3-nano"),
        "enhanced" => path.contains("enhanced"),
        // Turbo (base): trọng số v3-Turbo, không tính codec MOSS hay model khác.
        _ => {
            let other = ["enhanced", "nano", "moss"].iter().any(|m| path.contains(m));
            let weights = path.contains("v3-turbo") && path.ends_with(".safetensors");
            let onnx = path.ends_with(".onnx") && path.contains("prefill");
            !other && (weights || onnx)
        }
    }
}

fn collect_files(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            out.push(path);
        } else if depth > 0 {
            collect_files(&path, depth - 1, out);
        }
    }
}

/// Giọng có sẵn và giọng clone đã lưu.
pub fn list_voices(launch: &Launch) -> Result<Vec<Voice>> {
    let mut args = vec!["voices", "--json"];
    if launch.model == "nano" {
        args.extend(["--model", "nano"]);
    }
    let output = run_cli(launch, &args)?;
    let json = first_json(&output).context(t().bad_voices_json)?;
    let mut voices = Vec::new();
    collect_voices(&json, false, &mut voices);

    for (id, name) in saved_clones(&launch.exe) {
        match voices.iter_mut().find(|v| v.id == id) {
            Some(voice) => voice.cloned = true,
            None => voices.push(Voice {
                id,
                name,
                detail: String::new(),
                cloned: true,
            }),
        }
    }
    let mut seen = HashSet::new();
    voices.retain(|v| seen.insert(v.id.clone()));
    Ok(voices)
}

/// Lưu hồ sơ giọng nhân bản từ tệp mẫu.
pub fn enroll(launch: &Launch, sample: &Path, id: &str, name: &str, denoise: bool) -> Result<()> {
    let sample = sample.to_string_lossy().into_owned();
    let mut args = vec![
        "clone",
        "--ref",
        sample.as_str(),
        "--id",
        id,
        "--name",
        name,
    ];
    if !denoise {
        args.push("--no-denoise");
    }
    run_cli(launch, &args).map(drop)
}

pub fn delete_voice(launch: &Launch, id: &str) -> Result<()> {
    run_cli(launch, &["voices", "--delete", id]).map(drop)
}

fn run_cli(launch: &Launch, args: &[&str]) -> Result<String> {
    let output = launch
        .command()
        .args(args)
        .stdin(Stdio::null())
        .output()
        .with_context(|| fill(t().spawn_failed, &[&launch.exe.display()]))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let mut tail: Vec<&str> = stderr.lines().rev().take(6).collect();
        tail.reverse();
        bail!("vieneu {}: {}", args.join(" "), tail.join("\n"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Hồ sơ giọng đã lưu: voices/<id>.json trong VIENEU_HOME hoặc cạnh vieneu.exe.
fn saved_clones(exe: &Path) -> Vec<(String, String)> {
    let home = vieneu_home(exe);
    let Some(Ok(entries)) = home.map(|home| fs::read_dir(home.join("voices"))) else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            if path.extension()? != "json" {
                return None;
            }
            let id = path.file_stem()?.to_str()?.to_string();
            let profile: Option<Value> = fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok());
            let name = profile
                .as_ref()
                .and_then(|p| p.get("name")?.as_str())
                .unwrap_or(&id)
                .to_string();
            Some((id, name))
        })
        .collect()
}

fn first_json(text: &str) -> Option<Value> {
    let start = text.find(['{', '['])?;
    serde_json::Deserializer::from_str(&text[start..])
        .into_iter::<Value>()
        .next()?
        .ok()
}

fn field<'a>(map: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|key| map.get(*key)?.as_str())
        .filter(|value| !value.is_empty())
}

/// Duyệt JSON của `voices --json` mà không phụ thuộc cấu trúc cụ thể.
fn collect_voices(node: &Value, cloned: bool, out: &mut Vec<Voice>) {
    match node {
        Value::Array(items) => {
            for item in items {
                collect_voices(item, cloned, out);
            }
        }
        Value::Object(map) => {
            let id = field(map, &["id", "slug", "voice_id"]);
            let name = field(map, &["name", "display_name"]);
            if let Some(id) = id.or(name) {
                let detail: Vec<&str> = ["gender", "region", "style"]
                    .iter()
                    .filter_map(|key| field(map, &[*key]))
                    .collect();
                let flagged = ["cloned", "custom", "is_clone"]
                    .iter()
                    .any(|key| map.get(*key).and_then(Value::as_bool) == Some(true));
                out.push(Voice {
                    id: id.to_string(),
                    name: name.unwrap_or(id).to_string(),
                    detail: detail.join(" · "),
                    cloned: cloned || flagged,
                });
            } else {
                for (key, child) in map {
                    let key = key.to_lowercase();
                    if ["alias", "openai", "model"]
                        .iter()
                        .any(|skip| key.contains(skip))
                    {
                        continue;
                    }
                    let cloned = cloned
                        || ["clone", "custom", "saved"]
                            .iter()
                            .any(|mark| key.contains(mark));
                    collect_voices(child, cloned, out);
                }
            }
        }
        _ => {}
    }
}

fn event_kind(event: &Value) -> Option<&str> {
    const KINDS: [&str; 8] = [
        "loading", "loaded", "scene", "audio", "timing", "complete", "error", "unloaded",
    ];
    ["event", "type", "status"]
        .iter()
        .find_map(|key| event.get(*key)?.as_str())
        .or_else(|| {
            KINDS
                .into_iter()
                .find(|kind| event.get(*kind).is_some_and(|v| !v.is_null()))
        })
}

fn error_message(event: &Value) -> String {
    ["message", "error", "detail"]
        .iter()
        .find_map(|key| {
            let value = event.get(*key)?;
            value.as_str().or_else(|| value.get("message")?.as_str())
        })
        .map_or_else(|| event.to_string(), str::to_string)
}

/// Các tệp scene-<n>.wav theo đúng thứ tự n.
fn scene_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files: Vec<(u32, PathBuf)> = fs::read_dir(dir)?
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let number = path
                .file_name()?
                .to_str()?
                .strip_prefix("scene-")?
                .strip_suffix(".wav")?
                .parse()
                .ok()?;
            Some((number, path))
        })
        .collect();
    files.sort();
    Ok(files.into_iter().map(|(_, path)| path).collect())
}

/// Đọc theo dòng, coi cả '\r' của thanh tiến trình là xuống dòng.
fn each_line(mut source: impl Read, mut sink: impl FnMut(String)) {
    let mut chunk = [0u8; 4096];
    let mut pending = Vec::new();
    while let Ok(n) = source.read(&mut chunk) {
        if n == 0 {
            break;
        }
        for &byte in &chunk[..n] {
            if byte != b'\n' && byte != b'\r' {
                pending.push(byte);
            } else if !pending.is_empty() {
                sink(String::from_utf8_lossy(&pending).into_owned());
                pending.clear();
            }
        }
    }
    if !pending.is_empty() {
        sink(String::from_utf8_lossy(&pending).into_owned());
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_model_files() {
        assert!(is_model_file("vieneu-tts-v3-turbo/model.safetensors", "base"));
        assert!(!is_model_file("moss-audio-tokenizer-nano/model.safetensors", "base"));
        assert!(!is_model_file("vieneu-tts-v3-turbo/gguf/q8.gguf", "base"));
        assert!(is_model_file("vieneu-tts-v3-turbo/gguf/q8.gguf", "q8"));
        assert!(!is_model_file("moss-audio-tokenizer-nano/model.safetensors", "nano"));
    }

    #[test]
    fn reads_voice_and_event_json() {
        let json = first_json(
            r#"log {"voices":[{"id":"hai_dang","name":"Hải Đăng","gender":"Nam"}],
                "cloned":[{"id":"me","name":"Tôi"}],"openai_aliases":{"name":"alloy"}}"#,
        )
        .unwrap();
        let mut voices = Vec::new();
        collect_voices(&json, false, &mut voices);
        assert_eq!(voices.len(), 2);
        assert!(voices.iter().any(|v| v.id == "me" && v.cloned));
        assert!(
            voices
                .iter()
                .any(|v| v.id == "hai_dang" && !v.cloned && v.detail == "Nam")
        );
        assert_eq!(event_kind(&json!({"type": "complete"})), Some("complete"));
        assert_eq!(
            error_message(&json!({"error": {"message": "thiếu model"}})),
            "thiếu model"
        );
    }
}
