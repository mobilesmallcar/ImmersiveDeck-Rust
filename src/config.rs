use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeckStyle {
    CoverFlow,
    Arc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScrollMode {
    Loop,
    Bounded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Game,
    Web,
    VideoHub,
    App,
}

fn default_true() -> bool {
    true
}

fn default_active_mode() -> String {
    "all".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeProfile {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub allow_builtin_web: bool,
    /// Empty list (in "all" mode) allows every process; otherwise case-insensitive substring/stem match.
    pub whitelist_processes: Vec<String>,
    /// Independent per-mode wallpaper (optional; None = fall back to desktop/global wallpaper).
    #[serde(default)]
    pub wallpaper_path: Option<String>,
    #[serde(default)]
    pub wallpaper_kind: String, // "" | "video" | "image" | "web" | "scene"
    #[serde(default)]
    pub wallpaper_preview_path: Option<String>,
    /// Optional audio output device query/name to auto-switch on enter (e.g. "耳机", "花再").
    #[serde(default)]
    pub audio_device_query: Option<String>,
    /// Optional DisplayStylePreset id to auto-apply via DDC/CI (0 black screen).
    #[serde(default)]
    pub display_style_id: Option<String>,
    /// Optional target resolution/refresh rate (skipped automatically if already active -> 0 black screen!).
    #[serde(default)]
    pub display_width: Option<u32>,
    #[serde(default)]
    pub display_height: Option<u32>,
    #[serde(default)]
    pub display_hz: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopSpace {
    pub id: String,
    pub name: String,
    pub icon: String,
    #[serde(default = "default_active_mode")]
    pub mode_id: String,
    #[serde(default)]
    pub wallpaper_path: Option<String>,
    #[serde(default)]
    pub wallpaper_kind: String, // "" | "video" | "image" | "web" | "scene"
    #[serde(default)]
    pub wallpaper_preview_path: Option<String>,
}

pub fn default_active_desktop_id() -> String {
    "desktop-1".to_string()
}

pub fn default_desktop_spaces() -> Vec<DesktopSpace> {
    vec![
        DesktopSpace {
            id: "desktop-1".into(),
            name: "主桌面".into(),
            icon: "🖥️".into(),
            mode_id: "all".into(),
            wallpaper_path: None,
            wallpaper_kind: String::new(),
            wallpaper_preview_path: None,
        },
        DesktopSpace {
            id: "desktop-2".into(),
            name: "游戏桌面".into(),
            icon: "🎮".into(),
            mode_id: "gaming".into(),
            wallpaper_path: None,
            wallpaper_kind: String::new(),
            wallpaper_preview_path: None,
        },
        DesktopSpace {
            id: "desktop-3".into(),
            name: "观影桌面".into(),
            icon: "🎬".into(),
            mode_id: "cinema".into(),
            wallpaper_path: None,
            wallpaper_kind: String::new(),
            wallpaper_preview_path: None,
        },
    ]
}

/// Resolves the active wallpaper in priority order:
/// 1. Active DesktopSpace independent wallpaper
/// 2. Active ModeProfile independent wallpaper
/// 3. Global wallpaper fallback
pub fn resolve_effective_wallpaper(settings: &AppSettings) -> Option<(String, String)> {
    if let Some(d) = settings
        .desktop_spaces
        .iter()
        .find(|d| d.id == settings.active_desktop_id)
    {
        if let Some(ref p) = d.wallpaper_path {
            if !p.trim().is_empty() {
                return Some((p.clone(), d.wallpaper_kind.clone()));
            }
        }
    }
    if let Some(m) = settings
        .mode_profiles
        .iter()
        .find(|m| m.id == settings.active_mode)
    {
        if let Some(ref p) = m.wallpaper_path {
            if !p.trim().is_empty() {
                return Some((p.clone(), m.wallpaper_kind.clone()));
            }
        }
    }
    if let Some(ref p) = settings.global_wallpaper_path {
        if !p.trim().is_empty() {
            return Some((p.clone(), settings.global_wallpaper_kind.clone()));
        }
    }
    None
}

pub fn default_mode_profiles() -> Vec<ModeProfile> {
    vec![
        ModeProfile {
            id: "all".into(),
            name: "全部模式".into(),
            icon: "🌐".into(),
            allow_builtin_web: true,
            whitelist_processes: vec![],
            wallpaper_path: None,
            wallpaper_kind: String::new(),
            wallpaper_preview_path: None,
            audio_device_query: None,
            display_style_id: None,
            display_width: None,
            display_height: None,
            display_hz: None,
        },
        ModeProfile {
            id: "cinema".into(),
            name: "观影模式".into(),
            icon: "🎬".into(),
            allow_builtin_web: true,
            whitelist_processes: vec![
                "qqmusic".into(),
                "potplayer".into(),
                "potplayermini64".into(),
                "mpv".into(),
                "vlc".into(),
                "qqlive".into(),
                "qyclient".into(),
                "bilibili".into(),
                "cloudmusic".into(),
                "spotify".into(),
            ],
            wallpaper_path: None,
            wallpaper_kind: String::new(),
            wallpaper_preview_path: None,
            audio_device_query: None,
            display_style_id: None,
            display_width: None,
            display_height: None,
            display_hz: None,
        },
        ModeProfile {
            id: "gaming".into(),
            name: "游戏模式".into(),
            icon: "🎮".into(),
            allow_builtin_web: false,
            whitelist_processes: vec![
                "league of legends".into(),
                "leagueclient".into(),
                "leagueclientux".into(),
                "valorant".into(),
                "valorant-win64-shipping".into(),
                "deltaforce".into(),
                "wegame".into(),
                "steam".into(),
                "kook".into(),
                "discord".into(),
                "qq".into(),
                "wechat".into(),
                "weixin".into(),
                "clash verge".into(),
                "qqmusic".into(),
            ],
            wallpaper_path: None,
            wallpaper_kind: String::new(),
            wallpaper_preview_path: None,
            audio_device_query: None,
            display_style_id: None,
            display_width: None,
            display_height: None,
            display_hz: None,
        },
        ModeProfile {
            id: "work".into(),
            name: "办公模式".into(),
            icon: "💼".into(),
            allow_builtin_web: true,
            whitelist_processes: vec![
                "antigravity".into(),
                "code".into(),
                "explorer".into(),
                "wechat".into(),
                "weixin".into(),
                "qq".into(),
                "dingtalk".into(),
                "feishu".into(),
                "winword".into(),
                "excel".into(),
                "powerpnt".into(),
                "wps".into(),
                "windowsterminal".into(),
                "chrome".into(),
                "msedge".into(),
                "clash verge".into(),
            ],
            wallpaper_path: None,
            wallpaper_kind: String::new(),
            wallpaper_preview_path: None,
            audio_device_query: None,
            display_style_id: None,
            display_width: None,
            display_height: None,
            display_hz: None,
        },
    ]
}

/// Checks whether a window/process is included by the currently active Workspace Mode.
pub fn is_allowed_in_mode(
    active_mode: &str,
    profiles: &[ModeProfile],
    process_name: &str,
    is_builtin_web: bool,
) -> bool {
    if active_mode == "all" {
        return true;
    }
    let Some(prof) = profiles.iter().find(|p| p.id == active_mode) else {
        return true;
    };
    if is_builtin_web {
        return prof.allow_builtin_web;
    }
    let lp = process_name.trim().to_ascii_lowercase();
    let stem = lp.strip_suffix(".exe").unwrap_or(&lp);
    prof.whitelist_processes.iter().any(|w| {
        let lw = w.trim().to_ascii_lowercase();
        let wstem = lw.strip_suffix(".exe").unwrap_or(&lw);
        !wstem.is_empty() && (stem == wstem || stem.contains(wstem))
    })
}

/// Writes `%LOCALAPPDATA%\ImmersiveDeck\active_mode_filter.json` so companion tools
/// can inspect the active Workspace Mode and whitelist.
pub fn sync_active_mode_filter(data_dir: &Path, cfg: &AppConfig) {
    let active = cfg.settings.active_mode.as_str();
    let prof = cfg
        .settings
        .mode_profiles
        .iter()
        .find(|p| p.id == active);
    let payload = serde_json::json!({
        "mode": active,
        "allow_builtin_web": prof.map(|p| p.allow_builtin_web).unwrap_or(true),
        "whitelist_processes": prof.map(|p| p.whitelist_processes.clone()).unwrap_or_default(),
    });
    if let Ok(json_str) = serde_json::to_string_pretty(&payload) {
        let out = data_dir.join("active_mode_filter.json");
        let tmp = data_dir.join("active_mode_filter.json.tmp");
        if fs::write(&tmp, json_str).is_ok() {
            let _ = fs::rename(&tmp, &out);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TodoItem {
    pub id: String,
    pub text: String,
    pub done: bool,
    pub created_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptTool {
    pub id: String,
    pub name: String,
    pub description: String,
    pub command_ps: String,
}

fn default_tts_voice() -> String {
    "zh-CN-YunyangNeural".to_string()
}

fn default_voice_pack() -> String {
    "cyberus_tactical".to_string()
}

fn default_assistant_name() -> String {
    "赛博斯".to_string()
}

fn default_user_title() -> String {
    "主人".to_string()
}

fn default_wake_aliases() -> Vec<String> {
    vec![
        "赛博斯".into(),
        "塞维斯".into(),
        "赛维斯".into(),
        "贾维斯".into(),
        "cyberus".into(),
    ]
}

fn default_hud_offset_x() -> i32 {
    24
}

fn default_hud_offset_y() -> i32 {
    68
}

fn default_orb_offset_x() -> i32 {
    24
}

fn default_orb_offset_y() -> i32 {
    124
}

fn default_voice_style() -> String {
    "prism".to_string()
}

fn default_voice_accent() -> String {
    "cyan".to_string()
}

fn default_voice_scale_pct() -> i32 {
    100
}

fn default_voice_font_px() -> i32 {
    15
}

fn default_hud_font_px() -> i32 {
    11
}

pub fn default_ai_hotwords() -> Vec<String> {
    [
        "Antigravity", "反重力", "DeepSeek", "OpenCode", "Claude", "Claude Code",
        "Gemini", "GPT", "MCP", "Skill", "Agent", "Subagent", "Prompt", "Token",
        "RAG", "LLM", "Workflow", "Harness", "Context", "Embedding", "Fine-tune",
        "LoRA", "vLLM", "Ollama", "ComfyUI", "Cursor", "ZCode", "GitHub", "Docker",
        "PowerShell", "CMD", "Rust", "Python", "TypeScript", "WebView2", "CUDA",
        "API", "JSON", "WeGame", "Clash Verge", "QQ音乐",
        "无畏契约", "VALORANT", "英雄联盟", "LOL", "捷风", "雷兹", "猎枭", "幽影",
        "狂徒", "幻影", "冥驹", "大乱斗", "云顶之弈", "VCT", "EDG", "LPL",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

fn default_tts_provider() -> String {
    "edge".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiCopilotSettings {
    pub api_base_url: String,
    pub model: String,
    pub tts_enabled: bool,
    pub voice_hotkey: String,
    #[serde(default = "default_tts_voice")]
    pub tts_voice: String,
    #[serde(default = "default_tts_provider")]
    pub tts_provider: String, // "edge" | "siliconflow" | "fish"
    #[serde(default)]
    pub tts_model: String,
    #[serde(default)]
    pub tts_custom_voices: std::collections::HashMap<String, String>,
    #[serde(default = "default_voice_pack")]
    pub active_voice_pack: String,
    #[serde(default)]
    pub disabled_voice_packs: Vec<String>,
    #[serde(default)]
    pub task_voice_routing: std::collections::HashMap<String, String>,
    #[serde(default = "default_true")]
    pub always_listen_enabled: bool,
    #[serde(default = "default_true")]
    pub auto_pause_listen_in_game: bool,
    #[serde(default = "default_true")]
    pub mute_tts_in_game: bool,
    #[serde(default = "default_assistant_name")]
    pub assistant_name: String,
    #[serde(default = "default_user_title")]
    pub user_title: String,
    #[serde(default = "default_wake_aliases")]
    pub wake_aliases: Vec<String>,
    #[serde(default = "default_ai_hotwords")]
    pub hotwords: Vec<String>,
}

impl Default for AiCopilotSettings {
    fn default() -> Self {
        Self {
            api_base_url: "https://opencode.ai/zen/go/v1".to_string(),
            model: "deepseek-v4.1-flash".to_string(),
            tts_enabled: true,
            voice_hotkey: "Alt+S".to_string(),
            tts_voice: default_tts_voice(),
            tts_provider: default_tts_provider(),
            tts_model: String::new(),
            tts_custom_voices: std::collections::HashMap::new(),
            active_voice_pack: default_voice_pack(),
            disabled_voice_packs: Vec::new(),
            task_voice_routing: std::collections::HashMap::new(),
            always_listen_enabled: true,
            auto_pause_listen_in_game: true,
            mute_tts_in_game: true,
            assistant_name: default_assistant_name(),
            user_title: default_user_title(),
            wake_aliases: default_wake_aliases(),
            hotwords: default_ai_hotwords(),
        }
    }
}

pub fn default_script_tools() -> Vec<ScriptTool> {
    vec![
        ScriptTool {
            id: "script-net-ping".into(),
            name: "测试网络与代理延迟".into(),
            description: "快速检测本机到常用 DNS 的网络连通性与延迟".into(),
            command_ps: "Test-Connection -ComputerName 223.5.5.5 -Count 2 | Select-Object Address, ResponseTime | Format-Table -AutoSize | Out-String".into(),
        },
        ScriptTool {
            id: "script-clean-temp".into(),
            name: "快速清理临时缓存".into(),
            description: "安全清理当前用户 Temp 目录中的过期临时文件".into(),
            command_ps: "$before=(Get-ChildItem $env:TEMP -Recurse -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum; Get-ChildItem $env:TEMP -Force -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue; $after=(Get-ChildItem $env:TEMP -Recurse -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum; $freed=[math]::Max(0,[math]::Round(($before-$after)/1MB,1)); \"已清理临时缓存约 $freed MB\"".into(),
        },
        ScriptTool {
            id: "script-disk-space".into(),
            name: "查看 C/D 盘剩余空间".into(),
            description: "立即汇报本机各磁盘的剩余空间与总容量".into(),
            command_ps: "Get-PSDrive -PSProvider FileSystem | Where-Object { $_.Used -ne $null } | ForEach-Object { \"$($_.Name)盘 剩余 $([math]::Round($_.Free/1GB,1)) GB / 总计 $([math]::Round(($_.Used+$_.Free)/1GB,1)) GB\" } | Out-String".into(),
        },
    ]
}

/// Ensures the "AI 领域" category and detected AI/terminal tools exist for both new and upgraded configs.
pub fn ensure_ai_domain_defaults(cfg: &mut AppConfig) -> bool {
    let mut changed = false;
    if !cfg.categories.iter().any(|c| c.id == "ai") {
        cfg.categories.push(Category {
            id: "ai".into(),
            name: "AI 领域".into(),
            order: 3,
        });
        changed = true;
    }
    if cfg.script_tools.is_empty() {
        cfg.script_tools = default_script_tools();
        changed = true;
    }
    let has_target = |cfg: &AppConfig, needle: &str| {
        let low = needle.to_ascii_lowercase();
        cfg.items
            .iter()
            .any(|i| i.target.to_ascii_lowercase().contains(&low) || i.id == needle)
    };
    let mut zcode_candidates = vec![PathBuf::from(r"C:\Program Files\ZCode\ZCode.exe")];
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        zcode_candidates.insert(0, PathBuf::from(la).join("Programs").join("ZCode").join("ZCode.exe"));
    }
    for p in zcode_candidates {
        if p.is_file() && !has_target(cfg, "zcode.exe") {
            cfg.items.push(DeckItem {
                id: "ai-zcode".into(),
                kind: ItemKind::App,
                title: "ZCode".into(),
                subtitle: "AI 编程工作台 · 一键直达".into(),
                category_id: "ai".into(),
                target: p.to_string_lossy().to_string(),
                launch_args: None,
                cover_path: None,
                bg_media_path: None,
                icon_path: None,
                accent_color: "#22d3ee".into(),
                brand_key: None,
                hidden: false,
                pinned: false,
                last_used_at: None,
                last_url: None,
            });
            changed = true;
            break;
        }
    }
    if !has_target(cfg, "powershell.exe") {
        cfg.items.push(DeckItem {
            id: "ai-powershell".into(),
            kind: ItemKind::App,
            title: "PowerShell 终端".into(),
            subtitle: "系统脚本与开发命令行 · 极速启动".into(),
            category_id: "ai".into(),
            target: r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe".into(),
            launch_args: None,
            cover_path: None,
            bg_media_path: None,
            icon_path: None,
            accent_color: "#3b82f6".into(),
            brand_key: None,
            hidden: false,
            pinned: false,
            last_used_at: None,
            last_url: None,
        });
        changed = true;
    }
    if !has_target(cfg, "cmd.exe") {
        cfg.items.push(DeckItem {
            id: "ai-cmd".into(),
            kind: ItemKind::App,
            title: "CMD 命令提示符".into(),
            subtitle: "Windows 经典命令行终端".into(),
            category_id: "ai".into(),
            target: r"C:\Windows\System32\cmd.exe".into(),
            launch_args: None,
            cover_path: None,
            bg_media_path: None,
            icon_path: None,
            accent_color: "#10b981".into(),
            brand_key: None,
            hidden: false,
            pinned: false,
            last_used_at: None,
            last_url: None,
        });
        changed = true;
    }
    changed
}

fn default_music_stage_mode() -> String {
    "center".to_string()
}

fn default_ui_scale() -> String {
    "auto".to_string()
}

fn default_top_hud_theme() -> String {
    "auto".to_string()
}

fn default_orb_corner() -> String {
    "bottom_right".to_string()
}

fn default_clock_style() -> String {
    "blend".to_string()
}

fn default_wp_side_cards_mode() -> String {
    "running".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    pub hotkey: String,
    pub deck_style: DeckStyle,
    pub scroll_mode: ScrollMode,
    pub auto_start: bool,
    pub suppress_hotkey_in_fullscreen_game: bool,
    pub suspend_web_on_hide: bool,
    #[serde(default = "default_true")]
    pub desktop_mode: bool,
    #[serde(default = "default_active_mode")]
    pub active_mode: String,
    #[serde(default = "default_mode_profiles")]
    pub mode_profiles: Vec<ModeProfile>,
    #[serde(default = "default_active_desktop_id")]
    pub active_desktop_id: String,
    #[serde(default = "default_desktop_spaces")]
    pub desktop_spaces: Vec<DesktopSpace>,
    #[serde(default)]
    pub ai: AiCopilotSettings,
    #[serde(default = "default_music_stage_mode")]
    pub music_stage_mode: String, // "corner" | "center"
    #[serde(default)]
    pub music_story_enabled: bool,
    #[serde(default)]
    pub global_wallpaper_path: Option<String>,
    #[serde(default)]
    pub global_wallpaper_kind: String, // "" | "video" | "image" | "web"
    #[serde(default = "default_true")]
    pub global_wallpaper_muted: bool,
    #[serde(default = "default_clock_style")]
    pub clock_style: String, // "blend" | "editorial" | "flip" | "glass" | "analog" | "cyber" | "off"
    #[serde(default = "default_true")]
    pub wp_side_cards_enabled: bool,
    #[serde(default = "default_wp_side_cards_mode")]
    pub wp_side_cards_mode: String, // "running" | "hybrid" | "off"
    #[serde(default = "default_ui_scale")]
    pub ui_scale: String, // "auto" | "0.75" | "0.85" | "0.95" | "1.0"
    #[serde(default = "default_true")]
    pub top_hud_enabled: bool,
    #[serde(default = "default_top_hud_theme")]
    pub top_hud_theme: String, // "auto" | "cyan" | "violet" | "amber" | "emerald" | "ink"
    #[serde(default = "default_true")]
    pub orb_enabled: bool,
    #[serde(default = "default_orb_corner")]
    pub orb_corner: String, // "bottom_right" | "bottom_left" | "top_left" | "top_right"
    #[serde(default = "default_hud_offset_x")]
    pub hud_offset_x: i32,
    #[serde(default = "default_hud_offset_y")]
    pub hud_offset_y: i32,
    #[serde(default)]
    pub voice_offset_y: i32,
    #[serde(default = "default_orb_offset_x")]
    pub orb_offset_x: i32,
    #[serde(default = "default_orb_offset_y")]
    pub orb_offset_y: i32,
    #[serde(default)]
    pub clipboard_pinned: bool,
    #[serde(default)]
    pub clipboard_pos_x: Option<i32>,
    #[serde(default)]
    pub clipboard_pos_y: Option<i32>,
    #[serde(default = "default_voice_style")]
    pub voice_style: String, // "prism" | "orb" | "minimal" | "hacker"
    #[serde(default = "default_voice_accent")]
    pub voice_accent: String, // "cyan" | "violet" | "rose" | "amber" | "emerald" | "crimson"
    #[serde(default = "default_voice_scale_pct")]
    pub voice_scale_pct: i32, // 80..=125
    #[serde(default = "default_voice_font_px")]
    pub voice_font_px: i32, // 11..=22
    #[serde(default = "default_hud_font_px")]
    pub hud_font_px: i32, // 9..=18
    #[serde(default = "default_true")]
    pub audio_duck_enabled: bool,
    #[serde(default = "default_true")]
    pub hide_taskbar: bool,
    #[serde(default = "default_true")]
    pub win_key_deck_search: bool,
    #[serde(default = "default_true")]
    pub native_alttab_enabled: bool,
    #[serde(default = "default_true")]
    pub boot_warp_enabled: bool,
    #[serde(default)]
    pub unlock_warp_enabled: bool,
    #[serde(default)]
    pub lock_wallpaper_path: Option<String>,
    #[serde(default)]
    pub lock_wallpaper_kind: String, // "" | "video" | "image"
    #[serde(default)]
    pub lock_pin_hash: Option<String>,
    #[serde(default)]
    pub vpn_gaming_auto_direct: bool,
    #[serde(default)]
    pub browser_incognito_mode: bool,
    pub video_folders: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub order: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckItem {
    pub id: String,
    pub kind: ItemKind,
    pub title: String,
    pub subtitle: String,
    pub category_id: String,
    pub target: String,
    #[serde(default)]
    pub launch_args: Option<String>,
    #[serde(default)]
    pub cover_path: Option<String>,
    #[serde(default)]
    pub bg_media_path: Option<String>,
    #[serde(default)]
    pub icon_path: Option<String>,
    pub accent_color: String,
    #[serde(default)]
    pub brand_key: Option<String>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub last_used_at: Option<u64>,
    #[serde(default)]
    pub last_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentEntry {
    pub title: String,
    pub url: String,
    pub item_id: String,
    pub visited_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayStylePreset {
    pub id: String,
    pub name: String,
    pub brightness: u32,
    pub contrast: u32,
    pub sharpness: u32,
    pub color_preset: u32,
    pub red: u32,
    pub green: u32,
    pub blue: u32,
    #[serde(default)]
    pub scene_mode: Option<u32>,
    #[serde(default)]
    pub builtin: bool,
}

pub fn default_display_styles() -> Vec<DisplayStylePreset> {
    vec![
        DisplayStylePreset {
            id: "night_warm".into(),
            name: "极暗微暖".into(),
            brightness: 0,
            contrast: 50,
            sharpness: 5,
            color_preset: 0x0B,
            red: 51,
            green: 50,
            blue: 44,
            scene_mode: None,
            builtin: true,
        },
        DisplayStylePreset {
            id: "cinema_dark".into(),
            name: "暗室影院".into(),
            brightness: 8,
            contrast: 56,
            sharpness: 5,
            color_preset: 0x0B,
            red: 53,
            green: 50,
            blue: 42,
            scene_mode: None,
            builtin: true,
        },
        DisplayStylePreset {
            id: "esports_crisp".into(),
            name: "电竞通透".into(),
            brightness: 22,
            contrast: 58,
            sharpness: 15,
            color_preset: 0x05,
            red: 50,
            green: 50,
            blue: 50,
            scene_mode: None,
            builtin: true,
        },
        DisplayStylePreset {
            id: "srgb_std".into(),
            name: "清爽冷白".into(),
            brightness: 10,
            contrast: 50,
            sharpness: 5,
            color_preset: 0x08,
            red: 50,
            green: 50,
            blue: 50,
            scene_mode: None,
            builtin: true,
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeripheralDriver {
    pub id: String,
    pub name: String,
    /// "keyboard" | "mouse" | "audio" | "other"
    #[serde(default = "default_driver_device_type")]
    pub device_type: String,
    pub url: String,
    #[serde(default)]
    pub keywords: String,
    #[serde(default)]
    pub icon: String,
}

fn default_driver_device_type() -> String {
    "other".into()
}

pub fn default_peripheral_drivers() -> Vec<PeripheralDriver> {
    vec![
        PeripheralDriver {
            id: "drv-iqunix-ev63".into(),
            name: "IQUNIX EV63 键盘驱动".into(),
            device_type: "keyboard".into(),
            url: "https://ev.iqunix.com".into(),
            keywords: "iqunix ev63 铝厂 键盘 磁轴 驱动 rt 死区 触发 keyboard driver webhid".into(),
            icon: "⌨️".into(),
        },
        PeripheralDriver {
            id: "drv-mchose-a7v3pro".into(),
            name: "迈从 A7 V3 Pro 鼠标驱动".into(),
            device_type: "mouse".into(),
            url: "https://hub.mchose.com.cn".into(),
            keywords: "mchose 迈从 a7 v3 pro 鼠标 驱动 dpi 回报率 mouse driver hub webhid".into(),
            icon: "🖱️".into(),
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub id: String,
    pub name: String,
    #[serde(default = "default_calendar_event_kind")]
    pub kind: String, // "birthday" | "anniversary" | "event"
    #[serde(default = "default_calendar_input_type")]
    pub input_calendar: String, // "solar" | "lunar"
    #[serde(default = "default_calendar_celebrate_mode")]
    pub celebrate_mode: String, // "lunar" | "solar" | "both"
    pub orig_year: i32,
    pub orig_month: u8,
    pub orig_day: u8,
    #[serde(default)]
    pub orig_is_leap: bool,
    #[serde(default = "default_calendar_remind_days")]
    pub remind_days: u8,
    #[serde(default)]
    pub note: String,
}

fn default_calendar_event_kind() -> String {
    "birthday".to_string()
}

fn default_calendar_input_type() -> String {
    "solar".to_string()
}

fn default_calendar_celebrate_mode() -> String {
    "lunar".to_string()
}

fn default_calendar_remind_days() -> u8 {
    3
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    pub settings: AppSettings,
    pub categories: Vec<Category>,
    pub items: Vec<DeckItem>,
    #[serde(default)]
    pub recent_visits: Vec<RecentEntry>,
    #[serde(default)]
    pub last_open_webs: Vec<RecentEntry>,
    #[serde(default)]
    pub todos: Vec<TodoItem>,
    #[serde(default)]
    pub todos_last_refresh_day: String,
    #[serde(default = "default_script_tools")]
    pub script_tools: Vec<ScriptTool>,
    #[serde(default = "default_display_styles")]
    pub display_styles: Vec<DisplayStylePreset>,
    #[serde(default = "default_peripheral_drivers")]
    pub peripheral_drivers: Vec<PeripheralDriver>,
    #[serde(default)]
    pub calendar_events: Vec<CalendarEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHotkey {
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub super_key: bool,
    pub key: String,
}

pub fn validate_hotkey(spec: &str) -> Result<ParsedHotkey, String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("快捷键不能为空".into());
    }

    let mut alt = false;
    let mut ctrl = false;
    let mut shift = false;
    let mut super_key = false;
    let mut key: Option<String> = None;

    for raw_part in trimmed.split('+') {
        let part = raw_part.trim();
        if part.is_empty() {
            return Err("快捷键格式无效".into());
        }
        match part.to_ascii_lowercase().as_str() {
            "alt" => alt = true,
            "ctrl" | "control" => ctrl = true,
            "shift" => shift = true,
            "win" | "super" | "meta" => super_key = true,
            k => {
                if key.is_some() {
                    return Err("只能指定一个主键".into());
                }
                let normalized = match k {
                    "~" | "`" | "backquote" | "grave" => "`".to_string(),
                    "esc" | "escape" => "Escape".to_string(),
                    "space" => "Space".to_string(),
                    "backspace" | "back" => "Backspace".to_string(),
                    "pause" => "Pause".to_string(),
                    "insert" | "ins" => "Insert".to_string(),
                    "home" => "Home".to_string(),
                    other if other.starts_with('f') && other.len() <= 3 && other[1..].chars().all(|c| c.is_ascii_digit()) => {
                        let num: u8 = other[1..].parse().unwrap_or(0);
                        if !(1..=12).contains(&num) {
                            return Err(format!("不支持的功能键: {}", part));
                        }
                        format!("F{}", num)
                    }
                    other if other.len() == 1 && other.chars().all(|c| c.is_ascii_alphanumeric()) => {
                        other.to_ascii_uppercase()
                    }
                    _ => return Err(format!("不支持的按键: {}", part)),
                };
                key = Some(normalized);
            }
        }
    }

    let key = key.ok_or_else(|| "缺少主键".to_string())?;

    // Explicitly reject Windows-reserved Alt+Esc and bare Escape / Alt+Tab / Alt+F4
    if key == "Escape" && (alt || (!ctrl && !shift && !super_key)) {
        return Err("Alt+Esc / Esc 为系统保留键，请换用 Alt+`、F12 或 Ctrl+Shift+Space".into());
    }
    if alt && key == "F4" {
        return Err("Alt+F4 为系统关闭窗口保留键".into());
    }
    if !alt && !ctrl && !shift && !super_key && !key.starts_with('F') && key != "Pause" && key != "Insert" {
        return Err("单个普通按键不能作为全局快捷键，请加 Alt/Ctrl 或改用 F1~F12".into());
    }

    Ok(ParsedHotkey {
        alt,
        ctrl,
        shift,
        super_key,
        key,
    })
}

fn default_video_folders() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let vids = Path::new(&profile).join("Videos");
        if vids.is_dir() {
            out.push(vids.to_string_lossy().to_string());
        }
        let captures = vids.join("Captures");
        if captures.is_dir() {
            let cap_str = captures.to_string_lossy().to_string();
            if !out.iter().any(|x| x.eq_ignore_ascii_case(&cap_str)) {
                out.push(cap_str);
            }
        }
    }
    out
}

pub fn default_config() -> AppConfig {
    AppConfig {
        settings: AppSettings {
            hotkey: "Alt+Q".to_string(),
            deck_style: DeckStyle::CoverFlow,
            scroll_mode: ScrollMode::Loop,
            auto_start: false,
            suppress_hotkey_in_fullscreen_game: true,
            suspend_web_on_hide: true,
            desktop_mode: true,
            active_mode: default_active_mode(),
            mode_profiles: default_mode_profiles(),
            active_desktop_id: default_active_desktop_id(),
            desktop_spaces: default_desktop_spaces(),
            ai: AiCopilotSettings::default(),
            music_stage_mode: default_music_stage_mode(),
            music_story_enabled: false,
            global_wallpaper_path: None,
            global_wallpaper_kind: String::new(),
            global_wallpaper_muted: true,
            clock_style: default_clock_style(),
            wp_side_cards_enabled: true,
            wp_side_cards_mode: default_wp_side_cards_mode(),
            ui_scale: default_ui_scale(),
            top_hud_enabled: true,
            top_hud_theme: default_top_hud_theme(),
            orb_enabled: true,
            orb_corner: default_orb_corner(),
            hud_offset_x: default_hud_offset_x(),
            hud_offset_y: default_hud_offset_y(),
            voice_offset_y: 0,
            orb_offset_x: default_orb_offset_x(),
            orb_offset_y: default_orb_offset_y(),
            clipboard_pinned: false,
            clipboard_pos_x: None,
            clipboard_pos_y: None,
            voice_style: default_voice_style(),
            voice_accent: default_voice_accent(),
            voice_scale_pct: default_voice_scale_pct(),
            voice_font_px: default_voice_font_px(),
            hud_font_px: default_hud_font_px(),
            audio_duck_enabled: true,
            hide_taskbar: true,
            win_key_deck_search: true,
            native_alttab_enabled: true,
            boot_warp_enabled: true,
            unlock_warp_enabled: false,
            lock_wallpaper_path: None,
            lock_wallpaper_kind: String::new(),
            lock_pin_hash: None,
            vpn_gaming_auto_direct: false,
            browser_incognito_mode: false,
            video_folders: default_video_folders(),
        },
        categories: vec![
            Category { id: "game".into(), name: "常玩游戏".into(), order: 1 },
            Category { id: "web".into(), name: "影音网页".into(), order: 2 },
            Category { id: "ai".into(), name: "AI 领域".into(), order: 3 },
            Category { id: "app".into(), name: "常用软件".into(), order: 4 },
            Category { id: "video".into(), name: "本地高光".into(), order: 5 },
        ],
        items: vec![
            DeckItem {
                id: "web-bilibili".into(),
                kind: ItemKind::Web,
                title: "哔哩哔哩".into(),
                subtitle: "Bilibili · 番剧 / 4K 视频 / 动态".into(),
                category_id: "web".into(),
                target: "https://www.bilibili.com".into(),
                launch_args: None,
                cover_path: None,
                bg_media_path: None,
                icon_path: None,
                accent_color: "#fb7299".into(),
                brand_key: Some("bilibili".into()),
                hidden: false,
                pinned: true,
                last_used_at: None,
                last_url: None,
            },
            DeckItem {
                id: "web-tencent".into(),
                kind: ItemKind::Web,
                title: "腾讯视频".into(),
                subtitle: "Tencent Video · 4K 臻彩影院".into(),
                category_id: "web".into(),
                target: "https://v.qq.com".into(),
                launch_args: None,
                cover_path: None,
                bg_media_path: None,
                icon_path: None,
                accent_color: "#ff8f1f".into(),
                brand_key: Some("tencent".into()),
                hidden: false,
                pinned: true,
                last_used_at: None,
                last_url: None,
            },
            DeckItem {
                id: "web-iqiyi".into(),
                kind: ItemKind::Web,
                title: "爱奇艺".into(),
                subtitle: "iQIYI · 剧场追剧无边框".into(),
                category_id: "web".into(),
                target: "https://www.iqiyi.com".into(),
                launch_args: None,
                cover_path: None,
                bg_media_path: None,
                icon_path: None,
                accent_color: "#00cc4c".into(),
                brand_key: Some("iqiyi".into()),
                hidden: false,
                pinned: true,
                last_used_at: None,
                last_url: None,
            },
            DeckItem {
                id: "web-douyin".into(),
                kind: ItemKind::Web,
                title: "抖音网页版".into(),
                subtitle: "Douyin · 全屏沉浸刷视频".into(),
                category_id: "web".into(),
                target: "https://www.douyin.com".into(),
                launch_args: None,
                cover_path: None,
                bg_media_path: None,
                icon_path: None,
                accent_color: "#fe2c55".into(),
                brand_key: Some("douyin".into()),
                hidden: false,
                pinned: false,
                last_used_at: None,
                last_url: None,
            },
            DeckItem {
                id: "web-youtube".into(),
                kind: ItemKind::Web,
                title: "YouTube".into(),
                subtitle: "4K60 HDR · 全球影音大厅".into(),
                category_id: "web".into(),
                target: "https://www.youtube.com".into(),
                launch_args: None,
                cover_path: None,
                bg_media_path: None,
                icon_path: None,
                accent_color: "#ff2434".into(),
                brand_key: Some("youtube".into()),
                hidden: false,
                pinned: false,
                last_used_at: None,
                last_url: None,
            },
            DeckItem {
                id: "hub-local-videos".into(),
                kind: ItemKind::VideoHub,
                title: "精彩高光录像馆".into(),
                subtitle: "本地 4K 暗黑影院 · 精彩操作一键回放".into(),
                category_id: "video".into(),
                target: "local://video-hub".into(),
                launch_args: None,
                cover_path: None,
                bg_media_path: None,
                icon_path: None,
                accent_color: "#7c6bff".into(),
                brand_key: Some("theater".into()),
                hidden: false,
                pinned: true,
                last_used_at: None,
                last_url: None,
            },
        ],
        recent_visits: Vec::new(),
        last_open_webs: Vec::new(),
        todos: Vec::new(),
        todos_last_refresh_day: String::new(),
        script_tools: default_script_tools(),
        display_styles: default_display_styles(),
        peripheral_drivers: default_peripheral_drivers(),
        calendar_events: Vec::new(),
    }
}

pub const MAX_DAILY_TODOS: usize = 10;

/// Returns current local date key `"YYYY-MM-DD"` via Win32 `GetLocalTime` (accurate to local midnight).
pub fn local_date_key_now() -> String {
    unsafe {
        let st = windows::Win32::System::SystemInformation::GetLocalTime();
        format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
    }
}

/// Caps `todos` to at most `cap` items (10), evicting oldest completed (`done == true`) items first,
/// then oldest pending items if still over cap. Returns the evicted items for smooth UI dissolve animation.
pub fn prune_todos_to_cap(todos: &mut Vec<TodoItem>, cap: usize) -> Vec<TodoItem> {
    if todos.len() <= cap {
        return Vec::new();
    }
    let mut evicted = Vec::new();
    while todos.len() > cap {
        // Evict oldest completed item first (closest to the tail)
        if let Some(pos) = todos.iter().rposition(|t| t.done) {
            evicted.push(todos.remove(pos));
        } else if let Some(last) = todos.pop() {
            evicted.push(last);
        } else {
            break;
        }
    }
    evicted
}

/// Performs daily todo refresh on local calendar day rollover and enforces the 10-item cap.
/// - First migration (`todos_last_refresh_day` empty): stamps today's date and trims overflow to 10.
/// - New calendar day (`todos_last_refresh_day != today_key`): clears previous day's todos cleanly.
/// Returns `(changed, evicted_items)`.
pub fn refresh_todos_for_day(cfg: &mut AppConfig, today_key: &str) -> (bool, Vec<TodoItem>) {
    if today_key.is_empty() {
        return (false, Vec::new());
    }
    if cfg.todos_last_refresh_day.is_empty() {
        cfg.todos_last_refresh_day = today_key.to_string();
        let evicted = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
        return (true, evicted);
    }
    if cfg.todos_last_refresh_day != today_key {
        cfg.todos_last_refresh_day = today_key.to_string();
        let evicted = std::mem::take(&mut cfg.todos);
        return (true, evicted);
    }
    let evicted = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
    (!evicted.is_empty(), evicted)
}

pub fn app_data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local).join("ImmersiveDeck")
    } else {
        PathBuf::from(".").join("ImmersiveDeckData")
    }
}

pub fn load_or_create_config(path: &Path) -> AppConfig {
    if path.exists() {
        match fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<AppConfig>(&raw) {
                Ok(mut cfg) => {
                    if validate_hotkey(&cfg.settings.hotkey).is_err() {
                        cfg.settings.hotkey = "Alt+Q".to_string();
                    }
                    if cfg.settings.desktop_spaces.is_empty() {
                        cfg.settings.desktop_spaces = default_desktop_spaces();
                    }
                    if !cfg
                        .settings
                        .desktop_spaces
                        .iter()
                        .any(|d| d.id == cfg.settings.active_desktop_id)
                    {
                        cfg.settings.active_desktop_id = cfg.settings.desktop_spaces[0].id.clone();
                    }
                    return cfg;
                }
                Err(_) => {
                    let bak = path.with_extension("json.bak");
                    let _ = fs::copy(path, &bak);
                }
            },
            Err(_) => {}
        }
    }
    let cfg = default_config();
    let _ = save_config(path, &cfg);
    cfg
}

pub fn save_config(path: &Path, cfg: &AppConfig) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Non-blocking coalesced background config writer for the UI event loop:
/// multiple rapid state mutations within 200ms coalesce into a single atomic disk write,
/// eliminating synchronous `serde_json::to_string_pretty` + `fs::write` + `fs::rename` UI-thread stalls.
pub fn save_config_async(path: &Path, cfg: &AppConfig) {
    use std::sync::{mpsc, Mutex, OnceLock};
    use std::time::Duration;

    static WRITER_TX: OnceLock<Mutex<mpsc::Sender<(PathBuf, AppConfig)>>> = OnceLock::new();
    let tx_lock = WRITER_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(PathBuf, AppConfig)>();
        std::thread::spawn(move || {
            while let Ok((mut latest_path, mut latest_cfg)) = rx.recv() {
                std::thread::sleep(Duration::from_millis(200));
                while let Ok((p, c)) = rx.try_recv() {
                    latest_path = p;
                    latest_cfg = c;
                }
                let _ = save_config(&latest_path, &latest_cfg);
            }
        });
        Mutex::new(tx)
    });
    if let Ok(tx) = tx_lock.lock() {
        let _ = tx.send((path.to_path_buf(), cfg.clone()));
    }
}

/// Minimal dependency-free SHA-256 for hashing user's local Interstellar Lock PIN.
fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a); h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c); h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e); h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g); h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn hash_lock_pin(pin: &str) -> Result<String, String> {
    let trimmed = pin.trim();
    if !(4..=8).contains(&trimmed.len()) || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Err("锁屏密码需为 4~8 位数字".into());
    }
    let salted = format!("imdeck-gargantua-pin-v1:{}", trimmed);
    let digest = sha256_bytes(salted.as_bytes());
    let mut hex = String::with_capacity(64);
    for b in digest {
        hex.push_str(&format!("{:02x}", b));
    }
    Ok(hex)
}

pub fn verify_lock_pin(pin: &str, expected_hex: &str) -> bool {
    let Ok(actual) = hash_lock_pin(pin) else {
        return false;
    };
    if actual.len() != expected_hex.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in actual.bytes().zip(expected_hex.bytes()) {
        diff |= a ^ b;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn default_config_includes_curated_sites_and_categories() {
        let cfg = default_config();
        assert_eq!(cfg.settings.hotkey, "Alt+Q");
        assert_eq!(cfg.settings.deck_style, DeckStyle::CoverFlow);
        assert_eq!(cfg.settings.scroll_mode, ScrollMode::Loop);
        assert!(cfg.settings.suppress_hotkey_in_fullscreen_game);
        let urls: Vec<&str> = cfg.items.iter().map(|i| i.target.as_str()).collect();
        assert!(urls.iter().any(|u| u.contains("bilibili.com")));
        assert!(urls.iter().any(|u| u.contains("v.qq.com")));
        assert!(urls.iter().any(|u| u.contains("iqiyi.com")));
        assert!(urls.iter().any(|u| u.contains("douyin.com")));
        assert!(urls.iter().any(|u| u.contains("youtube.com")));
        assert!(cfg.items.iter().any(|i| i.kind == ItemKind::VideoHub));
        assert!(cfg.peripheral_drivers.iter().any(|d| d.url == "https://ev.iqunix.com"));
        assert!(cfg.peripheral_drivers.iter().any(|d| d.url == "https://hub.mchose.com.cn"));
    }

    #[test]
    fn validate_hotkey_rejects_alt_esc_and_empty() {
        assert!(validate_hotkey("Alt+Esc").is_err());
        assert!(validate_hotkey("alt+escape").is_err());
        assert!(validate_hotkey("").is_err());
        assert!(validate_hotkey("Alt+`").is_ok());
        assert!(validate_hotkey("F12").is_ok());
        assert!(validate_hotkey("Ctrl+Shift+Space").is_ok());
    }

    #[test]
    fn load_corrupt_config_backs_up_and_recovers_defaults() {
        let dir = std::env::temp_dir().join(format!("imdeck_cfg_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        fs::write(&path, "{ invalid json !!!").unwrap();

        let cfg = load_or_create_config(&path);
        assert_eq!(cfg.settings.hotkey, "Alt+Q");
        assert!(dir.join("config.json.bak").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mode_filter_respects_cinema_gaming_work_whitelists_and_builtin_web() {
        let profiles = default_mode_profiles();
        assert!(is_allowed_in_mode("all", &profiles, "explorer", false));
        assert!(is_allowed_in_mode("cinema", &profiles, "ImmersiveDeck", true));
        assert!(is_allowed_in_mode("cinema", &profiles, "QQMusic.exe", false));
        assert!(!is_allowed_in_mode("cinema", &profiles, "explorer", false));
        assert!(!is_allowed_in_mode("cinema", &profiles, "Antigravity", false));
        assert!(!is_allowed_in_mode("gaming", &profiles, "ImmersiveDeck", true));
        assert!(is_allowed_in_mode("gaming", &profiles, "wegame", false));
        assert!(is_allowed_in_mode("work", &profiles, "Antigravity", false));
        assert!(is_allowed_in_mode("work", &profiles, "explorer", false));
        assert!(!is_allowed_in_mode("work", &profiles, "wegame", false));
    }

    #[test]
    fn default_ai_wake_aliases_include_saiweisi_and_jarvis() {
        let cfg = default_config();
        assert!(cfg.settings.ai.always_listen_enabled);
        let aliases = &cfg.settings.ai.wake_aliases;
        assert!(aliases.iter().any(|a| a == "赛博斯"));
        assert!(aliases.iter().any(|a| a == "塞维斯"));
        assert!(aliases.iter().any(|a| a == "赛维斯"));
        assert!(aliases.iter().any(|a| a == "贾维斯"));
    }

    #[test]
    fn display_styles_defaults_load_cleanly_for_legacy_configs() {
        let mut val = serde_json::to_value(default_config()).unwrap();
        val.as_object_mut().unwrap().remove("display_styles");
        let cfg: AppConfig = serde_json::from_value(val).unwrap();
        assert_eq!(cfg.display_styles.len(), 4);
        assert_eq!(cfg.display_styles[0].id, "night_warm");
        assert_eq!(cfg.display_styles[0].brightness, 0);
        assert_eq!(cfg.display_styles[1].id, "cinema_dark");
        assert_eq!(cfg.display_styles[2].id, "esports_crisp");
        assert_eq!(cfg.display_styles[3].id, "srgb_std");
    }

    #[test]
    fn desktop_spaces_default_to_three_and_resolve_wallpaper_priority() {
        let mut val = serde_json::to_value(default_config()).unwrap();
        let settings_obj = val.get_mut("settings").unwrap().as_object_mut().unwrap();
        settings_obj.remove("desktop_spaces");
        settings_obj.remove("active_desktop_id");
        let mut cfg: AppConfig = serde_json::from_value(val).unwrap();
        assert_eq!(cfg.settings.desktop_spaces.len(), 3);
        assert_eq!(cfg.settings.active_desktop_id, "desktop-1");
        assert_eq!(cfg.settings.desktop_spaces[0].mode_id, "all");
        assert_eq!(cfg.settings.desktop_spaces[1].mode_id, "gaming");
        assert_eq!(cfg.settings.desktop_spaces[2].mode_id, "cinema");

        // Priority: desktop > mode > global
        cfg.settings.global_wallpaper_path = Some("C:/wp/global.mp4".into());
        cfg.settings.global_wallpaper_kind = "video".into();
        assert_eq!(
            resolve_effective_wallpaper(&cfg.settings),
            Some(("C:/wp/global.mp4".into(), "video".into()))
        );

        cfg.settings.active_desktop_id = "desktop-2".into();
        cfg.settings.active_mode = "gaming".into();
        cfg.settings
            .mode_profiles
            .iter_mut()
            .find(|m| m.id == "gaming")
            .unwrap()
            .wallpaper_path = Some("C:/wp/game_mode.jpg".into());
        cfg.settings
            .mode_profiles
            .iter_mut()
            .find(|m| m.id == "gaming")
            .unwrap()
            .wallpaper_kind = "image".into();
        assert_eq!(
            resolve_effective_wallpaper(&cfg.settings),
            Some(("C:/wp/game_mode.jpg".into(), "image".into()))
        );

        cfg.settings.desktop_spaces[1].wallpaper_path = Some("C:/wp/desk2.mp4".into());
        cfg.settings.desktop_spaces[1].wallpaper_kind = "video".into();
        assert_eq!(
            resolve_effective_wallpaper(&cfg.settings),
            Some(("C:/wp/desk2.mp4".into(), "video".into()))
        );
    }

    #[test]
    fn interstellar_lock_pin_hashing_and_config_defaults() {
        let cfg = default_config();
        assert!(cfg.settings.boot_warp_enabled);
        assert!(!cfg.settings.unlock_warp_enabled);
        assert!(cfg.settings.lock_pin_hash.is_none());

        assert!(hash_lock_pin("123").is_err());
        assert!(hash_lock_pin("12ab").is_err());
        let h = hash_lock_pin("2026").unwrap();
        assert_eq!(h.len(), 64);
        assert!(verify_lock_pin("2026", &h));
        assert!(!verify_lock_pin("2025", &h));
    }

    #[test]
    fn daily_todo_refresh_and_ten_item_cap_evicts_done_first() {
        let mut cfg = default_config();
        cfg.todos_last_refresh_day = "2026-12-22".into();
        for i in 0..12 {
            cfg.todos.push(TodoItem {
                id: format!("t-{}", i),
                text: format!("Task {}", i),
                done: i >= 8, // 4 oldest are done
                created_at: 1000 + i as u64,
            });
        }
        let (changed, evicted) = refresh_todos_for_day(&mut cfg, "2026-12-22");
        assert!(changed);
        assert_eq!(cfg.todos.len(), MAX_DAILY_TODOS);
        assert_eq!(evicted.len(), 2);
        // Oldest done items (t-11, t-10) evicted first, all pending items preserved
        assert_eq!(evicted[0].id, "t-11");
        assert_eq!(evicted[1].id, "t-10");
        assert!(cfg.todos.iter().filter(|t| !t.done).count() == 8);

        // Next calendar day clears all previous-day items
        let (rolled, rolled_evicted) = refresh_todos_for_day(&mut cfg, "2026-12-23");
        assert!(rolled);
        assert_eq!(cfg.todos_last_refresh_day, "2026-12-23");
        assert!(cfg.todos.is_empty());
        assert_eq!(rolled_evicted.len(), 10);
    }
}
