use std::collections::hash_map::RandomState;
use std::fs::File;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct MediaServerHandle {
    pub port: u16,
    pub token: String,
}

fn generate_token() -> String {
    let s1 = RandomState::new();
    let mut h1 = s1.build_hasher();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    h1.write_u128(nanos);
    h1.write_u32(std::process::id());
    let a = h1.finish();

    let s2 = RandomState::new();
    let mut h2 = s2.build_hasher();
    h2.write_u64(a ^ 0x9e37_79b9_7f4a_7c15);
    let b = h2.finish();
    format!("{:016x}{:016x}", a, b)
}

pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Pre-canonicalizes allow-list directories with an in-memory cache so repeated calls take <0.002ms
/// (zero repeated Win32 `CreateFileW` / `GetFinalPathNameByHandleW` syscalls) and HTTP media checks
/// only perform 1 `canonicalize(candidate)`.
pub fn canonicalize_allow_roots(raw_roots: &[PathBuf]) -> Vec<PathBuf> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CANON_CACHE: OnceLock<Mutex<HashMap<PathBuf, Option<PathBuf>>>> = OnceLock::new();
    let cache = CANON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut out = Vec::with_capacity(raw_roots.len());
    let mut guard = cache.lock().ok();
    for root in raw_roots {
        let maybe_canon = if let Some(ref mut map) = guard {
            if let Some(cached) = map.get(root) {
                cached.clone()
            } else {
                let c = std::fs::canonicalize(root).ok();
                if map.len() > 512 {
                    map.clear();
                }
                map.insert(root.clone(), c.clone());
                c
            }
        } else {
            std::fs::canonicalize(root).ok()
        };
        if let Some(canon) = maybe_canon {
            if !out.contains(&canon) {
                out.push(canon);
            }
        }
    }
    out
}

pub fn is_path_allowed(candidate: &Path, allow_roots: &[PathBuf]) -> bool {
    let Ok(canon_cand) = std::fs::canonicalize(candidate) else {
        return false;
    };
    if !canon_cand.is_file() {
        return false;
    }
    for root in allow_roots {
        if canon_cand.starts_with(root) {
            return true;
        }
        // Fallback for callers/tests passing non-canonicalized roots directly
        if !root.to_string_lossy().starts_with(r"\\?\") {
            if let Ok(canon_root) = std::fs::canonicalize(root) {
                if canon_cand.starts_with(&canon_root) {
                    return true;
                }
            }
        }
    }
    false
}

/// Maximum bytes served in a single response for open-ended `Range: bytes=<start>-` requests
/// on streaming video/audio files: 16 MiB streams ~2.6s of 50 Mbps 2K60 MP4 per chunk while
/// preventing 250 MB+ files from blocking a worker thread in one blast.
pub const OPEN_ENDED_MEDIA_RANGE_WINDOW: u64 = 16 * 1024 * 1024;

pub fn parse_range_header(header: &str, file_len: u64) -> Option<(u64, u64)> {
    parse_range_header_with_window(header, file_len, None)
}

pub fn parse_range_header_with_window(
    header: &str,
    file_len: u64,
    open_ended_max_len: Option<u64>,
) -> Option<(u64, u64)> {
    if file_len == 0 {
        return None;
    }
    let spec = header.trim().strip_prefix("bytes=")?;
    let first_range = spec.split(',').next()?.trim();
    let (start_s, end_s) = first_range.split_once('-')?;
    if start_s.is_empty() {
        let suffix: u64 = end_s.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = file_len.saturating_sub(suffix);
        return Some((start, file_len - 1));
    }
    let start: u64 = start_s.parse().ok()?;
    if start >= file_len {
        return None;
    }
    let end = if end_s.is_empty() {
        let full_end = file_len - 1;
        match open_ended_max_len.filter(|&w| w > 0) {
            Some(win) => full_end.min(start.saturating_add(win - 1)),
            None => full_end,
        }
    } else {
        end_s.parse::<u64>().ok()?.min(file_len - 1)
    };
    if end < start {
        return None;
    }
    Some((start, end))
}

fn content_type_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("avif") => "image/avif",
        Some("ico") => "image/x-icon",
        Some("svg") => "image/svg+xml",
        Some("pdf") => "application/pdf",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("ogg") => "audio/ogg",
        Some("flac") => "audio/flac",
        Some("m4a") => "audio/mp4",
        _ => "application/octet-stream",
    }
}

