//! Xử lý văn bản: thẻ nghỉ, tách câu, chia đoạn cho worker, đặt tên tệp.

use std::path::{Path, PathBuf};

/// Worker nhận tối đa 600 ký tự mỗi đoạn, chừa dư một khoảng.
pub const MAX_SCENE_CHARS: usize = 450;

const ABBREVIATIONS: &[&str] = &[
    "tp", "ts", "ths", "gs", "pgs", "bs", "ks", "đh", "q", "p", "tx", "tt", "mr", "mrs", "dr",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub text: String,
    /// Khoảng lặng chèn sau đoạn này.
    pub pause_ms: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub lead_ms: u32,
    pub scenes: Vec<Scene>,
}

#[derive(Debug, Clone, Copy)]
pub struct Pauses {
    /// Tách từng câu để áp đúng quãng nghỉ giữa câu.
    pub split_sentences: bool,
    pub sentence_ms: u32,
    pub paragraph_ms: u32,
}

impl Pauses {
    pub const AUTO: Pauses = Pauses {
        split_sentences: false,
        sentence_ms: 250,
        paragraph_ms: 450,
    };
}

enum Piece<'a> {
    Text(&'a str),
    Pause(u32),
}

/// Mỗi dòng là một đoạn văn; thẻ `[nghỉ …]` thay cho quãng nghỉ mặc định.
pub fn plan(input: &str, pauses: Pauses) -> Plan {
    let mut plan = Plan::default();
    let mut tagged = false; // quãng nghỉ của đoạn cuối do thẻ [nghỉ] quyết định
    for line in input.lines().map(str::trim).filter(|line| !line.is_empty()) {
        for piece in split_pause_tags(line) {
            match piece {
                Piece::Pause(ms) => match plan.scenes.last_mut() {
                    None => plan.lead_ms += ms,
                    Some(last) => {
                        last.pause_ms = if tagged { last.pause_ms + ms } else { ms };
                        tagged = true;
                    }
                },
                Piece::Text(text) => {
                    let mut chunks = sentences(text);
                    if !pauses.split_sentences {
                        chunks = pack(chunks);
                    }
                    for text in chunks {
                        plan.scenes.push(Scene {
                            text,
                            pause_ms: pauses.sentence_ms,
                        });
                        tagged = false;
                    }
                }
            }
        }
        if !tagged {
            if let Some(last) = plan.scenes.last_mut() {
                last.pause_ms = pauses.paragraph_ms;
            }
        }
    }
    if !tagged {
        if let Some(last) = plan.scenes.last_mut() {
            last.pause_ms = 0;
        }
    }
    plan
}

/// "nghỉ 1s" → 1000, "nghỉ 1,5s" → 1500, "nghỉ 500ms" → 500, "nghỉ" → 1000.
fn pause_ms(tag: &str) -> Option<u32> {
    let key = search_key(tag);
    let rest = key.trim().strip_prefix("nghi")?.trim();
    if rest.is_empty() {
        return Some(1000);
    }
    let (number, unit) = if let Some(number) = rest.strip_suffix("ms") {
        (number, 1.0)
    } else if let Some(number) = rest.strip_suffix("giay") {
        (number, 1000.0)
    } else {
        (rest.strip_suffix('s').unwrap_or(rest), 1000.0)
    };
    let value: f32 = number.trim().replace(',', ".").parse().ok()?;
    (value.is_finite() && value >= 0.0).then(|| (value * unit).min(10_000.0) as u32)
}

fn split_pause_tags(line: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut text_start = 0;
    let mut search = 0;
    while let Some(open) = line[search..].find('[').map(|i| i + search) {
        let Some(close) = line[open..].find(']').map(|i| i + open) else {
            break;
        };
        if let Some(ms) = pause_ms(&line[open + 1..close]) {
            if open > text_start {
                pieces.push(Piece::Text(&line[text_start..open]));
            }
            pieces.push(Piece::Pause(ms));
            text_start = close + 1;
            search = close + 1;
        } else {
            search = open + 1;
        }
    }
    if text_start < line.len() {
        pieces.push(Piece::Text(&line[text_start..]));
    }
    pieces
}

