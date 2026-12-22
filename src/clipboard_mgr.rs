use crate::screenshot::{copy_png_bytes_to_clipboard, encode_rgba_to_png_bytes};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::BITMAPINFOHEADER;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_CONTROL, VK_LMENU, VK_LWIN, VK_RMENU, VK_RWIN, VK_V,
};

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const MAX_UNPINNED_ITEMS: usize = 80;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardEntry {
    pub id: u64,
    pub kind: String, // "text" | "url" | "code" | "image"
    pub text: String,
    pub preview: String,
    pub image_path: Option<String>,
    pub image_w: u32,
    pub image_h: u32,
    pub pinned: bool,
    pub created_ts: u64,
    pub char_count: usize,
    pub content_hash: u64,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ClipboardHistory {
    pub next_id: u64,
    pub items: Vec<ClipboardEntry>,
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn fnv1a_hash(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn classify_clipboard_text(text: &str) -> &'static str {
    let trimmed = text.trim();
    if (trimmed.starts_with("http://") || trimmed.starts_with("https://")) && !trimmed.contains('\n') && trimmed.len() < 2048 {
        return "url";
    }
    let lines = trimmed.lines().count();
    if lines >= 2
        && (trimmed.contains("fn ")
            || trimmed.contains("function ")
            || trimmed.contains("const ")
            || trimmed.contains("import ")
            || trimmed.contains("def ")
            || trimmed.contains("class ")
            || trimmed.contains("=>")
            || trimmed.contains("SELECT ")
            || (trimmed.contains('{') && trimmed.contains('}')))
    {
        return "code";
    }
    "text"
}

fn make_text_preview(text: &str) -> String {
    let compact: String = text
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .take(3)
        .collect::<Vec<_>>()
        .join(" ↵ ");
    let chars: Vec<char> = compact.chars().collect();
    if chars.len() > 160 {
        format!("{}…", chars[..160].iter().collect::<String>())
    } else {
        compact
    }
}

impl ClipboardHistory {
    pub fn load(path: &Path) -> Self {
        let mut h: Self = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if h.next_id == 0 {
            h.next_id = h.items.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        }
        // Drop image entries whose cached PNG no longer exists
        h.items.retain(|i| {
            i.kind != "image"
                || i.image_path
                    .as_deref()
                    .map(|p| Path::new(p).is_file())
                    .unwrap_or(false)
        });
        h
    }

    pub fn save(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn push_text(&mut self, text: String) -> bool {
        if text.trim().is_empty() || text.len() > 256_000 {
            return false;
        }
        let hash = fnv1a_hash(text.as_bytes());
        if let Some(pos) = self.items.iter().position(|i| i.kind != "image" && i.content_hash == hash) {
            let mut item = self.items.remove(pos);
            item.created_ts = now_unix_secs();
            self.insert_ordered(item);
            return true;
        }
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        let kind = classify_clipboard_text(&text).to_string();
        let preview = make_text_preview(&text);
        let char_count = text.chars().count();
        self.insert_ordered(ClipboardEntry {
            id,
            kind,
            text,
            preview,
            image_path: None,
            image_w: 0,
            image_h: 0,
            pinned: false,
            created_ts: now_unix_secs(),
            char_count,
            content_hash: hash,
        });
        self.enforce_limit();
        true
    }

    pub fn push_image(&mut self, png_bytes: &[u8], w: u32, h: u32, clip_dir: &Path) -> bool {
        if png_bytes.is_empty() || w == 0 || h == 0 {
            return false;
        }
        let hash = fnv1a_hash(png_bytes);
        if let Some(pos) = self.items.iter().position(|i| i.kind == "image" && i.content_hash == hash) {
            let mut item = self.items.remove(pos);
            item.created_ts = now_unix_secs();
            self.insert_ordered(item);
            return true;
        }
        let _ = std::fs::create_dir_all(clip_dir);
        let file_path = clip_dir.join(format!("clip_{:016x}.png", hash));
        if std::fs::write(&file_path, png_bytes).is_err() {
            return false;
        }
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        self.insert_ordered(ClipboardEntry {
            id,
            kind: "image".into(),
            text: String::new(),
            preview: format!("图片 · {} × {}", w, h),
            image_path: Some(file_path.to_string_lossy().to_string()),
            image_w: w,
            image_h: h,
            pinned: false,
            created_ts: now_unix_secs(),
            char_count: 0,
            content_hash: hash,
        });
        self.enforce_limit();
        true
    }

    fn insert_ordered(&mut self, entry: ClipboardEntry) {
        if entry.pinned {
            self.items.insert(0, entry);
        } else {
            let first_unpinned = self.items.iter().position(|i| !i.pinned).unwrap_or(self.items.len());
            self.items.insert(first_unpinned, entry);
        }
    }

    pub fn toggle_pin(&mut self, id: u64) -> bool {
        if let Some(pos) = self.items.iter().position(|i| i.id == id) {
            let mut item = self.items.remove(pos);
            item.pinned = !item.pinned;
            self.insert_ordered(item);
            return true;
        }
        false
    }

    pub fn delete_item(&mut self, id: u64) -> bool {
        if let Some(pos) = self.items.iter().position(|i| i.id == id) {
            let removed = self.items.remove(pos);
            if let Some(p) = removed.image_path {
                let _ = std::fs::remove_file(p);
            }
            return true;
        }
        false
    }

    pub fn clear_unpinned(&mut self) {
        let mut kept = Vec::new();
        for item in self.items.drain(..) {
            if item.pinned {
                kept.push(item);
            } else if let Some(p) = item.image_path {
                let _ = std::fs::remove_file(p);
            }
        }
        self.items = kept;
    }

    fn enforce_limit(&mut self) {
        let mut unpinned = 0usize;
        let mut kept = Vec::with_capacity(self.items.len());
        for item in self.items.drain(..) {
            if item.pinned {
                kept.push(item);
            } else if unpinned < MAX_UNPINNED_ITEMS {
                unpinned += 1;
                kept.push(item);
            } else if let Some(p) = item.image_path {
                let _ = std::fs::remove_file(p);
            }
        }
        self.items = kept;
    }
}

pub fn clipboard_sequence_number() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

pub enum RawClipContent {
    Text(String),
    Image { png_bytes: Vec<u8>, w: u32, h: u32 },
}

/// Decodes a standard 24bpp or 32bpp Win32 `CF_DIB` byte slice into top-down RGBA8.
pub fn decode_dib_to_rgba(dib: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let hdr_sz = std::mem::size_of::<BITMAPINFOHEADER>();
    if dib.len() < hdr_sz {
        return None;
    }
    let hdr: BITMAPINFOHEADER = unsafe { std::ptr::read_unaligned(dib.as_ptr() as *const BITMAPINFOHEADER) };
    let w = hdr.biWidth;
    let h_signed = hdr.biHeight;
    let h = h_signed.abs();
    if w <= 0 || h <= 0 || w > 8192 || h > 8192 {
        return None;
    }
    let bpp = hdr.biBitCount;
    if bpp != 24 && bpp != 32 {
        return None;
    }
    let mut pixel_offset = hdr.biSize as usize;
    // Handle BI_BITFIELDS (compression == 3) where 12 bytes of color masks follow a 40-byte header
    if hdr.biCompression == 3 && hdr.biSize == 40 {
        pixel_offset += 12;
    }
    let stride = (((w as usize) * (bpp as usize) + 31) / 32) * 4;
    let needed = pixel_offset.checked_add(stride.checked_mul(h as usize)?)?;
    if dib.len() < needed {
        return None;
    }
    let bottom_up = h_signed > 0;
    let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
    for row in 0..(h as usize) {
        let src_row = if bottom_up { (h as usize) - 1 - row } else { row };
        let src = &dib[pixel_offset + src_row * stride..pixel_offset + (src_row + 1) * stride];
        let dst = &mut rgba[row * (w as usize) * 4..(row + 1) * (w as usize) * 4];
        if bpp == 32 {
            for x in 0..(w as usize) {
                let si = x * 4;
                dst[si] = src[si + 2];
                dst[si + 1] = src[si + 1];
                dst[si + 2] = src[si];
                dst[si + 3] = 255;
            }
        } else {
            for x in 0..(w as usize) {
                let si = x * 3;
                let di = x * 4;
                dst[di] = src[si + 2];
                dst[di + 1] = src[si + 1];
                dst[di + 2] = src[si];
                dst[di + 3] = 255;
            }
        }
    }
    Some((w as u32, h as u32, rgba))
}

/// Reads current system clipboard text or image directly via Win32 API (zero PowerShell, <3ms).
pub fn read_system_clipboard_now() -> Option<RawClipContent> {
    unsafe {
        let has_text = IsClipboardFormatAvailable(CF_UNICODETEXT).is_ok();
        let has_dib = IsClipboardFormatAvailable(CF_DIB).is_ok();
        if !has_text && !has_dib {
            return None;
        }
        if OpenClipboard(HWND::default()).is_err() {
            return None;
        }
        let result = if has_text {
            GetClipboardData(CF_UNICODETEXT).ok().and_then(|h| {
                let hglob = HGLOBAL(h.0);
                let ptr = GlobalLock(hglob) as *const u16;
                if ptr.is_null() {
                    return None;
                }
                let max_u16 = (GlobalSize(hglob) / 2).min(262_144);
                let slice = std::slice::from_raw_parts(ptr, max_u16);
                let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                let s = String::from_utf16_lossy(&slice[..len]);
                let _ = GlobalUnlock(hglob);
                if s.trim().is_empty() { None } else { Some(RawClipContent::Text(s)) }
            })
        } else if has_dib {
            GetClipboardData(CF_DIB).ok().and_then(|h| {
                let hglob = HGLOBAL(h.0);
                let size = GlobalSize(hglob);
                let ptr = GlobalLock(hglob) as *const u8;
                if ptr.is_null() || size < 40 || size > 64 * 1024 * 1024 {
                    if !ptr.is_null() {
                        let _ = GlobalUnlock(hglob);
                    }
                    return None;
                }
                let dib = std::slice::from_raw_parts(ptr, size).to_vec();
                let _ = GlobalUnlock(hglob);
                let (w, h, rgba) = decode_dib_to_rgba(&dib)?;
                let png_bytes = encode_rgba_to_png_bytes(w, h, &rgba).ok()?;
                Some(RawClipContent::Image { png_bytes, w, h })
            })
        } else {
            None
        };
        let _ = CloseClipboard();
        result
    }
}

/// Encodes UTF-8 text (including Chinese, surrogate-pair emojis, and kaomoji) to null-terminated UTF-16LE for Win32 `CF_UNICODETEXT`.
pub fn encode_clipboard_utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Writes UTF-8 text directly to Windows clipboard via native `CF_UNICODETEXT` (<1ms, 100% lossless Unicode/Emoji/Chinese).
pub fn write_text_to_clipboard_fast(text: &str) -> Result<(), String> {
    let wide = encode_clipboard_utf16(text);
    let byte_len = wide.len() * 2;
    unsafe {
        let mut opened = false;
        for _ in 0..8 {
            if OpenClipboard(HWND::default()).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        if !opened {
            return Err("无法打开系统剪贴板".into());
        }
        let _ = EmptyClipboard();
        let hmem: HGLOBAL = match GlobalAlloc(GMEM_MOVEABLE, byte_len) {
            Ok(m) => m,
            Err(e) => {
                let _ = CloseClipboard();
                return Err(format!("分配剪贴板内存失败: {e}"));
            }
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = GlobalFree(hmem);
            let _ = CloseClipboard();
            return Err("锁定剪贴板内存失败".into());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);
        let res = SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0));
        if res.is_err() {
            let _ = GlobalFree(hmem);
        }
        let _ = CloseClipboard();
        res.map(|_| ()).map_err(|e| format!("写入文本剪贴板失败: {e}"))
    }
}

pub fn restore_entry_to_clipboard(entry: &ClipboardEntry) -> Result<(), String> {
    if entry.kind == "image" {
        let p = entry
            .image_path
            .as_deref()
            .ok_or_else(|| "图片缓存路径不存在".to_string())?;
        let bytes = std::fs::read(p).map_err(|e| format!("读取图片缓存失败: {e}"))?;
        copy_png_bytes_to_clipboard(&bytes).map(|_| ())
    } else {
        write_text_to_clipboard_fast(&entry.text)
    }
}

/// Releases lingering Win/Alt modifiers and sends a crisp `Ctrl + V` keystroke to the foreground window.
pub fn send_ctrl_v_paste() {
    let key_input = |vk: VIRTUAL_KEY, key_up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if key_up { KEYEVENTF_KEYUP } else { Default::default() },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let seq = [
        key_input(VK_LWIN, true),
        key_input(VK_RWIN, true),
        key_input(VK_LMENU, true),
        key_input(VK_RMENU, true),
        key_input(VK_CONTROL, false),
        key_input(VK_V, false),
        key_input(VK_V, true),
        key_input(VK_CONTROL, true),
    ];
    unsafe {
        let _ = SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn clipboard_cache_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("assets").join("clipboard")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screenshot::build_cf_dib_payload;

    #[test]
    fn clipboard_history_dedups_classifies_pins_and_prunes() {
        let mut h = ClipboardHistory::default();
        assert!(h.push_text("https://www.bilibili.com/video/BV1xx".into()));
        assert_eq!(h.items[0].kind, "url");

        assert!(h.push_text("fn main() {\n  println!(\"hi\");\n}".into()));
        assert_eq!(h.items[0].kind, "code");

        let url_id = h.items[1].id;
        assert!(h.toggle_pin(url_id));
        assert!(h.items[0].pinned);
        assert_eq!(h.items[0].id, url_id);

        // Deduping an existing item bumps it without duplicating
        assert!(h.push_text("https://www.bilibili.com/video/BV1xx".into()));
        assert_eq!(h.items.len(), 2);

        // Clear unpinned preserves pinned
        h.clear_unpinned();
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].id, url_id);
    }

    #[test]
    fn dib_decoder_roundtrips_cf_dib_payload() {
        let rgba = vec![
            10, 20, 30, 255, 40, 50, 60, 255,
            70, 80, 90, 255, 100, 110, 120, 255,
        ];
        let dib = build_cf_dib_payload(2, 2, &rgba).unwrap();
        let (w, h, out) = decode_dib_to_rgba(&dib).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(out, rgba);
    }

    #[test]
    fn utf16_clipboard_encoding_preserves_chinese_emoji_and_kaomoji() {
        let sample = "这泼天的富贵终于轮到我了 😂🚀 (๑•̀ㅂ•́)و✧";
        let wide = encode_clipboard_utf16(sample);
        assert_eq!(*wide.last().unwrap(), 0);
        let decoded = String::from_utf16(&wide[..wide.len() - 1]).unwrap();
        assert_eq!(decoded, sample);
    }
}
