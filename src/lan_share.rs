use crate::media_server::percent_decode;
use qrcode::QrCode;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::RandomState;
use std::fs::{self, File};
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedItemRecord {
    pub id: String,
    pub direction: String, // "phone_to_pc" | "pc_to_phone"
    pub kind: String,      // "file" | "text"
    pub name: String,
    pub path: Option<String>,
    pub text: Option<String>,
    pub size_bytes: u64,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanShareStatus {
    pub running: bool,
    pub url: String,
    pub qr_svg: String,
    pub save_dir: String,
    pub items: Vec<SharedItemRecord>,
}

struct ShareInner {
    running: Arc<AtomicBool>,
    url: String,
    qr_svg: String,
    save_dir: PathBuf,
    items: Arc<Mutex<Vec<SharedItemRecord>>>,
    pc_shared_files: Arc<Mutex<Vec<(String, PathBuf)>>>,
}

pub struct LanShareController {
    inner: Mutex<Option<ShareInner>>,
}

impl LanShareController {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }

    pub fn status(&self) -> LanShareStatus {
        let guard = self.inner.lock().ok();
        if let Some(Some(ref st)) = guard.as_deref() {
            if st.running.load(Ordering::Relaxed) {
                let items = st.items.lock().map(|g| g.clone()).unwrap_or_default();
                return LanShareStatus {
                    running: true,
                    url: st.url.clone(),
                    qr_svg: st.qr_svg.clone(),
                    save_dir: st.save_dir.to_string_lossy().to_string(),
                    items,
                };
            }
        }
        LanShareStatus {
            running: false,
            url: String::new(),
            qr_svg: String::new(),
            save_dir: default_share_dir().to_string_lossy().to_string(),
            items: Vec::new(),
        }
    }

    pub fn start<F>(&self, on_event: F) -> Result<LanShareStatus, String>
    where
        F: Fn(SharedItemRecord) + Send + Sync + 'static,
    {
        if self.status().running {
            return Ok(self.status());
        }
        let lan_ip = detect_lan_ipv4().ok_or_else(|| "未检测到局域网 IP，请先连接 Wi-Fi 或网线".to_string())?;
        let listener = TcpListener::bind("0.0.0.0:0")
            .map_err(|e| format!("启动局域网快传服务失败：{}", e))?;
        let _ = listener.set_nonblocking(true);
        let port = listener
            .local_addr()
            .map_err(|e| format!("获取服务端口失败：{}", e))?
            .port();

        let token = gen_short_token();
        let url = format!("http://{}:{}/?t={}", lan_ip, port, token);
        let qr_svg = render_qr_svg(&url);
        let save_dir = default_share_dir();
        let _ = fs::create_dir_all(&save_dir);

        let running = Arc::new(AtomicBool::new(true));
        let items = Arc::new(Mutex::new(Vec::<SharedItemRecord>::new()));
        let pc_shared_files = Arc::new(Mutex::new(Vec::<(String, PathBuf)>::new()));

        let r_bg = Arc::clone(&running);
        let tok_bg = token.clone();
        let dir_bg = save_dir.clone();
        let items_bg = Arc::clone(&items);
        let pc_bg = Arc::clone(&pc_shared_files);
        let cb = Arc::new(on_event);
        let active_clients = Arc::new( std::sync::atomic::AtomicUsize::new(0) );

        thread::spawn(move || {
            struct ClientSlotGuard(Arc<std::sync::atomic::AtomicUsize>);
            impl Drop for ClientSlotGuard {
                fn drop(&mut self) {
                    self.0.fetch_sub(1, Ordering::Relaxed);
                }
            }

            while r_bg.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        if active_clients.load(Ordering::Relaxed) >= 16 {
                            let _ = write_http(&stream, "503 Service Unavailable", "text/plain", b"Busy");
                            continue;
                        }
                        active_clients.fetch_add(1, Ordering::Relaxed);
                        let slot = ClientSlotGuard(Arc::clone(&active_clients));
                        let tok = tok_bg.clone();
                        let dir = dir_bg.clone();
                        let it = Arc::clone(&items_bg);
                        let pc = Arc::clone(&pc_bg);
                        let cb_ref = Arc::clone(&cb);
                        thread::spawn(move || {
                            let _keep_slot = slot;
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
                            let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
                            handle_lan_client(stream, &tok, &dir, &it, &pc, &*cb_ref);
                        });
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(60));
                    }
                    Err(_) => {
                        thread::sleep(Duration::from_millis(120));
                    }
                }
            }
        });

        if let Ok(mut g) = self.inner.lock() {
            *g = Some(ShareInner {
                running,
                url,
                qr_svg,
                save_dir,
                items,
                pc_shared_files,
            });
        }
        Ok(self.status())
    }

    pub fn stop(&self) -> LanShareStatus {
        if let Ok(mut g) = self.inner.lock() {
            if let Some(st) = g.take() {
                st.running.store(false, Ordering::Relaxed);
            }
        }
        self.status()
    }

    pub fn share_pc_text(&self, text: &str) -> Result<LanShareStatus, String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err("分享内容不能为空".into());
        }
        let guard = self.inner.lock().map_err(|_| "状态锁异常".to_string())?;
        let Some(ref st) = *guard else {
            return Err("请先开启局域网快传服务".into());
        };
        let rec = SharedItemRecord {
            id: format!("txt-{}", now_epoch()),
            direction: "pc_to_phone".into(),
            kind: "text".into(),
            name: trimmed.chars().take(48).collect(),
            path: None,
            text: Some(trimmed.to_string()),
            size_bytes: trimmed.len() as u64,
            created_at: now_epoch(),
        };
        if let Ok(mut it) = st.items.lock() {
            it.insert(0, rec);
            it.truncate(40);
        }
        drop(guard);
        Ok(self.status())
    }

    pub fn share_pc_file(&self, file_path: &str) -> Result<LanShareStatus, String> {
        let p = PathBuf::from(file_path.trim());
        if !p.is_file() {
            return Err("所选文件不存在".into());
        }
        let name = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string();
        let size_bytes = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        let id = format!("f-{}", now_epoch_millis());

        let guard = self.inner.lock().map_err(|_| "状态锁异常".to_string())?;
        let Some(ref st) = *guard else {
            return Err("请先开启局域网快传服务".into());
        };
        if let Ok(mut files) = st.pc_shared_files.lock() {
            files.push((id.clone(), p.clone()));
            if files.len() > 30 {
                files.remove(0);
            }
        }
        if let Ok(mut it) = st.items.lock() {
            it.insert(
                0,
                SharedItemRecord {
                    id,
                    direction: "pc_to_phone".into(),
                    kind: "file".into(),
                    name,
                    path: Some(p.to_string_lossy().to_string()),
                    text: None,
                    size_bytes,
                    created_at: now_epoch(),
                },
            );
            it.truncate(40);
        }
        drop(guard);
        Ok(self.status())
    }
}

