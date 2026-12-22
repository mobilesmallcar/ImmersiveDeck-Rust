//! Official Google Gemini Interactions API (`Api-Revision: 2026-05-20`) client for ImmersiveDeck AI Studio.
//!
//! Strictly compliant: authenticates ONLY via the user's own `GEMINI_API_KEY` stored locally in
//! `%LOCALAPPDATA%\ImmersiveDeck\gemini_secret.json` (or `GEMINI_API_KEY` env var). Never scrapes
//! external OAuth sessions or private endpoints.
//!
//! Supports:
//! 1. Language & Multimodal Creation (`gemini-4-hydrogen`, `gemini-4-neon`, `gemini-3.5-flash-lite`)
//! 2. Nano Banana Image Generation & Multi-Turn Editing (`gemini-nano-banana-2.1`, `gemini-nano-banana-3`, `gemini-3.1-flash-lite-image`)
//! 3. Gemini 3.8 Speech / Dubbing TTS (`gemini-3.8-flash-tts`, `gemini-3.8-flash-lite-tts`)

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_NAMED_PROXY,
    WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

pub const GEMINI_INTERACTIONS_URL: &str =
    "https://generativelanguage.googleapis.com/v1beta/interactions";
pub const GEMINI_API_REVISION: &str = "2026-05-20";
const MAX_RESPONSE_BYTES: usize = 64 * 1024 * 1024; // 64 MB for 4K/8K Nano Banana PNGs & WAVs
const MAX_HISTORY_ITEMS: usize = 48;

