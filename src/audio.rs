//! WAV mono, cắt lặng, đổi tốc độ giữ cao độ (WSOLA) và phát âm thanh.

use std::{f32::consts::TAU, fs, path::Path};

use anyhow::{Context as _, Result, bail};

use crate::i18n::{fill, t};

pub use playback::{play, stop};

pub struct Clip {
    pub rate: u32,
    pub samples: Vec<f32>,
}

impl Clip {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / self.rate.max(1) as f32
    }
}

pub fn read_wav(path: &Path) -> Result<Clip> {
    let bytes = fs::read(path).with_context(|| fill(t().read_failed, &[&path.display()]))?;
    parse_wav(&bytes).with_context(|| fill(t().bad_wav, &[&path.display()]))
}

fn parse_wav(bytes: &[u8]) -> Result<Clip> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        bail!("missing RIFF/WAVE header");
    }
    let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let u32_at =
        |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let (mut format, mut channels, mut rate, mut bits) = (0u16, 0u16, 0u32, 0u16);
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32_at(at + 4) as usize;
        let body = at + 8;
        let end = body.saturating_add(size).min(bytes.len());
        match &bytes[at..at + 4] {
            b"fmt " if end - body >= 16 => {
                format = u16_at(body);
                channels = u16_at(body + 2);
                rate = u32_at(body + 4);
                bits = u16_at(body + 14);
                // WAVE_FORMAT_EXTENSIBLE: định dạng thật nằm trong GUID.
                if format == 0xFFFE && end - body >= 26 {
                    format = u16_at(body + 24);
                }
            }
            b"data" => {
                if rate == 0 || channels == 0 {
                    bail!("missing fmt chunk");
                }
                let decode: fn(&[u8]) -> f32 = match (format, bits) {
                    (1, 16) => |s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0,
                    (1, 24) => {
                        |s| i32::from_le_bytes([0, s[0], s[1], s[2]]) as f32 / 2_147_483_648.0
                    }
                    (1, 32) => {
                        |s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2_147_483_648.0
                    }
                    (3, 32) => |s| f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
                    _ => bail!("unsupported format {format}/{bits}-bit"),
                };
                let width = bits as usize / 8;
                let samples = bytes[body..end]
                    .chunks_exact(width * channels as usize)
                    .map(|frame| {
                        frame.chunks_exact(width).map(decode).sum::<f32>() / channels as f32
                    })
                    .collect();
                return Ok(Clip { rate, samples });
            }
            _ => {}
        }
        at = body.saturating_add(size + (size & 1));
    }
    bail!("missing data chunk")
}

