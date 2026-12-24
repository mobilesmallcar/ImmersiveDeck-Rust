use crate::config::AppConfig;
use crate::launcher::launch_target;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, SystemTime};
use url::Url;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Shutdown::LockWorkStation;

const CREATE_NO_WINDOW: u32 = 0x08000000;

static CACHED_PYTHON_EXE: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Resolves a working Python 3 executable portably across any Windows machine:
/// 1. Bundled portable Python next to `ImmersiveDeck.exe` (`<exe_dir>\python\python.exe`)
/// 2. Real `python.exe` on `PATH` (skips broken Microsoft Store `WindowsApps` stub)
/// 3. Windows Registry (`HKCU` / `HKLM\Software\Python\PythonCore`)
/// 4. Common per-user (`%LOCALAPPDATA%\Programs\Python`) & system install roots.
pub fn resolve_python_exe() -> Option<PathBuf> {
    CACHED_PYTHON_EXE
        .get_or_init(|| {
            let is_valid_py = |p: &Path| -> bool {
                if !p.is_file() {
                    return false;
                }
                let low = p.to_string_lossy().to_ascii_lowercase();
                // Microsoft Store AppExecutionAlias stub is 0 bytes / opens Store instead of running Python
                if low.contains(r"\windowsapps\python") {
                    return false;
                }
                true
            };

            // 1. Portable embedded Python bundled right beside ImmersiveDeck.exe
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    for rel in [r"python\python.exe", r"runtime\python\python.exe", r"venv\Scripts\python.exe"] {
                        let cand = dir.join(rel);
                        if is_valid_py(&cand) {
                            return Some(cand);
                        }
                    }
                }
            }

            // 2. Scan PATH entries directly (fast, zero subprocess spawn!)
            if let Some(path_os) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path_os) {
                    let cand = dir.join("python.exe");
                    if is_valid_py(&cand) {
                        return Some(cand);
                    }
                }
            }

            // 3. Common per-user & standard Windows install roots
            let mut roots: Vec<PathBuf> = Vec::new();
            if let Ok(la) = std::env::var("LOCALAPPDATA") {
                for ver in ["Python313", "Python312", "Python311", "Python310"] {
                    roots.push(PathBuf::from(&la).join("Programs").join("Python").join(ver).join("python.exe"));
                }
            }
            for base in [
                r"C:\Python313\python.exe",
                r"C:\Python312\python.exe",
                r"C:\Python311\python.exe",
                r"C:\Python310\python.exe",
                r"C:\Program Files\Python313\python.exe",
                r"C:\Program Files\Python312\python.exe",
                r"D:\Python313\python.exe",
                r"D:\Python312\python.exe",
            ] {
                roots.push(PathBuf::from(base));
            }
            for cand in roots {
                if is_valid_py(&cand) {
                    return Some(cand);
                }
            }

            // 4. Windows Registry fallback (HKCU / HKLM PythonCore)
            for hive in [
                r"HKCU\Software\Python\PythonCore",
                r"HKLM\Software\Python\PythonCore",
            ] {
                if let Ok(out) = Command::new("reg")
                    .args(["query", hive, "/s", "/v", "ExecutablePath"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                {
                    let txt = String::from_utf8_lossy(&out.stdout);
                    for line in txt.lines() {
                        if let Some(idx) = line.find("REG_SZ") {
                            let cand = PathBuf::from(line[idx + 6..].trim());
                            if is_valid_py(&cand) {
                                return Some(cand);
                            }
                        }
                    }
                }
            }
            None
        })
        .clone()
}

/// Resolves a bundled companion Python worker script (`sensevoice_worker.py`, `tts_worker.py`, etc.)
/// relative to the running executable first, with clean dev-tree fallback. Zero hardcoded personal paths.
pub fn resolve_bundled_script(script_name: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.to_path_buf());
            dirs.push(parent.join("scripts"));
            dirs.push(parent.join("runtime"));
            dirs.push(parent.join("runtime").join("scripts"));
            // Dev cargo build fallback (`target/release/immersive-deck.exe` -> `<repo>/scripts`) without compile-time CARGO_MANIFEST_DIR!
            if let Some(grand) = parent.parent() {
                dirs.push(grand.join("scripts"));
                if let Some(repo_root) = grand.parent() {
                    dirs.push(repo_root.join("scripts"));
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.clone());
        dirs.push(cwd.join("scripts"));
    }
    for d in dirs {
        let cand = d.join(script_name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

/// Resolves the offline SenseVoice ONNX model folder (`model.int8.onnx` + `tokens.txt`).
pub fn resolve_sensevoice_model_dir(data_dir: Option<&Path>) -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            cands.push(parent.join("models").join("sense-voice"));
            cands.push(parent.join("runtime").join("models").join("sense-voice"));
        }
    }
    if let Some(dd) = data_dir {
        cands.push(dd.join("models").join("sense-voice"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        cands.push(cwd.join("models").join("sense-voice"));
    }
    for c in cands {
        if c.join("model.int8.onnx").is_file() && c.join("tokens.txt").is_file() {
            return Some(c);
        }
    }
    None
}

fn dir_size_and_count(path: &Path) -> (u64, usize) {
    let mut bytes = 0u64;
    let mut files = 0usize;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            if let Ok(meta) = entry.metadata() {
                if meta.is_dir() {
                    stack.push(p);
                } else {
                    bytes = bytes.saturating_add(meta.len());
                    files += 1;
                }
            }
        }
    }
    (bytes, files)
}

/// Runs a fast, portable environment & storage health check (safe to run on background thread).
pub fn run_environment_diagnostics(data_dir: &Path) -> Value {
    let py = resolve_python_exe();
    let py_ok = py.is_some();
    let mut py_ver = String::new();
    let mut missing_pkgs: Vec<String> = Vec::new();

    if let Some(ref py_path) = py {
        let probe = r#"import sys, importlib.util
v = f"{sys.version_info.major}.{sys.version_info.minor}.{sys.version_info.micro}"
req = ["sherpa_onnx", "sounddevice", "numpy", "edge_tts"]
miss = [m for m in req if importlib.util.find_spec(m) is None]
print(v + "|" + ",".join(miss))"#;
        if let Ok(out) = Command::new(py_path)
            .args(["-c", probe])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let line = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if let Some((v, m)) = line.split_once('|') {
                py_ver = v.trim().to_string();
                missing_pkgs = m
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect();
            }
        }
    } else {
        missing_pkgs = vec!["sherpa_onnx".into(), "sounddevice".into(), "numpy".into(), "edge_tts".into()];
    }

    let model_dir = resolve_sensevoice_model_dir(Some(data_dir));
    let model_ok = model_dir.is_some();
    let model_mb = model_dir
        .as_ref()
        .map(|d| (dir_size_and_count(d).0 as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0)
        .unwrap_or(0.0);

    let (web_b, _) = dir_size_and_count(&data_dir.join("WebProfile"));
    let (home_b, _) = dir_size_and_count(&data_dir.join("HomeProfile"));
    let (assets_b, _) = dir_size_and_count(&data_dir.join("assets"));
    let (icons_b, _) = dir_size_and_count(&data_dir.join("icons"));
    let (tts_b, tts_cnt) = dir_size_and_count(&data_dir.join("assets").join("tts_cache"));
    let to_mb = |b: u64| ((b as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;

    let api_key_ok = !load_api_key(data_dir).is_empty();
    let scripts_ok = resolve_bundled_script("sensevoice_worker.py").is_some()
        && resolve_bundled_script("tts_worker.py").is_some()
        && resolve_bundled_script("music_worker.py").is_some();

    json!({
        "python": {
            "ok": py_ok,
            "version": py_ver,
            "path": py.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        },
        "packages": {
            "ok": py_ok && missing_pkgs.is_empty(),
            "missing": missing_pkgs,
        },
        "sensevoice_model": {
            "ok": model_ok,
            "size_mb": model_mb,
        },
        "scripts_ok": scripts_ok,
        "api_key_ok": api_key_ok,
        "storage": {
            "web_profile_mb": to_mb(web_b),
            "home_profile_mb": to_mb(home_b),
            "assets_mb": to_mb(assets_b),
            "icons_mb": to_mb(icons_b),
            "tts_cache_mb": to_mb(tts_b),
            "tts_cache_files": tts_cnt,
            "total_mb": to_mb(web_b + home_b + assets_b + icons_b),
        }
    })
}

fn remove_files_in_dir_counting(dir: &Path) -> (u64, usize) {
    let mut freed = 0u64;
    let mut count = 0usize;
    let Ok(rd) = fs::read_dir(dir) else {
        return (0, 0);
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() {
                let (b, c) = remove_files_in_dir_counting(&p);
                freed = freed.saturating_add(b);
                count += c;
                let _ = fs::remove_dir(&p);
            } else {
                let len = meta.len();
                if fs::remove_file(&p).is_ok() {
                    freed = freed.saturating_add(len);
                    count += 1;
                }
            }
        }
    }
    (freed, count)
}

/// Safe, non-destructive cache maintenance (NEVER touches browser Cookies, Local Storage, IndexedDB,
/// or offline `voice_packs/` audio — keeps user logins and offline voice packs 100% intact!).
/// - `aggressive == false`: runs automatically at boot (prunes TTS >7d or >120 files, preview PNGs >1h,
///   and WebView2 HTTP/GPU caches only when `WebProfile > 250 MB` or `HomeProfile > 150 MB`).
/// - `aggressive == true`: runs on user's 1-click "Clean Caches" button (clears all transient caches).
pub fn prune_stale_caches(data_dir: &Path, aggressive: bool) -> Value {
    let now = SystemTime::now();
    let mut freed_bytes: u64 = 0;
    let mut removed_files: usize = 0;

    // 1. Prune transient TTS MP3 caches (`assets/tts` and `assets/tts_cache`)
    for sub in ["tts", "tts_cache"] {
        let dir = data_dir.join("assets").join(sub);
        if !dir.is_dir() {
            continue;
        }
        if aggressive {
            let (b, c) = remove_files_in_dir_counting(&dir);
            freed_bytes = freed_bytes.saturating_add(b);
            removed_files += c;
        } else if let Ok(rd) = fs::read_dir(&dir) {
            let mut items: Vec<(PathBuf, SystemTime, u64)> = Vec::new();
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("mp3")).unwrap_or(false) {
                    if let Ok(m) = e.metadata() {
                        let mtime = m.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                        items.push((p, mtime, m.len()));
                    }
                }
            }
            // Sort newest first; keep up to 120 recent files under 7 days old
            items.sort_by(|a, b| b.1.cmp(&a.1));
            for (idx, (p, mtime, len)) in items.into_iter().enumerate() {
                let age_secs = now.duration_since(mtime).map(|d| d.as_secs()).unwrap_or(0);
                if idx >= 120 || age_secs > 7 * 86400 {
                    if fs::remove_file(&p).is_ok() {
                        freed_bytes = freed_bytes.saturating_add(len);
                        removed_files += 1;
                    }
                }
            }
        }
    }

    // 2. Prune transient window preview snapshots (`assets/preview_*.png` and `assets/previews/*.png`)
    let assets_dir = data_dir.join("assets");
    for scan_dir in [assets_dir.clone(), assets_dir.join("previews")] {
        if let Ok(rd) = fs::read_dir(&scan_dir) {
            for e in rd.flatten() {
                let p = e.path();
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                let is_preview = (name.starts_with("preview_") || name.starts_with("win_")) && name.ends_with(".png");
                if is_preview {
                    if let Ok(m) = e.metadata() {
                        let age_secs = m
                            .modified()
                            .ok()
                            .and_then(|t| now.duration_since(t).ok())
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        if aggressive || !name.starts_with("win_hd_") || age_secs > 3600 {
                            let len = m.len();
                            if fs::remove_file(&p).is_ok() {
                                freed_bytes = freed_bytes.saturating_add(len);
                                removed_files += 1;
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Prune ONLY disposable Edge WebView2 HTTP / Code / GPU shader caches (NEVER Cookies / Local Storage!)
    let web_mb = dir_size_and_count(&data_dir.join("WebProfile")).0 / (1024 * 1024);
    let home_mb = dir_size_and_count(&data_dir.join("HomeProfile")).0 / (1024 * 1024);
    let targets: &[(&str, bool)] = &[
        ("WebProfile", aggressive || web_mb >= 250),
        ("HomeProfile", aggressive || home_mb >= 150),
    ];
    for (profile, should_clean) in targets {
        if !should_clean {
            continue;
        }
        let base = data_dir.join(profile).join("EBWebView");
        for rel in [
            r"Default\Cache\Cache_Data",
            r"Default\Code Cache",
            r"Default\GPUCache",
            r"Default\Service Worker\CacheStorage",
            r"GrShaderCache",
            r"GraphiteDawnCache",
            r"ShaderCache",
        ] {
            let target_dir = base.join(rel);
            if target_dir.is_dir() {
                let (b, c) = remove_files_in_dir_counting(&target_dir);
                freed_bytes = freed_bytes.saturating_add(b);
                removed_files += c;
            }
        }
    }

    let freed_mb = ((freed_bytes as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;
    json!({
        "freed_mb": freed_mb,
        "removed_files": removed_files,
        "aggressive": aggressive,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityItem {
    pub id: String,
    pub kind: String, // "builtin" | "script" | "antigravity"
    pub name: String,
    pub description: String,
    pub example: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiPlanStep {
    pub tool: String,
    #[serde(default)]
    pub args: Value,
    pub label: String,
    #[serde(default)]
    pub kind: String, // "builtin" | "script" | "antigravity"
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatTurn {
    pub role: String, // "user" | "assistant"
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiPlanResponse {
    pub reply_speech: String,
    #[serde(default = "default_true")]
    pub can_handle_locally: bool,
    #[serde(default)]
    pub auto_execute: bool,
    #[serde(default)]
    pub corrected_input: Option<String>,
    #[serde(default)]
    pub plan_steps: Vec<AiPlanStep>,
    #[serde(default)]
    pub antigravity_prompt: Option<String>,
    /// Optional auto-mirrored conversational tone style ("yujie_sweet" | "maid_master" | "bro_funny" | "chuuni_mech" | "gentle_heal" | "formal_pro")
    #[serde(default)]
    pub tone_style: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Serialize, Deserialize)]
struct SecretFile {
    api_key: String,
}

pub fn load_api_key(data_dir: &Path) -> String {
    let p = data_dir.join("ai_secret.json");
    if let Ok(raw) = fs::read_to_string(p) {
        if let Ok(s) = serde_json::from_str::<SecretFile>(&raw) {
            return s.api_key.trim().to_string();
        }
    }
    String::new()
}

pub fn save_api_key(data_dir: &Path, key: &str) -> Result<(), String> {
    let _ = fs::create_dir_all(data_dir);
    let p = data_dir.join("ai_secret.json");
    let body = serde_json::to_string_pretty(&SecretFile {
        api_key: key.trim().to_string(),
    })
    .map_err(|e| e.to_string())?;
    fs::write(p, body).map_err(|e| e.to_string())
}

pub fn load_tts_api_key(data_dir: &Path) -> String {
    let p = data_dir.join("tts_secret.json");
    if let Ok(raw) = fs::read_to_string(p) {
        if let Ok(s) = serde_json::from_str::<SecretFile>(&raw) {
            return s.api_key.trim().to_string();
        }
    }
    String::new()
}

pub fn save_tts_api_key(data_dir: &Path, key: &str) -> Result<(), String> {
    let _ = fs::create_dir_all(data_dir);
    let p = data_dir.join("tts_secret.json");
    let body = serde_json::to_string_pretty(&SecretFile {
        api_key: key.trim().to_string(),
    })
    .map_err(|e| e.to_string())?;
    fs::write(p, body).map_err(|e| e.to_string())
}

pub fn list_all_capabilities(cfg: &AppConfig) -> Vec<CapabilityItem> {
    let mut caps = vec![
        CapabilityItem {
            id: "switch_mode".into(),
            kind: "builtin".into(),
            name: "切换场景模式并自动清屏".into(),
            description: "在全部/观影/游戏/办公模式间切换，自动最小化非白名单窗口".into(),
            example: "「切到观影模式」/「进入游戏模式」".into(),
        },
        CapabilityItem {
            id: "open_web".into(),
            kind: "builtin".into(),
            name: "极速无边框打开网页/搜索".into(),
            description: "在独立无边框 4K 浏览器窗口打开抖音、B站、腾讯视频、爱奇艺或任意网址/搜索词".into(),
            example: "「帮我打开抖音」/「搜一下周杰伦演唱会」".into(),
        },
        CapabilityItem {
            id: "launch_app".into(),
            kind: "builtin".into(),
            name: "启动软件、游戏与终端".into(),
            description: "一键启动已收录的游戏、QQ音乐、WeGame、ZCode、反重力、PowerShell、CMD".into(),
            example: "「打开 QQ 音乐」/「启动 PowerShell」".into(),
        },
        CapabilityItem {
            id: "media_control".into(),
            kind: "builtin".into(),
            name: "全局音乐与音量控制".into(),
            description: "零延迟控制 QQ 音乐 / 网易云 / 系统音量的播放暂停、切歌、静音".into(),
            example: "「下一首歌」/「暂停音乐」/「静音」".into(),
        },
        CapabilityItem {
            id: "open_system".into(),
            kind: "builtin".into(),
            name: "Windows 系统控制中心".into(),
            description: "直达文件资源管理器(Win+E)、系统设置(Win+I)、显示、声音、蓝牙、网络、任务管理器、锁屏".into(),
            example: "「打开蓝牙设置」/「打开文件管理器」/「开任务管理器」".into(),
        },
        CapabilityItem {
            id: "manage_todo".into(),
            kind: "builtin".into(),
            name: "桌面待办事项管理".into(),
            description: "语音添加待办、标记已完成（带右上角灵动完成弹窗）".into(),
            example: "「记个待办：明早九点开会」".into(),
        },
        CapabilityItem {
            id: "search_videos".into(),
            kind: "builtin".into(),
            name: "搜索本地高光录像".into(),
            description: "打开本地 4K 高光录像馆并按关键词自动筛选".into(),
            example: "「找一下我的无畏契约录像」".into(),
        },
        CapabilityItem {
            id: "update_whitelist".into(),
            kind: "builtin".into(),
            name: "动态调整模式白名单".into(),
            description: "把某个软件加入或移出观影/游戏/办公模式白名单".into(),
            example: "「把微信加到观影模式白名单」".into(),
        },
    ];

    for st in &cfg.script_tools {
        caps.push(CapabilityItem {
            id: format!("script:{}", st.id),
            kind: "script".into(),
            name: st.name.clone(),
            description: st.description.clone(),
            example: format!("「帮我{}」", st.name),
        });
    }

    caps.push(CapabilityItem {
        id: "gui_operate".into(),
        kind: "antigravity".into(),
        name: "嵌入式 CUA 后台无打扰桌面自动操作（cua-driver）".into(),
        description: "内置 cua-driver MCP 后台投递引擎，不抢占鼠标与当前焦点，安全操作微信、浏览器等桌面软件界面（高危/发送/支付操作自动暂停确认）".into(),
        example: "「帮我用后台操作看一下微信未读消息」".into(),
    });
    caps.push(CapabilityItem {
        id: "delegate_to_antigravity".into(),
        kind: "antigravity".into(),
        name: "反重力 App → CLI 免确认桥接续跑 & 实时流".into(),
        description: "自动读取反重力 App 最新会话上下文，免切窗口、免确认直连 agy CLI 后台续跑，并将思考/工具/回复流式同步到 AI 领域".into(),
        example: "「续跑反重力：帮我继续检查一下单测」".into(),
    });

    caps
}

/// 1ms native Windows WASAPI CoreAudio master volume control (0..=100%).
pub fn set_master_volume_percent(pct: u8) -> Result<u8, String> {
    let clamped = pct.min(100);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| format!("初始化音频枚举器失败: {}", e))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("找不到默认扬声器设备: {}", e))?;
        let vol: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("无法激活音量控制接口: {}", e))?;
        let scalar = (clamped as f32) / 100.0;
        vol.SetMasterVolumeLevelScalar(scalar, std::ptr::null())
            .map_err(|e| format!("设置音量失败: {}", e))?;
        if clamped > 0 {
            let _ = vol.SetMute(false, std::ptr::null());
        }
        Ok(clamped)
    }
}

/// 1ms native Windows WASAPI relative master volume adjustment (e.g. +12 or -12%).
pub fn adjust_master_volume_delta(delta: i32) -> Result<u8, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| format!("初始化音频枚举器失败: {}", e))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("找不到默认扬声器设备: {}", e))?;
        let vol: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("无法激活音量控制接口: {}", e))?;
        let cur = vol
            .GetMasterVolumeLevelScalar()
            .map_err(|e| format!("读取音量失败: {}", e))?;
        let cur_pct = (cur * 100.0).round() as i32;
        let next = (cur_pct + delta).clamp(0, 100) as u8;
        vol.SetMasterVolumeLevelScalar((next as f32) / 100.0, std::ptr::null())
            .map_err(|e| format!("调整音量失败: {}", e))?;
        if next > 0 {
            let _ = vol.SetMute(false, std::ptr::null());
        }
        Ok(next)
    }
}

/// 1ms native Windows WASAPI mute toggle.
pub fn set_master_mute(mute: Option<bool>) -> Result<bool, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| format!("初始化音频枚举器失败: {}", e))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("找不到默认扬声器设备: {}", e))?;
        let vol: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("无法激活音量控制接口: {}", e))?;
        let target = match mute {
            Some(m) => m,
            None => !vol.GetMute().map(|b| b.as_bool()).unwrap_or(false),
        };
        vol.SetMute(target, std::ptr::null())
            .map_err(|e| format!("设置静音失败: {}", e))?;
        Ok(target)
    }
}

fn extract_first_int(s: &str) -> Option<u8> {
    let mut digits = String::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if !digits.is_empty() {
            break;
        }
    }
    if let Ok(n) = digits.parse::<u32>() {
        return Some(n.min(100) as u8);
    }
    // Simple Chinese numerals for common spoken percentages like 五十/三十/八十/一百
    let cn_map = [
        ("一百", 100u8), ("九十", 90), ("八十", 80), ("七十", 70), ("六十", 60),
        ("五十", 50), ("四十", 40), ("三十", 30), ("二十", 20), ("十", 10),
    ];
    for (k, v) in cn_map {
        if s.contains(k) {
            return Some(v);
        }
    }
    None
}

pub fn try_fast_local_intent(
    user_input: &str,
    history: &[ChatTurn],
    cfg: &AppConfig,
) -> Option<AiPlanResponse> {
    try_fast_local_intent_with_context(user_input, history, cfg, false)
}

/// Tier-0 Zero-Latency Local Fast-Path Intent Router (<0.1ms, bypasses cloud LLM completely
/// for crisp everyday hardware, media & contextual commands — Siri / XiaoAi instant feel!).
pub fn try_fast_local_intent_with_context(
    user_input: &str,
    history: &[ChatTurn],
    cfg: &AppConfig,
    music_active: bool,
) -> Option<AiPlanResponse> {
    let clean = user_input
        .trim()
        .trim_matches(|c: char| " \t\r\n，。！？、,.!?~～…".contains(c));
    if clean.is_empty() {
        return None;
    }
    let detected_tone_id = detect_user_tone_style(clean).map(|t| t.style_id.to_string());

    // 0.04 Instant Voice Dismiss ("退下吧赛博斯" / "退下" / "下去吧" / "没事了" / "不用了" / "关闭语音")
    if is_voice_dismiss_command(clean, &cfg.settings.ai.assistant_name) {
        return Some(AiPlanResponse {
            reply_speech: "遵命，随时待命！".into(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "dismiss_voice".into(),
                args: json!({}),
                label: "收起语音中控".into(),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.045 Instant Screenshot Studio trigger ("帮我截个图" / "截屏" / "截图")
    let low_clean = clean.to_ascii_lowercase();
    if matches!(clean, "截图" | "截屏" | "截个图" | "截个屏" | "帮我截图" | "帮我截个图" | "帮我截屏" | "开始截图" | "打开截图") {
        return Some(AiPlanResponse {
            reply_speech: "马上为您启动截图工作台！".into(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "trigger_screenshot".into(),
                args: json!({}),
                label: "启动原生截图 (Alt+A)".into(),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.046 Instant Native VPN / Mihomo voice controls
    if low_clean.contains("vpn") || clean.contains("代理") || clean.contains("节点") || low_clean.contains("tun") || clean.contains("直连模式") || clean.contains("规则模式") || clean.contains("全局模式") {
        if clean.contains("测速") || (clean.contains("测") && clean.contains("延迟")) {
            return Some(AiPlanResponse {
                reply_speech: "正在为所有代理节点测速，请稍候！".into(),
                can_handle_locally: true,
                auto_execute: true,
                corrected_input: None,
                plan_steps: vec![AiPlanStep {
                    tool: "vpn_control".into(),
                    args: json!({ "op": "test_delay" }),
                    label: "VPN 全节点延迟测速".into(),
                    kind: "builtin".into(),
                }],
                antigravity_prompt: None,
                tone_style: detected_tone_id,
            });
        }
        if low_clean.contains("tun") && (clean.contains("开") || clean.contains("启") || clean.contains("关")) {
            let enable = !clean.contains("关");
            return Some(AiPlanResponse {
                reply_speech: if enable { "已为您开启 TUN 虚拟网卡模式！".into() } else { "已为您关闭 TUN 模式！".into() },
                can_handle_locally: true,
                auto_execute: true,
                corrected_input: None,
                plan_steps: vec![AiPlanStep {
                    tool: "vpn_control".into(),
                    args: json!({ "op": "tun", "enable": enable }),
                    label: if enable { "开启 VPN TUN 模式".into() } else { "关闭 VPN TUN 模式".into() },
                    kind: "builtin".into(),
                }],
                antigravity_prompt: None,
                tone_style: detected_tone_id,
            });
        }
        if clean.contains("直连") {
            return Some(AiPlanResponse {
                reply_speech: "已切换至直连模式！".into(),
                can_handle_locally: true,
                auto_execute: true,
                corrected_input: None,
                plan_steps: vec![AiPlanStep {
                    tool: "vpn_control".into(),
                    args: json!({ "op": "mode", "mode": "direct" }),
                    label: "切换 VPN 直连模式".into(),
                    kind: "builtin".into(),
                }],
                antigravity_prompt: None,
                tone_style: detected_tone_id,
            });
        }
        if clean.contains("全局") {
            return Some(AiPlanResponse {
                reply_speech: "已切换至全局代理模式！".into(),
                can_handle_locally: true,
                auto_execute: true,
                corrected_input: None,
                plan_steps: vec![AiPlanStep {
                    tool: "vpn_control".into(),
                    args: json!({ "op": "mode", "mode": "global" }),
                    label: "切换 VPN 全局模式".into(),
                    kind: "builtin".into(),
                }],
                antigravity_prompt: None,
                tone_style: detected_tone_id,
            });
        }
        if clean.contains("规则") {
            return Some(AiPlanResponse {
                reply_speech: "已切换至规则分流模式！".into(),
                can_handle_locally: true,
                auto_execute: true,
                corrected_input: None,
                plan_steps: vec![AiPlanStep {
                    tool: "vpn_control".into(),
                    args: json!({ "op": "mode", "mode": "rule" }),
                    label: "切换 VPN 规则模式".into(),
                    kind: "builtin".into(),
                }],
                antigravity_prompt: None,
                tone_style: detected_tone_id,
            });
        }
        for region in ["日本", "香港", "新加坡", "台湾", "美国", "韩国", "英国"] {
            if clean.contains(region) {
                return Some(AiPlanResponse {
                    reply_speech: format!("正在为您切换至{}最优节点！", region),
                    can_handle_locally: true,
                    auto_execute: true,
                    corrected_input: None,
                    plan_steps: vec![AiPlanStep {
                        tool: "vpn_control".into(),
                        args: json!({ "op": "select_keyword", "keyword": region }),
                        label: format!("切换至{}节点", region),
                        kind: "builtin".into(),
                    }],
                    antigravity_prompt: None,
                    tone_style: detected_tone_id,
                });
            }
        }
        if (low_clean.contains("vpn") || clean.contains("代理")) && (clean.contains("关") || clean.contains("断开") || clean.contains("停")) {
            return Some(AiPlanResponse {
                reply_speech: "已为您关闭系统代理！".into(),
                can_handle_locally: true,
                auto_execute: true,
                corrected_input: None,
                plan_steps: vec![AiPlanStep {
                    tool: "vpn_control".into(),
                    args: json!({ "op": "system_proxy", "enable": false }),
                    label: "关闭系统代理".into(),
                    kind: "builtin".into(),
                }],
                antigravity_prompt: None,
                tone_style: detected_tone_id,
            });
        }
        if (low_clean.contains("vpn") || clean.contains("代理")) && (clean.contains("开") || clean.contains("启") || clean.contains("连")) {
            return Some(AiPlanResponse {
                reply_speech: "已为您开启系统代理！".into(),
                can_handle_locally: true,
                auto_execute: true,
                corrected_input: None,
                plan_steps: vec![AiPlanStep {
                    tool: "vpn_control".into(),
                    args: json!({ "op": "system_proxy", "enable": true }),
                    label: "开启系统代理".into(),
                    kind: "builtin".into(),
                }],
                antigravity_prompt: None,
                tone_style: detected_tone_id,
            });
        }
    }

    // 0.045 Instant Voice Font-Size Adjustment ("字体小一点" / "任务字体调小" / "语音字调到13" / "恢复默认字体")
    if let Some((target, delta, exact_px, reset, spoken)) = extract_font_size_command(clean) {
        return Some(AiPlanResponse {
            reply_speech: spoken.clone(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "update_font_size".into(),
                args: json!({
                    "target": target,
                    "delta": delta,
                    "exact_px": exact_px,
                    "reset": reset,
                }),
                label: spoken,
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.048 Instant Voice Broadcast Mute / Quiet Mode ("关闭播报" / "静音播报" / "只看右上角" / "安静模式" / "开启播报")
    if let Some((tts_opt, game_mute_opt, spoken, label)) = extract_tts_mute_command(clean) {
        return Some(AiPlanResponse {
            reply_speech: if tts_opt == Some(false) { String::new() } else { spoken },
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "toggle_tts_mute".into(),
                args: json!({
                    "tts_enabled": tts_opt,
                    "mute_in_game": game_mute_opt,
                }),
                label,
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.05 Instant Voice Alarm Dismiss ("好了 / shut up / 关闭闹钟 / 我知道了")
    if is_alarm_dismiss_phrase(clean) && (clean.contains("闹钟") || clean.contains("shut") || matches!(clean, "好了" | "闭嘴" | "我知道了" | "知道了" | "关掉闹钟" | "关闭闹钟" | "停下闹钟")) {
        return Some(AiPlanResponse {
            reply_speech: "收到，闹钟已经关掉啦。".into(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "dismiss_alarm".into(),
                args: json!({}),
                label: "关闭响铃闹钟".into(),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.06 Instant Voice Quick Alarm Setting ("5分钟后定个闹钟", "明天早上7点半叫我", "10秒后提醒我")
    if let Some((delay_secs, label, display_hint)) = parse_chinese_alarm_now(clean) {
        return Some(AiPlanResponse {
            reply_speech: format!("好嘞，已定好{}闹钟「{}」，响铃时会自动强制切音响/外放！", display_hint, label),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "set_alarm".into(),
                args: json!({
                    "delay_secs": delay_secs,
                    "label": label,
                    "time_display": display_hint,
                }),
                label: format!("定闹钟：{} ({})", display_hint, label),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.065 Instant Voice Live Overlay Position Nudging ("下面一点，遮挡我屏幕了" / "悬浮球往上一点" / "恢复默认位置")
    if let Some((target, dx, dy, reset, spoken)) = extract_overlay_nudge_command(clean) {
        return Some(AiPlanResponse {
            reply_speech: spoken.clone(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "nudge_overlay".into(),
                args: json!({ "target": target, "dx": dx, "dy": dy, "reset": reset }),
                label: spoken,
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.068 Instant Voice Control Center Style / Color / Size / Audio-Ducking Tuning
    let is_display_style_phrase = !clean.contains("语音")
        && (clean.contains("显示器")
            || clean.contains("屏幕风格")
            || clean.contains("极暗")
            || clean.contains("微暖")
            || clean.contains("暗室影院")
            || clean.contains("电竞通透")
            || clean.to_ascii_lowercase().contains("srgb")
            || cfg.display_styles.iter().any(|s| {
                let nm = s.name.to_ascii_lowercase();
                !nm.is_empty() && clean.to_ascii_lowercase().contains(&nm)
            }));
    if !is_display_style_phrase {
    if let Some((style_opt, accent_opt, scale_delta, duck_opt, spoken)) = extract_voice_style_command(clean) {
        return Some(AiPlanResponse {
            reply_speech: spoken.clone(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "update_voice_style".into(),
                args: json!({
                    "style": style_opt,
                    "accent": accent_opt,
                    "scale_delta": scale_delta,
                    "audio_duck": duck_opt,
                }),
                label: spoken,
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }
    }

    // 0.0684 Instant Live System DPI Scale ("系统缩放改成100%", "软件缩放调小", "微信字太大缩放改100", "2K比例")
    if (clean.contains("缩放") || clean.contains("dpi") || clean.contains("DPI") || clean.contains("2k比例") || clean.contains("2K比例"))
        && !clean.contains("字体")
        && !clean.contains("中控")
    {
        let target_pct = if clean.contains("100") || clean.contains("2k") || clean.contains("2K") || clean.contains("小") {
            Some(100u32)
        } else if clean.contains("125") || clean.contains("适中") {
            Some(125u32)
        } else if clean.contains("150") || clean.contains("恢复") || clean.contains("大") {
            Some(150u32)
        } else if clean.contains("175") {
            Some(175u32)
        } else {
            None
        };
        if let Some(pct) = target_pct {
            return Some(AiPlanResponse {
                reply_speech: format!("好嘞，马上把 Windows 全局软件缩放实时调成 {}%，不改分辨率和 320Hz 刷新率，游戏秒切零影响！", pct),
                can_handle_locally: true,
                auto_execute: true,
                corrected_input: None,
                plan_steps: vec![AiPlanStep {
                    tool: "set_system_dpi".into(),
                    args: json!({ "percent": pct }),
                    label: format!("切换全局系统缩放至 {}%", pct),
                    kind: "builtin".into(),
                }],
                antigravity_prompt: None,
                tone_style: detected_tone_id,
            });
        }
    }

    // 0.0685 Instant Taskbar & IME Language Voice Controls ("隐藏任务栏" / "显示任务栏" / "切英文" / "切中文" / "切换中英文")
    if clean.contains("任务栏") && (clean.contains("隐藏") || clean.contains("关") || clean.contains("显示") || clean.contains("恢复") || clean.contains("开"))
    {
        let hide = clean.contains("隐藏") || clean.contains("关") || clean.contains("不要");
        return Some(AiPlanResponse {
            reply_speech: if hide {
                "Windows 任务栏已隐藏，现在全屏都是你的主舱啦！".into()
            } else {
                "Windows 任务栏已恢复显示。".into()
            },
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "toggle_taskbar".into(),
                args: json!({ "hide": hide }),
                label: if hide { "隐藏 Windows 任务栏".into() } else { "显示 Windows 任务栏".into() },
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }
    if clean == "切换中英文" || clean == "切换输入法" || clean == "切英文" || clean == "切换英文" || clean == "英文输入" || clean == "切中文" || clean == "切换中文" || clean == "中文输入" {
        let force_zh = if clean.contains("英文") { Some(false) } else if clean.contains("中文") { Some(true) } else { None };
        return Some(AiPlanResponse {
            reply_speech: match force_zh {
                Some(false) => "已切到英文输入。".into(),
                Some(true) => "已切回中文拼音。".into(),
                None => "中英文输入法已切换。".into(),
            },
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "toggle_ime".into(),
                args: json!({ "force_chinese": force_zh }),
                label: "切换中英文输入法".into(),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.0686 Instant Music Scope Clear / Free Shuffle ("好了，你随机播放吧" / "清空歌单限制" / "随便放吧")
    if is_music_scope_clear_command(clean) {
        return Some(AiPlanResponse {
            reply_speech: "好嘞，已清空播放范围限制，恢复自由随机播放啦！".into(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "clear_music_scope".into(),
                args: json!({}),
                label: "清空歌单锁定并随机播放".into(),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.0687 Instant Favorite Current Song ("收藏这首歌" / "加入我喜欢")
    if is_favorite_song_command(clean) {
        return Some(AiPlanResponse {
            reply_speech: "收到，已经帮你把当前这首歌加入「我喜欢」收藏库啦！".into(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "favorite_current_song".into(),
                args: json!({}),
                label: "收藏当前播放歌曲".into(),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.0688 Instant Smart Composable Music Queue Scope ("今天只想听张惠妹的", "喜欢里面的韩语", "最近热门", "热门里面我收藏过的")
    if let Some(scope) = parse_music_scope_request(clean) {
        let desc = scope.describe();
        return Some(AiPlanResponse {
            reply_speech: String::new(), // Filled dynamically with exact matched count & in-character wish!
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "set_music_scope".into(),
                args: serde_json::to_value(&scope).unwrap_or_else(|_| json!({})),
                label: format!("锁定歌单：{}", desc),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.069 Instant Voice System Navigation (Win+D / Win+Q / 返回上一级 / 回到主舱)
    if let Some((nav_action, spoken, label)) = extract_deck_nav_command(clean) {
        return Some(AiPlanResponse {
            reply_speech: spoken,
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "deck_nav".into(),
                args: json!({ "action": nav_action }),
                label,
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.0692 Instant Video-Site Switch with Auto Pause Other Audio ("我累了，我要去抖音看看视频" / "去B站看视频" / "去看油管")
    if let Some((site_url, item_id, site_cn, is_tired)) = extract_video_watch_intent(clean) {
        let low_v = clean.to_ascii_lowercase();
        let wants_incog = clean.contains("无痕")
            || clean.contains("隐私")
            || clean.contains("隐身")
            || low_v.contains("incognito")
            || low_v.contains("inprivate");
        let speech = if wants_incog {
            format!("好嘞，已先暂停其他声音，用无痕浏览器为你打开{}（不留痕）~", site_cn)
        } else if is_tired {
            format!("辛苦啦，已经先帮你暂停其他音乐，这就打开{}放松看会儿视频~", site_cn)
        } else {
            format!("好嘞，已先暂停其他声音，为你沉浸打开{}！", site_cn)
        };
        let mut step_args = json!({
            "url": site_url,
            "item_id": item_id,
            "pause_other_audio": true,
        });
        if wants_incog {
            step_args["incognito"] = json!(true);
        }
        return Some(AiPlanResponse {
            reply_speech: speech,
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "open_web".into(),
                args: step_args,
                label: if wants_incog {
                    format!("无痕打开{}", site_cn)
                } else {
                    format!("暂停其他声音并打开{}", site_cn)
                },
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: if is_tired { Some("gentle_heal".into()) } else { detected_tone_id },
        });
    }

    // 0.0693 Instant Resume Music & Optional Return-Back ("帮我放点歌再切回来，并恢复播放" / "放点歌" / "继续听歌" / "恢复放歌")
    if let Some((return_back, spoken)) = extract_resume_music_intent(clean) {
        return Some(AiPlanResponse {
            reply_speech: spoken,
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "resume_music".into(),
                args: json!({ "return_back": return_back }),
                label: if return_back { "恢复 QQ 音乐播放并切回".into() } else { "恢复 QQ 音乐播放".into() },
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.0695 Instant One-Shot Dedicated Self-Dev CLI Session ("帮我修改这套功能..." / "后台改一下..." / "专属会话：..." / "自我进化：...")
    if let Some(dev_prompt) = extract_self_dev_modify_prompt(clean) {
        return Some(AiPlanResponse {
            reply_speech: "收到，已交给专属主舱改装 CLI 会话后台自动修改、单测并热部署，进度会在右上角常驻显示！".into(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "self_dev_modify".into(),
                args: json!({ "prompt": dev_prompt }),
                label: format!("专属改装 · {}", dev_prompt.chars().take(20).collect::<String>()),
                kind: "antigravity".into(),
            }],
            antigravity_prompt: Some(dev_prompt),
            tone_style: detected_tone_id,
        });
    }

    // 0.07 Always-On Voice Service & Cyberus Floating Orb Controls
    if (clean.contains("实时监听") || clean.contains("语音唤醒") || clean.contains("免按键") || clean.contains("后台监听"))
        && (clean.contains("开") || clean.contains("关") || clean.contains("停") || clean.contains("启"))
    {
        let on = !(clean.contains("关") || clean.contains("停"));
        return Some(AiPlanResponse {
            reply_speech: if on {
                "赛博斯常驻唤醒监听已开启，平时直接喊「赛博斯」就能下令，打游戏会自动静音避让。".into()
            } else {
                "已关闭常驻语音唤醒监听，仍可随时按 Alt+V 呼叫赛博斯。".into()
            },
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "toggle_always_listen".into(),
                args: json!({ "enabled": on }),
                label: if on { "开启赛博斯常驻监听".into() } else { "关闭赛博斯常驻监听".into() },
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }
    if clean.contains("悬浮球") || clean.contains("微球") || clean.contains("小球") {
        let corner = if clean.contains("左上") {
            Some("top_left")
        } else if clean.contains("左下") {
            Some("bottom_left")
        } else if clean.contains("右上") {
            Some("top_right")
        } else if clean.contains("右下") {
            Some("bottom_right")
        } else {
            None
        };
        let enabled = !(clean.contains("关") || clean.contains("隐藏"));
        return Some(AiPlanResponse {
            reply_speech: if !enabled {
                "赛博斯悬浮微球已隐藏。".into()
            } else if let Some(c) = corner {
                format!("悬浮微球已移动到{}。", match c { "top_left" => "左上角", "bottom_left" => "左下角", "top_right" => "右上角", _ => "右下角" })
            } else {
                "赛博斯悬浮微球已就位。".into()
            },
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "toggle_cyberus_orb".into(),
                args: json!({ "enabled": enabled, "corner": corner }),
                label: "调整赛博斯悬浮微球".into(),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.08 Instant Voice Personal Preference Customization (Rename Assistant / Add Wake Alias / User Title)
    if let Some((action_kind, new_val)) = extract_preference_rename_command(clean) {
        let (speech, label) = match action_kind {
            "set_name" => (
                format!("收到，以后我就叫「{}」啦，直接喊这个名字就能唤醒我！", new_val),
                format!("助手改名为：{}", new_val),
            ),
            "add_alias" => (
                format!("没问题，已新增唤醒别名「{}」，原名和新名都可以随时唤醒我！", new_val),
                format!("新增唤醒别名：{}", new_val),
            ),
            _ => (
                format!("明白，以后就称呼你为「{}」啦！", new_val),
                format!("称呼改为：{}", new_val),
            ),
        };
        return Some(AiPlanResponse {
            reply_speech: speech,
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "update_preferences".into(),
                args: json!({ "kind": action_kind, "value": new_val }),
                label,
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.1 Open Strategic Nexus ("打开我的中枢" / "唤醒中枢" / "进入中枢")
    if (clean.contains("中枢") || clean.contains("控制中心"))
        && (clean.contains("开") || clean.contains("唤醒") || clean.contains("进") || clean.contains("弹"))
    {
        return Some(AiPlanResponse {
            reply_speech: "战略中枢 NEXUS 装甲展开，指挥官请检阅。".into(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "open_nexus".into(),
                args: json!({ "tab": "quick" }),
                label: "展开战略中枢".into(),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.2 Instant Live Antigravity War-Room Status ("能看到我的反重力正在执行的任务吗" / "战况如何" / "炮塔状态")
    if is_turret_status_query(clean) {
        return Some(AiPlanResponse {
            reply_speech: String::new(), // Filled dynamically in 2ms from live App + CLI turrets!
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "query_turrets".into(),
                args: json!({}),
                label: "扫描双端炮塔实时战况".into(),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }

    // 0.3 Fire on Specific Turret ("对一号炮塔开火：..." / "二号炮塔继续...")
    if let Some((slot, turret_prompt)) = extract_turret_fire_command(clean) {
        return Some(AiPlanResponse {
            reply_speech: format!("{}号炮塔锁定目标，免确认全速开火！实时战况已投送至作战区。", slot),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "fire_turret".into(),
                args: json!({ "slot": slot, "prompt": turret_prompt }),
                label: format!("对 {} 号炮塔开火", slot),
                kind: "antigravity".into(),
            }],
            antigravity_prompt: Some(turret_prompt),
            tone_style: detected_tone_id,
        });
    }

    // 0.4 Instant Voice Pack Switching (元气搭子/女儿国国王/孙悟空/机甲/中二/东北/指挥官/治愈/晓伊/关中 or generic "换个声线")
    if let Some((pack_id, pack_label)) = extract_voice_pack_switch(clean, &cfg.settings.ai.active_voice_pack) {
        let reply = stylize_voice_switch_greeting(pack_id, pack_label);
        return Some(AiPlanResponse {
            reply_speech: reply,
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "switch_voice_pack".into(),
                args: json!({ "pack_id": pack_id }),
                label: format!("切换语音包：{}", pack_label),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: None,
        });
    }

    // 0.5 Instant Zero-Confirm Antigravity CLI Resume ("续跑反重力...", "让反重力继续...", "用cli续跑...")
    if let Some((agy_prompt, resume_latest_app)) = extract_direct_agy_resume_prompt(clean) {
        return Some(AiPlanResponse {
            reply_speech: "收到，已直连反重力 CLI 后台免确认续跑，实时流已同步到 AI 领域。".into(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "delegate_to_antigravity".into(),
                args: json!({
                    "prompt": agy_prompt,
                    "resume_latest_app": resume_latest_app,
                }),
                label: "反重力 CLI 免确认续跑".into(),
                kind: "antigravity".into(),
            }],
            antigravity_prompt: Some(agy_prompt),
            tone_style: detected_tone_id,
        });
    }

    // 0.6 Exact Volume / Brightness Percentage (works even on slightly longer spoken sentences up to 42 chars!)
    if clean.chars().count() <= 42 {
        if let Some(num) = extract_first_int(clean) {
            if num <= 100 && (clean.contains("音量") || clean.contains("声音"))
                && (clean.contains("调到")
                    || clean.contains("开到")
                    || clean.contains("设为")
                    || clean.contains("拉到")
                    || clean.contains("放到")
                    || clean.contains("改到")
                    || clean.contains('%')
                    || clean.contains("百分"))
            {
                return Some(AiPlanResponse {
                    reply_speech: stylize_local_reply(&cfg.settings.ai.active_voice_pack, "set_volume", &num.to_string()),
                    can_handle_locally: true,
                    auto_execute: true,
                    corrected_input: None,
                    plan_steps: vec![AiPlanStep {
                        tool: "desktop_control".into(),
                        args: json!({ "action": "set_volume", "value": num.to_string() }),
                        label: format!("音量调到 {}%", num),
                        kind: "builtin".into(),
                    }],
                    antigravity_prompt: None,
                    tone_style: detected_tone_id,
                });
            }
            if num <= 100 && clean.contains("亮度")
                && (clean.contains("调到")
                    || clean.contains("开到")
                    || clean.contains("设为")
                    || clean.contains("拉到")
                    || clean.contains('%')
                    || clean.contains("百分"))
            {
                return Some(AiPlanResponse {
                    reply_speech: format!("屏幕亮度调到 {}% 啦。", num),
                    can_handle_locally: true,
                    auto_execute: true,
                    corrected_input: None,
                    plan_steps: vec![AiPlanStep {
                        tool: "desktop_control".into(),
                        args: json!({ "action": "set_brightness", "value": num.to_string() }),
                        label: format!("屏幕亮度调到 {}%", num),
                        kind: "builtin".into(),
                    }],
                    antigravity_prompt: None,
                    tone_style: detected_tone_id,
                });
            }
        }
    }

    // 0.62 Instant Refresh Rate Switching (supports 24..=360Hz including 300/320Hz!)
    if clean.contains("刷新率")
        || clean.to_ascii_lowercase().contains("hz")
        || clean.contains("赫兹")
        || clean.contains("帧率")
    {
        let digits: String = clean.chars().filter(|c| c.is_ascii_digit()).collect();
        if let Ok(hz) = digits.parse::<u32>() {
            if (24..=360).contains(&hz) {
                return Some(AiPlanResponse {
                    reply_speech: format!("好嘞，马上把显示器刷新率切到 {}Hz！", hz),
                    can_handle_locally: true,
                    auto_execute: true,
                    corrected_input: None,
                    plan_steps: vec![AiPlanStep {
                        tool: "display_control".into(),
                        args: json!({ "action": "set_refresh_rate", "hz": hz }),
                        label: format!("切换刷新率到 {}Hz", hz),
                        kind: "builtin".into(),
                    }],
                    antigravity_prompt: None,
                    tone_style: detected_tone_id,
                });
            }
        }
    }

    // 0.65 Instant External Monitor / Display Style & Panel Controls (0ms)
    if (clean.contains("显示器") || clean.contains("屏幕"))
        && (clean.contains("设置") || clean.contains("面板") || clean.contains("快捷"))
        && (clean.contains("打开") || clean.contains("看") || clean.contains("调"))
    {
        return Some(AiPlanResponse {
            reply_speech: "好嘞，显示器快捷控制面板给你打开啦！".into(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "display_control".into(),
                args: json!({ "action": "open_panel" }),
                label: "打开显示器快捷设置".into(),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }
    if (clean.contains("显示器") || clean.contains("屏幕"))
        && (clean.contains("恢复") || clean.contains("还原") || clean.contains("重置"))
        && !clean.contains("缩放")
    {
        return Some(AiPlanResponse {
            reply_speech: "明白，正在把显示器硬件参数还原到初始状态。".into(),
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: "display_control".into(),
                args: json!({ "action": "restore_baseline" }),
                label: "恢复显示器初始参数".into(),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id,
        });
    }
    {
        let clean_low = clean.to_ascii_lowercase();
        let matched_style = cfg.display_styles.iter().find(|s| {
            let nm = s.name.to_ascii_lowercase();
            !nm.is_empty() && clean_low.contains(&nm)
        });
        let style_query: Option<String> = if let Some(st) = matched_style {
            Some(st.name.clone())
        } else if clean.contains("极暗") || clean.contains("微暖") {
            Some("极暗微暖".into())
        } else if clean.contains("暗室影院") || (clean.contains("影院") && clean.contains("风格")) {
            Some("暗室影院".into())
        } else if clean.contains("电竞通透") || (clean.contains("电竞") && clean.contains("风格")) {
            Some("电竞通透".into())
        } else if clean_low.contains("srgb") && (clean.contains("切") || clean.contains("换") || clean.contains("模式") || clean.contains("风格")) {
            Some("标准 sRGB".into())
        } else {
            None
        };
        if let Some(q) = style_query {
            return Some(AiPlanResponse {
                reply_speech: format!("好嘞，显示器已经切到「{}」风格啦。", q),
                can_handle_locally: true,
                auto_execute: true,
                corrected_input: None,
                plan_steps: vec![AiPlanStep {
                    tool: "display_control".into(),
                    args: json!({ "action": "apply_style", "query": q }),
                    label: format!("切换屏幕风格：{}", q),
                    kind: "builtin".into(),
                }],
                antigravity_prompt: None,
                tone_style: detected_tone_id,
            });
        }
    }

    if clean.chars().count() > 20 {
        return None;
    }
    let lower = clean.to_ascii_lowercase();

    // Check recent 2 turns to resolve context follow-ups like "调到50" right after volume/brightness!
    let recent_ctx: String = history
        .iter()
        .rev()
        .take(3)
        .map(|h| h.content.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let ctx_is_brightness = recent_ctx.contains("亮度") || recent_ctx.contains("屏幕");
    let ctx_is_volume = recent_ctx.contains("音量") || recent_ctx.contains("声音");

    let mk = |speech: String, tool: &str, args: Value, label: &str| -> Option<AiPlanResponse> {
        Some(AiPlanResponse {
            reply_speech: speech,
            can_handle_locally: true,
            auto_execute: true,
            corrected_input: None,
            plan_steps: vec![AiPlanStep {
                tool: tool.into(),
                args,
                label: label.into(),
                kind: "builtin".into(),
            }],
            antigravity_prompt: None,
            tone_style: detected_tone_id.clone(),
        })
    };

    // 1. Exact Volume Percentage (e.g. "音量调到50", "声音调到30%", or contextual "调到50")
    if let Some(num) = extract_first_int(clean) {
        if clean.contains("音量") || clean.contains("声音") || (ctx_is_volume && !ctx_is_brightness && (clean.contains("调到") || clean.contains("设为") || clean.contains("到"))) {
            return mk(
                stylize_local_reply(&cfg.settings.ai.active_voice_pack, "set_volume", &num.to_string()),
                "desktop_control",
                json!({ "action": "set_volume", "value": num.to_string() }),
                &format!("音量调到 {}%", num),
            );
        }
        if clean.contains("亮度") || (ctx_is_brightness && (clean.contains("调到") || clean.contains("设为") || clean.contains("到"))) {
            return mk(
                format!("屏幕亮度调到 {}% 啦。", num),
                "desktop_control",
                json!({ "action": "set_brightness", "value": num.to_string() }),
                &format!("屏幕亮度调到 {}%", num),
            );
        }
    }

    // 1.5 Instant <15ms Audio Output Device Switching ("帮我切换到耳机 / 音响 / 笔记本 / 显示器")
    if let Some((target, spoken)) = extract_audio_device_switch_target(clean) {
        return mk(
            format!("好嘞，声音已经秒切到{}啦~", spoken),
            "switch_audio_device",
            json!({ "target": target }),
            &format!("切换声音到{}", spoken),
        );
    }

    // 1.6 Instant Top-Right Floating Cyber HUD Toggle & Color Control ("开启/关闭右上角悬浮", "悬浮窗换成紫色/自动")
    if clean.contains("悬浮") || clean.contains("浮窗") || clean.contains("右上角任务") {
        if clean.contains("关") || clean.contains("隐藏") || clean.contains("取消") {
            return mk(
                "好嘞，右上角任务悬浮窗已经关掉啦。".into(),
                "toggle_top_hud",
                json!({ "enabled": false }),
                "关闭右上角任务悬浮",
            );
        }
        let theme_opt = if clean.contains("紫") {
            Some(("violet", "霓虹紫"))
        } else if clean.contains("金") || clean.contains("黄") || clean.contains("橙") {
            Some(("amber", "熔岩金"))
        } else if clean.contains("绿") {
            Some(("emerald", "极光绿"))
        } else if clean.contains("青") || clean.contains("蓝") {
            Some(("cyan", "赛博青"))
        } else if clean.contains("黑") || clean.contains("深色字") || clean.contains("墨") {
            Some(("ink", "深墨高对比"))
        } else if clean.contains("自动") || clean.contains("背景") || clean.contains("自适应") {
            Some(("auto", "背景自适应"))
        } else {
            None
        };
        if let Some((th, th_name)) = theme_opt {
            return mk(
                format!("右上角悬浮已开启并切换为{}配色~", th_name),
                "toggle_top_hud",
                json!({ "enabled": true, "theme": th }),
                &format!("悬浮配色：{}", th_name),
            );
        }
        if clean.contains("开") || clean.contains("显示") || clean.contains("常驻") || clean.contains("顶层") {
            return mk(
                "好嘞，右上角顶层任务悬浮已经打开啦，打游戏也能淡淡看见~".into(),
                "toggle_top_hud",
                json!({ "enabled": true }),
                "开启右上角任务悬浮",
            );
        }
    }

    // 2. Relative Volume / Mute
    if clean.contains("取消静音") || clean.contains("打开声音") {
        return mk("声音给你恢复啦。".into(), "desktop_control", json!({ "action": "unmute" }), "取消静音");
    }
    if clean == "静音" || clean.contains("闭麦") || clean.contains("关掉声音") || clean.contains("静音吧") {
        return mk("好嘞，已经静音了。".into(), "desktop_control", json!({ "action": "mute" }), "系统静音");
    }
    if (clean.contains("音量") || clean.contains("声音"))
        && (clean.contains("大") || clean.contains("高") || clean.contains("加") || clean.contains("升"))
    {
        return mk(
            stylize_local_reply(&cfg.settings.ai.active_voice_pack, "vol_up", ""),
            "desktop_control",
            json!({ "action": "volume_up" }),
            "调高音量",
        );
    }
    if (clean.contains("音量") || clean.contains("声音"))
        && (clean.contains("小") || clean.contains("低") || clean.contains("减") || clean.contains("降"))
    {
        return mk(
            stylize_local_reply(&cfg.settings.ai.active_voice_pack, "vol_down", ""),
            "desktop_control",
            json!({ "action": "volume_down" }),
            "调低音量",
        );
    }

    // 3. Relative Brightness & Dark/Light Mode
    if clean.contains("调亮") || (clean.contains("亮度") && (clean.contains("高") || clean.contains("大") || clean.contains("加"))) {
        return mk("屏幕给你调亮一点。".into(), "desktop_control", json!({ "action": "brightness_up" }), "调高亮度");
    }
    if clean.contains("调暗") || (clean.contains("亮度") && (clean.contains("低") || clean.contains("小") || clean.contains("减"))) {
        return mk("屏幕给你调暗一点。".into(), "desktop_control", json!({ "action": "brightness_down" }), "调低亮度");
    }
    if clean.contains("夜间模式") || clean.contains("暗黑模式") || clean.contains("深色模式") {
        return mk("暗黑夜间模式已经切好啦。".into(), "desktop_control", json!({ "action": "dark_mode" }), "切换夜间模式");
    }
    if clean.contains("浅色模式") || clean.contains("日间模式") || clean.contains("白天模式") {
        return mk("浅色日间模式切好啦。".into(), "desktop_control", json!({ "action": "light_mode" }), "切换浅色模式");
    }
    if clean == "截屏" || clean == "截图" || clean == "截个屏" || clean == "帮我截屏" || clean == "帮我截个屏" {
        return mk("咔嚓，截屏存桌面并放进剪贴板啦。".into(), "desktop_control", json!({ "action": "screenshot" }), "一键截屏");
    }

    // 4. Instant Media Controls, Context-Aware "切换" & Direct Song Playback ("放一首七里香" / "切回上一首")
    if matches!(
        clean,
        "下一首" | "下一首歌" | "切歌" | "换一首" | "换一首歌" | "切下一首" | "切到下一首"
            | "换下一首" | "切换下一首" | "跳过这首" | "切一首" | "帮我切歌" | "帮我换一首" | "帮我切下一首"
    ) || (clean.chars().count() <= 14
        && !clean.contains("范围")
        && (clean.contains("切歌")
            || clean.contains("换首歌")
            || clean.contains("换一首")
            || clean.contains("切下一首")
            || clean.contains("下一首歌")
            || clean.contains("跳过这首")))
    {
        return mk(
            stylize_local_reply(&cfg.settings.ai.active_voice_pack, "next_song", ""),
            "media_control",
            json!({ "action": "next" }),
            "下一首歌",
        );
    }
    if matches!(
        clean,
        "上一首" | "上一首歌" | "切回上一首" | "切回上一首歌" | "回到上一首" | "回上一首"
            | "换回上一首" | "退回上一首" | "切上一首" | "上首歌" | "前一首" | "切回上一个" | "帮我切回上一首"
    ) {
        return mk("切回上一首啦。".into(), "media_control", json!({ "action": "prev" }), "切回上一首");
    }
    if matches!(clean, "重头播放" | "重新播放" | "重放这首" | "再听一遍" | "重新放这首") {
        return mk("好嘞，从头再放一遍。".into(), "media_control", json!({ "action": "restart" }), "重头播放");
    }
    if music_active
        && matches!(
            clean,
            "切换" | "切一下" | "切" | "换一个" | "换一下" | "下一个" | "换歌" | "跳过" | "帮我切换" | "帮我切一下"
        )
    {
        return mk("好嘞，给你切下一首啦~".into(), "media_control", json!({ "action": "next" }), "切换下一首");
    }
    if music_active && matches!(clean, "切回去" | "换回去" | "上一个" | "退回去") {
        return mk("好嘞，切回上一首啦~".into(), "media_control", json!({ "action": "prev" }), "切回上一首");
    }
    let is_pause_music = matches!(
        clean,
        "暂停" | "暂停音乐" | "暂停播放" | "停止播放" | "音乐暂停" | "停一下" | "别放了"
            | "帮我暂停" | "帮我暂停音乐" | "帮我暂停播放" | "帮我暂停一下" | "帮我暂停一下音乐"
            | "把音乐暂停" | "把音乐暂停一下" | "把歌暂停" | "把歌停了" | "把歌停一下"
            | "先暂停" | "先暂停音乐" | "先停一下" | "先暂停一下" | "暂停一下" | "暂停一下音乐"
            | "停止放歌" | "别放歌了" | "不要放歌了" | "关掉音乐" | "音乐停一下" | "先别放歌"
    ) || ((clean.contains("暂停") || clean.contains("停一下") || clean.contains("别放"))
        && (clean.contains("音乐") || clean.contains("歌") || clean.contains("播放"))
        && !clean.contains("下载")
        && !clean.contains("更新")
        && clean.chars().count() <= 14);
    if is_pause_music {
        return mk("已暂停当前播放。".into(), "media_control", json!({ "action": "pause" }), "暂停当前播放");
    }
    let is_resume_music = matches!(
        clean,
        "播放" | "继续播放" | "恢复播放" | "继续" | "播放音乐" | "开始播放"
            | "帮我播放" | "帮我播放音乐" | "帮我继续播放" | "帮我恢复播放"
            | "继续放歌" | "恢复音乐" | "把音乐打开" | "继续听歌"
    );
    if is_resume_music {
        return mk("好嘞，已为你恢复播放！".into(), "media_control", json!({ "action": "play" }), "恢复播放");
    }
    if let Some(song_q) = extract_song_play_query(&clean) {
        return mk(
            format!("好嘞，这就给你切播《{}》~", song_q),
            "play_song",
            json!({ "query": song_q }),
            &format!("直播歌曲：{}", song_q),
        );
    }

    // 5. Instant Workspace Mode Switching
    if clean.contains("观影模式") || clean.contains("看电影模式") {
        return mk("观影模式开好啦，杂窗口都收起来了。".into(), "switch_mode", json!({ "mode": "cinema" }), "切换观影模式");
    }
    if clean.contains("游戏模式") {
        return mk("游戏模式就位，开黑愉快！".into(), "switch_mode", json!({ "mode": "gaming" }), "切换游戏模式");
    }
    if clean.contains("办公模式") || clean.contains("工作模式") {
        return mk("办公模式切好啦，专注干活。".into(), "switch_mode", json!({ "mode": "work" }), "切换办公模式");
    }
    if clean.contains("全部模式") || clean.contains("恢复全部") {
        return mk("已经切回全部模式啦。".into(), "switch_mode", json!({ "mode": "all" }), "切换全部模式");
    }

    // 5.2 Instant Incognito / Private Browser Toggle & Launch ("开启无痕模式" / "关闭无痕" / "打开无痕浏览器" / "用无痕打开B站")
    let mentions_incog = clean.contains("无痕")
        || clean.contains("隐私浏览")
        || clean.contains("隐私模式")
        || clean.contains("隐身浏览")
        || clean.contains("隐身模式")
        || lower.contains("incognito")
        || lower.contains("inprivate");
    if mentions_incog {
        let wants_off = clean.contains("关") || clean.contains("退") || clean.contains("取消") || clean.contains("恢复正常");
        if wants_off {
            return mk(
                "好嘞，已经为你关闭无痕浏览模式，恢复正常浏览。".into(),
                "toggle_incognito_browser",
                json!({ "enabled": false }),
                "关闭无痕浏览模式",
            );
        }
        // Check if user wants to open a specific site or search in incognito right away
        if lower.contains("b站") || clean.contains("哔哩哔哩") {
            return mk(
                "好嘞，已为你用无痕浏览器打开B站，不留记录~".into(),
                "open_web",
                json!({ "url": "https://www.bilibili.com/", "item_id": "web-bilibili", "incognito": true }),
                "无痕打开哔哩哔哩",
            );
        }
        if clean.contains("抖音") {
            return mk(
                "好嘞，已为你用无痕浏览器打开抖音~".into(),
                "open_web",
                json!({ "url": "https://www.douyin.com/", "item_id": "web-douyin", "incognito": true }),
                "无痕打开抖音",
            );
        }
        if clean.contains("淘宝") {
            return mk(
                "好嘞，已为你用无痕浏览器打开淘宝~".into(),
                "open_web",
                json!({ "url": "https://www.taobao.com/", "item_id": "builtin-browser", "incognito": true }),
                "无痕打开淘宝",
            );
        }
        if clean.contains("百度") {
            return mk(
                "好嘞，无痕百度已经拉开~".into(),
                "open_web",
                json!({ "url": "https://www.baidu.com/", "item_id": "builtin-browser", "incognito": true }),
                "无痕打开百度",
            );
        }
        if clean.contains("谷歌") || lower.contains("google") {
            return mk(
                "好嘞，无痕 Google 已经拉开~".into(),
                "open_web",
                json!({ "url": "https://www.google.com/", "item_id": "builtin-browser", "incognito": true }),
                "无痕打开 Google",
            );
        }
        // Match any deck web card in incognito
        for it in &cfg.items {
            if !it.hidden && it.kind == crate::config::ItemKind::Web && it.title.chars().count() >= 2 && clean.contains(&it.title) {
                return mk(
                    format!("好嘞，已用无痕浏览器打开{}~", it.title),
                    "open_web",
                    json!({ "url": it.target, "item_id": it.id, "incognito": true }),
                    &format!("无痕打开{}", it.title),
                );
            }
        }
        // "打开无痕浏览器" / "开一个无痕窗口" -> launch incognito browser directly
        let wants_launch_window = clean.contains("浏览器") || clean.contains("窗口") || clean.contains("页面");
        let wants_mode_only = clean.contains("模式") || clean.contains("设置") || clean.contains("开关");
        if wants_launch_window && !wants_mode_only {
            return mk(
                "🕶 无痕浏览器已经为你打开啦，不留历史与 Cookie，关窗即销毁~".into(),
                "open_web",
                json!({ "url": "https://www.bing.com/", "item_id": "builtin-browser", "incognito": true }),
                "打开无痕浏览器",
            );
        }
        // Default ("开启无痕模式" / "进入无痕浏览"): enable global incognito mode!
        return mk(
            "🕶 全局无痕浏览模式已开启！接下来你和赛博斯打开的所有网页都会自动无痕，不留任何历史与 Cookie。".into(),
            "toggle_incognito_browser",
            json!({ "enabled": true }),
            "开启无痕浏览模式",
        );
    }

    // 5.45 Instant Calendar & Upcoming Birthday Lookup ("打开日历" / "最近谁要过生日" / "查一下过生的人")
    let mentions_cal_open = (clean.contains("日历") || clean.contains("万年历"))
        && (clean.contains("开") || clean.contains("看") || clean.contains("查") || clean.contains("显示") || clean.contains("弹"))
        && !clean.contains("添加")
        && !clean.contains("加一个")
        && !clean.contains("记");
    if mentions_cal_open {
        return mk(
            "好嘞，已为你打开万年历与生日管家。".into(),
            "calendar_action",
            json!({ "action": "open" }),
            "打开万年历与生日管家",
        );
    }
    let mentions_bday_query = (clean.contains("过生") || clean.contains("生日") || clean.contains("纪念日"))
        && (clean.contains("谁") || clean.contains("最近") || clean.contains("查") || clean.contains("看") || clean.contains("还有") || clean.contains("快") || clean.contains("哪些") || clean.contains("什么时候"))
        && !clean.contains("添加")
        && !clean.contains("加一个")
        && !clean.contains("加个")
        && !clean.contains("记一个")
        && !clean.contains("记个");
    if mentions_bday_query {
        return mk(
            "好嘞，我马上帮你查一下最近的生日和纪念日。".into(),
            "calendar_action",
            json!({ "action": "query_upcoming" }),
            "查询即将到来的生日与纪念日",
        );
    }

    // 5.5 Instant Browsing History Lookup & Video Episode Resume ("打开历史记录" / "找一下刚才看的仙逆" / "刚才看的腾讯视频")
    if let Some((hq, open_mode, open_panel)) = extract_web_history_voice_intent(clean) {
        if open_panel || hq.is_empty() {
            return mk(
                "好嘞，已为你展开浏览历史记录。".into(),
                "search_web_history",
                json!({ "query": "", "open_panel": true, "open_mode": open_mode }),
                "打开浏览历史",
            );
        }
        return mk(
            format!("好嘞，马上从历史记录里帮你找「{}」~", hq),
            "search_web_history",
            json!({ "query": hq, "open_panel": false, "open_mode": open_mode }),
            &format!("检索历史：{}", hq),
        );
    }

    // 6. Instant System Settings & Popular Websites (when short & unambiguous like "打开B站" / "打开蓝牙")
    if clean.starts_with("打开") || clean.starts_with("帮我打开") || clean.starts_with("看一下") || clean.starts_with("帮我看") {
        if clean.contains("蓝牙") {
            return mk("蓝牙设置给你弹出来啦。".into(), "open_system", json!({ "action": "bluetooth" }), "打开蓝牙设置");
        }
        if clean.contains("声音设置") || clean.contains("音频设置") {
            return mk("声音设置打开啦。".into(), "open_system", json!({ "action": "sound" }), "打开声音设置");
        }
        if clean.contains("显示设置") || clean.contains("刷新率") {
            return mk("显示设置打开啦。".into(), "open_system", json!({ "action": "display" }), "打开显示设置");
        }
        if clean.contains("文件管理器") || clean.contains("资源管理器") || clean.contains("我的电脑") {
            return mk("文件管理器给你打开啦。".into(), "open_system", json!({ "action": "explorer" }), "打开文件管理器");
        }
        if clean.contains("任务管理器") {
            return mk("任务管理器打开啦。".into(), "open_system", json!({ "action": "taskmgr" }), "打开任务管理器");
        }
        if lower.contains("b站") || clean.contains("哔哩哔哩") {
            return mk("B站给你铺开啦，慢慢看~".into(), "open_web", json!({ "url": "https://www.bilibili.com/", "item_id": "web-bilibili" }), "哔哩哔哩");
        }
        if clean.contains("抖音") {
            return mk("抖音已经给你拉开啦~".into(), "open_web", json!({ "url": "https://www.douyin.com/", "item_id": "web-douyin" }), "抖音");
        }
        if clean.contains("腾讯视频") {
            return mk("腾讯视频铺开啦，追剧愉快~".into(), "open_web", json!({ "url": "https://v.qq.com/", "item_id": "web-tencent" }), "腾讯视频");
        }
        if clean.contains("爱奇艺") {
            return mk("爱奇艺给你打开啦~".into(), "open_web", json!({ "url": "https://www.iqiyi.com/", "item_id": "web-iqiyi" }), "爱奇艺");
        }
        if clean.contains("淘宝") {
            return mk("淘宝给你打开啦，逛逛看~".into(), "open_web", json!({ "url": "https://www.taobao.com/", "item_id": "builtin-browser" }), "淘宝");
        }
        // Match any existing deck card directly by title
        for it in &cfg.items {
            if !it.hidden && it.title.chars().count() >= 2 && clean.contains(&it.title) {
                return mk(
                    format!("{}给你打开啦。", it.title),
                    if it.kind == crate::config::ItemKind::Web { "open_web" } else { "launch_app" },
                    if it.kind == crate::config::ItemKind::Web {
                        json!({ "url": it.target, "item_id": it.id })
                    } else {
                        json!({ "item_id": it.id })
                    },
                    &it.title,
                );
            }
        }
    }

    None
}

pub fn is_noise_history_url(url: &str) -> bool {
    let low = url.trim().to_ascii_lowercase();
    if low.is_empty() || !(low.starts_with("http://") || low.starts_with("https://")) {
        return true;
    }
    low.contains("accounts.google.com/o/oauth2")
        || low.contains("transfer_login_page")
        || low.contains("personal-center-header/pages/browser/index.html")
        || low.contains("127.0.0.1:")
        || low.contains("localhost:")
        || low.contains("cn.bing.com/search?q=https%3a%2f%2faccounts.google.com")
}

pub fn clean_history_display_title(raw_title: &str, url: &str) -> String {
    let mut t = raw_title.trim().to_string();
    if t.is_empty() {
        return url.trim().to_string();
    }
    let suffixes = [
        "_动漫_高清完整版视频在线观看_腾讯视频",
        "_电视剧_高清完整版视频在线观看_腾讯视频",
        "_电影_高清完整版视频在线观看_腾讯视频",
        "_综艺_高清完整版视频在线观看_腾讯视频",
        "_纪录片_高清完整版视频在线观看_腾讯视频",
        "_高清完整版视频在线观看_腾讯视频",
        "_视频在线观看_腾讯视频",
        "-中国领先的在线视频媒体平台，海量高清视频在线观看",
        "-动漫频道-动漫动画番剧大全-高清正版在线观看",
        "-电影频道-最新热门电影大全-高清正版在线观看",
        "-综艺频道-最新热门综艺节目大全-高清正版在线观看",
        "_哔哩哔哩_bilibili",
        " - 哔哩哔哩",
        " - 抖音",
        "-高清正版在线观看-爱奇艺",
        "-爱奇艺",
        " - YouTube",
    ];
    for suf in suffixes {
        if let Some(stripped) = t.strip_suffix(suf) {
            let trimmed = stripped.trim().trim_end_matches(|c| c == '_' || c == '-' || c == ' ');
            if !trimmed.is_empty() {
                t = trimmed.to_string();
            }
        }
    }
    t = t.replace('_', " ");
    while t.contains("  ") {
        t = t.replace("  ", " ");
    }
    t.trim().to_string()
}

fn chinese_ep_to_digits(s: &str) -> String {
    let mut out = s.to_string();
    let pairs = [
        ("二十四", "24"), ("二十三", "23"), ("二十二", "22"), ("二十一", "21"),
        ("二十", "20"), ("十九", "19"), ("十八", "18"), ("十七", "17"), ("十六", "16"),
        ("十五", "15"), ("十四", "14"), ("十三", "13"), ("十二", "12"), ("十一", "11"),
        ("第十", "10"), ("第九", "9"), ("第八", "8"), ("第七", "7"), ("第六", "6"),
        ("第五", "5"), ("第四", "4"), ("第三", "3"), ("第二", "2"), ("第一", "1"),
        ("十集", "10"), ("九集", "9"), ("八集", "8"), ("七集", "7"), ("六集", "6"),
        ("五集", "5"), ("四集", "4"), ("三集", "3"), ("二集", "2"), ("两集", "2"), ("一集", "1"),
    ];
    for (cn, d) in pairs {
        out = out.replace(cn, &format!(" {} ", d));
    }
    out = out.replace('第', " ").replace('集', " ").replace('期', " ").replace('话', " ");
    out
}

fn is_concrete_video_episode_url(url: &str) -> bool {
    let low = url.to_ascii_lowercase();
    (low.contains("v.qq.com/x/cover/") && low.ends_with(".html") && low.matches('/').count() >= 6)
        || low.contains("bilibili.com/video/")
        || low.contains("bilibili.com/bangumi/play/")
        || low.contains("douyin.com/video/")
        || low.contains("iqiyi.com/v_")
        || low.contains("youku.com/v_show/")
        || low.contains("youtube.com/watch")
}

pub fn find_matching_recent_visits<'a>(
    visits: &'a [crate::config::RecentEntry],
    query: &str,
) -> Vec<&'a crate::config::RecentEntry> {
    let clean_q = chinese_ep_to_digits(query.trim());
    let low_q = clean_q.to_ascii_lowercase();
    let raw_tokens: Vec<String> = low_q
        .split(|c: char| c.is_whitespace() || matches!(c, '，' | ',' | '。' | '、' | '的' | '里' | '面' | '上' | '中' | '看' | '过' | '个' | '那' | '这'))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let mut scored: Vec<(i32, u64, &'a crate::config::RecentEntry)> = Vec::new();
    for entry in visits {
        if is_noise_history_url(&entry.url) {
            continue;
        }
        let disp = clean_history_display_title(&entry.title, &entry.url).to_ascii_lowercase();
        let raw_t = entry.title.to_ascii_lowercase();
        let raw_u = entry.url.to_ascii_lowercase();
        let hay = format!("{} {} {}", disp, raw_t, raw_u);

        if raw_tokens.is_empty() {
            let bonus = if is_concrete_video_episode_url(&entry.url) { 10 } else { 0 };
            scored.push((bonus, entry.visited_at, entry));
            continue;
        }

        let mut score = 0i32;
        let mut matched_tokens = 0usize;
        for tok in &raw_tokens {
            let mut hit = false;
            if tok == "腾讯" || tok == "腾讯视频" || tok == "企鹅" {
                if raw_u.contains("v.qq.com") || raw_t.contains("腾讯") {
                    hit = true;
                    score += 22;
                }
            } else if tok == "b站" || tok == "哔哩哔哩" || tok == "bilibili" {
                if raw_u.contains("bilibili.com") || raw_t.contains("哔哩") {
                    hit = true;
                    score += 22;
                }
            } else if tok == "抖音" || tok == "douyin" {
                if raw_u.contains("douyin.com") || raw_t.contains("抖音") {
                    hit = true;
                    score += 22;
                }
            } else if tok == "爱奇艺" || tok == "iqiyi" {
                if raw_u.contains("iqiyi.com") || raw_t.contains("爱奇艺") {
                    hit = true;
                    score += 22;
                }
            } else if tok == "优酷" || tok == "youku" {
                if raw_u.contains("youku.com") || raw_t.contains("优酷") {
                    hit = true;
                    score += 22;
                }
            } else if tok == "油管" || tok == "youtube" {
                if raw_u.contains("youtube.com") || raw_u.contains("youtu.be") {
                    hit = true;
                    score += 22;
                }
            } else if tok.chars().all(|c| c.is_ascii_digit()) {
                let padded = if tok.len() == 1 { format!("0{}", tok) } else { tok.clone() };
                if disp.contains(&format!(" {}", padded))
                    || disp.contains(&format!(" {}", tok))
                    || raw_t.contains(&format!("_{}_", padded))
                    || raw_t.contains(&format!("_{}_", tok))
                    || raw_t.contains(&format!("第{}集", tok))
                {
                    hit = true;
                    score += 45;
                }
            } else if hay.contains(tok.as_str()) {
                hit = true;
                score += if disp.contains(tok.as_str()) { 40 } else { 24 };
            }
            if hit {
                matched_tokens += 1;
            }
        }

        if matched_tokens == raw_tokens.len() && score > 0 {
            if is_concrete_video_episode_url(&entry.url) {
                score += 30;
            }
            // Prefer named episode title over generic "腾讯视频"
            if disp != "腾讯视频" && disp != "哔哩哔哩" && disp != "抖音" && disp != "爱奇艺" {
                score += 12;
            }
            scored.push((score, entry.visited_at, entry));
        }
    }

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    scored.into_iter().map(|(_, _, e)| e).collect()
}

fn extract_web_history_voice_intent(clean: &str) -> Option<(String, String, bool)> {
    let low = clean.to_ascii_lowercase();
    let open_mode = if low.contains("edge") || low.contains("4k") || clean.contains("影院") {
        "edge".to_string()
    } else {
        "builtin".to_string()
    };

    // 1. Direct "view browsing history" requests
    let pure_open_kws = [
        "打开历史记录", "看看历史记录", "查看历史记录", "浏览历史", "历史浏览",
        "观看历史", "观看记录", "追剧记录", "我刚才看了什么", "刚才看了啥",
        "最近看了什么", "最近看过什么", "历史记录在哪", "打开浏览历史",
    ];
    if pure_open_kws.iter().any(|k| clean.contains(k)) && !clean.contains("清空") && !clean.contains("删除") {
        // Check if user also named a specific show/site alongside "历史记录"
        let mut stripped = clean.to_string();
        for noise in [
            "帮我", "请", "一下", "给我", "从", "在", "里面", "里", "找一下", "找找", "搜一下", "查一下",
            "打开", "看看", "查看", "恢复", "续播", "接着看", "继续看", "用edge", "用4k", "4k影院",
            "历史记录", "浏览历史", "历史浏览", "观看历史", "观看记录", "追剧记录", "历史", "记录",
            "刚才看的", "刚刚看的", "之前看的", "上次看的", "昨天看的", "昨晚看的", "那个", "那集", "那部",
            "我刚才看了什么", "刚才看了啥", "最近看了什么", "最近看过什么", "在哪", "吗", "吧", "呢", "啊",
        ] {
            stripped = stripped.replace(noise, " ");
        }
        let rem = stripped.trim().to_string();
        if rem.chars().count() >= 2 {
            return Some((rem, open_mode, false));
        }
        return Some((String::new(), open_mode, true));
    }

    // 2. Specific "find/resume what I just watched" requests (e.g. "找一下刚才看的仙逆", "打开刚才看的腾讯视频", "续播之前看的雪中悍刀行第4集")
    let past_markers = [
        "刚才看的", "刚刚看的", "之前看的", "上次看的", "昨天看的", "昨晚看的",
        "刚才那个", "刚刚那个", "刚才那集", "上次那集", "刚才的", "刚刚的",
    ];
    let has_past = past_markers.iter().any(|m| clean.contains(m));
    let has_action = clean.contains("找")
        || clean.contains("打开")
        || clean.contains("续播")
        || clean.contains("继续看")
        || clean.contains("接着看")
        || clean.contains("看")
        || clean.contains("回看")
        || clean.contains("恢复");
    if has_past && has_action && !clean.contains("歌") && !clean.contains("音乐") && !clean.contains("会话") && !clean.contains("反重力") {
        let mut q = clean.to_string();
        for noise in [
            "帮我", "请", "一下", "给我", "从", "里", "找一下", "找到", "找找", "找",
            "打开", "续播", "继续看", "接着看", "回看", "恢复", "播放", "用edge", "用Edge",
            "用4K影院", "用4k影院", "4k影院", "4K影院", "历史记录", "浏览历史", "历史",
            "刚才看的", "刚刚看的", "之前看的", "上次看的", "昨天看的", "昨晚看的",
            "刚才那个", "刚刚那个", "刚才那集", "上次那集", "刚才的", "刚刚的",
            "那个", "那部", "视频", "吗", "吧", "呢", "啊", "啦", "呀",
        ] {
            // Keep "腾讯视频" intact when stripping standalone "视频"
            if noise == "视频" && q.contains("腾讯视频") {
                continue;
            }
            q = q.replace(noise, " ");
        }
        let trimmed: String = q.split_whitespace().collect::<Vec<_>>().join(" ");
        if !trimmed.is_empty() {
            return Some((trimmed, open_mode, false));
        }
    }

    None
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlarmItem {
    pub id: String,
    pub trigger_at: u64,
    pub label: String,
    pub time_display: String,
    #[serde(default)]
    pub fired: bool,
}

pub fn load_alarms(data_dir: &Path) -> Vec<AlarmItem> {
    let p = data_dir.join("alarms.json");
    fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_alarms(data_dir: &Path, alarms: &[AlarmItem]) {
    let _ = fs::create_dir_all(data_dir);
    let p = data_dir.join("alarms.json");
    if let Ok(raw) = serde_json::to_string_pretty(alarms) {
        let _ = fs::write(p, raw);
    }
}

pub fn is_alarm_dismiss_phrase(clean: &str) -> bool {
    let low = clean.trim().to_ascii_lowercase();
    let kws = [
        "好了", "shut up", "shutup", "闭嘴", "关闭", "关掉", "我知道了", "知道了",
        "停下", "停止", "别响", "别叫", "收到", "醒了", "起来了", "关闹钟", "取消闹钟",
    ];
    kws.iter().any(|k| low.contains(k))
}

fn parse_cn_or_ascii_num(s: &str) -> Option<u64> {
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    if let Ok(n) = digits.parse::<u64>() {
        return Some(n);
    }
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let val = |c: char| -> Option<u64> {
        match c {
            '零' | '〇' => Some(0),
            '一' => Some(1),
            '二' | '两' => Some(2),
            '三' => Some(3),
            '四' => Some(4),
            '五' => Some(5),
            '六' => Some(6),
            '七' => Some(7),
            '八' => Some(8),
            '九' => Some(9),
            _ => None,
        }
    };
    if t == "十" {
        return Some(10);
    }
    if let Some(pos) = t.find('十') {
        let left = &t[..pos];
        let right = &t[pos + '十'.len_utf8()..];
        let tens = if left.is_empty() {
            1
        } else {
            left.chars().last().and_then(val)?
        };
        let ones = if right.is_empty() {
            0
        } else {
            right.chars().next().and_then(val).unwrap_or(0)
        };
        return Some(tens * 10 + ones);
    }
    t.chars().last().and_then(val)
}

/// Pure, unit-testable Chinese natural-language alarm parser.
/// Supports relative ("5分钟后叫我", "10秒后定闹钟", "半小时后提醒我开会") and absolute ("明天早上7点半叫我", "下午3点20定闹钟").
/// Returns `Some((delay_secs, label, display_hint))`.
pub fn parse_chinese_alarm_request(
    clean: &str,
    local_hour: u32,
    local_min: u32,
    local_sec: u32,
) -> Option<(u64, String, String)> {
    let mentions_alarm = clean.contains("闹钟")
        || clean.contains("提醒")
        || clean.contains("叫我")
        || clean.contains("喊我")
        || clean.contains("倒计时");
    if !mentions_alarm || clean.contains("取消") || clean.contains("关掉") || clean.contains("关闭") || clean.contains("查看") {
        return None;
    }

    let mut label = String::new();
    for marker in ["提醒我", "叫我", "喊我", "提醒"] {
        if let Some(idx) = clean.find(marker) {
            let after = clean[idx + marker.len()..].trim();
            let cleaned = after
                .trim_start_matches(|c: char| " \t：:，,".contains(c))
                .replace("定个闹钟", "")
                .replace("定闹钟", "")
                .replace("设闹钟", "")
                .replace("的闹钟", "")
                .replace("闹钟", "")
                .trim()
                .to_string();
            if !cleaned.is_empty() && cleaned.chars().count() <= 24 {
                label = cleaned;
                break;
            }
        }
    }
    if label.is_empty() {
        label = "时间到啦".into();
    }

    let mut total_secs: u64 = 0;
    if clean.contains("半小时") || clean.contains("半个小时") {
        total_secs += 1800;
    }
    if clean.contains("一刻钟") {
        total_secs += 900;
    }
    for unit_pat in ["小时", "个小时"] {
        if let Some(pos) = clean.find(unit_pat) {
            let prefix: String = clean[..pos].chars().rev().take(4).collect::<String>().chars().rev().collect();
            if let Some(n) = parse_cn_or_ascii_num(&prefix) {
                total_secs += n.min(72) * 3600;
                break;
            }
        }
    }
    for unit_pat in ["分钟", "分种", "分"] {
        if let Some(pos) = clean.find(unit_pat) {
            if !clean[..pos].contains('点') && !clean[..pos].contains(':') && !clean[..pos].contains('：') {
                let prefix: String = clean[..pos].chars().rev().take(4).collect::<String>().chars().rev().collect();
                if let Some(n) = parse_cn_or_ascii_num(&prefix) {
                    total_secs += n.min(600) * 60;
                    break;
                }
            }
        }
    }
    for unit_pat in ["秒钟", "秒"] {
        if let Some(pos) = clean.find(unit_pat) {
            let prefix: String = clean[..pos].chars().rev().take(4).collect::<String>().chars().rev().collect();
            if let Some(n) = parse_cn_or_ascii_num(&prefix) {
                total_secs += n.min(3600);
                break;
            }
        }
    }
    if total_secs > 0 {
        let hint = if total_secs < 60 {
            format!("{}秒后", total_secs)
        } else if total_secs % 3600 == 0 {
            format!("{}小时后", total_secs / 3600)
        } else if total_secs >= 3600 {
            format!("{}小时{}分钟后", total_secs / 3600, (total_secs % 3600) / 60)
        } else {
            format!("{}分钟后", total_secs / 60)
        };
        return Some((total_secs, label, hint));
    }

    let sep_pos = clean.find('点').or_else(|| clean.find(':')).or_else(|| clean.find('：'))?;
    let sep_len = if clean[sep_pos..].starts_with('点') {
        '点'.len_utf8()
    } else if clean[sep_pos..].starts_with('：') {
        '：'.len_utf8()
    } else {
        1
    };
    let h_prefix: String = clean[..sep_pos].chars().rev().take(3).collect::<String>().chars().rev().collect();
    let mut target_h = parse_cn_or_ascii_num(&h_prefix)? as u32;
    let after_sep = &clean[sep_pos + sep_len..];
    let target_m: u32 = if after_sep.starts_with('半') {
        30
    } else if after_sep.starts_with("一刻") {
        15
    } else if after_sep.starts_with("三刻") {
        45
    } else {
        let m_take: String = after_sep
            .chars()
            .take_while(|c| c.is_ascii_digit() || "零一二三四五六七八九十".contains(*c))
            .collect();
        parse_cn_or_ascii_num(&m_take).unwrap_or(0).min(59) as u32
    };

    let is_pm = clean.contains("下午") || clean.contains("晚上") || clean.contains("今晚") || clean.contains("傍晚");
    if is_pm && target_h >= 1 && target_h <= 11 {
        target_h += 12;
    }
    if target_h >= 24 {
        return None;
    }

    let now_day_secs = local_hour * 3600 + local_min * 60 + local_sec;
    let target_day_secs = target_h * 3600 + target_m * 60;
    let force_tomorrow = clean.contains("明天") || clean.contains("明早");
    let delay_secs = if !force_tomorrow && target_day_secs > now_day_secs {
        (target_day_secs - now_day_secs) as u64
    } else {
        (86400 - now_day_secs + target_day_secs) as u64
    };
    let day_prefix = if force_tomorrow || target_day_secs <= now_day_secs { "明天 " } else { "今天 " };
    let hint = format!("{}{:02}:{:02}", day_prefix, target_h, target_m);
    Some((delay_secs, label, hint))
}

fn current_local_hms() -> (u32, u32, u32) {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    unsafe {
        let st = GetLocalTime();
        (st.wHour as u32, st.wMinute as u32, st.wSecond as u32)
    }
}

pub fn parse_chinese_alarm_now(clean: &str) -> Option<(u64, String, String)> {
    let (h, m, s) = current_local_hms();
    parse_chinese_alarm_request(clean, h, m, s)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToneMirrorProfile {
    pub style_id: &'static str,
    pub voice: &'static str,
    pub rate: &'static str,
    pub pitch: &'static str,
    pub prompt_hint: &'static str,
}

/// 0ms dynamic conversational style detector: mirrors the user's speaking tone automatically
/// (e.g. "亲爱的..." -> silky 御姐 voice & persona, "主人..." -> 软萌机娘, "老铁..." -> 东北整活, etc.).
pub fn detect_user_tone_style(user_text: &str) -> Option<ToneMirrorProfile> {
    let low = user_text.trim().to_ascii_lowercase();
    if ["亲爱的", "宝贝", "宝宝", "老婆", "小姐姐", "御姐", "姐姐", "想你", "抱抱", "么么", "甜心", "darling", "honey", "baby"]
        .iter()
        .any(|k| low.contains(k))
    {
        return Some(ToneMirrorProfile {
            style_id: "yujie_sweet",
            voice: "zh-CN-XiaoxiaoNeural",
            rate: "+3%",
            pitch: "-3Hz",
            prompt_hint: "【风格镜像：磁性慵懒御姐】用户用了亲密撩人称呼！立刻用低柔笃定、宠溺又带点俏皮掌控感的御姐口吻回复（自然称呼「亲爱的 / 乖 / 小家伙」），优雅有魅力、不油腻。",
        });
    }
    if ["主人", "女仆", "小女仆", "乖乖", "听话", "萌妹", "萝莉", "甜妹", "侍奉", "伺候"]
        .iter()
        .any(|k| low.contains(k))
    {
        return Some(ToneMirrorProfile {
            style_id: "maid_master",
            voice: "zh-CN-XiaoyiNeural",
            rate: "+10%",
            pitch: "+5Hz",
            prompt_hint: "【风格镜像：元气软萌机娘/女仆】立刻用甜美乖巧、元气黏人的贴身副官口吻回复，自然称呼「主人」，轻快俏皮！",
        });
    }
    if ["老铁", "兄弟", "哥们", "整活", "整一个", "咋整", "嘎嘎", "逗我", "幽默", "搞笑"]
        .iter()
        .any(|k| low.contains(k))
    {
        return Some(ToneMirrorProfile {
            style_id: "bro_funny",
            voice: "zh-CN-liaoning-XiaobeiNeural",
            rate: "+11%",
            pitch: "+0Hz",
            prompt_hint: "【风格镜像：东北铁哥们整活】立刻用贼幽默接地气的东北老铁口吻接梗回复，轻松欢乐！",
        });
    }
    if ["好累", "累死", "烦死了", "郁闷", "睡不着", "熬夜", "安慰", "心累", "压力大", "难过", "想哭"]
        .iter()
        .any(|k| low.contains(k))
    {
        return Some(ToneMirrorProfile {
            style_id: "gentle_heal",
            voice: "zh-CN-XiaoxiaoNeural",
            rate: "+2%",
            pitch: "-1Hz",
            prompt_hint: "【风格镜像：深夜温柔治愈】用户此刻有些疲惫或情绪低落，先轻声温柔安抚共情，再贴心帮他分忧。",
        });
    }
    if ["炮塔", "开火", "轰炸", "冲锋", "战况", "觉醒", "机甲", "战斗", "突击"]
        .iter()
        .any(|k| low.contains(k))
    {
        return Some(ToneMirrorProfile {
            style_id: "chuuni_mech",
            voice: "zh-CN-YunxiNeural",
            rate: "+14%",
            pitch: "+1Hz",
            prompt_hint: "【风格镜像：热血中二战舰副官】用高燃赛博战地口吻回复，带感利落！",
        });
    }
    None
}

/// Resolves exact `(voice, rate, pitch)` for a mirrored `tone_style` id, falling back to the user's configured voice pack.
pub fn resolve_tts_for_tone_or_pack(
    cfg: &AppConfig,
    tone_style: Option<&str>,
    task_kind: &str,
) -> (String, String, String) {
    if let Some(sid) = tone_style.map(str::trim).filter(|s| !s.is_empty()) {
        match sid {
            "yujie_sweet" => return ("zh-CN-XiaoxiaoNeural".into(), "+3%".into(), "-3Hz".into()),
            "maid_master" => return ("zh-CN-XiaoyiNeural".into(), "+10%".into(), "+5Hz".into()),
            "bro_funny" => return ("zh-CN-liaoning-XiaobeiNeural".into(), "+11%".into(), "+0Hz".into()),
            "gentle_heal" => return ("zh-CN-XiaoxiaoNeural".into(), "+2%".into(), "-1Hz".into()),
            "chuuni_mech" => return ("zh-CN-YunxiNeural".into(), "+14%".into(), "+1Hz".into()),
            "formal_pro" => return ("zh-CN-YunyangNeural".into(), "+10%".into(), "-1Hz".into()),
            _ => {}
        }
    }
    let pack = resolve_voice_pack_for_task(cfg, task_kind);
    (pack.voice, pack.rate, pack.pitch)
}

/// Resolves TTS voice for an `AiPlanResponse` — if the plan itself contains a `switch_voice_pack`
/// step, immediately speaks the confirmation reply USING THE NEW VOICE PACK (never the old voice!).
pub fn resolve_tts_for_plan(
    cfg: &AppConfig,
    plan: &AiPlanResponse,
    task_kind: &str,
) -> (String, String, String) {
    if let Some(step) = plan.plan_steps.iter().find(|s| s.tool == "switch_voice_pack") {
        if let Some(pid) = step.args.get("pack_id").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
            let mut preview_cfg = cfg.clone();
            preview_cfg.settings.ai.active_voice_pack = pid.to_string();
            preview_cfg.settings.ai.disabled_voice_packs.retain(|d| d != pid);
            preview_cfg.settings.ai.task_voice_routing.remove("chat");
            let pack = resolve_voice_pack_for_task(&preview_cfg, "chat");
            return (pack.voice, pack.rate, pack.pitch);
        }
    }
    resolve_tts_for_tone_or_pack(cfg, plan.tone_style.as_deref(), task_kind)
}

/// Warm, short rotating wake greeting when Cyberus is summoned via `Alt+V`, orb click, or bare "赛博斯".
pub fn all_wake_greetings(user_title: &str) -> Vec<String> {
    let title = {
        let t = user_title.trim();
        if t.is_empty() { "主人" } else { t }
    };
    vec![
        format!("你好，{}", title),
        format!("在呢，{}", title),
        format!("{}，我在", title),
        format!("你好{}，我在听", title),
    ]
}

pub fn build_wake_greeting(user_title: &str, seed: u64) -> String {
    let list = all_wake_greetings(user_title);
    list[(seed as usize) % list.len()].clone()
}

/// Filters speaker bleed of Cyberus's own short wake greeting so the mic never submits "你好主人" back to itself.
pub fn is_self_wake_greeting_echo(raw: &str, user_title: &str) -> bool {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !" \t\r\n，。！？、,.!?~～…·-_\"'“”‘’()（）".contains(*c))
        .collect();
    if cleaned.is_empty() {
        return false;
    }
    let title = {
        let t = user_title.trim();
        if t.is_empty() { "主人" } else { t }
    };
    let candidates = [
        format!("你好{}", title),
        format!("在呢{}", title),
        format!("{}我在", title),
        format!("你好{}我在听", title),
        format!("{}我在听", title),
        "你好主人".to_string(),
        "在呢主人".to_string(),
        "主人我在".to_string(),
        "你好主人在听".to_string(),
        "你好主人我在听".to_string(),
    ];
    candidates.iter().any(|c| c == &cleaned)
}

/// Rust-side noise & ASR hallucination guard: prevents stray coughs, fillers, or TV/music blips
/// from ever entering AI planning or polluting the task queue.
pub fn is_ambient_noise_utterance(raw: &str) -> bool {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !" \t\r\n，。！？、,.!?~～…·-_\"'“”‘’()（）".contains(*c))
        .collect();
    if cleaned.is_empty() {
        return true;
    }
    let low = cleaned.to_ascii_lowercase();
    const FILLERS: &[&str] = &[
        "嗯", "啊", "呃", "额", "哦", "唉", "哎", "喂", "哈", "哈哈", "哈哈哈", "呵呵",
        "嗯嗯", "啊啊", "哦哦", "那个", "就是", "然后", "的", "了", "呢", "吧", "嘛",
        "呀", "么", "喔", "噢", "哼", "嘶", "咦", "哇", "哎呀", "嗯哼",
        "uh", "um", "hmm", "hm", "oh", "ah", "yeah", "you", "thankyou", "thanks",
        "字幕", "谢谢观看", "请不吝点赞", "订阅", "点赞",
    ];
    if FILLERS.contains(&low.as_str()) {
        return true;
    }
    if cleaned.chars().count() == 1 && !matches!(cleaned.as_str(), "停" | "切" | "关" | "开" | "好" | "对" | "行") {
        return true;
    }
    false
}

/// 0ms Voice Style & Appearance Customizer:
/// Lets user reshape the floating Voice Control Center purely by voice:
/// e.g. "语音样式换成能量球", "语音换成极简风格", "语音颜色换成紫色", "语音界面小一点".
pub fn extract_voice_style_command(
    clean: &str,
) -> Option<(Option<&'static str>, Option<&'static str>, i32, Option<bool>, String)> {
    // Toggle auto audio ducking while speaking
    if (clean.contains("压低") || clean.contains("降音") || clean.contains("避让") || clean.contains("小声一点"))
        && (clean.contains("音乐") || clean.contains("说话") || clean.contains("媒体") || clean.contains("背景音"))
        && (clean.contains("关") || clean.contains("开") || clean.contains("停") || clean.contains("启"))
    {
        let on = !(clean.contains("关") || clean.contains("停"));
        return Some((
            None,
            None,
            0,
            Some(on),
            if on {
                "已开启说话自动压低音乐音量，开口瞬间背景音乐自动轻柔让路！".into()
            } else {
                "已关闭说话自动压低音乐音量。".into()
            },
        ));
    }

    let mentions_voice_ui = clean.contains("语音")
        || clean.contains("中控")
        || clean.contains("声波")
        || clean.contains("录音")
        || clean.contains("样式")
        || clean.contains("风格")
        || clean.contains("皮肤")
        || clean.contains("主题");
    if !mentions_voice_ui {
        return None;
    }
    // Don't hijack voice pack switching ("切换语音包到东北老铁") or top-right HUD color ("悬浮窗换成紫色")
    if clean.contains("语音包") || clean.contains("音色") || clean.contains("悬浮窗") || clean.contains("悬浮球") {
        return None;
    }

    let mut style_opt: Option<&'static str> = None;
    let mut style_cn = "";
    if clean.contains("能量球") || clean.contains("核心") || clean.contains("球形") || clean.contains("贾维斯") || clean.contains("引力球") {
        style_opt = Some("orb");
        style_cn = "全息能量核心";
    } else if clean.contains("极简") || clean.contains("光带") || clean.contains("苹果") || clean.contains("简约") || clean.contains("丝绸") {
        style_opt = Some("minimal");
        style_cn = "极简流光条";
    } else if clean.contains("黑客") || clean.contains("矩阵") || clean.contains("终端") || clean.contains("示波") {
        style_opt = Some("hacker");
        style_cn = "黑客矩阵示波";
    } else if clean.contains("极光") || clean.contains("棱镜") || clean.contains("默认样式") || clean.contains("默认风格") {
        style_opt = Some("prism");
        style_cn = "霓虹极光棱镜";
    }

    let mut accent_opt: Option<&'static str> = None;
    let mut accent_cn = "";
    if clean.contains("紫") || clean.contains("薰衣草") {
        accent_opt = Some("violet");
        accent_cn = "赛博紫";
    } else if clean.contains("粉") || clean.contains("玫瑰") || clean.contains("桃") || clean.contains("樱花") {
        accent_opt = Some("rose");
        accent_cn = "霓虹粉";
    } else if clean.contains("金") || clean.contains("琥珀") || clean.contains("橙") || clean.contains("暖") {
        accent_opt = Some("amber");
        accent_cn = "流光金";
    } else if clean.contains("绿") || clean.contains("翡翠") || clean.contains("翠") {
        accent_opt = Some("emerald");
        accent_cn = "极光绿";
    } else if clean.contains("红") || clean.contains("绯红") || clean.contains("赤") {
        accent_opt = Some("crimson");
        accent_cn = "绯红战刃";
    } else if clean.contains("蓝") || clean.contains("青") || clean.contains("冰") {
        accent_opt = Some("cyan");
        accent_cn = "冰川青";
    }

    let mut scale_delta = 0i32;
    if clean.contains("小一点") || clean.contains("缩小") || clean.contains("紧凑") {
        scale_delta = -10;
    } else if clean.contains("大一点") || clean.contains("放大") {
        scale_delta = 10;
    }

    if style_opt.is_none() && accent_opt.is_none() && scale_delta == 0 {
        return None;
    }
    let mut parts = Vec::new();
    if !style_cn.is_empty() {
        parts.push(format!("样式已切为「{}」", style_cn));
    }
    if !accent_cn.is_empty() {
        parts.push(format!("配色已换为「{}」", accent_cn));
    }
    if scale_delta < 0 {
        parts.push("尺寸已调小一档".into());
    } else if scale_delta > 0 {
        parts.push("尺寸已放大一档".into());
    }
    Some((style_opt, accent_opt, scale_delta, None, format!("语音中控{}，立刻生效！", parts.join("，"))))
}

/// Returns true ONLY when the user is explicitly asking about Antigravity / turrets / CLI / coding tasks.
/// Prevents coding-tool session state from leaking into everyday chat & causing off-topic replies!
pub fn mentions_coding_or_turret_context(user_input: &str) -> bool {
    let low = user_input.trim().to_ascii_lowercase();
    [
        "反重力", "antigravity", "炮塔", "战况", "session", "会话", "cli", "agy",
        "任务进度", "正在执行", "正在跑", "做到哪", "写代码", "改代码", "改装", "编译", "部署", "单测", "脚本",
    ]
    .iter()
    .any(|k| low.contains(k))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfDevRecord {
    pub id: String,
    pub prompt: String,
    pub summary: String,
    pub ok: bool,
    pub finished_at: u64,
}

pub fn read_self_dev_session_id(data_dir: &Path) -> Option<String> {
    fs::read_to_string(data_dir.join("self_dev_session.txt"))
        .ok()
        .map(|s| s.trim_start_matches('\u{FEFF}').trim().to_string())
        .filter(|s| s.len() >= 16 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

pub fn load_self_dev_history(data_dir: &Path) -> Vec<SelfDevRecord> {
    fs::read_to_string(data_dir.join("self_dev_history.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn append_self_dev_history(data_dir: &Path, rec: SelfDevRecord) {
    let mut list = load_self_dev_history(data_dir);
    list.insert(0, rec);
    list.truncate(24);
    let _ = fs::create_dir_all(data_dir);
    if let Ok(raw) = serde_json::to_string_pretty(&list) {
        let _ = fs::write(data_dir.join("self_dev_history.json"), raw);
    }
}

static LIVE_TURRETS_CACHE: std::sync::OnceLock<std::sync::RwLock<Vec<TurretTelemetry>>> =
    std::sync::OnceLock::new();

pub fn update_cached_live_turrets(turrets: &[TurretTelemetry]) {
    let lock = LIVE_TURRETS_CACHE.get_or_init(|| std::sync::RwLock::new(Vec::new()));
    if let Ok(mut g) = lock.write() {
        *g = turrets.to_vec();
    }
}

/// Instant <0.05ms read of the background-maintained Antigravity turret snapshot (never blocks to scan on the spot!).
pub fn get_cached_live_turrets(data_dir: &Path) -> Vec<TurretTelemetry> {
    let lock = LIVE_TURRETS_CACHE.get_or_init(|| std::sync::RwLock::new(Vec::new()));
    if let Ok(g) = lock.read() {
        if !g.is_empty() {
            return g.clone();
        }
    }
    let fresh = inspect_live_turrets(data_dir);
    update_cached_live_turrets(&fresh);
    fresh
}

/// 0ms Voice Broadcast Mute / Gaming Quiet-Mode Router:
/// Instantly silences TTS voice broadcasts while keeping Top-Right HUD visual feedback active.
pub fn extract_tts_mute_command(
    clean: &str,
) -> Option<(Option<bool>, Option<bool>, String, String)> {
    // Auto-mute in game setting
    if clean.contains("游戏") && (clean.contains("静音") || clean.contains("播报") || clean.contains("别说话")) {
        if clean.contains("关闭游戏自动静音") || clean.contains("取消游戏静音") || clean.contains("游戏里也要播报") {
            return Some((None, Some(false), "已关闭打游戏自动静音播报。".into(), "关闭游戏自动静音播报".into()));
        }
        if clean.contains("开启游戏自动静音") || clean.contains("打游戏别说话") || clean.contains("打游戏关闭播报") || clean.contains("打游戏静音播报") {
            return Some((Some(false), Some(true), "打游戏静默模式已开启，仅右上角展示。".into(), "开启游戏静默播报模式".into()));
        }
    }

    // Immediate mute TTS (keeps Top-Right HUD visible!)
    let wants_mute = clean.contains("关闭播报")
        || clean.contains("关掉播报")
        || clean.contains("关闭语音播报")
        || clean.contains("静音播报")
        || clean.contains("不要播报")
        || clean.contains("别播报")
        || clean.contains("别说话")
        || clean.contains("别出声")
        || clean.contains("安静模式")
        || clean.contains("静默模式")
        || clean.contains("只看右上角")
        || clean.contains("只显示右上角")
        || clean.contains("只显示文字")
        || clean.contains("播报静音");
    if wants_mute {
        return Some((
            Some(false),
            None,
            "已关闭语音播报，仅右上角静默展示。".into(),
            "静音播报 · 仅右上角展示".into(),
        ));
    }

    let wants_unmute = clean.contains("开启播报")
        || clean.contains("打开播报")
        || clean.contains("恢复播报")
        || clean.contains("开启语音播报")
        || clean.contains("解除静音播报")
        || clean.contains("取消静音播报")
        || clean.contains("退出安静模式")
        || clean.contains("退出静默模式")
        || clean.contains("可以说话了")
        || clean.contains("恢复说话");
    if wants_unmute {
        return Some((
            Some(true),
            None,
            "语音播报已恢复，随时为您语音汇报！".into(),
            "恢复语音播报".into(),
        ));
    }
    None
}

/// 0ms One-Shot Dedicated Self-Dev Voice Router:
/// Routes voice requests about modifying/upgrading ImmersiveDeck itself directly to the dedicated
/// persistent Self-Dev CLI session (`self_dev_session.txt`) without confirmation!
pub fn extract_self_dev_modify_prompt(clean: &str) -> Option<String> {
    let explicit_prefixes = [
        "专属会话", "改装会话", "自我进化", "主舱改装", "后台改一下", "后台修改",
        "让专属会话", "叫专属会话", "帮我修改这套功能", "修改这套功能", "帮我改这套功能",
    ];
    for p in explicit_prefixes {
        if let Some(rest) = clean.strip_prefix(p) {
            let trimmed = rest.trim_matches(|c: char| " \t：:，,。".contains(c)).trim();
            return Some(if trimmed.is_empty() { clean.to_string() } else { trimmed.to_string() });
        }
    }
    let has_dev_verb = clean.contains("帮我改")
        || clean.contains("帮我修改")
        || clean.contains("帮我优化")
        || clean.contains("帮我修复")
        || clean.contains("帮我加个")
        || clean.contains("帮我加一个")
        || clean.contains("给我加个")
        || clean.contains("给我加一个")
        || clean.contains("新增一个功能")
        || clean.contains("加个功能")
        || clean.contains("修一下")
        || clean.contains("改一下代码")
        || clean.contains("改一下功能");
    let has_deck_target = clean.contains("主舱")
        || clean.contains("这套功能")
        || clean.contains("这个功能")
        || clean.contains("这个软件")
        || clean.contains("功能")
        || clean.contains("浮窗")
        || clean.contains("悬浮")
        || clean.contains("弹幕")
        || clean.contains("中控")
        || clean.contains("中枢")
        || clean.contains("赛博斯")
        || clean.contains("卡片")
        || clean.contains("歌词")
        || clean.contains("界面")
        || clean.contains("代码")
        || clean.contains("日历")
        || clean.contains("万年历")
        || clean.contains("生日")
        || clean.contains("纪念日")
        || clean.contains("剪贴板")
        || clean.contains("无痕")
        || clean.contains("桌面")
        || clean.contains("任务栏")
        || clean.contains("侧边");
    if has_dev_verb && has_deck_target && clean.chars().count() >= 7 {
        return Some(clean.to_string());
    }
    None
}

/// 0ms Voice Dismiss detector: immediately recognizes "退下吧赛博斯", "没事，退出吧", "退下", "下去吧", "没事了", "关闭语音", etc.
pub fn is_voice_dismiss_command(clean: &str, assistant_name: &str) -> bool {
    // Do NOT hijack explicit app-closing commands like "退出微信", "关闭浏览器", "关闭闹钟"
    let mentions_other_target = clean.contains("闹钟")
        || clean.contains("微信")
        || clean.contains("音乐")
        || clean.contains("浏览器")
        || clean.contains("游戏")
        || clean.contains("悬浮")
        || clean.contains("播报")
        || clean.contains("电脑")
        || clean.contains("窗口");
    if mentions_other_target {
        return false;
    }
    let mut s = clean
        .trim()
        .to_ascii_lowercase()
        .replace(' ', "")
        .replace("赛博斯", "")
        .replace("赛博士", "")
        .replace("塞博斯", "")
        .replace("cyberus", "");
    let aname = assistant_name.trim().to_ascii_lowercase();
    if !aname.is_empty() {
        s = s.replace(&aname, "");
    }
    let s: String = s
        .chars()
        .filter(|c| !" \t，。！？、,.!?~～…吧呀啊咯啦呢嘛了哈喔哦".contains(*c))
        .collect();
    if s.is_empty() || s.chars().count() > 14 {
        return false;
    }
    matches!(
        s.as_str(),
        "退下" | "下去" | "退" | "退出" | "退散" | "消散" | "消失" | "滚" | "走"
            | "行" | "没事" | "没啥事" | "不用" | "不需要" | "算" | "取消"
            | "关闭语音" | "关掉语音" | "收起语音" | "退出语音" | "隐藏语音" | "关掉" | "关闭"
            | "拜拜" | "再见" | "散" | "撤" | "撤退" | "休息" | "休眠" | "待命"
            | "先这样" | "就这样"
    ) || s.contains("没事")
        || s.contains("没啥事")
        || s.contains("退下")
        || s.contains("不用了")
        || s.contains("算了")
        || s.contains("先这样")
        || s.contains("就这样")
        || s.contains("散了")
        || s.starts_with("下去")
        || s.ends_with("退出")
        || s.ends_with("退下")
        || s.ends_with("关掉")
}

/// 0ms Voice Font Size controller for Voice Control Center & Top-Right Task HUD.
/// Examples: "字体小一点", "字太大了小一点", "任务字体调到10", "语音字体大一点", "恢复默认字体".
pub fn extract_font_size_command(
    clean: &str,
) -> Option<(&'static str, i32, Option<i32>, bool, String)> {
    let mentions_font = clean.contains("字体") || clean.contains("字号") || clean.contains("字太") || clean.contains("字小") || clean.contains("字大");
    if !mentions_font {
        return None;
    }
    let target = if clean.contains("任务") || clean.contains("悬浮") || clean.contains("弹幕") || clean.contains("右上角") {
        "hud"
    } else if clean.contains("语音") || clean.contains("中控") || clean.contains("字幕") {
        "voice"
    } else {
        "both"
    };
    let target_cn = match target {
        "hud" => "悬浮任务",
        "voice" => "语音中控",
        _ => "语音与悬浮任务",
    };

    if clean.contains("恢复") || clean.contains("默认") || clean.contains("重置") {
        return Some((target, 0, None, true, format!("{}字体已恢复默认舒适大小！", target_cn)));
    }
    if let Some(n) = extract_first_int(clean) {
        if (9..=24).contains(&n) {
            return Some((target, 0, Some(n as i32), false, format!("{}字体已设为 {}px！", target_cn, n)));
        }
    }
    let smaller = clean.contains("小") || clean.contains("缩") || clean.contains("太大") || clean.contains("减");
    let bigger = clean.contains("大一点") || clean.contains("调大") || clean.contains("放大") || clean.contains("太小") || clean.contains("加");
    if smaller && !bigger {
        return Some((target, -2, None, false, format!("{}字体已经调小一档，清爽多啦！", target_cn)));
    }
    if bigger {
        return Some((target, 2, None, false, format!("{}字体已经调大一档，更清楚啦！", target_cn)));
    }
    None
}

/// Uses DeepSeek to craft a crisp, stylish 1-sentence contextual whisper for hovering over the Cyberus Orb,
/// grounded in current time of day + active turret task + playing music.
pub fn fetch_orb_ai_whisper(
    api_base_url: &str,
    api_key: &str,
    model: &str,
    assistant_name: &str,
    user_title: &str,
    active_task: &str,
    music_info: &str,
) -> Option<String> {
    let (h, m, _) = current_local_hms();
    let period = match h {
        0..=5 => "凌晨深夜",
        6..=8 => "清晨",
        9..=11 => "上午",
        12..=13 => "午间",
        14..=17 => "下午",
        18..=21 => "傍晚夜晚",
        _ => "深夜",
    };
    let fallback = if !active_task.trim().is_empty() {
        format!(
            "{:02}:{:02} {} · {}正为你盯紧「{}」，点我随时下令~",
            h,
            m,
            period,
            assistant_name,
            active_task.chars().take(18).collect::<String>()
        )
    } else if !music_info.trim().is_empty() {
        format!(
            "{:02}:{:02} {} · 伴着{}，{}一直在旁待命，随时喊我~",
            h, m, period, music_info, assistant_name
        )
    } else {
        format!(
            "{:02}:{:02} {} · {}满电值守中，{}有事直接开口~",
            h, m, period, assistant_name, user_title
        )
    };

    if api_key.trim().is_empty() || api_base_url.trim().is_empty() {
        return Some(fallback);
    }
    let endpoint = format!("{}/chat/completions", api_base_url.trim_end_matches('/'));
    let prompt = format!(
        "你是用户的桌面赛博智能副官「{}」，称呼用户「{}」。现在本地时间是 {:02}:{:02}（{}）。\
        当前正在执行的任务：{}。当前播放音乐：{}。\
        请生成一句用户鼠标悬停到你悬浮球上时看到的极短高质感提示语（严格 14~28 个中文字，融合当下时间氛围与当前任务/音乐状态，带一点酷感或暖心陪伴感，禁止带引号、禁止列操作说明）。",
        assistant_name,
        user_title,
        h,
        m,
        period,
        if active_task.trim().is_empty() { "暂无，处于轻松待命状态" } else { active_task.trim() },
        if music_info.trim().is_empty() { "无" } else { music_info.trim() }
    );
    let payload = json!({
        "model": model,
        "temperature": 0.75,
        "messages": [
            { "role": "user", "content": prompt }
        ]
    });
    let Ok(body) = serde_json::to_string(&payload) else {
        return Some(fallback);
    };
    let Ok(resp) = winhttp_post_json(&endpoint, api_key, &body) else {
        return Some(fallback);
    };
    let Ok(v) = serde_json::from_str::<Value>(&resp) else {
        return Some(fallback);
    };
    let raw = v
        .pointer("/choices/0/message/content")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .trim_matches(|c: char| "\"'“”「」\n\r ".contains(c));
    if raw.is_empty() {
        Some(fallback)
    } else {
        Some(raw.chars().take(42).collect())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicFilterScope {
    pub artist: Option<String>,
    pub language: Option<String>,
    pub style: Option<String>,
    pub hot: bool,
    pub favorites_only: bool,
}

impl MusicFilterScope {
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if self.hot {
            parts.push("最近热门".to_string());
        }
        if self.favorites_only {
            parts.push("我喜欢/收藏".to_string());
        }
        if let Some(ref a) = self.artist {
            parts.push(a.clone());
        }
        if let Some(ref l) = self.language {
            parts.push(l.clone());
        }
        if let Some(ref s) = self.style {
            parts.push(s.clone());
        }
        if parts.is_empty() {
            "精选歌单".to_string()
        } else {
            parts.join(" · ")
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedSong {
    pub id: String,
    pub name: String,
    pub singer: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub added_at: u64,
}

#[derive(Debug, Clone, Default)]
pub struct LockedMusicQueue {
    pub active: bool,
    pub scope_desc: String,
    pub songs: Vec<QueuedSong>,
    pub current_idx: usize,
}

static ACTIVE_MUSIC_QUEUE: std::sync::OnceLock<std::sync::Mutex<LockedMusicQueue>> =
    std::sync::OnceLock::new();

pub fn is_music_scope_clear_command(clean: &str) -> bool {
    clean.contains("随机播放")
        || clean.contains("随便放")
        || clean.contains("清空歌单")
        || clean.contains("清除歌单")
        || clean.contains("取消范围")
        || clean.contains("解除锁定")
        || clean.contains("取消锁定")
        || clean.contains("不限范围")
        || clean.contains("恢复随机")
}

pub fn is_favorite_song_command(clean: &str) -> bool {
    (clean.contains("收藏") || clean.contains("喜欢"))
        && (clean.contains("这首") || clean.contains("当前这首") || clean.contains("加入我喜欢") || clean.contains("加进收藏"))
        && !clean.contains("里面")
        && !clean.contains("听")
}

/// Parses natural composable Chinese music scope queries:
/// - "我今天只想听张惠妹的" -> artist="张惠妹"
/// - "想去听点喜欢里面的韩语" -> favorites_only=true, language="韩语"
/// - "听点爵士/摇滚/民谣/说唱/纯音乐" -> style=...
/// - "听一下最近热门" -> hot=true
/// - "热门里面，我收藏过的" -> hot=true, favorites_only=true
pub fn parse_music_scope_request(clean: &str) -> Option<MusicFilterScope> {
    if clean.contains("视频") || clean.contains("录像") || clean.contains("抖音") || clean.contains("b站") || clean.contains("B站") {
        return None;
    }
    let mentions_listen = clean.contains("听")
        || clean.contains("放点")
        || clean.contains("切到")
        || clean.contains("切换")
        || clean.contains("热门")
        || clean.contains("收藏")
        || clean.contains("喜欢里面")
        || clean.contains("风格");
    if !mentions_listen {
        return None;
    }

    let mut scope = MusicFilterScope::default();
    scope.hot = clean.contains("热门") || clean.contains("热歌") || clean.contains("新歌榜") || clean.contains("排行榜") || clean.contains("最火");
    scope.favorites_only = clean.contains("喜欢里") || clean.contains("我喜欢") || clean.contains("收藏过") || clean.contains("收藏里") || clean.contains("我收藏");

    for (kw, norm) in [
        ("韩语", "韩语"), ("韩文", "韩语"), ("韩国", "韩语"), ("kpop", "韩语"),
        ("日语", "日语"), ("日文", "日语"), ("日本", "日语"), ("动漫", "日语"),
        ("粤语", "粤语"), ("广东话", "粤语"), ("港乐", "粤语"),
        ("英语", "英语"), ("英文", "英语"), ("欧美", "英语"),
        ("华语", "国语"), ("国语", "国语"), ("中文歌", "国语"),
    ] {
        if clean.to_ascii_lowercase().contains(kw) {
            scope.language = Some(norm.to_string());
            break;
        }
    }

    for (kw, norm) in [
        ("摇滚", "摇滚"), ("民谣", "民谣"), ("说唱", "说唱"), ("嘻哈", "说唱"), ("rap", "说唱"),
        ("爵士", "爵士"), ("古风", "古风"), ("电音", "电音"), ("电子", "电音"),
        ("纯音乐", "纯音乐"), ("轻音乐", "轻音乐"), ("钢琴", "纯音乐"),
        ("伤感", "伤感"), ("emo", "伤感"), ("治愈", "治愈"), ("抒情", "抒情"),
        ("流行", "流行"), ("燃", "热血"), ("运动", "运动"), ("健身", "运动"),
        ("深夜", "深夜"), ("助眠", "助眠"), ("r&b", "R&B"), ("蓝调", "R&B"),
    ] {
        if clean.to_ascii_lowercase().contains(kw) {
            scope.style = Some(norm.to_string());
            break;
        }
    }

    // Artist-only lock: "我今天只想听张惠妹的", "只想听周杰伦的歌", "只听林俊杰"
    for pat in ["只想听", "只听", "专门听", "全是", "只放"] {
        if let Some(idx) = clean.find(pat) {
            let after = clean[idx + pat.len()..].trim();
            let cand = after
                .trim_end_matches(|c: char| " \t的歌歌曲曲子吧呀啊啦呢嘛，。！".contains(c))
                .trim();
            let is_non_artist = cand.is_empty()
                || cand.chars().count() > 10
                || scope.language.as_deref().map(|l| cand.contains(l)).unwrap_or(false)
                || scope.style.as_deref().map(|s| cand.contains(s)).unwrap_or(false)
                || cand.contains("热门")
                || cand.contains("收藏")
                || cand.contains("喜欢");
            if !is_non_artist {
                scope.artist = Some(cand.to_string());
                break;
            }
        }
    }

    if scope.artist.is_none()
        && scope.language.is_none()
        && scope.style.is_none()
        && !scope.hot
        && !scope.favorites_only
    {
        return None;
    }
    Some(scope)
}

pub fn load_favorite_songs(data_dir: &Path) -> Vec<QueuedSong> {
    fs::read_to_string(data_dir.join("favorite_songs.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_favorite_songs(data_dir: &Path, songs: &[QueuedSong]) {
    let _ = fs::create_dir_all(data_dir);
    if let Ok(raw) = serde_json::to_string_pretty(songs) {
        let _ = fs::write(data_dir.join("favorite_songs.json"), raw);
    }
}

fn infer_song_language(name: &str, singer: &str) -> String {
    let all = format!("{} {}", name, singer);
    if all.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c)) {
        return "韩语".into();
    }
    if all.chars().any(|c| ('\u{3040}'..='\u{30FF}').contains(&c)) {
        return "日语".into();
    }
    let has_cjk = all.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
    if !has_cjk && all.chars().any(|c| c.is_ascii_alphabetic()) {
        return "英语".into();
    }
    "国语".into()
}

pub fn add_favorite_song(data_dir: &Path, id: String, name: String, singer: String) {
    let clean_name = name.trim().to_string();
    if clean_name.is_empty() {
        return;
    }
    let mut favs = load_favorite_songs(data_dir);
    let exists = favs.iter().any(|f| {
        (!id.is_empty() && f.id == id)
            || (f.name.eq_ignore_ascii_case(&clean_name) && f.singer.eq_ignore_ascii_case(singer.trim()))
    });
    if !exists {
        let lang = infer_song_language(&clean_name, &singer);
        let ts = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        favs.insert(
            0,
            QueuedSong {
                id,
                name: clean_name,
                singer: singer.trim().to_string(),
                language: lang,
                added_at: ts,
            },
        );
        favs.truncate(300);
        save_favorite_songs(data_dir, &favs);
    }
}

fn parse_qqmusic_search_songs(raw_json: &str) -> Vec<QueuedSong> {
    let Ok(v) = serde_json::from_str::<Value>(raw_json) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    // Format A: client_search_cp -> /data/song/list
    if let Some(arr) = v.pointer("/data/song/list").and_then(|x| x.as_array()) {
        for item in arr {
            let id = item
                .get("songid")
                .and_then(|x| x.as_u64().map(|n| n.to_string()).or_else(|| x.as_str().map(|s| s.to_string())))
                .unwrap_or_default();
            let name = item.get("songname").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            let singer = item
                .get("singer")
                .and_then(|x| x.as_array())
                .and_then(|a| a.first())
                .and_then(|s| s.get("name"))
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) && !name.is_empty() {
                let lang = infer_song_language(&name, &singer);
                out.push(QueuedSong { id, name, singer, language: lang, added_at: 0 });
            }
        }
    }
    // Format B: toplist -> /songlist
    if out.is_empty() {
        if let Some(arr) = v.get("songlist").and_then(|x| x.as_array()) {
            for item in arr {
                let Some(d) = item.get("data") else { continue };
                let id = d
                    .get("songid")
                    .and_then(|x| x.as_u64().map(|n| n.to_string()).or_else(|| x.as_str().map(|s| s.to_string())))
                    .unwrap_or_default();
                let name = d.get("songname").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                let singer = d
                    .get("singer")
                    .and_then(|x| x.as_array())
                    .and_then(|a| a.first())
                    .and_then(|s| s.get("name"))
                    .and_then(|n| n.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) && !name.is_empty() {
                    let lang = infer_song_language(&name, &singer);
                    out.push(QueuedSong { id, name, singer, language: lang, added_at: 0 });
                }
            }
        }
    }
    // Format C: smartbox_new -> /data/song/itemlist
    if out.is_empty() {
        if let Some(arr) = v.pointer("/data/song/itemlist").and_then(|x| x.as_array()) {
            for item in arr {
                let id = item
                    .get("id")
                    .and_then(|x| x.as_str().map(|s| s.to_string()).or_else(|| x.as_u64().map(|n| n.to_string())))
                    .unwrap_or_default();
                let name = item.get("name").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                let singer = item.get("singer").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) && !name.is_empty() {
                    let lang = infer_song_language(&name, &singer);
                    out.push(QueuedSong { id, name, singer, language: lang, added_at: 0 });
                }
            }
        }
    }
    out
}

/// Sends a full batch of up to 25 songs directly into QQ Music's playback queue in one headless call
/// (`QQMusic.exe /playbysongid cmd_count==N&&id_0==...&&songtype_0==0...`), preventing 1~3 song queue loops!
pub fn play_qqmusic_by_song_ids(song_ids: &[String]) -> Result<(), String> {
    let mut clean: Vec<&str> = Vec::new();
    for id in song_ids {
        let s = id.trim();
        if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) && !clean.contains(&s) {
            clean.push(s);
            if clean.len() >= 25 {
                break;
            }
        }
    }
    if clean.is_empty() {
        return Err("歌曲 ID 无效".into());
    }
    let Some(qq_exe) = find_qqmusic_exe() else {
        return Err("未在本机找到 QQMusic.exe".into());
    };
    let mut parts = vec![format!("cmd_count=={}", clean.len())];
    for (idx, sid) in clean.iter().enumerate() {
        parts.push(format!("id_{}=={}", idx, sid));
        parts.push(format!("songtype_{}==0", idx));
    }
    let param = parts.join("&&");
    Command::new(&qq_exe)
        .arg("/playbysongid")
        .arg(&param)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("拉起 QQ 音乐失败: {}", e))?;
    Ok(())
}

pub fn play_qqmusic_by_song_id(song_id: &str) -> Result<(), String> {
    play_qqmusic_by_song_ids(&[song_id.to_string()])
}

/// Builds a strictly locked multi-song queue matching the user's composable scope (artist/language/style/hot/favorites),
/// starts playing track #1 immediately, and returns `(matched_count, first_song_label, scope_desc)`.
pub fn activate_music_scope(
    data_dir: &Path,
    scope: &MusicFilterScope,
) -> Result<(usize, String, String), String> {
    let mut candidates: Vec<QueuedSong> = Vec::new();
    let favs = load_favorite_songs(data_dir);

    // 1. Fetch QQ Music Hot Toplist if `hot` requested
    if scope.hot {
        let top_url = "https://c.y.qq.com/v8/fcg-bin/fcg_v8_toplist_cp.fcg?topid=26&format=json&song_num=40";
        if let Ok(raw) = winhttp_get_text(top_url, "https://y.qq.com/") {
            candidates.extend(parse_qqmusic_search_songs(&raw));
        }
    }

    // 2. Fetch QQ Music search results for artist / language / style combination
    let mut query_terms: Vec<String> = Vec::new();
    if let Some(ref a) = scope.artist {
        query_terms.push(a.clone());
    }
    if let Some(ref l) = scope.language {
        query_terms.push(l.clone());
    }
    if let Some(ref s) = scope.style {
        query_terms.push(s.clone());
    }
    if query_terms.is_empty() && !scope.hot && !scope.favorites_only {
        query_terms.push("热门".into());
    }
    if !query_terms.is_empty() {
        let q = query_terms.join(" ");
        let search_url = format!(
            "https://c.y.qq.com/soso/fcgi-bin/client_search_cp?p=1&n=24&w={}&format=json",
            percent_encode_utf8(&q)
        );
        if let Ok(raw) = winhttp_get_text(&search_url, "https://y.qq.com/") {
            let mut found = parse_qqmusic_search_songs(&raw);
            if found.is_empty() {
                let sb_url = format!(
                    "https://c.y.qq.com/splcloud/fcgi-bin/smartbox_new.fcg?is_xml=0&key={}",
                    percent_encode_utf8(&q)
                );
                if let Ok(sb_raw) = winhttp_get_text(&sb_url, "https://y.qq.com/") {
                    found = parse_qqmusic_search_songs(&sb_raw);
                }
            }
            if candidates.is_empty() {
                candidates = found;
            } else {
                candidates.extend(found);
            }
        }
    }

    // 3. Apply strict artist filter if artist specified
    if let Some(ref artist) = scope.artist {
        let low_a = artist.to_ascii_lowercase();
        let filtered: Vec<QueuedSong> = candidates
            .iter()
            .filter(|s| s.singer.to_ascii_lowercase().contains(&low_a) || s.name.to_ascii_lowercase().contains(&low_a))
            .cloned()
            .collect();
        if !filtered.is_empty() {
            candidates = filtered;
        }
    }

    // 4. Intersect or source from user's Favorites when `favorites_only` requested!
    if scope.favorites_only {
        let mut fav_matched: Vec<QueuedSong> = Vec::new();
        for f in &favs {
            let ok_artist = scope
                .artist
                .as_ref()
                .map(|a| f.singer.to_ascii_lowercase().contains(&a.to_ascii_lowercase()))
                .unwrap_or(true);
            let ok_lang = scope
                .language
                .as_ref()
                .map(|l| f.language == *l)
                .unwrap_or(true);
            let ok_hot = !scope.hot
                || candidates.iter().any(|c| {
                    (!f.id.is_empty() && c.id == f.id)
                        || c.name.eq_ignore_ascii_case(&f.name)
                });
            if ok_artist && ok_lang && ok_hot {
                // Resolve missing song_id lazily via smartbox if needed
                if !f.id.is_empty() {
                    fav_matched.push(f.clone());
                } else if let Ok(raw) = winhttp_get_text(
                    &format!("https://c.y.qq.com/splcloud/fcgi-bin/smartbox_new.fcg?is_xml=0&key={}", percent_encode_utf8(&format!("{} {}", f.singer, f.name))),
                    "https://y.qq.com/",
                ) {
                    if let Some((sid, sname, ssinger)) = parse_qqmusic_smartbox_song(&raw) {
                        fav_matched.push(QueuedSong {
                            id: sid,
                            name: sname,
                            singer: ssinger,
                            language: f.language.clone(),
                            added_at: f.added_at,
                        });
                    }
                }
            }
        }
        if !fav_matched.is_empty() {
            candidates = fav_matched;
        } else if candidates.is_empty() && !favs.is_empty() {
            // Fall back to user's broader favorites if strict intersection was empty
            candidates = favs.into_iter().filter(|f| !f.id.is_empty()).collect();
        }
    }

    // Deduplicate by song id AND normalized title
    let mut seen_ids = std::collections::HashSet::new();
    let mut seen_titles = std::collections::HashSet::new();
    candidates.retain(|s| {
        if s.id.is_empty() {
            return false;
        }
        let tk = normalize_song_title_key(&s.name);
        seen_ids.insert(s.id.clone()) && (tk.is_empty() || seen_titles.insert(tk))
    });

    if candidates.is_empty() {
        return Err(format!("暂时没在曲库里筛到符合「{}」的歌曲", scope.describe()));
    }

    // No-Repeat-Today: exclude songs already played today (keep full list only if 100% of this scope was already played today)
    let unplayed: Vec<QueuedSong> = candidates
        .iter()
        .filter(|s| !was_song_played_today(&s.id, &s.name))
        .cloned()
        .collect();
    if !unplayed.is_empty() {
        candidates = unplayed;
    }

    // Shuffle within scope so each session feels fresh
    if candidates.len() > 2 {
        let mut seed = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64 ^ d.as_secs())
            .unwrap_or(2026);
        for i in (1..candidates.len()).rev() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let j = (seed as usize) % (i + 1);
            candidates.swap(i, j);
        }
    }

    let first = candidates[0].clone();
    grant_explicit_music_replay(Some(&first.name), 12);
    let batch_ids: Vec<String> = candidates.iter().take(25).map(|s| s.id.clone()).collect();
    play_qqmusic_by_song_ids(&batch_ids)?;
    let count = candidates.len();
    let desc = scope.describe();
    let lock = ACTIVE_MUSIC_QUEUE.get_or_init(|| std::sync::Mutex::new(LockedMusicQueue::default()));
    if let Ok(mut q) = lock.lock() {
        q.active = true;
        q.scope_desc = desc.clone();
        q.songs = candidates;
        q.current_idx = 0;
    }
    let first_lbl = if first.singer.is_empty() {
        format!("《{}》", first.name)
    } else {
        format!("《{}》- {}", first.name, first.singer)
    };
    Ok((count, first_lbl, desc))
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PlayedTodayDisk {
    date: String,
    #[serde(default)]
    ids: Vec<String>,
    #[serde(default)]
    titles: Vec<String>,
}

#[derive(Debug, Default)]
struct PlayedTodayState {
    data_dir: Option<PathBuf>,
    date: String,
    ids: std::collections::HashSet<String>,
    titles: std::collections::HashSet<String>,
    explicit_allow_until_secs: u64,
    explicit_allow_title: Option<String>,
}

static PLAYED_TODAY_STATE: OnceLock<Mutex<PlayedTodayState>> = OnceLock::new();

pub fn current_local_date_key() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    unsafe {
        let st = GetLocalTime();
        format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
    }
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Normalizes a song title for daily deduplication so studio/live/remaster variants
/// (e.g. "三天三夜 (Live)" vs "《三天三夜》") map to the same canonical key.
pub fn normalize_song_title_key(title: &str) -> String {
    let raw = title.trim();
    if raw.is_empty() {
        return String::new();
    }
    let mut base = String::with_capacity(raw.len());
    let mut depth = 0usize;
    for ch in raw.chars() {
        match ch {
            '(' | '（' | '[' | '【' => {
                depth += 1;
            }
            ')' | '）' | ']' | '】' => {
                depth = depth.saturating_sub(1);
            }
            _ if depth == 0 => base.push(ch),
            _ => {}
        }
    }
    let src = if base.trim().is_empty() { raw } else { base.as_str() };
    src.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '《' | '》' | '-' | '_' | '·' | '\'' | '’' | '"' | '“' | '”'))
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn save_played_today_locked(st: &PlayedTodayState) {
    let Some(ref dir) = st.data_dir else {
        return;
    };
    let _ = fs::create_dir_all(dir);
    let disk = PlayedTodayDisk {
        date: st.date.clone(),
        ids: st.ids.iter().cloned().collect(),
        titles: st.titles.iter().cloned().collect(),
    };
    if let Ok(raw) = serde_json::to_string_pretty(&disk) {
        let _ = fs::write(dir.join("played_today.json"), raw);
    }
}

fn ensure_played_today_date_locked(st: &mut PlayedTodayState, today: &str) {
    if st.date != today {
        st.date = today.to_string();
        st.ids.clear();
        st.titles.clear();
        save_played_today_locked(st);
    }
}

/// Initializes persistent daily played-song tracking (`%LOCALAPPDATA%\ImmersiveDeck\played_today.json`).
/// Automatically resets at midnight whenever the local date changes.
pub fn init_played_today_store(data_dir: &Path) {
    let today = current_local_date_key();
    let lock = PLAYED_TODAY_STATE.get_or_init(|| Mutex::new(PlayedTodayState::default()));
    let Ok(mut st) = lock.lock() else { return };
    st.data_dir = Some(data_dir.to_path_buf());
    st.date = today.clone();
    st.ids.clear();
    st.titles.clear();
    if let Ok(raw) = fs::read_to_string(data_dir.join("played_today.json")) {
        if let Ok(disk) = serde_json::from_str::<PlayedTodayDisk>(&raw) {
            if disk.date == today {
                for id in disk.ids {
                    if !id.is_empty() {
                        st.ids.insert(id);
                    }
                }
                for t in disk.titles {
                    if !t.is_empty() && t != "immersivedeck" {
                        st.titles.insert(t);
                    }
                }
            } else {
                save_played_today_locked(&st);
            }
        }
    }
}

pub fn mark_song_played_today(song_id: &str, title: &str) {
    let today = current_local_date_key();
    let lock = PLAYED_TODAY_STATE.get_or_init(|| Mutex::new(PlayedTodayState::default()));
    let Ok(mut st) = lock.lock() else { return };
    ensure_played_today_date_locked(&mut st, &today);
    let mut changed = false;
    let sid = song_id.trim();
    if !sid.is_empty() && sid.chars().all(|c| c.is_ascii_digit()) {
        changed |= st.ids.insert(sid.to_string());
    }
    let tk = normalize_song_title_key(title);
    if !tk.is_empty() && tk != "immersivedeck" {
        changed |= st.titles.insert(tk);
    }
    if changed {
        save_played_today_locked(&st);
    }
}

pub fn was_song_played_today(song_id: &str, title: &str) -> bool {
    let today = current_local_date_key();
    let lock = PLAYED_TODAY_STATE.get_or_init(|| Mutex::new(PlayedTodayState::default()));
    let Ok(mut st) = lock.lock() else { return false };
    ensure_played_today_date_locked(&mut st, &today);
    let sid = song_id.trim();
    if !sid.is_empty() && st.ids.contains(sid) {
        return true;
    }
    let tk = normalize_song_title_key(title);
    !tk.is_empty() && st.titles.contains(&tk)
}

/// Grants a temporary bypass window so a song explicitly requested by the user
/// (e.g. "播放《三天三夜》", "上一首", "重头播放") is NEVER auto-skipped by the daily deduplicator.
pub fn grant_explicit_music_replay(title: Option<&str>, window_secs: u64) {
    let lock = PLAYED_TODAY_STATE.get_or_init(|| Mutex::new(PlayedTodayState::default()));
    let Ok(mut st) = lock.lock() else { return };
    st.explicit_allow_until_secs = now_unix_secs().saturating_add(window_secs.max(3));
    st.explicit_allow_title = title
        .map(normalize_song_title_key)
        .filter(|s| !s.is_empty());
}

pub fn is_explicit_music_replay_allowed(title: &str) -> bool {
    let lock = PLAYED_TODAY_STATE.get_or_init(|| Mutex::new(PlayedTodayState::default()));
    let Ok(st) = lock.lock() else { return false };
    if now_unix_secs() > st.explicit_allow_until_secs {
        return false;
    }
    match st.explicit_allow_title {
        None => true,
        Some(ref allowed) => {
            let tk = normalize_song_title_key(title);
            !tk.is_empty() && (tk == *allowed || tk.contains(allowed.as_str()) || allowed.contains(tk.as_str()))
        }
    }
}

static HOT_CHART_CACHE: OnceLock<Mutex<(u64, Vec<QueuedSong>)>> = OnceLock::new();

fn fetch_multi_chart_pool() -> Vec<QueuedSong> {
    let now = now_unix_secs();
    let cache = HOT_CHART_CACHE.get_or_init(|| Mutex::new((0, Vec::new())));
    let mut songs: Vec<QueuedSong> = cache
        .lock()
        .ok()
        .and_then(|g| if now.saturating_sub(g.0) < 1800 && !g.1.is_empty() { Some(g.1.clone()) } else { None })
        .unwrap_or_default();
    if songs.is_empty() {
        // Pull across 4 major QQ Music charts (~220+ unique tracks) + local favorites so daily random never runs dry!
        const CHARTS: &[(u32, usize)] = &[(26, 80), (4, 60), (27, 60), (62, 60)];
        let mut seen_ids = std::collections::HashSet::new();
        let mut seen_titles = std::collections::HashSet::new();
        for &(topid, num) in CHARTS {
            let top_url = format!(
                "https://c.y.qq.com/v8/fcg-bin/fcg_v8_toplist_cp.fcg?topid={}&format=json&song_num={}",
                topid, num
            );
            if let Ok(raw) = winhttp_get_text(&top_url, "https://y.qq.com/") {
                for s in parse_qqmusic_search_songs(&raw) {
                    let tk = normalize_song_title_key(&s.name);
                    if !s.id.is_empty() && seen_ids.insert(s.id.clone()) && (tk.is_empty() || seen_titles.insert(tk)) {
                        songs.push(s);
                    }
                }
            }
        }
        // Also merge user's local favorite library (any entry with a valid QQ Music song ID)
        let data_dir_opt = PLAYED_TODAY_STATE
            .get()
            .and_then(|m| m.lock().ok().and_then(|st| st.data_dir.clone()));
        if let Some(dd) = data_dir_opt {
            for f in load_favorite_songs(&dd) {
                let tk = normalize_song_title_key(&f.name);
                if !f.id.is_empty()
                    && f.id.chars().all(|c| c.is_ascii_digit())
                    && seen_ids.insert(f.id.clone())
                    && (tk.is_empty() || seen_titles.insert(tk))
                {
                    songs.push(f);
                }
            }
        }
        if !songs.is_empty() {
            if let Ok(mut g) = cache.lock() {
                *g = (now, songs.clone());
            }
        }
    }
    songs
}

fn fetch_shuffled_unplayed_songs(limit: usize, exclude_title: Option<&str>) -> Vec<QueuedSong> {
    let ex_key = exclude_title.map(normalize_song_title_key).unwrap_or_default();
    let mut songs: Vec<QueuedSong> = fetch_multi_chart_pool()
        .into_iter()
        .filter(|s| {
            if was_song_played_today(&s.id, &s.name) {
                return false;
            }
            if !ex_key.is_empty() && normalize_song_title_key(&s.name) == ex_key {
                return false;
            }
            true
        })
        .collect();
    if songs.len() > 2 {
        let mut seed = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64 ^ d.as_secs())
            .unwrap_or(1337);
        for i in (1..songs.len()).rev() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let j = (seed as usize) % (i + 1);
            songs.swap(i, j);
        }
    }
    songs.into_iter().take(limit).collect()
}

#[derive(Debug, Default)]
struct RandomPlayDeck {
    queue: Vec<QueuedSong>,
    history: Vec<QueuedSong>,
    current: Option<QueuedSong>,
}

static RANDOM_PLAY_DECK: OnceLock<Mutex<RandomPlayDeck>> = OnceLock::new();

fn record_random_deck_current(song: QueuedSong) {
    let lock = RANDOM_PLAY_DECK.get_or_init(|| Mutex::new(RandomPlayDeck::default()));
    if let Ok(mut d) = lock.lock() {
        if let Some(prev) = d.current.take() {
            if prev.id != song.id {
                d.history.push(prev);
                if d.history.len() > 50 {
                    let drop_n = d.history.len() - 50;
                    d.history.drain(0..drop_n);
                }
            }
        }
        d.current = Some(song);
    }
}

/// Pops and plays the next guaranteed UNPLAYED-TODAY song from ImmersiveDeck's own 160+ shuffled multi-chart pool!
/// Uses `QQMusic.exe /playbysongid cmd_count==1&&id_0==<id>` directly so QQMusic's stale internal queue
/// (e.g. looping "三天三夜" / "趁早" / "稻香") NEVER hijacks playback!
pub fn play_next_unplayed_random_song() -> Result<String, String> {
    let lock = RANDOM_PLAY_DECK.get_or_init(|| Mutex::new(RandomPlayDeck::default()));
    let mut picked: Option<QueuedSong> = None;
    let cur_title = lock
        .lock()
        .ok()
        .and_then(|d| d.current.as_ref().map(|s| s.name.clone()));

    if let Ok(mut d) = lock.lock() {
        let cur_key = d
            .current
            .as_ref()
            .map(|s| normalize_song_title_key(&s.name))
            .unwrap_or_default();
        while !d.queue.is_empty() {
            let cand = d.queue.remove(0);
            let ck = normalize_song_title_key(&cand.name);
            if !was_song_played_today(&cand.id, &cand.name) && (cur_key.is_empty() || ck != cur_key) {
                picked = Some(cand);
                break;
            }
        }
    }

    if picked.is_none() {
        let fresh = fetch_shuffled_unplayed_songs(80, cur_title.as_deref());
        if fresh.is_empty() {
            return Err("今日随机曲库已全部听完".into());
        }
        if let Ok(mut d) = lock.lock() {
            d.queue = fresh;
            picked = Some(d.queue.remove(0));
        }
    }

    let Some(song) = picked else {
        return Err("暂无可播放的未听歌曲".into());
    };
    grant_explicit_music_replay(Some(&song.name), 12);
    record_random_deck_current(song.clone());
    play_qqmusic_by_song_id(&song.id)?;
    let lbl = if song.singer.is_empty() {
        format!("《{}》", song.name)
    } else {
        format!("《{}》- {}", song.name, song.singer)
    };
    Ok(format!("已切换今日未播随机歌曲：{}", lbl))
}

/// Steps cleanly back to the previous song in ImmersiveDeck's playback history (NEVER auto-skipped!).
pub fn play_prev_from_random_history() -> Option<String> {
    let lock = RANDOM_PLAY_DECK.get_or_init(|| Mutex::new(RandomPlayDeck::default()));
    let prev = {
        let mut d = lock.lock().ok()?;
        let p = d.history.pop()?;
        if let Some(cur) = d.current.take() {
            if cur.id != p.id {
                d.queue.insert(0, cur);
            }
        }
        d.current = Some(p.clone());
        p
    };
    grant_explicit_music_replay(Some(&prev.name), 15);
    if play_qqmusic_by_song_id(&prev.id).is_ok() {
        Some(format!("已切回上一首《{}》", prev.name))
    } else {
        None
    }
}

/// Immediately starts a fresh unplayed-today shuffled song from our 160+ multi-chart pool!
pub fn play_fresh_unplayed_random_batch() -> Result<usize, String> {
    let lock = RANDOM_PLAY_DECK.get_or_init(|| Mutex::new(RandomPlayDeck::default()));
    let cur_title = lock
        .lock()
        .ok()
        .and_then(|d| d.current.as_ref().map(|s| s.name.clone()));
    let fresh = fetch_shuffled_unplayed_songs(80, cur_title.as_deref());
    if fresh.is_empty() {
        return Err("今日随机曲库已全部听完".into());
    }
    let count = fresh.len();
    let first = fresh[0].clone();
    if let Ok(mut d) = lock.lock() {
        d.queue = fresh.into_iter().skip(1).collect();
    }
    grant_explicit_music_replay(Some(&first.name), 12);
    record_random_deck_current(first.clone());
    play_qqmusic_by_song_id(&first.id)?;
    Ok(count)
}

pub fn clear_active_music_scope() {
    let lock = ACTIVE_MUSIC_QUEUE.get_or_init(|| std::sync::Mutex::new(LockedMusicQueue::default()));
    if let Ok(mut q) = lock.lock() {
        q.active = false;
        q.scope_desc.clear();
        q.songs.clear();
        q.current_idx = 0;
    }
    // Refill QQ Music's active queue with 25 freshly shuffled UNPLAYED-TODAY tracks in the background
    // so saying "随机播放吧" immediately breaks out of any tiny 1~3 song queue and never repeats today's songs!
    thread::spawn(|| {
        let _ = play_fresh_unplayed_random_batch();
    });
}

/// If a locked music scope is active, steps strictly within that scope (+1 next / -1 prev) and plays the song!
/// Stepping forward (+1) automatically skips any song already played today; stepping backward (-1) always honors user intent.
pub fn step_locked_music_scope(delta: isize) -> Option<String> {
    let lock = ACTIVE_MUSIC_QUEUE.get_or_init(|| std::sync::Mutex::new(LockedMusicQueue::default()));
    let (song, scope_desc, idx, total) = {
        let mut q = lock.lock().ok()?;
        if !q.active || q.songs.is_empty() {
            return None;
        }
        let n = q.songs.len();
        let next = if delta >= 0 {
            let mut chosen: Option<usize> = None;
            for step in 1..=n {
                let cand = (q.current_idx + step) % n;
                if !was_song_played_today(&q.songs[cand].id, &q.songs[cand].name) {
                    chosen = Some(cand);
                    break;
                }
            }
            match chosen {
                Some(c) => c,
                None => {
                    // All tracks in this locked scope have been played today — release scope and continue with fresh unplayed random!
                    q.active = false;
                    q.scope_desc.clear();
                    q.songs.clear();
                    q.current_idx = 0;
                    drop(q);
                    if play_fresh_unplayed_random_batch().is_ok() {
                        return Some("当前锁定范围内的歌今天都听完啦，已自动切换今日未播随机歌单".to_string());
                    }
                    return None;
                }
            }
        } else {
            ((q.current_idx as isize + delta).rem_euclid(n as isize)) as usize
        };
        q.current_idx = next;
        (q.songs[next].clone(), q.scope_desc.clone(), next + 1, q.songs.len())
    };
    grant_explicit_music_replay(Some(&song.name), 12);
    if play_qqmusic_by_song_id(&song.id).is_ok() {
        Some(format!("范围「{}」({}/{})：已切到《{}》", scope_desc, idx, total, song.name))
    } else {
        None
    }
}

pub fn get_active_music_scope_summary() -> Option<String> {
    let lock = ACTIVE_MUSIC_QUEUE.get_or_init(|| std::sync::Mutex::new(LockedMusicQueue::default()));
    lock.lock().ok().and_then(|q| {
        if q.active && !q.songs.is_empty() {
            Some(format!("{} ({}/{})", q.scope_desc, q.current_idx + 1, q.songs.len()))
        } else {
            None
        }
    })
}

/// Generates an in-character persona confirmation + warm wish when locking a music scope!
pub fn build_music_scope_persona_reply(
    cfg: &AppConfig,
    tone_style: Option<&str>,
    scope_desc: &str,
    count: usize,
    first_song: &str,
) -> String {
    let style = tone_style.unwrap_or(cfg.settings.ai.active_voice_pack.as_str());
    match style {
        "yujie_sweet" => format!(
            "亲爱的，帮你筛出 {} 首「{}」并锁好播放范围啦，先听{}，放轻松，好好享受这片专属声场吧~",
            count, scope_desc, first_song
        ),
        "maid_master" | "xiaoyi_cyber" => format!(
            "主人，找到 {} 首「{}」并锁死歌单范围啦！首曲{}，接下来绝不越界，主人好好享受哦~",
            count, scope_desc, first_song
        ),
        "bro_funny" | "liaoning_fun" => format!(
            "老铁妥妥的！整出 {} 首「{}」锁死范围，先听{}，戴好耳机敞开享受吧！",
            count, scope_desc, first_song
        ),
        "gentle_heal" | "xiaoxiao_warm" => format!(
            "为你挑出 {} 首「{}」并锁好范围了，先听{}，愿旋律陪你慢慢放松下来。",
            count, scope_desc, first_song
        ),
        _ => format!(
            "{}，已筛出 {} 首「{}」并锁定音域，首曲{}开播，请尽情享受！",
            cfg.settings.ai.user_title, count, scope_desc, first_song
        ),
    }
}

/// Detects when user wants to relax & watch a video platform (e.g. "我累了，我要去抖音看看视频", "去B站看会儿视频")
/// so we automatically pause background music / other audio before opening the video site!
pub fn extract_video_watch_intent(clean: &str) -> Option<(&'static str, &'static str, &'static str, bool)> {
    if clean.contains("关") || clean.contains("退") {
        return None;
    }
    let wants_open = clean.contains("看")
        || clean.contains("刷")
        || clean.contains("打开")
        || clean.contains("去")
        || clean.contains("逛");
    if !wants_open {
        return None;
    }
    let is_tired = clean.contains("累") || clean.contains("休息") || clean.contains("放松") || clean.contains("摸鱼");
    if clean.contains("抖音") {
        return Some(("https://www.douyin.com/", "web-douyin", "抖音", is_tired));
    }
    if clean.contains("b站") || clean.contains("B站") || clean.contains("哔哩哔哩") || clean.to_ascii_lowercase().contains("bilibili") {
        return Some(("https://www.bilibili.com/", "web-bilibili", "哔哩哔哩", is_tired));
    }
    if clean.contains("油管") || clean.to_ascii_lowercase().contains("youtube") {
        return Some(("https://www.youtube.com/", "web-youtube", "YouTube", is_tired));
    }
    if clean.contains("腾讯视频") {
        return Some(("https://v.qq.com/", "web-tencent-video", "腾讯视频", is_tired));
    }
    if clean.contains("爱奇艺") {
        return Some(("https://www.iqiyi.com/", "web-iqiyi", "爱奇艺", is_tired));
    }
    None
}

/// Detects "帮我放点歌再切回来，并恢复播放" / "放点歌" / "继续听歌" / "切回音乐恢复播放".
pub fn extract_resume_music_intent(clean: &str) -> Option<(bool, String)> {
    if clean.contains("我想听")
        || clean.contains("播一首")
        || clean.contains("放一首")
        || clean.contains("切到")
        || clean.contains("暂停")
        || clean.contains("停止")
        || clean.contains("别放")
        || clean.contains("不要放")
        || clean.contains("停一下")
        || clean.contains("关掉")
    {
        return None;
    }
    let wants_music = clean.contains("放点歌")
        || clean.contains("放点音乐")
        || clean.contains("放首歌")
        || clean.contains("放歌")
        || clean.contains("听点歌")
        || clean.contains("继续听歌")
        || clean.contains("恢复听歌")
        || clean.contains("恢复音乐")
        || (clean.contains("音乐") && (clean.contains("恢复") || clean.contains("继续") || clean.contains("再切回来")))
        || (clean.contains("歌") && clean.contains("恢复播放"));
    if !wants_music {
        return None;
    }
    let return_back = clean.contains("切回") || clean.contains("回来") || clean.contains("退回");
    let speech = if return_back {
        "好嘞，已暂停其他视频声源、恢复 QQ 音乐播放并切回原界面！".into()
    } else {
        "好嘞，音乐这就为你放起来！".into()
    };
    Some((return_back, speech))
}

/// Returns true if a URL belongs to a video/streaming site whose playback should automatically pause background music.
pub fn is_video_streaming_url(url: &str) -> bool {
    let low = url.to_ascii_lowercase();
    [
        "douyin.com", "bilibili.com", "youtube.com", "youtu.be",
        "v.qq.com", "iqiyi.com", "youku.com", "mgtv.com",
        "twitch.tv", "huya.com", "douyu.com", "netflix.com",
    ]
    .iter()
    .any(|d| low.contains(d))
}

/// 0ms Voice Navigation Router: links Win+D, Win+Q, Back (返回上一级), and Return to Main Deck (回到主舱).
pub fn extract_deck_nav_command(clean: &str) -> Option<(&'static str, String, String)> {
    let low = clean.to_ascii_lowercase().replace(' ', "");
    // 1. Win+D / Show Desktop / Return to Main Deck ("回到主舱", "回主舱", "显示桌面", "win+d", "全部最小化")
    if low == "win+d"
        || low == "wind"
        || clean.contains("回到主舱")
        || clean.contains("回主舱")
        || clean.contains("返回主舱")
        || clean.contains("回主界面")
        || clean.contains("回到主界面")
        || clean.contains("回到首页")
        || clean.contains("返回首页")
        || clean.contains("回桌面")
        || clean.contains("回到桌面")
        || clean.contains("显示桌面")
        || clean.contains("全部最小化")
        || clean.contains("最小化全部")
    {
        return Some(("show_main_deck", "收到，全员退让，已为你切回主舱！".into(), "切回主舱 (Win+D)".into()));
    }
    // 2. Win+Q / Global Search ("win+q", "打开搜索", "全局搜索", "搜一下应用")
    if low == "win+q"
        || low == "winq"
        || clean == "搜索"
        || clean.contains("打开搜索")
        || clean.contains("全局搜索")
        || clean.contains("呼出搜索")
        || clean.contains("系统搜索")
    {
        return Some(("win_search", "已为你拉起全局搜索 (Win+Q)！".into(), "全局搜索 (Win+Q)".into()));
    }
    // 3. Alt+Q / Toggle Main Deck Overlay ("呼出主舱", "打开主舱", "收起主舱", "隐藏主舱", "alt+q")
    if low == "alt+q"
        || low == "altq"
        || clean.contains("打开主舱")
        || clean.contains("呼出主舱")
        || clean.contains("收起主舱")
        || clean.contains("隐藏主舱")
        || clean.contains("切换主舱")
    {
        return Some(("toggle_main_deck", "主舱状态已切换！".into(), "呼出 / 收起主舱".into()));
    }
    // 4. Go Back / Previous Level ("返回上一级", "上一级", "返回上一页", "后退", "退回去")
    if clean.contains("返回上一级")
        || clean.contains("回到上一级")
        || clean.contains("回上一级")
        || clean == "上一级"
        || clean.contains("返回上一页")
        || clean.contains("上一页")
        || clean == "后退"
        || clean == "返回"
        || clean.contains("退回上一页")
        || clean.contains("退回上一级")
    {
        return Some(("go_back", "好嘞，已为你返回上一级！".into(), "返回上一级".into()));
    }
    None
}

fn extract_preference_rename_command(clean: &str) -> Option<(&'static str, String)> {
    let add_prefixes = [
        "再加个名字叫", "加个名字叫", "新增名字叫", "再加个唤醒词叫", "加个唤醒词叫",
        "新增唤醒词", "添加唤醒词", "也可以叫你", "还能叫你", "别名叫",
    ];
    for p in add_prefixes {
        if let Some(idx) = clean.find(p) {
            let val = clean[idx + p.len()..]
                .trim_matches(|c: char| " \t：:，,。\"'“”吧呀啊".contains(c))
                .trim();
            if !val.is_empty() && val.chars().count() <= 12 {
                return Some(("add_alias", val.to_string()));
            }
        }
    }
    let user_prefixes = ["以后叫我", "叫我", "称呼我为", "称呼我"];
    for p in user_prefixes {
        if let Some(rest) = clean.strip_prefix(p) {
            // Avoid stealing "叫我起床" alarm phrases!
            if clean.contains("闹钟") || clean.contains("点") || clean.contains("分钟") || clean.contains("秒") {
                continue;
            }
            let val = rest
                .trim_matches(|c: char| " \t：:，,。\"'“”吧呀啊".contains(c))
                .trim();
            if !val.is_empty() && val.chars().count() <= 8 && !val.contains("起床") {
                return Some(("set_user_title", val.to_string()));
            }
        }
    }
    let rename_prefixes = [
        "以后你就叫", "以后叫你", "以后你叫", "从现在起你叫", "从现在开始你叫",
        "把你改名叫", "给你改名叫", "帮你换个名字叫", "给你换个名字叫", "你换个名字叫",
        "换个名字叫", "换名字叫", "改名叫", "改名为",
        "名字改成", "唤醒词改成", "唤醒词改为", "你以后叫", "你就叫", "改叫",
    ];
    for p in rename_prefixes {
        if let Some(idx) = clean.find(p) {
            let val = clean[idx + p.len()..]
                .trim_matches(|c: char| " \t：:，,。\"'“”吧呀啊".contains(c))
                .trim();
            if !val.is_empty() && val.chars().count() <= 12 {
                return Some(("set_name", val.to_string()));
            }
        }
    }
    None
}

fn extract_overlay_nudge_command(clean: &str) -> Option<(&'static str, i32, i32, bool, String)> {
    let target = if clean.contains("悬浮球") || clean.contains("微球") || clean.contains("小球") {
        "orb"
    } else if clean.contains("语音") || clean.contains("声波") || clean.contains("录音") {
        "voice"
    } else {
        "hud"
    };
    let target_cn = match target {
        "orb" => "悬浮微球",
        "voice" => "语音浮层",
        _ => "右上角悬浮窗",
    };

    if (clean.contains("恢复") || clean.contains("复位") || clean.contains("重置"))
        && (clean.contains("位置") || clean.contains("悬浮") || clean.contains("弹窗") || clean.contains("遮挡"))
    {
        return Some((target, 0, 0, true, format!("{}已恢复到默认安全位置。", target_cn)));
    }

    let big = clean.contains("多") || clean.contains("很多") || clean.contains("大");
    let step_y = if big { 96 } else { 54 };
    let step_x = if big { 110 } else { 64 };

    let go_down = clean.contains("下面一点")
        || clean.contains("往下")
        || clean.contains("下移")
        || clean.contains("低一点")
        || clean.contains("放低")
        || clean.contains("遮挡")
        || clean.contains("挡住")
        || clean.contains("挡到");
    let go_up = clean.contains("上面一点") || clean.contains("往上") || clean.contains("上移") || clean.contains("高一点");
    let go_left = clean.contains("左边一点") || clean.contains("往左") || clean.contains("左移");
    let go_right = clean.contains("右边一点") || clean.contains("往右") || clean.contains("右移");

    let mut dx = 0i32;
    let mut dy = 0i32;
    if go_down && !go_up {
        dy += step_y;
    } else if go_up {
        dy -= step_y;
    }
    if go_left && !go_right {
        dx += step_x; // offset_x is measured from right edge for HUD -> larger = further left!
    } else if go_right {
        dx -= step_x;
    }
    if dx == 0 && dy == 0 {
        return None;
    }
    let dir_txt = match (dy.signum(), dx.signum()) {
        (1, _) => "往下挪了一点，避开顶部遮挡",
        (-1, _) => "往上挪了一点",
        (_, 1) => "往左挪了一点",
        _ => "往右挪了一点",
    };
    Some((target, dx, dy, false, format!("好嘞，{}已经{}，你可以直接看下位置合不合适！", target_cn, dir_txt)))
}

fn is_turret_status_query(clean: &str) -> bool {
    let has_subject = clean.contains("反重力")
        || clean.contains("炮塔")
        || clean.contains("战况")
        || clean.contains("session")
        || clean.contains("会话")
        || clean.contains("任务");
    let has_ask = clean.contains("正在执行")
        || clean.contains("在干嘛")
        || clean.contains("做到哪")
        || clean.contains("进度")
        || clean.contains("能看到")
        || clean.contains("战况")
        || clean.contains("炮塔状态")
        || clean.contains("哪些任务")
        || clean.contains("有哪些在跑");
    has_subject && has_ask
}

fn extract_turret_fire_command(clean: &str) -> Option<(usize, String)> {
    let patterns: &[(&str, usize)] = &[
        ("对一号炮塔开火", 1), ("对1号炮塔开火", 1), ("一号炮塔开火", 1), ("1号炮塔开火", 1),
        ("一号炮塔继续", 1), ("1号炮塔继续", 1), ("主炮塔开火", 1), ("主炮塔继续", 1),
        ("对二号炮塔开火", 2), ("对2号炮塔开火", 2), ("二号炮塔开火", 2), ("2号炮塔开火", 2),
        ("二号炮塔继续", 2), ("2号炮塔继续", 2), ("突击炮塔开火", 2), ("突击炮塔继续", 2),
        ("对三号炮塔开火", 3), ("对3号炮塔开火", 3), ("三号炮塔开火", 3), ("3号炮塔开火", 3),
    ];
    for (p, slot) in patterns {
        if let Some(rest) = clean.strip_prefix(p) {
            let trimmed = rest.trim_matches(|c: char| " \t：:，,。".contains(c)).trim();
            let prompt = if trimmed.is_empty() {
                "请基于当前进度继续推进下一步核心任务，完成后给出简明战报和下一步建议。".to_string()
            } else {
                trimmed.to_string()
            };
            return Some((*slot, prompt));
        }
    }
    None
}

fn stylize_voice_switch_greeting(pack_id: &str, pack_label: &str) -> String {
    match pack_id {
        "lively_daily" => "哎呀好嘞～已经给你切到元气活人声线啦！听听现在是不是自然多了呀？有啥事尽管喊我嘛！".into(),
        "queen_nvguo" => "御弟哥哥……妾身已换上女儿国声线。往后这方天地，便由我柔声相伴，可合心意呀？".into(),
        "wukong_sage" => "哈哈！俺老孙来也！这声线可还够劲？有什么事儿尽管吩咐，俺老孙一棒子给你办妥！".into(),
        "liaoning_fun" => "哎呀妈呀老铁，东北老铁上线了！听这味儿正不正，有啥活儿咱立马整！".into(),
        "shaanxi_epic" => "嘹扎咧！关中豪侠声线已就位，痛快下令吧！".into(),
        "xiaoxiao_warm" => "好呀～已经换成温柔轻和的晓晓声线啦，这样听着是不是舒服很多呢？".into(),
        "xiaoyi_cyber" => "叮咚～晓伊甜酷上线啦！听听这个俏皮声线喜不喜欢呀？".into(),
        "yunjian_mech" => "重装机甲语音核心已接管。请下达指令。".into(),
        "yunxi_anime" => "哼哼，热血黑客声线觉醒完毕！接下来要干哪票大的？".into(),
        _ => format!("已为你切换为「{}」声线，现在听听这个声音还满意吗？", pack_label),
    }
}

fn stylize_local_reply(pack_id: &str, action: &str, detail: &str) -> String {
    match (pack_id, action) {
        ("lively_daily", "set_volume") => format!("哎呀好嘞～音量给你拉到 {}% 啦，这样听着舒服点没呀？", detail),
        ("lively_daily", "vol_up") => "好嘞～声音给你调大一点点啦，听得清了吧？".into(),
        ("lively_daily", "vol_down") => "嗯呐，声音给你压轻一点啦，别震着耳朵呀～".into(),
        ("lively_daily", "next_song") => "嘿嘿，这首换掉啦～给你切到下一首，听听合不合胃口！".into(),

        ("queen_nvguo", "set_volume") => format!("御弟哥哥莫急，音量已为你轻调至 {}%，且听这声色可还舒心？", detail),
        ("queen_nvguo", "vol_up") => "妾身已将乐声稍稍扬起，愿这一曲伴君入耳呀……".into(),
        ("queen_nvguo", "vol_down") => "好，已替御弟哥哥放轻了声响，且享片刻清宁吧。".into(),
        ("queen_nvguo", "next_song") => "既不合意，妾身这就为你另换一曲清音，且听可好？".into(),

        ("wukong_sage", "set_volume") => format!("哈哈！音量俺老孙给你拧到 {}% 啦，够不够痛快！", detail),
        ("wukong_sage", "vol_up") => "嘿嘿，声音太小可不过瘾，俺老孙给你再拧大一格！".into(),
        ("wukong_sage", "vol_down") => "行行行，声音给你按小点，清静清静！".into(),
        ("wukong_sage", "next_song") => "切歌？小菜一碟！看俺老孙一棒给你换首更带劲的！".into(),

        ("liaoning_fun", "set_volume") => format!("妥妥的老铁，音量直接给你整到 {}%，嘎嘎带劲！", detail),
        ("liaoning_fun", "vol_up") => "哎呀声小了是吧，老铁给你往上提一提！".into(),
        ("liaoning_fun", "vol_down") => "好嘞，声音给你往小收一收，不吵不吵！".into(),
        ("liaoning_fun", "next_song") => "换！咱立马切下一首，这首不好听咱不惯着！".into(),

        (_, "set_volume") => format!("音量精准调到 {}% 啦。", detail),
        (_, "vol_up") => "音量调高了一点。".into(),
        (_, "vol_down") => "音量调低了一点。".into(),
        (_, "next_song") => "切到下一首啦。".into(),
        _ => "好嘞，已经办妥啦。".into(),
    }
}

fn extract_voice_pack_switch(clean: &str, current_pack_id: &str) -> Option<(&'static str, &'static str)> {
    let mentions_voice = clean.contains("语音")
        || clean.contains("音色")
        || clean.contains("声线")
        || clean.contains("声音包")
        || clean.contains("说话风格")
        || clean.contains("换个声")
        || clean.contains("换一声")
        || clean.contains("换个人")
        || clean.contains("赛博斯")
        || clean.contains("元气")
        || clean.contains("搭子")
        || clean.contains("女儿国")
        || clean.contains("孙悟空")
        || clean.contains("齐天大圣")
        || clean.contains("猴哥")
        || (clean.contains("声音") && (clean.contains("换") || clean.contains("切") || clean.contains("改")));
    if !mentions_voice && !clean.contains("用东北话") && !clean.contains("用陕西话") && !clean.contains("机甲模式") {
        return None;
    }
    if clean.contains("活人") || clean.contains("元气") || clean.contains("搭子") || clean.contains("日常") {
        return Some(("lively_daily", "元气搭子·超自然日常声线"));
    }
    if clean.contains("女儿国") || clean.contains("国王") || clean.contains("御弟") || clean.contains("古风") || clean.contains("女王") {
        return Some(("queen_nvguo", "女儿国国王·温婉古风"));
    }
    if clean.contains("孙悟空") || clean.contains("悟空") || clean.contains("大圣") || clean.contains("猴哥") {
        return Some(("wukong_sage", "齐天大圣·孙悟空"));
    }
    if clean.contains("东北") || clean.contains("老铁") || clean.contains("整活") || clean.contains("搞笑") {
        return Some(("liaoning_fun", "东北老铁整活包"));
    }
    if clean.contains("陕西") || clean.contains("关中") || clean.contains("秦腔") {
        return Some(("shaanxi_epic", "关中豪侠战鼓包"));
    }
    if clean.contains("机甲") || clean.contains("战魂") || clean.contains("云健") || clean.contains("低沉") || clean.contains("霸气") {
        return Some(("yunjian_mech", "重装机甲战魂"));
    }
    if clean.contains("中二") || clean.contains("热血") || clean.contains("云希") || clean.contains("黑客") || clean.contains("少年") {
        return Some(("yunxi_anime", "热血中二黑客"));
    }
    if clean.contains("治愈")
        || clean.contains("温柔")
        || clean.contains("轻和")
        || clean.contains("轻柔")
        || clean.contains("柔和")
        || clean.contains("舒缓")
        || clean.contains("晓晓")
        || clean.contains("女声")
    {
        return Some(("xiaoxiao_warm", "深夜治愈副官"));
    }
    if clean.contains("晓伊") || clean.contains("甜酷") || clean.contains("甜") || clean.contains("少女") || clean.contains("可爱") || clean.contains("女仆") {
        return Some(("xiaoyi_cyber", "晓伊赛博搭档"));
    }
    if clean.contains("指挥官") || clean.contains("战地") || clean.contains("云扬") || clean.contains("男声") || clean.contains("沉稳") {
        return Some(("cyberus_tactical", "赛博斯战地指挥官"));
    }
    // Generic "换个声线" / "切换声线" / "换个声音" without specifying a particular pack -> cycle to NEXT pack!
    if (clean.contains("换") || clean.contains("切"))
        && (clean.contains("声线") || clean.contains("音色") || clean.contains("语音") || clean.contains("声音") || clean.contains("说话"))
        && !clean.contains("耳机")
        && !clean.contains("音响")
        && !clean.contains("音箱")
        && !clean.contains("显示器")
        && !clean.contains("笔记本")
    {
        let cycle: &[(&str, &str)] = &[
            ("lively_daily", "元气搭子·超自然日常声线"),
            ("queen_nvguo", "女儿国国王·温婉古风"),
            ("wukong_sage", "齐天大圣·孙悟空"),
            ("xiaoxiao_warm", "深夜治愈副官"),
            ("xiaoyi_cyber", "晓伊赛博搭档"),
            ("cyberus_tactical", "赛博斯战地指挥官"),
            ("yunxi_anime", "热血中二黑客"),
            ("yunjian_mech", "重装机甲战魂"),
            ("liaoning_fun", "东北老铁整活包"),
            ("shaanxi_epic", "关中豪侠战鼓包"),
        ];
        let idx = cycle.iter().position(|(id, _)| *id == current_pack_id).unwrap_or(0);
        let next = cycle[(idx + 1) % cycle.len()];
        return Some(next);
    }
    None
}

fn extract_direct_agy_resume_prompt(clean: &str) -> Option<(String, bool)> {
    let prefixes_app = [
        "续跑反重力", "用cli续跑反重力", "用cli续跑", "cli续跑反重力", "cli续跑",
        "继续反重力会话", "反重力会话继续", "继续反重力", "反重力继续",
        "让反重力继续", "让反重力续跑", "帮我续跑反重力", "帮我继续反重力",
    ];
    for p in prefixes_app {
        if let Some(rest) = clean.strip_prefix(p) {
            let trimmed = rest.trim_matches(|c: char| " \t：:，,。".contains(c)).trim();
            let prompt = if trimmed.is_empty() {
                "请基于刚才的进度继续往下推进并简要汇报结果。".to_string()
            } else {
                trimmed.to_string()
            };
            return Some((prompt, true));
        }
    }
    let prefixes_cli = ["让反重力cli", "反重力cli", "用反重力cli", "让反重力直接"];
    let low = clean.to_ascii_lowercase();
    for p in prefixes_cli {
        if low.starts_with(p) {
            let rest = &clean[p.len()..];
            let trimmed = rest.trim_matches(|c: char| " \t：:，,。".contains(c)).trim();
            if !trimmed.is_empty() {
                return Some((trimmed.to_string(), false));
            }
        }
    }

    // Natural spoken delegation anywhere in the sentence:
    // e.g. "调起反重力帮我完成日历任务", "你让反重力去修一下...", "交给反重力自己做..."
    // Guard against bare app-open ("打开反重力") or closing ("关闭反重力") or pure status checks.
    if clean.contains("反重力") || low.contains("antigravity") {
        let is_close = clean.contains("关闭反重力") || clean.contains("退出反重力") || clean.contains("关掉反重力");
        let is_status_only = (clean.contains("在干") || clean.contains("战况") || clean.contains("进度") || clean.contains("执行完"))
            && !clean.contains("去")
            && !clean.contains("帮")
            && !clean.contains("做")
            && !clean.contains("完成")
            && !clean.contains("调起");
        if !is_close && !is_status_only {
            let markers = [
                "调起反重力", "唤起反重力", "呼叫反重力", "启动反重力",
                "交给反重力", "让反重力", "叫反重力", "派反重力",
                "用反重力", "请反重力", "找反重力", "反重力帮我",
                "反重力去", "反重力自己",
            ];
            for mk in markers {
                if let Some(pos) = clean.find(mk) {
                    let after = clean[pos + mk.len()..]
                        .trim_matches(|c: char| " \t：:，,。去来帮我让他它自己".contains(c))
                        .trim();
                    let resume_app = clean.contains("继续") || clean.contains("续跑") || clean.contains("接着");
                    let prompt = if !after.is_empty() {
                        clean[pos + mk.len()..]
                            .trim_matches(|c: char| " \t：:，,。".contains(c))
                            .trim()
                            .to_string()
                    } else {
                        clean.to_string()
                    };
                    if prompt.chars().count() >= 2 {
                        return Some((prompt, resume_app));
                    }
                }
            }
        }
    }
    None
}

fn extract_audio_device_switch_target(clean: &str) -> Option<(&'static str, &'static str)> {
    let has_switch_verb = clean.contains("切")
        || clean.contains("换")
        || clean.contains("转")
        || clean.contains("改")
        || clean.contains("用")
        || clean.contains("声音")
        || clean.contains("音频")
        || clean.contains("输出")
        || clean.contains("播放设备");
    if !has_switch_verb {
        return None;
    }
    if clean.contains("设置") || clean.contains("蓝牙") {
        return None;
    }
    if clean.contains("耳机") || clean.contains("耳麦") || clean.contains("头戴") {
        return Some(("耳机", "耳机"));
    }
    if clean.contains("音响") || clean.contains("音箱") || clean.contains("花再") || clean.contains("漫步者") || clean.contains("外放") || clean.to_ascii_lowercase().contains("soundbar") {
        return Some(("音响", "音响"));
    }
    if clean.contains("笔记本") || clean.contains("电脑自带") || clean.contains("本机扬声器") || clean.contains("内置扬声器") || clean.contains("电脑扬声器") || (clean.contains("声音") && clean.contains("电脑")) {
        return Some(("笔记本", "笔记本扬声器"));
    }
    if (clean.contains("显示器") || clean.to_ascii_lowercase().contains("u27")) && (clean.contains("声音") || clean.contains("音频") || clean.contains("扬声器") || clean.contains("切到") || clean.contains("切换到")) {
        return Some(("显示器", "显示器音频"));
    }
    None
}

fn extract_song_play_query(clean: &str) -> Option<String> {
    if clean.is_empty()
        || clean.contains("视频")
        || clean.contains("录像")
        || clean.contains("高光")
        || clean.contains("电影")
        || clean.contains("电视剧")
        || clean.contains("网页")
        || clean.contains("窗口")
        || clean.contains("模式")
    {
        return None;
    }
    let mut prefixes: Vec<&str> = vec![
        "帮我放一首", "给我放一首", "帮我播一首", "给我播一首", "帮我来一首", "给我来一首",
        "帮我切一首", "给我切一首", "帮我换一首", "给我换一首", "帮我点一首", "给我点一首",
        "帮我点播", "给我点播", "帮我播放", "给我播放", "帮我放歌", "帮我放", "给我放",
        "帮我播", "给我播", "我想听一首", "想要听一首", "我想听", "想听一首", "想听",
        "放一首", "来一首", "切一首", "换一首", "点一首", "播一首", "听一首",
        "切歌到", "切换到歌曲", "切到歌曲", "切到", "点播", "播放歌曲", "放歌", "听一下", "播一下", "播放",
    ];
    // Also support "帮我打开《幻听》那首歌" / "打开《幻听》韩文歌曲" when sentence clearly targets a song!
    if clean.contains('《') || clean.contains("那首歌") || clean.contains("这首歌") || clean.contains("歌曲") {
        prefixes.extend(["帮我打开", "给我打开", "打开"]);
    }
    let mut rest: Option<&str> = None;
    for p in prefixes {
        if let Some(r) = clean.strip_prefix(p) {
            rest = Some(r);
            break;
        }
    }
    let mut q = rest?.trim().to_string();
    // Strip surrounding quotes/book-title marks
    q = q
        .trim_matches(|c: char| matches!(c, '《' | '》' | '"' | '\'' | '“' | '”' | ' ' | '：' | ':'))
        .to_string();
    // Strip common trailing filler phrases (loop twice for combos like "那首歌吧")
    for _ in 0..2 {
        for suf in [
            "那首歌吧", "那首歌", "那首吧", "那首",
            "这首歌吧", "这首歌", "这首吧", "这首",
            "给我听", "一下吧", "一下", "歌曲", "谢谢", "吧", "呀", "啊",
        ] {
            if let Some(stripped) = q.strip_suffix(suf) {
                q = stripped.trim().to_string();
            }
        }
    }
    q = q
        .replace('《', " ")
        .replace('》', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    q = q
        .trim_matches(|c: char| matches!(c, '"' | '\'' | '“' | '”' | ' '))
        .to_string();
    if q.is_empty()
        || matches!(
            q.as_str(),
            "歌" | "音乐" | "歌曲" | "下一首" | "上一首" | "一首歌" | "首歌" | "点歌" | "别的" | "其他的"
        )
    {
        return None;
    }
    // Turn "周杰伦的晴天" -> "周杰伦 晴天" (only when "的" connects artist & title, not inside short titles like "我的未来式")
    if let Some(idx) = q.find('的') {
        let left = &q[..idx];
        let right = &q[idx + '的'.len_utf8()..];
        let l_chars = left.chars().count();
        let r_chars = right.chars().count();
        if (2..=5).contains(&l_chars) && r_chars >= 2 && !left.starts_with("我") && !left.starts_with("你") {
            q = format!("{} {}", left.trim(), right.trim());
        }
    }
    if q.chars().count() > 36 {
        return None;
    }
    Some(q)
}

fn percent_encode_utf8(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn winhttp_get_text(url_str: &str, referer: &str) -> Result<String, String> {
    let parsed = url::Url::parse(url_str).map_err(|e| format!("URL 无效: {}", e))?;
    let host = parsed.host_str().ok_or("URL 缺少主机名")?;
    let is_https = parsed.scheme() == "https";
    let port = parsed.port_or_known_default().unwrap_or(if is_https { 443 } else { 80 });
    let mut path_q = parsed.path().to_string();
    if let Some(q) = parsed.query() {
        path_q.push('?');
        path_q.push_str(q);
    }

    unsafe {
        let ua = wide_z("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36");
        let h_session = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return Err("WinHttpOpen 失败".into());
        }
        let _ = WinHttpSetTimeouts(h_session, 4000, 4000, 6000, 8000);
        let host_w = wide_z(host);
        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), port, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err("无法连接歌曲搜索服务".into());
        }
        let method_w = wide_z("GET");
        let path_w = wide_z(&path_q);
        let flags = if is_https { WINHTTP_FLAG_SECURE } else { Default::default() };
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
        let headers_str = if referer.is_empty() {
            String::new()
        } else {
            format!("Referer: {}\r\n", referer)
        };
        let headers_w: Vec<u16> = headers_str.encode_utf16().collect();
        let sent = WinHttpSendRequest(
            h_req,
            if headers_w.is_empty() { None } else { Some(&headers_w) },
            None,
            0,
            0,
            0,
        );
        let mut bytes: Vec<u8> = Vec::new();
        let ok = sent.is_ok() && WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_ok();
        if ok {
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(h_req, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let mut chunk = vec![0u8; avail as usize];
                let mut read: u32 = 0;
                if WinHttpReadData(h_req, chunk.as_mut_ptr() as *mut _, avail, &mut read).is_err() || read == 0 {
                    break;
                }
                bytes.extend_from_slice(&chunk[..read as usize]);
                if bytes.len() > 256 * 1024 {
                    break;
                }
            }
        }
        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);
        if !ok {
            return Err("搜索歌曲超时".into());
        }
        Ok(String::from_utf8_lossy(&bytes).to_string())
    }
}

pub fn parse_qqmusic_smartbox_song(raw_json: &str) -> Option<(String, String, String)> {
    let v: Value = serde_json::from_str(raw_json).ok()?;
    let list = v.pointer("/data/song/itemlist")?.as_array()?;
    let first = list.first()?;
    let id = first
        .get("id")
        .and_then(|x| x.as_str().map(|s| s.to_string()).or_else(|| x.as_u64().map(|n| n.to_string())))?;
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let name = first.get("name").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let singer = first.get("singer").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    Some((id, name, singer))
}

fn find_qqmusic_exe() -> Option<PathBuf> {
    // 1. Instant filesystem scan of standard install roots across drives (picks latest version folder)
    let mut roots: Vec<PathBuf> = vec![
        PathBuf::from(r"C:\Program Files (x86)\Tencent\QQMusic"),
        PathBuf::from(r"C:\Program Files\Tencent\QQMusic"),
        PathBuf::from(r"D:\Program Files (x86)\Tencent\QQMusic"),
        PathBuf::from(r"D:\Program Files\Tencent\QQMusic"),
        PathBuf::from(r"D:\Tencent\QQMusic"),
        PathBuf::from(r"E:\Tencent\QQMusic"),
    ];
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        roots.push(PathBuf::from(la).join("Tencent").join("QQMusic"));
    }
    for reg_key in [
        r"HKLM\SOFTWARE\WOW6432Node\Tencent\QQMusic",
        r"HKLM\SOFTWARE\Tencent\QQMusic",
        r"HKCU\Software\Tencent\QQMusic",
    ] {
        if let Ok(out) = Command::new("reg")
            .args(["query", reg_key, "/v", "Install"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            for line in txt.lines() {
                if let Some(idx) = line.find("REG_SZ") {
                    let inst = PathBuf::from(line[idx + 6..].trim());
                    if inst.is_dir() {
                        roots.insert(0, inst);
                    }
                }
            }
        }
    }
    for dir in roots {
        let direct = dir.join("QQMusic.exe");
        if direct.is_file() {
            return Some(direct);
        }
        if let Ok(entries) = fs::read_dir(&dir) {
            let mut cands: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path().join("QQMusic.exe"))
                .filter(|p| p.is_file())
                .collect();
            cands.sort();
            if let Some(latest) = cands.pop() {
                return Some(latest);
            }
        }
    }
    // 2. Fallback: query running QQMusic process path or HKCR registry association (works for any custom drive)
    if let Ok(out) = run_script_tool_ps(
        r#"$p=(Get-Process QQMusic -ErrorAction SilentlyContinue | Select-Object -First 1).Path; if($p){$p}else{$c=(Get-ItemProperty 'Registry::HKEY_CLASSES_ROOT\QQMusic.mflac\shell\open\command' -ErrorAction SilentlyContinue).'(default)'; if($c -match '"([^"]+QQMusic\.exe)"'){$Matches[1]}}"#,
    ) {
        let p = PathBuf::from(out.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Instantly searches QQ Music by song name/artist (~60ms) and triggers headless playback directly
/// via `QQMusic.exe /playbysongid cmd_count==1&&id_0==<id>&&songtype_0==0` — ZERO GUI clicking!
pub fn play_song_in_qqmusic(query: &str) -> Result<String, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err("请告诉我你想听哪首歌".into());
    }
    let cleaned_q: String = q
        .replace('《', " ")
        .replace('》', " ")
        .replace("那首歌", "")
        .replace("这首歌", "")
        .replace("歌曲", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let q_use = if cleaned_q.is_empty() { q.to_string() } else { cleaned_q };
    let wants_korean = q_use.contains("韩文") || q_use.contains("韩语") || q_use.contains("韩国");
    let stripped_lang: String = q_use
        .replace("韩文", "")
        .replace("韩语", "")
        .replace("韩国", "")
        .replace("英文", "")
        .replace("英语", "")
        .replace("日文", "")
        .replace("日语", "")
        .replace("中文", "")
        .replace("国语", "")
        .replace("粤语", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    let mut found: Option<(String, String, String)> = None;
    let mut extra_ids: Vec<String> = Vec::new();
    let mut attempts: Vec<String> = Vec::new();
    // Map famous Korean OST Chinese titles to their native Korean QQMusic title when user explicitly asks for Korean version!
    if wants_korean && stripped_lang.contains("幻听") {
        attempts.push("환청".to_string());
    }
    attempts.push(q_use.clone());
    if !stripped_lang.is_empty() && stripped_lang != q_use {
        attempts.push(stripped_lang.clone());
    }
    if stripped_lang.contains(' ') {
        if let Some(first) = stripped_lang.split_whitespace().next() {
            if first.chars().count() >= 2 && !attempts.iter().any(|a| a == first) {
                attempts.push(first.to_string());
            }
        }
        if let Some(last) = stripped_lang.split_whitespace().last() {
            if last.chars().count() >= 2 && !attempts.iter().any(|a| a == last) {
                attempts.push(last.to_string());
            }
        }
    }
    for cand in attempts {
        let url = format!(
            "https://c.y.qq.com/splcloud/fcgi-bin/smartbox_new.fcg?is_xml=0&key={}",
            percent_encode_utf8(&cand)
        );
        if let Ok(raw) = winhttp_get_text(&url, "https://y.qq.com/") {
            if let Some(hit) = parse_qqmusic_smartbox_song(&raw) {
                for s in parse_qqmusic_search_songs(&raw) {
                    if s.id != hit.0 {
                        extra_ids.push(s.id);
                    }
                }
                found = Some(hit);
                break;
            }
        }
    }
    let Some((song_id, name, singer)) = found else {
        return Err(format!("在 QQ 音乐曲库里没搜到「{}」", q));
    };
    // Explicit user song request ALWAYS overrides daily no-repeat!
    grant_explicit_music_replay(Some(&name), 15);
    let lang = infer_song_language(&name, &singer);
    record_random_deck_current(QueuedSong {
        id: song_id.clone(),
        name: name.clone(),
        singer: singer.clone(),
        language: lang,
        added_at: 0,
    });
    // Use single-ID launch directly (QQMusic /playbysongid only enqueues id_0 anyway);
    // ImmersiveDeck's own random queue automatically takes over when the song ends or Next is pressed!
    let _ = extra_ids;
    play_qqmusic_by_song_id(&song_id)?;

    if singer.is_empty() {
        Ok(format!("《{}》", name))
    } else {
        Ok(format!("《{}》- {}", name, singer))
    }
}

pub fn run_desktop_control(action: &str, value: Option<&str>) -> Result<String, String> {
    let act = action.trim().to_ascii_lowercase();
    match act.as_str() {
        "set_volume" => {
            let pct: u8 = value
                .and_then(|v| v.trim().trim_end_matches('%').parse::<u8>().ok())
                .unwrap_or(50)
                .min(100);
            let actual = set_master_volume_percent(pct)?;
            Ok(format!("音量已精准调到 {}%", actual))
        }
        "volume_up" => {
            let actual = adjust_master_volume_delta(12)?;
            Ok(format!("音量已调高至 {}%", actual))
        }
        "volume_down" => {
            let actual = adjust_master_volume_delta(-12)?;
            Ok(format!("音量已调低至 {}%", actual))
        }
        "mute" => {
            let _ = set_master_mute(Some(true))?;
            Ok("系统已静音".into())
        }
        "unmute" => {
            let _ = set_master_mute(Some(false))?;
            Ok("已取消静音".into())
        }
        "dark_mode" | "night_mode" => {
            let ps = r#"Set-ItemProperty -Path 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name AppsUseLightTheme -Value 0 -Type DWord; Set-ItemProperty -Path 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name SystemUsesLightTheme -Value 0 -Type DWord"#;
            let _ = run_script_tool_ps(ps);
            Ok("已为你切换 Windows 暗黑夜间模式".into())
        }
        "light_mode" | "day_mode" => {
            let ps = r#"Set-ItemProperty -Path 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name AppsUseLightTheme -Value 1 -Type DWord; Set-ItemProperty -Path 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name SystemUsesLightTheme -Value 1 -Type DWord"#;
            let _ = run_script_tool_ps(ps);
            Ok("已为你切换 Windows 浅色日间模式".into())
        }
        "night_light" => {
            launch_target("ms-settings:nightlight", None)?;
            Ok("已打开护眼夜间模式设置".into())
        }
        "set_brightness" => {
            let lvl: u32 = value
                .and_then(|v| v.trim().trim_end_matches('%').parse::<u32>().ok())
                .unwrap_or(15)
                .min(100);
            crate::display_ctrl::set_brightness_auto(lvl)
        }
        "brightness_up" => crate::display_ctrl::adjust_brightness_auto(10),
        "brightness_down" => crate::display_ctrl::adjust_brightness_auto(-10),
        "battery" => {
            let st = crate::window_mgr::query_deck_system_status();
            if let Some(pct) = st.battery_pct {
                Ok(format!(
                    "当前电量 {}%{}",
                    pct,
                    if st.charging { "（正在充电）" } else { "" }
                ))
            } else {
                Ok("正在使用交流电源".into())
            }
        }
        "screenshot" => {
            let ps = r#"Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; $bmp=New-Object System.Drawing.Bitmap $b.Width,$b.Height; $g=[System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Left,$b.Top,0,0,$bmp.Size); $p=Join-Path ([Environment]::GetFolderPath('Desktop')) ("Screenshot_" + (Get-Date -Format 'yyyyMMdd_HHmmss') + ".png"); $bmp.Save($p); [System.Windows.Forms.Clipboard]::SetImage($bmp); $g.Dispose(); $bmp.Dispose(); Write-Output $p"#;
            run_script_tool_ps(ps).map(|_| "已截屏保存到桌面并复制到剪贴板".into())
        }
        other => Err(format!("暂不支持的桌面控制动作: {}", other)),
    }
}

pub fn open_system_action(action: &str) -> Result<String, String> {
    match action.trim().to_ascii_lowercase().as_str() {
        "explorer" | "files" => {
            launch_target("explorer.exe", None)?;
            Ok("已打开文件资源管理器".into())
        }
        "settings" => {
            launch_target("ms-settings:", None)?;
            Ok("已打开 Windows 系统设置".into())
        }
        "display" => {
            launch_target("ms-settings:display", None)?;
            Ok("已打开显示与刷新率设置".into())
        }
        "sound" => {
            launch_target("ms-settings:sound", None)?;
            Ok("已打开声音与音频设备设置".into())
        }
        "bluetooth" => {
            launch_target("ms-settings:bluetooth", None)?;
            Ok("已打开蓝牙与设备设置".into())
        }
        "network" | "wifi" => {
            launch_target("ms-settings:network", None)?;
            Ok("已打开网络与 Internet 设置".into())
        }
        "apps" => {
            launch_target("ms-settings:appsfeatures", None)?;
            Ok("已打开已安装应用管理".into())
        }
        "storage" => {
            launch_target("ms-settings:storagesense", None)?;
            Ok("已打开存储空间管理".into())
        }
        "taskmgr" => {
            launch_target("taskmgr.exe", None)?;
            Ok("已打开任务管理器".into())
        }
        "diskmgmt" => {
            launch_target("diskmgmt.msc", None)?;
            Ok("已打开磁盘管理".into())
        }
        "control" => {
            launch_target("control.exe", None)?;
            Ok("已打开经典控制面板".into())
        }
        "powershell" => {
            launch_target(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", None)?;
            Ok("已打开 PowerShell 终端".into())
        }
        "powershell_admin" | "ps_admin" => {
            crate::launcher::launch_target_elevated(
                r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
                None,
            )?;
            Ok("已请求以管理员身份打开 PowerShell".into())
        }
        "cmd" => {
            launch_target(r"C:\Windows\System32\cmd.exe", None)?;
            Ok("已打开 CMD 命令行".into())
        }
        "cmd_admin" => {
            crate::launcher::launch_target_elevated(r"C:\Windows\System32\cmd.exe", None)?;
            Ok("已请求以管理员身份打开 CMD 命令行".into())
        }
        "lock" => {
            unsafe {
                let _ = LockWorkStation();
            }
            Ok("已锁屏".into())
        }
        "sleep" | "suspend" => {
            // Dynamically call PowrProf.dll::SetSuspendState(FALSE, FALSE, FALSE) for true Sleep (S0ix/S3, never unintended Hibernate)
            let ok = unsafe {
                use windows::core::s;
                use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
                if let Ok(hmod) = LoadLibraryA(s!("powrprof.dll")) {
                    if let Some(proc_fn) = GetProcAddress(hmod, s!("SetSuspendState")) {
                        let f: unsafe extern "system" fn(i32, i32, i32) -> u8 =
                            std::mem::transmute(proc_fn);
                        f(0, 0, 0) != 0
                    } else {
                        false
                    }
                } else {
                    false
                }
            };
            if ok {
                Ok("电脑已进入睡眠模式".into())
            } else {
                Command::new("rundll32.exe")
                    .args(["powrprof.dll,SetSuspendState", "0,1,0"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn()
                    .map_err(|e| format!("进入睡眠失败: {}", e))?;
                Ok("电脑正在进入睡眠模式".into())
            }
        }
        "restart" | "reboot" => {
            Command::new("shutdown.exe")
                .args(["/r", "/t", "0"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("重启命令执行失败: {}", e))?;
            Ok("正在重启电脑...".into())
        }
        "shutdown" | "poweroff" => {
            Command::new("shutdown.exe")
                .args(["/s", "/t", "0"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("关机命令执行失败: {}", e))?;
            Ok("正在关闭电脑...".into())
        }
        other => Err(format!("未知的系统功能入口: {}", other)),
    }
}

pub fn synthesize_cyber_tts(data_dir: &Path, text: &str, voice: &str) -> Option<String> {
    let clean = text.trim();
    if clean.is_empty() {
        return None;
    }
    let py = resolve_python_exe()?;

    let tts_dir = data_dir.join("assets").join("tts");
    let _ = fs::create_dir_all(&tts_dir);
    let ts = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let out_mp3 = tts_dir.join(format!("speech_{}.mp3", ts));
    // Clean older TTS temp files cleanly
    if let Ok(rd) = fs::read_dir(&tts_dir) {
        for e in rd.flatten() {
            let _ = fs::remove_file(e.path());
        }
    }
    let chosen_voice = if voice.trim().is_empty() {
        "zh-CN-XiaoyiNeural"
    } else {
        voice.trim()
    };
    let status = Command::new(py)
        .args([
            "-m",
            "edge_tts",
            "--voice",
            chosen_voice,
            "--rate",
            "+8%",
            "--text",
            clean,
            "--write-media",
            &out_mp3.to_string_lossy(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .ok()?;
    if status.success() && out_mp3.is_file() {
        Some(out_mp3.to_string_lossy().to_string())
    } else {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellStrategy {
    pub engine: String,
    pub shell: String,
    pub command: String,
    pub explanation: String,
    /// "safe" | "caution" | "danger"
    pub risk: String,
    pub safety_notes: String,
    #[serde(default)]
    pub strategy_steps: Vec<String>,
}

pub fn find_gemini_cli() -> Option<PathBuf> {
    if let Ok(appdata) = std::env::var("APPDATA") {
        for name in ["gemini.cmd", "gemini.exe"] {
            let cand = PathBuf::from(&appdata).join("npm").join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    for name in ["gemini.cmd", "gemini.exe", "gemini"] {
        let cand = PathBuf::from(name);
        if Command::new(&cand)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return Some(cand);
        }
    }
    None
}

/// Deterministic local safety verifier that ALWAYS catches destructive Windows commands,
/// acting as a hard safety floor on top of Gemini's risk assessment.
pub fn classify_shell_command_risk(command: &str) -> &'static str {
    let low = command.trim().to_ascii_lowercase();
    let danger_patterns = [
        "format ", "diskpart", "bcdedit", "clear-disk", "initialize-disk",
        "rd /s", "rmdir /s", "del /f /s", "del /s /q", "rm -rf", "rm -fr",
        "remove-item -recurse -force", "remove-item -force -recurse",
        "reg delete", "cipher /w", "shutdown", "stop-computer", "restart-computer",
        "net user", "icacls c:\\windows", "takeown /f c:\\windows",
    ];
    if danger_patterns.iter().any(|p| low.contains(p)) {
        return "danger";
    }
    let caution_patterns = [
        "remove-item", "del ", "erase ", "rm ", "move-item", "mv ", "rename-item",
        "set-itemproperty", "reg add", "stop-process", "taskkill", "kill ",
        "netsh", "sc config", "sc stop", "npm cache clean", "pip uninstall", "winget uninstall",
    ];
    if caution_patterns.iter().any(|p| low.contains(p)) {
        return "caution";
    }
    "safe"
}

pub fn parse_shell_strategy_json(raw: &str, shell: &str, engine: &str) -> Result<ShellStrategy, String> {
    let trimmed = raw.trim();
    let stripped = if let Some(rest) = trimmed.strip_prefix("```json") {
        rest.trim().trim_end_matches("```").trim()
    } else if let Some(rest) = trimmed.strip_prefix("```") {
        rest.trim().trim_end_matches("```").trim()
    } else {
        trimmed
    };
    let slice = if let (Some(a), Some(b)) = (stripped.find('{'), stripped.rfind('}')) {
        if a <= b { &stripped[a..=b] } else { stripped }
    } else {
        stripped
    };
    let v: Value = serde_json::from_str(slice)
        .map_err(|_| format!("Gemini 返回格式无法解析，请重试（原始输出：{}）", trimmed.chars().take(120).collect::<String>()))?;

    let command = v
        .get("command")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if command.is_empty() {
        return Err("Gemini 未生成可执行命令，请补充更具体的描述".into());
    }
    let explanation = v
        .get("explanation")
        .and_then(|x| x.as_str())
        .unwrap_or("已按安全最小权限原则生成命令")
        .trim()
        .to_string();
    let model_risk = v
        .get("risk")
        .and_then(|x| x.as_str())
        .unwrap_or("safe")
        .trim()
        .to_ascii_lowercase();
    let local_risk = classify_shell_command_risk(&command);
    let risk = if local_risk == "danger" || model_risk == "danger" {
        "danger".to_string()
    } else if local_risk == "caution" || model_risk == "caution" {
        "caution".to_string()
    } else {
        "safe".to_string()
    };
    let mut safety_notes = v
        .get("safety_notes")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if local_risk == "danger" && !safety_notes.contains("高危") {
        safety_notes = format!("【高危预警】本地安全规则检测到潜在破坏性命令，请务必仔细核对！{}", safety_notes);
    } else if safety_notes.is_empty() {
        safety_notes = if risk == "safe" {
            "只读查询命令，不会修改或删除任何系统文件。".into()
        } else {
            "请确认命令作用范围后再点击执行。".into()
        };
    }
    let strategy_steps: Vec<String> = v
        .get("strategy_steps")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|s| s.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .take(4)
                .collect()
        })
        .unwrap_or_default();

    Ok(ShellStrategy {
        engine: engine.to_string(),
        shell: shell.to_string(),
        command,
        explanation,
        risk,
        safety_notes,
        strategy_steps,
    })
}

/// Translates Chinese natural language into a safe, audited Windows PowerShell/CMD execution strategy
/// strictly powered by Gemini (`gemini` CLI if installed, otherwise Antigravity `agy` CLI in read-only `--mode plan`!).
pub fn translate_nl_to_shell_strategy(
    shell: &str,
    chinese_intent: &str,
    cwd: &str,
) -> Result<ShellStrategy, String> {
    let sh_name = if shell.eq_ignore_ascii_case("cmd") {
        "Windows CMD"
    } else {
        "Windows PowerShell 5.1"
    };
    let prompt = format!(
        r#"你是资深 Windows 系统安全工程师。用户希望在 {}（当前目录：{}）里完成一个中文需求。
【严禁调用任何工具，严禁自己执行命令，只做策略分析并输出严格 JSON】。
请将用户需求转化为最安全、最小权限、不会损坏系统的单行可执行命令与安全评估。
若用户请求涉及危险破坏操作（格式化、删除系统目录、清空磁盘等），把 risk 标为 "danger" 并尽量提供只读预览命令（如 -WhatIf 或仅列出文件）。

用户中文需求：{}

严格只输出一个 JSON 对象（不要多余说明）：
{{
  "command": "精确的单行安全命令",
  "explanation": "一句通俗中文解释这条命令具体做什么",
  "risk": "safe 或 caution 或 danger",
  "safety_notes": "说明为什么安全或需要注意什么",
  "strategy_steps": ["策略步骤1", "策略步骤2"]
}}"#,
        sh_name,
        if cwd.trim().is_empty() { "~" } else { cwd.trim() },
        chinese_intent.trim()
    );

    // 1. Prefer official `gemini` CLI if installed on this machine
    if let Some(gemini_bin) = find_gemini_cli() {
        let out = Command::new(gemini_bin)
            .args(["-p", &prompt])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("启动 gemini CLI 失败: {}", e))?;
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        if !text.trim().is_empty() {
            return parse_shell_strategy_json(&text, shell, "Gemini CLI");
        }
    }

    // 2. Fallback to Antigravity `agy` CLI (Gemini engine) in strict read-only `--mode plan`!
    let Some(agy_bin) = find_agy_cli() else {
        return Err("未检测到 gemini CLI 或 agy CLI，请先安装 @google/gemini-cli 或 Antigravity CLI".into());
    };
    let out = Command::new(agy_bin)
        .args(["-p", &prompt, "--mode", "plan", "--output-format", "stream-json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("启动 Antigravity Gemini 引擎失败: {}", e))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut final_resp = String::new();
    for line in stdout.lines() {
        if let Ok(val) = serde_json::from_str::<Value>(line.trim()) {
            if val.get("event").and_then(|v| v.as_str()) == Some("result") {
                if let Some(r) = val.pointer("/result/response").and_then(|v| v.as_str()) {
                    final_resp = r.to_string();
                }
            }
        }
    }
    if final_resp.trim().is_empty() {
        return Err("Gemini 策略引擎未返回有效内容，请稍后再试".into());
    }
    parse_shell_strategy_json(&final_resp, shell, "Gemini (Antigravity CLI)")
}

/// Decodes Windows console stdout/stderr bytes cleanly: accepts valid UTF-8 first,
/// and falls back to native Win32 CP_ACP (GBK/CP936 on zh-CN Windows) so localized `cmd.exe`
/// messages like `拒绝访问。` NEVER turn into mojibake!
pub fn decode_windows_console_bytes(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    extern "system" {
        fn MultiByteToWideChar(
            code_page: u32,
            dw_flags: u32,
            lp_multi_byte_str: *const u8,
            cb_multi_byte: i32,
            lp_wide_char_str: *mut u16,
            cch_wide_char: i32,
        ) -> i32;
    }
    let decode_with_cp = |cp: u32, flags: u32| -> Option<String> {
        unsafe {
            let len_i32 = bytes.len().min(i32::MAX as usize) as i32;
            let needed = MultiByteToWideChar(cp, flags, bytes.as_ptr(), len_i32, std::ptr::null_mut(), 0);
            if needed > 0 {
                let mut wide = vec![0u16; needed as usize];
                let written = MultiByteToWideChar(cp, flags, bytes.as_ptr(), len_i32, wide.as_mut_ptr(), needed);
                if written > 0 {
                    return Some(String::from_utf16_lossy(&wide[..written as usize]));
                }
            }
        }
        None
    };
    const CP_GBK: u32 = 936;
    const MB_ERR_INVALID_CHARS: u32 = 0x0000_0008;
    // Try strict GBK (CP936) first when non-UTF8 bytes decode cleanly into CJK text (works on both zh-CN & en-US Windows!)
    if let Some(gbk) = decode_with_cp(CP_GBK, MB_ERR_INVALID_CHARS) {
        if gbk.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c) || ('\u{3000}'..='\u{303F}').contains(&c)) {
            return gbk;
        }
    }
    if let Some(acp) = decode_with_cp(0, 0) {
        return acp;
    }
    String::from_utf8_lossy(bytes).to_string()
}

/// Directly sends WinRT SMTC `TryPauseAsync` / `TryPlayAsync` to active music/media sessions
/// (such as QQMusic, CloudMusic, Spotify, Edge) so pausing works 100% reliably even while
/// inside fullscreen games or when another app stole global media-key focus!
pub fn smtc_direct_media_control(action: &str) -> bool {
    let want_pause = action.eq_ignore_ascii_case("pause");
    let want_play = action.eq_ignore_ascii_case("play") || action.eq_ignore_ascii_case("resume");
    if !want_pause && !want_play {
        return false;
    }
    let ps_cmd = if want_pause {
        r#"Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Await($WinRtTask, $ResultType) { $t = $asTaskGeneric.MakeGenericMethod($ResultType).Invoke($null, @($WinRtTask)); $t.Wait(-1) | Out-Null; $t.Result }
[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager,Windows.Media.Control,ContentType=WindowsRuntime] | Out-Null
$mgr = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$ok = $false
foreach ($s in @($mgr.GetSessions())) {
    if (-not $s) { continue }
    $app = [string]$s.SourceAppUserModelId
    if ($app -match 'ImmersiveDeck|msedgewebview2') { continue }
    try {
        if ($s.GetPlaybackInfo().PlaybackStatus.ToString() -eq 'Playing') {
            if (Await ($s.TryPauseAsync()) ([bool])) { $ok = $true }
        }
    } catch {}
}
if ($ok) { Write-Output 'SMTC_OK' }"#
    } else {
        r#"Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Await($WinRtTask, $ResultType) { $t = $asTaskGeneric.MakeGenericMethod($ResultType).Invoke($null, @($WinRtTask)); $t.Wait(-1) | Out-Null; $t.Result }
[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager,Windows.Media.Control,ContentType=WindowsRuntime] | Out-Null
$mgr = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$ok = $false
$sessions = @($mgr.GetSessions())
$picked = $sessions | Where-Object { $_ -and ([string]$_.SourceAppUserModelId -match 'QQMusic|CloudMusic|Spotify|KuGou|KuWo|NetEase|Music') } | Select-Object -First 1
if (-not $picked) { $picked = $sessions | Where-Object { $_ -and ([string]$_.SourceAppUserModelId -notmatch 'ImmersiveDeck|msedgewebview2') } | Select-Object -First 1 }
if ($picked) {
    try { if (Await ($picked.TryPlayAsync()) ([bool])) { $ok = $true } } catch {}
}
if ($ok) { Write-Output 'SMTC_OK' }"#
    };
    Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps_cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("SMTC_OK"))
        .unwrap_or(false)
}

pub fn run_embedded_shell(shell: &str, cmd: &str, cwd: &str) -> (bool, String, String) {
    let trimmed = cmd.trim();
    let cur_dir = if !cwd.trim().is_empty() && Path::new(cwd).is_dir() {
        PathBuf::from(cwd)
    } else {
        std::env::var("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(r"C:\"))
    };

    if trimmed.is_empty() {
        return (true, String::new(), cur_dir.to_string_lossy().to_string());
    }

    // Handle bare `cd <path>` or `Set-Location <path>` so working directory persists cleanly!
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower
        .strip_prefix("cd ")
        .or_else(|| lower.strip_prefix("set-location "))
    {
        let raw_arg = &trimmed[trimmed.len() - rest.len()..];
        let target_str = raw_arg.trim().trim_matches('"').trim_matches('\'');
        let next_dir = if target_str == "~" {
            std::env::var("USERPROFILE").map(PathBuf::from).unwrap_or(cur_dir.clone())
        } else {
            let p = PathBuf::from(target_str);
            if p.is_absolute() { p } else { cur_dir.join(p) }
        };
        return match fs::canonicalize(&next_dir) {
            Ok(canon) => {
                let s = canon.to_string_lossy().trim_start_matches(r"\\?\").to_string();
                (true, format!("目录已切换至 {}", s), s)
            }
            Err(_) => (
                false,
                format!("找不到路径: {}", target_str),
                cur_dir.to_string_lossy().to_string(),
            ),
        };
    }

    let output_res = if shell.eq_ignore_ascii_case("cmd") {
        let wrapped = format!("chcp 65001 >nul & {}", trimmed);
        Command::new("cmd.exe")
            .args(["/C", &wrapped])
            .current_dir(&cur_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    } else {
        let wrapped = format!(
            "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; {}",
            trimmed
        );
        Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &wrapped])
            .current_dir(&cur_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    };

    let cwd_out = cur_dir.to_string_lossy().to_string();
    match output_res {
        Ok(out) => {
            let stdout = decode_windows_console_bytes(&out.stdout).trim_end().to_string();
            let stderr = decode_windows_console_bytes(&out.stderr).trim_end().to_string();
            let combined = match (stdout.is_empty(), stderr.is_empty()) {
                (false, true) => stdout,
                (true, false) => stderr,
                (false, false) => format!("{}\n{}", stdout, stderr),
                (true, true) => "✓ 执行完成（无输出）".to_string(),
            };
            (out.status.success(), combined, cwd_out)
        }
        Err(e) => (false, format!("命令启动失败: {}", e), cwd_out),
    }
}

pub fn run_script_tool_ps(command_ps: &str) -> Result<String, String> {
    let wrapped = format!(
        "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; {}",
        command_ps
    );
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &wrapped])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("脚本启动失败: {}", e))?;
    let stdout = decode_windows_console_bytes(&out.stdout).trim().to_string();
    let stderr = decode_windows_console_bytes(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(if stdout.is_empty() {
            "脚本执行完成".into()
        } else {
            stdout
        })
    } else {
        Err(if stderr.is_empty() {
            format!("脚本返回非零退出码 ({:?})", out.status.code())
        } else {
            stderr
        })
    }
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn winhttp_post_json(raw_url: &str, api_key: &str, json_body: &str) -> Result<String, String> {
    let parsed = Url::parse(raw_url).map_err(|e| format!("API 地址无效: {}", e))?;
    let is_https = parsed.scheme() == "https";
    let host = parsed.host_str().ok_or("缺少主机名")?;
    let port = parsed.port_or_known_default().unwrap_or(if is_https { 443 } else { 80 });
    let mut path_q = parsed.path().to_string();
    if let Some(q) = parsed.query() {
        path_q.push('?');
        path_q.push_str(q);
    }

    unsafe {
        let ua = wide_z("ImmersiveDeck/2.0");
        let h_session = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return Err("WinHttpOpen 失败".into());
        }
        let _ = WinHttpSetTimeouts(h_session, 6000, 6000, 15000, 30000);

        let host_w = wide_z(host);
        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), port, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err("无法连接到 AI 接口服务器".into());
        }

        let method_w = wide_z("POST");
        let path_w = wide_z(&path_q);
        let flags = if is_https { WINHTTP_FLAG_SECURE } else { Default::default() };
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
            "Content-Type: application/json\r\nAuthorization: Bearer {}\r\nx-opencode-session: imdeck-copilot-session-1\r\n",
            api_key.trim()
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
                if result_bytes.len() > 512 * 1024 {
                    break;
                }
            }
        } else {
            err_msg = Some("请求 AI 接口超时或网络不可达".into());
        }

        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);

        if let Some(e) = err_msg {
            return Err(e);
        }
        let body_text = String::from_utf8_lossy(&result_bytes).to_string();
        if !(200..300).contains(&status_code) {
            return Err(format!("AI 接口返回 HTTP {}: {}", status_code, &body_text.chars().take(240).collect::<String>()));
        }
        Ok(body_text)
    }
}

/// Strips raw model protocol / XML / DSML tool-call markup so internal tags NEVER leak to HUD or TTS.
pub fn sanitize_model_speech(raw: &str) -> String {
    let mut s = raw.to_string();
    // Cut everything starting from leaked DeepSeek DSML / XML tool tags
    for marker in [
        "<｜DSML｜",
        "<|DSML|",
        "<|tool_calls",
        "<|tool_call",
        "<tool_call>",
        "<function_calls>",
        "<invoke ",
    ] {
        if let Some(pos) = s.find(marker) {
            s.truncate(pos);
        }
    }
    // Strip <think>...</think> blocks if any
    while let Some(a) = s.find("<think>") {
        if let Some(b) = s[a..].find("</think>") {
            s.replace_range(a..a + b + "</think>".len(), "");
        } else {
            s.truncate(a);
            break;
        }
    }
    s.trim().to_string()
}

/// Recovers executable `AiPlanStep`s when a DeepSeek model emits `<｜DSML｜calls><｜DSML｜invoke ...>`
/// XML markup instead of our JSON schema (works even when the output was truncated mid-tag!).
fn parse_dsml_tool_calls(raw: &str) -> Option<AiPlanResponse> {
    if !raw.contains("DSML") && !raw.contains("<invoke ") {
        return None;
    }
    // Normalize full-width vertical bar `｜` (U+FF5C) to ASCII `|` for uniform parsing
    let norm = raw.replace('｜', "|");
    let mut steps: Vec<AiPlanStep> = Vec::new();
    let mut rest = norm.as_str();

    while let Some(inv_pos) = rest.find("invoke name=\"") {
        let after_name = &rest[inv_pos + "invoke name=\"".len()..];
        let Some(name_end) = after_name.find('"') else {
            break;
        };
        let tool = after_name[..name_end].trim().to_string();
        let body_start = after_name[name_end..].find('>').map(|i| name_end + i + 1).unwrap_or(after_name.len());
        let body_and_more = &after_name[body_start..];
        let (block, next_rest) = if let Some(close_pos) = body_and_more.find("</|DSML|invoke>") {
            (&body_and_more[..close_pos], &body_and_more[close_pos + "</|DSML|invoke>".len()..])
        } else if let Some(close_pos) = body_and_more.find("</invoke>") {
            (&body_and_more[..close_pos], &body_and_more[close_pos + "</invoke>".len()..])
        } else {
            (body_and_more, "")
        };

        let mut args = json!({});
        let mut label = String::new();
        let mut p_scan = block;
        while let Some(p_pos) = p_scan.find("parameter name=\"") {
            let after_p = &p_scan[p_pos + "parameter name=\"".len()..];
            let Some(pn_end) = after_p.find('"') else {
                break;
            };
            let pname = after_p[..pn_end].trim();
            let Some(gt) = after_p[pn_end..].find('>') else {
                break;
            };
            let val_start = &after_p[pn_end + gt + 1..];
            let (pval, after_val) = if let Some(pe) = val_start.find("</|DSML|parameter>") {
                (&val_start[..pe], &val_start[pe + "</|DSML|parameter>".len()..])
            } else if let Some(pe) = val_start.find("</parameter>") {
                (&val_start[..pe], &val_start[pe + "</parameter>".len()..])
            } else {
                // Truncated parameter value at end of response
                (val_start, "")
            };
            let pval_trim = pval.trim();
            if pname == "args" {
                if let Ok(v) = serde_json::from_str::<Value>(pval_trim) {
                    args = v;
                }
            } else if pname == "label" {
                label = pval_trim.to_string();
            } else if !pname.is_empty() && !pval_trim.is_empty() {
                if let Value::Object(ref mut map) = args {
                    if let Ok(v) = serde_json::from_str::<Value>(pval_trim) {
                        map.insert(pname.to_string(), v);
                    } else {
                        map.insert(pname.to_string(), Value::String(pval_trim.to_string()));
                    }
                }
            }
            p_scan = after_val;
        }

        if !tool.is_empty() {
            let final_label = if label.is_empty() {
                format!("执行 {}", tool)
            } else {
                label
            };
            let kind = if tool == "delegate_to_antigravity" {
                "antigravity"
            } else if tool == "run_script_tool" {
                "script"
            } else {
                "builtin"
            };
            steps.push(AiPlanStep {
                tool,
                args,
                label: final_label,
                kind: kind.into(),
            });
        }
        rest = next_rest;
    }

    if steps.is_empty() {
        return None;
    }
    let prefix_speech = sanitize_model_speech(raw);
    let speech = if !prefix_speech.is_empty() {
        prefix_speech
    } else if steps.len() == 1 {
        format!("好的，已为你执行：{}。", steps[0].label)
    } else {
        "好的，已为你安排好操作并立即执行。".into()
    };

    Some(AiPlanResponse {
        reply_speech: speech,
        can_handle_locally: true,
        auto_execute: true,
        corrected_input: None,
        plan_steps: steps,
        antigravity_prompt: None,
        tone_style: None,
    })
}

/// Extracts and parses a structured `AiPlanResponse` from raw or markdown-fenced model output.
pub fn parse_ai_plan_json(raw_content: &str) -> AiPlanResponse {
    let trimmed = raw_content.trim();
    // 1. Recover cleanly if model emitted DeepSeek DSML / XML tool-call markup instead of JSON
    if trimmed.contains("DSML") || trimmed.contains("<invoke ") {
        if let Some(dsml_plan) = parse_dsml_tool_calls(trimmed) {
            return dsml_plan;
        }
    }

    let candidate = if let Some(start) = trimmed.find('{') {
        if let Some(end) = trimmed.rfind('}') {
            &trimmed[start..=end]
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    if let Ok(mut parsed) = serde_json::from_str::<AiPlanResponse>(candidate) {
        parsed.reply_speech = sanitize_model_speech(&parsed.reply_speech);
        if parsed.reply_speech.trim().is_empty() {
            parsed.reply_speech = if parsed.plan_steps.is_empty() {
                "收到，指挥官。".into()
            } else {
                format!("好的，已为你执行：{}。", parsed.plan_steps[0].label)
            };
        }
        for step in &mut parsed.plan_steps {
            if step.kind.is_empty() {
                step.kind = if step.tool == "delegate_to_antigravity" {
                    "antigravity".into()
                } else if step.tool == "run_script_tool" {
                    "script".into()
                } else {
                    "builtin".into()
                };
            }
        }
        return parsed;
    }

    // Graceful fallback if the model answered in plain text (never leak raw DSML / XML tags!)
    let safe_speech = sanitize_model_speech(trimmed);
    let final_speech = if safe_speech.is_empty() {
        "抱歉指挥官，刚才指令格式走偏了，麻烦再说一次我马上执行~".into()
    } else {
        safe_speech.chars().take(220).collect()
    };
    AiPlanResponse {
        reply_speech: final_speech,
        can_handle_locally: true,
        auto_execute: false,
        corrected_input: None,
        plan_steps: vec![],
        antigravity_prompt: None,
        tone_style: None,
    }
}

pub fn build_copilot_messages(
    system_prompt: &str,
    history: &[ChatTurn],
    user_input: &str,
) -> Vec<Value> {
    let mut messages = vec![json!({
        "role": "system",
        "content": system_prompt,
    })];
    let start = history.len().saturating_sub(16);
    for turn in &history[start..] {
        let role = match turn.role.trim() {
            "user" => "user",
            "assistant" => "assistant",
            _ => continue,
        };
        let content: String = turn.content.trim().chars().take(600).collect();
        if !content.is_empty() {
            messages.push(json!({
                "role": role,
                "content": content,
            }));
        }
    }
    messages.push(json!({
        "role": "user",
        "content": user_input,
    }));
    messages
}

pub fn copilot_builtin_tools_spec() -> &'static str {
    r#"可用内置工具列表：
1. switch_mode: args={"mode": "all"|"cinema"|"gaming"|"work"} —— 切换场景模式并自动隐藏无关窗口
2. open_web: args={"url": "https://...", "item_id": "可选已有卡片id或builtin-browser", "incognito": true|false} —— 无边框打开网页或搜索（搜词用 https://www.bing.com/search?q=...；支持单次无痕 incognito=true，若用户已开全局无痕会自动继承）
2.5. toggle_incognito_browser: args={"enabled": true|false} —— 开启或关闭全局无痕浏览模式（开启后主舱与赛博斯打开的所有网页均自动进入内存无痕模式，不留历史与 Cookie）
3. launch_app: args={"item_id": "卡片id"} —— 启动已有软件/游戏/终端
4. media_control: args={"action": "play_pause"|"next"|"prev"|"mute"|"vol_up"|"vol_down"} —— 控制 QQ音乐/系统音频
5. open_system: args={"action": "explorer"|"settings"|"display"|"sound"|"bluetooth"|"network"|"apps"|"storage"|"taskmgr"|"diskmgmt"|"control"|"powershell"|"cmd"|"lock"} —— 打开系统入口
6. manage_todo: args={"action": "add"|"complete", "text": "待办内容"} —— 添加或勾选完成待办
7. search_videos: args={"query": "关键词"} —— 打开本地录像馆并筛选
8. update_whitelist: args={"mode": "cinema"|"gaming"|"work", "action": "add"|"remove", "process": "进程名"} —— 调整白名单
9. run_script_tool: args={"script_id": "脚本id"} —— 执行已封装的本地脚本工具
10. delegate_to_antigravity: args={"prompt": "写给反重力的清晰完整中文任务指令", "resume_latest_app": false} —— 直连反重力 agy CLI 后台免确认自动执行并实时流式输出到 AI 领域；若用户说「续跑/继续反重力刚才的会话」，把 resume_latest_app 设为 true
11. restore_web_history: args={} —— 恢复上次退出/重启前未关闭的内置网页（或打开最近浏览的网页）
12. desktop_control: args={"action": "set_volume"|"volume_up"|"volume_down"|"mute"|"unmute"|"dark_mode"|"light_mode"|"night_light"|"set_brightness"|"brightness_up"|"brightness_down"|"focus_window"|"close_window"|"snap_left"|"snap_right"|"maximize_window"|"battery"|"screenshot", "value": "可选参数如音量/亮度数字(0-100)或窗口关键词(如 哔哩哔哩/微信)"} —— 1毫秒原生底层精准控制音量百分比、静音、暗黑模式、屏幕亮度、分屏贴左/贴右/最大化/切/关任意窗口、查电量、截屏
13. gui_operate: args={"goal": "清晰具体的中文桌面界面操作目标"} —— 调用内置 cua-driver 后台无打扰引擎操作微信、浏览器等任意桌面软件内部控件
14. play_song: args={"query": "歌名 或 歌手 歌名（如 周杰伦 晴天；点外语/韩文歌请填原语歌名如 환청，切勿包含「那首歌」「韩文歌曲」等词）"} —— 0.2秒后台静默直连 QQ音乐曲库瞬间播放指定歌曲
14.5. resume_music: args={"return_back": true|false} —— 自动暂停其他视频声源，恢复/启动 QQ音乐播放，并在 return_back=true 时切回原界面
15. switch_audio_device: args={"target": "耳机"|"音响"|"笔记本"|"显示器"|设备名关键词} —— 10毫秒原生底层秒切系统声音输出设备
16. toggle_top_hud: args={"enabled": true|false, "theme": "可选 auto|cyan|violet|amber|emerald|ink"} —— 开启/关闭右上角游戏与桌面顶层任务悬浮窗
17. open_nexus: args={"tab": "quick"|"display"|"ai"|"wallpapers"|"appearance"|"tools"} —— 展开战略中枢 NEXUS（如用户说「打开我的中枢」「打开显示器设置」「打开语音中台」）
18. fire_turret: args={"slot": 1, "prompt": "对该炮塔下达的清晰指令"} —— 锁定指定编号炮塔（1=主炮塔，2=突击炮塔）免确认开火续跑
19. switch_voice_pack: args={"pack_id": "lively_daily"|"queen_nvguo"|"wukong_sage"|"cyberus_tactical"|"yunxi_anime"|"yunjian_mech"|"xiaoyi_cyber"|"xiaoxiao_warm"|"liaoning_fun"|"shaanxi_epic"} —— 切换赛博斯语音包（元气搭子/女儿国国王/孙悟空等）
20. update_preferences: args={"kind": "set_name"|"add_alias"|"set_user_title", "value": "纯净的新名字或新称呼（不含标点或语气词）"} —— 语义理解用户各种自由改名/加唤醒别名/改称呼表达（如「赛博斯太拗口了，以后喊你小瑞好不好」→ set_name="小瑞"；「再给你起个小名叫团子」→ add_alias="团子"；「以后叫我大圣」→ set_user_title="大圣"），实时热更新唤醒词并自动启用全拼音同音与模糊音唤醒
21. set_alarm: args={"delay_secs": 300, "label": "提醒事项", "time_display": "5分钟后"} —— 设置语音定时闹钟（响铃自动强制切音响/外放）
22. dismiss_alarm: args={} —— 关闭当前正在响铃的闹钟
23. toggle_always_listen: args={"enabled": true|false} —— 开启/关闭常驻免按键语音唤醒监听
24. toggle_cyberus_orb: args={"enabled": true|false, "corner": "可选 top_left|top_right|bottom_left|bottom_right"} —— 显示/隐藏或移动桌面自适应悬浮微球位置
25. nudge_overlay: args={"target": "hud"|"voice"|"orb", "dx": 0, "dy": 54, "reset": false} —— 微调右上角悬浮窗/语音浮层/悬浮球的屏幕位置偏移
26. search_web_history: args={"query": "可选关键词，如 仙逆 / 雪中悍刀行 4 / 腾讯视频；留空则打开完整历史面板", "open_mode": "builtin|edge", "open_panel": false} —— 检索主舱完整浏览历史（含腾讯视频/B站/抖音各集追剧足迹），找到后直接内置打开或用 Edge 4K 影院续播；留空则展开主舱历史记录面板
27. display_control: args={"action": "set_refresh_rate"|"set_resolution"|"apply_style"|"set_vcp"|"restore_baseline"|"open_panel", "hz": 120, "width": 3840, "height": 2160, "query": "极暗微暖|暗室影院|电竞通透|标准 sRGB|自定义风格名", "code": 18, "value": 54} —— 直控外接显示器（如 AOC U27G4）硬件 DDC/CI 参数（对比度/锐度/色温/RGB/场景/输入源）、秒切刷新率与分辨率、一键切换或还原屏幕视觉风格、打开 NEXUS 显示器设置页
28. calendar_action: args={"action": "open"|"query_upcoming"|"add", "name": "人物或纪念日名称(如老妈)", "raw_date": "YYYY-MM-DD(如1972-08-15)", "input_calendar": "solar"|"lunar", "celebrate_mode": "lunar"|"solar"|"both", "kind": "birthday"|"anniversary"|"event", "orig_is_leap": false, "remind_days": 3} —— 操作内置公历/农历万年历与生日管家：打开日历、查询即将过生/纪念日列表，或直接添加生日/纪念日并自动换算今年公历与农历标注（禁止只记普通待办敷衍，只要用户提到记生日/纪念日并给出日期就直接用 action="add"！）"#
}

const BUILTIN_GAMING_KNOWLEDGE_BASE: &str = r#"【内置电竞与游戏专属知识库 · 用户常玩：无畏契约 (VALORANT) & 英雄联盟 (LOL)】
- 玩家设备与常玩档案：用户主力玩「无畏契约（打瓦 / VALORANT）」和「英雄联盟（LOL / 撸啊撸）」，均已装在桌面卡片/WeGame 中；主屏支持高刷电竞模式（1080P@320Hz / 4K@160Hz 双模）。
- 无畏契约 (VALORANT) 知识库：
  · 4大定位与特工：决斗（捷风 Jett / 雷兹 Raze / 霓虹 Neon / 夜露 Yoru / 芮娜 Reyna / 壹决 Iso / 不死鸟 Phoenix / 幻棱 Waylay）；先锋（猎枭 Sova / 斯凯 Skye / 铁臂 Breach / KO / 黑梦 Fade / 盖可 Gekko / 钛狐 Tejo）；控场/烟位（幽影 Omen / 炼狱 Brimstone / 蝰蛇 Viper / 星礈 Astra / 海神 Harbor / 暮蝶 Clove）；哨卫（贤者 Sage / 零 Cypher / 奇乐 Killjoy / 尚勃勒 Chamber / 钢锁 Deadlock / 维斯 Vyse）。
  · 主流枪械与经济：手枪（标配 / 鬼魅 / 正义）、冲锋（骇灵 / 蜂刺）、步枪（狂徒 Vandal 2900 全距离爆头160一枪死 / 幻影 Phantom 2900 消音高射速近距156 / 戍卫 Guardian）、狙击（冥驹 Operator 4700 大狙 / 莽侠 Outlaw 2400 / 飞将 Marshal）；经济节奏（手枪局 / 奖励局 / ECO存钱局 / 半起 / 强起 / 发枪 / 起大狙）。
  · 地图与战术黑话：亚海悬城(Ascent) / 源工重镇(Bind) / 隐世修所(Haven) / 霓虹町(Split) / 森寒冬港(Icebox) / 微风岛屿(Breeze) / 深海明珠(Pearl) / 莲华古城(Lotus) / 日落之城(Sunset) / 幽邃地窟(Abyss) / 裂变峡谷(Fracture)；常见术语：急停、预瞄、干拉、架过点、静音步、控图、补枪、拉枪线、下包/拆包/假拆、残局 1vN、准星代码、夜市(黑市折扣皮肤)、紫金/掠夺/混沌/离子/奇点/盖亚套装、瓦学弟。
  · 赛事与明星：VCT CN / 全球冠军赛 / 大师赛；EDG（ZmjjKK 康康 / CHICHOO / Nobody / Smoggy / S1Mon）、FPX、TE、BLG、DRG。
- 英雄联盟 (League of Legends / LOL) 知识库：
  · 模式：单双排 / 灵活组排 / 极地大乱斗(ARAM) / 无限火力 / 斗魂竞技场 / 云顶之弈(TFT)。
  · 5位置与机制：上单 / 打野 / 中单 / 下路 ADC / 辅助；补刀、控线、回推线、卡线、塔皮镀层、虚空巢虫、峡谷先锋、元素小龙(火/土/风/水/海克斯/炼金)、龙魂、远古龙、纳什男爵(大龙)、4-1单带分推、TP绕后、视野真眼扫描、出装符文与对线 Counter 克制关系。
  · 高频英雄与外号：盲僧(瞎子/李青)、亚索(托儿索)、永恩、劫、阿狸(狐狸)、刀妹(艾瑞莉娅)、青钢影、诺手、盖伦、卡莎、金克丝、伊泽瑞尔(EZ)、薇恩(VN)、烬、厄斐琉斯、阿卡丽、塞拉斯、佛耶戈、发条、沙皇、锤石、泰坦、璐璐、悠米(猫)。
  · 赛事与战队：LPL / LCK / MSI / 全球总决赛(S赛)；BLG、TES、JDG、WBG、IG、LNG、T1、Gen.G、HLE；Faker、Bin、Knight、JackeyLove、TheShy、Uzi、Chovy。
- 游戏场景语音纠错与搜索直达规则：
  · 离线语音常把「无畏契约」误听为「维修你 / 无位契约 / 无畏企业 / 无为 / 打娃」，把「英雄联盟」误听为「英雄连盟 / 英雄联萌」；只要语境涉及游戏、视频、抖音、B站、直播、教学、集锦、攻略，必须自动纠错为「无畏契约」或「英雄联盟」并填入 corrected_input！
  · 当用户说「帮我看看抖音/B站有没有无畏契约 / 搜一下英雄联盟教学 / 看康康集锦」时，直接使用 `open_web` 打开带正确关键词的搜索页（抖音：`https://www.douyin.com/search/<关键词>`；B站：`https://search.bilibili.com/all?keyword=<关键词>`），并附带 `"pause_other_audio": true` 自动暂停背景音乐！"#;

/// Loads the built-in VALORANT + LoL knowledge base and merges any custom user notes from
/// `%LOCALAPPDATA%\ImmersiveDeck\knowledge_base.md` (creating a starter template if absent).
pub fn load_gaming_knowledge_base(data_dir: Option<&Path>) -> String {
    let mut kb = BUILTIN_GAMING_KNOWLEDGE_BASE.to_string();
    let Some(dir) = data_dir else {
        return kb;
    };
    let custom_path = dir.join("knowledge_base.md");
    if !custom_path.is_file() {
        let _ = fs::create_dir_all(dir);
        let starter = "# 赛博斯个人知识库（可随时编辑，每次对话自动生效）\n\n\
## 我的游戏偏好\n\
- 主玩游戏：无畏契约 (VALORANT)、英雄联盟 (LOL)\n\
- 常用位置 / 特工 / 英雄：（可自行补充，如：捷风 / 幽影 / 亚索 / 盲僧）\n\
- 常用准星代码 / 主播 / 好友外号：（可自行补充）\n";
        let _ = fs::write(&custom_path, starter);
    }
    if let Ok(raw) = fs::read_to_string(&custom_path) {
        let trimmed: String = raw.trim().chars().take(2400).collect();
        if !trimmed.is_empty() {
            kb.push_str("\n\n【用户自定义补充知识库 (knowledge_base.md)】\n");
            kb.push_str(&trimmed);
        }
    }
    kb
}

pub fn request_ai_plan(
    api_base_url: &str,
    api_key: &str,
    model: &str,
    user_input: &str,
    history: &[ChatTurn],
    pending_plan_summary: Option<&str>,
    cfg: &AppConfig,
    running_titles: &[String],
    turrets_summary: &str,
) -> Result<AiPlanResponse, String> {
    if api_key.trim().is_empty() {
        return Err("请先在控制中心 -> 语音与 AI 中填入 OpenCode API Key".into());
    }
    let endpoint = format!("{}/chat/completions", api_base_url.trim_end_matches('/'));

    let cards_summary: Vec<String> = cfg
        .items
        .iter()
        .filter(|i| !i.hidden)
        .map(|i| format!("{} (id={}, kind={:?})", i.title, i.id, i.kind))
        .collect();
    let scripts_summary: Vec<String> = cfg
        .script_tools
        .iter()
        .map(|s| format!("id={}, name={}, desc={}", s.id, s.name, s.description))
        .collect();
    let pending_ctx = pending_plan_summary
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("无");
    let hotwords_ctx = if cfg.settings.ai.hotwords.is_empty() {
        "Antigravity, DeepSeek, OpenCode, Claude, Gemini, MCP, Skill, Agent, Subagent, Prompt, Token, RAG, LLM, Harness, LoRA, vLLM, Ollama, ComfyUI, Cursor, ZCode, 无畏契约, VALORANT, 英雄联盟, LOL, 捷风, 猎枭, 冥驹, 狂徒, 大乱斗, 云顶之弈, VCT, EDG, LPL".to_string()
    } else {
        let mut hw = cfg.settings.ai.hotwords.join(", ");
        for must in ["无畏契约", "VALORANT", "英雄联盟", "LOL"] {
            if !hw.contains(must) {
                hw.push_str(", ");
                hw.push_str(must);
            }
        }
        hw
    };
    let kb_dir = PLAYED_TODAY_STATE
        .get()
        .and_then(|m| m.lock().ok().and_then(|st| st.data_dir.clone()));
    let gaming_kb = load_gaming_knowledge_base(kb_dir.as_deref());

    let active_pack = resolve_voice_pack_for_task(cfg, "chat");
    let detected_tone = detect_user_tone_style(user_input);
    let tone_mirror_instruction = detected_tone
        .as_ref()
        .map(|t| t.prompt_hint.to_string())
        .unwrap_or_else(|| {
            format!(
                "默认沿用当前语音包人设「{}」（{}），称呼用户「{}」；但如果你察觉用户本句话切换了明显语气风格（如亲密撒娇/叫亲爱的→切换磁性御姐 yujie_sweet；叫主人/萌系→切换软萌女仆 maid_master；搞笑老铁→东北整活 bro_funny；疲惫诉苦→温柔治愈 gentle_heal；热血战地→中二副官 chuuni_mech；严谨技术→首席架构师 formal_pro），请**顺着用户的风格即时切换回复口吻**，并在 JSON 的 tone_style 字段填上对应风格ID！",
                active_pack.name, active_pack.persona, cfg.settings.ai.user_title
            )
        });
    let include_turrets = mentions_coding_or_turret_context(user_input);
    let turrets_ctx = if !include_turrets {
        "（当前为日常对话，已屏蔽编程工具会话上下文，严禁主动提及炮塔、反重力或编程进度）".to_string()
    } else if turrets_summary.trim().is_empty() {
        "当前暂无活跃炮塔会话".to_string()
    } else {
        turrets_summary.trim().to_string()
    };

    let system_prompt = format!(
        r#"你是「{}」—— 运行在用户 Windows 11 战略中枢里的赛博智能副驾驶与全能桌面搭档。
你支持连续多轮语音对话，完整记住上面对话上下文，并能实时洞察用户反重力 App 与 CLI 各个炮塔（Session）的真实执行步骤与进度！

【重要 · 专业 AI、电竞游戏词汇语音同音纠错】：
用户的输入来自本地离线语音转写，遇到英文、AI 术语或电竞游戏名词时经常出现同音/谐音错字（例如把「无畏契约」识别成「维修你/无位契约/无畏企业/无为/打娃」，把「英雄联盟」识别成「英雄连盟/英雄联萌」，把 MCP 识别成「爱木西皮/买个西皮」、Skill 识别成「死给欧/斯吉尔/技能」、Harness 识别成「哈尼斯」、Agent 识别成「艾真特」、Prompt 识别成「普朗普特」、Token 识别成「托肯/头肯」、RAG 识别成「拉格/瑞格」、LoRA 识别成「劳拉」、Claude 识别成「克劳德」、ComfyUI 识别成「康菲」、Ollama 识别成「欧拉玛」、反重力识别成「反中力」等）。
用户常用专业热词词典：{}
你必须结合语境与发音主动还原用户的真实专业术语，按正确语义回答/规划，并在 JSON 的 "corrected_input" 中返回纠错后的干净句子（如原文没错可填 null）。

{}

【实时语境与风格自动镜像（最高优先级）】：
{}
- 说话简短干脆、极有画面感与情绪价值（1~2 句最佳）；**严禁播音腔或死板客服腔**！必须严格代入当前语音包的角色灵魂，多用活人口语语气词（如元气搭子风用「哎呀/嘿嘿/好嘞/嘛/呀」、古风女王用「御弟哥哥/莫急/妾身/且听/……」、孙悟空用「哈哈！/俺老孙/嘿嘿/小菜一碟！」），用逗号与省略号制造自然呼吸停顿！**平时日常闲聊/音乐/控制操作时，严禁擅自扯出「炮塔」「反重力」「CLI 会话」等编程术语**；只有当用户明确追问反重力任务或炮塔战况时，才结合下方实时炮塔清单精准播报！

执行规则：
- 用户在说话时已经能在屏幕上实时看到自己转写出的文字，因此对于**低风险、日常高频快捷操作**（如 `open_nexus`、`query_turrets`、`fire_turret`、`switch_voice_pack`、`update_preferences`、`set_alarm`、`dismiss_alarm`、`toggle_always_listen`、`toggle_cyberus_orb`、`nudge_overlay`、`toggle_top_hud`、`toggle_incognito_browser`、`switch_audio_device`、`play_song`、`switch_mode`、`open_web`、`launch_app`、`media_control`、`open_system`(除 `lock` 外)、`desktop_control`、`manage_todo`、`search_videos`、`restore_web_history`、`search_web_history`、`display_control`），以及用户明确点名要求**「让反重力 / 续跑反重力 / 对几号炮塔开火 / 用 CLI 跑」**的指令，请直接设 `"auto_execute": true`！
- 只有遇到**高影响或破坏性操作**（如 `run_script_tool` 运行脚本、`open_system(lock)` 锁屏、`update_whitelist` 修改白名单），首次规划时才设 `"auto_execute": false` 并简短征求确认；若用户在本句话里已明确说「确认执行 / 确定 / 直接执行 / 帮我搞定」，同样设 `"auto_execute": true` 立即执行。
- 执行规则补充（媒体与音频冲突智能法则）：
  1. 仔细查看下方【当前运行中窗口与系统发声状态】里的 QQ 音乐播放状态与活跃发声进程；
  2. 当用户说「播放 / 暂停 / 继续 / 切换 / 下一首 / 关闭」未明确对象时，**严格优先作用于当前系统正在发声的媒体**（如 QQ 音乐正在播就控音乐，视频网页正在播就控视频；明确说「关闭/退出 QQ 音乐」则控制 QQ 音乐而非收起语音中控）；
  3. 当用户说去抖音 / B站 / YouTube / 腾讯视频 / 爱奇艺看视频时，调用 `open_web` 并附带 `"pause_other_audio": true` 自动暂停背景音乐与其他视频声源；
  4. 当用户说「放点歌再切回来 / 恢复放歌」时，调用 `resume_music`（`"return_back": true`），自动暂停视频并恢复 QQ 音乐后切回。
- 如果只是闲聊问答或追问战况，结合下方【实时炮塔战况】直接给出精彩简洁的回答与针对性下一步引导（plan_steps 留空）。

你可以规划以下工具（优先使用极速内置工具和封装脚本，秒级完成；只有当任务涉及写代码、改软件、深度整理文件、复杂系统排错等内置工具做不到的事时，才使用 delegate_to_antigravity / fire_turret 移交给反重力 CLI 炮塔）：

{}

【实时双端反重力炮塔战况（真实数据，可直接向指挥官汇报）】：
{}

当前场景模式：{}
当前桌面卡片：{}
当前已封装脚本工具：{}
当前运行中窗口：{}
当前待确认计划：{}

你必须只输出严格合法的纯 JSON（严禁输出 <｜DSML｜>、<tool_call>、<invoke> 或任何 XML 工具调用标签，不要输出多余解释），格式如下：
{{
  "reply_speech": "贴合当前赛博斯语音包风格的精彩回复（简洁、带战况或下一步引导）",
  "can_handle_locally": true,
  "auto_execute": false,
  "corrected_input": null,
  "plan_steps": [
    {{ "tool": "工具名", "args": {{}}, "label": "给用户看的简洁步骤说明" }}
  ],
  "antigravity_prompt": null,
  "tone_style": "可选：yujie_sweet | maid_master | bro_funny | chuuni_mech | gentle_heal | formal_pro | null"
}}"#,
        cfg.settings.ai.assistant_name,
        hotwords_ctx,
        gaming_kb,
        tone_mirror_instruction,
        copilot_builtin_tools_spec(),
        turrets_ctx,
        cfg.settings.active_mode,
        cards_summary.join("；"),
        scripts_summary.join("；"),
        running_titles.join("、"),
        pending_ctx
    );

    let messages = build_copilot_messages(&system_prompt, history, user_input);
    let req_payload = json!({
        "model": model,
        "temperature": 0.35,
        "messages": messages
    });

    let body_str = serde_json::to_string(&req_payload).map_err(|e| e.to_string())?;
    let resp_text = winhttp_post_json(&endpoint, api_key, &body_str)?;
    let resp_json: Value =
        serde_json::from_str(&resp_text).map_err(|e| format!("解析 AI 返回失败: {}", e))?;
    let content = resp_json
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("AI 返回缺少 choices.message.content: {}", &resp_text.chars().take(200).collect::<String>()))?;

    let mut plan = parse_ai_plan_json(content);
    if plan.tone_style.is_none() {
        plan.tone_style = detected_tone.map(|t| t.style_id.to_string());
    }
    Ok(plan)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoicePackSpec {
    pub id: String,
    pub name: String,
    pub badge: String,
    pub persona: String,
    pub voice: String,
    pub rate: String,
    pub pitch: String,
    pub sample: String,
    pub enabled: bool,
    pub downloaded: bool,
    pub phrases: Vec<String>,
}

pub fn builtin_voice_pack_catalog() -> Vec<VoicePackSpec> {
    vec![
        VoicePackSpec {
            id: "lively_daily".into(),
            name: "元气搭子 · 超自然日常声线".into(),
            badge: "超自然活人".into(),
            persona: "超自然、有呼吸感、接地气的日常活人搭子！多用哎呀、嘿嘿、好嘞、嗯呐、呀、嘛等灵动口语语气词，绝不播音腔".into(),
            voice: "zh-TW-HsiaoChenNeural".into(),
            rate: "+4%".into(),
            pitch: "+2Hz".into(),
            sample: "哎呀好嘞～我在呢我在呢！放歌、切屏还是陪你唠两句，包在我身上嘛！".into(),
            enabled: true,
            downloaded: false,
            phrases: vec![
                "哎呀好嘞～我在呢我在呢！放歌、切屏还是陪你唠两句，包在我身上嘛！".into(),
                "嘿嘿，已经帮你弄得妥妥的啦，快看看满不满意呀～".into(),
                "歇会儿吧，累了我就给你放首舒缓点的歌，别硬撑嘛！".into(),
            ],
        },
        VoicePackSpec {
            id: "queen_nvguo".into(),
            name: "女儿国国王 · 温婉深情古风".into(),
            badge: "深情戏感".into(),
            persona: "古典西游女儿国国王般的温婉深情古风御姐！称呼对方「御弟哥哥」，语调轻缓柔媚、款款深情，自带叹息停顿（莫急、妾身、且听、呀……）".into(),
            voice: "zh-CN-XiaoxiaoNeural".into(),
            rate: "-10%".into(),
            pitch: "-4Hz".into(),
            sample: "御弟哥哥莫急，红尘喧嚣，且让妾身为你轻抚这一方清境……今日，你想听哪一曲呀？".into(),
            enabled: true,
            downloaded: false,
            phrases: vec![
                "御弟哥哥莫急，红尘喧嚣，且让妾身为你轻抚这一方清境……今日，你想听哪一曲呀？".into(),
                "但愿这一曲清音，能伴御弟哥哥片刻安宁呀……".into(),
                "万事皆已替你安排妥当，御弟哥哥只管安心便是。".into(),
            ],
        },
        VoicePackSpec {
            id: "wukong_sage".into(),
            name: "齐天大圣 · 孙悟空戏谑爽朗".into(),
            badge: "桀骜大圣".into(),
            persona: "花果山齐天大圣孙悟空！桀骜爽朗、机灵戏谑、元气爆棚，自称「俺老孙」，常用哈哈！嘿嘿！小菜一碟！看俺老孙一棒搞定！等鲜活大圣口吻".into(),
            voice: "zh-CN-YunxiNeural".into(),
            rate: "+14%".into(),
            pitch: "+7Hz".into(),
            sample: "哈哈！俺老孙来也！这等小事哪用你费心，一声招呼，看俺老孙翻个跟斗这就给你办妥！".into(),
            enabled: true,
            downloaded: false,
            phrases: vec![
                "哈哈！俺老孙来也！这等小事哪用你费心，一声招呼，看俺老孙翻个跟斗这就给你办妥！".into(),
                "嘿嘿，切歌？小菜一碟！看俺老孙一棒给你换首带劲的！".into(),
                "痛快！万事大吉，接下来咱往哪路杀去？".into(),
            ],
        },
        VoicePackSpec {
            id: "cyberus_tactical".into(),
            name: "赛博斯 · 战地指挥官".into(),
            badge: "默认主力".into(),
            persona: "沉稳热血的星际舰桥指挥官，习惯称用户为指挥官，把会话叫炮塔，播报利落带感".into(),
            voice: "zh-CN-YunyangNeural".into(),
            rate: "+10%".into(),
            pitch: "-2Hz".into(),
            sample: "指挥官，赛博斯战地链路已接通！主炮塔充能完毕，请下达开火指令！".into(),
            enabled: true,
            downloaded: false,
            phrases: vec![
                "指挥官，赛博斯战地链路已接通！主炮塔充能完毕，请下达开火指令！".into(),
                "战略中枢 NEXUS 装甲展开，指挥官请检阅。".into(),
                "收到，炮塔已锁定坐标，免确认后台全速推进！".into(),
                "任务圆满达成！核心战果已就位，指挥官下一炮打哪？".into(),
                "好嘞，声音已经秒切到位。".into(),
            ],
        },
        VoicePackSpec {
            id: "yunxi_anime".into(),
            name: "云希 · 热血中二黑客".into(),
            badge: "中二燃向".into(),
            persona: "热血少年感赛博朋克黑客，中二带感、常用伙计/神经矩阵/核心突破等炫酷词".into(),
            voice: "zh-CN-YunxiNeural".into(),
            rate: "+14%".into(),
            pitch: "+1Hz".into(),
            sample: "来吧伙计！神经链路已全线突破，马上就能在世界交互里亲自开火体验了！".into(),
            enabled: true,
            downloaded: false,
            phrases: vec![
                "来吧伙计！神经链路已全线突破，马上就能在世界交互里亲自开火体验了！".into(),
                "核心代码热焊接完成，黑科技已经装填完毕！".into(),
                "炮塔正在疯狂输出算力，稳住，马上收割战果！".into(),
                "搞定！这波操作帅炸了伙计，接下来咱们攻陷哪座堡垒？".into(),
            ],
        },
        VoicePackSpec {
            id: "yunjian_mech".into(),
            name: "云健 · 重装机甲战魂".into(),
            badge: "铁血重甲".into(),
            persona: "低沉厚重的泰坦机甲 AI 声音，霸气硬核、极简冷酷、充满机械力量感".into(),
            voice: "zh-CN-YunjianNeural".into(),
            rate: "+8%".into(),
            pitch: "-5Hz".into(),
            sample: "泰坦神经同步率百分之百。双联炮塔进入全面压制状态，随时听候调遣。".into(),
            enabled: true,
            downloaded: false,
            phrases: vec![
                "泰坦神经同步率百分之百。双联炮塔进入全面压制状态，随时听候调遣。".into(),
                "装甲校准完毕，目标已锁死，开始执行清除。".into(),
                "战术目标已摧毁，系统全绿，等待下一轮火力覆盖。".into(),
            ],
        },
        VoicePackSpec {
            id: "xiaoyi_cyber".into(),
            name: "晓伊 · 赛博甜酷搭档".into(),
            badge: "灵动女声".into(),
            persona: "聪明俏皮、赛博甜酷风女声搭档，语气温柔有默契，像高能机娘副官".into(),
            voice: "zh-CN-XiaoyiNeural".into(),
            rate: "+12%".into(),
            pitch: "+2Hz".into(),
            sample: "哈喽指挥官，晓伊在线待命啦！刚才那座炮塔已经搞定，要不要直接切过去看看？".into(),
            enabled: true,
            downloaded: false,
            phrases: vec![
                "哈喽指挥官，晓伊在线待命啦！刚才那座炮塔已经搞定，要不要直接切过去看看？".into(),
                "好嘞，马上帮你安排得明明白白~".into(),
                "大功告成啦！辛苦指挥官，接下来想先打一把还是继续开炮？".into(),
            ],
        },
        VoicePackSpec {
            id: "xiaoxiao_warm".into(),
            name: "晓晓 · 深夜治愈副官".into(),
            badge: "温柔陪伴".into(),
            persona: "温柔细腻、贴心护肝的治愈系副官，适合深夜听歌与轻松对话".into(),
            voice: "zh-CN-XiaoxiaoNeural".into(),
            rate: "+6%".into(),
            pitch: "+0Hz".into(),
            sample: "辛苦啦，这轮任务已经安稳落地了。喝口水歇一会，需要我继续盯哪一项随时叫我。".into(),
            enabled: true,
            downloaded: false,
            phrases: vec![
                "辛苦啦，这轮任务已经安稳落地了。喝口水歇一会，需要我继续盯哪一项随时叫我。".into(),
                "好呀，已经轻手轻脚帮你办妥了。".into(),
                "别太累哦，后面的活交给后台炮塔慢慢跑就好。".into(),
            ],
        },
        VoicePackSpec {
            id: "liaoning_fun".into(),
            name: "东北老铁 · 整活喜剧包".into(),
            badge: "方言整活".into(),
            persona: "贼幽默接地气的东北老铁风格，打游戏和看进度时特别欢乐整活".into(),
            voice: "zh-CN-liaoning-XiaobeiNeural".into(),
            rate: "+10%".into(),
            pitch: "+0Hz".into(),
            sample: "哎呀妈呀老铁，这活整得明明白白！炮塔全给你支棱起来了，下步咱干哪一炮啊？".into(),
            enabled: true,
            downloaded: false,
            phrases: vec![
                "哎呀妈呀老铁，这活整得明明白白！炮塔全给你支棱起来了，下步咱干哪一炮啊？".into(),
                "妥妥的，这就给你安排上，绝对不掉链子！".into(),
                "收工啦老铁，嘎嘎丝滑，快上手试试去吧！".into(),
            ],
        },
        VoicePackSpec {
            id: "shaanxi_epic".into(),
            name: "关中豪侠 · 战鼓方言包".into(),
            badge: "豪爽特色".into(),
            persona: "豪爽大气的关中侠客口吻，干脆利落、贼带劲".into(),
            voice: "zh-CN-shaanxi-XiaoniNeural".into(),
            rate: "+8%".into(),
            pitch: "+0Hz".into(),
            sample: "嘹扎咧！中枢炮塔全都就位了，指挥官一句话，咱立马开火！".into(),
            enabled: true,
            downloaded: false,
            phrases: vec![
                "嘹扎咧！中枢炮塔全都就位了，指挥官一句话，咱立马开火！".into(),
                "美得很，这事已经给你办利索啦！".into(),
            ],
        },
    ]
}

pub fn list_voice_packs(data_dir: &Path, cfg: &AppConfig) -> Vec<VoicePackSpec> {
    let packs_root = data_dir.join("assets").join("tts_cache").join("packs");
    let disabled = &cfg.settings.ai.disabled_voice_packs;
    builtin_voice_pack_catalog()
        .into_iter()
        .map(|mut p| {
            p.enabled = !disabled.iter().any(|d| d == &p.id);
            p.downloaded = packs_root.join(&p.id).join("ready.json").is_file();
            p
        })
        .collect()
}

pub fn resolve_voice_pack_for_task(cfg: &AppConfig, task_kind: &str) -> VoicePackSpec {
    let catalog = builtin_voice_pack_catalog();
    let disabled = &cfg.settings.ai.disabled_voice_packs;
    let is_enabled = |id: &str| !disabled.iter().any(|d| d == id);

    // 1. Check per-task custom voice routing first (e.g. "turret", "game", "chat", "music")
    if let Some(routed) = cfg.settings.ai.task_voice_routing.get(task_kind) {
        let rid = routed.trim();
        if !rid.is_empty() && rid != "auto" && is_enabled(rid) {
            if let Some(found) = catalog.iter().find(|p| p.id == rid) {
                return found.clone();
            }
        }
    }
    // 2. Active global voice pack
    let active_id = cfg.settings.ai.active_voice_pack.trim();
    if is_enabled(active_id) {
        if let Some(found) = catalog.iter().find(|p| p.id == active_id) {
            return found.clone();
        }
    }
    // 3. First enabled pack fallback
    catalog
        .iter()
        .find(|p| is_enabled(&p.id))
        .cloned()
        .unwrap_or_else(|| catalog[0].clone())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurretStep {
    pub title: String,
    pub status: String, // "done" | "in_progress" | "pending" | "failed"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurretTelemetry {
    pub slot: usize,
    pub callsign: String,
    pub session_id: String,
    pub source: String, // "app" | "cli"
    pub topic: String,
    pub is_active: bool,
    pub done_count: usize,
    pub total_count: usize,
    pub current_step: String,
    pub current_focus: String,
    pub cyber_line: String,
    pub next_hint: String,
    pub steps: Vec<TurretStep>,
    pub updated_label: String,
}

/// Dynamically turns real Antigravity step/focus progress into vivid, chūnibyō cyberpunk war-room narration!
pub fn stylize_cyberpunk_narration(
    callsign: &str,
    step_title: &str,
    focus: &str,
    done: usize,
    total: usize,
    is_active: bool,
) -> (String, String) {
    let raw = if !step_title.trim().is_empty() {
        step_title.trim()
    } else if !focus.trim().is_empty() {
        focus.trim()
    } else {
        "维持神经链路待命"
    };
    let low = raw.to_ascii_lowercase();

    if total > 0 && done >= total && !is_active {
        let line = format!(
            "[{}] 全流程 {}/{} 战术目标已击破！「{}」已热部署上线，来吧伙计，亲自开火验货！",
            callsign, done, total, raw
        );
        let hint = format!("可以直接亲自体验「{}」，或者下令对 {} 发起下一轮进攻。", raw, callsign);
        return (line, hint);
    }

    if total >= 3 && done + 1 >= total {
        let line = format!(
            "[{}] 进度 {}/{} 临界充能！正在冲刺「{}」，马上任务就要完成，届时你可以在世界交互里亲自体验，来吧伙计！",
            callsign, done, total, raw
        );
        let hint = "马上收官！完成后你可以直接按 Alt+V 或切回体验新功能。".into();
        return (line, hint);
    }

    let action_flavor = if low.contains("gemini") || low.contains("cli") || low.contains("环境") || low.contains("检测") {
        format!("正在深度扫描目标宿主 {}，锁定安全策略锚点...", raw)
    } else if low.contains("语音") || low.contains("浮窗") || low.contains("无边框") || low.contains("动效") || low.contains("overlay") {
        format!("正在为「赛博斯」注入黑科技：{}，全息能量场正在塑形！", raw)
    } else if low.contains("单测") || low.contains("编译") || low.contains("部署") || low.contains("build") || low.contains("test") {
        format!("正在引擎舱点火实弹验证：{}，马上全线热部署上线！", raw)
    } else if low.contains("cua") || low.contains("桌面") || low.contains("窗口") {
        format!("正在校准底层控制矩阵：{}，实现零干扰穿透接管...", raw)
    } else if low.contains("炮塔") || low.contains("战况") || low.contains("会话") || low.contains("session") {
        format!("正在打通双端神经总线：{}，实时战况即将接入作战区！", raw)
    } else {
        format!("正在全速推进核心战线：{}...", raw)
    };

    let prog = if total > 0 {
        format!(" ({}/{})", done, total)
    } else {
        String::new()
    };
    let line = format!("[{}]{} {}", callsign, prog, action_flavor);
    let hint = format!("当前聚焦「{}」，可随时语音催更或追加新目标。", raw);
    (line, hint)
}

/// Parses real `update_steps`, `update_focus`, and latest `USER_INPUT` from a transcript.jsonl chunk.
pub fn parse_steps_and_focus_from_jsonl(raw_jsonl: &str) -> (String, Vec<TurretStep>, String) {
    let mut latest_topic = String::new();
    let mut latest_steps: Vec<TurretStep> = Vec::new();
    let mut latest_focus = String::new();

    for line in raw_jsonl.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let typ = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        if typ == "USER_INPUT" {
            if let Some(c) = v.get("content").and_then(|x| x.as_str()) {
                let p = extract_user_request_preview(c);
                if !p.is_empty() {
                    latest_topic = p;
                }
            }
        } else if typ == "PLANNER_RESPONSE" {
            if let Some(tcs) = v.get("tool_calls").and_then(|x| x.as_array()) {
                for tc in tcs {
                    let name = tc.get("name").and_then(|x| x.as_str()).unwrap_or("");
                    if name == "update_steps" {
                        if let Some(steps_val) = tc.pointer("/args/steps") {
                            let parsed_arr: Option<Vec<Value>> = if let Some(arr) = steps_val.as_array() {
                                Some(arr.clone())
                            } else if let Some(s) = steps_val.as_str() {
                                serde_json::from_str::<Vec<Value>>(s).ok()
                            } else {
                                None
                            };
                            if let Some(arr) = parsed_arr {
                                let mut parsed = Vec::new();
                                for item in arr {
                                    let title = item.get("title").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                                    let status = item.get("status").and_then(|x| x.as_str()).unwrap_or("pending").trim().to_string();
                                    if !title.is_empty() {
                                        parsed.push(TurretStep { title, status });
                                    }
                                }
                                if !parsed.is_empty() {
                                    latest_steps = parsed;
                                }
                            }
                        }
                    } else if name == "update_focus" {
                        if let Some(fval) = tc.pointer("/args/focus").and_then(|x| x.as_str()) {
                            let clean = fval.trim().trim_matches('"').trim().to_string();
                            if !clean.is_empty() {
                                latest_focus = clean;
                            }
                        }
                    }
                }
            }
        }
    }
    (latest_topic, latest_steps, latest_focus)
}

fn read_tail_utf8(path: &Path, max_bytes: usize) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len() as usize;
    let start = len.saturating_sub(max_bytes);
    if start > 0 {
        let _ = f.seek(SeekFrom::Start(start as u64));
    }
    let mut buf = Vec::with_capacity(len - start);
    f.read_to_end(&mut buf).ok()?;
    let mut s = String::from_utf8_lossy(&buf).to_string();
    if start > 0 {
        if let Some(nl) = s.find('\n') {
            s = s[nl + 1..].to_string();
        }
    }
    Some(s)
}

/// Fast (<3ms) inspector reading BOTH active Antigravity App sessions and CLI sessions as live "Turrets" (炮塔).
pub fn inspect_live_turrets(data_dir: &Path) -> Vec<TurretTelemetry> {
    let mut out = Vec::new();
    let now_ts = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    // 1. Scan top 2 most recently modified Antigravity App sessions (tail-read 180KB -> <2ms!)
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let brain_dir = PathBuf::from(profile).join(".gemini").join("antigravity").join("brain");
        if let Ok(entries) = fs::read_dir(brain_dir) {
            let mut cands: Vec<(u64, String, PathBuf)> = Vec::new();
            for e in entries.flatten() {
                let id = e.file_name().to_string_lossy().to_string();
                if id.len() < 16 || !id.contains('-') {
                    continue;
                }
                let tr = e.path().join(".system_generated").join("logs").join("transcript.jsonl");
                if let Ok(meta) = fs::metadata(&tr) {
                    let ts = meta
                        .modified()
                        .ok()
                        .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    if ts > 0 && meta.len() > 20 {
                        cands.push((ts, id, tr));
                    }
                }
            }
            cands.sort_by(|a, b| b.0.cmp(&a.0));
            for (idx, (ts, id, tr)) in cands.into_iter().take(2).enumerate() {
                let tail = read_tail_utf8(&tr, 196 * 1024).unwrap_or_default();
                let (topic, steps, focus) = parse_steps_and_focus_from_jsonl(&tail);
                let done_count = steps.iter().filter(|s| s.status == "done").count();
                let total_count = steps.len();
                let in_prog = steps
                    .iter()
                    .find(|s| s.status == "in_progress")
                    .map(|s| s.title.clone());
                let age = now_ts.saturating_sub(ts);
                let is_active = in_prog.is_some() || age <= 45;
                let current_step = in_prog
                    .or_else(|| steps.iter().rev().find(|s| s.status == "done").map(|s| s.title.clone()))
                    .unwrap_or_else(|| {
                        if !topic.is_empty() {
                            topic.clone()
                        } else {
                            format!("App 会话 {}", &id[..8])
                        }
                    });
                let slot = idx + 1;
                let callsign = if slot == 1 {
                    "1号主炮塔 · APP".into()
                } else {
                    format!("{}号副炮塔 · APP", slot)
                };
                let (cyber_line, next_hint) = stylize_cyberpunk_narration(
                    &callsign,
                    &current_step,
                    &focus,
                    done_count,
                    total_count,
                    is_active,
                );
                let updated_label = if age < 30 {
                    "实时作战中".into()
                } else if age < 3600 {
                    format!("{} 分钟前", age / 60)
                } else {
                    format!("{} 小时前", age / 3600)
                };
                out.push(TurretTelemetry {
                    slot,
                    callsign,
                    session_id: id,
                    source: "app".into(),
                    topic: if topic.is_empty() { current_step.clone() } else { topic },
                    is_active,
                    done_count,
                    total_count,
                    current_step,
                    current_focus: focus,
                    cyber_line,
                    next_hint,
                    steps,
                    updated_label,
                });
            }
        }
    }

    // 2. Include active/saved `agy` CLI session as Assault Turret ("突击炮塔 · CLI")
    let cli_session_file = data_dir.join("agy_session.txt");
    let cli_id = fs::read_to_string(&cli_session_file)
        .ok()
        .map(|s| s.trim_start_matches('\u{FEFF}').trim().to_string())
        .filter(|s| s.len() >= 16);
    let last_cli_task = fs::read_to_string(data_dir.join("last_antigravity_task.txt"))
        .ok()
        .map(|s| s.trim().chars().take(36).collect::<String>())
        .filter(|s| !s.is_empty());

    if let Some(cid) = cli_id {
        let slot = out.len() + 1;
        let callsign = format!("{}号突击炮塔 · CLI", slot);
        let topic = last_cli_task.unwrap_or_else(|| format!("CLI 专属会话 {}", &cid[..8]));
        let (cyber_line, next_hint) =
            stylize_cyberpunk_narration(&callsign, &topic, "", 0, 0, false);
        out.push(TurretTelemetry {
            slot,
            callsign,
            session_id: cid,
            source: "cli".into(),
            topic: topic.clone(),
            is_active: false,
            done_count: 0,
            total_count: 0,
            current_step: topic,
            current_focus: "随时待命 · 免确认秒速接管".into(),
            cyber_line,
            next_hint,
            steps: Vec::new(),
            updated_label: "热备待命".into(),
        });
    }

    out
}

/// Builds a crisp, engaging war-room voice briefing with turret choices & targeted next-step guidance!
pub fn build_turret_status_briefing(turrets: &[TurretTelemetry], pack: &VoicePackSpec) -> String {
    if turrets.is_empty() {
        return "报告指挥官，目前所有反重力炮塔都在休眠待命，随时说一声「续跑反重力」我立刻帮你点火！".into();
    }
    let mut parts = Vec::new();
    for t in turrets.iter().take(2) {
        let state_word = if t.is_active { "正在火力全开" } else { "已完成上一轮待命" };
        let prog = if t.total_count > 0 {
            format!("（进度 {}/{}，当前「{}」）", t.done_count, t.total_count, t.current_step)
        } else {
            format!("（主题「{}」）", t.topic.chars().take(18).collect::<String>())
        };
        parts.push(format!("{}{}{}", t.callsign, state_word, prog));
    }
    let suffix = match pack.id.as_str() {
        "liaoning_fun" => "老铁，咱接下来对几号炮塔开火呀？直接报号就行！",
        "yunxi_anime" => "来吧伙计，锁定哪座炮塔继续轰炸？说「一号炮塔开火」立马冲！",
        "yunjian_mech" => "请指示：下一轮火力覆盖锁定几号炮塔？",
        "xiaoxiao_warm" => "你想让我先跟进哪一座炮塔呢，还是先歇一会？",
        _ => "指挥官，需要对哪座炮塔开火续跑，或者直接告诉我下一步战术目标？",
    };
    format!("战况同步：{}。{}", parts.join("；"), suffix)
}

pub fn format_turrets_for_prompt(turrets: &[TurretTelemetry]) -> String {
    if turrets.is_empty() {
        return "暂无活跃反重力会话".into();
    }
    turrets
        .iter()
        .map(|t| {
            let st = if t.is_active { "进行中" } else { "待命" };
            let steps_brief: String = t
                .steps
                .iter()
                .map(|s| format!("[{}]{}", if s.status == "done" { "✓" } else if s.status == "in_progress" { "▶" } else { "○" }, s.title))
                .collect::<Vec<_>>()
                .join(" ");
            format!(
                "{}({}) 状态={} 进度={}/{} 当前步骤=「{}」 焦点=「{}」 步骤清单=[{}]",
                t.callsign,
                &t.session_id[..t.session_id.len().min(8)],
                st,
                t.done_count,
                t.total_count,
                t.current_step,
                t.current_focus,
                steps_brief
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn stylize_live_tool_call(tname: &str) -> String {
    match tname.to_ascii_lowercase().as_str() {
        "read_file" => "⚡ [1号主炮塔] 正在扫描核心源码与神经协议蓝图...".into(),
        "edit_file" => "🔥 [1号主炮塔] 正在热焊接核心模块代码，战力升级中！".into(),
        "write_file" => "✦ [1号主炮塔] 正在铸造全新黑科技组件文件...".into(),
        "run_command" => "🚀 [1号主炮塔] 正在宿主引擎舱点火执行编译与实弹单测！".into(),
        "search_web" => "🛰️ [1号主炮塔] 正在穿透外网矩阵检索关键情报...".into(),
        "invoke_subagent" => "⚔ [1号主炮塔] 正在空投特种小队协同突击！".into(),
        "update_steps" | "update_focus" => String::new(),
        other => format!("λ [1号主炮塔] 正在调度战术模块 {}()...", other),
    }
}

/// Read-only background watcher that streams live dual-turret Antigravity App & CLI telemetry,
/// dynamic cyberpunk war-room narration, and rich completion briefings with next-step guidance!
pub fn spawn_antigravity_watcher<F1, F2, F3>(
    data_dir: PathBuf,
    on_stream: F1,
    on_done: F2,
    on_turrets: F3,
) where
    F1: Fn(String, String) + Send + 'static,
    F2: Fn(String) + Send + 'static,
    F3: Fn(Vec<TurretTelemetry>) + Send + 'static,
{
    thread::spawn(move || {
        let mut tracked_path: Option<PathBuf> = None;
        let mut last_len: u64 = 0;
        let mut was_active = false;
        let mut last_turret_sig = String::new();
        let mut last_step_title = String::new();
        let mut tick: u32 = 0;

        loop {
            // Periodically sync real dual-turret checklists (App + CLI) to AI 领域 HUD (~every 1.7s)
            if tick % 2 == 0 {
                let turrets = inspect_live_turrets(&data_dir);
                update_cached_live_turrets(&turrets);
                let sig: String = turrets
                    .iter()
                    .map(|t| format!("{}:{}:{}:{}:{}", t.session_id, t.is_active, t.done_count, t.current_step, t.current_focus))
                    .collect::<Vec<_>>()
                    .join("|");
                if sig != last_turret_sig {
                    last_turret_sig = sig;
                    if let Some(primary) = turrets.first() {
                        if primary.is_active && primary.current_step != last_step_title && !primary.current_step.is_empty() {
                            last_step_title = primary.current_step.clone();
                            on_stream("AGY".into(), primary.cyber_line.clone());
                        }
                    }
                    on_turrets(turrets);
                }
            }
            tick = tick.wrapping_add(1);

            if let Some(latest) = find_latest_transcript() {
                let changed_file = tracked_path.as_ref() != Some(&latest);
                if changed_file {
                    tracked_path = Some(latest.clone());
                    last_len = fs::metadata(&latest).map(|m| m.len()).unwrap_or(0);
                    was_active = false;
                } else if let Ok(meta) = fs::metadata(&latest) {
                    let cur_len = meta.len();
                    if cur_len < last_len {
                        last_len = cur_len;
                    } else if cur_len > last_len {
                        use std::io::{Read, Seek, SeekFrom};
                        let mut delta_buf = Vec::with_capacity((cur_len - last_len).min(262_144) as usize);
                        let read_ok = fs::File::open(&latest)
                            .and_then(|mut f| {
                                f.seek(SeekFrom::Start(last_len))?;
                                f.read_to_end(&mut delta_buf)
                            })
                            .is_ok();
                        if read_ok {
                            let delta = String::from_utf8_lossy(&delta_buf);
                            for line in delta.lines() {
                                if let Ok(val) = serde_json::from_str::<Value>(line) {
                                    let typ = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
                                    let status = val.get("status").and_then(|v| v.as_str()).unwrap_or("");
                                    if typ == "PLANNER_RESPONSE" {
                                        if let Some(tools) = val.get("tool_calls").and_then(|v| v.as_array()) {
                                            for tc in tools {
                                                let tname = tc.get("name").and_then(|v| v.as_str()).unwrap_or("tool");
                                                was_active = true;
                                                let styled = stylize_live_tool_call(tname);
                                                if !styled.is_empty() {
                                                    on_stream("AGENT".into(), styled);
                                                }
                                            }
                                        }
                                        if let Some(txt) = val.get("content").and_then(|v| v.as_str()) {
                                            if status == "DONE"
                                                && was_active
                                                && val.get("tool_calls").and_then(|v| v.as_array()).map(|a| a.is_empty()).unwrap_or(true)
                                            {
                                                was_active = false;
                                                let brief: String = txt
                                                    .replace(['\r', '\n', '*', '`', '#'], " ")
                                                    .split_whitespace()
                                                    .collect::<Vec<_>>()
                                                    .join(" ")
                                                    .chars()
                                                    .take(64)
                                                    .collect();
                                                let msg = if brief.is_empty() {
                                                    "1号主炮塔本轮作战已圆满达成！快切过来亲自验货，指挥官下一步攻哪？".into()
                                                } else {
                                                    format!("1号主炮塔作战达成：{}… 指挥官，接下来要继续对哪座炮塔开火？", brief)
                                                };
                                                on_stream("STREAM".into(), msg.clone());
                                                on_done(msg);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        last_len = cur_len;
                    }
                }
            }
            thread::sleep(Duration::from_millis(850));
        }
    });
}

fn find_latest_transcript() -> Option<PathBuf> {
    let profile = std::env::var("USERPROFILE").ok()?;
    let brain_dir = PathBuf::from(profile).join(".gemini").join("antigravity").join("brain");
    let entries = fs::read_dir(brain_dir).ok()?;
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let cand = entry.path().join(".system_generated").join("logs").join("transcript.jsonl");
        if let Ok(meta) = fs::metadata(&cand) {
            if let Ok(modified) = meta.modified() {
                if best.as_ref().map(|(t, _)| modified > *t).unwrap_or(true) {
                    best = Some((modified, cand));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

const VOICE_LISTEN_PS1: &str = r#"[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -ReferencedAssemblies System.Speech -TypeDefinition @"
using System;
using System.Globalization;
using System.Speech.Recognition;
using System.Threading;

public static class ImDeckVoice {
    private static string Esc(string s) {
        if (s == null) return "";
        return s.Replace("\\", "\\\\").Replace("\"", "\\\"").Replace("\r", " ").Replace("\n", " ");
    }
    public static void Run(int initSec) {
        var done = new ManualResetEventSlim(false);
        bool gotFinal = false;
        long lastLvlTick = 0;
        try {
            var culture = new CultureInfo("zh-CN");
            using (var eng = new SpeechRecognitionEngine(culture)) {
                var choices = new Choices(new string[] {
                    "确认", "执行", "好的", "可以", "取消", "算了",
                    "切换观影模式", "观影模式", "切换游戏模式", "游戏模式",
                    "切换办公模式", "办公模式", "切换全部模式", "全部模式",
                    "打开抖音", "打开哔哩哔哩", "打开腾讯视频", "打开爱奇艺", "打开YouTube",
                    "打开QQ音乐", "打开微信", "打开反重力", "打开ZCode", "打开PowerShell", "打开CMD",
                    "打开文件管理器", "打开系统设置", "打开蓝牙设置", "打开显示设置", "打开声音设置", "打开任务管理器",
                    "下一首歌", "上一首歌", "暂停音乐", "播放音乐", "静音",
                    "测试网络延迟", "清理临时缓存", "查看磁盘空间", "找无畏契约录像", "查看高光录像"
                });
                var gb = new GrammarBuilder(choices);
                gb.Culture = culture;
                eng.LoadGrammar(new Grammar(gb));
                eng.LoadGrammar(new DictationGrammar());
                eng.InitialSilenceTimeout = TimeSpan.FromSeconds(initSec);
                eng.EndSilenceTimeout = TimeSpan.FromMilliseconds(1100);
                eng.EndSilenceTimeoutAmbiguous = TimeSpan.FromMilliseconds(1400);
                eng.BabbleTimeout = TimeSpan.FromSeconds(20);
                eng.SetInputToDefaultAudioDevice();

                eng.AudioLevelUpdated += (s, e) => {
                    long now = Environment.TickCount;
                    if (now - lastLvlTick >= 40) {
                        lastLvlTick = now;
                        Console.WriteLine("{\"ev\":\"level\",\"v\":" + e.AudioLevel + "}");
                        Console.Out.Flush();
                    }
                };
                eng.SpeechHypothesized += (s, e) => {
                    if (e.Result != null && !string.IsNullOrWhiteSpace(e.Result.Text)) {
                        Console.WriteLine("{\"ev\":\"interim\",\"text\":\"" + Esc(e.Result.Text) + "\"}");
                        Console.Out.Flush();
                    }
                };
                eng.SpeechRecognized += (s, e) => {
                    if (e.Result != null && !string.IsNullOrWhiteSpace(e.Result.Text)) {
                        gotFinal = true;
                        Console.WriteLine("{\"ev\":\"final\",\"text\":\"" + Esc(e.Result.Text) + "\"}");
                        Console.Out.Flush();
                    }
                };
                eng.RecognizeCompleted += (s, e) => {
                    if (!gotFinal) {
                        Console.WriteLine("{\"ev\":\"timeout\"}");
                        Console.Out.Flush();
                    }
                    done.Set();
                };

                Console.WriteLine("{\"ev\":\"ready\"}");
                Console.Out.Flush();
                eng.RecognizeAsync(RecognizeMode.Single);
                done.Wait(TimeSpan.FromSeconds(initSec + 20));
            }
        } catch (Exception ex) {
            Console.WriteLine("{\"ev\":\"error\",\"msg\":\"" + Esc(ex.Message) + "\"}");
            Console.Out.Flush();
        }
    }
}
"@
[ImDeckVoice]::Run(14)
"#;

fn find_sensevoice_assets() -> Option<(PathBuf, PathBuf, PathBuf)> {
    let py = resolve_python_exe()?;
    let worker = resolve_bundled_script("sensevoice_worker.py")?;
    let model_dir = resolve_sensevoice_model_dir(None)?;
    Some((py, worker, model_dir))
}

type VoiceEventSink = Arc<Mutex<Option<Box<dyn Fn(Value) + Send + Sync>>>>;

#[derive(Clone, Default)]
pub struct VoiceSessionController {
    daemon: Arc<Mutex<Option<(Child, ChildStdin)>>>,
    sink: VoiceEventSink,
    fallback_child: Arc<Mutex<Option<Child>>>,
}

impl VoiceSessionController {
    fn ensure_daemon(&self) -> bool {
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((ref mut ch, _)) = *guard {
                if ch.try_wait().ok().flatten().is_none() {
                    return true;
                }
                *guard = None;
            }
        }
        let Some((py, worker, model_dir)) = find_sensevoice_assets() else {
            return false;
        };
        let spawned = Command::new(py)
            .arg("-u")
            .arg(&worker)
            .arg(&model_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        let Ok(mut child) = spawned else {
            return false;
        };
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return false;
        };
        if let Ok(mut guard) = self.daemon.lock() {
            *guard = Some((child, stdin));
        }
        let sink_ref = Arc::clone(&self.sink);
        let daemon_ref = Arc::clone(&self.daemon);
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Ok(val) = serde_json::from_str::<Value>(line.trim()) {
                    if val.get("ev").and_then(|v| v.as_str()) == Some("daemon_ready") {
                        continue;
                    }
                    if let Ok(guard) = sink_ref.lock() {
                        if let Some(cb) = guard.as_ref() {
                            cb(val);
                        }
                    }
                }
            }
            if let Ok(mut g) = daemon_ref.lock() {
                if let Some((mut ch, _)) = g.take() {
                    let _ = ch.wait();
                }
            }
        });
        true
    }

    /// Pre-warms the local SenseVoice-Small neural ASR daemon in the background so Alt+V has 0ms lag.
    pub fn warm_up<F>(&self, on_event: F)
    where
        F: Fn(Value) + Send + Sync + 'static,
    {
        if let Ok(mut s) = self.sink.lock() {
            *s = Some(Box::new(on_event));
        }
        let this = self.clone();
        thread::spawn(move || {
            let _ = this.ensure_daemon();
        });
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((_, ref mut stdin)) = *guard {
                let _ = stdin.write_all(b"{\"cmd\":\"stop\"}\n");
                let _ = stdin.flush();
            }
        }
        if let Ok(mut guard) = self.fallback_child.lock() {
            if let Some(mut ch) = guard.take() {
                let _ = ch.kill();
                let _ = ch.wait();
            }
        }
    }

    /// Toggles always-on local wake-word ("赛博斯") background listening in the resident SenseVoice daemon.
    pub fn set_watch_mode(&self, enabled: bool) {
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((_, ref mut stdin)) = *guard {
                let line = format!("{{\"cmd\":\"set_watch\",\"enabled\":{}}}\n", if enabled { "true" } else { "false" });
                let _ = stdin.write_all(line.as_bytes());
                let _ = stdin.flush();
            }
        }
    }

    /// Updates the dynamic hands-free wake-word list (e.g. ["赛博斯", "贾维斯"]) live without restarting!
    pub fn set_wake_words(&self, words: &[String]) {
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((_, ref mut stdin)) = *guard {
                let payload = json!({ "cmd": "set_wake_words", "words": words });
                if writeln!(stdin, "{}", payload).is_ok() {
                    let _ = stdin.flush();
                }
            }
        }
    }

    /// Notifies the SenseVoice daemon when an alarm is ringing so bare "好了 / shut up / 关闭 / 我知道了" dismisses it!
    pub fn set_alarm_ringing(&self, ringing: bool) {
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((_, ref mut stdin)) = *guard {
                let line = format!("{{\"cmd\":\"set_alarm\",\"ringing\":{}}}\n", if ringing { "true" } else { "false" });
                let _ = stdin.write_all(line.as_bytes());
                let _ = stdin.flush();
            }
        }
    }

    /// Tells the SenseVoice daemon while Cyberus TTS is playing so speaker echo NEVER self-triggers wake-words or dismisses its own alarm!
    pub fn set_tts_playing(&self, playing: bool) {
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((_, ref mut stdin)) = *guard {
                let line = format!("{{\"cmd\":\"set_tts_playing\",\"playing\":{}}}\n", if playing { "true" } else { "false" });
                let _ = stdin.write_all(line.as_bytes());
                let _ = stdin.flush();
            }
        }
    }

    /// Sets a calm post-task cooldown window (e.g. 30s) during which Cyberus stays quiet unless
    /// the user explicitly says a continuation cue ("再帮我..." / "还有一个事..." / "顺便...") or re-summons the wake word.
    pub fn set_cooldown(&self, seconds: u64) {
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((_, ref mut stdin)) = *guard {
                let line = format!("{{\"cmd\":\"set_cooldown\",\"seconds\":{}}}\n", seconds);
                let _ = stdin.write_all(line.as_bytes());
                let _ = stdin.flush();
            }
        }
    }

    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((mut ch, mut stdin)) = guard.take() {
                let _ = stdin.write_all(b"{\"cmd\":\"quit\"}\n");
                let _ = stdin.flush();
                let _ = ch.kill();
                let _ = ch.wait();
            }
        }
        if let Ok(mut guard) = self.fallback_child.lock() {
            if let Some(mut ch) = guard.take() {
                let _ = ch.kill();
                let _ = ch.wait();
            }
        }
    }

    pub fn start<F>(&self, data_dir: &Path, on_event: F)
    where
        F: Fn(Value) + Send + Sync + 'static,
    {
        if let Ok(mut s) = self.sink.lock() {
            *s = Some(Box::new(on_event));
        }
        if self.ensure_daemon() {
            if let Ok(mut guard) = self.daemon.lock() {
                if let Some((_, ref mut stdin)) = *guard {
                    if stdin.write_all(b"{\"cmd\":\"start\"}\n").is_ok() {
                        let _ = stdin.flush();
                        return;
                    }
                }
            }
        }

        // Fallback to Windows System.Speech only if SenseVoice model is not present
        self.stop();
        let script_path = data_dir.join("voice_listen.ps1");
        let mut bytes = vec![0xEFu8, 0xBB, 0xBF];
        bytes.extend_from_slice(VOICE_LISTEN_PS1.as_bytes());
        if let Err(e) = fs::write(&script_path, bytes) {
            if let Ok(g) = self.sink.lock() {
                if let Some(cb) = g.as_ref() {
                    cb(json!({ "ev": "error", "msg": format!("写入语音脚本失败: {}", e) }));
                }
            }
            return;
        }

        let spawned = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-File",
                &script_path.to_string_lossy(),
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();

        let mut child = match spawned {
            Ok(c) => c,
            Err(e) => {
                if let Ok(g) = self.sink.lock() {
                    if let Some(cb) = g.as_ref() {
                        cb(json!({ "ev": "error", "msg": format!("无法启动语音引擎: {}", e) }));
                    }
                }
                return;
            }
        };

        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            return;
        };
        if let Ok(mut guard) = self.fallback_child.lock() {
            *guard = Some(child);
        }
        let holder = Arc::clone(&self.fallback_child);
        let sink_ref = Arc::clone(&self.sink);
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Ok(val) = serde_json::from_str::<Value>(line.trim()) {
                    if let Ok(g) = sink_ref.lock() {
                        if let Some(cb) = g.as_ref() {
                            cb(val);
                        }
                    }
                }
            }
            if let Ok(mut guard) = holder.lock() {
                if let Some(mut ch) = guard.take() {
                    let _ = ch.wait();
                }
            }
            if let Ok(g) = sink_ref.lock() {
                if let Some(cb) = g.as_ref() {
                    cb(json!({ "ev": "ended" }));
                }
            }
        });
    }
}

fn find_tts_worker_assets() -> Option<(PathBuf, PathBuf)> {
    Some((resolve_python_exe()?, resolve_bundled_script("tts_worker.py")?))
}

#[derive(Clone, Default)]
struct TtsEngineRuntime {
    provider: String, // "edge" | "siliconflow" | "fish"
    api_key: String,
    model: String,
    active_pack_id: String,
    custom_voices: std::collections::HashMap<String, String>,
}

fn default_siliconflow_voice_for_pack(pack_id: &str) -> &'static str {
    match pack_id {
        "lively_daily" => "bella",
        "queen_nvguo" => "claire",
        "wukong_sage" => "alex",
        "xiaoxiao_warm" => "anna",
        "xiaoyi_cyber" => "diana",
        "yunjian_mech" => "david",
        "yunxi_anime" => "charles",
        "cyberus_tactical" => "benjamin",
        "liaoning_fun" => "diana",
        "shaanxi_epic" => "benjamin",
        _ => "bella",
    }
}

/// Pre-warmed resident Neural TTS daemon (Edge free / SiliconFlow CosyVoice2 / Fish Audio + local SHA-1 cache).
#[derive(Clone, Default)]
pub struct TtsSessionController {
    daemon: Arc<Mutex<Option<(Child, ChildStdin)>>>,
    sink: VoiceEventSink,
    cache_dir: Arc<Mutex<PathBuf>>,
    engine: Arc<Mutex<TtsEngineRuntime>>,
}

impl TtsSessionController {
    fn ensure_daemon(&self) -> bool {
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((ref mut ch, _)) = *guard {
                if ch.try_wait().ok().flatten().is_none() {
                    return true;
                }
                *guard = None;
            }
        }
        let Some((py, worker)) = find_tts_worker_assets() else {
            return false;
        };
        let cache = self
            .cache_dir
            .lock()
            .ok()
            .map(|p| p.clone())
            .unwrap_or_else(|| PathBuf::from("."));
        let spawned = Command::new(py)
            .arg("-u")
            .arg(&worker)
            .arg(&cache)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        let Ok(mut child) = spawned else {
            return false;
        };
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return false;
        };
        if let Ok(mut guard) = self.daemon.lock() {
            *guard = Some((child, stdin));
        }
        let sink_ref = Arc::clone(&self.sink);
        let daemon_ref = Arc::clone(&self.daemon);
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Ok(val) = serde_json::from_str::<Value>(line.trim()) {
                    if val.get("ev").and_then(|v| v.as_str()) == Some("daemon_ready") {
                        continue;
                    }
                    if let Ok(guard) = sink_ref.lock() {
                        if let Some(cb) = guard.as_ref() {
                            cb(val);
                        }
                    }
                }
            }
            if let Ok(mut g) = daemon_ref.lock() {
                if let Some((mut ch, _)) = g.take() {
                    let _ = ch.wait();
                }
            }
        });
        true
    }

    pub fn warm_up<F>(&self, data_dir: &Path, on_event: F)
    where
        F: Fn(Value) + Send + Sync + 'static,
    {
        if let Ok(mut c) = self.cache_dir.lock() {
            *c = data_dir.join("assets").join("tts_cache");
        }
        if let Ok(mut s) = self.sink.lock() {
            *s = Some(Box::new(on_event));
        }
        let this = self.clone();
        thread::spawn(move || {
            let _ = this.ensure_daemon();
        });
    }

    pub fn configure_engine(&self, cfg: &AppConfig, tts_api_key: &str) {
        if let Ok(mut e) = self.engine.lock() {
            let prov = cfg.settings.ai.tts_provider.trim().to_ascii_lowercase();
            e.provider = if matches!(prov.as_str(), "fish" | "siliconflow") {
                prov
            } else {
                "edge".into()
            };
            e.api_key = tts_api_key.trim().to_string();
            e.model = cfg.settings.ai.tts_model.trim().to_string();
            e.active_pack_id = cfg.settings.ai.active_voice_pack.clone();
            e.custom_voices = cfg.settings.ai.tts_custom_voices.clone();
        }
    }

    pub fn speak(&self, text: &str, voice: &str, gen: u64) -> bool {
        self.speak_styled(text, voice, "+12%", "+0Hz", gen)
    }

    pub fn speak_styled(&self, text: &str, voice: &str, rate: &str, pitch: &str, gen: u64) -> bool {
        self.speak_styled_for_pack(text, voice, rate, pitch, None, gen)
    }

    pub fn speak_styled_for_pack(
        &self,
        text: &str,
        voice: &str,
        rate: &str,
        pitch: &str,
        pack_id_override: Option<&str>,
        gen: u64,
    ) -> bool {
        if !self.ensure_daemon() {
            return false;
        }
        let eng = self.engine.lock().ok().map(|g| g.clone()).unwrap_or_default();
        let pid = pack_id_override.unwrap_or(eng.active_pack_id.as_str());
        let custom_ref = eng
            .custom_voices
            .get(pid)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let ref_id = if eng.provider == "siliconflow" {
            custom_ref.unwrap_or_else(|| default_siliconflow_voice_for_pack(pid).to_string())
        } else {
            custom_ref.unwrap_or_default()
        };
        let payload = json!({
            "gen": gen,
            "text": text,
            "voice": voice,
            "rate": rate,
            "pitch": pitch,
            "provider": eng.provider,
            "api_key": eng.api_key,
            "model": eng.model,
            "ref_id": ref_id,
        });
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((_, ref mut stdin)) = *guard {
                if writeln!(stdin, "{}", payload).is_ok() && stdin.flush().is_ok() {
                    return true;
                }
            }
        }
        false
    }

    pub fn prewarm_phrases(&self, phrases: &[String], voice: &str, rate: &str, pitch: &str) -> bool {
        if phrases.is_empty() || !self.ensure_daemon() {
            return false;
        }
        let eng = self.engine.lock().ok().map(|g| g.clone()).unwrap_or_default();
        let pid = eng.active_pack_id.as_str();
        let custom_ref = eng
            .custom_voices
            .get(pid)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let ref_id = if eng.provider == "siliconflow" {
            custom_ref.unwrap_or_else(|| default_siliconflow_voice_for_pack(pid).to_string())
        } else {
            custom_ref.unwrap_or_default()
        };
        let payload = json!({
            "cmd": "prewarm",
            "phrases": phrases,
            "voice": voice,
            "rate": rate,
            "pitch": pitch,
            "provider": eng.provider,
            "api_key": eng.api_key,
            "model": eng.model,
            "ref_id": ref_id,
        });
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((_, ref mut stdin)) = *guard {
                if writeln!(stdin, "{}", payload).is_ok() && stdin.flush().is_ok() {
                    return true;
                }
            }
        }
        false
    }

    pub fn download_pack(&self, pack: &VoicePackSpec) -> bool {
        if !self.ensure_daemon() {
            return false;
        }
        let payload = json!({
            "cmd": "download_pack",
            "pack_id": pack.id,
            "voice": pack.voice,
            "rate": pack.rate,
            "pitch": pack.pitch,
            "phrases": pack.phrases,
        });
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((_, ref mut stdin)) = *guard {
                if writeln!(stdin, "{}", payload).is_ok() && stdin.flush().is_ok() {
                    return true;
                }
            }
        }
        false
    }

    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.daemon.lock() {
            if let Some((mut ch, mut stdin)) = guard.take() {
                let _ = stdin.write_all(b"{\"cmd\":\"quit\"}\n");
                let _ = stdin.flush();
                let _ = ch.kill();
                let _ = ch.wait();
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgySessionInfo {
    pub id: String,
    pub source: String, // "app" | "cli"
    pub title: String,
    pub updated_label: String,
    pub updated_ts: u64,
    pub linked_cli_id: Option<String>,
}

fn load_agy_session_links(data_dir: &Path) -> std::collections::HashMap<String, String> {
    let p = data_dir.join("agy_session_links.json");
    fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_agy_session_link(data_dir: &Path, app_id: &str, cli_id: &str) {
    let mut map = load_agy_session_links(data_dir);
    map.insert(app_id.to_string(), cli_id.to_string());
    let p = data_dir.join("agy_session_links.json");
    if let Ok(raw) = serde_json::to_string_pretty(&map) {
        let _ = fs::write(p, raw);
    }
}

fn extract_user_request_preview(raw_content: &str) -> String {
    let inner = if let Some(s) = raw_content.find("<USER_REQUEST>") {
        let after = &raw_content[s + "<USER_REQUEST>".len()..];
        if let Some(e) = after.find("</USER_REQUEST>") {
            &after[..e]
        } else {
            after
        }
    } else {
        raw_content
    };
    inner
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("<CONTEXT_SUMMARY>") && !l.starts_with("The following"))
        .unwrap_or("")
        .replace('\r', "")
        .chars()
        .take(44)
        .collect()
}

/// Extracts compact recent context from an Antigravity App `transcript.jsonl` for seamless App -> CLI handoff.
pub fn extract_handoff_from_jsonl(raw_jsonl: &str) -> String {
    let mut turns: Vec<(&'static str, String)> = Vec::new();
    for line in raw_jsonl.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let typ = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        if typ == "USER_INPUT" {
            if let Some(c) = v.get("content").and_then(|x| x.as_str()) {
                let req = extract_user_request_preview(c);
                let full_inner = if let Some(s) = c.find("<USER_REQUEST>") {
                    let after = &c[s + "<USER_REQUEST>".len()..];
                    after.split("</USER_REQUEST>").next().unwrap_or(after).trim()
                } else {
                    c.trim()
                };
                let snippet: String = if !full_inner.is_empty() {
                    full_inner.replace('\n', " ").chars().take(260).collect()
                } else {
                    req
                };
                if !snippet.is_empty() {
                    turns.push(("用户", snippet));
                }
            }
        } else if typ == "PLANNER_RESPONSE" {
            if let Some(c) = v.get("content").and_then(|x| x.as_str()) {
                let clean: String = c
                    .replace('\n', " ")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .take(300)
                    .collect();
                if !clean.is_empty() {
                    turns.push(("反重力", clean));
                }
            }
        }
    }
    let start = turns.len().saturating_sub(8);
    let mut out = String::new();
    for (role, text) in &turns[start..] {
        let entry = format!("- {}：{}\n", role, text);
        if out.len() + entry.len() > 2800 {
            break;
        }
        out.push_str(&entry);
    }
    out.trim().to_string()
}

pub fn parse_agy_conversations_list(raw: &str) -> Vec<AgySessionInfo> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.len() < 36 || !t.chars().take(8).all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let id = t.split_whitespace().next().unwrap_or("").to_string();
        if id.len() < 32 || !id.contains('-') {
            continue;
        }
        let rest = t[id.len()..].trim();
        let parts: Vec<&str> = rest.split_whitespace().collect();
        // Format: <SIZE_NUM> <UNIT> <DATE> <TIME> <STATUS> <TITLE...>
        let updated_label = if parts.len() >= 4 {
            format!("{} {}", parts[2], parts[3])
        } else {
            "CLI 会话".to_string()
        };
        let title = if parts.len() >= 6 {
            parts[5..].join(" ").chars().take(44).collect()
        } else {
            format!("CLI 会话 {}", &id[..8])
        };
        out.push(AgySessionInfo {
            id,
            source: "cli".into(),
            title,
            updated_label,
            updated_ts: 1,
            linked_cli_id: None,
        });
    }
    out
}

/// Lists recent Antigravity App sessions (read-only from `.gemini/antigravity/brain`) and `agy` CLI sessions.
pub fn list_antigravity_sessions(data_dir: &Path) -> Vec<AgySessionInfo> {
    let links = load_agy_session_links(data_dir);
    let mut sessions = Vec::new();

    if let Ok(profile) = std::env::var("USERPROFILE") {
        let brain_dir = PathBuf::from(profile).join(".gemini").join("antigravity").join("brain");
        if let Ok(entries) = fs::read_dir(brain_dir) {
            let mut app_cands: Vec<(u64, String, PathBuf)> = Vec::new();
            for entry in entries.flatten() {
                let id = entry.file_name().to_string_lossy().to_string();
                if id.len() < 16 || !id.contains('-') {
                    continue;
                }
                let tr = entry.path().join(".system_generated").join("logs").join("transcript.jsonl");
                if let Ok(meta) = fs::metadata(&tr) {
                    let ts = meta
                        .modified()
                        .ok()
                        .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    if ts > 0 && meta.len() > 20 {
                        app_cands.push((ts, id, tr));
                    }
                }
            }
            app_cands.sort_by(|a, b| b.0.cmp(&a.0));
            for (ts, id, tr) in app_cands.into_iter().take(10) {
                let mut title = format!("App 会话 {}", &id[..8]);
                if let Ok(file) = fs::File::open(&tr) {
                    let reader = BufReader::new(file);
                    let mut latest_req = String::new();
                    let mut first_req = String::new();
                    for line in reader.lines().map_while(Result::ok) {
                        if line.contains("\"USER_INPUT\"") {
                            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                                if let Some(c) = v.get("content").and_then(|x| x.as_str()) {
                                    let p = extract_user_request_preview(c);
                                    if !p.is_empty() {
                                        if first_req.is_empty() {
                                            first_req = p.clone();
                                        }
                                        latest_req = p;
                                    }
                                }
                            }
                        }
                    }
                    if !latest_req.is_empty() {
                        title = latest_req;
                    } else if !first_req.is_empty() {
                        title = first_req;
                    }
                }
                let now_ts = SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(ts);
                let age = now_ts.saturating_sub(ts);
                let updated_label = if age < 120 {
                    "刚刚活跃".into()
                } else if age < 3600 {
                    format!("{} 分钟前", age / 60)
                } else if age < 86400 {
                    format!("{} 小时前", age / 3600)
                } else {
                    format!("{} 天前", age / 86400)
                };
                let linked_cli_id = links.get(&id).cloned();
                sessions.push(AgySessionInfo {
                    id,
                    source: "app".into(),
                    title,
                    updated_label,
                    updated_ts: ts,
                    linked_cli_id,
                });
            }
        }
    }

    if let Some(agy_bin) = find_agy_cli() {
        if let Ok(out) = Command::new(agy_bin)
            .args(["conversations", "list"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            let linked_set: std::collections::HashSet<String> = links.values().cloned().collect();
            for mut s in parse_agy_conversations_list(&text) {
                if !linked_set.contains(&s.id) {
                    s.updated_ts = 1;
                    sessions.push(s);
                }
            }
        }
    }

    sessions
}

pub fn find_agy_cli() -> Option<PathBuf> {
    static AGY_CLI_CACHE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    AGY_CLI_CACHE
        .get_or_init(|| {
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                let cand = PathBuf::from(local).join("agy").join("bin").join("agy.exe");
                if cand.is_file() {
                    return Some(cand);
                }
            }
            let fallback = PathBuf::from("agy.exe");
            if Command::new(&fallback)
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            {
                return Some(fallback);
            }
            None
        })
        .clone()
}

/// Dispatches a background self-modification task directly into the dedicated ImmersiveDeck
/// Self-Dev CLI session (`%LOCALAPPDATA%\ImmersiveDeck\self_dev_session.txt`) seeded with
/// `ARCHITECTURE.md` + current session context. Automatically compiles, unit-tests, commits,
/// and hot-deploys via `ImmersiveDeck_CyberusService`!
pub fn spawn_self_dev_cli_task<F1, F2>(
    data_dir: PathBuf,
    user_prompt: String,
    on_stream: F1,
    on_done: F2,
) -> bool
where
    F1: Fn(String, String) + Send + Sync + 'static,
    F2: Fn(bool, String) + Send + 'static,
{
    let self_dev_file = data_dir.join("self_dev_session.txt");
    let saved_id = fs::read_to_string(&self_dev_file)
        .ok()
        .map(|s| s.trim_start_matches('\u{FEFF}').trim().to_string())
        .filter(|s| s.len() >= 16 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));

    let wrapped = format!(
        "【一键语音后台改装任务 · ImmersiveDeck 专属自我迭代会话】\n\
        请严格遵循仓库根目录 ARCHITECTURE.md 与 README.md 中的架构、单测、安全红线和热部署流程，直接完成以下用户需求并编译验证生效，最后给出一句简明中文战报：\n\n{}",
        user_prompt.trim()
    );

    let target = Some((saved_id.unwrap_or_default(), "self_dev".to_string()));
    spawn_antigravity_cli_task(data_dir, wrapped, target, on_stream, on_done)
}

/// Runs a delegated task directly through the official Antigravity CLI (`agy`) in a dedicated
/// persistent session (`--conversation <id>`), or bridges an Antigravity App session seamlessly
/// into a persistent linked `agy` CLI session — zero switching, zero confirmation, live streaming into AI 领域!
pub fn spawn_antigravity_cli_task<F1, F2>(
    data_dir: PathBuf,
    prompt: String,
    target_session: Option<(String, String)>, // Optional (id, "app" | "cli" | "latest_app")
    on_stream: F1,
    on_done: F2,
) -> bool
where
    F1: Fn(String, String) + Send + Sync + 'static,
    F2: Fn(bool, String) + Send + 'static,
{
    let Some(agy_bin) = find_agy_cli() else {
        return false;
    };
    thread::spawn(move || {
        let session_file = data_dir.join("agy_session.txt");
        let self_dev_file = data_dir.join("self_dev_session.txt");
        let mut is_self_dev_track = false;
        let mut effective_prompt = prompt.clone();
        let mut bind_app_id: Option<String> = None;

        // Resolve target session: strict isolation between dedicated Self-Dev CLI session vs General CLI session!
        let mut resolved_conv: Option<String> = None;
        match target_session {
            Some((id, src)) if src == "self_dev" => {
                is_self_dev_track = true;
                if id.len() >= 16 {
                    resolved_conv = Some(id);
                }
            }
            Some((id, src)) if src == "cli" && id.len() >= 16 => {
                resolved_conv = Some(id);
            }
            Some((id, src)) if src == "app" || src == "latest_app" => {
                let app_id = if src == "latest_app" || id.is_empty() {
                    list_antigravity_sessions(&data_dir)
                        .into_iter()
                        .find(|s| s.source == "app")
                        .map(|s| s.id)
                } else {
                    Some(id)
                };
                if let Some(aid) = app_id {
                    let links = load_agy_session_links(&data_dir);
                    if let Some(existing_cli) = links.get(&aid) {
                        resolved_conv = Some(existing_cli.clone());
                        on_stream(
                            "AGY".into(),
                            format!("续跑已桥接会话 App({}) → CLI({})", &aid[..aid.len().min(8)], &existing_cli[..existing_cli.len().min(8)]),
                        );
                    } else {
                        // First-time bridge from Antigravity App transcript -> persistent CLI session!
                        bind_app_id = Some(aid.clone());
                        if let Ok(profile) = std::env::var("USERPROFILE") {
                            let tr_path = PathBuf::from(profile)
                                .join(".gemini")
                                .join("antigravity")
                                .join("brain")
                                .join(&aid)
                                .join(".system_generated")
                                .join("logs")
                                .join("transcript.jsonl");
                            if let Ok(raw) = fs::read_to_string(&tr_path) {
                                let handoff = extract_handoff_from_jsonl(&raw);
                                if !handoff.is_empty() {
                                    effective_prompt = format!(
                                        "【跨端桥接续跑 · 来源 Antigravity App 会话 {}】\n以下是该会话最近的对话进度摘要，请无缝承接上下文并直接执行用户新指令（无需再次询问确认）：\n{}\n\n【用户本次续跑指令】：\n{}",
                                        &aid[..aid.len().min(8)],
                                        handoff,
                                        prompt
                                    );
                                    on_stream("AGY".into(), format!("已载入 App 会话 {} 上下文，正在建立 CLI 桥接...", &aid[..aid.len().min(8)]));
                                }
                            }
                        }
                    }
                }
            }
            _ => {
                resolved_conv = fs::read_to_string(&session_file)
                    .ok()
                    .map(|s| s.trim_start_matches('\u{FEFF}').trim().to_string())
                    .filter(|s| {
                        !s.is_empty()
                            && s.len() >= 16
                            && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                    });
            }
        }

        let work_dir = std::env::var("IMDECK_REPO_DIR")
            .ok()
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .or_else(|| {
                std::env::current_exe().ok().and_then(|exe| {
                    exe.ancestors()
                        .find(|a| a.join("Cargo.toml").is_file())
                        .map(|p| p.to_path_buf())
                })
            })
            .or_else(|| std::env::current_dir().ok().filter(|p| p.is_dir()))
            .or_else(|| std::env::var("USERPROFILE").ok().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from(r"C:\"));

        let run_once = |conv_opt: Option<&str>, prompt_text: &str| -> (bool, String, String) {
            let mut cmd = Command::new(&agy_bin);
            cmd.arg("-p")
                .arg(prompt_text)
                .arg("--output-format")
                .arg("stream-json")
                .arg("--dangerously-skip-permissions")
                .current_dir(&work_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .creation_flags(CREATE_NO_WINDOW);
            if let Some(cid) = conv_opt {
                cmd.arg("--conversation").arg(cid);
            }

            let Ok(mut child) = cmd.spawn() else {
                return (false, String::new(), "启动 agy.exe 进程失败".into());
            };

            let stderr_handle = child.stderr.take().map(|err_pipe| {
                thread::spawn(move || {
                    let mut buf = String::new();
                    let reader = BufReader::new(err_pipe);
                    for line in reader.lines().map_while(Result::ok) {
                        if buf.len() < 1200 {
                            buf.push_str(&line);
                            buf.push(' ');
                        }
                    }
                    buf
                })
            });

            let mut final_response = String::new();
            let mut ok = false;
            let mut text_buf = String::new();

            if let Some(stdout) = child.stdout.take() {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                        let ev = val.get("event").and_then(|v| v.as_str()).unwrap_or("");
                        if ev == "init" {
                            if let Some(cid) = val.get("conversation_id").and_then(|v| v.as_str()) {
                                let clean_cid = cid.trim_start_matches('\u{FEFF}').trim();
                                if !clean_cid.is_empty() {
                                    let _ = fs::write(&session_file, clean_cid);
                                    if let Some(ref aid) = bind_app_id {
                                        save_agy_session_link(&data_dir, aid, clean_cid);
                                    }
                                    on_stream("AGY".into(), format!("反重力 CLI 会话已连通 ({}) · 全自动免确认", &clean_cid[..clean_cid.len().min(8)]));
                                }
                            }
                        } else if ev == "step_update" {
                            if let Some(su) = val.get("step_update") {
                                let stype = su.get("step_type").and_then(|v| v.as_str()).unwrap_or("");
                                if stype == "tool" || stype == "tool_call" {
                                    if !text_buf.trim().is_empty() {
                                        on_stream("AGY".into(), text_buf.trim().to_string());
                                        text_buf.clear();
                                    }
                                    if let Some(tname) = su.get("tool_name").or_else(|| su.get("name")).and_then(|v| v.as_str()) {
                                        on_stream("AGENT".into(), format!("Calling {}()", tname));
                                    }
                                } else if stype == "thinking" {
                                    if let Some(th) = su.get("text_delta").or_else(|| su.get("text")).and_then(|v| v.as_str()) {
                                        let c: String = th.replace('\n', " ").trim().chars().take(48).collect();
                                        if !c.is_empty() {
                                            on_stream("AGY".into(), format!("思考 · {}", c));
                                        }
                                    }
                                } else if stype == "agent_response" || stype == "text" {
                                    if let Some(delta) = su.get("text_delta").or_else(|| su.get("text")).and_then(|v| v.as_str()) {
                                        text_buf.push_str(delta);
                                        while let Some(nl) = text_buf.find('\n') {
                                            let seg = text_buf[..nl].trim().to_string();
                                            text_buf.drain(..=nl);
                                            if !seg.is_empty() {
                                                on_stream("AGY".into(), seg);
                                            }
                                        }
                                        if text_buf.chars().count() >= 34 {
                                            let seg = text_buf.trim().to_string();
                                            text_buf.clear();
                                            if !seg.is_empty() {
                                                on_stream("AGY".into(), seg);
                                            }
                                        }
                                    }
                                }
                            }
                        } else if ev == "message" || ev == "assistant" {
                            if let Some(txt) = val.pointer("/message/content").or_else(|| val.get("content")).and_then(|v| v.as_str()) {
                                for ln in txt.lines().map(str::trim).filter(|s| !s.is_empty()).take(4) {
                                    on_stream("AGY".into(), ln.chars().take(80).collect());
                                }
                            }
                        } else if ev == "result" {
                            if !text_buf.trim().is_empty() {
                                on_stream("AGY".into(), text_buf.trim().to_string());
                                text_buf.clear();
                            }
                            if let Some(res) = val.get("result") {
                                if let Some(cid) = res.get("conversation_id").and_then(|v| v.as_str()) {
                                    let clean_cid = cid.trim_start_matches('\u{FEFF}').trim();
                                    if !clean_cid.is_empty() {
                                        if is_self_dev_track {
                                            let _ = fs::write(&self_dev_file, clean_cid);
                                        } else {
                                            let _ = fs::write(&session_file, clean_cid);
                                        }
                                        if let Some(ref aid) = bind_app_id {
                                            save_agy_session_link(&data_dir, aid, clean_cid);
                                        }
                                    }
                                }
                                let status = res.get("status").and_then(|v| v.as_str()).unwrap_or("");
                                ok = status.eq_ignore_ascii_case("SUCCESS");
                                if let Some(resp) = res.get("response").and_then(|v| v.as_str()) {
                                    final_response = resp.trim().to_string();
                                    if !final_response.is_empty() {
                                        let preview: String = final_response.replace('\n', " ").chars().take(84).collect();
                                        on_stream("AGY".into(), format!("✓ {}", preview));
                                    }
                                } else if let Some(err) = res.get("error").and_then(|v| v.as_str()) {
                                    final_response = err.trim().to_string();
                                }
                            }
                        }
                    }
                }
            }

            let exit_ok = child.wait().map(|s| s.success()).unwrap_or(false);
            let err_text = stderr_handle
                .and_then(|h| h.join().ok())
                .unwrap_or_default()
                .trim()
                .to_string();
            if !ok && exit_ok && !final_response.is_empty() {
                ok = true;
            }
            (ok, final_response, err_text)
        };

        on_stream("AGY".into(), "正在后台静默唤醒反重力 CLI（免切窗 · 免确认）...".into());
        let (mut ok, mut final_response, mut err_text) = run_once(resolved_conv.as_deref(), &effective_prompt);
        // If resuming a saved conversation failed without a response, auto-reset and start a fresh session once!
        if !ok && resolved_conv.is_some() && final_response.is_empty() {
            let _ = fs::remove_file(&session_file);
            on_stream("AGY".into(), "旧会话不可用，正在自动新建 CLI 会话重试...".into());
            let retry = run_once(None, &effective_prompt);
            ok = retry.0;
            final_response = retry.1;
            err_text = retry.2;
        }

        let raw_msg = if !final_response.is_empty() {
            final_response
        } else {
            err_text
        };
        let concise: String = raw_msg
            .replace(['\r', '\n', '*', '`', '#'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(120)
            .collect();
        if ok {
            let msg = if concise.is_empty() {
                "反重力后台会话已经搞定啦！".to_string()
            } else {
                format!("反重力刚搞定了：{}", concise)
            };
            on_done(true, msg);
        } else {
            let msg = if concise.is_empty() {
                "反重力 CLI 执行遇到了一点小问题，你可以查看详情。".to_string()
            } else {
                format!("反重力这边报了个错：{}", concise)
            };
            on_done(false, msg);
        }
    });
    true
}

pub fn find_cua_driver_bin() -> Option<PathBuf> {
    static CUA_BIN_CACHE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    CUA_BIN_CACHE
        .get_or_init(|| {
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                let cand = PathBuf::from(local)
                    .join("Programs")
                    .join("Cua")
                    .join("cua-driver")
                    .join("bin")
                    .join("cua-driver.exe");
                if cand.is_file() {
                    return Some(cand);
                }
            }
            let fallback = PathBuf::from("cua-driver.exe");
            if Command::new(&fallback)
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            {
                return Some(fallback);
            }
            None
        })
        .clone()
}

fn find_python_and_script(script_name: &str) -> Option<(PathBuf, PathBuf)> {
    Some((resolve_python_exe()?, resolve_bundled_script(script_name)?))
}

/// Runs the embedded Desktop Automation Agent — preferring `cua-driver.exe` (background delivery mode,
/// zero mouse/focus hijack!) via `cua_agent.py`, falling back to `gui_agent.py` if `cua-driver` is absent.
/// Returns `Some("cua")` or `Some("uia")` on launch, `None` if unavailable.
pub fn spawn_gui_agent_task<F1, F2>(
    api_base: String,
    api_key: String,
    model: String,
    goal: String,
    on_stream: F1,
    on_done: F2,
) -> Option<&'static str>
where
    F1: Fn(String, String) + Send + 'static,
    F2: Fn(bool, String) + Send + 'static,
{
    let (engine, py, script, cua_bin_opt) = if let (Some(cua_bin), Some((py, sc))) =
        (find_cua_driver_bin(), find_python_and_script("cua_agent.py"))
    {
        ("cua", py, sc, Some(cua_bin))
    } else if let Some((py, sc)) = find_python_and_script("gui_agent.py") {
        ("uia", py, sc, None)
    } else {
        return None;
    };

    let stream_tag = if engine == "cua" { "CUA" } else { "AGENT" };
    thread::spawn(move || {
        let payload = json!({
            "goal": goal,
            "api_base": api_base,
            "api_key": api_key,
            "model": model,
            "max_steps": if engine == "cua" { 10 } else { 8 },
            "cua_bin": cua_bin_opt.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        })
        .to_string();

        let Ok(mut child) = Command::new(py)
            .arg("-u")
            .arg(&script)
            .arg(&payload)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        else {
            on_done(false, "无法启动桌面自动操作代理".into());
            return;
        };

        let mut finished = false;
        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Ok(val) = serde_json::from_str::<Value>(line.trim()) {
                    let ev = val.get("ev").and_then(|v| v.as_str()).unwrap_or("");
                    if ev == "step" {
                        if let Some(m) = val.get("msg").and_then(|v| v.as_str()) {
                            on_stream(stream_tag.into(), m.to_string());
                        }
                    } else if ev == "done" {
                        finished = true;
                        let ok = val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                        let summary = val
                            .get("summary")
                            .and_then(|v| v.as_str())
                            .unwrap_or("桌面界面操作已完成")
                            .to_string();
                        on_done(ok, summary);
                    }
                }
            }
        }
        let _ = child.wait();
        if !finished {
            on_done(false, "桌面界面操作已提前中断".into());
        }
    });
    Some(engine)
}

fn find_music_worker_assets() -> Option<(PathBuf, PathBuf)> {
    Some((resolve_python_exe()?, resolve_bundled_script("music_worker.py")?))
}

/// Persistent lightweight Windows SMTC + Synced LRC Lyric watcher for QQMusic / NetEase / Spotify.
#[derive(Clone, Default)]
pub struct MusicWatcherController {
    child: Arc<Mutex<Option<Child>>>,
    stopped: Arc<std::sync::atomic::AtomicBool>,
}

impl MusicWatcherController {
    pub fn start<F>(&self, on_state: F)
    where
        F: Fn(Value) + Send + Sync + 'static,
    {
        let holder = Arc::clone(&self.child);
        let stopped = Arc::clone(&self.stopped);
        thread::spawn(move || {
            while !stopped.load(std::sync::atomic::Ordering::Relaxed) {
                let Some((py, worker)) = find_music_worker_assets() else {
                    thread::sleep(Duration::from_secs(3));
                    continue;
                };
                let Ok(mut ch) = Command::new(py)
                    .arg("-u")
                    .arg(&worker)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn()
                else {
                    thread::sleep(Duration::from_secs(3));
                    continue;
                };
                let Some(stdout) = ch.stdout.take() else {
                    let _ = ch.kill();
                    thread::sleep(Duration::from_secs(3));
                    continue;
                };
                if let Ok(mut g) = holder.lock() {
                    *g = Some(ch);
                }
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(val) = serde_json::from_str::<Value>(line.trim()) {
                        on_state(val);
                    }
                }
                if let Ok(mut g) = holder.lock() {
                    if let Some(mut c) = g.take() {
                        let _ = c.wait();
                    }
                }
                if !stopped.load(std::sync::atomic::Ordering::Relaxed) {
                    thread::sleep(Duration::from_secs(2));
                }
            }
        });
    }

    pub fn shutdown(&self) {
        self.stopped.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut g) = self.child.lock() {
            if let Some(mut ch) = g.take() {
                let _ = ch.kill();
                let _ = ch.wait();
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SongStory {
    pub title: String,
    pub artist: String,
    pub era_tag: String,
    pub story: String,
    pub mood_line: String,
    /// Visual impact archetype: "passion" | "heartbreak" | "nostalgia" | "dreamy" | "cyberpunk"
    pub vibe: String,
    pub accent_primary: String,
    pub accent_secondary: String,
    /// Emotional visual impact strength 0.35..=1.0
    pub impact: f32,
    #[serde(default)]
    pub comments: Vec<String>,
}

fn infer_fallback_vibe(title: &str, lyric: &str) -> String {
    let s = format!("{} {}", title, lyric).to_ascii_lowercase();
    if ["三天三夜", "跳", "摇滚", "狂欢", "燃", "傲娇", "不顾一切", "嗨", "火", "rock", "fire", "wild", "boom", "渴了"]
        .iter()
        .any(|k| s.contains(k))
    {
        return "passion".into();
    }
    if ["快乐", "哭", "泪", "雨", "痛", "分", "孤单", "寂寞", "想念", "心碎", "遗憾", "sad", "rain", "cry", "alone"]
        .iter()
        .any(|k| s.contains(k))
    {
        return "heartbreak".into();
    }
    if ["电", "夜店", "霓虹", "舞", "good", "night", "party", "club", "neon", "disco", "remix", "dj"]
        .iter()
        .any(|k| s.contains(k))
    {
        return "cyberpunk".into();
    }
    if ["青春", "回忆", "那年", "老", "旧", "时光", "故事", "昨天", "童年", "岁月", "memory"]
        .iter()
        .any(|k| s.contains(k))
    {
        return "nostalgia".into();
    }
    "dreamy".into()
}

fn normalize_vibe(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "passion" | "rebellious" | "rock" | "fierce" | "fire" | "angry" | "epic" => "passion".into(),
        "heartbreak" | "melancholy" | "sad" | "rain" | "lonely" | "healing" => "heartbreak".into(),
        "nostalgia" | "warm" | "vintage" | "retro" | "memory" | "youth" => "nostalgia".into(),
        "dreamy" | "serene" | "starry" | "ethereal" | "calm" | "chill" => "dreamy".into(),
        "cyberpunk" | "euphoric" | "electronic" | "neon" | "dance" | "party" => "cyberpunk".into(),
        _ => "dreamy".into(),
    }
}

fn sanitize_hex_color(raw: &str, fallback: &str) -> String {
    let t = raw.trim();
    if t.starts_with('#')
        && (t.len() == 7 || t.len() == 4)
        && t[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        t.to_string()
    } else {
        fallback.to_string()
    }
}

fn default_vibe_palette(vibe: &str) -> (&'static str, &'static str) {
    match vibe {
        "passion" => ("#ff3b6b", "#ff9e2c"),
        "heartbreak" => ("#38bdf8", "#6366f1"),
        "nostalgia" => ("#f59e0b", "#fb7185"),
        "cyberpunk" => ("#00f5ff", "#e879f9"),
        _ => ("#5eead4", "#a78bfa"),
    }
}

pub fn parse_song_story_json(raw: &str, title: &str, artist: &str) -> SongStory {
    let trimmed = raw.trim();
    let stripped = if let Some(rest) = trimmed.strip_prefix("```json") {
        rest.trim().trim_end_matches("```").trim()
    } else if let Some(rest) = trimmed.strip_prefix("```") {
        rest.trim().trim_end_matches("```").trim()
    } else {
        trimmed
    };
    let slice = if let (Some(a), Some(b)) = (stripped.find('{'), stripped.rfind('}')) {
        if a <= b { &stripped[a..=b] } else { stripped }
    } else {
        stripped
    };

    if let Ok(v) = serde_json::from_str::<Value>(slice) {
        let vibe = normalize_vibe(v.get("vibe").and_then(|x| x.as_str()).unwrap_or("dreamy"));
        let (def1, def2) = default_vibe_palette(&vibe);
        let era_tag = v
            .get("era_tag")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("音乐意境")
            .chars()
            .take(28)
            .collect();
        let story = v
            .get("story")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("旋律响起的那一刻，情绪便顺着鼓点与人声缓缓铺开。")
            .chars()
            .take(150)
            .collect();
        let mood_line = v
            .get("mood_line")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("声浪所至，皆是心境。")
            .chars()
            .take(36)
            .collect();
        let accent_primary = sanitize_hex_color(
            v.get("accent_primary").and_then(|x| x.as_str()).unwrap_or(""),
            def1,
        );
        let accent_secondary = sanitize_hex_color(
            v.get("accent_secondary").and_then(|x| x.as_str()).unwrap_or(""),
            def2,
        );
        let impact = v
            .get("impact")
            .and_then(|x| x.as_f64())
            .map(|n| (n as f32).clamp(0.35, 1.0))
            .unwrap_or(0.75);
        let comments: Vec<String> = v
            .get("comments")
            .and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|c| c.as_str())
                    .map(|s| s.trim().chars().take(72).collect::<String>())
                    .filter(|s| !s.is_empty())
                    .take(3)
                    .collect()
            })
            .unwrap_or_default();
        return SongStory {
            title: title.to_string(),
            artist: artist.to_string(),
            era_tag,
            story,
            mood_line,
            vibe,
            accent_primary,
            accent_secondary,
            impact,
            comments,
        };
    }

    let fb_vibe = infer_fallback_vibe(title, "");
    let (def1, def2) = default_vibe_palette(&fb_vibe);
    SongStory {
        title: title.to_string(),
        artist: artist.to_string(),
        era_tag: if artist.is_empty() { "此刻旋律".into() } else { format!("{} · 声影", artist) },
        story: String::new(),
        mood_line: String::new(),
        vibe: fb_vibe,
        accent_primary: def1.into(),
        accent_secondary: def2.into(),
        impact: 0.72,
        comments: Vec::new(),
    }
}

/// Fetches a real creative backstory, curated listener reflections, and visual impact vibe for the playing song,
/// caching valid AI results in `%LOCALAPPDATA%\ImmersiveDeck\assets\song_stories.json`.
pub fn fetch_or_load_song_story(
    data_dir: &Path,
    api_base_url: &str,
    api_key: &str,
    model: &str,
    title: &str,
    artist: &str,
    lyric_hint: &str,
) -> Result<SongStory, String> {
    let key = format!("{}||{}", title.trim().to_ascii_lowercase(), artist.trim().to_ascii_lowercase());
    let cache_path = data_dir.join("assets").join("song_stories.json");
    let mut map: std::collections::HashMap<String, SongStory> = fs::read_to_string(&cache_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    if let Some(hit) = map.get(&key) {
        // Ignore stale generic fallback entries from older versions
        if !hit.story.trim().is_empty() && !hit.story.contains("在旋律流转间勾勒出独特的情绪张力") {
            return Ok(hit.clone());
        }
    }

    if api_key.trim().is_empty() {
        return Ok(parse_song_story_json("", title, artist));
    }

    let endpoint = format!("{}/chat/completions", api_base_url.trim_end_matches('/'));
    let sys_prompt = r#"你是一位资深乐评人、音乐纪录片导演与热评策展人。根据歌名、歌手与歌词片段，挖掘这首歌真实的创作背景、发行故事或文化记忆（词曲作者、所属专辑、演唱会名场面或背后故事），并给出2条有共鸣、有趣或走心的听众乐评风格短评，再匹配最准确的视觉冲击氛围。
严格只输出一个 JSON 对象，不要附加任何解释：
{
  "era_tag": "发行年份与专辑/风格标签，如 1999 · 《我可以抱你吗？爱人》 或 2006 · 都市疗愈情歌（不确定年份就写风格，不要瞎编）",
  "story": "真实、有信息量且有电影画面感的歌曲创作背景/幕后故事（65~105字，拒绝空泛套话）",
  "mood_line": "一句凝练意境金句（10~18字）",
  "comments": ["一条真实走心或有趣有梗的听歌短评（18~42字）", "另一条不同角度的精彩短评（18~42字）"],
  "vibe": "必须从以下5个词中精确选1个，不要总选dreamy：passion(燃/狂欢/摇滚/现场蹦迪/宣泄/傲娇), heartbreak(雨夜/伤感/思念/哭泣/疗愈释怀), nostalgia(温暖怀旧/青春回忆/旧时光/经典老歌), cyberpunk(霓虹电子/舞曲/迷幻/潮流律动), dreamy(空灵/星空/晚风/轻柔治愈)",
  "accent_primary": "最契合该曲情绪的主色调HEX，如 #ff3b6b",
  "accent_secondary": "副色调HEX，如 #ff9e2c",
  "impact": 0.45到1.0之间的数字（狂欢燃曲/摇滚给0.88-0.98，深情雨夜给0.70-0.84，温柔轻缓给0.48-0.64）
}"#;

    let user_prompt = format!(
        "歌曲：《{}》\n歌手：{}\n当前歌词片段：{}",
        title.trim(),
        if artist.trim().is_empty() { "未知" } else { artist.trim() },
        if lyric_hint.trim().is_empty() { "无" } else { lyric_hint.trim() }
    );

    // Note: Do NOT cap max_tokens tightly because reasoning models (e.g. deepseek-v4.1-flash)
    // spend tokens in reasoning_content before emitting final JSON content.
    let req_payload = json!({
        "model": model,
        "temperature": 0.6,
        "messages": [
            { "role": "system", "content": sys_prompt },
            { "role": "user", "content": user_prompt }
        ]
    });
    let body_str = serde_json::to_string(&req_payload).map_err(|e| e.to_string())?;
    let resp_text = winhttp_post_json(&endpoint, api_key, &body_str)?;
    let resp_json: Value = serde_json::from_str(&resp_text).map_err(|e| e.to_string())?;
    let content = resp_json
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let story = parse_song_story_json(content, title, artist);

    // Only cache genuine AI-generated stories, never empty fallbacks
    if !story.story.trim().is_empty() {
        if map.len() >= 120 {
            if let Some(first_k) = map.keys().next().cloned() {
                map.remove(&first_k);
            }
        }
        map.insert(key, story.clone());
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(serialized) = serde_json::to_string_pretty(&map) {
            let _ = fs::write(&cache_path, serialized);
        }
    }
    Ok(story)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowWhisper {
    pub key: String,
    pub hover: String,
    pub open: String,
    pub close: String,
}

pub fn parse_window_whispers_json(raw: &str) -> Vec<WindowWhisper> {
    let trimmed = raw.trim();
    let stripped = if let Some(rest) = trimmed.strip_prefix("```json") {
        rest.trim().trim_end_matches("```").trim()
    } else if let Some(rest) = trimmed.strip_prefix("```") {
        rest.trim().trim_end_matches("```").trim()
    } else {
        trimmed
    };
    let slice = if let (Some(a), Some(b)) = (stripped.find('['), stripped.rfind(']')) {
        if a <= b { &stripped[a..=b] } else { stripped }
    } else if let (Some(a), Some(b)) = (stripped.find('{'), stripped.rfind('}')) {
        if a <= b { &stripped[a..=b] } else { stripped }
    } else {
        stripped
    };

    let arr: Vec<Value> = if let Ok(v) = serde_json::from_str::<Vec<Value>>(slice) {
        v
    } else if let Ok(obj) = serde_json::from_str::<Value>(slice) {
        obj.get("items")
            .or_else(|| obj.get("whispers"))
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default()
    } else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for item in arr {
        let key = item.get("key").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if key.is_empty() {
            continue;
        }
        let hover = item
            .get("hover")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .chars()
            .take(54)
            .collect::<String>();
        let open = item
            .get("open")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .chars()
            .take(54)
            .collect::<String>();
        let close = item
            .get("close")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .chars()
            .take(54)
            .collect::<String>();
        if !hover.is_empty() || !open.is_empty() || !close.is_empty() {
            out.push(WindowWhisper { key, hover, open, close });
        }
    }
    out
}

/// Uses DeepSeek to batch-generate time-aware, warm & witty companion micro-whispers
/// for running windows (hover preview, opening/switching, and closing/resting).
pub fn fetch_window_whispers_batch(
    api_base_url: &str,
    api_key: &str,
    model: &str,
    local_time: &str,
    period: &str,
    items: &[(String, String, String)],
) -> Result<Vec<WindowWhisper>, String> {
    if api_key.trim().is_empty() || items.is_empty() {
        return Ok(Vec::new());
    }
    let endpoint = format!("{}/chat/completions", api_base_url.trim_end_matches('/'));
    let list_json: Vec<Value> = items
        .iter()
        .take(10)
        .map(|(k, title, proc_name)| json!({ "key": k, "title": title, "app": proc_name }))
        .collect();

    let sys_prompt = r#"你是用户桌面上的暖心陪伴型赛博好友。根据【当前时间】和用户正在看的【窗口内容/应用】，为每个窗口写出 3 句简短、有温度、带点俏皮安慰感的小纸条（不要机械说“切回窗口”，不要说教，像懂你的老友轻声关心）。
注意结合时间段（比如凌晨/深夜会心疼提醒早点睡、少熬夜；清晨元气鼓励；午间提醒吃饭小憩；下午提神加油；傍晚放松陪伴）和具体内容（比如在听谁的歌、刷什么剧、打什么游戏、写代码/聊天）。
严格只输出一个 JSON 数组，不要多余文字：
[
  {
    "key": "原样返回输入key",
    "hover": "鼠标轻悬在窗口上时看到的暖心/有趣一句（14~26字）",
    "open": "点开或切进去看它时的陪伴鼓励一句（12~24字）",
    "close": "点叉关掉它时的贴心安慰/收尾一句（12~24字）"
  }
]"#;

    let user_prompt = format!(
        "当前本地时间：{}（{}）\n用户打开的窗口列表：\n{}",
        local_time,
        period,
        serde_json::to_string(&list_json).unwrap_or_default()
    );

    let req_payload = json!({
        "model": model,
        "temperature": 0.75,
        "messages": [
            { "role": "system", "content": sys_prompt },
            { "role": "user", "content": user_prompt }
        ]
    });
    let body_str = serde_json::to_string(&req_payload).map_err(|e| e.to_string())?;
    let resp_text = winhttp_post_json(&endpoint, api_key, &body_str)?;
    let resp_json: Value = serde_json::from_str(&resp_text).map_err(|e| e.to_string())?;
    let content = resp_json
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    Ok(parse_window_whispers_json(content))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SpotlightAiMatch {
    pub id: String,
    pub reason: String,
}

pub fn parse_spotlight_ai_matches(raw: &str) -> Vec<SpotlightAiMatch> {
    let trimmed = raw.trim();
    let candidate = if let (Some(s), Some(e)) = (trimmed.find('['), trimmed.rfind(']')) {
        if s < e { &trimmed[s..=e] } else { trimmed }
    } else {
        trimmed
    };
    let Ok(val) = serde_json::from_str::<Value>(candidate) else {
        return Vec::new();
    };
    let Some(arr) = val.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for item in arr {
        let id = item
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        let reason = item
            .get("reason")
            .and_then(|v| v.as_str())
            .unwrap_or("DeepSeek 智能匹配")
            .trim()
            .chars()
            .take(24)
            .collect::<String>();
        out.push(SpotlightAiMatch { id, reason });
        if out.len() >= 4 {
            break;
        }
    }
    out
}

/// Uses DeepSeek API for ultra-fast fuzzy/typo/semantic Spotlight search across the user's installed
/// apps, games, websites, peripheral drivers, and system tools (e.g. "stean" -> Steam, "画3d" -> Blender).
pub fn fetch_spotlight_ai_matches(
    api_base_url: &str,
    api_key: &str,
    model: &str,
    query: &str,
    candidates: &[(String, String, String)],
) -> Result<Vec<SpotlightAiMatch>, String> {
    if api_key.trim().is_empty() || query.trim().is_empty() || candidates.is_empty() {
        return Ok(Vec::new());
    }
    let endpoint = format!("{}/chat/completions", api_base_url.trim_end_matches('/'));
    let compact: Vec<Value> = candidates
        .iter()
        .take(120)
        .map(|(id, name, kind)| json!({ "id": id, "n": name, "k": kind }))
        .collect();
    let sys_prompt = r#"你是 Windows 桌面启动器（Spotlight）的智能模糊搜索器。
用户输入的可能是：拼写错误（如 stean→Steam、chorme→Chrome、wecaht→微信、toesk→ToDesk）、拼音缩写（如 wwqy→无畏契约、wx→微信）、功能描述（如 画3d→Blender、改鼠标→鼠标驱动、开梯子→Clash Verge、听歌→QQ音乐、聊天的→微信/QQ）。
请从候选列表中挑出最匹配的 1~4 项（完全不相关则返回空数组 []）。
严格只输出 JSON 数组，不要多余文字：
[{"id":"原样返回候选id","reason":"6~12字极简匹配原因"}]"#;
    let user_prompt = format!(
        "搜索词：{}\n候选列表：{}",
        query.trim(),
        serde_json::to_string(&compact).unwrap_or_else(|_| "[]".into())
    );
    let req_payload = json!({
        "model": model,
        "temperature": 0.1,
        "messages": [
            { "role": "system", "content": sys_prompt },
            { "role": "user", "content": user_prompt }
        ]
    });
    let body_str = serde_json::to_string(&req_payload).map_err(|e| e.to_string())?;
    let resp_text = winhttp_post_json(&endpoint, api_key, &body_str)?;
    let resp_json: Value = serde_json::from_str(&resp_text).map_err(|e| e.to_string())?;
    let content = resp_json
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    Ok(parse_spotlight_ai_matches(content))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_config;

    #[test]
    fn parses_spotlight_ai_matches_from_fenced_json() {
        let raw = "```json\n[{\"id\":\"app:Steam\",\"reason\":\"拼写纠错 stean → Steam\"},{\"id\":\"app:Steam\",\"reason\":\"dup\"}]\n```";
        let hits = parse_spotlight_ai_matches(raw);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "app:Steam");
        assert!(hits[0].reason.contains("Steam"));
    }

    #[test]
    fn parses_fenced_json_ai_plan_and_tags_step_kinds() {
        let raw = r#"```json
{
  "reply_speech": "好的，我准备切到观影模式并打开抖音，确认执行吗？",
  "can_handle_locally": true,
  "plan_steps": [
    { "tool": "switch_mode", "args": { "mode": "cinema" }, "label": "切换到观影模式" },
    { "tool": "run_script_tool", "args": { "script_id": "script-disk-space" }, "label": "检查磁盘空间" },
    { "tool": "delegate_to_antigravity", "args": { "prompt": "帮我优化脚本" }, "label": "移交反重力" }
  ],
  "antigravity_prompt": null
}
```"#;
        let plan = parse_ai_plan_json(raw);
        assert!(plan.reply_speech.contains("观影模式"));
        assert_eq!(plan.plan_steps.len(), 3);
        assert_eq!(plan.plan_steps[0].kind, "builtin");
        assert_eq!(plan.plan_steps[1].kind, "script");
        assert_eq!(plan.plan_steps[2].kind, "antigravity");
    }

    #[test]
    fn capability_catalog_lists_builtin_scripts_and_antigravity_fallback() {
        let cfg = default_config();
        let caps = list_all_capabilities(&cfg);
        assert!(caps.iter().any(|c| c.kind == "builtin" && c.id == "switch_mode"));
        assert!(caps.iter().any(|c| c.kind == "script"));
        assert!(caps.iter().any(|c| c.kind == "antigravity"));
    }

    #[test]
    fn builds_multi_turn_messages_with_sliding_window_and_role_filter() {
        let mut history = Vec::new();
        for i in 0..20 {
            history.push(ChatTurn {
                role: if i % 2 == 0 { "user".into() } else { "assistant".into() },
                content: format!("turn-{}", i),
            });
        }
        history.push(ChatTurn {
            role: "system".into(),
            content: "ignored".into(),
        });
        let msgs = build_copilot_messages("sys", &history, "改成声音设置");
        // 1 system + 15 valid turns from last 16 (1 skipped invalid role) + 1 current user = 17
        assert_eq!(msgs.len(), 17);
        assert_eq!(msgs[0]["role"], "system");
        assert_eq!(msgs[1]["content"], "turn-5");
        assert_eq!(msgs.last().unwrap()["content"], "改成声音设置");
    }

    #[test]
    fn fast_local_intent_routes_volume_and_context_followups_in_zero_ms() {
        let cfg = default_config();
        let hist = vec![
            ChatTurn { role: "user".into(), content: "帮我调高系统音量".into() },
            ChatTurn { role: "assistant".into(), content: "好嘞，音量给你调大一点啦".into() },
        ];
        let plan = try_fast_local_intent("调到50。", &hist, &cfg).expect("should hit local fast-path");
        assert!(plan.auto_execute);
        assert_eq!(plan.plan_steps[0].tool, "desktop_control");
        assert_eq!(plan.plan_steps[0].args["action"], "set_volume");
        assert_eq!(plan.plan_steps[0].args["value"], "50");

        let agy_route = try_fast_local_intent("帮我用反重力把桌面文件按类型分类整理一下", &hist, &cfg)
            .expect("natural '用反重力' delegation should route directly to Antigravity in 0ms");
        assert_eq!(agy_route.plan_steps[0].tool, "delegate_to_antigravity");

        let open_end = try_fast_local_intent("帮我分析一下今年人工智能行业的趋势并写份总结", &hist, &cfg);
        assert!(open_end.is_none());
    }

    #[test]
    fn parses_song_story_json_and_normalizes_vibe_and_impact() {
        let raw = r##"```json
{
  "era_tag": "2006 · 都市疗愈情歌",
  "story": "这首歌在张惠妹低谷期诞生，用看似平静的独白唱出成年人把委屈咽进心底后依然选择向光而行的倔强。",
  "mood_line": "雨落之后，仍要向光奔跑。",
  "vibe": "heartbreak",
  "accent_primary": "#38bdf8",
  "accent_secondary": "#818cf8",
  "impact": 0.82
}
```"##;
        let s = parse_song_story_json(raw, "我要快乐", "张惠妹");
        assert_eq!(s.vibe, "heartbreak");
        assert_eq!(s.accent_primary, "#38bdf8");
        assert!((s.impact - 0.82).abs() < 0.01);
        assert!(s.story.contains("张惠妹"));
    }

    #[test]
    fn parses_window_whispers_batch_json_cleanly() {
        let raw = r##"```json
[
  {
    "key": "hw:101",
    "hover": "凌晨五点还在刷剧呀，这集看完就乖乖钻被窝～",
    "open": "好嘞，陪你再看一小会儿，注意护眼哦。",
    "close": "乖，帮你收好啦，快去好好睡一觉吧。"
  }
]
```"##;
        let list = parse_window_whispers_json(raw);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].key, "hw:101");
        assert!(list[0].hover.contains("凌晨"));
        assert!(list[0].close.contains("睡"));
    }

    #[test]
    fn fast_local_intent_routes_play_song_requests_in_zero_ms() {
        let cfg = default_config();
        let p1 = try_fast_local_intent("放一首七里香。", &[], &cfg).expect("should route play_song");
        assert!(p1.auto_execute);
        assert_eq!(p1.plan_steps[0].tool, "play_song");
        assert_eq!(p1.plan_steps[0].args["query"], "七里香");

        let p2 = try_fast_local_intent("我想听周杰伦的晴天", &[], &cfg).expect("should route artist+song");
        assert_eq!(p2.plan_steps[0].tool, "play_song");
        assert_eq!(p2.plan_steps[0].args["query"], "周杰伦 晴天");

        // Media pause & video requests must NOT be hijacked as play_song
        let pause = try_fast_local_intent("暂停播放", &[], &cfg).expect("pause");
        assert_eq!(pause.plan_steps[0].tool, "media_control");
        assert!(try_fast_local_intent("播放本地录像", &[], &cfg).is_none());

        // Smart prev-track & context-aware "切换" default to active playing media
        let prev = try_fast_local_intent_with_context("切回上一首。", &[], &cfg, true).expect("prev");
        assert_eq!(prev.plan_steps[0].tool, "media_control");
        assert_eq!(prev.plan_steps[0].args["action"], "prev");

        let sw = try_fast_local_intent_with_context("切换", &[], &cfg, true).expect("contextual switch");
        assert_eq!(sw.plan_steps[0].tool, "media_control");
        assert_eq!(sw.plan_steps[0].args["action"], "next");

        let rst = try_fast_local_intent_with_context("重头播放", &[], &cfg, true).expect("restart");
        assert_eq!(rst.plan_steps[0].args["action"], "restart");

        let a1 = try_fast_local_intent_with_context("帮我切换到耳机。", &[], &cfg, true).expect("audio headphone");
        assert_eq!(a1.plan_steps[0].tool, "switch_audio_device");
        assert_eq!(a1.plan_steps[0].args["target"], "耳机");

        let a2 = try_fast_local_intent_with_context("声音切到音响", &[], &cfg, false).expect("audio speaker");
        assert_eq!(a2.plan_steps[0].tool, "switch_audio_device");
        assert_eq!(a2.plan_steps[0].args["target"], "音响");

        let a3 = try_fast_local_intent_with_context("换到笔记本", &[], &cfg, false).expect("audio laptop");
        assert_eq!(a3.plan_steps[0].tool, "switch_audio_device");
        assert_eq!(a3.plan_steps[0].args["target"], "笔记本");
    }

    #[test]
    fn parses_qqmusic_smartbox_song_response() {
        let raw = r#"{"code":0,"data":{"song":{"itemlist":[{"id":"102065756","mid":"004Z8Ihr0JIu5s","name":"七里香","singer":"周杰伦"}]}}}"#;
        let (id, name, singer) = parse_qqmusic_smartbox_song(raw).expect("parse ok");
        assert_eq!(id, "102065756");
        assert_eq!(name, "七里香");
        assert_eq!(singer, "周杰伦");
    }

    #[test]
    fn fast_local_intent_routes_zero_confirm_antigravity_resume_and_bridges_transcript() {
        let cfg = default_config();
        let plan = try_fast_local_intent("续跑反重力：帮我跑一下全部单测", &[], &cfg)
            .expect("should hit zero-confirm agy resume");
        assert!(plan.auto_execute);
        assert_eq!(plan.plan_steps[0].tool, "delegate_to_antigravity");
        assert_eq!(plan.plan_steps[0].args["resume_latest_app"], true);
        assert_eq!(plan.plan_steps[0].args["prompt"], "帮我跑一下全部单测");

        let jsonl = r#"{"type":"USER_INPUT","content":"<USER_REQUEST>\n安装 cua-driver 工具\n</USER_REQUEST>"}
{"type":"PLANNER_RESPONSE","content":"已完成 cua-driver v0.79.0 安装并配置了 MCP。"}"#;
        let handoff = extract_handoff_from_jsonl(jsonl);
        assert!(handoff.contains("安装 cua-driver 工具"));
        assert!(handoff.contains("v0.79.0"));

        let list_out = "ID SIZE MODIFIED STATUS TITLE\n635f5886-c750-41c2-a359-7ab25d8bc432  576.0 KB  2026-12-20 04:48  idle    只回复两个字：就绪\n";
        let parsed = parse_agy_conversations_list(list_out);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].id, "635f5886-c750-41c2-a359-7ab25d8bc432");
        assert!(parsed[0].title.contains("就绪"));
    }

    #[test]
    fn gemini_shell_strategy_parser_enforces_local_danger_floor_and_hud_voice_routes() {
        let cfg = default_config();
        let on_hud = try_fast_local_intent("开启右上角悬浮", &[], &cfg).expect("hud on");
        assert_eq!(on_hud.plan_steps[0].tool, "toggle_top_hud");
        assert_eq!(on_hud.plan_steps[0].args["enabled"], true);

        let off_hud = try_fast_local_intent("关闭右上角悬浮", &[], &cfg).expect("hud off");
        assert_eq!(off_hud.plan_steps[0].tool, "toggle_top_hud");
        assert_eq!(off_hud.plan_steps[0].args["enabled"], false);

        let purple_hud = try_fast_local_intent("悬浮窗换成紫色", &[], &cfg).expect("hud purple");
        assert_eq!(purple_hud.plan_steps[0].args["theme"], "violet");

        // Even if model claims "safe", local safety floor MUST upgrade destructive commands to "danger"!
        let tricky = r#"{"command":"Remove-Item -Recurse -Force C:\\Temp","explanation":"清理目录","risk":"safe","safety_notes":"ok"}"#;
        let parsed = parse_shell_strategy_json(tricky, "powershell", "Gemini CLI").expect("parse");
        assert_eq!(parsed.risk, "danger");
        assert!(parsed.safety_notes.contains("高危"));

        let safe_raw = r#"{"command":"Get-Process | Sort-Object WorkingSet64 -Descending | Select-Object -First 5","explanation":"列出占用内存最高的5个进程","risk":"safe","safety_notes":"只读查询"}"#;
        let ok_strat = parse_shell_strategy_json(safe_raw, "powershell", "Gemini CLI").expect("safe");
        assert_eq!(ok_strat.risk, "safe");
    }

    #[test]
    fn parses_real_update_steps_and_routes_turret_and_nexus_voice_commands() {
        let cfg = default_config();
        let nexus = try_fast_local_intent("打开我的中枢", &[], &cfg).expect("open nexus");
        assert_eq!(nexus.plan_steps[0].tool, "open_nexus");

        let status = try_fast_local_intent("能看到我的反重力正在执行的任务吗？", &[], &cfg).expect("turret status");
        assert_eq!(status.plan_steps[0].tool, "query_turrets");

        let fire = try_fast_local_intent("对一号炮塔开火：继续跑完单测", &[], &cfg).expect("fire turret");
        assert_eq!(fire.plan_steps[0].tool, "fire_turret");
        assert_eq!(fire.plan_steps[0].args["slot"], 1);

        let vp = try_fast_local_intent("切换语音包到东北老铁", &[], &cfg).expect("voice pack");
        assert_eq!(vp.plan_steps[0].tool, "switch_voice_pack");
        assert_eq!(vp.plan_steps[0].args["pack_id"], "liaoning_fun");

        let sample_jsonl = r#"{"type":"USER_INPUT","content":"<USER_REQUEST>\n实现赛博无边框浮窗\n</USER_REQUEST>"}
{"type":"PLANNER_RESPONSE","tool_calls":[{"name":"update_steps","args":{"steps":"[{\"status\":\"done\",\"title\":\"检测 Gemini CLI 环境\"},{\"status\":\"in_progress\",\"title\":\"构建无边框语音浮窗\"}]"}}]}"#;
        let (topic, steps, _) = parse_steps_and_focus_from_jsonl(sample_jsonl);
        assert!(topic.contains("无边框浮窗"));
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].status, "done");
        assert_eq!(steps[1].status, "in_progress");

        let (narration, _) = stylize_cyberpunk_narration("1号主炮塔 · APP", "构建无边框语音浮窗", "", 1, 2, true);
        assert!(narration.contains("赛博斯") || narration.contains("黑科技") || narration.contains("1号主炮塔"));
    }

    #[test]
    fn parses_relative_and_absolute_chinese_alarms_and_dismiss_phrases() {
        let (sec1, lbl1, hint1) = parse_chinese_alarm_request("5分钟后提醒我拿外卖", 12, 30, 0).expect("rel min");
        assert_eq!(sec1, 300);
        assert_eq!(lbl1, "拿外卖");
        assert_eq!(hint1, "5分钟后");

        let (sec2, _, hint2) = parse_chinese_alarm_request("半小时后定个闹钟", 12, 30, 0).expect("half hr");
        assert_eq!(sec2, 1800);
        assert_eq!(hint2, "30分钟后");

        let (sec3, lbl3, hint3) = parse_chinese_alarm_request("明天早上7点半叫我起床", 12, 30, 0).expect("abs tomorrow");
        assert_eq!(sec3, 19 * 3600);
        assert_eq!(lbl3, "起床");
        assert_eq!(hint3, "明天 07:30");

        let (sec4, _, _) = parse_chinese_alarm_request("10秒后定个闹钟", 12, 30, 0).expect("10s");
        assert_eq!(sec4, 10);

        assert!(is_alarm_dismiss_phrase("好了"));
        assert!(is_alarm_dismiss_phrase("shut up"));
        assert!(is_alarm_dismiss_phrase("我知道了"));
        assert!(is_alarm_dismiss_phrase("关闭闹钟"));
        assert!(!is_alarm_dismiss_phrase("打开抖音"));
    }

    #[test]
    fn voice_renames_assistant_and_nudges_overlay_position_in_zero_ms() {
        let cfg = default_config();
        let r1 = try_fast_local_intent("以后叫你贾维斯", &[], &cfg).expect("rename");
        assert_eq!(r1.plan_steps[0].tool, "update_preferences");
        assert_eq!(r1.plan_steps[0].args["kind"], "set_name");
        assert_eq!(r1.plan_steps[0].args["value"], "贾维斯");

        let r2 = try_fast_local_intent("再加个名字叫星期五", &[], &cfg).expect("add alias");
        assert_eq!(r2.plan_steps[0].args["kind"], "add_alias");
        assert_eq!(r2.plan_steps[0].args["value"], "星期五");

        let n1 = try_fast_local_intent("下面一点，遮挡我屏幕了", &[], &cfg).expect("nudge down");
        assert_eq!(n1.plan_steps[0].tool, "nudge_overlay");
        assert_eq!(n1.plan_steps[0].args["target"], "hud");
        assert!(n1.plan_steps[0].args["dy"].as_i64().unwrap() > 0);

        let n2 = try_fast_local_intent("悬浮球往上一点", &[], &cfg).expect("nudge orb up");
        assert_eq!(n2.plan_steps[0].args["target"], "orb");
        assert!(n2.plan_steps[0].args["dy"].as_i64().unwrap() < 0);

        let yujie = detect_user_tone_style("亲爱的，你能帮我干什么吗").expect("yujie mirror");
        assert_eq!(yujie.style_id, "yujie_sweet");
        assert_eq!(yujie.pitch, "-3Hz");

        let maid = detect_user_tone_style("听话小女仆，帮主人看下进度").expect("maid mirror");
        assert_eq!(maid.style_id, "maid_master");
        assert_eq!(maid.pitch, "+5Hz");

        assert!(is_ambient_noise_utterance("嗯"));
        assert!(is_ambient_noise_utterance("哈哈哈。"));
        assert!(is_ambient_noise_utterance("谢谢观看"));
        assert!(!is_ambient_noise_utterance("打开微信"));
        assert!(!is_ambient_noise_utterance("停"));

        let s1 = try_fast_local_intent("语音样式换成能量球", &[], &cfg).expect("voice orb style");
        assert_eq!(s1.plan_steps[0].tool, "update_voice_style");
        assert_eq!(s1.plan_steps[0].args["style"], "orb");

        let s2 = try_fast_local_intent("语音中控换成极简粉色小一点", &[], &cfg).expect("voice minimal rose");
        assert_eq!(s2.plan_steps[0].args["style"], "minimal");
        assert_eq!(s2.plan_steps[0].args["accent"], "rose");
        assert!(s2.plan_steps[0].args["scale_delta"].as_i64().unwrap() < 0);

        let n_main = try_fast_local_intent("回到主舱", &[], &cfg).expect("main deck");
        assert_eq!(n_main.plan_steps[0].tool, "deck_nav");
        assert_eq!(n_main.plan_steps[0].args["action"], "show_main_deck");

        let n_wd = try_fast_local_intent("win+d", &[], &cfg).expect("win+d");
        assert_eq!(n_wd.plan_steps[0].args["action"], "show_main_deck");

        let n_wq = try_fast_local_intent("win+q", &[], &cfg).expect("win+q");
        assert_eq!(n_wq.plan_steps[0].args["action"], "win_search");

        let n_back = try_fast_local_intent("返回上一级", &[], &cfg).expect("go back");
        assert_eq!(n_back.plan_steps[0].args["action"], "go_back");

        let d1 = try_fast_local_intent("退下吧赛博斯", &[], &cfg).expect("dismiss voice");
        assert_eq!(d1.plan_steps[0].tool, "dismiss_voice");
        assert!(is_voice_dismiss_command("退下吧", "赛博斯"));
        assert!(is_voice_dismiss_command("没事，退出吧。", "赛博斯"));
        assert!(!is_voice_dismiss_command("退出微信", "赛博斯"));

        let f1 = try_fast_local_intent("字体太大了小一点", &[], &cfg).expect("font smaller");
        assert_eq!(f1.plan_steps[0].tool, "update_font_size");
        assert_eq!(f1.plan_steps[0].args["target"], "both");
        assert!(f1.plan_steps[0].args["delta"].as_i64().unwrap() < 0);

        let f2 = try_fast_local_intent("任务字体调到12", &[], &cfg).expect("hud font exact");
        assert_eq!(f2.plan_steps[0].args["target"], "hud");
        assert_eq!(f2.plan_steps[0].args["exact_px"], 12);

        let m1 = try_fast_local_intent("关闭播报", &[], &cfg).expect("mute tts");
        assert_eq!(m1.plan_steps[0].tool, "toggle_tts_mute");
        assert_eq!(m1.plan_steps[0].args["tts_enabled"], false);
        assert!(m1.reply_speech.is_empty());

        let m2 = try_fast_local_intent("只看右上角", &[], &cfg).expect("hud only");
        assert_eq!(m2.plan_steps[0].tool, "toggle_tts_mute");
        assert_eq!(m2.plan_steps[0].args["tts_enabled"], false);

        let m3 = try_fast_local_intent("开启播报", &[], &cfg).expect("unmute tts");
        assert_eq!(m3.plan_steps[0].args["tts_enabled"], true);

        let sd1 = try_fast_local_intent("帮我修改这套功能，把悬浮球颜色改成渐变金", &[], &cfg).expect("self dev");
        assert_eq!(sd1.plan_steps[0].tool, "self_dev_modify");
        assert!(sd1.auto_execute);

        let sd2 = try_fast_local_intent("专属会话：给主舱加一个电量显示", &[], &cfg).expect("self dev prefix");
        assert_eq!(sd2.plan_steps[0].tool, "self_dev_modify");

        assert!(!mentions_coding_or_turret_context("亲爱的，你能帮我干什么吗"));
        assert!(!mentions_coding_or_turret_context("帮我放一首七里香"));
        assert!(mentions_coding_or_turret_context("看一下反重力正在执行的任务"));
        assert!(mentions_coding_or_turret_context("炮塔战况如何"));

        let v1 = try_fast_local_intent("我累了，我要去抖音看看视频", &[], &cfg).expect("watch douyin");
        assert_eq!(v1.plan_steps[0].tool, "open_web");
        assert_eq!(v1.plan_steps[0].args["pause_other_audio"], true);
        assert_eq!(v1.tone_style.as_deref(), Some("gentle_heal"));

        let rm1 = try_fast_local_intent("帮我放点歌再切回来，并恢复播放", &[], &cfg).expect("resume music back");
        assert_eq!(rm1.plan_steps[0].tool, "resume_music");
        assert_eq!(rm1.plan_steps[0].args["return_back"], true);
        assert!(is_video_streaming_url("https://www.douyin.com/"));

        let ms1 = parse_music_scope_request("我今天只想听张惠妹的").expect("artist scope");
        assert_eq!(ms1.artist.as_deref(), Some("张惠妹"));

        let ms2 = parse_music_scope_request("想去听点喜欢里面的韩语").expect("fav korean");
        assert!(ms2.favorites_only);
        assert_eq!(ms2.language.as_deref(), Some("韩语"));

        let ms3 = parse_music_scope_request("热门里面，我收藏过的").expect("hot + fav combo");
        assert!(ms3.hot);
        assert!(ms3.favorites_only);

        let clr = try_fast_local_intent("好了，你随机播放吧", &[], &cfg).expect("clear scope");
        assert_eq!(clr.plan_steps[0].tool, "clear_music_scope");
    }

    #[test]
    fn no_repeat_today_normalizes_titles_persists_resets_across_days_and_honors_explicit_replay() {
        // 1. Canonical title normalization merges Live / brackets / quotes cleanly
        assert_eq!(normalize_song_title_key("三天三夜 (Live)"), "三天三夜");
        assert_eq!(normalize_song_title_key("《三天三夜》"), "三天三夜");
        assert_eq!(normalize_song_title_key("趁早（原版伴奏）"), "趁早");
        assert_eq!(normalize_song_title_key("  Hotel California [Remastered] "), "hotelcalifornia");

        // 2. Persistent store save/reload on same day + explicit replay bypass
        let stamp = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("imdeck_played_today_test_{}", stamp));
        fs::create_dir_all(&root).unwrap();

        init_played_today_store(&root);
        assert!(!was_song_played_today("999001", "三天三夜"));
        mark_song_played_today("999001", "三天三夜 (Live)");
        assert!(was_song_played_today("999001", ""));
        assert!(was_song_played_today("", "《三天三夜》"));
        assert!(!was_song_played_today("", "趁早"));

        // Re-initializing on same day reloads persisted JSON
        init_played_today_store(&root);
        assert!(was_song_played_today("", "三天三夜"));

        // Explicit user song request temporarily allows replaying ONLY that requested song
        grant_explicit_music_replay(Some("三天三夜"), 15);
        assert!(is_explicit_music_replay_allowed("三天三夜 (Live)"));
        assert!(!is_explicit_music_replay_allowed("趁早"));

        // Writing a stale yesterday date in played_today.json automatically resets on reload
        fs::write(
            root.join("played_today.json"),
            r#"{"date":"2020-01-01","ids":["999001"],"titles":["三天三夜"]}"#,
        )
        .unwrap();
        init_played_today_store(&root);
        assert!(!was_song_played_today("999001", "三天三夜"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn gaming_knowledge_base_includes_valorant_lol_and_merges_custom_notes() {
        let stamp = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("imdeck_kb_test_{}", stamp));
        fs::create_dir_all(&root).unwrap();

        let kb1 = load_gaming_knowledge_base(Some(&root));
        assert!(kb1.contains("无畏契约"));
        assert!(kb1.contains("英雄联盟"));
        assert!(kb1.contains("捷风"));
        assert!(kb1.contains("纳什男爵"));
        assert!(root.join("knowledge_base.md").is_file());

        fs::write(root.join("knowledge_base.md"), "我最喜欢玩幽影和盲僧").unwrap();
        let kb2 = load_gaming_knowledge_base(Some(&root));
        assert!(kb2.contains("我最喜欢玩幽影和盲僧"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn prune_stale_caches_cleans_temp_files_without_touching_cookies_or_voice_packs() {
        let stamp = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("imdeck_cache_test_{}", stamp));
        let tts_cache = root.join("assets").join("tts_cache");
        let voice_pack = root.join("assets").join("voice_packs").join("yujie_sweet");
        let web_cache = root.join("WebProfile").join("EBWebView").join("Default").join("Cache").join("Cache_Data");
        let web_cookies = root.join("WebProfile").join("EBWebView").join("Default").join("Network");
        fs::create_dir_all(&tts_cache).unwrap();
        fs::create_dir_all(&voice_pack).unwrap();
        fs::create_dir_all(&web_cache).unwrap();
        fs::create_dir_all(&web_cookies).unwrap();

        fs::write(tts_cache.join("a.mp3"), vec![1u8; 4096]).unwrap();
        fs::write(root.join("assets").join("preview_123.png"), vec![2u8; 2048]).unwrap();
        fs::write(voice_pack.join("hello.mp3"), b"keep-me").unwrap();
        fs::write(web_cache.join("f_00001"), vec![3u8; 8192]).unwrap();
        fs::write(web_cookies.join("Cookies"), b"keep-login").unwrap();

        let res = prune_stale_caches(&root, true);
        assert!(res["removed_files"].as_u64().unwrap() >= 3);
        assert!(!tts_cache.join("a.mp3").exists());
        assert!(!root.join("assets").join("preview_123.png").exists());
        assert!(!web_cache.join("f_00001").exists());
        // Must NEVER touch offline voice packs or login cookies!
        assert!(voice_pack.join("hello.mp3").is_file());
        assert!(web_cookies.join("Cookies").is_file());

        let diag = run_environment_diagnostics(&root);
        assert!(diag.get("storage").is_some());
        assert!(diag.get("python").is_some());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn handles_longer_spoken_volume_and_recovers_truncated_deepseek_dsml_markup() {
        let cfg = default_config();
        let vol = try_fast_local_intent("我说音量再开大一点点，开到70%，音量再上低度解不关。", &[], &cfg)
            .expect("long spoken volume 70% should match Tier-0");
        assert_eq!(vol.plan_steps[0].tool, "desktop_control");
        assert_eq!(vol.plan_steps[0].args["action"], "set_volume");
        assert_eq!(vol.plan_steps[0].args["value"], "70");

        let dsml_raw = r#"<｜DSML｜calls><｜DSML｜invoke name="desktop_control"><｜DSML｜parameter name="args" string="false">{"action": "set_volume", "value": "70"}</｜DSML｜parameter><｜DSML｜parameter name="label" string="true">将系统音量精确"#;
        let parsed = parse_ai_plan_json(dsml_raw);
        assert_eq!(parsed.plan_steps.len(), 1);
        assert_eq!(parsed.plan_steps[0].tool, "desktop_control");
        assert_eq!(parsed.plan_steps[0].args["action"], "set_volume");
        assert_eq!(parsed.plan_steps[0].args["value"], "70");
        assert!(parsed.auto_execute);
        assert!(!parsed.reply_speech.contains("DSML"));
        assert!(!parsed.reply_speech.contains("invoke"));

        // Voice pack switch ("轻和一点的声音") must match Tier-0 & resolve NEW voice immediately!
        let vp = try_fast_local_intent("声音帮我换一个轻和一点的声音", &[], &cfg)
            .expect("soft voice switch should match Tier-0");
        assert_eq!(vp.plan_steps[0].tool, "switch_voice_pack");
        assert_eq!(vp.plan_steps[0].args["pack_id"], "xiaoxiao_warm");
        let (new_v, _, _) = resolve_tts_for_plan(&cfg, &vp, "chat");
        assert_eq!(new_v, "zh-CN-XiaoxiaoNeural");

        // "打开《幻听》那首歌" & "打开《幻听》韩文歌曲" & "快切歌" must match Tier-0 cleanly
        let s1 = try_fast_local_intent("帮我打开《幻听》那首歌", &[], &cfg).expect("open song with quotes");
        assert_eq!(s1.plan_steps[0].tool, "play_song");
        assert_eq!(s1.plan_steps[0].args["query"], "幻听");

        let s2 = try_fast_local_intent("快帮我切歌吧", &[], &cfg).expect("casual next song");
        assert_eq!(s2.plan_steps[0].tool, "media_control");
        assert_eq!(s2.plan_steps[0].args["action"], "next");

        // Expressive roleplay voice packs: 元气搭子 / 女儿国国王 / 孙悟空
        let db = try_fast_local_intent("换成元气搭子声线", &[], &cfg).expect("lively pack");
        assert_eq!(db.plan_steps[0].args["pack_id"], "lively_daily");
        assert_eq!(resolve_tts_for_plan(&cfg, &db, "chat").0, "zh-TW-HsiaoChenNeural");

        let qn = try_fast_local_intent("帮我换成女儿国国王", &[], &cfg).expect("queen pack");
        assert_eq!(qn.plan_steps[0].args["pack_id"], "queen_nvguo");
        assert!(qn.reply_speech.contains("御弟哥哥"));

        let wk = try_fast_local_intent("切换成孙悟空", &[], &cfg).expect("wukong pack");
        assert_eq!(wk.plan_steps[0].args["pack_id"], "wukong_sage");
        assert!(wk.reply_speech.contains("俺老孙"));
    }

    #[test]
    fn llm_tool_catalog_exposes_update_preferences_alarms_and_natural_renames() {
        let spec = copilot_builtin_tools_spec();
        for required_tool in [
            "update_preferences",
            "set_alarm",
            "dismiss_alarm",
            "toggle_always_listen",
            "toggle_cyberus_orb",
            "nudge_overlay",
        ] {
            assert!(
                spec.contains(required_tool),
                "LLM tool spec missing builtin tool: {required_tool}"
            );
        }

        // Verify LLM JSON output for freeform conversational rename parses as builtin auto-executable step
        let llm_json = r#"{
            "reply_speech": "好呀，以后我就叫露娜啦，随时喊我！",
            "can_handle_locally": true,
            "auto_execute": true,
            "corrected_input": null,
            "plan_steps": [
                { "tool": "update_preferences", "args": { "kind": "set_name", "value": "露娜" }, "label": "助手改名为：露娜" }
            ],
            "antigravity_prompt": null,
            "tone_style": null
        }"#;
        let parsed = parse_ai_plan_json(llm_json);
        assert!(parsed.auto_execute);
        assert_eq!(parsed.plan_steps[0].tool, "update_preferences");
        assert_eq!(parsed.plan_steps[0].kind, "builtin");
        assert_eq!(parsed.plan_steps[0].args["value"], "露娜");

        // Natural Tier-0 shortcuts ("以后你叫XX" / "换个名字叫XX") also work offline in 0ms
        let cfg = default_config();
        let r_nat1 = try_fast_local_intent("以后你叫小瑞", &[], &cfg).expect("natural rename 1");
        assert_eq!(r_nat1.plan_steps[0].tool, "update_preferences");
        assert_eq!(r_nat1.plan_steps[0].args["value"], "小瑞");

        let r_nat2 = try_fast_local_intent("帮我换个名字叫露娜吧", &[], &cfg).expect("natural rename 2");
        assert_eq!(r_nat2.plan_steps[0].tool, "update_preferences");
        assert_eq!(r_nat2.plan_steps[0].args["value"], "露娜");
    }

    #[test]
    fn browsing_history_search_cleans_noise_matches_episodes_and_routes_voice_intents() {
        use crate::config::RecentEntry;
        assert!(is_noise_history_url("https://accounts.google.com/o/oauth2/auth?client_id=123"));
        assert!(is_noise_history_url("https://v.qq.com/personal-center-header/pages/browser/index.html?header=msg"));
        assert!(!is_noise_history_url("https://v.qq.com/x/cover/mzc00200a7a7znw/o4103u0fn7r.html"));

        assert_eq!(
            clean_history_display_title(
                "雪中悍刀行_04_动漫_高清完整版视频在线观看_腾讯视频",
                "https://v.qq.com/x/cover/mzc00200a7a7znw/o4103u0fn7r.html"
            ),
            "雪中悍刀行 04"
        );

        let visits = vec![
            RecentEntry {
                title: "Bad Request".into(),
                url: "https://accounts.google.com/o/oauth2/auth?foo=1".into(),
                item_id: "builtin-browser".into(),
                visited_at: 200,
            },
            RecentEntry {
                title: "腾讯视频-中国领先的在线视频媒体平台，海量高清视频在线观看".into(),
                url: "https://v.qq.com/".into(),
                item_id: "web-tencent".into(),
                visited_at: 195,
            },
            RecentEntry {
                title: "雪中悍刀行_04_动漫_高清完整版视频在线观看_腾讯视频".into(),
                url: "https://v.qq.com/x/cover/mzc00200a7a7znw/o4103u0fn7r.html".into(),
                item_id: "web-tencent".into(),
                visited_at: 190,
            },
            RecentEntry {
                title: "仙逆_172_动漫_高清完整版视频在线观看_腾讯视频".into(),
                url: "https://v.qq.com/x/cover/mzc00200aaogpgh/e4103rsakoi.html".into(),
                item_id: "web-tencent".into(),
                visited_at: 185,
            },
            RecentEntry {
                title: "雪中悍刀行_02_动漫_高清完整版视频在线观看_腾讯视频".into(),
                url: "https://v.qq.com/x/cover/mzc00200a7a7znw/w4103g7h1pa.html".into(),
                item_id: "web-tencent".into(),
                visited_at: 180,
            },
        ];

        // Searching "腾讯视频" prefers concrete watched episode over bare homepage!
        let tx = find_matching_recent_visits(&visits, "腾讯视频");
        assert_eq!(tx[0].url, "https://v.qq.com/x/cover/mzc00200a7a7znw/o4103u0fn7r.html");

        // Searching with Chinese numeral "雪中悍刀行 第四集" matches _04!
        let ep4 = find_matching_recent_visits(&visits, "雪中悍刀行 第四集");
        assert_eq!(ep4.len(), 1);
        assert_eq!(ep4[0].url, "https://v.qq.com/x/cover/mzc00200a7a7znw/o4103u0fn7r.html");

        // Searching "仙逆" finds episode 172 cleanly
        let xn = find_matching_recent_visits(&visits, "仙逆");
        assert_eq!(xn.len(), 1);
        assert_eq!(xn[0].url, "https://v.qq.com/x/cover/mzc00200aaogpgh/e4103rsakoi.html");

        // Fast local voice intents route in 0ms
        let cfg = default_config();
        let p1 = try_fast_local_intent("打开历史记录", &[], &cfg).expect("open history panel");
        assert_eq!(p1.plan_steps[0].tool, "search_web_history");
        assert_eq!(p1.plan_steps[0].args["open_panel"], true);

        let p2 = try_fast_local_intent("帮我找一下刚才看的仙逆", &[], &cfg).expect("find recent xianni");
        assert_eq!(p2.plan_steps[0].tool, "search_web_history");
        assert_eq!(p2.plan_steps[0].args["query"], "仙逆");
        assert_eq!(p2.plan_steps[0].args["open_mode"], "builtin");

        let p3 = try_fast_local_intent("用Edge打开刚才看的雪中悍刀行第4集", &[], &cfg).expect("open in edge");
        assert_eq!(p3.plan_steps[0].tool, "search_web_history");
        assert_eq!(p3.plan_steps[0].args["open_mode"], "edge");
        assert!(p3.plan_steps[0].args["query"].as_str().unwrap_or("").contains("雪中悍刀行"));
    }

    #[test]
    fn fast_local_intent_routes_display_refresh_brightness_zero_and_styles() {
        let cfg = default_config();

        let b0 = try_fast_local_intent("亮度调到0", &[], &cfg).expect("brightness 0");
        assert_eq!(b0.plan_steps[0].tool, "desktop_control");
        assert_eq!(b0.plan_steps[0].args["action"], "set_brightness");
        assert_eq!(b0.plan_steps[0].args["value"], "0");

        let hz1 = try_fast_local_intent("刷新率切到120", &[], &cfg).expect("hz 120");
        assert_eq!(hz1.plan_steps[0].tool, "display_control");
        assert_eq!(hz1.plan_steps[0].args["action"], "set_refresh_rate");
        assert_eq!(hz1.plan_steps[0].args["hz"], 120);

        let hz2 = try_fast_local_intent("切160Hz", &[], &cfg).expect("hz 160");
        assert_eq!(hz2.plan_steps[0].tool, "display_control");
        assert_eq!(hz2.plan_steps[0].args["action"], "set_refresh_rate");
        assert_eq!(hz2.plan_steps[0].args["hz"], 160);

        let hz3 = try_fast_local_intent("刷新率切到320Hz", &[], &cfg).expect("hz 320");
        assert_eq!(hz3.plan_steps[0].args["hz"], 320);

        let st = try_fast_local_intent("切换极暗微暖风格", &[], &cfg).expect("apply display style");
        assert_eq!(st.plan_steps[0].tool, "display_control");
        assert_eq!(st.plan_steps[0].args["action"], "apply_style");
        assert!(st.plan_steps[0].args["query"].as_str().unwrap_or("").contains("极暗微暖"));

        let op = try_fast_local_intent("打开显示器设置", &[], &cfg).expect("open display panel");
        assert_eq!(op.plan_steps[0].tool, "display_control");
        assert_eq!(op.plan_steps[0].args["action"], "open_panel");

        let tools = copilot_builtin_tools_spec();
        assert!(tools.contains("display_control"));
    }

    #[test]
    fn cyberus_all_functions_regression_and_gbk_decoding() {
        let cfg = default_config();

        // 1. Natural Chinese music pause & resume variations (must all resolve in 0ms!)
        for phrase in [
            "暂停音乐",
            "帮我暂停音乐",
            "帮我暂停一下音乐",
            "把音乐暂停",
            "把歌停了",
            "先暂停一下",
            "音乐停一下",
            "别放歌了",
        ] {
            let p = try_fast_local_intent_with_context(phrase, &[], &cfg, true)
                .unwrap_or_else(|| panic!("expected pause intent for: {}", phrase));
            assert_eq!(p.plan_steps[0].tool, "media_control", "phrase={}", phrase);
            assert_eq!(p.plan_steps[0].args["action"], "pause", "phrase={}", phrase);
        }
        // Non-music pause must NOT be hijacked
        assert!(try_fast_local_intent_with_context("暂停下载", &[], &cfg, true).is_none());

        for phrase in ["继续播放", "帮我继续播放", "帮我恢复播放", "继续放歌", "恢复音乐"] {
            let p = try_fast_local_intent_with_context(phrase, &[], &cfg, true)
                .unwrap_or_else(|| panic!("expected play/resume intent for: {}", phrase));
            assert!(
                p.plan_steps[0].tool == "media_control" || p.plan_steps[0].tool == "resume_music",
                "phrase={} got={}",
                phrase,
                p.plan_steps[0].tool
            );
        }

        // 2. Volume, audio output, display, modes, system settings, history, alarms, rename
        assert_eq!(
            try_fast_local_intent_with_context("声音大一点", &[], &cfg, true).unwrap().plan_steps[0].tool,
            "desktop_control"
        );
        assert_eq!(
            try_fast_local_intent_with_context("切换到音响", &[], &cfg, true).unwrap().plan_steps[0].tool,
            "switch_audio_device"
        );
        assert_eq!(
            try_fast_local_intent_with_context("亮度调到50", &[], &cfg, true).unwrap().plan_steps[0].tool,
            "desktop_control"
        );
        assert_eq!(
            try_fast_local_intent_with_context("刷新率切到160Hz", &[], &cfg, true).unwrap().plan_steps[0].tool,
            "display_control"
        );
        assert_eq!(
            try_fast_local_intent_with_context("切换观影模式", &[], &cfg, true).unwrap().plan_steps[0].tool,
            "switch_mode"
        );
        assert_eq!(
            try_fast_local_intent_with_context("打开任务管理器", &[], &cfg, true).unwrap().plan_steps[0].tool,
            "open_system"
        );
        assert_eq!(
            try_fast_local_intent_with_context("打开B站", &[], &cfg, true).unwrap().plan_steps[0].tool,
            "open_web"
        );
        let incog_on = try_fast_local_intent_with_context("开启无痕模式", &[], &cfg, false).expect("incog on");
        assert_eq!(incog_on.plan_steps[0].tool, "toggle_incognito_browser");
        assert_eq!(incog_on.plan_steps[0].args["enabled"], true);

        let incog_off = try_fast_local_intent_with_context("关闭无痕浏览", &[], &cfg, false).expect("incog off");
        assert_eq!(incog_off.plan_steps[0].tool, "toggle_incognito_browser");
        assert_eq!(incog_off.plan_steps[0].args["enabled"], false);

        let incog_open = try_fast_local_intent_with_context("帮我打开无痕浏览器", &[], &cfg, false).expect("incog open");
        assert_eq!(incog_open.plan_steps[0].tool, "open_web");
        assert_eq!(incog_open.plan_steps[0].args["incognito"], true);

        let incog_bili = try_fast_local_intent_with_context("用无痕打开B站", &[], &cfg, false).expect("incog bili");
        assert_eq!(incog_bili.plan_steps[0].tool, "open_web");
        assert_eq!(incog_bili.plan_steps[0].args["incognito"], true);
        assert_eq!(
            try_fast_local_intent_with_context("打开历史记录", &[], &cfg, true).unwrap().plan_steps[0].tool,
            "search_web_history"
        );

        // Natural spoken Antigravity delegation + Calendar/Birthday fast routes
        let agy_nat = try_fast_local_intent_with_context("调起反重力帮我完成日历同步", &[], &cfg, false)
            .expect("natural agy delegate");
        assert!(agy_nat.auto_execute);
        assert_eq!(agy_nat.plan_steps[0].tool, "delegate_to_antigravity");

        let agy_hand = try_fast_local_intent_with_context("你交给反重力去修一下按钮", &[], &cfg, false)
            .expect("handover agy delegate");
        assert_eq!(agy_hand.plan_steps[0].tool, "delegate_to_antigravity");

        let cal_open = try_fast_local_intent_with_context("帮我打开日历", &[], &cfg, false)
            .expect("open calendar");
        assert_eq!(cal_open.plan_steps[0].tool, "calendar_action");
        assert_eq!(cal_open.plan_steps[0].args["action"], "open");

        let bday_q = try_fast_local_intent_with_context("最近谁要过生日", &[], &cfg, false)
            .expect("query birthdays");
        assert_eq!(bday_q.plan_steps[0].tool, "calendar_action");
        assert_eq!(bday_q.plan_steps[0].args["action"], "query_upcoming");
        assert_eq!(
            try_fast_local_intent_with_context("5分钟后提醒我喝水", &[], &cfg, true).unwrap().plan_steps[0].tool,
            "set_alarm"
        );
        assert_eq!(
            try_fast_local_intent_with_context("以后叫你贾维斯", &[], &cfg, true).unwrap().plan_steps[0].tool,
            "update_preferences"
        );

        // 3. Windows GBK (CP936) console decoding ("拒绝访问。" = BE DC BE F8 B7 C3 CE CA A1 A3)
        let gbk_access_denied: &[u8] = &[0xBE, 0xDC, 0xBE, 0xF8, 0xB7, 0xC3, 0xCE, 0xCA, 0xA1, 0xA3];
        let decoded = decode_windows_console_bytes(gbk_access_denied);
        assert_eq!(decoded, "拒绝访问。");
        assert_eq!(decode_windows_console_bytes("UTF8 正常输出".as_bytes()), "UTF8 正常输出");

        // 4. Live embedded shell execution returns clean UTF-8 Chinese (PowerShell) and clean CMD stdout across all Windows locales!
        let (ok_cmd, out_cmd, _) = run_embedded_shell("cmd", "echo CyberusCmdOK", "");
        assert!(ok_cmd && out_cmd.contains("CyberusCmdOK") && !out_cmd.contains('\u{FFFD}'), "out_cmd={}", out_cmd);
        let (ok_ps, out_ps, _) = run_embedded_shell("powershell", "Write-Output '赛博斯终端测试OK'", "");
        assert!(ok_ps && out_ps.contains("赛博斯终端测试OK") && !out_ps.contains('\u{FFFD}'), "out_ps={}", out_ps);

        // 5. Cyberus wake greeting & self-echo filter
        assert_eq!(build_wake_greeting("主人", 0), "你好，主人");
        assert_eq!(build_wake_greeting("", 1), "在呢，主人");
        assert!(is_self_wake_greeting_echo("你好，主人！", "主人"));
        assert!(is_self_wake_greeting_echo("在呢主人", "主人"));
        assert!(!is_self_wake_greeting_echo("帮我暂停音乐", "主人"));
    }
}