#[derive(Debug, Serialize, Deserialize)]
struct GeminiSecretFile {
    api_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudioHistoryItem {
    pub id: String,
    pub kind: String, // "banana" | "tts"
    pub model: String,
    pub prompt: String,
    pub file_path: String,
    #[serde(default)]
    pub interaction_id: String,
    #[serde(default)]
    pub meta: String, // e.g. "16:9 · 2K" or "Kore · 温柔"
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextCreationResult {
    pub interaction_id: String,
    pub model: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BananaResult {
    pub interaction_id: String,
    pub model: String,
    pub image_path: String,
    pub text: String,
    pub aspect_ratio: String,
    pub image_size: String,
    pub item: StudioHistoryItem,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtsResult {
    pub interaction_id: String,
    pub model: String,
    pub audio_path: String,
    pub voice: String,
    pub style: String,
    pub item: StudioHistoryItem,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedInteractionOutput {
    pub id: String,
    pub text: String,
    pub image_b64: Option<String>,
    pub image_mime: Option<String>,
    pub audio_b64: Option<String>,
    pub audio_mime: Option<String>,
}

pub fn load_gemini_api_key(data_dir: &Path) -> String {
    let p = data_dir.join("gemini_secret.json");
    if let Ok(raw) = fs::read_to_string(&p) {
        if let Ok(s) = serde_json::from_str::<GeminiSecretFile>(&raw) {
            let trimmed = s.api_key.trim().to_string();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
    }
    if let Ok(env_key) = std::env::var("GEMINI_API_KEY") {
        let trimmed = env_key.trim().to_string();
        if !trimmed.is_empty() {
            return trimmed;
        }
    }
    String::new()
}

pub fn save_gemini_api_key(data_dir: &Path, key: &str) -> Result<(), String> {
    fs::create_dir_all(data_dir).map_err(|e| format!("无法创建数据目录: {}", e))?;
    let p = data_dir.join("gemini_secret.json");
    let body = serde_json::to_string_pretty(&GeminiSecretFile {
        api_key: key.trim().to_string(),
    })
    .map_err(|e| e.to_string())?;
    fs::write(p, body).map_err(|e| format!("保存 Gemini API Key 失败: {}", e))
}

pub fn mask_api_key(key: &str) -> String {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{}••••••{}", head, tail)
}

pub fn studio_assets_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("assets").join("gemini_studio")
}

fn history_file_path(data_dir: &Path) -> PathBuf {
    studio_assets_dir(data_dir).join("history.json")
}

pub fn load_studio_history(data_dir: &Path) -> Vec<StudioHistoryItem> {
    let p = history_file_path(data_dir);
    let Ok(raw) = fs::read_to_string(&p) else {
        return Vec::new();
    };
    let Ok(items) = serde_json::from_str::<Vec<StudioHistoryItem>>(&raw) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter(|it| Path::new(&it.file_path).is_file())
        .take(MAX_HISTORY_ITEMS)
        .collect()
}

fn append_studio_history(data_dir: &Path, item: &StudioHistoryItem) {
    let dir = studio_assets_dir(data_dir);
    let _ = fs::create_dir_all(&dir);
    let mut list = load_studio_history(data_dir);
    list.retain(|x| x.id != item.id);
    list.insert(0, item.clone());
    if list.len() > MAX_HISTORY_ITEMS {
        for evicted in list.drain(MAX_HISTORY_ITEMS..) {
            let target = PathBuf::from(&evicted.file_path);
            if target.starts_with(&dir) {
                let _ = fs::remove_file(&target);
            }
        }
    }
    if let Ok(raw) = serde_json::to_string_pretty(&list) {
        let _ = fs::write(history_file_path(data_dir), raw);
    }
}

pub fn delete_studio_history_item(data_dir: &Path, item_id: &str) -> Vec<StudioHistoryItem> {
    let mut list = load_studio_history(data_dir);
    if let Some(pos) = list.iter().position(|x| x.id == item_id) {
        let removed = list.remove(pos);
        // Only remove files inside our own gemini_studio directory for safety
        let studio_root = studio_assets_dir(data_dir);
        let target = PathBuf::from(&removed.file_path);
        if target.starts_with(&studio_root) {
            let _ = fs::remove_file(&target);
        }
        if let Ok(raw) = serde_json::to_string_pretty(&list) {
            let _ = fs::write(history_file_path(data_dir), raw);
        }
    }
    list
}

fn unix_ms_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn unix_secs_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn guess_image_mime(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/png",
    }
}

pub fn ext_for_mime(mime: &str) -> &'static str {
    let low = mime.to_ascii_lowercase();
    if low.contains("jpeg") || low.contains("jpg") {
        "jpg"
    } else if low.contains("webp") {
        "webp"
    } else if low.contains("mpeg") || low.contains("mp3") {
        "mp3"
    } else if low.contains("wav") || low.contains("pcm") || low.contains("l16") {
        "wav"
    } else {
        "png"
    }
}

pub fn parse_pcm_sample_rate(mime: &str) -> u32 {
    for part in mime.split(';') {
        if let Some((k, v)) = part.trim().split_once('=') {
            if k.trim().eq_ignore_ascii_case("rate") {
                if let Ok(hz) = v.trim().parse::<u32>() {
                    if (8_000..=192_000).contains(&hz) {
                        return hz;
                    }
                }
            }
        }
    }
    24_000
}

/// Wraps raw 16-bit mono little-endian PCM bytes (`audio/pcm` / `audio/L16;rate=24000`) in a standard
/// 44-byte RIFF/WAVE container so Chromium `<audio controls>` plays Gemini 3.8 TTS without format errors.
pub fn ensure_riff_wav_header(bytes: Vec<u8>, sample_rate: u32) -> Vec<u8> {
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        return bytes;
    }
    let data_len = bytes.len() as u32;
    let riff_len = 36u32.saturating_add(data_len);
    let channels = 1u16;
    let bits_per_sample = 16u16;
    let byte_rate = sample_rate * (channels as u32) * (bits_per_sample as u32 / 8);
    let block_align = channels * (bits_per_sample / 8);

    let mut out = Vec::with_capacity(44 + bytes.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM = 1
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&bytes);
    out
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() { input[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut lut = [0xFFu8; 256];
    for (i, &c) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
        .iter()
        .enumerate()
    {
        lut[c as usize] = i as u8;
    }
    // Support URL-safe base64 variants just in case
    lut[b'-' as usize] = 62;
    lut[b'_' as usize] = 63;

    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;

    for b in input.bytes() {
        if b.is_ascii_whitespace() || b == b'=' {
            continue;
        }
        let val = lut[b as usize];
        if val == 0xFF {
            return Err("Base64 数据包含非法字符".into());
        }
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

pub fn normalize_text_model(model: &str) -> &'static str {
    match model.trim() {
        "gemini-4-neon" => "gemini-4-neon",
        "gemini-3.5-flash-lite" => "gemini-3.5-flash-lite",
        _ => "gemini-4-hydrogen",
    }
}

pub fn normalize_banana_model(model: &str) -> &'static str {
    match model.trim() {
        "gemini-nano-banana-3" => "gemini-nano-banana-3",
        "gemini-3.1-flash-lite-image" => "gemini-3.1-flash-lite-image",
        _ => "gemini-nano-banana-2.1",
    }
}

pub fn normalize_tts_model(model: &str) -> &'static str {
    match model.trim() {
        "gemini-3.8-flash-lite-tts" => "gemini-3.8-flash-lite-tts",
        _ => "gemini-3.8-flash-tts",
    }
}

pub fn build_text_payload(
    model: &str,
    prompt: &str,
    system_instruction: Option<&str>,
    ref_image_b64: Option<(&str, &str)>,
    previous_interaction_id: Option<&str>,
) -> Value {
    let mut parts: Vec<Value> = vec![json!({
        "type": "text",
        "text": prompt.trim(),
    })];
    if let Some((mime, b64)) = ref_image_b64 {
        parts.push(json!({
            "type": "image",
            "mime_type": mime,
            "data": b64,
        }));
    }
    let mut body = json!({
        "model": normalize_text_model(model),
        "input": parts,
    });
    if let Some(sys) = system_instruction.map(str::trim).filter(|s| !s.is_empty()) {
        body["system_instruction"] = json!(sys);
    }
    if let Some(prev) = previous_interaction_id.map(str::trim).filter(|s| !s.is_empty()) {
        body["previous_interaction_id"] = json!(prev);
    }
    body
}

pub fn build_banana_payload(
    model: &str,
    prompt: &str,
    aspect_ratio: &str,
    image_size: &str,
    ref_image_b64: Option<(&str, &str)>,
    previous_interaction_id: Option<&str>,
) -> Value {
    let norm_model = normalize_banana_model(model);
    let ratio = match aspect_ratio.trim() {
        "16:9" | "9:16" | "4:3" | "3:4" | "3:2" | "2:3" | "21:9" | "1:1" => aspect_ratio.trim(),
        _ => "16:9",
    };
    let size = match image_size.trim().to_ascii_uppercase().as_str() {
        "4K" => "4K",
        "2K" => "2K",
        "1K" => "1K",
        _ => "2K",
    };

    let mut parts: Vec<Value> = vec![json!({
        "type": "text",
        "text": prompt.trim(),
    })];
    if let Some((mime, b64)) = ref_image_b64 {
        parts.push(json!({
            "type": "image",
            "mime_type": mime,
            "data": b64,
        }));
    }

    let mut body = json!({
        "model": norm_model,
        "input": parts,
        "response_format": {
            "type": "image",
            "aspect_ratio": ratio,
            "image_size": size,
        }
    });
    if let Some(prev) = previous_interaction_id.map(str::trim).filter(|s| !s.is_empty()) {
        body["previous_interaction_id"] = json!(prev);
    }
    body
}

pub fn build_tts_payload(model: &str, text: &str, voice: &str, style: Option<&str>) -> Value {
    let norm_model = normalize_tts_model(model);
    let clean_voice = {
        let v = voice.trim();
        if v.is_empty() { "Kore" } else { v }
    };
    let mut text_part = json!({
        "type": "text",
        "text": text.trim(),
    });
    if let Some(st) = style.map(str::trim).filter(|s| !s.is_empty()) {
        text_part["annotations"] = json!([
            {
                "type": "speech_metadata",
                "style": st,
            }
        ]);
    }
    json!({
        "model": norm_model,
        "input": [
            {
                "type": "user_input",
                "content": [text_part],
            }
        ],
        "response_format": { "type": "audio" },
        "generation_config": {
            "speech_config": [
                { "voice": clean_voice }
            ]
        }
    })
}

/// Parses an official Gemini Interactions API JSON response from raw bytes, taking ownership of large
/// base64 blobs via `Value::take()` so peak memory stays minimal during 4K Nano Banana generation.
pub fn parse_interaction_response_bytes(raw_bytes: &[u8]) -> Result<ParsedInteractionOutput, String> {
    let mut v: Value = serde_json::from_slice(raw_bytes)
        .map_err(|e| format!("解析 Gemini 响应 JSON 失败: {}", e))?;

    if let Some(err_obj) = v.get("error") {
        let msg = err_obj
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("Gemini API 返回错误");
        return Err(msg.to_string());
    }

    let mut parsed = ParsedInteractionOutput {
        id: v
            .get("id")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        ..Default::default()
    };

    let mut texts: Vec<String> = Vec::new();
    fn visit_part_mut(part: &mut Value, texts: &mut Vec<String>, parsed: &mut ParsedInteractionOutput) {
        let ptype = part.get("type").and_then(|x| x.as_str()).unwrap_or("").to_string();
        match ptype.as_str() {
            "text" => {
                if let Some(Value::String(t)) = part.get_mut("text").map(Value::take) {
                    if !t.is_empty() {
                        texts.push(t);
                    }
                }
            }
            "image" => {
                let mime = part
                    .get("mime_type")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string())
                    .or_else(|| Some("image/png".to_string()));
                if let Some(Value::String(d)) = part.get_mut("data").map(Value::take) {
                    if !d.is_empty() {
                        parsed.image_b64 = Some(d);
                        parsed.image_mime = mime;
                    }
                }
            }
            "audio" => {
                let mime = part
                    .get("mime_type")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string())
                    .or_else(|| Some("audio/wav".to_string()));
                if let Some(Value::String(d)) = part.get_mut("data").map(Value::take) {
                    if !d.is_empty() {
                        parsed.audio_b64 = Some(d);
                        parsed.audio_mime = mime;
                    }
                }
            }
            _ => {}
        }
    }

    if let Some(steps) = v.get_mut("steps").and_then(|x| x.as_array_mut()) {
        for step in steps {
            let stype = step.get("type").and_then(|x| x.as_str()).unwrap_or("");
            if stype == "model_output" || stype.is_empty() {
                if let Some(content) = step.get_mut("content").and_then(|x| x.as_array_mut()) {
                    for part in content {
                        visit_part_mut(part, &mut texts, &mut parsed);
                    }
                }
            }
        }
    }

    if texts.is_empty() && parsed.image_b64.is_none() && parsed.audio_b64.is_none() {
        if let Some(outputs) = v.get_mut("outputs").and_then(|x| x.as_array_mut()) {
            for part in outputs {
                visit_part_mut(part, &mut texts, &mut parsed);
            }
        }
    }

    parsed.text = texts.join("\n").trim().to_string();
    Ok(parsed)
}

pub fn parse_interaction_response(raw_json: &str) -> Result<ParsedInteractionOutput, String> {
    parse_interaction_response_bytes(raw_json.as_bytes())
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn detect_explicit_proxy() -> Option<String> {
    for var in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
        if let Ok(val) = std::env::var(var) {
            let clean = val
                .trim()
                .trim_start_matches("http://")
                .trim_start_matches("https://")
                .trim_end_matches('/')
                .to_string();
            if !clean.is_empty() {
                return Some(clean);
            }
        }
    }
    None
}

fn probe_local_mihomo_proxy() -> Option<String> {
    for port in [7897u16, 7890u16, 10809u16] {
        let addr: SocketAddr = ([127, 0, 0, 1], port).into();
        if TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok() {
            return Some(format!("127.0.0.1:{}", port));
        }
    }
    None
}

fn winhttp_post_once(
    raw_url: &str,
    api_key: &str,
    json_body: &str,
    named_proxy: Option<&str>,
) -> Result<(u32, Vec<u8>), String> {
    let parsed = Url::parse(raw_url).map_err(|e| format!("API 地址无效: {}", e))?;
    let is_https = parsed.scheme() == "https";
    let host = parsed.host_str().ok_or("缺少主机名")?;
    let port = parsed
        .port_or_known_default()
        .unwrap_or(if is_https { 443 } else { 80 });
    let mut path_q = parsed.path().to_string();
    if let Some(q) = parsed.query() {
        path_q.push('?');
        path_q.push_str(q);
    }

    unsafe {
        let ua = wide_z("ImmersiveDeck-GeminiStudio/1.0");
        let proxy_w = named_proxy.map(wide_z);
        let (access_type, proxy_ptr) = match proxy_w.as_ref() {
            Some(pw) => (WINHTTP_ACCESS_TYPE_NAMED_PROXY, PCWSTR(pw.as_ptr())),
            None => (WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null()),
        };

        let h_session = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            access_type,
            proxy_ptr,
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return Err("WinHttpOpen 初始化失败".into());
        }
        // Generous receive timeout (300s) for 4K Nano Banana 3 and long reasoning turns
        let _ = WinHttpSetTimeouts(h_session, 15_000, 15_000, 30_000, 300_000);

        let host_w = wide_z(host);
        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), port, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err("无法连接到 Google Gemini API 服务器".into());
        }

        let method_w = wide_z("POST");
        let path_w = wide_z(&path_q);
        let flags = if is_https {
            WINHTTP_FLAG_SECURE
        } else {
            Default::default()
        };
        let h_req = WinHttpOpenRequest(
            h_connect,
            PCWSTR(method_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if h_req.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpOpenRequest 失败".into());
        }

        let headers_str = format!(
            "Content-Type: application/json\r\nx-goog-api-key: {}\r\nApi-Revision: {}\r\n",
            api_key.trim(),
            GEMINI_API_REVISION,
        );
        let headers_w: Vec<u16> = headers_str.encode_utf16().collect();
        let body_bytes = json_body.as_bytes();

        let sent = WinHttpSendRequest(
            h_req,
            Some(&headers_w),
            Some(body_bytes.as_ptr() as *const _),
            body_bytes.len() as u32,
            body_bytes.len() as u32,
            0,
        );

        let mut status_code: u32 = 0;
        let mut result_bytes: Vec<u8> = Vec::new();
        let mut err_msg: Option<String> = None;

        if sent.is_ok() && WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_ok() {
            let mut status_len = std::mem::size_of::<u32>() as u32;
            let _ = WinHttpQueryHeaders(
                h_req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status_code as *mut u32 as *mut _),
                &mut status_len,
                std::ptr::null_mut(),
            );
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(h_req, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let mut chunk = vec![0u8; avail as usize];
                let mut read: u32 = 0;
                if WinHttpReadData(h_req, chunk.as_mut_ptr() as *mut _, avail, &mut read).is_err()
                    || read == 0
                {
                    break;
                }
                result_bytes.extend_from_slice(&chunk[..read as usize]);
                if result_bytes.len() > MAX_RESPONSE_BYTES {
                    break;
                }
            }
        } else {
            err_msg = Some("连接 Google Gemini API 失败或超时（请检查代理/VPN 是否已开启）".into());
        }

        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);

        if let Some(e) = err_msg {
            return Err(e);
        }
        Ok((status_code, result_bytes))
    }
}