/// Ghi PCM 16-bit mono.
pub fn write_wav(path: &Path, clip: &Clip) -> Result<()> {
    let length = u32::try_from(clip.samples.len() * 2).context("audio too long")?;
    let mut out = Vec::with_capacity(44 + length as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + length).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&clip.rate.to_le_bytes());
    out.extend_from_slice(&(clip.rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&length.to_le_bytes());
    for sample in &clip.samples {
        out.extend_from_slice(&((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    fs::write(path, out).with_context(|| fill(t().write_failed, &[&path.display()]))
}

/// Bỏ khoảng lặng đầu/cuối của một đoạn, chừa 40 ms để không cụt tiếng.
pub fn trim_silence(samples: &[f32], rate: u32) -> &[f32] {
    const FLOOR: f32 = 0.003; // khoảng -50 dBFS
    let pad = rate as usize * 40 / 1000;
    let Some(first) = samples.iter().position(|s| s.abs() > FLOOR) else {
        return samples;
    };
    let last = samples.iter().rposition(|s| s.abs() > FLOOR).unwrap_or(first);
    &samples[first.saturating_sub(pad)..(last + 1 + pad).min(samples.len())]
}

pub fn silence(ms: u32, rate: u32) -> Vec<f32> {
    vec![0.0; rate as usize * ms as usize / 1000]
}

/// Đổi tốc độ nhưng giữ cao độ (WSOLA).
pub fn time_stretch(input: &[f32], rate: u32, speed: f32) -> Vec<f32> {
    let frame = (rate as usize * 40 / 1000).max(2);
    if (speed - 1.0).abs() < 0.01 || input.len() <= frame * 2 {
        return input.to_vec();
    }
    let hop = frame / 2;
    let seek = (rate / 100) as isize; // dò ±10 ms
    let window: Vec<f32> = (0..frame)
        .map(|i| 0.5 - 0.5 * (TAU * i as f32 / frame as f32).cos())
        .collect();
    let length = (input.len() as f32 / speed) as usize;
    let mut out = vec![0.0f32; length + frame];
    let mut weight = vec![0.0f32; length + frame];
    let last_start = input.len() - frame;
    let mut previous = 0;
    let mut position = 0;
    while position < length {
        let ideal = ((position as f64 * speed as f64) as usize).min(last_start);
        let start = if position == 0 {
            0
        } else {
            // Chọn khúc giống phần nối tự nhiên của khung trước nhất.
            let target = (previous + hop).min(last_start);
            best_match(input, &input[target..target + hop], ideal, seek, last_start)
        };
        for i in 0..frame {
            out[position + i] += input[start + i] * window[i];
            weight[position + i] += window[i];
        }
        previous = start;
        position += hop;
    }
    for (sample, weight) in out.iter_mut().zip(&weight) {
        if *weight > 1e-3 {
            *sample /= *weight;
        }
    }
    out.truncate(length);
    out
}

fn best_match(
    input: &[f32],
    reference: &[f32],
    ideal: usize,
    seek: isize,
    last_start: usize,
) -> usize {
    let mut best = (ideal, f32::MIN);
    for offset in (-seek..=seek).step_by(3) {
        let start = (ideal as isize + offset).clamp(0, last_start as isize) as usize;
        let (mut dot, mut energy) = (0.0f32, 1e-9f32);
        for (a, b) in input[start..start + reference.len()]
            .iter()
            .zip(reference)
            .step_by(3)
        {
            dot += a * b;
            energy += a * a;
        }
        let score = dot / energy.sqrt();
        if score > best.1 {
            best = (start, score);
        }
    }
    best.0
}

#[cfg(windows)]
mod playback {
    use std::{ffi::c_void, io, os::windows::ffi::OsStrExt as _, path::Path, ptr};

    #[link(name = "winmm")]
    unsafe extern "system" {
        fn PlaySoundW(sound: *const u16, module: *mut c_void, flags: u32) -> i32;
    }

    const SND_ASYNC: u32 = 0x0001;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_FILENAME: u32 = 0x0002_0000;

    pub fn play(path: &Path) -> io::Result<()> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let flags = SND_FILENAME | SND_ASYNC | SND_NODEFAULT;
        // SAFETY: chuỗi kết thúc bằng NUL và còn sống suốt lời gọi.
        let ok = unsafe { PlaySoundW(wide.as_ptr(), ptr::null_mut(), flags) };
        if ok == 0 {
            Err(io::Error::other("Windows could not play this file"))
        } else {
            Ok(())
        }
    }

    pub fn stop() {
        // SAFETY: tham số NULL nghĩa là dừng âm thanh đang phát.
        unsafe { PlaySoundW(ptr::null(), ptr::null_mut(), 0) };
    }
}

#[cfg(not(windows))]
mod playback {
    use std::{
        io,
        path::Path,
        process::{Child, Command},
        sync::Mutex,
    };

    static CURRENT: Mutex<Option<Child>> = Mutex::new(None);

    pub fn play(path: &Path) -> io::Result<()> {
        stop();
        let player = if cfg!(target_os = "macos") {
            "afplay"
        } else {
            "aplay"
        };
        let child = Command::new(player).arg(path).spawn()?;
        *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);
        Ok(())
    }

    pub fn stop() {
        if let Some(mut child) = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_round_trip_and_stretch() {
        let rate = 24_000u32;
        let samples = (0..rate).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
        let path = std::env::temp_dir().join(format!("vieneu-gpui-{}.wav", std::process::id()));
        write_wav(&path, &Clip { rate, samples }).unwrap();
        let clip = read_wav(&path).unwrap();
        let _ = fs::remove_file(&path);
        assert_eq!((clip.rate, clip.samples.len()), (rate, 24_000));
        assert_eq!(time_stretch(&clip.samples, rate, 2.0).len(), 12_000);
    }
}