fn sentences(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < chars.len() {
        if !matches!(chars[i], '.' | '!' | '?' | '…') {
            i += 1;
            continue;
        }
        let dot = chars[i] == '.';
        let mut end = i + 1;
        while end < chars.len()
            && matches!(
                chars[end],
                '.' | '!' | '?' | '…' | '"' | '”' | '’' | '\'' | ')' | ']' | '»'
            )
        {
            end += 1;
        }
        let boundary = end == chars.len() || chars[end].is_whitespace();
        if boundary && !(dot && is_abbreviation(&chars[start..i])) {
            push_sentence(&mut out, chars[start..end].iter().collect());
            start = end;
        }
        i = end;
    }
    if start < chars.len() {
        push_sentence(&mut out, chars[start..].iter().collect());
    }
    out.into_iter().flat_map(split_long).collect()
}

fn is_abbreviation(before: &[char]) -> bool {
    let length = before.iter().rev().take_while(|c| c.is_alphabetic()).count();
    let word: String = before[before.len() - length..].iter().collect();
    if word.is_empty() {
        return false;
    }
    ABBREVIATIONS.contains(&word.to_lowercase().as_str())
        || (length == 1 && word.chars().all(char::is_uppercase))
}

fn push_sentence(out: &mut Vec<String>, sentence: String) {
    let sentence = sentence.trim();
    if sentence.is_empty() {
        return;
    }
    if strip_tags(sentence).chars().any(char::is_alphanumeric) {
        out.push(sentence.to_string());
    } else if sentence.contains('[') {
        // Câu chỉ có thẻ cảm xúc thì gộp vào câu trước.
        match out.last_mut() {
            Some(previous) => {
                previous.push(' ');
                previous.push_str(sentence);
            }
            None => out.push(sentence.to_string()),
        }
    }
}

fn split_long(sentence: String) -> Vec<String> {
    if sentence.chars().count() <= MAX_SCENE_CHARS {
        return vec![sentence];
    }
    // Cắt ở dấu phẩy trước; mệnh đề vẫn dài thì cắt ở khoảng trắng.
    let mut parts = Vec::new();
    for clause in sentence.split_inclusive([',', ';', ':', '—']) {
        if clause.chars().count() <= MAX_SCENE_CHARS {
            parts.push(clause.trim().to_string());
            continue;
        }
        for word in clause.split_whitespace() {
            let chars: Vec<char> = word.chars().collect();
            parts.extend(chars.chunks(MAX_SCENE_CHARS).map(|c| c.iter().collect()));
        }
    }
    pack(parts)
}

fn pack(parts: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in parts {
        match out.last_mut() {
            Some(last) if last.chars().count() + 1 + part.chars().count() <= MAX_SCENE_CHARS => {
                last.push(' ');
                last.push_str(&part);
            }
            _ => out.push(part),
        }
    }
    out
}

fn strip_tags(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0u32;
    for c in text.chars() {
        match c {
            '[' => depth += 1,
            ']' if depth > 0 => depth -= 1,
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// Bỏ dấu tiếng Việt của một ký tự thường.
fn fold(c: char) -> char {
    match c {
        'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ'
        | 'ẫ' | 'ậ' => 'a',
        'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
        'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở'
        | 'ỡ' | 'ợ' => 'o',
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u',
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
        'đ' => 'd',
        other => other,
    }
}

/// Chữ thường, không dấu — để tìm kiếm và so khớp thẻ.
pub fn search_key(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(fold)
        .collect()
}

/// Mã giọng an toàn cho `vieneu clone --id`.
pub fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for c in search_key(name).chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('_') {
            slug.push('_');
        }
    }
    slug.trim_end_matches('_').to_string()
}

/// Vài từ đầu của văn bản, bỏ thẻ.
pub fn title_of(text: &str, max: usize) -> String {
    let plain = strip_tags(text);
    let mut title = String::new();
    for word in plain.split_whitespace() {
        if !title.is_empty() {
            if title.chars().count() + 1 + word.chars().count() > max {
                break;
            }
            title.push(' ');
        }
        title.push_str(word);
    }
    title
}

fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let joined = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut short: String = joined.chars().take(60).collect();
    while short.ends_with(['.', ' ']) {
        short.pop();
    }
    let device = short.split('.').next().unwrap_or("").to_ascii_uppercase();
    let numbered = device.len() == 4
        && (device.starts_with("COM") || device.starts_with("LPT"))
        && device.ends_with(|c: char| c.is_ascii_digit());
    if numbered || matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        short.push('_');
    }
    short
}