fn post_gemini_interaction_bytes(api_key: &str, json_body: &str) -> Result<Vec<u8>, String> {
    if api_key.trim().is_empty() {
        return Err("请先在左侧配置你的 Google Gemini API Key（可在 aistudio.google.com 免费获取）".into());
    }

    // Fast-probe local Clash/Mihomo (<1ms localhost check) BEFORE risking a 15s direct-connect blackhole timeout!
    let explicit = detect_explicit_proxy();
    let res = match explicit.as_deref() {
        Some(px) => winhttp_post_once(GEMINI_INTERACTIONS_URL, api_key, json_body, Some(px)),
        None => {
            if let Some(mihomo) = probe_local_mihomo_proxy() {
                match winhttp_post_once(GEMINI_INTERACTIONS_URL, api_key, json_body, Some(&mihomo)) {
                    Ok(ok) => Ok(ok),
                    Err(_) => winhttp_post_once(GEMINI_INTERACTIONS_URL, api_key, json_body, None),
                }
            } else {
                winhttp_post_once(GEMINI_INTERACTIONS_URL, api_key, json_body, None)
            }
        }
    }?;

    let (status, body) = res;
    if !(200..300).contains(&status) {
        if let Ok(v) = serde_json::from_slice::<Value>(&body) {
            if let Some(msg) = v.pointer("/error/message").and_then(|x| x.as_str()) {
                return Err(format!("Gemini API (HTTP {}): {}", status, msg));
            }
        }
        let preview: String = String::from_utf8_lossy(&body).chars().take(260).collect();
        return Err(format!("Gemini API 返回 HTTP {}: {}", status, preview));
    }
    Ok(body)
}