fn embedded_ui_asset(route: &str) -> Option<(&'static str, &'static [u8])> {
    match route {
        "/ui/" | "/ui/index.html" => Some(("text/html; charset=utf-8", include_bytes!("../ui/index.html"))),
        "/ui/style.css" => Some(("text/css; charset=utf-8", include_bytes!("../ui/style.css"))),
        "/ui/deck.js" => Some(("application/javascript; charset=utf-8", include_bytes!("../ui/deck.js"))),
        "/ui/interstellar_lock.js" => Some(("application/javascript; charset=utf-8", include_bytes!("../ui/interstellar_lock.js"))),
        "/ui/app.js" => Some(("application/javascript; charset=utf-8", include_bytes!("../ui/app.js"))),
        "/ui/voice_overlay.html" => Some(("text/html; charset=utf-8", include_bytes!("../ui/voice_overlay.html"))),
        "/ui/top_hud.html" => Some(("text/html; charset=utf-8", include_bytes!("../ui/top_hud.html"))),
        "/ui/cyberus_orb.html" => Some(("text/html; charset=utf-8", include_bytes!("../ui/cyberus_orb.html"))),
        "/ui/side_cards.html" => Some(("text/html; charset=utf-8", include_bytes!("../ui/side_cards.html"))),
        "/ui/screenshot_studio.html" => Some(("text/html; charset=utf-8", include_bytes!("../ui/screenshot_studio.html"))),
        "/ui/pin_window.html" => Some(("text/html; charset=utf-8", include_bytes!("../ui/pin_window.html"))),
        "/ui/clipboard_studio.html" => Some(("text/html; charset=utf-8", include_bytes!("../ui/clipboard_studio.html"))),
        "/ui/longshot_hud.html" => Some(("text/html; charset=utf-8", include_bytes!("../ui/longshot_hud.html"))),
        _ => None,
    }
}

static TEMP_PREVIEW_FILE: std::sync::OnceLock<RwLock<Option<PathBuf>>> = std::sync::OnceLock::new();

/// Authorizes a single file for File Hub Spacebar QuickLook streaming over `/media`
/// without widening `allow_roots` across the disk.
pub fn authorize_temp_preview_file(path: &Path) -> Option<PathBuf> {
    let canon = std::fs::canonicalize(path).ok()?;
    if !canon.is_file() {
        return None;
    }
    let cell = TEMP_PREVIEW_FILE.get_or_init(|| RwLock::new(None));
    if let Ok(mut g) = cell.write() {
        *g = Some(canon.clone());
    }
    Some(canon)
}

fn is_temp_preview_authorized(candidate: &Path) -> bool {
    let Some(cell) = TEMP_PREVIEW_FILE.get() else {
        return false;
    };
    let Ok(canon) = std::fs::canonicalize(candidate) else {
        return false;
    };
    cell.read()
        .ok()
        .and_then(|g| g.as_ref().map(|p| p == &canon))
        .unwrap_or(false)
}