/// Đường dẫn `.wav` chưa tồn tại; bỏ trống tên thì đặt theo đầu văn bản.
pub fn output_path(dir: &Path, name: &str, text: &str) -> PathBuf {
    let name = name.trim();
    let name = name
        .strip_suffix(".wav")
        .or_else(|| name.strip_suffix(".WAV"))
        .unwrap_or(name);
    let mut stem = sanitize_file_name(name);
    if stem.is_empty() {
        stem = sanitize_file_name(&title_of(text, 40));
    }
    if stem.is_empty() {
        stem = "peaVoice".into();
    }
    let mut path = dir.join(format!("{stem}.wav"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}).wav"));
        n += 1;
    }
    path
}

/// Đọc tệp .txt: UTF-8 (có/không BOM) hoặc UTF-16 có BOM.
pub fn decode_text(bytes: &[u8]) -> Option<String> {
    let utf16 = |rest: &[u8], little: bool| {
        let units = rest.chunks_exact(2).map(|pair| {
            let pair = [pair[0], pair[1]];
            if little {
                u16::from_le_bytes(pair)
            } else {
                u16::from_be_bytes(pair)
            }
        });
        char::decode_utf16(units)
            .collect::<Result<String, _>>()
            .ok()
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()).ok(),
        _ => String::from_utf8(bytes.to_vec()).ok(),
    }
    .map(|text| text.replace("\r\n", "\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenes(plan: &Plan) -> Vec<(&str, u32)> {
        plan.scenes
            .iter()
            .map(|s| (s.text.as_str(), s.pause_ms))
            .collect()
    }

    #[test]
    fn pause_tags_become_silence() {
        let plan = plan(
            "[nghỉ 1s] Xin chào. [nghỉ 500ms][nghỉ 1,5s] Tạm biệt!",
            Pauses::AUTO,
        );
        assert_eq!(plan.lead_ms, 1000);
        assert_eq!(scenes(&plan), [("Xin chào.", 2000), ("Tạm biệt!", 0)]);
    }

    #[test]
    fn custom_pauses_split_sentences_but_not_abbreviations() {
        let pauses = Pauses {
            split_sentences: true,
            sentence_ms: 300,
            paragraph_ms: 900,
        };
        let plan = plan(
            "Tôi ở TP. Hồ Chí Minh. Giá 4.200 đồng [cười].\nĐoạn hai.",
            pauses,
        );
        assert_eq!(
            scenes(&plan),
            [
                ("Tôi ở TP. Hồ Chí Minh.", 300),
                ("Giá 4.200 đồng [cười].", 900),
                ("Đoạn hai.", 0),
            ]
        );
    }

    #[test]
    fn long_sentences_stay_under_engine_limit() {
        let plan = plan(&"rất dài, ".repeat(200), Pauses::AUTO);
        assert!(plan.scenes.len() > 1);
        assert!(
            plan.scenes
                .iter()
                .all(|s| s.text.chars().count() <= MAX_SCENE_CHARS)
        );
    }

    #[test]
    fn names_are_safe() {
        assert_eq!(sanitize_file_name("Báo cáo: Q1/2027?"), "Báo cáo Q1 2027");
        assert_eq!(sanitize_file_name("con"), "con_");
        assert_eq!(slugify("Giọng Của Tôi!"), "giong_cua_toi");
    }
}