fn read_optional_ref_image(ref_path: Option<&str>) -> Result<Option<(String, String)>, String> {
    let Some(p_str) = ref_path.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let p = Path::new(p_str);
    if !p.is_file() {
        return Err(format!("参考图不存在: {}", p_str));
    }
    let bytes = fs::read(p).map_err(|e| format!("读取参考图失败: {}", e))?;
    if bytes.len() > 20 * 1024 * 1024 {
        return Err("参考图超过 20MB，请选择更小的图片".into());
    }
    let mime = guess_image_mime(p).to_string();
    let b64 = encode_base64(&bytes);
    Ok(Some((mime, b64)))
}

pub fn run_text_creation(
    api_key: &str,
    model: &str,
    prompt: &str,
    system_instruction: Option<&str>,
    ref_image_path: Option<&str>,
    previous_interaction_id: Option<&str>,
) -> Result<TextCreationResult, String> {
    if prompt.trim().is_empty() {
        return Err("请输入创作提示词".into());
    }
    let norm_model = normalize_text_model(model);
    let json_body = {
        let ref_img = read_optional_ref_image(ref_image_path)?;
        let ref_pair = ref_img.as_ref().map(|(m, b)| (m.as_str(), b.as_str()));
        let payload = build_text_payload(
            norm_model,
            prompt,
            system_instruction,
            ref_pair,
            previous_interaction_id,
        );
        serde_json::to_string(&payload).map_err(|e| e.to_string())?
    };
    let raw = post_gemini_interaction_bytes(api_key, &json_body)?;
    drop(json_body);
    let parsed = parse_interaction_response_bytes(&raw)?;
    drop(raw);
    if parsed.text.is_empty() {
        return Err("Gemini 返回了空文本，请换个提示词重试".into());
    }
    Ok(TextCreationResult {
        interaction_id: parsed.id,
        model: norm_model.to_string(),
        text: parsed.text,
    })
}

