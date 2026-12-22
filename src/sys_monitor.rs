use crate::scanners::apps::extract_file_icon_png;
use crate::window_mgr::RunningWindow;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{PCSTR, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, BOOL, ERROR_NO_MORE_ITEMS, FILETIME, HWND, LPARAM, STILL_ACTIVE, WPARAM,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegEnumValueW, RegOpenKeyExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_BINARY,
    REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, IF_TYPE_SOFTWARE_LOOPBACK, MIB_IF_TABLE2,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetExitCodeProcess, GetProcessTimes, GetSystemTimes, OpenProcess,
    QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    IsHungAppWindow, IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindow, GWL_EXSTYLE,
    SW_RESTORE, WM_CLOSE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuStats {
    pub name: String,
    pub util_pct: f32,
    pub temp_c: u32,
    pub vram_used_mb: u32,
    pub vram_total_mb: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareStats {
    pub cpu_pct: f32,
    pub mem_used_gb: f32,
    pub mem_total_gb: f32,
    pub mem_pct: f32,
    pub net_down_kbps: f32,
    pub net_up_kbps: f32,
    pub gpu: Option<GpuStats>,
    pub process_total: usize,
    pub logical_cpus: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessLeaf {
    pub pid: u32,
    pub name: String,
    pub cpu_pct: f32,
    pub mem_mb: f32,
    pub is_hung: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessGroup {
    pub group_id: String,
    pub process_stem: String,
    pub display_name: String,
    pub exe_path: String,
    pub icon_path: Option<String>,
    /// "foreground" | "tray" | "background" | "system"
    pub category: String,
    pub total_cpu_pct: f32,
    pub total_mem_mb: f32,
    pub process_count: usize,
    pub pids: Vec<u32>,
    pub is_hung: bool,
    pub can_kill: bool,
    pub window_title: Option<String>,
    pub children: Vec<ProcessLeaf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrayResident {
    pub id: String,
    pub process_stem: String,
    pub display_name: String,
    pub exe_path: String,
    pub icon_path: Option<String>,
    pub pids: Vec<u32>,
    pub total_mem_mb: f32,
    pub hidden_hwnd: Option<isize>,
    pub hint: String,
}

#[derive(Debug, Clone)]
pub struct RawProcEntry {
    pub pid: u32,
    pub ppid: u32,
    pub exe_name: String,
    pub exe_path: String,
    pub mem_mb: f32,
    pub cpu_pct: f32,
}

struct CpuSampleState {
    idle: u64,
    kernel: u64,
    user: u64,
}

struct NetSampleState {
    at: Instant,
    rx_bytes: u64,
    tx_bytes: u64,
}

struct GpuCacheState {
    at: Instant,
    stats: Option<GpuStats>,
}

static PREV_SYS_CPU: OnceLock<Mutex<Option<CpuSampleState>>> = OnceLock::new();
static PREV_PROC_CPU: OnceLock<Mutex<HashMap<u32, (u64, Instant)>>> = OnceLock::new();
static PREV_NET: OnceLock<Mutex<Option<NetSampleState>>> = OnceLock::new();
static GPU_CACHE: OnceLock<Mutex<Option<GpuCacheState>>> = OnceLock::new();

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

pub fn friendly_app_name(stem: &str) -> Option<&'static str> {
    match stem.to_ascii_lowercase().as_str() {
        "weixin" | "wechat" => Some("微信"),
        "qq" | "tim" => Some("QQ"),
        "qqmusic" => Some("QQ 音乐"),
        "cloudmusic" => Some("网易云音乐"),
        "clash-verge" | "clash" | "mihomo" => Some("Clash Verge"),
        "v2rayn" => Some("v2rayN"),
        "msedge" => Some("Microsoft Edge"),
        "chrome" => Some("Google Chrome"),
        "firefox" => Some("Firefox"),
        "steam" | "steamwebhelper" => Some("Steam"),
        "wegame" | "tgp_daemon" => Some("WeGame"),
        "valorant-win64-shipping" | "valorant" => Some("无畏契约"),
        "league of legends" | "leagueclientux" | "leagueclient" => Some("英雄联盟"),
        "deltaforceclient-win64-shipping" => Some("三角洲行动"),
        "mchose hub" | "mchose hub agent" | "mchose hub watcher" => Some("迈从 MCHOSE HUB"),
        "discord" => Some("Discord"),
        "feishu" | "lark" => Some("飞书"),
        "dingtalk" => Some("钉钉"),
        "antigravity" => Some("Antigravity"),
        "code" => Some("VS Code"),
        "obs64" | "obs32" => Some("OBS Studio"),
        "nvidia overlay" | "nvcontainer" => Some("NVIDIA 覆盖层"),
        "explorer" => Some("Windows 资源管理器"),
        "windowsterminal" => Some("Windows 终端"),
        "powershell" | "pwsh" => Some("PowerShell"),
        "cmd" => Some("命令提示符"),
        "snipaste" => Some("Snipaste"),
        "pixpin" => Some("PixPin"),
        "everything" => Some("Everything"),
        "utools" => Some("uTools"),
        "powertoys" => Some("PowerToys"),
        "telegram" => Some("Telegram"),
        "spotify" => Some("Spotify"),
        "baidunetdisk" => Some("百度网盘"),
        "aliyundrive" => Some("阿里云盘"),
        "quarkclouddrive" => Some("夸克网盘"),
        "qbittorrent" => Some("qBittorrent"),
        "motrix" => Some("Motrix"),
        "potplayer" | "potplayermini64" => Some("PotPlayer"),
        "todesk" => Some("ToDesk 远程控制"),
        "sunloginclient" => Some("向日葵远程控制"),
        _ => None,
    }
}

/// Maps remote-desktop / watchdog-service apps to their Windows Service name so quitting
/// stops the service first instead of hard-killing only the GUI (which triggers `--show` respawn!).
pub fn watchdog_service_for_stem(stem: &str) -> Option<(&'static str, &'static str)> {
    match stem.to_ascii_lowercase().as_str() {
        "todesk" => Some(("ToDesk_Service", "ToDesk.exe")),
        "sunloginclient" => Some(("SunloginService", "SunloginClient.exe")),
        "anydesk" => Some(("AnyDesk", "AnyDesk.exe")),
        "teamviewer" => Some(("TeamViewer", "TeamViewer.exe")),
        _ => None,
    }
}

fn is_windows_service_running(svc_name: &str) -> bool {
    Command::new("sc.exe")
        .args(["query", svc_name])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|out| {
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("RUNNING")
        })
        .unwrap_or(false)
}

pub fn is_protected_system_stem(stem: &str) -> bool {
    matches!(
        stem.to_ascii_lowercase().as_str(),
        "" | "system"
            | "registry"
            | "idle"
            | "smss"
            | "csrss"
            | "wininit"
            | "services"
            | "lsass"
            | "lsaiso"
            | "winlogon"
            | "dwm"
            | "fontdrvhost"
            | "memory compression"
            | "ntoskrnl"
            | "svchost"
            | "sihost"
            | "taskhostw"
            | "ctfmon"
            | "immersivedeck"
            | "immersive-deck"
            | "immersive_deck"
            | "deck-alttab"
            | "deck_alttab"
            | "explorer"
            | "vgtray"
            | "vgc"
    )
}

fn is_shell_boundary_stem(stem: &str) -> bool {
    matches!(
        stem.to_ascii_lowercase().as_str(),
        "" | "system"
            | "explorer"
            | "services"
            | "svchost"
            | "wininit"
            | "winlogon"
            | "smss"
            | "sihost"
            | "runtimebroker"
            | "taskhostw"
            | "userinit"
            | "cmd"
            | "powershell"
            | "pwsh"
            | "conhost"
            | "openconsole"
            | "windowsterminal"
            | "immersivedeck"
            | "immersive-deck"
            | "immersive_deck"
    )
}

fn is_curated_tray_resident_stem(stem: &str) -> bool {
    matches!(
        stem.to_ascii_lowercase().as_str(),
        "weixin"
            | "wechat"
            | "qq"
            | "tim"
            | "qqmusic"
            | "cloudmusic"
            | "clash-verge"
            | "clash"
            | "v2rayn"
            | "steam"
            | "wegame"
            | "discord"
            | "feishu"
            | "lark"
            | "dingtalk"
            | "mchose hub"
            | "lghub"
            | "obs64"
            | "snipaste"
            | "pixpin"
            | "everything"
            | "utools"
            | "powertoys"
            | "telegram"
            | "spotify"
            | "baidunetdisk"
            | "aliyundrive"
            | "quarkclouddrive"
            | "qbittorrent"
            | "motrix"
            | "antigravity"
            | "todesk"
            | "sunloginclient"
    )
}

fn is_known_tray_noise_stem(stem: &str) -> bool {
    let low = stem.to_ascii_lowercase();
    is_protected_system_stem(&low)
        || matches!(
            low.as_str(),
            "explorer"
                | "searchhost"
                | "startmenuexperiencehost"
                | "shellexperiencehost"
                | "applicationframehost"
                | "textinputhost"
                | "lockapp"
                | "runtimebroker"
                | "backgroundtaskhost"
                | "dllhost"
                | "conhost"
                | "openconsole"
                | "deck-alttab"
                | "deck_alttab"
                | "msedgewebview2"
                | "webview2"
                | "crashpad_handler"
                | "clash-verge-service"
                | "clash-verge-mihomo"
                | "mihomo"
                | "nvidia overlay"
                | "nvidia web helper"
                | "nvcontainer"
                | "nvdisplay.container"
                | "gamebar"
                | "gamebarftserver"
                | "xboxgamebarwidgets"
                | "xboxpcappft"
                | "mchose hub agent"
                | "mchose hub notifier"
                | "mchose hub watcher"
                | "wechatappex"
                | "steamwebhelper"
                | "cef_helper"
                | "python"
                | "pythonw"
                | "node"
                | "language_server"
                | "agy-desktop-helper"
                | "agy-desktop-rtc"
                | "widgetservice"
                | "widgets"
                | "phoneexperiencehost"
                | "securityhealthsystray"
                | "audiodg"
                | "spoolsv"
                | "wmiprvse"
                | "searchindexer"
                | "msmpeng"
                | "nissrv"
        )
        || low.contains("helper")
        || low.contains("updater")
        || low.contains("service")
        || low.contains("daemon")
        || low.contains("crash")
        || low.contains("broker")
        || low.contains("host")
}

fn is_system_exe_path(path: &str) -> bool {
    let low = path.to_ascii_lowercase();
    low.is_empty()
        || low.contains(r"\windows\system32\")
        || low.contains(r"\windows\syswow64\")
        || low.contains(r"\windows\systemapps\")
        || low.contains(r"\windows\immersivecontrolpanel\")
        || low.contains(r"\program files\windowsapps\microsoft.")
}

fn stem_of_exe_name(name: &str) -> String {
    Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name)
        .trim()
        .to_string()
}

/// Normalizes companion helper stems to their primary app family when they spawn as siblings.
pub fn normalize_family_stem(stem: &str) -> String {
    let low = stem.trim().to_ascii_lowercase();
    if low.starts_with("mchose hub") {
        return "mchose hub".into();
    }
    if low == "steamwebhelper" {
        return "steam".into();
    }
    if low == "clash-verge-mihomo" {
        return "clash-verge".into();
    }
    if low == "leagueclientux" || low == "leagueclientuxrender" {
        return "leagueclient".into();
    }
    low
}

/// Win10 1709+ / Win11 `PROCESS_MEMORY_COUNTERS_EX2` layout so multi-process groups
/// (Edge, WeChat `WeChatAppEx`, Electron) report active `PrivateWorkingSetSize` matching
/// Windows 11 Task Manager without double-counting shared DLL pages!
#[repr(C)]
#[derive(Default)]
struct ProcessMemoryCountersEx2 {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
    private_usage: usize,
    private_working_set_size: usize,
    shared_commit_usage: u64,
}

unsafe fn query_handle_private_mem_mb(handle: windows::Win32::Foundation::HANDLE) -> f32 {
    let mut pmc2 = ProcessMemoryCountersEx2 {
        cb: std::mem::size_of::<ProcessMemoryCountersEx2>() as u32,
        ..Default::default()
    };
    if GetProcessMemoryInfo(
        handle,
        &mut pmc2 as *mut ProcessMemoryCountersEx2 as *mut PROCESS_MEMORY_COUNTERS,
        pmc2.cb,
    )
    .is_ok()
    {
        if pmc2.private_working_set_size > 0 || pmc2.working_set_size == 0 {
            return (pmc2.private_working_set_size as f64 / (1024.0 * 1024.0)) as f32;
        }
    }

    let mut pmc_ex = PROCESS_MEMORY_COUNTERS_EX {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    if GetProcessMemoryInfo(
        handle,
        &mut pmc_ex as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS,
        pmc_ex.cb,
    )
    .is_ok()
    {
        let bytes = if pmc_ex.WorkingSetSize > 0 {
            pmc_ex.PrivateUsage.min(pmc_ex.WorkingSetSize)
        } else {
            pmc_ex.PrivateUsage
        };
        return (bytes as f64 / (1024.0 * 1024.0)) as f32;
    }
    0.0
}

pub fn query_pid_private_mem_mb(pid: u32) -> f32 {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return 0.0;
        };
        let mb = query_handle_private_mem_mb(handle);
        let _ = CloseHandle(handle);
        mb
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum ProcSampleMode {
    /// Lightweight path-only enumeration: zero `GetProcessMemoryInfo`, zero `GetProcessTimes`,
    /// and never touches global `PREV_PROC_CPU` baseline!
    PathsOnly,
    /// Full telemetry snapshot for `Alt+G` System Monitor cockpit.
    FullMetrics,
}

fn query_proc_details(
    pid: u32,
    now: Instant,
    n_cpus: f32,
    mode: ProcSampleMode,
) -> (String, f32, f32) {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return (String::new(), 0.0, 0.0);
        };

        let mut exe_path = String::new();
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        if QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
            .is_ok()
            && len > 0
        {
            exe_path = String::from_utf16_lossy(&buf[..len as usize]);
        }

        if mode == ProcSampleMode::PathsOnly {
            let _ = CloseHandle(handle);
            return (exe_path, 0.0, 0.0);
        }

        let mem_mb = query_handle_private_mem_mb(handle);

        let mut cpu_pct = 0.0f32;
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user).is_ok() {
            let total_100ns = filetime_to_u64(kernel).saturating_add(filetime_to_u64(user));
            let map = PREV_PROC_CPU.get_or_init(|| Mutex::new(HashMap::new()));
            if let Ok(mut g) = map.lock() {
                if let Some((prev_time, prev_at)) = g.insert(pid, (total_100ns, now)) {
                    let dt = now.duration_since(prev_at).as_secs_f64();
                    if dt >= 0.08 {
                        let d_cpu_sec = (total_100ns.saturating_sub(prev_time)) as f64 / 10_000_000.0;
                        let pct = (d_cpu_sec / (dt * (n_cpus.max(1.0) as f64))) * 100.0;
                        cpu_pct = (pct as f32).clamp(0.0, 100.0);
                    }
                }
            }
        }

        let _ = CloseHandle(handle);
        (exe_path, mem_mb, cpu_pct)
    }
}

fn snapshot_raw_processes_with_mode(mode: ProcSampleMode) -> Vec<RawProcEntry> {
    let now = Instant::now();
    let n_cpus = std::thread::available_parallelism()
        .map(|n| n.get() as f32)
        .unwrap_or(8.0);
    let mut out = Vec::new();
    let mut live_pids = HashSet::new();

    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let pid = entry.th32ProcessID;
                let ppid = entry.th32ParentProcessID;
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe_name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                if pid > 4 {
                    if mode == ProcSampleMode::FullMetrics {
                        live_pids.insert(pid);
                    }
                    let (exe_path, mem_mb, cpu_pct) = query_proc_details(pid, now, n_cpus, mode);
                    out.push(RawProcEntry {
                        pid,
                        ppid,
                        exe_name,
                        exe_path,
                        mem_mb,
                        cpu_pct,
                    });
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }

    if mode == ProcSampleMode::FullMetrics {
        if let Some(map) = PREV_PROC_CPU.get() {
            if let Ok(mut g) = map.lock() {
                g.retain(|pid, _| live_pids.contains(pid));
            }
        }
    }
    out
}

fn snapshot_raw_processes() -> Vec<RawProcEntry> {
    snapshot_raw_processes_with_mode(ProcSampleMode::FullMetrics)
}

#[derive(Debug, Clone)]
struct WindowPidInfo {
    visible_pids: HashMap<u32, String>,
    hung_pids: HashSet<u32>,
    hidden_named_hwnds: HashMap<u32, (isize, String)>,
}

fn collect_window_pid_info() -> WindowPidInfo {
    struct Ctx {
        my_pid: u32,
        info: WindowPidInfo,
    }
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.my_pid {
            return BOOL(1);
        }
        let visible = IsWindowVisible(hwnd).as_bool();
        if visible && IsHungAppWindow(hwnd).as_bool() {
            ctx.info.hung_pids.insert(pid);
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 || len > 512 {
            return BOOL(1);
        }
        let mut tbuf = vec![0u16; (len + 1) as usize];
        let read = GetWindowTextW(hwnd, &mut tbuf);
        if read <= 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&tbuf[..read as usize])
            .trim()
            .to_string();
        if title.is_empty()
            || title == "Default IME"
            || title == "MSCTFIME UI"
            || title == "GDI+ Window"
            || title == "Program Manager"
            || title.starts_with("GDI+ Window")
        {
            return BOOL(1);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let is_tool = (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0;
        if visible && !is_tool {
            ctx.info.visible_pids.entry(pid).or_insert(title);
        } else if !visible && !is_tool {
            ctx.info
                .hidden_named_hwnds
                .entry(pid)
                .or_insert((hwnd.0 as isize, title));
        }
        BOOL(1)
    }

    let mut ctx = Ctx {
        my_pid: unsafe { GetCurrentProcessId() },
        info: WindowPidInfo {
            visible_pids: HashMap::new(),
            hung_pids: HashSet::new(),
            hidden_named_hwnds: HashMap::new(),
        },
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.info
}

/// Resolves the effective application root PID for a process so embedded runtimes
/// (e.g. QQMusic -> WeChatAppEx.exe) stay grouped under their real parent application!
pub fn resolve_app_root_pid(pid: u32, by_pid: &HashMap<u32, &RawProcEntry>) -> u32 {
    let mut cur = pid;
    let mut visited = HashSet::new();
    visited.insert(cur);
    for _ in 0..16 {
        let Some(entry) = by_pid.get(&cur) else {
            break;
        };
        let parent_pid = entry.ppid;
        if parent_pid == 0 || !visited.insert(parent_pid) {
            break;
        }
        let Some(parent) = by_pid.get(&parent_pid) else {
            break;
        };
        let parent_stem = stem_of_exe_name(&parent.exe_name);
        if is_shell_boundary_stem(&parent_stem) {
            break;
        }
        cur = parent_pid;
    }
    cur
}

pub fn build_process_groups_from_raw(
    raw: &[RawProcEntry],
    visible_pids: &HashMap<u32, String>,
    hung_pids: &HashSet<u32>,
    hidden_named_hwnds: &HashMap<u32, (isize, String)>,
    icon_cache_dir: Option<&Path>,
) -> (Vec<ProcessGroup>, Vec<TrayResident>) {
    let by_pid: HashMap<u32, &RawProcEntry> = raw.iter().map(|e| (e.pid, e)).collect();

    struct Acc {
        process_stem: String,
        display_name: String,
        exe_path: String,
        total_cpu_pct: f32,
        total_mem_mb: f32,
        pids: Vec<u32>,
        is_hung: bool,
        has_visible: bool,
        window_title: Option<String>,
        hidden_hwnd: Option<isize>,
        hidden_title: Option<String>,
        children: Vec<ProcessLeaf>,
    }

    let mut groups: HashMap<String, Acc> = HashMap::new();

    for entry in raw {
        let root_pid = resolve_app_root_pid(entry.pid, &by_pid);
        let root = by_pid.get(&root_pid).copied().unwrap_or(entry);
        let root_stem_raw = stem_of_exe_name(&root.exe_name);
        let fam_key = normalize_family_stem(&root_stem_raw);
        let leaf_stem = stem_of_exe_name(&entry.exe_name);

        let is_vis = visible_pids.contains_key(&entry.pid);
        let is_hung = hung_pids.contains(&entry.pid);

        let acc = groups.entry(fam_key.clone()).or_insert_with(|| Acc {
            process_stem: root_stem_raw.clone(),
            display_name: friendly_app_name(&fam_key)
                .map(|s| s.to_string())
                .unwrap_or_else(|| root_stem_raw.clone()),
            exe_path: root.exe_path.clone(),
            total_cpu_pct: 0.0,
            total_mem_mb: 0.0,
            pids: Vec::new(),
            is_hung: false,
            has_visible: false,
            window_title: None,
            hidden_hwnd: None,
            hidden_title: None,
            children: Vec::new(),
        });

        // Prefer the primary executable path (not a helper child path)
        if acc.exe_path.is_empty() && !entry.exe_path.is_empty() {
            acc.exe_path = entry.exe_path.clone();
        } else if entry.pid == root_pid && !entry.exe_path.is_empty() {
            let cur_low = acc.exe_path.to_ascii_lowercase();
            let cand_low = entry.exe_path.to_ascii_lowercase();
            if cur_low.contains("helper") || cur_low.contains("agent") || cur_low.contains("watcher") || cur_low.contains("notifier") {
                if !cand_low.contains("helper") && !cand_low.contains("agent") && !cand_low.contains("watcher") && !cand_low.contains("notifier") {
                    acc.exe_path = entry.exe_path.clone();
                }
            }
        }

        acc.total_cpu_pct += entry.cpu_pct;
        acc.total_mem_mb += entry.mem_mb;
        acc.pids.push(entry.pid);
        acc.is_hung |= is_hung;
        if is_vis {
            acc.has_visible = true;
            if acc.window_title.is_none() {
                acc.window_title = visible_pids.get(&entry.pid).cloned();
            }
        }
        if acc.hidden_hwnd.is_none() {
            if let Some((hh, ht)) = hidden_named_hwnds.get(&entry.pid) {
                acc.hidden_hwnd = Some(*hh);
                acc.hidden_title = Some(ht.clone());
            }
        }
        acc.children.push(ProcessLeaf {
            pid: entry.pid,
            name: leaf_stem,
            cpu_pct: (entry.cpu_pct * 10.0).round() / 10.0,
            mem_mb: (entry.mem_mb * 10.0).round() / 10.0,
            is_hung,
        });
    }

    let mut proc_groups = Vec::with_capacity(groups.len());
    let mut tray_residents = Vec::new();

    for (fam_key, mut acc) in groups {
        acc.children
            .sort_by(|a, b| b.mem_mb.partial_cmp(&a.mem_mb).unwrap_or(std::cmp::Ordering::Equal));
        let is_sys = is_protected_system_stem(&fam_key) || is_system_exe_path(&acc.exe_path);
        let is_curated_tray = is_curated_tray_resident_stem(&fam_key);
        // Restrict tray-resident badge strip to curated real desktop apps so headless background
        // helpers (without real icons or wakeable GUIs) never pollute the top HUD bar.
        let is_tray_candidate = !acc.has_visible
            && !is_known_tray_noise_stem(&fam_key)
            && !is_sys
            && is_curated_tray;

        let category = if acc.has_visible {
            "foreground"
        } else if is_tray_candidate {
            "tray"
        } else if is_sys {
            "system"
        } else {
            "background"
        };

        let icon_path = if let Some(dir) = icon_cache_dir {
            if !acc.exe_path.is_empty() && (category == "foreground" || category == "tray" || acc.total_mem_mb >= 40.0) {
                let safe: String = fam_key
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                    .collect();
                let out_png = dir.join(format!("proc_{}.png", safe));
                if out_png.is_file() {
                    Some(out_png.to_string_lossy().to_string())
                } else {
                    extract_file_icon_png(Path::new(&acc.exe_path), &out_png)
                        .map(|p| p.to_string_lossy().to_string())
                }
            } else {
                None
            }
        } else {
            None
        };

        let total_mem = (acc.total_mem_mb * 10.0).round() / 10.0;
        let total_cpu = (acc.total_cpu_pct.min(100.0) * 10.0).round() / 10.0;

        if is_tray_candidate {
            tray_residents.push(TrayResident {
                id: format!("tray-{}", fam_key),
                process_stem: acc.process_stem.clone(),
                display_name: acc.display_name.clone(),
                exe_path: acc.exe_path.clone(),
                icon_path: icon_path.clone(),
                pids: acc.pids.clone(),
                total_mem_mb: total_mem,
                hidden_hwnd: acc.hidden_hwnd,
                hint: acc
                    .hidden_title
                    .clone()
                    .unwrap_or_else(|| format!("后台驻留 · {:.0} MB", total_mem)),
            });
        }

        proc_groups.push(ProcessGroup {
            group_id: fam_key.clone(),
            process_stem: acc.process_stem,
            display_name: acc.display_name,
            exe_path: acc.exe_path,
            icon_path,
            category: category.to_string(),
            total_cpu_pct: total_cpu,
            total_mem_mb: total_mem,
            process_count: acc.pids.len(),
            pids: acc.pids,
            is_hung: acc.is_hung,
            can_kill: !is_protected_system_stem(&fam_key),
            window_title: acc.window_title,
            children: acc.children,
        });
    }

    proc_groups.sort_by(|a, b| {
        b.is_hung
            .cmp(&a.is_hung)
            .then_with(|| {
                b.total_mem_mb
                    .partial_cmp(&a.total_mem_mb)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    tray_residents.sort_by(|a, b| {
        let a_prio = is_curated_tray_resident_stem(&a.process_stem);
        let b_prio = is_curated_tray_resident_stem(&b.process_stem);
        b_prio.cmp(&a_prio).then_with(|| {
            b.total_mem_mb
                .partial_cmp(&a.total_mem_mb)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });

    (proc_groups, tray_residents)
}

pub fn sample_hardware_stats(process_total: usize) -> HardwareStats {
    let logical_cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(8);

    // 1. CPU %
    let mut cpu_pct = 0.0f32;
    unsafe {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
            let cur = CpuSampleState {
                idle: filetime_to_u64(idle),
                kernel: filetime_to_u64(kernel),
                user: filetime_to_u64(user),
            };
            let cell = PREV_SYS_CPU.get_or_init(|| Mutex::new(None));
            if let Ok(mut g) = cell.lock() {
                if let Some(prev) = g.as_ref() {
                    let d_idle = cur.idle.saturating_sub(prev.idle);
                    let d_kernel = cur.kernel.saturating_sub(prev.kernel);
                    let d_user = cur.user.saturating_sub(prev.user);
                    let total = d_kernel.saturating_add(d_user);
                    if total > 0 {
                        let busy = total.saturating_sub(d_idle);
                        cpu_pct = ((busy as f64 / total as f64) * 100.0) as f32;
                    }
                }
                *g = Some(cur);
            }
        }
    }

    // 2. Memory
    let (mut mem_used_gb, mut mem_total_gb, mut mem_pct) = (0.0f32, 0.0f32, 0.0f32);
    unsafe {
        let mut ms = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut ms).is_ok() && ms.ullTotalPhys > 0 {
            let total_gb = ms.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            let avail_gb = ms.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            let used_gb = (total_gb - avail_gb).max(0.0);
            mem_total_gb = (total_gb * 10.0).round() as f32 / 10.0;
            mem_used_gb = (used_gb * 10.0).round() as f32 / 10.0;
            mem_pct = ((used_gb / total_gb) * 100.0) as f32;
        }
    }

    // 3. Network RX/TX (64-bit counters via GetIfTable2)
    let (mut net_down_kbps, mut net_up_kbps) = (0.0f32, 0.0f32);
    unsafe {
        let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table_ptr).is_ok() && !table_ptr.is_null() {
            let count = (*table_ptr).NumEntries as usize;
            let rows = std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), count);
            let mut rx_total = 0u64;
            let mut tx_total = 0u64;
            for r in rows {
                if r.OperStatus == IfOperStatusUp && r.Type != IF_TYPE_SOFTWARE_LOOPBACK {
                    // Exclude virtual filter/miniport duplicates where PhysicalAddressLength == 0
                    if r.PhysicalAddressLength > 0 {
                        rx_total = rx_total.saturating_add(r.InOctets);
                        tx_total = tx_total.saturating_add(r.OutOctets);
                    }
                }
            }
            FreeMibTable(table_ptr as *const _);

            let now = Instant::now();
            let cell = PREV_NET.get_or_init(|| Mutex::new(None));
            if let Ok(mut g) = cell.lock() {
                if let Some(prev) = g.as_ref() {
                    let dt = now.duration_since(prev.at).as_secs_f64();
                    if dt >= 0.1 {
                        let drx = rx_total.saturating_sub(prev.rx_bytes) as f64;
                        let dtx = tx_total.saturating_sub(prev.tx_bytes) as f64;
                        net_down_kbps = ((drx / 1024.0) / dt) as f32;
                        net_up_kbps = ((dtx / 1024.0) / dt) as f32;
                    }
                }
                *g = Some(NetSampleState {
                    at: now,
                    rx_bytes: rx_total,
                    tx_bytes: tx_total,
                });
            }
        }
    }

    // 4. GPU (cached every 2s via nvidia-smi, zero game hooks!)
    let gpu = sample_nvidia_gpu_cached();

    HardwareStats {
        cpu_pct: (cpu_pct.clamp(0.0, 100.0) * 10.0).round() / 10.0,
        mem_used_gb,
        mem_total_gb,
        mem_pct: (mem_pct.clamp(0.0, 100.0) * 10.0).round() / 10.0,
        net_down_kbps: (net_down_kbps.max(0.0) * 10.0).round() / 10.0,
        net_up_kbps: (net_up_kbps.max(0.0) * 10.0).round() / 10.0,
        gpu,
        process_total,
        logical_cpus,
    }
}

#[repr(C)]
#[derive(Default)]
struct NvmlUtilization {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
#[derive(Default)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

struct NvmlApi {
    device: usize,
    name: String,
    get_util: unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> i32,
    get_temp: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32,
    get_mem: unsafe extern "C" fn(*mut c_void, *mut NvmlMemory) -> i32,
}

static NVML_API: OnceLock<Option<NvmlApi>> = OnceLock::new();
static GPU_CLI_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

fn load_nvml_api() -> Option<NvmlApi> {
    unsafe {
        let candidates = [
            "nvml.dll",
            r"C:\Windows\System32\nvml.dll",
            r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll",
        ];
        let mut hmod_opt = None;
        for path in candidates {
            let wide = wide_z(path);
            if let Ok(h) = LoadLibraryW(PCWSTR(wide.as_ptr())) {
                if !h.is_invalid() {
                    hmod_opt = Some(h);
                    break;
                }
            }
        }
        let hmod = hmod_opt?;

        type InitFn = unsafe extern "C" fn() -> i32;
        type GetHandleFn = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
        type GetNameFn = unsafe extern "C" fn(*mut c_void, *mut u8, u32) -> i32;
        type GetUtilFn = unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> i32;
        type GetTempFn = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
        type GetMemFn = unsafe extern "C" fn(*mut c_void, *mut NvmlMemory) -> i32;

        let init_sym = GetProcAddress(hmod, PCSTR(b"nvmlInit_v2\0".as_ptr()))
            .or_else(|| GetProcAddress(hmod, PCSTR(b"nvmlInit\0".as_ptr())))?;
        let init_fn: InitFn = std::mem::transmute(init_sym);
        if init_fn() != 0 {
            return None;
        }

        let handle_sym = GetProcAddress(hmod, PCSTR(b"nvmlDeviceGetHandleByIndex_v2\0".as_ptr()))
            .or_else(|| GetProcAddress(hmod, PCSTR(b"nvmlDeviceGetHandleByIndex\0".as_ptr())))?;
        let get_handle: GetHandleFn = std::mem::transmute(handle_sym);
        let mut dev: *mut c_void = std::ptr::null_mut();
        if get_handle(0, &mut dev) != 0 || dev.is_null() {
            return None;
        }

        let name_sym = GetProcAddress(hmod, PCSTR(b"nvmlDeviceGetName\0".as_ptr()))?;
        let get_name: GetNameFn = std::mem::transmute(name_sym);
        let mut name_buf = [0u8; 96];
        let name = if get_name(dev, name_buf.as_mut_ptr(), name_buf.len() as u32) == 0 {
            let end = name_buf
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(name_buf.len());
            String::from_utf8_lossy(&name_buf[..end]).trim().to_string()
        } else {
            "NVIDIA GPU".to_string()
        };

        let get_util: GetUtilFn = std::mem::transmute(GetProcAddress(
            hmod,
            PCSTR(b"nvmlDeviceGetUtilizationRates\0".as_ptr()),
        )?);
        let get_temp: GetTempFn = std::mem::transmute(GetProcAddress(
            hmod,
            PCSTR(b"nvmlDeviceGetTemperature\0".as_ptr()),
        )?);
        let get_mem: GetMemFn = std::mem::transmute(
            GetProcAddress(hmod, PCSTR(b"nvmlDeviceGetMemoryInfo\0".as_ptr()))?,
        );

        Some(NvmlApi {
            device: dev as usize,
            name,
            get_util,
            get_temp,
            get_mem,
        })
    }
}

fn sample_nvidia_gpu_via_nvml() -> Option<GpuStats> {
    let api = NVML_API.get_or_init(load_nvml_api).as_ref()?;
    unsafe {
        let dev = api.device as *mut c_void;
        let mut util = NvmlUtilization::default();
        let util_ok = (api.get_util)(dev, &mut util) == 0;
        let mut temp_c = 0u32;
        let _ = (api.get_temp)(dev, 0, &mut temp_c);
        let mut mem = NvmlMemory::default();
        let mem_ok = (api.get_mem)(dev, &mut mem) == 0;
        if !util_ok && !mem_ok {
            return None;
        }
        Some(GpuStats {
            name: api.name.clone(),
            util_pct: (util.gpu as f32).clamp(0.0, 100.0),
            temp_c,
            vram_used_mb: (mem.used / (1024 * 1024)) as u32,
            vram_total_mb: (mem.total / (1024 * 1024)) as u32,
        })
    }
}

fn sample_nvidia_gpu_cli_blocking() -> Option<GpuStats> {
    Command::new("nvidia-smi")
        .args([
            "--query-gpu=utilization.gpu,temperature.gpu,memory.used,memory.total,name",
            "--format=csv,noheader,nounits",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .and_then(|out| {
            if !out.status.success() {
                return None;
            }
            let text = String::from_utf8_lossy(&out.stdout);
            let line = text.lines().next()?.trim();
            let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
            if parts.len() < 5 {
                return None;
            }
            Some(GpuStats {
                util_pct: parts[0].parse::<f32>().ok()?.clamp(0.0, 100.0),
                temp_c: parts[1].parse::<u32>().unwrap_or(0),
                vram_used_mb: parts[2].parse::<u32>().unwrap_or(0),
                vram_total_mb: parts[3].parse::<u32>().unwrap_or(0),
                name: parts[4..].join(", "),
            })
        })
}

fn sample_nvidia_gpu_cached() -> Option<GpuStats> {
    let cell = GPU_CACHE.get_or_init(|| Mutex::new(None));
    let mut prev_cached: Option<GpuStats> = None;
    if let Ok(g) = cell.lock() {
        if let Some(cached) = g.as_ref() {
            if cached.at.elapsed() < Duration::from_millis(1200) {
                return cached.stats.clone();
            }
            prev_cached = cached.stats.clone();
        }
    }

    // Refresh via direct nvml.dll FFI (or CLI fallback) asynchronously so Optimus D3cold PCIe wake
    // (~350-450ms on sleeping laptop dGPUs) NEVER blocks the snapshot thread!
    if GPU_CLI_IN_FLIGHT
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_ok()
    {
        std::thread::spawn(|| {
            let fresh = sample_nvidia_gpu_via_nvml().or_else(sample_nvidia_gpu_cli_blocking);
            let cell = GPU_CACHE.get_or_init(|| Mutex::new(None));
            if let Ok(mut g) = cell.lock() {
                *g = Some(GpuCacheState {
                    at: Instant::now(),
                    stats: fresh,
                });
            }
            GPU_CLI_IN_FLIGHT.store(false, Ordering::Release);
        });
    }
    prev_cached
}

pub fn capture_system_monitor_snapshot(
    icon_cache_dir: &Path,
) -> (HardwareStats, Vec<ProcessGroup>, Vec<TrayResident>) {
    let raw = snapshot_raw_processes();
    let total = raw.len();
    let win_info = collect_window_pid_info();
    let (groups, trays) = build_process_groups_from_raw(
        &raw,
        &win_info.visible_pids,
        &win_info.hung_pids,
        &win_info.hidden_named_hwnds,
        Some(icon_cache_dir),
    );
    let hw = sample_hardware_stats(total);
    (hw, groups, trays)
}

/// Fast path used by `spawn_running_windows_refresh` so Top HUD + Spotlight always know
/// which desktop apps are minimized to system tray (WeChat, Clash Verge, QQMusic, etc.)
/// WITHOUT touching `GetProcessTimes` or polluting global `PREV_PROC_CPU`!
pub fn list_tray_residents(
    icon_cache_dir: &Path,
    visible_windows: &[RunningWindow],
) -> Vec<TrayResident> {
    let raw = snapshot_raw_processes_with_mode(ProcSampleMode::PathsOnly);
    let mut win_info = collect_window_pid_info();
    // Ensure any process currently shown in the visible running-windows list is excluded from tray-only
    let vis_stems: HashSet<String> = visible_windows
        .iter()
        .map(|w| normalize_family_stem(&w.process_name))
        .collect();
    for entry in &raw {
        let stem = normalize_family_stem(&stem_of_exe_name(&entry.exe_name));
        if vis_stems.contains(&stem) {
            win_info
                .visible_pids
                .entry(entry.pid)
                .or_insert_with(|| entry.exe_name.clone());
        }
    }
    let (_, mut trays) = build_process_groups_from_raw(
        &raw,
        &win_info.visible_pids,
        &win_info.hung_pids,
        &win_info.hidden_named_hwnds,
        Some(icon_cache_dir),
    );
    // Query private memory ONLY for the handful (2~5) of identified tray-resident PIDs!
    for tr in &mut trays {
        let sum_mb: f32 = tr.pids.iter().map(|&pid| query_pid_private_mem_mb(pid)).sum();
        let rounded = (sum_mb * 10.0).round() / 10.0;
        if tr.hint.starts_with("后台驻留") {
            tr.hint = format!("后台驻留 · {:.0} MB", rounded);
        }
        tr.total_mem_mb = rounded;
    }
    trays.sort_by(|a, b| {
        let a_prio = is_curated_tray_resident_stem(&a.process_stem);
        let b_prio = is_curated_tray_resident_stem(&b.process_stem);
        b_prio.cmp(&a_prio).then_with(|| {
            b.total_mem_mb
                .partial_cmp(&a.total_mem_mb)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });
    trays
}

/// Reliably wakes a background tray-resident application (WeChat 4.0 `Weixin.exe`, QQ, Clash Verge,
/// Steam, QQMusic, MCHOSE HUB, etc.) without ever leaving a black broken window.
pub fn wake_tray_resident(exe_path: &str, hidden_hwnd: Option<isize>) -> Result<String, String> {
    let trimmed = exe_path.trim();
    let stem = Path::new(trimmed)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Single-instance desktop apps reliably raise & focus their hidden window when re-invoked.
    let single_instance_relaunch = matches!(
        stem.as_str(),
        "weixin"
            | "wechat"
            | "qq"
            | "tim"
            | "qqmusic"
            | "cloudmusic"
            | "clash-verge"
            | "steam"
            | "wegame"
            | "discord"
            | "feishu"
            | "lark"
            | "dingtalk"
            | "mchose hub"
            | "antigravity"
            | "telegram"
            | "spotify"
            | "baidunetdisk"
            | "aliyundrive"
            | "quarkclouddrive"
            | "qbittorrent"
            | "motrix"
            | "everything"
    );

    if single_instance_relaunch && !trimmed.is_empty() && Path::new(trimmed).is_file() {
        Command::new(trimmed)
            .spawn()
            .map_err(|e| format!("唤起应用失败: {}", e))?;
        return Ok("已唤起后台应用".into());
    }

    if let Some(raw_hwnd) = hidden_hwnd {
        if raw_hwnd != 0 {
            let hwnd = HWND(raw_hwnd as *mut _);
            unsafe {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
            return Ok("已恢复隐藏窗口".into());
        }
    }

    if !trimmed.is_empty() && Path::new(trimmed).is_file() {
        Command::new(trimmed)
            .spawn()
            .map_err(|e| format!("启动应用失败: {}", e))?;
        return Ok("已唤起应用".into());
    }

    Err("未找到可执行文件路径，无法唤起该后台应用".into())
}

#[derive(Debug, Clone)]
pub struct TerminateOutcome {
    pub closed_count: usize,
    pub denied_count: usize,
    pub used_force: bool,
    pub remaining_pids: Vec<u32>,
    pub cleared_dead_proxy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConflictingHidDriver {
    pub display_name: String,
    pub pids: Vec<u32>,
}

/// Pure matcher mapping a WebHID peripheral driver URL to conflicting local HID-exclusive companion processes.
pub fn match_conflicting_hid_driver_from_raw(
    url: &str,
    raw: &[RawProcEntry],
) -> Option<ConflictingHidDriver> {
    let low_url = url.trim().to_ascii_lowercase();
    let (label, match_fn): (&str, fn(&str) -> bool) = if low_url.contains("mchose.") {
        ("迈从 MCHOSE HUB", |s| s.starts_with("mchose hub"))
    } else if low_url.contains("iqunix.") {
        ("IQUNIX 本地驱动", |s| s.starts_with("iqunix"))
    } else if low_url.contains("atk.pro") || low_url.contains("vxe.com") {
        ("ATK V HUB 本地驱动", |s| s.starts_with("atk hub") || s.starts_with("v hub"))
    } else if low_url.contains("wooting.") {
        ("Wootility 本地驱动", |s| s.starts_with("wootility"))
    } else if low_url.contains("logitech") {
        ("Logitech G HUB", |s| s.starts_with("lghub"))
    } else if low_url.contains("razer.") {
        ("Razer Synapse 雷云", |s| s.starts_with("rzsynapse") || s.starts_with("razer central"))
    } else {
        return None;
    };

    let mut pids: Vec<u32> = raw
        .iter()
        .filter(|e| {
            let stem = stem_of_exe_name(&e.exe_name).to_ascii_lowercase();
            match_fn(&stem)
        })
        .map(|e| e.pid)
        .collect();
    pids.sort_unstable();
    pids.dedup();
    if pids.is_empty() {
        None
    } else {
        Some(ConflictingHidDriver {
            display_name: label.to_string(),
            pids,
        })
    }
}

pub fn detect_conflicting_hid_drivers(url: &str) -> Option<ConflictingHidDriver> {
    let raw = snapshot_raw_processes_with_mode(ProcSampleMode::PathsOnly);
    match_conflicting_hid_driver_from_raw(url, &raw)
}

fn is_pid_still_running(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut code = 0u32;
        let alive = GetExitCodeProcess(h, &mut code).is_ok() && code == STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(h);
        alive
    }
}

fn collect_closable_windows_for_pids(target_pids: &HashSet<u32>) -> (Vec<HWND>, bool) {
    struct CloseWinCtx<'a> {
        targets: &'a HashSet<u32>,
        hwnds: Vec<HWND>,
        any_hung: bool,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut CloseWinCtx<'_>);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || !ctx.targets.contains(&pid) {
            return BOOL(1);
        }
        if IsWindowVisible(hwnd).as_bool() && IsHungAppWindow(hwnd).as_bool() {
            ctx.any_hung = true;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len > 0 && len <= 512 {
            let mut tbuf = vec![0u16; (len + 1) as usize];
            let read = GetWindowTextW(hwnd, &mut tbuf);
            if read > 0 {
                let title = String::from_utf16_lossy(&tbuf[..read as usize]);
                let t = title.trim();
                if t == "Default IME"
                    || t == "MSCTFIME UI"
                    || t == "GDI+ Window"
                    || t.starts_with("GDI+ Window")
                {
                    return BOOL(1);
                }
            }
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let is_tool = (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0;
        if !is_tool || IsWindowVisible(hwnd).as_bool() {
            ctx.hwnds.push(hwnd);
        }
        BOOL(1)
    }

    let mut ctx = CloseWinCtx {
        targets: target_pids,
        hwnds: Vec::new(),
        any_hung: false,
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut CloseWinCtx<'_> as isize));
    }
    (ctx.hwnds, ctx.any_hung)
}

fn is_local_proxy_stem(stem: &str) -> bool {
    matches!(
        stem.to_ascii_lowercase().as_str(),
        "clash-verge" | "clash-verge-mihomo" | "clash" | "mihomo" | "v2rayn" | "sing-box"
    )
}

/// Checks if Windows System Proxy is still pointing to a dead local `127.0.0.1` port after a proxy
/// client was terminated, and automatically turns off `ProxyEnable` so network connectivity never breaks!
pub fn clear_dead_local_system_proxy_if_needed() -> bool {
    if !crate::vpn_ctrl::read_windows_system_proxy_enabled() {
        return false;
    }
    for port in [7897u16, 7890, 10808, 10809] {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        if TcpStream::connect_timeout(&addr, Duration::from_millis(60)).is_ok() {
            return false;
        }
    }
    crate::vpn_ctrl::set_windows_system_proxy(false, 7897).is_ok()
}

/// Safely restarts `explorer.exe` (Windows Desktop Shell & Taskbar) when Windows File Explorer hangs.
pub fn restart_windows_explorer() -> Result<String, String> {
    let raw = snapshot_raw_processes_with_mode(ProcSampleMode::PathsOnly);
    let explorer_pids: HashSet<u32> = raw
        .iter()
        .filter(|e| stem_of_exe_name(&e.exe_name).eq_ignore_ascii_case("explorer"))
        .map(|e| e.pid)
        .collect();

    if !explorer_pids.is_empty() {
        let (hwnds, _) = collect_closable_windows_for_pids(&explorer_pids);
        unsafe {
            for h in hwnds {
                let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        std::thread::sleep(Duration::from_millis(250));
        for &pid in &explorer_pids {
            if is_pid_still_running(pid) {
                unsafe {
                    if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                        let _ = TerminateProcess(h, 0);
                        let _ = CloseHandle(h);
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(320));
    }

    let still_running = snapshot_raw_processes_with_mode(ProcSampleMode::PathsOnly)
        .iter()
        .any(|e| stem_of_exe_name(&e.exe_name).eq_ignore_ascii_case("explorer") && is_pid_still_running(e.pid));
    if !still_running {
        Command::new(r"C:\Windows\explorer.exe")
            .spawn()
            .map_err(|e| format!("重新拉起 explorer.exe 失败: {e}"))?;
    }
    Ok("🔄 已安全重启 Windows 资源管理器".into())
}

/// Graceful-first process group termination:
/// - When `!force`: posts `WM_CLOSE` to target windows (unless hung) and waits up to ~1.2s for clean exit.
/// - If processes ignore `WM_CLOSE`:
///   - When `fallback_force_after_grace == false` (normal `Alt+G` process table click), returns `remaining_pids`
///     without hard-killing so the user can confirm 1-click force-kill without losing unsaved work!
///   - When `fallback_force_after_grace == true` (tray double-right-click quit) or `force == true` or `any_hung`,
///     calls `TerminateProcess` on remaining PIDs and auto-clears dead Windows System Proxy if Clash exited!
pub fn terminate_process_group_ext(
    pids: &[u32],
    force: bool,
    fallback_force_after_grace: bool,
) -> Result<TerminateOutcome, String> {
    if pids.is_empty() {
        return Err("没有可结束的进程".into());
    }
    let my_pid = unsafe { GetCurrentProcessId() };
    let raw = snapshot_raw_processes_with_mode(ProcSampleMode::PathsOnly);
    let by_pid: HashMap<u32, &RawProcEntry> = raw.iter().map(|e| (e.pid, e)).collect();

    // Expand to include any live descendants of the target PIDs
    let mut targets: HashSet<u32> = pids.iter().copied().collect();
    let mut changed = true;
    while changed {
        changed = false;
        for e in &raw {
            if targets.contains(&e.ppid) && targets.insert(e.pid) {
                changed = true;
            }
        }
    }
    targets.retain(|&pid| pid > 4 && pid != my_pid);
    if targets.is_empty() {
        return Err("没有可结束的目标进程".into());
    }

    let mut involves_proxy_client = false;
    let mut handled_service: Option<(&'static str, &'static str)> = None;
    for &pid in &targets {
        if let Some(e) = by_pid.get(&pid) {
            let stem = stem_of_exe_name(&e.exe_name);
            if is_protected_system_stem(&stem) {
                if stem.eq_ignore_ascii_case("explorer") {
                    return Err("为防止桌面黑屏，请点击顶部「重启资源管理器」按钮安全重启".into());
                }
                return Err(format!("已拦截：禁止结束关键系统进程 {}", e.exe_name));
            }
            if is_local_proxy_stem(&stem) {
                involves_proxy_client = true;
            }
            if handled_service.is_none() {
                if let Some(pair) = watchdog_service_for_stem(&stem) {
                    if is_windows_service_running(pair.0) {
                        handled_service = Some(pair);
                    }
                }
            }
        }
    }

    // Guard: watchdog-service apps (e.g. ToDesk -> ToDesk_Service)
    if let Some((svc_name, exe_name)) = handled_service {
        let direct_stop = Command::new("sc.exe")
            .args(["stop", svc_name])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !direct_stop {
            let arg = format!("/c net stop \"{}\" /y & taskkill /F /IM \"{}\"", svc_name, exe_name);
            crate::launcher::launch_target_elevated(r"C:\Windows\System32\cmd.exe", Some(&arg))
                .map_err(|_| {
                    format!(
                        "{} 由系统守护服务 {} 保活，强杀界面会触发自动拉起；请授权管理员停止该服务以彻底退出",
                        exe_name, svc_name
                    )
                })?;
            return Ok(TerminateOutcome {
                closed_count: targets.len(),
                denied_count: 0,
                used_force: true,
                remaining_pids: Vec::new(),
                cleared_dead_proxy: false,
            });
        }
        std::thread::sleep(Duration::from_millis(350));
    }

    let initial_total = targets.len();
    let (closable_hwnds, any_hung) = collect_closable_windows_for_pids(&targets);

    // Step 1: Graceful WM_CLOSE whenever `!force && !any_hung` and target owns windows
    if !force && !any_hung && !closable_hwnds.is_empty() {
        unsafe {
            for h in &closable_hwnds {
                let _ = PostMessageW(*h, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        let max_polls = if fallback_force_after_grace { 9 } else { 12 };
        for _ in 0..max_polls {
            std::thread::sleep(Duration::from_millis(100));
            if targets.iter().all(|&pid| !is_pid_still_running(pid)) {
                break;
            }
        }
    }

    let mut remaining: Vec<u32> = targets
        .iter()
        .copied()
        .filter(|&pid| is_pid_still_running(pid))
        .collect();
    let graceful_closed = initial_total.saturating_sub(remaining.len());

    if remaining.is_empty() {
        let cleared_dead_proxy = if involves_proxy_client {
            clear_dead_local_system_proxy_if_needed()
        } else {
            false
        };
        return Ok(TerminateOutcome {
            closed_count: graceful_closed.max(1),
            denied_count: 0,
            used_force: false,
            remaining_pids: Vec::new(),
            cleared_dead_proxy,
        });
    }

    // If normal Alt+G click (`!force && !fallback_force_after_grace && !any_hung`) had windows that
    // intercepted WM_CLOSE (e.g. unsaved editor dialog or minimize-to-tray), don't hard-kill blindly!
    if !force && !fallback_force_after_grace && !any_hung && !closable_hwnds.is_empty() {
        remaining.sort_unstable();
        return Ok(TerminateOutcome {
            closed_count: graceful_closed,
            denied_count: 0,
            used_force: false,
            remaining_pids: remaining,
            cleared_dead_proxy: false,
        });
    }

    // Step 2: Hard TerminateProcess for `force`, `any_hung`, headless background tasks, or `tray_quit` leftovers
    let mut force_killed = 0usize;
    let mut denied = 0usize;
    for &pid in &remaining {
        unsafe {
            match OpenProcess(PROCESS_TERMINATE, false, pid) {
                Ok(h) => {
                    if TerminateProcess(h, 1).is_ok() {
                        force_killed += 1;
                    } else {
                        denied += 1;
                    }
                    let _ = CloseHandle(h);
                }
                Err(_) => {
                    denied += 1;
                }
            }
        }
    }

    if graceful_closed + force_killed == 0 && denied > 0 {
        return Err("权限不足（目标可能是管理员或反作弊保护进程）".into());
    }

    let cleared_dead_proxy = if involves_proxy_client {
        std::thread::sleep(Duration::from_millis(80));
        clear_dead_local_system_proxy_if_needed()
    } else {
        false
    };

    Ok(TerminateOutcome {
        closed_count: graceful_closed + force_killed,
        denied_count: denied,
        used_force: true,
        remaining_pids: Vec::new(),
        cleared_dead_proxy,
    })
}

/// Backwards-compatible wrapper (graceful `WM_CLOSE` first, then cleans up remaining processes).
pub fn kill_process_group(pids: &[u32]) -> Result<(usize, usize), String> {
    let out = terminate_process_group_ext(pids, false, true)?;
    Ok((out.closed_count, out.denied_count))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub command: String,
    pub exe_path: String,
    pub icon_path: Option<String>,
    /// "hkcu_run" | "hklm_run" | "hklm_run32" | "user_folder" | "common_folder" | "service"
    pub source: String,
    pub source_label: String,
    pub enabled: bool,
    pub requires_admin: bool,
    pub is_deck_self: bool,
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Windows `StartupApproved` binary flag: even first byte (e.g. `0x02`/`0x06`) = enabled,
/// odd first byte (e.g. `0x03`/`0x07`) = disabled. Missing entry defaults to enabled.
pub fn parse_startup_approved_enabled(bytes: &[u8]) -> bool {
    match bytes.first() {
        Some(&b) => (b & 1) == 0,
        None => true,
    }
}

pub fn build_startup_approved_bytes(enabled: bool) -> [u8; 12] {
    let mut out = [0u8; 12];
    if enabled {
        out[0] = 0x02;
    } else {
        out[0] = 0x03;
        // Fill Windows FILETIME (100ns ticks since 1601-01-01) into bytes 4..12 like Task Manager does
        let unix_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let ft = (unix_secs.saturating_add(11_644_473_600)).saturating_mul(10_000_000);
        out[4..12].copy_from_slice(&ft.to_le_bytes());
    }
    out
}

pub fn extract_exe_path_from_command(cmd: &str) -> String {
    let s = cmd.trim();
    if s.is_empty() {
        return String::new();
    }
    if let Some(rest) = s.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return rest[..end].trim().to_string();
        }
    }
    let low = s.to_ascii_lowercase();
    if let Some(pos) = low.find(".exe") {
        return s[..pos + 4].trim().to_string();
    }
    s.split_whitespace().next().unwrap_or("").to_string()
}

fn friendly_startup_display(name: &str, exe_path: &str) -> String {
    let low_name = name.to_ascii_lowercase();
    if low_name.starts_with("googlechromeautolaunch") {
        return "Google Chrome".into();
    }
    if low_name.starts_with("microsoftedgeautolaunch") {
        return "Microsoft Edge".into();
    }
    if low_name == "securityhealth" {
        return "Windows 安全中心".into();
    }
    if low_name == "onedrive" {
        return "Microsoft OneDrive".into();
    }
    if low_name == "immersivedeck" {
        return "ImmersiveDeck 主舱".into();
    }
    if low_name == "ace-tray" {
        return "ACE 反作弊托盘".into();
    }
    if low_name == "todesk_service" {
        return "ToDesk 后台守护服务".into();
    }
    if low_name == "sunloginservice" {
        return "向日葵后台守护服务".into();
    }
    let stem = Path::new(exe_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    friendly_app_name(stem)
        .map(|s| s.to_string())
        .unwrap_or_else(|| name.to_string())
}

fn read_approved_map(root: HKEY, subkey: &str) -> HashMap<String, bool> {
    let mut map = HashMap::new();
    let sub_w = wide_z(subkey);
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(sub_w.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return map;
        }
        let mut idx = 0u32;
        loop {
            let mut name_buf = vec![0u16; 512];
            let mut name_len = name_buf.len() as u32;
            let mut val_type = 0u32;
            let mut data_buf = vec![0u8; 64];
            let mut data_len = data_buf.len() as u32;
            let res = RegEnumValueW(
                hkey,
                idx,
                PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                Some(&mut val_type),
                Some(data_buf.as_mut_ptr()),
                Some(&mut data_len),
            );
            if res == ERROR_NO_MORE_ITEMS {
                break;
            }
            idx += 1;
            if res.is_ok() && name_len > 0 && val_type == REG_BINARY.0 && data_len > 0 {
                let key_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                let enabled = parse_startup_approved_enabled(&data_buf[..data_len as usize]);
                map.insert(key_name.to_ascii_lowercase(), enabled);
            }
        }
        let _ = RegCloseKey(hkey);
    }
    map
}

fn read_run_key_entries(
    root: HKEY,
    run_subkey: &str,
    approved_subkey: &str,
    source: &str,
    source_label: &str,
    requires_admin: bool,
    icon_cache_dir: &Path,
    out: &mut Vec<StartupEntry>,
) {
    let approved = read_approved_map(root, approved_subkey);
    let sub_w = wide_z(run_subkey);
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(sub_w.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return;
        }
        let mut idx = 0u32;
        loop {
            let mut name_buf = vec![0u16; 512];
            let mut name_len = name_buf.len() as u32;
            let mut val_type = 0u32;
            let mut data_buf = vec![0u8; 2048];
            let mut data_len = data_buf.len() as u32;
            let res = RegEnumValueW(
                hkey,
                idx,
                PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                Some(&mut val_type),
                Some(data_buf.as_mut_ptr()),
                Some(&mut data_len),
            );
            if res == ERROR_NO_MORE_ITEMS {
                break;
            }
            idx += 1;
            if res.is_ok()
                && name_len > 0
                && (val_type == REG_SZ.0 || val_type == REG_EXPAND_SZ.0)
                && data_len >= 2
            {
                let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                let u16_slice: Vec<u16> = data_buf[..data_len as usize]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .take_while(|&w| w != 0)
                    .collect();
                let command = String::from_utf16_lossy(&u16_slice).trim().to_string();
                if command.is_empty() {
                    continue;
                }
                let exe_path = extract_exe_path_from_command(&command);
                let enabled = approved
                    .get(&name.to_ascii_lowercase())
                    .copied()
                    .unwrap_or(true);
                let display_name = friendly_startup_display(&name, &exe_path);
                let safe: String = name
                    .to_ascii_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                    .collect();
                let icon_path = if !exe_path.is_empty() && Path::new(&exe_path).is_file() {
                    let out_png = icon_cache_dir.join(format!("start_{}.png", safe));
                    if out_png.is_file() {
                        Some(out_png.to_string_lossy().to_string())
                    } else {
                        extract_file_icon_png(Path::new(&exe_path), &out_png)
                            .map(|p| p.to_string_lossy().to_string())
                    }
                } else {
                    None
                };
                let is_deck_self = name.eq_ignore_ascii_case("ImmersiveDeck");
                out.push(StartupEntry {
                    id: format!("{}:{}", source, name),
                    name,
                    display_name,
                    command,
                    exe_path,
                    icon_path,
                    source: source.into(),
                    source_label: source_label.into(),
                    enabled,
                    requires_admin,
                    is_deck_self,
                });
            }
        }
        let _ = RegCloseKey(hkey);
    }
}

fn read_startup_folder_entries(
    dir: &Path,
    approved_root: HKEY,
    approved_subkey: &str,
    source: &str,
    source_label: &str,
    requires_admin: bool,
    out: &mut Vec<StartupEntry>,
) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let approved = read_approved_map(approved_root, approved_subkey);
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if fname.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        let enabled = approved
            .get(&fname.to_ascii_lowercase())
            .copied()
            .unwrap_or(true);
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(fname)
            .to_string();
        let full = path.to_string_lossy().to_string();
        out.push(StartupEntry {
            id: format!("{}:{}", source, fname),
            name: fname.to_string(),
            display_name: stem,
            command: full.clone(),
            exe_path: full,
            icon_path: None,
            source: source.into(),
            source_label: source_label.into(),
            enabled,
            requires_admin,
            is_deck_self: false,
        });
    }
}

fn read_curated_service_startup_entries(icon_cache_dir: &Path, out: &mut Vec<StartupEntry>) {
    let services = [
        ("ToDesk_Service", "ToDesk 后台守护服务"),
        ("SunloginService", "向日葵后台守护服务"),
        ("AnyDesk", "AnyDesk 后台服务"),
        ("TeamViewer", "TeamViewer 后台服务"),
    ];
    for (svc, label) in services {
        let Ok(res) = Command::new("sc.exe")
            .args(["qc", svc])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        else {
            continue;
        };
        if !res.status.success() {
            continue;
        }
        let txt = String::from_utf8_lossy(&res.stdout);
        let enabled = txt.contains("AUTO_START");
        let bin_line = txt
            .lines()
            .find(|l| l.contains("BINARY_PATH_NAME"))
            .and_then(|l| l.split_once(':'))
            .map(|(_, r)| r.trim().to_string())
            .unwrap_or_default();
        let exe_path = extract_exe_path_from_command(&bin_line);
        let icon_path = if !exe_path.is_empty() && Path::new(&exe_path).is_file() {
            let out_png = icon_cache_dir.join(format!("start_svc_{}.png", svc.to_ascii_lowercase()));
            if out_png.is_file() {
                Some(out_png.to_string_lossy().to_string())
            } else {
                extract_file_icon_png(Path::new(&exe_path), &out_png)
                    .map(|p| p.to_string_lossy().to_string())
            }
        } else {
            None
        };
        out.push(StartupEntry {
            id: format!("service:{}", svc),
            name: svc.into(),
            display_name: label.into(),
            command: bin_line,
            exe_path,
            icon_path,
            source: "service".into(),
            source_label: "后台服务".into(),
            enabled,
            requires_admin: true,
            is_deck_self: false,
        });
    }
}

pub fn list_startup_entries(icon_cache_dir: &Path) -> Vec<StartupEntry> {
    let mut out = Vec::new();
    read_run_key_entries(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        "hkcu_run",
        "当前用户",
        false,
        icon_cache_dir,
        &mut out,
    );
    read_run_key_entries(
        HKEY_LOCAL_MACHINE,
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        "hklm_run",
        "本机系统",
        true,
        icon_cache_dir,
        &mut out,
    );
    read_run_key_entries(
        HKEY_LOCAL_MACHINE,
        r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
        "hklm_run32",
        "系统 32 位",
        true,
        icon_cache_dir,
        &mut out,
    );
    if let Ok(appdata) = std::env::var("APPDATA") {
        let user_dir = Path::new(&appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        read_startup_folder_entries(
            &user_dir,
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
            "user_folder",
            "启动文件夹",
            false,
            &mut out,
        );
    }
    if let Ok(progdata) = std::env::var("ProgramData") {
        let common_dir = Path::new(&progdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        read_startup_folder_entries(
            &common_dir,
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
            "common_folder",
            "公共启动夹",
            true,
            &mut out,
        );
    }
    read_curated_service_startup_entries(icon_cache_dir, &mut out);

    out.sort_by(|a, b| {
        b.enabled
            .cmp(&a.enabled)
            .then_with(|| a.display_name.to_ascii_lowercase().cmp(&b.display_name.to_ascii_lowercase()))
    });
    out
}

fn write_startup_approved_reg(root: HKEY, subkey: &str, name: &str, data: &[u8; 12]) -> Result<(), String> {
    let sub_w = wide_z(subkey);
    let name_w = wide_z(name);
    unsafe {
        let mut hkey = HKEY::default();
        RegCreateKeyExW(
            root,
            PCWSTR(sub_w.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
        .ok()
        .map_err(|e| format!("无法打开注册表项: {}", e))?;
        let res = RegSetValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            0,
            REG_VALUE_TYPE(REG_BINARY.0),
            Some(data),
        )
        .ok()
        .map_err(|e| format!("写入启动项状态失败: {}", e));
        let _ = RegCloseKey(hkey);
        res
    }
}

/// Toggles a Windows startup entry cleanly via native `StartupApproved` (100% synced with
/// Windows Task Manager & Settings, fully reversible) or `sc config` for remote watchdog services.
pub fn set_startup_entry_enabled(source: &str, name: &str, enabled: bool) -> Result<String, String> {
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err("启动项名称为空".into());
    }
    if source == "service" {
        let allowed = ["ToDesk_Service", "SunloginService", "AnyDesk", "TeamViewer"];
        if !allowed.iter().any(|&a| a.eq_ignore_ascii_case(clean_name)) {
            return Err("不支持修改该系统服务".into());
        }
        let start_mode = if enabled { "auto" } else { "demand" };
        let direct = Command::new("sc.exe")
            .args(["config", clean_name, "start=", start_mode])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !direct {
            let arg = format!("/c sc config \"{}\" start= {}", clean_name, start_mode);
            crate::launcher::launch_target_elevated(r"C:\Windows\System32\cmd.exe", Some(&arg))
                .map_err(|_| "需要管理员授权才能修改后台服务的开机自启状态".to_string())?;
        }
        return Ok(if enabled {
            format!("已开启「{}」开机自启", clean_name)
        } else {
            format!("已禁用「{}」开机自启（改为手动启动）", clean_name)
        });
    }

    let bytes = build_startup_approved_bytes(enabled);
    let (root, subkey, reg_cli_path) = match source {
        "hkcu_run" => (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        "user_folder" => (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
        ),
        "hklm_run" => (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
            r"HKLM\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        "hklm_run32" => (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
            r"HKLM\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
        ),
        "common_folder" => (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
            r"HKLM\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
        ),
        _ => return Err("未知的启动项来源".into()),
    };

    if write_startup_approved_reg(root, subkey, clean_name, &bytes).is_err() {
        let hex: String = bytes.iter().map(|b| format!("{:02X}", b)).collect();
        let safe_val = clean_name.replace('"', "");
        let arg = format!(
            "add \"{}\" /v \"{}\" /t REG_BINARY /d {} /f",
            reg_cli_path, safe_val, hex
        );
        crate::launcher::launch_target_elevated(r"C:\Windows\System32\reg.exe", Some(&arg))
            .map_err(|_| "修改本机系统启动项需要管理员权限".to_string())?;
    }

    Ok(if enabled {
        format!("✅ 已启用「{}」开机自启", clean_name)
    } else {
        format!("⏸ 已禁用「{}」开机自启", clean_name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(pid: u32, ppid: u32, exe_name: &str, exe_path: &str, mem_mb: f32) -> RawProcEntry {
        RawProcEntry {
            pid,
            ppid,
            exe_name: exe_name.into(),
            exe_path: exe_path.into(),
            mem_mb,
            cpu_pct: 1.0,
        }
    }

    #[test]
    fn groups_qqmusic_embedded_wechatappex_under_qqmusic_not_wechat() {
        let raw = vec![
            mk(100, 1, "explorer.exe", r"C:\Windows\explorer.exe", 80.0),
            mk(612, 100, "QQMusic.exe", r"C:\Program Files\Tencent\QQMusic\QQMusic.exe", 220.0),
            mk(48768, 612, "WeChatAppEx.exe", r"C:\AppData\QQMusic\wmpf\WeChatAppEx.exe", 90.0),
            mk(44136, 48768, "WeChatAppEx.exe", r"C:\AppData\QQMusic\wmpf\WeChatAppEx.exe", 45.0),
        ];
        let mut vis = HashMap::new();
        vis.insert(612, "QQ音乐".into());
        let (groups, trays) = build_process_groups_from_raw(
            &raw,
            &vis,
            &HashSet::new(),
            &HashMap::new(),
            None,
        );

        let qqm = groups.iter().find(|g| g.group_id == "qqmusic").expect("qqmusic group");
        assert_eq!(qqm.display_name, "QQ 音乐");
        assert_eq!(qqm.process_count, 3);
        assert!((qqm.total_mem_mb - 355.0).abs() < 0.2);
        // Must NOT create a fake WeChat tray resident!
        assert!(trays.is_empty(), "QQMusic WMPF must not appear as tray WeChat: {:?}", trays);
    }

    #[test]
    fn detects_hidden_wechat_as_single_tray_resident_and_excludes_visible_apps() {
        let raw = vec![
            mk(100, 1, "explorer.exe", r"C:\Windows\explorer.exe", 80.0),
            mk(21952, 100, "Weixin.exe", r"C:\Program Files\Tencent\Weixin\Weixin.exe", 180.0),
            mk(22000, 21952, "WeChatAppEx.exe", r"C:\Program Files\Tencent\Weixin\WeChatAppEx.exe", 120.0),
            mk(7688, 100, "clash-verge.exe", r"C:\Program Files\Clash Verge\clash-verge.exe", 65.0),
            mk(8000, 100, "msedge.exe", r"C:\Program Files\Microsoft\Edge\msedge.exe", 400.0),
        ];
        let mut vis = HashMap::new();
        vis.insert(8000, "Bilibili - Edge".into());
        let mut hidden = HashMap::new();
        hidden.insert(21952, (531340isize, "Weixin".into()));

        let (groups, trays) = build_process_groups_from_raw(
            &raw,
            &vis,
            &HashSet::new(),
            &hidden,
            None,
        );

        assert_eq!(trays.len(), 2);
        let wx = trays.iter().find(|t| t.process_stem == "Weixin").expect("Weixin tray");
        assert_eq!(wx.display_name, "微信");
        assert_eq!(wx.pids.len(), 2);
        assert_eq!(wx.hidden_hwnd, Some(531340));
        assert!(trays.iter().any(|t| t.display_name == "Clash Verge"));
        assert!(!trays.iter().any(|t| t.process_stem == "msedge"));

        let wx_grp = groups.iter().find(|g| g.group_id == "weixin").unwrap();
        assert_eq!(wx_grp.category, "tray");
        assert!(wx_grp.can_kill);
    }

    #[test]
    fn protects_critical_system_processes_from_killing() {
        assert!(is_protected_system_stem("csrss"));
        assert!(is_protected_system_stem("lsass"));
        assert!(is_protected_system_stem("dwm"));
        assert!(is_protected_system_stem("ImmersiveDeck"));
        assert!(is_protected_system_stem("explorer"));
        assert!(!is_protected_system_stem("Weixin"));
        assert!(!is_protected_system_stem("MCHOSE HUB"));
    }

    #[test]
    fn private_memory_counters_ex2_layout_and_live_query_work() {
        #[cfg(target_pointer_width = "64")]
        assert_eq!(std::mem::size_of::<ProcessMemoryCountersEx2>(), 96);
        let self_mb = query_pid_private_mem_mb(std::process::id());
        assert!(
            self_mb > 0.2 && self_mb < 8192.0,
            "expected realistic private working set MB for test runner, got {}",
            self_mb
        );
        // Verify non-blocking GPU telemetry (nvml.dll fast path < 5ms)
        let t0 = Instant::now();
        let _gpu = sample_nvidia_gpu_cached();
        assert!(
            t0.elapsed() < Duration::from_millis(80),
            "sample_nvidia_gpu_cached must never block snapshot thread, took {:?}",
            t0.elapsed()
        );
    }

    #[test]
    fn detects_conflicting_local_hid_drivers_for_matching_webhid_domain() {
        let raw = vec![
            mk(100, 1, "explorer.exe", r"C:\Windows\explorer.exe", 80.0),
            mk(16700, 100, "MCHOSE HUB.exe", r"C:\Program Files\MCHOSE HUB\MCHOSE HUB.exe", 90.0),
            mk(21052, 100, "MCHOSE HUB Agent.exe", r"C:\Program Files\MCHOSE HUB\MCHOSE HUB Agent.exe", 15.0),
        ];
        let hit = match_conflicting_hid_driver_from_raw("https://hub.mchose.com.cn", &raw)
            .expect("should detect running MCHOSE HUB");
        assert_eq!(hit.display_name, "迈从 MCHOSE HUB");
        assert_eq!(hit.pids, vec![16700, 21052]);

        assert!(
            match_conflicting_hid_driver_from_raw("https://ev.iqunix.com", &raw).is_none(),
            "IQUNIX WebHID must not warn about MCHOSE HUB"
        );
    }

    #[test]
    fn coalesces_mchose_hub_helper_siblings_into_single_group() {
        let raw = vec![
            mk(100, 1, "explorer.exe", r"C:\Windows\explorer.exe", 80.0),
            mk(16700, 100, "MCHOSE HUB.exe", r"C:\Program Files\MCHOSE HUB\MCHOSE HUB.exe", 90.0),
            mk(21052, 100, "MCHOSE HUB Agent.exe", r"C:\Program Files\MCHOSE HUB\MCHOSE HUB Agent.exe", 15.0),
            mk(17516, 100, "MCHOSE HUB Watcher.exe", r"C:\Program Files\MCHOSE HUB\MCHOSE HUB Watcher.exe", 10.0),
        ];
        let (groups, trays) = build_process_groups_from_raw(
            &raw,
            &HashMap::new(),
            &HashSet::new(),
            &HashMap::new(),
            None,
        );
        let m = groups.iter().find(|g| g.group_id == "mchose hub").expect("mchose group");
        assert_eq!(m.process_count, 3);
        assert_eq!(trays.len(), 1);
        assert_eq!(trays[0].display_name, "迈从 MCHOSE HUB");
    }

    #[test]
    fn maps_todesk_and_remote_apps_to_their_watchdog_services() {
        assert_eq!(
            watchdog_service_for_stem("ToDesk"),
            Some(("ToDesk_Service", "ToDesk.exe"))
        );
        assert_eq!(
            watchdog_service_for_stem("SunloginClient"),
            Some(("SunloginService", "SunloginClient.exe"))
        );
        assert_eq!(watchdog_service_for_stem("Weixin"), None);
    }

    #[test]
    fn startup_approved_binary_flags_and_command_exe_parsing_match_windows_spec() {
        assert!(parse_startup_approved_enabled(&[]));
        assert!(parse_startup_approved_enabled(&build_startup_approved_bytes(true)));
        assert!(!parse_startup_approved_enabled(&build_startup_approved_bytes(false)));
        assert!(parse_startup_approved_enabled(&[0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(!parse_startup_approved_enabled(&[0x03, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]));

        assert_eq!(
            extract_exe_path_from_command(r#""C:\Program Files\MCHOSE HUB\MCHOSE HUB Watcher.exe" --silent"#),
            r"C:\Program Files\MCHOSE HUB\MCHOSE HUB Watcher.exe"
        );
        assert_eq!(
            extract_exe_path_from_command(r"C:\G-Menu\G-Menu.exe --openAsHidden"),
            r"C:\G-Menu\G-Menu.exe"
        );
    }
}