fn write_status(stream: &mut TcpStream, code: u16, reason: &str) {
    let resp = format!(
        "HTTP/1.1 {} {}\r\nContent-Length: 0\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        code, reason
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
}

fn handle_client(mut stream: TcpStream, token: &str, allow_roots: &Arc<RwLock<Vec<PathBuf>>>) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).is_err() || req_line.is_empty() {
        return;
    }
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    if method != "GET" && method != "HEAD" {
        write_status(&mut stream, 405, "Method Not Allowed");
        return;
    }

    let mut range_hdr: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("range") {
                range_hdr = Some(v.trim().to_string());
            }
        }
    }

    let (route, query) = target.split_once('?').unwrap_or((target, ""));
    if let Some((ctype, bytes)) = embedded_ui_asset(route) {
        let hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            ctype,
            bytes.len()
        );
        if stream.write_all(hdr.as_bytes()).is_ok() && method != "HEAD" {
            let _ = stream.write_all(bytes);
        }
        return;
    }
    if route != "/media" {
        write_status(&mut stream, 404, "Not Found");
        return;
    }

    let mut req_token = None;
    let mut req_path = None;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            match k {
                "token" => req_token = Some(percent_decode(v)),
                "path" => req_path = Some(percent_decode(v)),
                _ => {}
            }
        }
    }

    if req_token.as_deref() != Some(token) {
        write_status(&mut stream, 403, "Forbidden");
        return;
    }
    let Some(raw_path) = req_path else {
        write_status(&mut stream, 400, "Bad Request");
        return;
    };
    let path = PathBuf::from(&raw_path);
    let allowed = allow_roots
        .read()
        .map(|roots| is_path_allowed(&path, &roots))
        .unwrap_or(false)
        || is_temp_preview_authorized(&path);
    if !allowed {
        write_status(&mut stream, 403, "Forbidden");
        return;
    }

    let Ok(mut file) = File::open(&path) else {
        write_status(&mut stream, 404, "Not Found");
        return;
    };
    let Ok(meta) = file.metadata() else {
        write_status(&mut stream, 500, "Internal Server Error");
        return;
    };
    let file_len = meta.len();
    let ctype = content_type_for(&path);

    let open_ended_win = if ctype.starts_with("video/") || ctype.starts_with("audio/") {
        Some(OPEN_ENDED_MEDIA_RANGE_WINDOW)
    } else {
        None
    };

    let (status_line, start, end) = if let Some(rh) = range_hdr {
        match parse_range_header_with_window(&rh, file_len, open_ended_win) {
            Some((s, e)) => ("HTTP/1.1 206 Partial Content", s, e),
            None => {
                write_status(&mut stream, 416, "Range Not Satisfiable");
                return;
            }
        }
    } else if file_len == 0 {
        let hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: 0\r\nAccept-Ranges: bytes\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
            ctype
        );
        let _ = stream.write_all(hdr.as_bytes());
        return;
    } else {
        ("HTTP/1.1 200 OK", 0, file_len - 1)
    };

    let content_len = end - start + 1;
    let mut hdr = format!(
        "{}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: private, max-age=3600\r\n",
        status_line, ctype, content_len
    );
    if status_line.contains("206") {
        hdr.push_str(&format!("Content-Range: bytes {}-{}/{}\r\n", start, end, file_len));
    }
    hdr.push_str("Connection: close\r\n\r\n");

    if stream.write_all(hdr.as_bytes()).is_err() || method == "HEAD" {
        return;
    }
    if file.seek(SeekFrom::Start(start)).is_err() {
        return;
    }

    let mut remaining = content_len;
    let mut buf = [0u8; 65536];
    while remaining > 0 {
        let want = (remaining as usize).min(buf.len());
        match file.read(&mut buf[..want]) {
            Ok(0) => break,
            Ok(n) => {
                if stream.write_all(&buf[..n]).is_err() {
                    break;
                }
                remaining -= n as u64;
            }
            Err(_) => break,
        }
    }
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
    // Graceful TCP FIN drain on Windows Winsock for full-file image responses (prevents RST
    // truncating 500KB+ local JPEGs in WebView2). Skip on streaming video/audio 206 chunks so
    // high-bitrate 50 Mbps wallpapers never stall 120ms between sequential Range requests.
    if !(status_line.contains("206") && (ctype.starts_with("video/") || ctype.starts_with("audio/"))) {
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(120)));
        let mut drain = [0u8; 256];
        while let Ok(n) = stream.read(&mut drain) {
            if n == 0 {
                break;
            }
        }
    }
}

impl MediaServerHandle {
    pub fn start(allow_roots: Arc<RwLock<Vec<PathBuf>>>) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let token = generate_token();
        let tok_clone = token.clone();

        thread::spawn(move || {
            for conn in listener.incoming().flatten() {
                let t = tok_clone.clone();
                let roots = Arc::clone(&allow_roots);
                thread::spawn(move || handle_client(conn, &t, &roots));
            }
        });