pub fn run_banana_generation(
    api_key: &str,
    data_dir: &Path,
    model: &str,
    prompt: &str,
    aspect_ratio: &str,
    image_size: &str,
    ref_image_path: Option<&str>,
    previous_interaction_id: Option<&str>,
) -> Result<BananaResult, String> {
    if prompt.trim().is_empty() {
        return Err("请输入 Nano Banana 画面描述或修图指令".into());
    }
    let norm_model = normalize_banana_model(model);
    let json_body = {
        let ref_img = read_optional_ref_image(ref_image_path)?;
        let ref_pair = ref_img.as_ref().map(|(m, b)| (m.as_str(), b.as_str()));
        let payload = build_banana_payload(
            norm_model,
            prompt,
            aspect_ratio,
            image_size,
            ref_pair,
            previous_interaction_id,
        );
        serde_json::to_string(&payload).map_err(|e| e.to_string())?
    };
    let raw = post_gemini_interaction_bytes(api_key, &json_body)?;
    drop(json_body);
    let parsed = parse_interaction_response_bytes(&raw)?;
    drop(raw);

    let b64 = parsed.image_b64.ok_or_else(|| {
        if !parsed.text.is_empty() {
            format!("模型未返回图片，回复内容: {}", parsed.text)
        } else {
            "Nano Banana 未返回图片数据，请检查提示词或模型权限".to_string()
        }
    })?;
    let mime = parsed.image_mime.as_deref().unwrap_or("image/png").to_string();
    let bytes = decode_base64(&b64)?;
    drop(b64);

    let dir = studio_assets_dir(data_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("创建生图目录失败: {}", e))?;
    let ts = unix_ms_now();
    let filename = format!("banana_{}.{}", ts, ext_for_mime(&mime));
    let out_path = dir.join(&filename);
    fs::write(&out_path, &bytes).map_err(|e| format!("保存生图文件失败: {}", e))?;

    let path_str = out_path.to_string_lossy().to_string();
    let item = StudioHistoryItem {
        id: format!("banana-{}", ts),
        kind: "banana".into(),
        model: norm_model.to_string(),
        prompt: prompt.trim().to_string(),
        file_path: path_str.clone(),
        interaction_id: parsed.id.clone(),
        meta: format!("{} · {}", aspect_ratio.trim(), image_size.trim()),
        created_at: unix_secs_now(),
    };
    append_studio_history(data_dir, &item);

    Ok(BananaResult {
        interaction_id: parsed.id,
        model: norm_model.to_string(),
        image_path: path_str,
        text: parsed.text,
        aspect_ratio: aspect_ratio.trim().to_string(),
        image_size: image_size.trim().to_string(),
        item,
    })
}