fn default_share_dir() -> PathBuf {
    std::env::var("USERPROFILE")
        .map(|h| PathBuf::from(h).join("Downloads").join("ImmersiveDeck_Share"))
        .unwrap_or_else(|_| PathBuf::from("ImmersiveDeck_Share"))
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn now_epoch_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn gen_short_token() -> String {
    let mut h = RandomState::new().build_hasher();
    h.write_u128(now_epoch_millis());
    h.write_u32(std::process::id());
    format!("{:010x}", h.finish() & 0xFFFF_FFFF_FF)
}

pub fn detect_lan_ipv4() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("223.5.5.5:80").or_else(|_| sock.connect("8.8.8.8:80")).ok()?;
    let addr = sock.local_addr().ok()?;
    let ip = addr.ip().to_string();
    if ip.starts_with("127.") || ip == "0.0.0.0" {
        None
    } else {
        Some(ip)
    }
}

/// Pure-Rust offline SVG QR code generator (scannable by WeChat / iOS / Android camera).
pub fn render_qr_svg(data: &str) -> String {
    let Ok(code) = QrCode::new(data.as_bytes()) else {
        return String::new();
    };
    let width = code.width();
    let quiet = 3usize;
    let total = width + quiet * 2;
    let mut rects = String::with_capacity(width * width * 24);
    for y in 0..width {
        for x in 0..width {
            if code[(x, y)] == qrcode::Color::Dark {
                rects.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"1\" height=\"1\"/>",
                    x + quiet,
                    y + quiet
                ));
            }
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {0} {0}\" shape-rendering=\"crispEdges\"><rect width=\"{0}\" height=\"{0}\" rx=\"2\" fill=\"#ffffff\"/><g fill=\"#0b1120\">{1}</g></svg>",
        total, rects
    )
}

