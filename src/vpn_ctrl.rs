use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Storage::FileSystem::{FindClose, FindFirstFileW, FindNextFileW, WIN32_FIND_DATAW};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_READ, KEY_WRITE, REG_DWORD, REG_SZ, REG_VALUE_TYPE,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ControllerEndpoint {
    NamedPipe(String),
    Tcp(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MihomoConfig {
    pub endpoint: ControllerEndpoint,
    pub secret: String,
    pub mixed_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VpnNodeInfo {
    pub name: String,
    pub kind: String,
    pub delay_ms: Option<u32>,
    pub alive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VpnGroupInfo {
    pub name: String,
    pub kind: String,
    pub now: String,
    pub nodes: Vec<VpnNodeInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VpnSnapshot {
    pub installed: bool,
    pub running: bool,
    pub mode: String, // "rule" | "global" | "direct"
    pub tun_enabled: bool,
    pub system_proxy_enabled: bool,
    pub mixed_port: u16,
    pub active_group: String,
    pub active_node: String,
    pub active_delay_ms: Option<u32>,
    pub groups: Vec<VpnGroupInfo>,
    pub error: Option<String>,
}

fn clash_verge_config_dir() -> Option<PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    let primary = PathBuf::from(&appdata).join("io.github.clash-verge-rev.clash-verge-rev");
    if primary.exists() {
        return Some(primary);
    }
    let legacy = PathBuf::from(&appdata).join("io.github.clash-verge-rev");
    if legacy.exists() {
        return Some(legacy);
    }
    None
}

fn unquote_yaml_val(raw: &str) -> String {
    let s = raw.trim();
    if (s.starts_with('\'') && s.ends_with('\'') && s.len() >= 2)
        || (s.starts_with('"') && s.ends_with('"') && s.len() >= 2)
    {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

/// Parses `clash-verge.yaml` / `verge.yaml` content for Mihomo's external controller endpoint, secret & mixed port.
pub fn parse_mihomo_controller_from_yaml(clash_yaml: &str, verge_yaml: &str) -> Option<MihomoConfig> {
    let mut tcp_addr = String::new();
    let mut pipe_path = String::new();
    let mut secret = String::new();
    let mut mixed_port: u16 = 7897;

    for line in clash_yaml.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("external-controller-pipe:") {
            pipe_path = unquote_yaml_val(rest);
        } else if let Some(rest) = trimmed.strip_prefix("external-controller:") {
            tcp_addr = unquote_yaml_val(rest);
        } else if let Some(rest) = trimmed.strip_prefix("secret:") {
            secret = unquote_yaml_val(rest);
        } else if let Some(rest) = trimmed.strip_prefix("mixed-port:") {
            if let Ok(p) = unquote_yaml_val(rest).parse::<u16>() {
                if p > 0 {
                    mixed_port = p;
                }
            }
        }
    }

    for line in verge_yaml.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("verge_mixed_port:") {
            if let Ok(p) = unquote_yaml_val(rest).parse::<u16>() {
                if p > 0 {
                    mixed_port = p;
                }
            }
        }
    }

    let endpoint = if !tcp_addr.is_empty() {
        let norm = if tcp_addr.starts_with(':') {
            format!("127.0.0.1{}", tcp_addr)
        } else {
            tcp_addr
        };
        ControllerEndpoint::Tcp(norm)
    } else if !pipe_path.is_empty() {
        ControllerEndpoint::NamedPipe(pipe_path)
    } else {
        return None;
    };

    Some(MihomoConfig {
        endpoint,
        secret,
        mixed_port,
    })
}

/// Enumerates live Windows named pipes matching `\\.\pipe\verge-mihomo*` (or `mihomo*`),
/// so Clash Verge switching between Sidecar mode (`verge-mihomo-sidecar-release-...`) and
/// Service mode (`verge-mihomo-production-...`) is automatically healed with zero user action.
fn scan_live_mihomo_pipes() -> Vec<String> {
    let mut found = Vec::new();
    for pattern in [r"\\.\pipe\verge-mihomo-*", r"\\.\pipe\*mihomo*"] {
        let wide: Vec<u16> = pattern.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let mut data = WIN32_FIND_DATAW::default();
            if let Ok(handle) = FindFirstFileW(PCWSTR(wide.as_ptr()), &mut data) {
                if !handle.is_invalid() {
                    loop {
                        let len = data
                            .cFileName
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(data.cFileName.len());
                        let name = String::from_utf16_lossy(&data.cFileName[..len]);
                        if !name.is_empty() && name != "." && name != ".." {
                            let full = format!(r"\\.\pipe\{}", name);
                            if !found.contains(&full) {
                                found.push(full);
                            }
                        }
                        if FindNextFileW(handle, &mut data).is_err() {
                            break;
                        }
                    }
                    let _ = FindClose(handle);
                }
            }
        }
        if !found.is_empty() {
            break;
        }
    }
    found
}

pub fn choose_live_mihomo_pipe(configured: &str, live_pipes: &[String]) -> Option<String> {
    if live_pipes.is_empty() {
        return None;
    }
    if !configured.is_empty() {
        if let Some(exact) = live_pipes.iter().find(|p| p.eq_ignore_ascii_case(configured)) {
            return Some(exact.clone());
        }
        let swap_prod = configured.replace("sidecar-release", "production");
        if let Some(m) = live_pipes.iter().find(|p| p.eq_ignore_ascii_case(&swap_prod)) {
            return Some(m.clone());
        }
        let swap_sidecar = configured.replace("production", "sidecar-release");
        if let Some(m) = live_pipes.iter().find(|p| p.eq_ignore_ascii_case(&swap_sidecar)) {
            return Some(m.clone());
        }
    }
    // Prefer Clash Verge production/service pipe, then sidecar, then any mihomo pipe
    live_pipes
        .iter()
        .find(|p| p.to_ascii_lowercase().contains("verge-mihomo-production"))
        .or_else(|| live_pipes.iter().find(|p| p.to_ascii_lowercase().contains("verge-mihomo")))
        .or_else(|| live_pipes.first())
        .cloned()
}

pub fn discover_mihomo_config() -> Option<MihomoConfig> {
    let dir = clash_verge_config_dir()?;
    let clash_yaml = std::fs::read_to_string(dir.join("clash-verge.yaml"))
        .or_else(|_| std::fs::read_to_string(dir.join("config.yaml")))
        .unwrap_or_default();
    let verge_yaml = std::fs::read_to_string(dir.join("verge.yaml")).unwrap_or_default();
    let mut cfg = parse_mihomo_controller_from_yaml(&clash_yaml, &verge_yaml);

    if let Some(ref mut c) = cfg {
        if let ControllerEndpoint::NamedPipe(ref pipe) = c.endpoint {
            if !std::path::Path::new(pipe).exists() {
                let live = scan_live_mihomo_pipes();
                if let Some(best) = choose_live_mihomo_pipe(pipe, &live) {
                    c.endpoint = ControllerEndpoint::NamedPipe(best);
                }
            }
        }
        return cfg;
    }

    // Fallback: Clash Verge is installed & Mihomo pipe is live even if yaml omitted external-controller-pipe
    let live = scan_live_mihomo_pipes();
    choose_live_mihomo_pipe("", &live).map(|best| MihomoConfig {
        endpoint: ControllerEndpoint::NamedPipe(best),
        secret: String::new(),
        mixed_port: 7897,
    })
}

fn percent_encode_path_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn decode_chunked_body(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut pos = 0usize;
    while pos < raw.len() {
        let Some(crlf) = raw[pos..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_str = std::str::from_utf8(&raw[pos..pos + crlf])
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        let Ok(chunk_len) = usize::from_str_radix(size_str, 16) else {
            break;
        };
        pos += crlf + 2;
        if chunk_len == 0 {
            break;
        }
        let end = (pos + chunk_len).min(raw.len());
        out.extend_from_slice(&raw[pos..end]);
        pos = (end + 2).min(raw.len());
    }
    out
}

fn parse_http_response(raw: &[u8]) -> Result<(u16, Vec<u8>), String> {
    let header_end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "Mihomo 返回格式无效".to_string())?;
    let header_str = String::from_utf8_lossy(&raw[..header_end]);
    let mut lines = header_str.lines();
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let is_chunked = lines.any(|l| {
        let low = l.to_ascii_lowercase();
        low.starts_with("transfer-encoding:") && low.contains("chunked")
    });
    let body_raw = &raw[header_end + 4..];
    let body = if is_chunked {
        decode_chunked_body(body_raw)
    } else {
        body_raw.to_vec()
    };
    Ok((status, body))
}

fn mihomo_http_request(
    cfg: &MihomoConfig,
    method: &str,
    path_and_query: &str,
    body_json: Option<&Value>,
) -> Result<(u16, Value), String> {
    let body_bytes = body_json
        .map(|v| serde_json::to_vec(v).unwrap_or_default())
        .unwrap_or_default();

    let mut req = format!(
        "{} {} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n",
        method, path_and_query
    );
    if !cfg.secret.is_empty() {
        req.push_str(&format!("Authorization: Bearer {}\r\n", cfg.secret));
    }
    if !body_bytes.is_empty() {
        req.push_str("Content-Type: application/json\r\n");
        req.push_str(&format!("Content-Length: {}\r\n", body_bytes.len()));
    }
    req.push_str("\r\n");

    let mut raw_resp = Vec::with_capacity(4096);
    match &cfg.endpoint {
        ControllerEndpoint::NamedPipe(pipe) => {
            let mut f = OpenOptions::new()
                .read(true)
                .write(true)
                .open(pipe)
                .map_err(|e| format!("无法连接 Mihomo 管道 ({}): {}", pipe, e))?;
            f.write_all(req.as_bytes())
                .and_then(|_| {
                    if !body_bytes.is_empty() {
                        f.write_all(&body_bytes)
                    } else {
                        Ok(())
                    }
                })
                .and_then(|_| f.flush())
                .map_err(|e| format!("发送 Mihomo 请求失败: {e}"))?;
            let _ = f.read_to_end(&mut raw_resp);
        }
        ControllerEndpoint::Tcp(addr) => {
            let mut stream = TcpStream::connect(addr)
                .map_err(|e| format!("无法连接 Mihomo TCP ({}): {}", addr, e))?;
            let _ = stream.set_read_timeout(Some(Duration::from_secs(6)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
            stream
                .write_all(req.as_bytes())
                .and_then(|_| {
                    if !body_bytes.is_empty() {
                        stream.write_all(&body_bytes)
                    } else {
                        Ok(())
                    }
                })
                .and_then(|_| stream.flush())
                .map_err(|e| format!("发送 Mihomo 请求失败: {e}"))?;
            let _ = stream.read_to_end(&mut raw_resp);
        }
    }

    let (status, body) = parse_http_response(&raw_resp)?;
    let val = if body.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body).unwrap_or(Value::Null)
    };
    Ok((status, val))
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Reads Windows Internet Settings `ProxyEnable` (true when system proxy is active).
pub fn read_windows_system_proxy_enabled() -> bool {
    unsafe {
        let subkey = wide_z("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings");
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let val_name = wide_z("ProxyEnable");
        let mut val_type = REG_VALUE_TYPE::default();
        let mut data: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            Some(&mut val_type),
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut size),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        ok && data != 0
    }
}

/// Toggles Windows System Proxy (`ProxyEnable` + `ProxyServer = 127.0.0.1:<port>`) and notifies WinINet immediately!
pub fn set_windows_system_proxy(enable: bool, port: u16) -> Result<(), String> {
    unsafe {
        let subkey = wide_z("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings");
        let mut hkey = HKEY::default();
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_WRITE,
            &mut hkey,
        )
        .ok()
        .map_err(|e| format!("无法打开系统代理注册表项: {e}"))?;

        let enable_val: u32 = if enable { 1 } else { 0 };
        let k_enable = wide_z("ProxyEnable");
        let r1 = RegSetValueExW(
            hkey,
            PCWSTR(k_enable.as_ptr()),
            0,
            REG_DWORD,
            Some(&enable_val.to_le_bytes()),
        );
        if enable {
            let server = wide_z(&format!("127.0.0.1:{}", port));
            let k_server = wide_z("ProxyServer");
            let server_bytes =
                std::slice::from_raw_parts(server.as_ptr() as *const u8, server.len() * 2);
            let _ = RegSetValueExW(
                hkey,
                PCWSTR(k_server.as_ptr()),
                0,
                REG_SZ,
                Some(server_bytes),
            );
        }
        let _ = RegCloseKey(hkey);
        r1.ok().map_err(|e| format!("写入系统代理开关失败: {e}"))?;

        // Notify WinINet (Chrome/Edge/WebView2/Windows apps) to reload proxy settings immediately!
        let dll = wide_z("wininet.dll");
        if let Ok(hmod) = LoadLibraryW(PCWSTR(dll.as_ptr())) {
            if let Some(proc_fn) = GetProcAddress(hmod, PCSTR(b"InternetSetOptionW\0".as_ptr())) {
                type InternetSetOptionFn =
                    unsafe extern "system" fn(*mut std::ffi::c_void, u32, *mut std::ffi::c_void, u32) -> i32;
                let func: InternetSetOptionFn = std::mem::transmute(proc_fn);
                const INTERNET_OPTION_SETTINGS_CHANGED: u32 = 39;
                const INTERNET_OPTION_REFRESH: u32 = 37;
                let _ = func(std::ptr::null_mut(), INTERNET_OPTION_SETTINGS_CHANGED, std::ptr::null_mut(), 0);
                let _ = func(std::ptr::null_mut(), INTERNET_OPTION_REFRESH, std::ptr::null_mut(), 0);
            }
        }
    }
    Ok(())
}

fn extract_latest_delay(node_val: &Value) -> Option<u32> {
    node_val
        .get("history")
        .and_then(|h| h.as_array())
        .and_then(|arr| arr.last())
        .and_then(|entry| entry.get("delay"))
        .and_then(|d| d.as_u64())
        .filter(|&ms| ms > 0)
        .map(|ms| ms as u32)
}

/// Parses Mihomo `/configs` + `/proxies` JSON into a clean UI-ready `VpnSnapshot`.
pub fn parse_vpn_snapshot(
    configs_val: &Value,
    proxies_val: &Value,
    mixed_port: u16,
    system_proxy_enabled: bool,
) -> VpnSnapshot {
    let mode = configs_val
        .get("mode")
        .and_then(|v| v.as_str())
        .unwrap_or("rule")
        .to_ascii_lowercase();
    let tun_enabled = configs_val
        .get("tun")
        .and_then(|t| t.get("enable"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let proxies_map = proxies_val
        .get("proxies")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();

    let mut groups: Vec<VpnGroupInfo> = Vec::new();
    for (name, val) in &proxies_map {
        let kind = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
        if kind != "Selector" && kind != "URLTest" && kind != "Fallback" {
            continue;
        }
        // Hide GLOBAL unless user is in global mode, and skip empty groups
        if name == "GLOBAL" && mode != "global" {
            continue;
        }
        let now = val
            .get("now")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let all_names = val
            .get("all")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if all_names.is_empty() {
            continue;
        }
        let mut nodes = Vec::with_capacity(all_names.len());
        for item in all_names {
            if let Some(n) = item.as_str() {
                let meta = proxies_map.get(n);
                let nkind = meta
                    .and_then(|m| m.get("type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("Proxy")
                    .to_string();
                let alive = meta
                    .and_then(|m| m.get("alive"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let delay_ms = meta.and_then(extract_latest_delay);
                nodes.push(VpnNodeInfo {
                    name: n.to_string(),
                    kind: nkind,
                    delay_ms,
                    alive,
                });
            }
        }
        groups.push(VpnGroupInfo {
            name: name.clone(),
            kind: kind.to_string(),
            now,
            nodes,
        });
    }

    // Prioritize primary Selector groups first (and groups with the most nodes)
    groups.sort_by(|a, b| {
        let a_sel = a.kind == "Selector";
        let b_sel = b.kind == "Selector";
        b_sel
            .cmp(&a_sel)
            .then_with(|| b.nodes.len().cmp(&a.nodes.len()))
            .then_with(|| a.name.cmp(&b.name))
    });

    // Pick the primary active group (preferring Selector, or GLOBAL in global mode)
    let primary = if mode == "global" {
        groups.iter().find(|g| g.name == "GLOBAL").or_else(|| groups.first())
    } else {
        groups
            .iter()
            .find(|g| g.kind == "Selector" && g.name != "GLOBAL")
            .or_else(|| groups.first())
    };
    let active_group = primary.map(|g| g.name.clone()).unwrap_or_default();
    let active_node = primary.map(|g| g.now.clone()).unwrap_or_default();
    let active_delay_ms = proxies_map.get(&active_node).and_then(extract_latest_delay);

    VpnSnapshot {
        installed: true,
        running: true,
        mode,
        tun_enabled,
        system_proxy_enabled,
        mixed_port,
        active_group,
        active_node,
        active_delay_ms,
        groups,
        error: None,
    }
}

pub fn fetch_vpn_snapshot() -> VpnSnapshot {
    let sys_proxy = read_windows_system_proxy_enabled();
    let Some(cfg) = discover_mihomo_config() else {
        return VpnSnapshot {
            installed: false,
            running: false,
            mode: "direct".into(),
            tun_enabled: false,
            system_proxy_enabled: sys_proxy,
            mixed_port: 7897,
            active_group: String::new(),
            active_node: String::new(),
            active_delay_ms: None,
            groups: Vec::new(),
            error: Some("未检测到 Clash Verge Rev 配置文件".into()),
        };
    };

    let configs_res = mihomo_http_request(&cfg, "GET", "/configs", None);
    let proxies_res = mihomo_http_request(&cfg, "GET", "/proxies", None);

    match (configs_res, proxies_res) {
        (Ok((s1, cval)), Ok((s2, pval))) if s1 < 300 && s2 < 300 => {
            parse_vpn_snapshot(&cval, &pval, cfg.mixed_port, sys_proxy)
        }
        (Err(e), _) | (_, Err(e)) => VpnSnapshot {
            installed: true,
            running: false,
            mode: "direct".into(),
            tun_enabled: false,
            system_proxy_enabled: sys_proxy,
            mixed_port: cfg.mixed_port,
            active_group: String::new(),
            active_node: String::new(),
            active_delay_ms: None,
            groups: Vec::new(),
            error: Some(format!("Clash Verge / Mihomo 内核未运行 ({})", e)),
        },
        (Ok((s1, _)), Ok((s2, _))) => VpnSnapshot {
            installed: true,
            running: false,
            mode: "direct".into(),
            tun_enabled: false,
            system_proxy_enabled: sys_proxy,
            mixed_port: cfg.mixed_port,
            active_group: String::new(),
            active_node: String::new(),
            active_delay_ms: None,
            groups: Vec::new(),
            error: Some(format!("Mihomo 鉴权或接口返回异常 (HTTP {}/{})", s1, s2)),
        },
    }
}

pub fn set_vpn_mode(mode: &str) -> Result<VpnSnapshot, String> {
    let norm = match mode.trim().to_ascii_lowercase().as_str() {
        "rule" | "规则" => "rule",
        "global" | "全局" => "global",
        "direct" | "直连" => "direct",
        other => return Err(format!("不支持的代理模式: {}", other)),
    };
    let cfg = discover_mihomo_config().ok_or_else(|| "未检测到 Clash Verge 配置".to_string())?;
    let (status, _) = mihomo_http_request(&cfg, "PATCH", "/configs", Some(&json!({ "mode": norm })))?;
    if status >= 300 {
        return Err(format!("切换代理模式失败 (HTTP {})", status));
    }
    Ok(fetch_vpn_snapshot())
}

pub fn set_vpn_tun(enable: bool) -> Result<VpnSnapshot, String> {
    let cfg = discover_mihomo_config().ok_or_else(|| "未检测到 Clash Verge 配置".to_string())?;
    let (status, _) = mihomo_http_request(
        &cfg,
        "PATCH",
        "/configs",
        Some(&json!({ "tun": { "enable": enable } })),
    )?;
    if status >= 300 {
        return Err(format!("切换 TUN 模式失败 (HTTP {})", status));
    }
    Ok(fetch_vpn_snapshot())
}

pub fn select_vpn_node(group: &str, node: &str) -> Result<VpnSnapshot, String> {
    let cfg = discover_mihomo_config().ok_or_else(|| "未检测到 Clash Verge 配置".to_string())?;
    let path = format!("/proxies/{}", percent_encode_path_segment(group));
    let (status, _) = mihomo_http_request(&cfg, "PUT", &path, Some(&json!({ "name": node })))?;
    if status >= 300 {
        return Err(format!("切换节点失败 (HTTP {})", status));
    }
    Ok(fetch_vpn_snapshot())
}

/// Selects the first node in the primary Selector group matching a region/keyword (e.g. "日本", "香港", "新加坡", "美国").
pub fn select_vpn_node_by_keyword(keyword: &str) -> Result<(String, String, VpnSnapshot), String> {
    let snap = fetch_vpn_snapshot();
    if !snap.running {
        return Err(snap.error.unwrap_or_else(|| "VPN 内核未运行".into()));
    }
    let kw = keyword.trim().to_ascii_lowercase();
    let aliases: Vec<&str> = match kw.as_str() {
        "日本" | "jp" | "japan" | "东京" | "大阪" => vec!["日本", "东京", "大阪", "jp", "japan", "🇯🇵"],
        "香港" | "hk" | "hongkong" => vec!["香港", "hk", "hong kong", "🇭🇰"],
        "新加坡" | "sg" | "singapore" | "狮城" => vec!["新加坡", "狮城", "sg", "singapore", "🇸🇬"],
        "台湾" | "tw" | "taiwan" | "台北" => vec!["台湾", "台北", "tw", "taiwan", "🇹🇼"],
        "美国" | "us" | "usa" => vec!["美国", "美西", "美东", "洛杉矶", "us", "usa", "🇺🇸"],
        "韩国" | "kr" | "korea" | "首尔" => vec!["韩国", "首尔", "kr", "korea", "🇰🇷"],
        "英国" | "uk" | "伦敦" => vec!["英国", "伦敦", "uk", "🇬🇧"],
        _ => vec![kw.as_str()],
    };
    let group = snap
        .groups
        .iter()
        .find(|g| g.name == snap.active_group)
        .or_else(|| snap.groups.iter().find(|g| g.kind == "Selector"))
        .ok_or_else(|| "未找到可切换的代理策略组".to_string())?;

    // Prefer lowest-latency matching node if delays exist!
    let mut matches: Vec<&VpnNodeInfo> = group
        .nodes
        .iter()
        .filter(|n| {
            let low = n.name.to_ascii_lowercase();
            aliases.iter().any(|a| low.contains(a))
        })
        .collect();
    if matches.is_empty() {
        return Err(format!("在「{}」中未找到包含「{}」的节点", group.name, keyword));
    }
    matches.sort_by_key(|n| n.delay_ms.unwrap_or(99999));
    let picked = matches[0].name.clone();
    let gname = group.name.clone();
    let next_snap = select_vpn_node(&gname, &picked)?;
    Ok((gname, picked, next_snap))
}

pub fn test_vpn_group_delays(group: &str) -> Result<(HashMap<String, u32>, VpnSnapshot), String> {
    let cfg = discover_mihomo_config().ok_or_else(|| "未检测到 Clash Verge 配置".to_string())?;
    let path = format!(
        "/group/{}/delay?url=http%3A%2F%2Fwww.gstatic.com%2Fgenerate_204&timeout=4500",
        percent_encode_path_segment(group)
    );
    let (status, val) = mihomo_http_request(&cfg, "GET", &path, None)?;
    if status >= 300 {
        return Err(format!("节点测速失败 (HTTP {})", status));
    }
    let mut delays = HashMap::new();
    if let Some(obj) = val.as_object() {
        for (k, v) in obj {
            if let Some(ms) = v.as_u64() {
                delays.insert(k.clone(), ms as u32);
            }
        }
    }
    Ok((delays, fetch_vpn_snapshot()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_clash_verge_named_pipe_and_tcp_configs() {
        let yaml_pipe = r#"
mixed-port: 7897
external-controller: ''
secret: 'my-secret-token'
external-controller-pipe: \\.\pipe\verge-mihomo-sidecar-release-abc123
"#;
        let verge_yaml = "verge_mixed_port: 7897\nenable_system_proxy: true\n";
        let cfg = parse_mihomo_controller_from_yaml(yaml_pipe, verge_yaml).unwrap();
        assert_eq!(
            cfg.endpoint,
            ControllerEndpoint::NamedPipe(r"\\.\pipe\verge-mihomo-sidecar-release-abc123".into())
        );
        assert_eq!(cfg.secret, "my-secret-token");
        assert_eq!(cfg.mixed_port, 7897);

        let yaml_tcp = "external-controller: '127.0.0.1:9097'\nsecret: abc\nmixed-port: 7890\n";
        let cfg2 = parse_mihomo_controller_from_yaml(yaml_tcp, "").unwrap();
        assert_eq!(cfg2.endpoint, ControllerEndpoint::Tcp("127.0.0.1:9097".into()));
        assert_eq!(cfg2.mixed_port, 7890);
    }

    #[test]
    fn parses_mihomo_snapshot_and_chunked_http_response() {
        let configs = json!({ "mode": "rule", "tun": { "enable": true } });
        let proxies = json!({
            "proxies": {
                "PROXY": {
                    "type": "Selector",
                    "now": "🇯🇵 日本 01",
                    "all": ["🇭🇰 香港 01", "🇯🇵 日本 01", "DIRECT"]
                },
                "🇯🇵 日本 01": {
                    "type": "Vless",
                    "alive": true,
                    "history": [{ "delay": 58 }]
                },
                "🇭🇰 香港 01": {
                    "type": "Trojan",
                    "alive": true,
                    "history": [{ "delay": 34 }]
                }
            }
        });
        let snap = parse_vpn_snapshot(&configs, &proxies, 7897, true);
        assert_eq!(snap.mode, "rule");
        assert!(snap.tun_enabled);
        assert!(snap.system_proxy_enabled);
        assert_eq!(snap.active_group, "PROXY");
        assert_eq!(snap.active_node, "🇯🇵 日本 01");
        assert_eq!(snap.active_delay_ms, Some(58));
        assert_eq!(snap.groups.len(), 1);
        assert_eq!(snap.groups[0].nodes.len(), 3);

        let raw_http = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n7\r\n{\"a\":1}\r\n0\r\n\r\n";
        let (st, body) = parse_http_response(raw_http).unwrap();
        assert_eq!(st, 200);
        assert_eq!(body, b"{\"a\":1}");
    }

    #[test]
    fn chooses_live_production_pipe_when_yaml_lists_stale_sidecar_pipe() {
        let configured = r"\\.\pipe\verge-mihomo-sidecar-release-b5f9c52bc27d";
        let live = vec![
            r"\\.\pipe\clash-verge-service".to_string(),
            r"\\.\pipe\verge-mihomo-production-b5f9c52bc27d".to_string(),
        ];
        assert_eq!(
            choose_live_mihomo_pipe(configured, &live).as_deref(),
            Some(r"\\.\pipe\verge-mihomo-production-b5f9c52bc27d")
        );
    }
}