pub fn run_tts_generation(
    api_key: &str,
    data_dir: &Path,
    model: &str,
    text: &str,
    voice: &str,
    style: Option<&str>,
) -> Result<TtsResult, String> {
    if text.trim().is_empty() {
        return Err("请输入需要合成语音的台词文本".into());
    }
    let norm_model = normalize_tts_model(model);
    let clean_voice = {
        let v = voice.trim();
        if v.is_empty() { "Kore" } else { v }
    };
    let clean_style = style.map(str::trim).unwrap_or("").to_string();
    let json_body = {
        let payload = build_tts_payload(
            norm_model,
            text,
            clean_voice,
            if clean_style.is_empty() {
                None
            } else {
                Some(clean_style.as_str())
            },
        );
        serde_json::to_string(&payload).map_err(|e| e.to_string())?
    };
    let raw = post_gemini_interaction_bytes(api_key, &json_body)?;
    drop(json_body);
    let parsed = parse_interaction_response_bytes(&raw)?;
    drop(raw);

    let b64 = parsed
        .audio_b64
        .ok_or_else(|| "Gemini 3.8 TTS 未返回音频数据，请稍后重试".to_string())?;
    let mime = parsed.audio_mime.as_deref().unwrap_or("audio/wav").to_string();
    let raw_audio = decode_base64(&b64)?;
    drop(b64);
    let ext = ext_for_mime(&mime);
    let bytes = if ext == "wav" {
        ensure_riff_wav_header(raw_audio, parse_pcm_sample_rate(&mime))
    } else {
        raw_audio
    };

    let dir = studio_assets_dir(data_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("创建配音目录失败: {}", e))?;
    let ts = unix_ms_now();
    let filename = format!("tts_{}.{}", ts, ext);
    let out_path = dir.join(&filename);
    fs::write(&out_path, &bytes).map_err(|e| format!("保存音频文件失败: {}", e))?;

    let path_str = out_path.to_string_lossy().to_string();
    let meta = if clean_style.is_empty() {
        clean_voice.to_string()
    } else {
        format!("{} · {}", clean_voice, clean_style)
    };
    let item = StudioHistoryItem {
        id: format!("tts-{}", ts),
        kind: "tts".into(),
        model: norm_model.to_string(),
        prompt: text.trim().to_string(),
        file_path: path_str.clone(),
        interaction_id: parsed.id.clone(),
        meta,
        created_at: unix_secs_now(),
    };
    append_studio_history(data_dir, &item);

    Ok(TtsResult {
        interaction_id: parsed.id,
        model: norm_model.to_string(),
        audio_path: path_str,
        voice: clean_voice.to_string(),
        style: clean_style,
        item,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_rfc4648_and_roundtrip() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");

        let sample: Vec<u8> = (0u8..=255u8).collect();
        let enc = encode_base64(&sample);
        let dec = decode_base64(&format!("{}\n", enc)).unwrap();
        assert_eq!(dec, sample);
    }

    #[test]
    fn build_text_payload_with_image_and_prev_id() {
        let p = build_text_payload(
            "gemini-4-neon",
            "润色这段文案",
            Some("专业简洁"),
            Some(("image/png", "AAAA")),
            Some("inter_123"),
        );
        assert_eq!(p["model"], "gemini-4-neon");
        assert_eq!(p["system_instruction"], "专业简洁");
        assert_eq!(p["previous_interaction_id"], "inter_123");
        assert_eq!(p["input"].as_array().unwrap().len(), 2);
        assert_eq!(p["input"][0]["type"], "text");
        assert_eq!(p["input"][1]["type"], "image");
        assert_eq!(p["input"][1]["mime_type"], "image/png");
    }

    #[test]
    fn build_banana_payload_sets_response_format() {
        let p = build_banana_payload(
            "gemini-nano-banana-3",
            "赛博朋克雨夜东京霓虹街景",
            "16:9",
            "4K",
            None,
            Some("inter_prev"),
        );
        assert_eq!(p["model"], "gemini-nano-banana-3");
        assert_eq!(p["response_format"]["type"], "image");
        assert_eq!(p["response_format"]["aspect_ratio"], "16:9");
        assert_eq!(p["response_format"]["image_size"], "4K");
        assert_eq!(p["previous_interaction_id"], "inter_prev");
    }

    #[test]
    fn build_tts_payload_handles_optional_style() {
        let without_style = build_tts_payload("gemini-3.8-flash-tts", "你好世界", "Kore", None);
        assert_eq!(without_style["model"], "gemini-3.8-flash-tts");
        assert_eq!(without_style["response_format"]["type"], "audio");
        assert_eq!(without_style["generation_config"]["speech_config"][0]["voice"], "Kore");
        assert!(without_style["input"][0]["content"][0].get("annotations").is_none());

        let with_style = build_tts_payload(
            "gemini-3.8-flash-lite-tts",
            "欢迎回来",
            "Aoede",
            Some("温柔自然"),
        );
        assert_eq!(with_style["model"], "gemini-3.8-flash-lite-tts");
        assert_eq!(
            with_style["input"][0]["content"][0]["annotations"][0]["type"],
            "speech_metadata"
        );
        assert_eq!(
            with_style["input"][0]["content"][0]["annotations"][0]["style"],
            "温柔自然"
        );
    }

    #[test]
    fn parse_interaction_response_extracts_text_image_and_audio() {
        let raw = r#"{
            "id": "int_abc",
            "steps": [
                {
                    "type": "model_output",
                    "content": [
                        { "type": "text", "text": "已为您生成" },
                        { "type": "image", "mime_type": "image/png", "data": "iVBORw==" },
                        { "type": "audio", "mime_type": "audio/wav", "data": "UklGRg==" }
                    ]
                }
            ]
        }"#;
        let parsed = parse_interaction_response(raw).unwrap();
        assert_eq!(parsed.id, "int_abc");
        assert_eq!(parsed.text, "已为您生成");
        assert_eq!(parsed.image_b64.as_deref(), Some("iVBORw=="));
        assert_eq!(parsed.image_mime.as_deref(), Some("image/png"));
        assert_eq!(parsed.audio_b64.as_deref(), Some("UklGRg=="));
        assert_eq!(parsed.audio_mime.as_deref(), Some("audio/wav"));
    }

    #[test]
    fn secret_key_save_load_and_mask_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("imdeck_gemini_test_{}", unix_ms_now()));
        save_gemini_api_key(&tmp, "  AIzaSyDemoTestKey123456  ").unwrap();
        let loaded = load_gemini_api_key(&tmp);
        assert_eq!(loaded, "AIzaSyDemoTestKey123456");
        assert_eq!(mask_api_key(&loaded), "AIza••••••3456");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn wraps_raw_pcm_in_valid_riff_wav_header_and_preserves_existing_wav() {
        assert_eq!(parse_pcm_sample_rate("audio/L16;codec=pcm;rate=24000"), 24_000);
        assert_eq!(parse_pcm_sample_rate("audio/pcm; rate=16000"), 16_000);
        assert_eq!(ext_for_mime("audio/L16;codec=pcm;rate=24000"), "wav");

        let raw_pcm = vec![0x12, 0x34, 0x56, 0x78];
        let wav = ensure_riff_wav_header(raw_pcm.clone(), 24_000);
        assert_eq!(wav.len(), 44 + 4);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 4);
        assert_eq!(&wav[44..], &raw_pcm[..]);

        // Idempotent when already RIFF/WAVE
        let wav_again = ensure_riff_wav_header(wav.clone(), 24_000);
        assert_eq!(wav_again.len(), wav.len());
    }
}