fn parse_query_param(target: &str, key: &str) -> Option<String> {
    let (_, q) = target.split_once('?')?;
    for pair in q.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            return Some(percent_decode(v));
        }
    }
    None
}

fn sanitize_filename(raw: &str) -> String {
    let base = raw
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("upload.bin");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    if cleaned.trim().is_empty() {
        format!("file_{}.bin", now_epoch())
    } else {
        cleaned
    }
}

fn write_http(mut stream: &TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
}

fn handle_lan_client<F>(
    stream: TcpStream,
    expected_token: &str,
    save_dir: &Path,
    items: &Arc<Mutex<Vec<SharedItemRecord>>>,
    pc_files: &Arc<Mutex<Vec<(String, PathBuf)>>>,
    on_event: &F,
) where
    F: Fn(SharedItemRecord),
{
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut req_line = String::new();
    if (&mut reader).take(4096).read_line(&mut req_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let method = parts[0];
    let target = parts[1];

    // Authenticate token BEFORE parsing arbitrary header lines on 0.0.0.0!
    let tok = parse_query_param(target, "t").unwrap_or_default();
    if tok != expected_token {
        write_http(&stream, "403 Forbidden", "text/plain; charset=utf-8", b"Invalid token");
        return;
    }

    let mut content_length: usize = 0;
    let mut custom_filename = String::new();
    let mut hdr_bytes = 0usize;
    for _ in 0..64 {
        let mut line = String::new();
        let n = (&mut reader).take(4096).read_line(&mut line).unwrap_or(0);
        if n == 0 {
            break;
        }
        hdr_bytes += n;
        if hdr_bytes > 16 * 1024 {
            write_http(&stream, "431 Request Header Fields Too Large", "text/plain", b"Headers too large");
            return;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            if kl == "content-length" {
                content_length = v.trim().parse().unwrap_or(0);
            } else if kl == "x-filename" {
                custom_filename = percent_decode(v.trim());
            }
        }
    }

    let path_only = target.split('?').next().unwrap_or("/");
    match (method, path_only) {
        ("GET", "/") => {
            let html = MOBILE_SHARE_HTML.replace("__TOKEN__", expected_token);
            write_http(&stream, "200 OK", "text/html; charset=utf-8", html.as_bytes());
        }
        ("GET", "/api/items") => {
            let list = items.lock().map(|g| g.clone()).unwrap_or_default();
            let json = serde_json::to_vec(&list).unwrap_or_else(|_| b"[]".to_vec());
            write_http(&stream, "200 OK", "application/json; charset=utf-8", &json);
        }
        ("GET", "/api/download") => {
            let id = parse_query_param(target, "id").unwrap_or_default();
            let found = pc_files
                .lock()
                .ok()
                .and_then(|g| g.iter().find(|(fid, _)| fid == &id).map(|(_, p)| p.clone()));
            if let Some(p) = found {
                if let Ok(mut f) = File::open(&p) {
                    let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("download.bin");
                    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"{}\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        fname.replace('"', ""),
                        size
                    );
                    let mut s = stream;
                    if s.write_all(hdr.as_bytes()).is_ok() {
                        let _ = std::io::copy(&mut f, &mut s);
                    }
                    return;
                }
            }
            write_http(&stream, "404 Not Found", "text/plain; charset=utf-8", b"Not found");
        }
        ("POST", "/api/text") => {
            if content_length == 0 || content_length > 256 * 1024 {
                write_http(&stream, "400 Bad Request", "text/plain; charset=utf-8", b"Bad length");
                return;
            }
            let mut body = vec![0u8; content_length];
            if reader.read_exact(&mut body).is_err() {
                return;
            }
            let text = String::from_utf8_lossy(&body).trim().to_string();
            if text.is_empty() {
                write_http(&stream, "400 Bad Request", "text/plain; charset=utf-8", b"Empty");
                return;
            }
            let rec = SharedItemRecord {
                id: format!("pt-{}", now_epoch_millis()),
                direction: "phone_to_pc".into(),
                kind: "text".into(),
                name: text.chars().take(48).collect(),
                path: None,
                text: Some(text),
                size_bytes: body.len() as u64,
                created_at: now_epoch(),
            };
            if let Ok(mut g) = items.lock() {
                g.insert(0, rec.clone());
                g.truncate(40);
            }
            on_event(rec);
            write_http(&stream, "200 OK", "application/json", br#"{"ok":true}"#);
        }
        ("POST", "/api/upload") => {
            // Up to 512 MB direct streaming to disk
            if content_length == 0 || content_length > 512 * 1024 * 1024 {
                write_http(&stream, "413 Payload Too Large", "text/plain; charset=utf-8", b"Too large");
                return;
            }
            let fname_raw = parse_query_param(target, "name")
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(custom_filename);
            let safe_name = sanitize_filename(&fname_raw);
            let mut out_path = save_dir.join(&safe_name);
            if out_path.exists() {
                out_path = save_dir.join(format!("{}_{}", now_epoch(), safe_name));
            }
            let Ok(mut out_file) = File::create(&out_path) else {
                write_http(&stream, "500 Internal Server Error", "text/plain", b"Create failed");
                return;
            };
            let mut remaining = content_length;
            let mut buf = [0u8; 32768];
            let mut written = 0u64;
            while remaining > 0 {
                let to_read = remaining.min(buf.len());
                match reader.read(&mut buf[..to_read]) {
                    Ok(0) => break,
                    Ok(n) => {
                        if out_file.write_all(&buf[..n]).is_err() {
                            break;
                        }
                        remaining -= n;
                        written += n as u64;
                    }
                    Err(_) => break,
                }
            }
            drop(out_file);
            if remaining > 0 {
                let _ = fs::remove_file(&out_path);
                write_http(&stream, "400 Bad Request", "text/plain; charset=utf-8", b"Incomplete upload");
                return;
            }
            let rec = SharedItemRecord {
                id: format!("pf-{}", now_epoch_millis()),
                direction: "phone_to_pc".into(),
                kind: "file".into(),
                name: safe_name,
                path: Some(out_path.to_string_lossy().to_string()),
                text: None,
                size_bytes: written,
                created_at: now_epoch(),
            };
            if let Ok(mut g) = items.lock() {
                g.insert(0, rec.clone());
                g.truncate(40);
            }
            on_event(rec);
            write_http(&stream, "200 OK", "application/json", br#"{"ok":true}"#);
        }
        _ => write_http(&stream, "404 Not Found", "text/plain", b"Not found"),
    }
}

const MOBILE_SHARE_HTML: &str = r#"<!DOCTYPE html>
<html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1">
<title>ImmersiveDeck 局域网快传</title>
<style>
*{box-sizing:border-box}body{margin:0;padding:18px;font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif;background:#080d18;color:#eef5ff;min-height:100vh}
.card{background:rgba(255,255,255,.06);border:1px solid rgba(255,255,255,.12);border-radius:18px;padding:16px;margin-bottom:14px}
h1{font-size:18px;margin:0 0 4px}p.sub{margin:0 0 12px;font-size:12px;color:#9cb3d4}
textarea{width:100%;min-height:76px;border-radius:12px;border:1px solid rgba(255,255,255,.14);background:rgba(0,0,0,.35);color:#fff;padding:10px;font-size:14px}
.btn{display:inline-flex;align-items:center;justify-content:center;gap:6px;width:100%;margin-top:10px;padding:11px;border:none;border-radius:12px;background:linear-gradient(135deg,#38bdf8,#34d399);color:#04101c;font-weight:700;font-size:14px;cursor:pointer}
.row{display:flex;align-items:center;justify-content:space-between;gap:10px;padding:10px 0;border-bottom:1px solid rgba(255,255,255,.08)}
.row:last-child{border:none}.name{font-size:13px;word-break:break-all}.tag{font-size:11px;color:#7dd3fc;margin-right:6px}
.dl{padding:6px 12px;border-radius:9px;background:rgba(56,189,248,.22);color:#e0f2fe;text-decoration:none;font-size:12px;flex-shrink:0}
#st{font-size:12px;color:#6ee7b7;margin-top:8px;min-height:18px}
</style></head><body>
<div class="card"><h1>📱 ImmersiveDeck 局域网快传</h1><p class="sub">内网直连 · 零压缩传图/视频/文件 · 文字直达电脑剪贴板</p>
<input type="file" id="fi" multiple style="display:none"><button class="btn" onclick="document.getElementById('fi').click()">📤 选择照片 / 视频 / 文件发送到电脑</button>
<div id="st"></div></div>
<div class="card"><textarea id="tx" placeholder="输入或粘贴文字发送到电脑剪贴板..."></textarea><button class="btn" onclick="sendText()">📋 发送文字到电脑剪贴板</button></div>
<div class="card"><h1>📥 电脑分享过来的内容</h1><div id="list"></div></div>
<script>
const T="__TOKEN__";const st=document.getElementById("st");
document.getElementById("fi").addEventListener("change",async e=>{
  for(const f of e.target.files){
    st.textContent="正在发送 "+f.name+" ...";
    const r=await fetch("/api/upload?t="+T+"&name="+encodeURIComponent(f.name),{method:"POST",body:f});
    st.textContent=r.ok?"✅ 已发送："+f.name:"❌ 发送失败："+f.name;
  }
  e.target.value="";load();
});
async function sendText(){
  const el=document.getElementById("tx");const v=el.value.trim();if(!v)return;
  const r=await fetch("/api/text?t="+T,{method:"POST",body:v});
  if(r.ok){el.value="";st.textContent="✅ 已写入电脑剪贴板";load();}
}
async function load(){
  const r=await fetch("/api/items?t="+T);if(!r.ok)return;const arr=await r.json();
  const box=document.getElementById("list");
  const pc=arr.filter(x=>x.direction==="pc_to_phone");
  box.innerHTML=pc.length?pc.map(x=>x.kind==="file"
    ?`<div class="row"><div class="name"><span class="tag">文件</span>${x.name}</div><a class="dl" href="/api/download?t=${T}&id=${encodeURIComponent(x.id)}">下载</a></div>`
    :`<div class="row"><div class="name"><span class="tag">文字</span>${(x.text||"").replace(/</g,"&lt;")}</div><button class="dl" style="border:none" onclick="navigator.clipboard&&navigator.clipboard.writeText(${JSON.stringify(x.text||"")});st.textContent='已复制'">复制</button></div>`
  ).join(""):'<p class="sub" style="margin-top:8px">暂无电脑分享的文件或文字</p>';
}
load();setInterval(load,2500);
</script></body></html>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_qr_svg_and_sanitizes_filenames() {
        let svg = render_qr_svg("http://192.168.1.10:54321/?t=abc123");
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<rect"));
        assert!(svg.ends_with("</svg>"));

        assert_eq!(sanitize_filename(r"C:\evil\..\photo.jpg"), "photo.jpg");
        assert_eq!(sanitize_filename("a:b*c?.png"), "a_b_c_.png");
    }
}