        Ok(Self { port, token })
    }

    pub fn media_url(&self, abs_path: &str) -> String {
        format!(
            "http://127.0.0.1:{}/media?token={}&path={}",
            self.port,
            self.token,
            percent_encode(abs_path)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    fn http_get(port: u16, req_line: &str, extra_headers: &str) -> Vec<u8> {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let req = format!(
            "GET {} HTTP/1.1\r\nHost: 127.0.0.1\r\n{}Connection: close\r\n\r\n",
            req_line, extra_headers
        );
        s.write_all(req.as_bytes()).unwrap();
        let mut buf = Vec::new();
        s.read_to_end(&mut buf).unwrap();
        buf
    }

    #[test]
    fn rejects_missing_or_wrong_token_with_403() {
        let dir = std::env::temp_dir().join(format!("imdeck_ms_tok_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("test.mp4");
        fs::write(&f, b"0123456789abcdef").unwrap();

        let srv = MediaServerHandle::start(Arc::new(RwLock::new(vec![dir.clone()]))).unwrap();
        let resp = http_get(srv.port, &format!("/media?token=wrong&path={}", percent_encode(&f.to_string_lossy())), "");
        assert!(String::from_utf8_lossy(&resp).starts_with("HTTP/1.1 403"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_path_traversal_and_outside_roots_with_403() {
        let dir = std::env::temp_dir().join(format!("imdeck_ms_trav_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let srv = MediaServerHandle::start(Arc::new(RwLock::new(vec![dir.clone()]))).unwrap();
        let resp = http_get(
            srv.port,
            &format!("/media?token={}&path=C%3A%5CWindows%5Cwin.ini", srv.token),
            "",
        );
        assert!(String::from_utf8_lossy(&resp).starts_with("HTTP/1.1 403"));
        assert!(!is_path_allowed(Path::new(r"C:\Windows\win.ini"), &[dir.clone()]));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn serves_http_206_partial_content_range_accurately() {
        let dir = std::env::temp_dir().join(format!("imdeck_ms_rng_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("clip.mp4");
        let payload: Vec<u8> = (0u8..64u8).collect();
        fs::write(&f, &payload).unwrap();

        let srv = MediaServerHandle::start(Arc::new(RwLock::new(vec![dir.clone()]))).unwrap();
        let url = srv.media_url(&f.to_string_lossy());
        let path_and_q = url.split("127.0.0.1:").nth(1).unwrap().split_once('/').unwrap().1;
        let resp = http_get(srv.port, &format!("/{}", path_and_q), "Range: bytes=10-25\r\n");
        let header_end = resp.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let headers = String::from_utf8_lossy(&resp[..header_end]);
        let body = &resp[header_end + 4..];
        assert!(headers.starts_with("HTTP/1.1 206 Partial Content"));
        assert!(headers.contains("Content-Range: bytes 10-25/64"));
        assert_eq!(body, &payload[10..=25]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_ended_video_range_is_capped_to_window_while_explicit_ranges_stay_exact() {
        let total = 250 * 1024 * 1024u64;
        assert_eq!(
            parse_range_header_with_window("bytes=0-", total, Some(OPEN_ENDED_MEDIA_RANGE_WINDOW)),
            Some((0, OPEN_ENDED_MEDIA_RANGE_WINDOW - 1))
        );
        assert_eq!(
            parse_range_header_with_window(
                &format!("bytes={}-", OPEN_ENDED_MEDIA_RANGE_WINDOW),
                total,
                Some(OPEN_ENDED_MEDIA_RANGE_WINDOW)
            ),
            Some((
                OPEN_ENDED_MEDIA_RANGE_WINDOW,
                OPEN_ENDED_MEDIA_RANGE_WINDOW * 2 - 1
            ))
        );
        // Near EOF should clamp cleanly to file_len - 1
        assert_eq!(
            parse_range_header_with_window(
                &format!("bytes={}-", total - 1024),
                total,
                Some(OPEN_ENDED_MEDIA_RANGE_WINDOW)
            ),
            Some((total - 1024, total - 1))
        );
        // Explicit end and suffix ranges must never be truncated by the open-ended window
        assert_eq!(
            parse_range_header_with_window("bytes=0-10000000", total, Some(OPEN_ENDED_MEDIA_RANGE_WINDOW)),
            Some((0, 10_000_000))
        );
        assert_eq!(
            parse_range_header_with_window("bytes=-1024", total, Some(OPEN_ENDED_MEDIA_RANGE_WINDOW)),
            Some((total - 1024, total - 1))
        );
    }

    #[test]
    fn canonicalize_allow_roots_allows_files_with_fast_prefix_match() {
        let dir = std::env::temp_dir().join(format!("imdeck_ms_canon_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("poster.png");
        fs::write(&f, b"png").unwrap();

        let roots = canonicalize_allow_roots(&[dir.clone()]);
        assert_eq!(roots.len(), 1);
        assert!(is_path_allowed(&f, &roots));
        assert!(!is_path_allowed(Path::new(r"C:\Windows\win.ini"), &roots));
        let _ = fs::remove_dir_all(&dir);
    }
}
