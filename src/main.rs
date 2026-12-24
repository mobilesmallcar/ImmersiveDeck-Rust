#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use immersive_deck::ai_copilot::{
    activate_music_scope, add_favorite_song, adjust_master_volume_delta, all_wake_greetings,
    append_self_dev_history,
    build_music_scope_persona_reply, build_turret_status_briefing, build_wake_greeting,
    clean_history_display_title,
    clear_active_music_scope, fetch_orb_ai_whisper, fetch_or_load_song_story,
    fetch_spotlight_ai_matches, fetch_window_whispers_batch, find_agy_cli, find_cua_driver_bin, find_matching_recent_visits,
    format_turrets_for_prompt, get_active_music_scope_summary,
    get_cached_live_turrets, grant_explicit_music_replay, init_played_today_store,
    inspect_live_turrets, is_ambient_noise_utterance, is_explicit_music_replay_allowed,
    is_noise_history_url, is_self_wake_greeting_echo, is_video_streaming_url, list_all_capabilities,
    list_antigravity_sessions,
    list_voice_packs,
    load_alarms, load_api_key, load_self_dev_history, load_tts_api_key, mark_song_played_today,
    mentions_coding_or_turret_context, normalize_song_title_key, open_system_action,
    play_next_unplayed_random_song, play_prev_from_random_history, play_song_in_qqmusic,
    prune_stale_caches,
    read_self_dev_session_id, request_ai_plan, resolve_bundled_script, resolve_python_exe,
    resolve_tts_for_plan,
    resolve_tts_for_tone_or_pack, resolve_voice_pack_for_task, run_desktop_control,
    run_embedded_shell, run_environment_diagnostics, run_script_tool_ps, save_alarms,
    save_api_key, save_tts_api_key, set_master_mute, set_master_volume_percent,
    smtc_direct_media_control, spawn_antigravity_cli_task, spawn_antigravity_watcher,
    spawn_gui_agent_task,
    spawn_self_dev_cli_task, step_locked_music_scope, synthesize_cyber_tts,
    translate_nl_to_shell_strategy, try_fast_local_intent_with_context, was_song_played_today,
    AiPlanStep, AlarmItem, ChatTurn, MusicFilterScope, MusicWatcherController, SelfDevRecord,
    TtsSessionController, VoiceSessionController,
};
use immersive_deck::alttab_bridge::{
    promote_foreground_card_order, BridgeAction, DeckAltTabSupervisor,
};
use immersive_deck::audio_meter::{
    duck_other_app_audio, enforce_alarm_audio_priority, get_audio_mixer_snapshot,
    list_audio_output_devices, query_app_audio_states, recover_stuck_ducked_sessions,
    set_master_audio_volume, set_process_audio_volume, switch_audio_output_device,
    toggle_process_audio_mute, unduck_if_stale, AudioFrame, AudioReactiveController,
};
use immersive_deck::clipboard_mgr::{
    clipboard_cache_dir, clipboard_sequence_number, read_system_clipboard_now,
    restore_entry_to_clipboard, send_ctrl_v_paste, ClipboardHistory, RawClipContent,
};
use immersive_deck::config::{
    app_data_dir, ensure_ai_domain_defaults, hash_lock_pin, is_allowed_in_mode, load_or_create_config,
    local_date_key_now, prune_todos_to_cap, refresh_todos_for_day, resolve_effective_wallpaper,
    save_config, save_config_async, sync_active_mode_filter, validate_hotkey, verify_lock_pin,
    AppConfig, AppSettings, CalendarEvent, DeckItem, DesktopSpace, DisplayStylePreset, ItemKind,
    ModeProfile, PeripheralDriver, RecentEntry, ScriptTool, TodoItem, MAX_DAILY_TODOS,
};
use immersive_deck::lunar_cal::{
    build_calendar_month_view, build_upcoming_occurrences, local_solar_today,
    parse_id_or_date_input, project_event_in_solar_year, resolve_event_origin,
    sync_calendar_reminders_to_todos,
};
use immersive_deck::control_center::{
    capture_control_center_fast_state, capture_control_center_snapshot, connect_wifi_ssid,
    set_mic_mute, set_windows_power_mode,
};
use immersive_deck::display_ctrl::{
    apply_style_values_for_gen, current_display_mode_brief, is_latest_display_generation,
    next_display_generation, probe_primary_monitor, restore_captured_baseline, set_display_mode,
    set_vcp_value_for_gen,
};
use immersive_deck::file_hub::{
    create_directory, delete_to_recycle_bin, list_directory, list_drives, list_quick_pins,
    read_file_preview, rename_entry, reveal_in_explorer, scan_disk_radar, search_files_fast,
};
use immersive_deck::gemini_studio::{
    delete_studio_history_item, load_gemini_api_key, load_studio_history, mask_api_key,
    run_banana_generation, run_text_creation, run_tts_generation, save_gemini_api_key,
};
use immersive_deck::lan_share::LanShareController;
use immersive_deck::launcher::{
    apply_elevated_autostart_cli, is_current_process_elevated, launch_self_elevated_mode,
    launch_target, pick_path_dialog, set_auto_start,
};
use immersive_deck::media_server::{
    authorize_temp_preview_file, canonicalize_allow_roots, percent_encode, MediaServerHandle,
};
use immersive_deck::metadata::{detect_brand, fetch_and_cache_url_metadata};
use immersive_deck::net_ports::list_network_ports;
use immersive_deck::notifications::read_windows_notifications;
use immersive_deck::scanners::{
    apps::scan_installed_apps,
    bookmarks::scan_browser_bookmarks,
    discover_steam_roots, merge_scanned_games, scan_default_game_libraries,
    videos::scan_video_folders,
    wallpapers::{
        default_wallpaper_workshop_roots, find_wallpaper_engine_exe, scan_wallpaper_engine_library,
    },
};
use immersive_deck::screenshot::{
    capture_monitor_for_studio, capture_region_rgba, copy_image_file_to_clipboard,
    copy_png_bytes_to_clipboard, copy_rgba_to_clipboard, encode_rgba_to_png_bytes,
    save_png_bytes_to_pictures, send_wheel_down_at, stitch_next_scroll_frame, StitchOutcome,
};
use immersive_deck::sys_monitor::{
    capture_system_monitor_snapshot, clear_dead_local_system_proxy_if_needed,
    detect_conflicting_hid_drivers, list_startup_entries, list_tray_residents,
    restart_windows_explorer, set_startup_entry_enabled, terminate_process_group_ext,
    wake_tray_resident,
};
use immersive_deck::vpn_ctrl::{
    fetch_vpn_snapshot, select_vpn_node, select_vpn_node_by_keyword, set_vpn_mode, set_vpn_tun,
    set_windows_system_proxy, test_vpn_group_delays,
};
use immersive_deck::webview_mgr::{is_safe_http_url, ISLAND_INIT_SCRIPT};
use immersive_deck::window_mgr::{
    apply_toolwindow_overlay_style, apply_transparent_topmost_overlay_style, build_global_hotkey,
    capture_other_foreground_hwnd, capture_restorable_external_foreground_hwnd,
    capture_window_preview_png, close_external_window,
    compute_adaptive_hud_palette, copy_text_to_clipboard, count_open_normal_windows,
    cursor_monitor_rect,
    decode_base64_data_url, describe_foreground_window,
    dismiss_windows_start_menu_if_open,
    dismiss_windows_task_view_if_open, drag_cyberus_orb_to_cursor, ensure_desktop_backdrop_visible,
    ensure_windows_taskbar_hidden_fast, find_running_game_window_hwnd,
    focus_external_window_with_backdrop, get_foreground_hwnd_raw,
    get_system_dpi_percent, get_window_rect_tuple, get_window_top_left, handoff_focus_away_from, hide_overlay_window, install_desktop_subclass,
    is_actual_game_process_stem, is_alt_tab_any_key_held, is_alt_tab_tab_key_held, is_cursor_inside_window,
    is_exact_window_foreground, is_foreground_in_movesize, is_fullscreen_game_active, is_left_mouse_button_down,
    is_monitor_fully_occluded_by_external_app, is_os_window_movesize_active, is_pinned_to_bottom, is_shift_key_held,
    is_win_search_suppressed, is_win_tab_any_key_held,
    is_win_tab_tab_key_held, is_window_alive, is_window_minimized,
    is_window_or_owned_foreground,
    is_windows_desktop_foreground, is_windows_task_view_open, last_non_win_key_ms,
    list_running_windows, list_visible_normal_window_hwnds, make_tray_rgba_icon,
    measure_process_tree_memory_mb, minimize_disallowed_windows,
    minimize_other_normal_windows, minimize_window, persist_cyberus_orb_position_from_hwnd,
    query_deck_system_status, raise_deck_above_lingering_windows, raw_monotonic_ms,
    reassert_overlay_topmost,
    refit_app_window_to_monitor_noactivate, resize_pin_window_centered, restore_and_focus_window,
    restore_window_no_activate,
    sample_corner_is_light_bg, sample_top_right_bg_adaptive_palette, send_media_key,
    send_nav_shortcut, set_alt_release_callback, set_alttab_bridge_callback,
    set_clipboard_raw_hotkey_callback, set_desktop_backdrop_locked,
    set_display_change_callback,
    set_dynamic_topmost, set_interstellar_lock_topmost, set_pinned_to_bottom,
    set_primary_raw_hotkey_callback, set_raw_escape_callback, set_raw_escape_enabled,
    set_screenshot_raw_hotkey_callback,
    set_filehub_raw_hotkey_callback, set_session_unlock_callback, set_snap_raw_hotkey_callback,
    set_sysmon_raw_hotkey_callback, set_system_dpi_percent, set_voice_raw_hotkey_callback,
    set_win_release_callback,
    set_win_search_callback, set_win_search_enabled, set_window_alttab_visibility, set_windows_lockscreen_wallpaper,
    set_windows_taskbar_visible,
    show_app_window_fullscreen, show_clipboard_overlay_at, show_cyberus_orb_in_corner,
    show_fullscreen_on_cursor_monitor, show_longshot_hud_near_rect,
    show_pin_window_at, show_screenshot_overlay_fullscreen,
    show_side_cards_overlay_right_edge, show_top_hud_overlay_top_right,
    show_voice_overlay_centered, snap_window_layout, snapshot_visible_edge_hwnds,
    spawn_dark_titlebar_watcher_for_new_edge, spawn_single_instance_wakeup, start_window_event_watcher, suppress_win_search_ms, toggle_ime_chinese_english,
    toggle_or_focus_external_window_with_backdrop, trim_immersivedeck_process_tree_memory,
    try_acquire_single_instance, update_primary_raw_hotkey, RunningWindow, StageMemory,
    StageTarget, WindowFocusOutcome,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::WindowBuilder;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows::Win32::Foundation::HWND;
use wry::{Rect, WebContext, WebView, WebViewBuilder};

const MAX_BROWSER_WINDOWS: usize = 6;

struct BrowserWin {
    win_id: u64,
    item_id: String,
    title: String,
    url: String,
    brand_key: Option<String>,
    accent_color: String,
    incognito: bool,
    window: tao::window::Window,
    hwnd: HWND,
    webview: WebView,
}

struct PinWin {
    pin_id: u64,
    window: tao::window::Window,
    hwnd: HWND,
    webview: WebView,
    png_bytes: Vec<u8>,
    orig_w: i32,
    orig_h: i32,
}

fn capture_current_stage_target(
    home_hwnd: HWND,
    browser_wins: &[BrowserWin],
    is_deck_raised: bool,
) -> Option<StageTarget> {
    if let Some(bw) = browser_wins.iter().find(|b| is_window_or_owned_foreground(b.hwnd)) {
        return Some(StageTarget::BuiltinBrowser(bw.win_id));
    }
    if let Some(ext) = capture_restorable_external_foreground_hwnd(home_hwnd) {
        return Some(StageTarget::ExternalWindow(ext));
    }
    if !is_deck_raised || is_pinned_to_bottom() {
        if let Some(bw) = browser_wins.iter().rev().find(|b| !is_window_minimized(b.hwnd)) {
            return Some(StageTarget::BuiltinBrowser(bw.win_id));
        }
    }
    None
}

/// Race-proof stage capture for `Win+D`: if Explorer already switched foreground to `Progman`/`WorkerW`
/// 1ms before `WinDRawPressed` / `DesktopShownHook` ran, falls back to the last tracked real user app HWND!
fn resolve_win_d_fallback_target<FA>(
    live_target: Option<StageTarget>,
    visible_ext_hwnds: &[isize],
    last_ext_fg: isize,
    last_fg_before_deck: Option<isize>,
    open_browser_ids: &[u64],
    external_alive: FA,
) -> Option<StageTarget>
where
    FA: Fn(isize) -> bool,
{
    if let Some(t) = live_target {
        return Some(t);
    }
    if let Some(&top_ext) = visible_ext_hwnds.first() {
        if top_ext != 0 && external_alive(top_ext) {
            return Some(StageTarget::ExternalWindow(top_ext));
        }
    }
    if last_ext_fg != 0 && external_alive(last_ext_fg) {
        return Some(StageTarget::ExternalWindow(last_ext_fg));
    }
    if let Some(prev) = last_fg_before_deck {
        if prev != 0 && external_alive(prev) {
            return Some(StageTarget::ExternalWindow(prev));
        }
    }
    if let Some(&wid) = open_browser_ids.last() {
        return Some(StageTarget::BuiltinBrowser(wid));
    }
    None
}

/// Guards a Win+D toggle-back restore against Windows Explorer's delayed ShowDesktop pass
/// (e.g. when user left a built-in browser via Alt+1/2/3 and then pressed Win+D on desktop to return).
fn spawn_stage_restore_guard(
    home_hwnd: HWND,
    target: StageTarget,
    target_raw_hwnd: isize,
    extra_ext_hwnds: Vec<isize>,
    keep_tb: bool,
    orb_raw: isize,
    hud_raw: isize,
    sc_raw: isize,
    guard_seq: &Arc<AtomicU64>,
) {
    let home_raw = home_hwnd.0 as isize;
    let my_seq = guard_seq.fetch_add(1, Ordering::Relaxed) + 1;
    let guard_ref = Arc::clone(guard_seq);
    thread::spawn(move || {
        let home_h = HWND(home_raw as *mut _);
        let th = HWND(target_raw_hwnd as *mut _);
        for wait_ms in [45u64, 110u64, 200u64, 340u64] {
            thread::sleep(Duration::from_millis(wait_ms));
            if guard_ref.load(Ordering::Relaxed) != my_seq {
                break;
            }
            for &eh in &extra_ext_hwnds {
                if eh != 0 && eh != target_raw_hwnd && is_window_alive(eh) && is_window_minimized(HWND(eh as *mut _)) {
                    restore_window_no_activate(eh);
                }
            }
            if is_window_minimized(th) || !is_window_or_owned_foreground(th) {
                set_pinned_to_bottom(home_h, true);
                match target {
                    StageTarget::BuiltinBrowser(_) => {
                        let _ = show_app_window_fullscreen(th, true);
                    }
                    StageTarget::ExternalWindow(_) => {
                        restore_and_focus_window(th);
                    }
                }
            } else {
                set_pinned_to_bottom(home_h, true);
            }
            if keep_tb {
                ensure_windows_taskbar_hidden_fast();
            }
            for ov_raw in [orb_raw, hud_raw, sc_raw] {
                if ov_raw != 0 {
                    reassert_overlay_topmost(HWND(ov_raw as *mut _));
                }
            }
        }
    });
}

#[derive(Debug)]
enum UserEvent {
    HomeIpc(String),
    VoiceOverlayIpc(String),
    TopHudIpc(String),
    OrbIpc(String),
    SideCardsIpc(String),
    ContentIpc(u64, String),
    SendToHome(Value),
    SendToVoiceOverlay(Value),
    SendToTopHud(Value),
    VoiceServiceEvent(Value),
    AlarmTriggered(AlarmItem),
    DismissAlarm,
    OrbBgTick(bool),
    GameWatchSync(bool),
    SideCardsGameSync(bool),
    WallpaperVideoPause(bool),
    PeriodicRefreshWindows,
    WindowCountChangedRefresh,
    FlushDeferredHomeSync,
    AudioFrame(AudioFrame),
    ApplyBookmarkImports(Vec<DeckItem>),
    ApplyRescannedGames(Vec<DeckItem>),
    NavigateContentInPlace(u64, String),
    TrayToggle,
    TrayShow,
    TrayRescan,
    TrayQuit,
    QuitAndRestoreWindows,
    HotkeyTriggered,
    HomeDockHotkey,
    VoiceCopilotHotkey,
    ToggleCyberusVisibilityHotkey,
    DesktopShownHook,
    WinDRawPressed,
    WinSearchTriggered,
    WinSearchConfirmed(u64, u64),
    SearchDismissRestore(u64, StageTarget),
    RawWinReleased,
    WinTabBridgeConfirm,
    WinTabBridgeCancel,
    WinTabTriggered,
    WinTabOpenOverview(i32),
    OverviewDirectHotkey(i32),
    OverviewHoldRepeatTick,
    NativeAltTabHotkey(i32),
    NativeAltTabHoldRepeatTick,
    NativeAltTabCancel,
    RawAltReleased,
    SwitchDesktopSlot(usize),
    InterstellarLockHotkey,
    ScreenshotHotkey,
    SysMonitorHotkey,
    FileHubHotkey,
    SnapHudHotkey,
    DailyTodoRefresh(String),
    ScreenshotStudioIpc(String),
    PinWindowIpc(u64, String),
    LongShotHudIpc(String),
    LongShotProgress(usize, usize),
    LongShotFinished(Result<Option<(PathBuf, Vec<u8>, u32, u32, bool)>, String>),
    ClipboardHotkey,
    ClipboardStudioIpc(String),
    ClipboardHistoryUpdated,
    ClipboardStickerImported(Option<String>),
    SessionUnlocked,
    DoubleAltTriggered,
    RawEscapePressed,
    ExternalAppActivated,
    DisplayChanged,
    MusicScopeActivated {
        count: usize,
        first_song: String,
        scope_desc: String,
        tone_style: Option<String>,
        summary: Option<String>,
    },
}

#[derive(Default)]
struct PendingMixerCmds {
    has_work: bool,
    master: Option<(Option<u8>, Option<bool>)>,
    apps: HashMap<String, (Option<u8>, Option<bool>)>,
}

fn mixer_worker_queue() -> &'static Arc<(Mutex<PendingMixerCmds>, Condvar)> {
    static QUEUE: OnceLock<Arc<(Mutex<PendingMixerCmds>, Condvar)>> = OnceLock::new();
    QUEUE.get_or_init(|| {
        let pair = Arc::new((Mutex::new(PendingMixerCmds::default()), Condvar::new()));
        let worker_pair = Arc::clone(&pair);
        thread::spawn(move || {
            let (lock, cvar) = &*worker_pair;
            loop {
                let (master_cmd, app_cmds) = {
                    let mut guard = match lock.lock() {
                        Ok(g) => g,
                        Err(e) => e.into_inner(),
                    };
                    while !guard.has_work {
                        guard = match cvar.wait(guard) {
                            Ok(g) => g,
                            Err(e) => e.into_inner(),
                        };
                    }
                    guard.has_work = false;
                    (guard.master.take(), std::mem::take(&mut guard.apps))
                };
                if let Some((vol, muted)) = master_cmd {
                    let _ = set_master_audio_volume(vol, muted);
                }
                for (proc_name, (vol, muted)) in app_cmds {
                    let _ = set_process_audio_volume(&proc_name, vol, muted);
                }
            }
        });
        pair
    })
}

fn enqueue_master_volume_cmd(volume: Option<u8>, muted: Option<bool>) {
    let (lock, cvar) = &**mixer_worker_queue();
    if let Ok(mut g) = lock.lock() {
        let merged = match g.master {
            Some((prev_v, prev_m)) => (volume.or(prev_v), muted.or(prev_m)),
            None => (volume, muted),
        };
        g.master = Some(merged);
        g.has_work = true;
        cvar.notify_one();
    }
}

fn enqueue_app_volume_cmd(process: String, volume: Option<u8>, muted: Option<bool>) {
    let (lock, cvar) = &**mixer_worker_queue();
    if let Ok(mut g) = lock.lock() {
        let merged = match g.apps.get(&process).copied() {
            Some((prev_v, prev_m)) => (volume.or(prev_v), muted.or(prev_m)),
            None => (volume, muted),
        };
        g.apps.insert(process, merged);
        g.has_work = true;
        cvar.notify_one();
    }
}

fn collect_allow_roots(cfg: &AppConfig, data_dir: &Path) -> Vec<PathBuf> {
    let previews_dir = data_dir.join("previews");
    let _ = std::fs::create_dir_all(&previews_dir);
    let mut roots = vec![
        data_dir.join("assets"),
        data_dir.join("icons"),
        previews_dir,
    ];
    for steam in discover_steam_roots() {
        let lc = steam.join("appcache").join("librarycache");
        if lc.is_dir() && !roots.iter().any(|r| r == &lc) {
            roots.push(lc);
        }
    }
    for vf in &cfg.settings.video_folders {
        roots.push(PathBuf::from(vf));
    }
    for wp_root in default_wallpaper_workshop_roots() {
        if wp_root.is_dir() && !roots.iter().any(|r| r == &wp_root) {
            roots.push(wp_root);
        }
    }
    if let Some(ref gwp) = cfg.settings.global_wallpaper_path {
        if let Some(parent) = Path::new(gwp).parent() {
            if !roots.iter().any(|r| r == parent) {
                roots.push(parent.to_path_buf());
            }
        }
    }
    if let Some(ref lwp) = cfg.settings.lock_wallpaper_path {
        if let Some(parent) = Path::new(lwp).parent() {
            if !roots.iter().any(|r| r == parent) {
                roots.push(parent.to_path_buf());
            }
        }
    }
    for d in &cfg.settings.desktop_spaces {
        for opt in [&d.wallpaper_path, &d.wallpaper_preview_path] {
            if let Some(p) = opt {
                if let Some(parent) = Path::new(p).parent() {
                    if !roots.iter().any(|r| r == parent) {
                        roots.push(parent.to_path_buf());
                    }
                }
            }
        }
    }
    for m in &cfg.settings.mode_profiles {
        for opt in [&m.wallpaper_path, &m.wallpaper_preview_path] {
            if let Some(p) = opt {
                if let Some(parent) = Path::new(p).parent() {
                    if !roots.iter().any(|r| r == parent) {
                        roots.push(parent.to_path_buf());
                    }
                }
            }
        }
    }
    for item in &cfg.items {
        for opt in [&item.cover_path, &item.bg_media_path, &item.icon_path] {
            if let Some(p) = opt {
                if let Some(parent) = Path::new(p).parent() {
                    if !roots.iter().any(|r| r == parent) {
                        roots.push(parent.to_path_buf());
                    }
                }
            }
        }
    }
    canonicalize_allow_roots(&roots)
}

fn eval_home(home: &WebView, payload: &Value) {
    if let Ok(json_str) = serde_json::to_string(payload) {
        let js = format!("window.__onRustEvent && window.__onRustEvent({});", json_str);
        let _ = home.evaluate_script(&js);
    }
}

fn eval_voice_overlay(ov: &WebView, payload: &Value) {
    if let Ok(json_str) = serde_json::to_string(payload) {
        let js = format!("window.__onOverlayEvent && window.__onOverlayEvent({});", json_str);
        let _ = ov.evaluate_script(&js);
    }
}

static LAST_TOP_HUD_PAL_SIG: std::sync::OnceLock<std::sync::Mutex<String>> =
    std::sync::OnceLock::new();
static LAST_ORB_MODE: std::sync::OnceLock<std::sync::Mutex<String>> =
    std::sync::OnceLock::new();
static LAST_ORB_LIGHT_BG: AtomicIsize = AtomicIsize::new(-1);

fn eval_top_hud(hud: &WebView, payload: &Value) {
    let ptype = payload.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if ptype == "hud_font" {
        if let Ok(mut g) = LAST_TOP_HUD_PAL_SIG
            .get_or_init(|| std::sync::Mutex::new(String::new()))
            .lock()
        {
            g.clear();
        }
    }
    if let Ok(json_str) = serde_json::to_string(payload) {
        if ptype == "hud_palette" {
            let lock = LAST_TOP_HUD_PAL_SIG.get_or_init(|| std::sync::Mutex::new(String::new()));
            if let Ok(mut prev) = lock.lock() {
                if *prev == json_str {
                    return;
                }
                *prev = json_str.clone();
            }
        }
        let js = format!("window.__onHudEvent && window.__onHudEvent({});", json_str);
        let _ = hud.evaluate_script(&js);
    }
}

fn eval_orb(orb: &WebView, payload: &Value) {
    let ptype = payload.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if ptype == "orb_bg" {
        let next = if payload.get("is_light_bg").and_then(|v| v.as_bool()).unwrap_or(false) {
            1
        } else {
            0
        };
        if LAST_ORB_LIGHT_BG.swap(next, Ordering::Relaxed) == next {
            return;
        }
    } else if ptype == "orb_state" && payload.get("is_light_bg").is_none() {
        let mode = payload.get("mode").and_then(|v| v.as_str()).unwrap_or("idle");
        let lock = LAST_ORB_MODE.get_or_init(|| std::sync::Mutex::new(String::new()));
        if let Ok(mut prev) = lock.lock() {
            if mode != "alarm" && *prev == mode {
                return;
            }
            *prev = mode.to_string();
        }
    }
    if let Ok(json_str) = serde_json::to_string(payload) {
        let js = format!("window.__onOrbEvent && window.__onOrbEvent({});", json_str);
        let _ = orb.evaluate_script(&js);
    }
}

static LAST_SIDE_CARDS_SIG: std::sync::OnceLock<std::sync::Mutex<String>> = std::sync::OnceLock::new();

fn eval_side_cards(sc: &WebView, payload: &Value) {
    if let Ok(json_str) = serde_json::to_string(payload) {
        let is_sync = payload.get("type").and_then(|v| v.as_str()) == Some("sync_cards");
        if is_sync {
            let lock = LAST_SIDE_CARDS_SIG.get_or_init(|| std::sync::Mutex::new(String::new()));
            if let Ok(mut prev) = lock.lock() {
                if *prev == json_str {
                    return;
                }
                *prev = json_str.clone();
            }
        }
        let js = format!("window.__onSideCardsEvent && window.__onSideCardsEvent({});", json_str);
        let _ = sc.evaluate_script(&js);
    }
}

fn side_cards_enabled_in_cfg(cfg: &AppConfig) -> bool {
    cfg.settings.wp_side_cards_enabled && cfg.settings.wp_side_cards_mode != "off"
}

fn build_side_cards_payload(
    cfg: &AppConfig,
    wins: &[RunningWindow],
    bwins: &[BrowserWin],
    previews: &HashMap<String, String>,
    media: &MediaServerHandle,
) -> (Vec<Value>, Value) {
    let mut raw_cards: Vec<Value> = Vec::new();
    let allow_web = is_allowed_in_mode(
        &cfg.settings.active_mode,
        &cfg.settings.mode_profiles,
        "ImmersiveDeck",
        true,
    );
    let mut fg_key = String::new();
    let fg_hwnd_now = get_foreground_hwnd_raw();

    if allow_web {
        for bw in bwins {
            let key = format!("web-{}", bw.win_id);
            if is_window_or_owned_foreground(bw.hwnd) {
                fg_key = key.clone();
            }
            let prev = previews.get(&key).cloned().unwrap_or_default();
            raw_cards.push(json!({
                "key": key,
                "kind": "web",
                "win_id": bw.win_id,
                "title": if bw.title.trim().is_empty() { "内置网页" } else { bw.title.as_str() },
                "preview": prev,
                "cover": "",
                "icon": "",
                "is_live": true,
            }));
        }
    }
    for w in wins {
        if !is_allowed_in_mode(
            &cfg.settings.active_mode,
            &cfg.settings.mode_profiles,
            &w.process_name,
            false,
        ) {
            continue;
        }
        let key = format!("win-{}", w.hwnd);
        if fg_key.is_empty() && w.hwnd == fg_hwnd_now {
            fg_key = key.clone();
        }
        let prev = previews.get(&key).cloned().unwrap_or_default();
        let matched_cover = cfg
            .items
            .iter()
            .find(|it| {
                !it.hidden
                    && (it.title.to_ascii_lowercase().contains(&w.process_name.to_ascii_lowercase())
                        || w.title.to_ascii_lowercase().contains(&it.title.to_ascii_lowercase()))
            })
            .and_then(|it| it.cover_path.clone())
            .unwrap_or_default();
        raw_cards.push(json!({
            "key": key,
            "kind": "win",
            "hwnd": w.hwnd,
            "title": if w.title.trim().is_empty() { w.process_name.as_str() } else { w.title.as_str() },
            "preview": prev,
            "cover": matched_cover,
            "icon": w.icon_path.clone().unwrap_or_default(),
            "is_live": true,
        }));
    }

    // Never return 0 cards when open windows exist (e.g. on Gaming Desktop when no game is running yet)
    if raw_cards.is_empty() && (!bwins.is_empty() || !wins.is_empty()) {
        for bw in bwins {
            let key = format!("web-{}", bw.win_id);
            if is_window_or_owned_foreground(bw.hwnd) {
                fg_key = key.clone();
            }
            let prev = previews.get(&key).cloned().unwrap_or_default();
            raw_cards.push(json!({
                "key": key,
                "kind": "web",
                "win_id": bw.win_id,
                "title": if bw.title.trim().is_empty() { "内置网页" } else { bw.title.as_str() },
                "preview": prev,
                "cover": "",
                "icon": "",
                "is_live": true,
            }));
        }
        for w in wins {
            let key = format!("win-{}", w.hwnd);
            if fg_key.is_empty() && w.hwnd == fg_hwnd_now {
                fg_key = key.clone();
            }
            let prev = previews.get(&key).cloned().unwrap_or_default();
            raw_cards.push(json!({
                "key": key,
                "kind": "win",
                "hwnd": w.hwnd,
                "title": if w.title.trim().is_empty() { w.process_name.as_str() } else { w.title.as_str() },
                "preview": prev,
                "cover": "",
                "icon": w.icon_path.clone().unwrap_or_default(),
                "is_live": true,
            }));
        }
    }

    let keys: Vec<String> = raw_cards
        .iter()
        .map(|c| c.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string())
        .collect();
    let mut cards: Vec<Value> = promote_foreground_card_order(&keys, &fg_key)
        .into_iter()
        .map(|idx| raw_cards[idx].clone())
        .collect();
    if cfg.settings.wp_side_cards_mode == "hybrid" || cards.is_empty() {
        for it in cfg.items.iter().filter(|i| !i.hidden).take(12) {
            if cards.len() >= 14 {
                break;
            }
            let it_low = it.title.to_ascii_lowercase();
            let already = cards.iter().any(|c| {
                c.get("title")
                    .and_then(|v| v.as_str())
                    .map(|t| t.to_ascii_lowercase().contains(&it_low))
                    .unwrap_or(false)
            });
            if already {
                continue;
            }
            cards.push(json!({
                "key": format!("item-{}", it.id),
                "kind": "item",
                "item_id": it.id,
                "title": it.title,
                "preview": "",
                "cover": it.cover_path.clone().unwrap_or_default(),
                "icon": it.icon_path.clone().unwrap_or_default(),
                "is_live": false,
            }));
        }
    }
    let payload = json!({
        "type": "sync_cards",
        "cards": cards,
        "media_base": format!("http://127.0.0.1:{}", media.port),
        "media_token": media.token,
    });
    (cards, payload)
}

static HOME_AWAKE_MIRROR: AtomicBool = AtomicBool::new(true);
static HOME_STATE_DIRTY: AtomicBool = AtomicBool::new(false);
static OVERVIEW_WIN_TAB_ACTIVE: AtomicBool = AtomicBool::new(false);
static OVERVIEW_WINTAB_VIA_BRIDGE: AtomicBool = AtomicBool::new(false);
static OVERVIEW_WIN_TAB_OPENED_MS: AtomicU64 = AtomicU64::new(0);
static NATIVE_ALTTAB_ACTIVE: AtomicBool = AtomicBool::new(false);
static NATIVE_ALTTAB_VIA_BRIDGE: AtomicBool = AtomicBool::new(false);
static NATIVE_ALTTAB_OPENED_MS: AtomicU64 = AtomicU64::new(0);
static HOME_MUSIC_DIRTY: AtomicBool = AtomicBool::new(false);
static WP_VIDEO_HARD_PAUSED: AtomicBool = AtomicBool::new(false);
static LAST_MOUSE_DRAG_END_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static INTERSTELLAR_LOCKED_MIRROR: AtomicBool = AtomicBool::new(false);

fn set_home_wallpaper_video_paused(home: &WebView, paused: bool) {
    WP_VIDEO_HARD_PAUSED.store(paused, Ordering::Relaxed);
    let js = if paused {
        "window.__setWallpaperVideoPaused && window.__setWallpaperVideoPaused(true);"
    } else {
        "window.__setWallpaperVideoPaused && window.__setWallpaperVideoPaused(false);"
    };
    let _ = home.evaluate_script(js);
}

struct CachedAuxEntry<T> {
    stamp: Option<SystemTime>,
    val: T,
}

#[derive(Default)]
struct HomeAuxDiskCache {
    alarms: Option<CachedAuxEntry<Vec<AlarmItem>>>,
    self_dev_sid: Option<CachedAuxEntry<String>>,
    self_dev_hist: Option<CachedAuxEntry<Vec<SelfDevRecord>>>,
    has_api_key: Option<CachedAuxEntry<bool>>,
    has_tts_key: Option<CachedAuxEntry<bool>>,
    voice_packs: Option<(Option<SystemTime>, String, Vec<String>, Vec<immersive_deck::ai_copilot::VoicePackSpec>)>,
}

static HOME_AUX_CACHE: std::sync::OnceLock<std::sync::Mutex<HomeAuxDiskCache>> =
    std::sync::OnceLock::new();

fn file_mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).ok().and_then(|m| m.modified().ok())
}

fn sync_home_state(home: &WebView, cfg: &AppConfig, media: &MediaServerHandle, data_dir: &Path) {
    if !HOME_AWAKE_MIRROR.load(Ordering::Relaxed) {
        HOME_STATE_DIRTY.store(true, Ordering::Relaxed);
        return;
    }
    sync_home_state_force(home, cfg, media, data_dir);
}

fn sync_home_state_force(home: &WebView, cfg: &AppConfig, media: &MediaServerHandle, data_dir: &Path) {
    HOME_STATE_DIRTY.store(false, Ordering::Relaxed);
    let cache_lock = HOME_AUX_CACHE.get_or_init(|| std::sync::Mutex::new(HomeAuxDiskCache::default()));
    let (voice_packs, self_dev_sid, self_dev_hist, alarms, has_api_key, has_tts_key) =
        if let Ok(mut c) = cache_lock.lock() {
            let alarms_mt = file_mtime(&data_dir.join("alarms.json"));
            let alarms = match &c.alarms {
                Some(e) if e.stamp == alarms_mt => e.val.clone(),
                _ => {
                    let v = load_alarms(data_dir);
                    c.alarms = Some(CachedAuxEntry { stamp: alarms_mt, val: v.clone() });
                    v
                }
            };

            let sid_mt = file_mtime(&data_dir.join("self_dev_session.txt"));
            let sid = match &c.self_dev_sid {
                Some(e) if e.stamp == sid_mt => e.val.clone(),
                _ => {
                    let v = read_self_dev_session_id(data_dir).unwrap_or_default();
                    c.self_dev_sid = Some(CachedAuxEntry { stamp: sid_mt, val: v.clone() });
                    v
                }
            };

            let hist_mt = file_mtime(&data_dir.join("self_dev_history.json"));
            let hist = match &c.self_dev_hist {
                Some(e) if e.stamp == hist_mt => e.val.clone(),
                _ => {
                    let v = load_self_dev_history(data_dir);
                    c.self_dev_hist = Some(CachedAuxEntry { stamp: hist_mt, val: v.clone() });
                    v
                }
            };

            let ak_mt = file_mtime(&data_dir.join("ai_api_key.txt")).or_else(|| file_mtime(&data_dir.join("deepseek_key.txt")));
            let has_ak = match &c.has_api_key {
                Some(e) if e.stamp == ak_mt => e.val,
                _ => {
                    let v = !load_api_key(data_dir).is_empty();
                    c.has_api_key = Some(CachedAuxEntry { stamp: ak_mt, val: v });
                    v
                }
            };

            let tk_mt = file_mtime(&data_dir.join("tts_api_key.txt"));
            let has_tk = match &c.has_tts_key {
                Some(e) if e.stamp == tk_mt => e.val,
                _ => {
                    let v = !load_tts_api_key(data_dir).is_empty();
                    c.has_tts_key = Some(CachedAuxEntry { stamp: tk_mt, val: v });
                    v
                }
            };

            let vp_mt = file_mtime(&data_dir.join("assets").join("tts_cache").join("packs"));
            let active_vp = cfg.settings.ai.active_voice_pack.clone();
            let disabled_vp = cfg.settings.ai.disabled_voice_packs.clone();
            let vpacks = match &c.voice_packs {
                Some((st, act, dis, list)) if *st == vp_mt && *act == active_vp && *dis == disabled_vp => {
                    list.clone()
                }
                _ => {
                    let v = list_voice_packs(data_dir, cfg);
                    c.voice_packs = Some((vp_mt, active_vp, disabled_vp, v.clone()));
                    v
                }
            };

            (vpacks, sid, hist, alarms, has_ak, has_tk)
        } else {
            (
                list_voice_packs(data_dir, cfg),
                read_self_dev_session_id(data_dir).unwrap_or_default(),
                load_self_dev_history(data_dir),
                load_alarms(data_dir),
                !load_api_key(data_dir).is_empty(),
                !load_tts_api_key(data_dir).is_empty(),
            )
        };

    let payload = json!({
        "type": "state_sync",
        "config": cfg,
        "capabilities": list_all_capabilities(cfg),
        "voice_packs": voice_packs,
        "turrets": get_cached_live_turrets(data_dir),
        "self_dev": {
            "session_id": self_dev_sid,
            "history": self_dev_hist,
        },
        "alarms": alarms,
        "calendar_upcoming": build_upcoming_occurrences(&cfg.calendar_events, local_solar_today()),
        "has_api_key": has_api_key,
        "has_tts_api_key": has_tts_key,
        "is_elevated": is_current_process_elevated(),
        "media_base": format!("http://127.0.0.1:{}", media.port),
        "media_token": media.token,
    });
    eval_home(home, &payload);
}

fn send_toast(home: &WebView, msg: &str) {
    eval_home(home, &json!({ "type": "toast", "message": msg }));
}

fn push_recent_to_content(cwv: &WebView, recent: &[RecentEntry]) {
    if let Ok(json_str) = serde_json::to_string(recent) {
        let js = format!("window.__imdeckSetRecent && window.__imdeckSetRecent({});", json_str);
        let _ = cwv.evaluate_script(&js);
    }
}

fn is_generic_site_title(t: &str) -> bool {
    matches!(
        t.trim(),
        "" | "腾讯视频" | "哔哩哔哩" | "抖音" | "爱奇艺" | "优酷" | "YouTube" | "沉浸浏览" | "Bad Request"
    )
}

static ORG_STUDIO_CHILD: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);
static FH_SEARCH_SEQ: AtomicU64 = AtomicU64::new(0);
static FH_SPOTLIGHT_SEQ: AtomicU64 = AtomicU64::new(0);
static FH_RADAR_SEQ: AtomicU64 = AtomicU64::new(0);
static CC_SNAP_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

fn restore_external_windows_integrations() {
    // Restore PowerToys Keyboard Manager backup if setup_env.ps1 created one.
    // Note: intentionally keep ImmersiveDeck_CyberusService and HKCU Run auto-start intact so
    // rebooting Windows ALWAYS auto-starts ImmersiveDeck.
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let pt_dir = PathBuf::from(local)
            .join("Microsoft")
            .join("PowerToys")
            .join("Keyboard Manager");
        let pt_cfg = pt_dir.join("default.json");
        let pt_bak = pt_dir.join("default.json.imdeck.bak");
        if pt_bak.is_file() {
            let _ = std::fs::copy(&pt_bak, &pt_cfg);
            let _ = std::fs::remove_file(&pt_bak);
        }
    }
}

fn shutdown_org_studio_server() {
    if let Ok(mut guard) = ORG_STUDIO_CHILD.lock() {
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn ensure_org_studio_server() -> Result<String, String> {
    use std::net::{SocketAddr, TcpStream};
    use std::os::windows::process::CommandExt;

    let addr: SocketAddr = "127.0.0.1:18765".parse().unwrap();
    let url = "http://127.0.0.1:18765/".to_string();
    if TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok() {
        return Ok(url);
    }
    let Ok(mut guard) = ORG_STUDIO_CHILD.lock() else {
        return Err("Studio 服务锁异常".into());
    };
    if TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok() {
        return Ok(url);
    }
    if let Some(ref mut prev) = *guard {
        if prev.try_wait().ok().flatten().is_some() {
            *guard = None;
        }
    }
    if guard.is_none() {
        let py = resolve_python_exe()
            .ok_or_else(|| "未检测到本机 Python 环境，无法启动 Studio 服务".to_string())?;
        let script = resolve_bundled_script("org_studio/server.py")
            .or_else(|| resolve_bundled_script("org_studio\\server.py"))
            .ok_or_else(|| "未找到 org_studio/server.py 脚本文件".to_string())?;

        let child = std::process::Command::new(&py)
            .arg(&script)
            .arg("--port")
            .arg("18765")
            .creation_flags(0x0800_0000)
            .spawn()
            .map_err(|e| format!("启动 Studio 服务失败: {}", e))?;
        *guard = Some(child);
    }

    for _ in 0..30 {
        thread::sleep(Duration::from_millis(100));
        if TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok() {
            return Ok(url);
        }
    }
    Err("Studio 本地服务启动超时，请检查 18765 端口".into())
}

fn launch_url_in_edge_app(url: &str, incognito: bool) -> bool {
    if !is_safe_http_url(url) {
        return false;
    }
    let edge_candidates = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ];
    let edge_bin = edge_candidates
        .iter()
        .find(|p| std::path::Path::new(p).is_file())
        .copied()
        .unwrap_or("msedge.exe");
    let prev_edge_hwnds = snapshot_visible_edge_hwnds();
    let mut cmd = std::process::Command::new(edge_bin);
    if incognito {
        cmd.arg("--inprivate");
    }
    if cmd
        .arg(format!("--app={}", url))
        .arg("--start-maximized")
        .arg("--force-dark-mode")
        .spawn()
        .is_ok()
    {
        spawn_dark_titlebar_watcher_for_new_edge(prev_edge_hwnds);
        return true;
    }
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    use std::os::windows::process::CommandExt;
    std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .is_ok()
}

fn record_recent_visit(cfg: &mut AppConfig, item_id: &str, title: &str, url: &str) {
    if !is_safe_http_url(url) || is_noise_history_url(url) {
        return;
    }
    let prev_title = cfg
        .recent_visits
        .iter()
        .find(|r| r.url.eq_ignore_ascii_case(url))
        .map(|r| r.title.clone());
    let incoming = title.trim();
    let clean_title = if !incoming.is_empty() && !is_generic_site_title(incoming) {
        incoming.to_string()
    } else if let Some(pt) = prev_title.filter(|p| !p.trim().is_empty() && !is_generic_site_title(p)) {
        pt
    } else if !incoming.is_empty() {
        incoming.to_string()
    } else {
        url.to_string()
    };
    cfg.recent_visits.retain(|r| !r.url.eq_ignore_ascii_case(url));
    cfg.recent_visits.insert(
        0,
        RecentEntry {
            title: clean_title,
            url: url.to_string(),
            item_id: item_id.to_string(),
            visited_at: now_secs(),
        },
    );
    cfg.recent_visits.truncate(120);
}

fn sync_last_open_webs(cfg: &mut AppConfig, browser_wins: &[BrowserWin]) {
    if browser_wins.is_empty() {
        return;
    }
    let normal_webs: Vec<RecentEntry> = browser_wins
        .iter()
        .filter(|b| !b.incognito && is_safe_http_url(&b.url))
        .map(|b| RecentEntry {
            title: b.title.clone(),
            url: b.url.clone(),
            item_id: b.item_id.clone(),
            visited_at: now_secs(),
        })
        .collect();
    if !normal_webs.is_empty() {
        cfg.last_open_webs = normal_webs;
    }
}

fn query_window_needles(raw: &str) -> Vec<String> {
    let q = raw.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut out = vec![q.clone()];
    let aliases: &[(&[&str], &[&str])] = &[
        (&["qq音乐", "qq 音乐", "音乐", "qqmusic"], &["qqmusic", "qq音乐", "cloudmusic", "网易云"]),
        (&["网易云", "云音乐"], &["cloudmusic", "网易云"]),
        (&["微信", "wechat", "weixin"], &["weixin", "wechat", "微信"]),
        (&["反重力", "antigravity"], &["antigravity", "反重力"]),
        (&["b站", "哔哩", "bilibili"], &["哔哩", "bilibili"]),
        (&["抖音", "douyin"], &["抖音", "douyin"]),
        (&["淘宝", "taobao"], &["淘宝", "taobao"]),
        (&["腾讯视频"], &["腾讯视频", "v.qq.com"]),
        (&["爱奇艺", "iqiyi"], &["爱奇艺", "iqiyi"]),
        (&["wegame"], &["wegame"]),
        (&["clash", "代理"], &["clash"]),
        (&["文件", "资源管理器", "explorer"], &["explorer", "文件资源管理器"]),
        (&["浏览器", "edge", "chrome"], &["msedge", "chrome"]),
        (&["终端", "powershell", "cmd"], &["windowsterminal", "powershell", "cmd"]),
        (&["zcode"], &["zcode"]),
    ];
    for (triggers, targets) in aliases {
        if triggers.iter().any(|t| q.contains(t)) {
            for tgt in *targets {
                if !out.iter().any(|x| x == tgt) {
                    out.push((*tgt).to_string());
                }
            }
        }
    }
    out
}

fn find_matching_window_hwnd(
    raw_query: &str,
    browser_wins: &[BrowserWin],
    icons_dir: &Path,
) -> Option<(isize, String)> {
    let needles = query_window_needles(raw_query);
    if needles.is_empty() {
        return None;
    }
    for bw in browser_wins {
        let t = bw.title.to_ascii_lowercase();
        let u = bw.url.to_ascii_lowercase();
        let bk = bw.brand_key.as_deref().unwrap_or("").to_ascii_lowercase();
        if needles.iter().any(|n| t.contains(n) || u.contains(n) || bk.contains(n)) {
            return Some((bw.hwnd.0 as isize, bw.title.clone()));
        }
    }
    let all_wins = list_running_windows(icons_dir);
    for w in &all_wins {
        let t = w.title.to_ascii_lowercase();
        let p = w.process_name.to_ascii_lowercase();
        if needles.iter().any(|n| t.contains(n) || p.contains(n)) {
            return Some((w.hwnd, w.title.clone()));
        }
    }
    None
}

fn full_rect(w: u32, h: u32) -> Rect {
    Rect {
        position: PhysicalPosition::new(0, 0).into(),
        size: PhysicalSize::new(w, h).into(),
    }
}

fn smart_send_media_action(act: &str, last_music_state: &Arc<RwLock<Option<Value>>>) -> Result<String, String> {
    if act == "restart" {
        grant_explicit_music_replay(None, 15);
        return send_media_key("prev").map(|_| "已重头播放当前歌曲".to_string());
    }
    if act == "next" {
        if let Some(res) = step_locked_music_scope(1) {
            return Ok(res);
        }
        // Directly play the next guaranteed-unplayed-today song from our 160+ shuffled pool
        // so QQMusic's stale internal queue ("三天三夜" / "趁早") NEVER hijacks Next!
        if let Ok(res) = play_next_unplayed_random_song() {
            return Ok(res);
        }
    }
    if act == "prev" {
        grant_explicit_music_replay(None, 15);
        if let Some(res) = step_locked_music_scope(-1) {
            return Ok(res);
        }
        if let Some(res) = play_prev_from_random_history() {
            return Ok(res);
        }
    }
    if act == "pause" {
        // 1. Directly invoke WinRT SMTC TryPauseAsync on playing music/media sessions (works even inside VALORANT!)
        if smtc_direct_media_control("pause") {
            return Ok("已暂停当前播放".to_string());
        }
        let music_playing = last_music_state
            .read()
            .ok()
            .and_then(|g| {
                g.as_ref().map(|v| {
                    v.get("active").and_then(|x| x.as_bool()).unwrap_or(false)
                        && v.get("playing").and_then(|x| x.as_bool()).unwrap_or(false)
                })
            })
            .unwrap_or(false);
        let any_other_audio = query_app_audio_states().iter().any(|a| a.active && !a.muted);
        if music_playing || any_other_audio {
            return send_media_key("play_pause").map(|_| "已暂停当前播放".to_string());
        }
        return Ok("当前已处于暂停状态".to_string());
    }
    if act == "play" || act == "resume" {
        let music_playing = last_music_state
            .read()
            .ok()
            .and_then(|g| {
                g.as_ref().map(|v| {
                    v.get("active").and_then(|x| x.as_bool()).unwrap_or(false)
                        && v.get("playing").and_then(|x| x.as_bool()).unwrap_or(false)
                })
            })
            .unwrap_or(false);
        if music_playing {
            return Ok("已经在播放啦".to_string());
        }
        if smtc_direct_media_control("play") {
            return Ok("已恢复播放".to_string());
        }
        return send_media_key("play_pause").map(|_| "已恢复播放".to_string());
    }
    if act == "prev" {
        // QQMusic / Spotify treat a single PREV press after >2.5s as "restart from 0:00".
        // Automatically double-tap PREV (160ms apart) so "切回上一首" truly jumps to the previous track!
        let pos = last_music_state
            .read()
            .ok()
            .and_then(|g| g.as_ref().and_then(|v| v.get("pos")).and_then(|p| p.as_f64()))
            .unwrap_or(5.0);
        send_media_key("prev")?;
        if pos >= 2.2 {
            thread::spawn(|| {
                thread::sleep(Duration::from_millis(165));
                let _ = send_media_key("prev");
            });
        }
        return Ok("已切回上一首歌".to_string());
    }
    send_media_key(act).map(|s| s.to_string())
}

fn collect_live_media_context_lines(
    last_music_state: &Arc<RwLock<Option<Value>>>,
    browser_wins: &[BrowserWin],
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    if let Ok(g) = last_music_state.read() {
        if let Some(ref mst) = *g {
            if mst.get("active").and_then(|x| x.as_bool()).unwrap_or(false) {
                let mt = mst.get("title").and_then(|x| x.as_str()).unwrap_or("");
                let ma = mst.get("artist").and_then(|x| x.as_str()).unwrap_or("");
                let mp = if mst.get("playing").and_then(|x| x.as_bool()).unwrap_or(false) {
                    "正在播放"
                } else {
                    "已暂停"
                };
                if !mt.is_empty() {
                    lines.push(format!("【QQ音乐{}】《{}》- {}", mp, mt, ma));
                }
            }
        }
    }
    let audible: Vec<String> = query_app_audio_states()
        .into_iter()
        .filter(|a| a.active && !a.muted)
        .map(|a| a.process)
        .collect();
    if !audible.is_empty() {
        lines.push(format!("【当前系统发声进程】{}", audible.join(", ")));
    }
    for b in browser_wins {
        lines.push(format!("内置网页:{}", b.title));
    }
    lines
}

fn pause_other_playing_audio(
    last_music_state: &Arc<RwLock<Option<Value>>>,
    browser_wins: &[BrowserWin],
    except_item_id: Option<&str>,
) {
    for bw in browser_wins {
        if except_item_id.map(|id| id == bw.item_id).unwrap_or(false) {
            continue;
        }
        let _ = bw.webview.evaluate_script("window.__imdeckPauseMedia && window.__imdeckPauseMedia();");
    }
    let music_playing = last_music_state
        .read()
        .ok()
        .and_then(|g| {
            g.as_ref().map(|v| {
                v.get("active").and_then(|x| x.as_bool()).unwrap_or(false)
                    && v.get("playing").and_then(|x| x.as_bool()).unwrap_or(false)
            })
        })
        .unwrap_or(false);
    if music_playing {
        let _ = send_media_key("play_pause");
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn browser_windows_payload(wins: &[BrowserWin]) -> Vec<Value> {
    wins.iter()
        .map(|b| {
            json!({
                "win_id": b.win_id,
                "hwnd": b.hwnd.0 as isize,
                "item_id": b.item_id,
                "title": b.title,
                "url": b.url,
                "brand_key": b.brand_key,
                "accent_color": b.accent_color,
                "incognito": b.incognito,
            })
        })
        .collect()
}

fn builtin_web_allowed(cfg: &AppConfig) -> bool {
    is_allowed_in_mode(&cfg.settings.active_mode, &cfg.settings.mode_profiles, "ImmersiveDeck", true)
}

/// Resolves which DesktopSpace owns a given running window:
/// 1. Explicit runtime assignment (`explicit_map`) if that desktop still exists
/// 2. Unique specialized desktop match (e.g. VALORANT/WeGame -> 游戏桌面, Bilibili/PotPlayer -> 观影桌面)
/// 3. Primary desktop (`desktop_spaces[0]`, i.e., 主桌面) for shared/general apps
fn resolve_window_desktop_id(
    cfg: &AppConfig,
    explicit_map: &HashMap<isize, String>,
    hwnd: isize,
    proc_name: &str,
    is_builtin_web: bool,
) -> String {
    let fallback = cfg
        .settings
        .desktop_spaces
        .first()
        .map(|d| d.id.clone())
        .unwrap_or_else(|| "desktop-1".to_string());
    if let Some(assigned) = explicit_map.get(&hwnd) {
        if cfg.settings.desktop_spaces.iter().any(|d| &d.id == assigned) {
            return assigned.clone();
        }
    }
    let specialized_matches: Vec<&DesktopSpace> = cfg
        .settings
        .desktop_spaces
        .iter()
        .filter(|d| d.mode_id != "all")
        .filter(|d| is_allowed_in_mode(&d.mode_id, &cfg.settings.mode_profiles, proc_name, is_builtin_web))
        .collect();
    if specialized_matches.len() == 1 {
        return specialized_matches[0].id.clone();
    }
    fallback
}

/// Applies independent per-mode audio/display automation and per-desktop/mode Wallpaper Engine scenes.
/// 100% 0-black-screen silky switching:
/// - Audio output switch runs immediately (~10ms COM switch, 0 flicker).
/// - DDC/CI color/brightness style preset runs after a 420ms debounce with generation cancellation
///   (never forces unsupported hardware dual-mode resolution swaps).
fn spawn_mode_hardware_automation(cfg: &AppConfig, hw_gen: &Arc<AtomicU64>) -> Vec<String> {
    let mut notes: Vec<String> = Vec::new();
    let active_mode = cfg
        .settings
        .mode_profiles
        .iter()
        .find(|m| m.id == cfg.settings.active_mode)
        .cloned();

    // 1. Optional Wallpaper Engine scene trigger when effective wallpaper is a WE scene
    if let Some((wp_path, wp_kind)) = resolve_effective_wallpaper(&cfg.settings) {
        if wp_kind == "scene" && !wp_path.trim().is_empty() {
            if let Some(we_exe) = find_wallpaper_engine_exe() {
                let _ = std::process::Command::new(&we_exe)
                    .args(["-control", "openWallpaper", "-file", &wp_path])
                    .spawn();
            }
        }
    }

    let Some(mode) = active_mode else {
        return notes;
    };

    // 2. Instant ~10ms audio output switch (zero black screen)
    if let Some(q) = mode.audio_device_query.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let q_owned = q.to_string();
        notes.push(format!("音频→{}", q_owned));
        thread::spawn(move || {
            let _ = switch_audio_output_device(&q_owned);
        });
    }

    // 3. Debounced 0-black-screen DDC/CI color style preset
    let target_style = mode.display_style_id.as_deref().and_then(|sid| {
        cfg.display_styles.iter().find(|s| s.id == sid).cloned()
    });
    if let Some(ref st) = target_style {
        notes.push(format!("色彩→{}", st.name));
    }

    if let Some(st) = target_style {
        let my_gen = hw_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let hw_gen_bg = Arc::clone(hw_gen);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(420));
            if hw_gen_bg.load(Ordering::SeqCst) != my_gen {
                return;
            }
            let dgen = next_display_generation();
            let _ = apply_style_values_for_gen(
                dgen,
                st.brightness,
                st.contrast,
                Some(st.sharpness),
                st.color_preset,
                st.red,
                st.green,
                st.blue,
                st.scene_mode,
            );
        });
    }
    notes
}

fn ensure_webview2_runtime_available() -> bool {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    let mut ver = PWSTR::null();
    let hr = unsafe {
        webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString(
            PCWSTR::null(),
            &mut ver,
        )
    };
    if hr.is_ok() && !ver.is_null() {
        unsafe { CoTaskMemFree(Some(ver.0 as *const _)) };
        return true;
    }
    let title: Vec<u16> = "ImmersiveDeck - 缺少系统 WebView2 运行库\0"
        .encode_utf16()
        .collect();
    let body: Vec<u16> = "当前精简版 Windows 未安装 Microsoft Edge WebView2 Runtime。\n\n请先安装微软官方 WebView2 Runtime（约 2MB 在线引导包）后重新双击 ImmersiveDeck.exe：\nhttps://developer.microsoft.com/microsoft-edge/webview2/\0"
        .encode_utf16()
        .collect();
    unsafe {
        let _ = MessageBoxW(
            HWND::default(),
            PCWSTR::from_raw(body.as_ptr()),
            PCWSTR::from_raw(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
    false
}

fn main() {
    // Short-lived elevated helper invocation triggered via Windows UAC ("runas") from Settings UI.
    // Runs BEFORE WebView2 & single-instance mutex so it cleanly updates Task Scheduler and relaunches!
    let cli_args: Vec<String> = std::env::args().collect();
    if cli_args.iter().any(|a| a == "--apply-elevated-autostart" || a == "--revert-elevated-autostart") {
        let enable = cli_args.iter().any(|a| a == "--apply-elevated-autostart");
        if let Ok(exe) = std::env::current_exe() {
            let _ = apply_elevated_autostart_cli(enable, &exe);
        }
        return;
    }

    if !ensure_webview2_runtime_available() {
        return;
    }

    // Enable full Chromium/Edge hardware HEVC (H.265) / MediaFoundation D3D11 GPU decoding, zero-copy video,
    // and 4GB V8 renderer heap BEFORE creating WebView2 contexts — prevents 4K/3DMAX WASM software-decode OOM crashes!
    std::env::set_var(
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
        "--enable-features=PlatformHEVCDecoderSupport,MediaFoundationClearPlayback,HardwareMediaKeyHandling --enable-gpu-rasterization --enable-zero-copy --ignore-gpu-blocklist --js-flags=--max-old-space-size=4096 --autoplay-policy=no-user-gesture-required",
    );

    let _single_guard = match try_acquire_single_instance() {
        Some(h) => h,
        None => return,
    };

    let start_in_tray = std::env::args().any(|a| a == "--tray");
    let data_dir = app_data_dir();
    let config_path = data_dir.join("config.json");
    let assets_dir = data_dir.join("assets");
    let icons_dir = data_dir.join("icons");
    let web_profile_dir = data_dir.join("WebProfile");
    let _ = std::fs::create_dir_all(&assets_dir);
    let _ = std::fs::create_dir_all(&icons_dir);
    let _ = std::fs::create_dir_all(&web_profile_dir);
    // Clear any prior manual_quit.flag on launch so Cyberus Guardian arms 100% auto-resurrection
    let _ = std::fs::remove_file(data_dir.join("manual_quit.flag"));

    // Safety panic hook: always restore Windows taskbar & un-duck audio if an unexpected panic ever occurs
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        set_windows_taskbar_visible(true);
        let _ = duck_other_app_audio(false, 1.0);
        prev_hook(info);
    }));

    let mut cfg = load_or_create_config(&config_path);
    {
        let mut startup_changed = false;
        // Migrate Cyberus Voice hotkey from Alt+V -> Alt+S so Alt+V is dedicated to the redesigned VisionOS Clipboard Studio
        if cfg.settings.ai.voice_hotkey.trim().eq_ignore_ascii_case("Alt+V") {
            cfg.settings.ai.voice_hotkey = "Alt+S".to_string();
            startup_changed = true;
        }
        let today = local_date_key_now();
        let (todo_changed, _) = refresh_todos_for_day(&mut cfg, &today);
        let cal_rem_changed = sync_calendar_reminders_to_todos(
            &cfg.calendar_events,
            &mut cfg.todos,
            local_solar_today(),
            now_secs(),
        );
        if cal_rem_changed {
            let _ = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
        }
        if todo_changed || cal_rem_changed || startup_changed {
            let _ = save_config(&config_path, &cfg);
        }
        // Self-heal boot auto-start without letting a Medium-integrity HKCU\Run entry race against
        // an elevated `ImmersiveDeck_CyberusService` Scheduled Task on Windows logon!
        if cfg.settings.auto_start {
            let exe_opt = std::env::current_exe().ok();
            thread::spawn(move || {
                use std::os::windows::process::CommandExt;
                let has_task = std::process::Command::new("schtasks")
                    .args(["/query", "/tn", "ImmersiveDeck_CyberusService"])
                    .creation_flags(0x0800_0000)
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                if has_task {
                    let _ = std::process::Command::new("schtasks")
                        .args(["/change", "/tn", "ImmersiveDeck_CyberusService", "/enable"])
                        .creation_flags(0x0800_0000)
                        .output();
                    if let Some(ref exe) = exe_opt {
                        let _ = set_auto_start(false, exe);
                    }
                } else if let Some(ref exe) = exe_opt {
                    let _ = set_auto_start(true, exe);
                }
            });
        }
    }
    let mut cfg_dirty = false;
    if !cfg.items.iter().any(|i| i.kind == ItemKind::Game) {
        let scanned = scan_default_game_libraries(&icons_dir);
        if merge_scanned_games(&mut cfg, scanned) > 0 {
            cfg_dirty = true;
        }
    }
    if ensure_ai_domain_defaults(&mut cfg) {
        cfg_dirty = true;
    }
    let orig_rv = cfg.recent_visits.len();
    cfg.recent_visits.retain(|r| !is_noise_history_url(&r.url));
    cfg.last_open_webs.retain(|r| !is_noise_history_url(&r.url));
    if cfg.recent_visits.len() != orig_rv {
        cfg_dirty = true;
    }
    if cfg_dirty {
        let _ = save_config(&config_path, &cfg);
    }
    sync_active_mode_filter(&data_dir, &cfg);

    let allow_roots = Arc::new(RwLock::new(collect_allow_roots(&cfg, &data_dir)));
    let media_server = MediaServerHandle::start(Arc::clone(&allow_roots))
        .expect("Failed to start local media server");

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy: EventLoopProxy<UserEvent> = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("ImmersiveDeck")
        .with_decorations(false)
        .with_undecorated_shadow(false)
        .with_resizable(false)
        .with_visible(false)
        .build(&event_loop)
        .expect("Failed to create window");

    let home_win_id = window.id();
    let hwnd = HWND(window.hwnd() as *mut _);
    apply_toolwindow_overlay_style(hwnd);
    let p_wind = proxy.clone();
    let p_dbl = proxy.clone();
    let p_disp = proxy.clone();
    let p_rawhk = proxy.clone();
    let p_rawvoice = proxy.clone();
    let p_rawshot = proxy.clone();
    let p_rawsysmon = proxy.clone();
    let p_winsrch = proxy.clone();
    let p_rawesc = proxy.clone();
    set_display_change_callback(move || {
        let _ = p_disp.send_event(UserEvent::DisplayChanged);
        // GPU / DXGI mode switches (e.g. 1080p 300Hz <-> 4K 160Hz) can settle MonitorInfo rects
        // 150-800ms after WM_DISPLAYCHANGE arrives; fire two silent follow-up refit checks!
        let p_follow = p_disp.clone();
        thread::spawn(move || {
            for wait_ms in [320u64, 950u64] {
                thread::sleep(Duration::from_millis(wait_ms));
                let _ = p_follow.send_event(UserEvent::DisplayChanged);
            }
        });
    });
    set_primary_raw_hotkey_callback(&cfg.settings.hotkey, move || {
        let _ = p_rawhk.send_event(UserEvent::HotkeyTriggered);
    });
    set_voice_raw_hotkey_callback(&cfg.settings.ai.voice_hotkey, move || {
        let _ = p_rawvoice.send_event(UserEvent::VoiceCopilotHotkey);
    });
    set_screenshot_raw_hotkey_callback("Alt+A", move || {
        let _ = p_rawshot.send_event(UserEvent::ScreenshotHotkey);
    });
    set_sysmon_raw_hotkey_callback("Alt+G", move || {
        let _ = p_rawsysmon.send_event(UserEvent::SysMonitorHotkey);
    });
    let p_rawfh = proxy.clone();
    set_filehub_raw_hotkey_callback("Alt+E", move || {
        let _ = p_rawfh.send_event(UserEvent::FileHubHotkey);
    });
    let p_rawsnap = proxy.clone();
    set_snap_raw_hotkey_callback("Alt+W", move || {
        let _ = p_rawsnap.send_event(UserEvent::SnapHudHotkey);
    });
    let p_rawcb = proxy.clone();
    set_clipboard_raw_hotkey_callback("Alt+V", move || {
        let _ = p_rawcb.send_event(UserEvent::ClipboardHotkey);
    });
    set_win_search_enabled(cfg.settings.win_key_deck_search);
    set_win_search_callback(move || {
        let _ = p_winsrch.send_event(UserEvent::WinSearchTriggered);
    });
    let p_winrel = proxy.clone();
    set_win_release_callback(move || {
        if !OVERVIEW_WINTAB_VIA_BRIDGE.load(Ordering::Relaxed) {
            let _ = p_winrel.send_event(UserEvent::RawWinReleased);
        }
    });
    let p_altrel = proxy.clone();
    set_alt_release_callback(move || {
        if !NATIVE_ALTTAB_VIA_BRIDGE.load(Ordering::Relaxed) {
            let _ = p_altrel.send_event(UserEvent::RawAltReleased);
        }
    });
    let p_winev = proxy.clone();
    start_window_event_watcher(
        move || {
            let _ = p_winev.send_event(UserEvent::WindowCountChangedRefresh);
        },
        move |_dragging| {
            LAST_MOUSE_DRAG_END_MS.store(raw_monotonic_ms(), Ordering::Relaxed);
        },
    );

    let p_bridge = proxy.clone();
    set_alttab_bridge_callback(move |act| match act {
        BridgeAction::StepFwd => {
            NATIVE_ALTTAB_VIA_BRIDGE.store(true, Ordering::Relaxed);
            let _ = p_bridge.send_event(UserEvent::NativeAltTabHotkey(1));
        }
        BridgeAction::StepRev => {
            NATIVE_ALTTAB_VIA_BRIDGE.store(true, Ordering::Relaxed);
            let _ = p_bridge.send_event(UserEvent::NativeAltTabHotkey(-1));
        }
        BridgeAction::Confirm => {
            NATIVE_ALTTAB_VIA_BRIDGE.store(false, Ordering::Relaxed);
            let _ = p_bridge.send_event(UserEvent::RawAltReleased);
        }
        BridgeAction::Cancel => {
            NATIVE_ALTTAB_VIA_BRIDGE.store(false, Ordering::Relaxed);
            let _ = p_bridge.send_event(UserEvent::NativeAltTabCancel);
        }
        BridgeAction::WinTabStepFwd => {
            OVERVIEW_WINTAB_VIA_BRIDGE.store(true, Ordering::Relaxed);
            suppress_win_search_ms(1200);
            let _ = p_bridge.send_event(UserEvent::OverviewDirectHotkey(1));
        }
        BridgeAction::WinTabStepRev => {
            OVERVIEW_WINTAB_VIA_BRIDGE.store(true, Ordering::Relaxed);
            suppress_win_search_ms(1200);
            let _ = p_bridge.send_event(UserEvent::OverviewDirectHotkey(-1));
        }
        BridgeAction::WinTabConfirm => {
            OVERVIEW_WINTAB_VIA_BRIDGE.store(false, Ordering::Relaxed);
            suppress_win_search_ms(1200);
            let _ = p_bridge.send_event(UserEvent::WinTabBridgeConfirm);
        }
        BridgeAction::WinTabCancel => {
            OVERVIEW_WINTAB_VIA_BRIDGE.store(false, Ordering::Relaxed);
            suppress_win_search_ms(1200);
            let _ = p_bridge.send_event(UserEvent::WinTabBridgeCancel);
        }
        BridgeAction::WinDToggle => {
            suppress_win_search_ms(950);
            let _ = p_bridge.send_event(UserEvent::WinDRawPressed);
        }
    });
    set_raw_escape_callback(move || {
        let _ = p_rawesc.send_event(UserEvent::RawEscapePressed);
    });
    let p_unlock = proxy.clone();
    set_session_unlock_callback(move || {
        let _ = p_unlock.send_event(UserEvent::SessionUnlocked);
    });
    set_desktop_backdrop_locked(cfg.settings.desktop_mode);
    install_desktop_subclass(
        hwnd,
        move || {
            let _ = p_wind.send_event(UserEvent::WinDRawPressed);
        },
        move || {
            let _ = p_dbl.send_event(UserEvent::DoubleAltTriggered);
        },
    );

    let mut cur_w = 1920u32;
    let mut cur_h = 1080u32;

    // Disable Chromium native window occlusion throttling so the 4K live wallpaper NEVER freezes
    // when Cyberus Voice Overlay, WeGame, or windowed apps sit above ImmersiveDeck!
    let extra_wv_args = "--disable-features=CalculateNativeWinOcclusion --disable-renderer-backgrounding --disable-backgrounding-occluded-windows --autoplay-policy=no-user-gesture-required";
    let merged_wv_args = match std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS") {
        Ok(existing) if !existing.trim().is_empty() => format!("{} {}", existing, extra_wv_args),
        _ => extra_wv_args.to_string(),
    };
    std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", merged_wv_args);

    let mut home_ctx = WebContext::new(Some(data_dir.join("HomeProfile")));
    let mut content_ctx = WebContext::new(Some(web_profile_dir));

    let home_url = format!("http://127.0.0.1:{}/ui/index.html", media_server.port);
    let home_proxy = proxy.clone();
    let home_wv = WebViewBuilder::with_web_context(&mut home_ctx)
        .with_url(&home_url)
        .with_bounds(full_rect(cur_w, cur_h))
        .with_background_color((6, 7, 11, 255))
        .with_ipc_handler(move |req| {
            let _ = home_proxy.send_event(UserEvent::HomeIpc(req.body().to_string()));
        })
        .build_as_child(&window)
        .expect("Failed to build Home WebView");

    // Dedicated Transparent System-Topmost Frameless Voice Overlay (100% click-through & zero title!)
    let voice_ov_win = WindowBuilder::new()
        .with_title("")
        .with_decorations(false)
        .with_undecorated_shadow(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_visible(false)
        .build(&event_loop)
        .expect("Failed to create Voice Overlay window");
    let voice_ov_hwnd = HWND(voice_ov_win.hwnd() as *mut _);
    apply_transparent_topmost_overlay_style(voice_ov_hwnd, false);
    let voice_ov_url = format!("http://127.0.0.1:{}/ui/voice_overlay.html", media_server.port);
    let p_vov = proxy.clone();
    let voice_ov_wv = WebViewBuilder::with_web_context(&mut home_ctx)
        .with_url(&voice_ov_url)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_bounds(full_rect(760, 420))
        .with_ipc_handler(move |req| {
            let _ = p_vov.send_event(UserEvent::VoiceOverlayIpc(req.body().to_string()));
        })
        .build_as_child(&voice_ov_win)
        .expect("Failed to build Voice Overlay WebView");

    // Dedicated Transparent System-Topmost Top-Right Cyber Task HUD (WS_EX_NOACTIVATE — floats over games!)
    let top_hud_win = WindowBuilder::new()
        .with_title("")
        .with_decorations(false)
        .with_undecorated_shadow(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_visible(false)
        .build(&event_loop)
        .expect("Failed to create Top HUD window");
    let top_hud_hwnd = HWND(top_hud_win.hwnd() as *mut _);
    apply_transparent_topmost_overlay_style(top_hud_hwnd, true);
    let top_hud_url = format!("http://127.0.0.1:{}/ui/top_hud.html", media_server.port);
    let p_thud = proxy.clone();
    let top_hud_wv = WebViewBuilder::with_web_context(&mut home_ctx)
        .with_url(&top_hud_url)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_bounds(full_rect(380, 280))
        .with_ipc_handler(move |req| {
            let _ = p_thud.send_event(UserEvent::TopHudIpc(req.body().to_string()));
        })
        .build_as_child(&top_hud_win)
        .expect("Failed to build Top HUD WebView");

    // Dedicated Compact 68x68 Transparent Adaptive Floating Cyberus Orb (WS_EX_NOACTIVATE | HWND_TOPMOST)
    let orb_win = WindowBuilder::new()
        .with_title("")
        .with_decorations(false)
        .with_undecorated_shadow(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_visible(false)
        .build(&event_loop)
        .expect("Failed to create Cyberus Orb window");
    let orb_hwnd = HWND(orb_win.hwnd() as *mut _);
    apply_transparent_topmost_overlay_style(orb_hwnd, true);
    let orb_url = format!("http://127.0.0.1:{}/ui/cyberus_orb.html", media_server.port);
    let p_orb = proxy.clone();
    let orb_wv = WebViewBuilder::with_web_context(&mut home_ctx)
        .with_url(&orb_url)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_bounds(full_rect(68, 68))
        .with_ipc_handler(move |req| {
            let _ = p_orb.send_event(UserEvent::OrbIpc(req.body().to_string()));
        })
        .build_as_child(&orb_win)
        .expect("Failed to build Cyberus Orb WebView");

    // Dedicated System-Topmost Right-Edge 3D Floating Cards Overlay (floats above normal desktop apps, auto-hides in games!)
    let side_cards_win = WindowBuilder::new()
        .with_title("")
        .with_decorations(false)
        .with_undecorated_shadow(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_visible(false)
        .build(&event_loop)
        .expect("Failed to create Side Cards window");
    let side_cards_hwnd = HWND(side_cards_win.hwnd() as *mut _);
    apply_transparent_topmost_overlay_style(side_cards_hwnd, true);
    let side_cards_url = format!("http://127.0.0.1:{}/ui/side_cards.html", media_server.port);
    let p_sc = proxy.clone();
    let side_cards_wv = WebViewBuilder::with_web_context(&mut home_ctx)
        .with_url(&side_cards_url)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_bounds(full_rect(268, 420))
        .with_ipc_handler(move |req| {
            let _ = p_sc.send_event(UserEvent::SideCardsIpc(req.body().to_string()));
        })
        .build_as_child(&side_cards_win)
        .expect("Failed to build Side Cards WebView");
    let mut side_cards_visible = false;
    let mut side_cards_in_game_hidden = false;
    let mut native_alttab_open = false;
    let mut alttab_cards: Vec<Value> = Vec::new();
    let mut alttab_selected_idx: usize = 0;
    let mut last_native_alttab_at = Instant::now() - Duration::from_secs(10);
    let mut side_cards_previews: HashMap<String, String> = HashMap::new();
    let mut alttab_supervisor = DeckAltTabSupervisor::new();
    alttab_supervisor.sync(cfg.settings.native_alttab_enabled, hwnd.0 as isize);

    // Dedicated Pre-Warmed Fullscreen Topmost VisionOS Screenshot Studio (Alt+A — 0ms cold start!)
    let screenshot_win = WindowBuilder::new()
        .with_title("")
        .with_decorations(false)
        .with_undecorated_shadow(false)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_visible(false)
        .build(&event_loop)
        .expect("Failed to create Screenshot Studio window");
    let screenshot_hwnd = HWND(screenshot_win.hwnd() as *mut _);
    // Keep screenshot_hwnd un-owned (NEVER Progman-owned!) so HWND_TOPMOST always renders above all apps!
    apply_transparent_topmost_overlay_style(screenshot_hwnd, false);
    let screenshot_url = format!("http://127.0.0.1:{}/ui/screenshot_studio.html", media_server.port);
    let p_shot = proxy.clone();
    let screenshot_wv = WebViewBuilder::with_web_context(&mut home_ctx)
        .with_url(&screenshot_url)
        .with_background_color((5, 8, 17, 255))
        .with_bounds(full_rect(1280, 720))
        .with_ipc_handler(move |req| {
            let _ = p_shot.send_event(UserEvent::ScreenshotStudioIpc(req.body().to_string()));
        })
        .build_as_child(&screenshot_win)
        .expect("Failed to build Screenshot Studio WebView");
    let mut screenshot_active = false;
    let mut screenshot_mon_rect: (i32, i32, i32, i32) = (0, 0, 1920, 1080);
    let mut screenshot_hid_overlays = (false, false, false); // (orb, top_hud, side_cards)
    let mut pin_wins: Vec<PinWin> = Vec::new();
    let mut next_pin_id: u64 = 1;
    let long_shot_active = Arc::new(AtomicBool::new(false));
    let long_shot_stop = Arc::new(AtomicBool::new(false));
    let long_shot_cancel = Arc::new(AtomicBool::new(false));
    let long_shot_manual = Arc::new(AtomicBool::new(false));
    let long_shot_pin_on_finish = Arc::new(AtomicBool::new(false));
    let mut last_screenshot_hk_at = Instant::now() - Duration::from_secs(10);

    // Pre-warmed Floating VisionOS Long-Screenshot Live Control HUD (NOACTIVATE)
    let longshot_hud_win = WindowBuilder::new()
        .with_title("")
        .with_decorations(false)
        .with_undecorated_shadow(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_visible(false)
        .build(&event_loop)
        .expect("Failed to create LongShot HUD window");
    let longshot_hud_hwnd = HWND(longshot_hud_win.hwnd() as *mut _);
    apply_transparent_topmost_overlay_style(longshot_hud_hwnd, false);
    let longshot_hud_url = format!("http://127.0.0.1:{}/ui/longshot_hud.html", media_server.port);
    let p_lshud = proxy.clone();
    let longshot_hud_wv = WebViewBuilder::with_web_context(&mut home_ctx)
        .with_url(&longshot_hud_url)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_bounds(full_rect(460, 64))
        .with_ipc_handler(move |req| {
            let _ = p_lshud.send_event(UserEvent::LongShotHudIpc(req.body().to_string()));
        })
        .build_as_child(&longshot_hud_win)
        .expect("Failed to build LongShot HUD WebView");

    // Pre-warmed VisionOS Win+V Clipboard History Studio (0ms cold start!)
    let clipboard_win = WindowBuilder::new()
        .with_title("")
        .with_decorations(false)
        .with_undecorated_shadow(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_visible(false)
        .build(&event_loop)
        .expect("Failed to create Clipboard Studio window");
    let clipboard_win_id = clipboard_win.id();
    let clipboard_hwnd = HWND(clipboard_win.hwnd() as *mut _);
    apply_transparent_topmost_overlay_style(clipboard_hwnd, false);
    let clipboard_url = format!("http://127.0.0.1:{}/ui/clipboard_studio.html", media_server.port);
    let p_cb = proxy.clone();
    let clipboard_wv = WebViewBuilder::with_web_context(&mut home_ctx)
        .with_url(&clipboard_url)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_bounds(full_rect(440, 580))
        .with_ipc_handler(move |req| {
            let _ = p_cb.send_event(UserEvent::ClipboardStudioIpc(req.body().to_string()));
        })
        .build_as_child(&clipboard_win)
        .expect("Failed to build Clipboard Studio WebView");
    let mut clipboard_open = false;
    let mut clipboard_opened_at = Instant::now() - Duration::from_secs(10);
    let mut clipboard_prev_stage: Option<StageTarget> = None;
    let mut last_clipboard_hk_at = Instant::now() - Duration::from_secs(10);

    let clip_history_path = data_dir.join("clipboard_history.json");
    let clip_cache_dir = clipboard_cache_dir(&data_dir);
    let clip_history = Arc::new(std::sync::Mutex::new(ClipboardHistory::load(&clip_history_path)));
    let clip_suppress_seq = Arc::new(AtomicBool::new(false));
    {
        let ch_bg = Arc::clone(&clip_history);
        let sup_bg = Arc::clone(&clip_suppress_seq);
        let hist_path_bg = clip_history_path.clone();
        let cache_dir_bg = clip_cache_dir.clone();
        let p_clip_bg = proxy.clone();
        thread::spawn(move || {
            let mut last_seq = clipboard_sequence_number();
            if let Some(raw) = read_system_clipboard_now() {
                if let Ok(mut g) = ch_bg.lock() {
                    let changed = match raw {
                        RawClipContent::Text(t) => g.push_text(t),
                        RawClipContent::Image { png_bytes, w, h } => g.push_image(&png_bytes, w, h, &cache_dir_bg),
                    };
                    if changed {
                        g.save(&hist_path_bg);
                    }
                }
            }
            loop {
                thread::sleep(Duration::from_millis(260));
                let seq = clipboard_sequence_number();
                if seq == last_seq {
                    continue;
                }
                last_seq = seq;
                if sup_bg.swap(false, Ordering::Relaxed) {
                    continue;
                }
                if let Some(raw) = read_system_clipboard_now() {
                    let changed = if let Ok(mut g) = ch_bg.lock() {
                        let c = match raw {
                            RawClipContent::Text(t) => g.push_text(t),
                            RawClipContent::Image { png_bytes, w, h } => g.push_image(&png_bytes, w, h, &cache_dir_bg),
                        };
                        if c {
                            g.save(&hist_path_bg);
                        }
                        c
                    } else {
                        false
                    };
                    if changed {
                        let _ = p_clip_bg.send_event(UserEvent::ClipboardHistoryUpdated);
                    }
                }
            }
        });
    }
    let mut last_sysmon_hk_at = Instant::now() - Duration::from_secs(10);
    let mut sysmon_open = false;
    let mut sysmon_opened_over_external = false;
    let mut filehub_opened_over_external = false;
    let mut last_filehub_hk_at = Instant::now() - Duration::from_secs(10);
    let mut last_snap_hk_at = Instant::now() - Duration::from_secs(10);
    let mut snap_target_hwnd: isize = 0;
    let lan_share = Arc::new(LanShareController::new());
    let notif_dnd_manual = Arc::new(AtomicBool::new(false));
    let gaming_mode_shared = Arc::new(AtomicBool::new(cfg.settings.active_mode == "gaming"));

    // Lightweight background Windows Toast Notification watcher (skips completely while fullscreen game is active!)
    {
        let p_nt = proxy.clone();
        let dnd_manual = Arc::clone(&notif_dnd_manual);
        let dnd_gaming = Arc::clone(&gaming_mode_shared);
        thread::spawn(move || {
            let wpn_wal = std::env::var("LOCALAPPDATA")
                .map(|l| PathBuf::from(l).join(r"Microsoft\Windows\Notifications\wpndatabase.db-wal"))
                .ok();
            let wpn_db = std::env::var("LOCALAPPDATA")
                .map(|l| PathBuf::from(l).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
                .ok();
            let probe_mtime = || {
                wpn_wal
                    .as_ref()
                    .and_then(|p| std::fs::metadata(p).ok().and_then(|m| m.modified().ok()))
                    .or_else(|| {
                        wpn_db
                            .as_ref()
                            .and_then(|p| std::fs::metadata(p).ok().and_then(|m| m.modified().ok()))
                    })
            };
            let mut last_mtime: Option<std::time::SystemTime> = probe_mtime();
            let mut last_seen_id: i64 = read_windows_notifications(5)
                .first()
                .map(|n| n.id)
                .unwrap_or(0);
            loop {
                thread::sleep(Duration::from_millis(2400));
                if is_fullscreen_game_active() {
                    continue;
                }
                let cur_mtime = probe_mtime();
                if cur_mtime.is_none() || cur_mtime == last_mtime {
                    continue;
                }
                last_mtime = cur_mtime;
                let list = read_windows_notifications(30);
                let fresh: Vec<_> = list.iter().filter(|n| n.id > last_seen_id).cloned().collect();
                if let Some(max_id) = list.iter().map(|n| n.id).max() {
                    if max_id > last_seen_id {
                        last_seen_id = max_id;
                    }
                }
                if !fresh.is_empty() {
                    let silent = dnd_manual.load(Ordering::Relaxed)
                        || dnd_gaming.load(Ordering::Relaxed)
                        || is_fullscreen_game_active();
                    let _ = p_nt.send_event(UserEvent::SendToHome(json!({
                        "type": "sys_notifications_push",
                        "items": list,
                        "fresh": fresh,
                        "dnd": silent,
                    })));
                }
            }
        });
    }

    let mut browser_wins: Vec<BrowserWin> = Vec::new();
    let mut next_browser_id: u64 = 1;
    let mut is_visible = false;
    let mut is_deck_raised = false;
    let mut last_raised_at = Instant::now() - Duration::from_secs(10);
    let mut last_win_d_at = Instant::now() - Duration::from_secs(10);
    let mut last_win_d_raw_handled_at = Instant::now() - Duration::from_secs(10);
    let mut last_win_tab_at = Instant::now() - Duration::from_secs(10);
    let mut last_overview_cycle_at = Instant::now() - Duration::from_secs(10);
    let mut win_search_seq: u64 = 0;
    let mut search_opened_over_stage: Option<StageTarget> = None;
    let mut search_restore_seq: u64 = 0;
    let mut stage_memory = StageMemory::default();
    let mut win_d_snapshot_ext: Vec<isize> = Vec::new();
    let mut win_d_snapshot_browsers: Vec<u64> = Vec::new();
    let mut last_stage_restore_at = Instant::now() - Duration::from_secs(10);
    let mut overview_opened_by_win_tab = false;
    let win_d_guard_seq = Arc::new(AtomicU64::new(0));
    let mut last_hotkey_at = Instant::now() - Duration::from_secs(10);
    let mut last_voice_hk_at = Instant::now() - Duration::from_secs(10);
    let mut last_voice_esc_dismiss_at = Instant::now() - Duration::from_secs(10);
    let mut last_desktop_hk_at = Instant::now() - Duration::from_secs(10);
    let mode_hw_gen = Arc::new(AtomicU64::new(0));
    let mut window_desktop_map: HashMap<isize, String> = HashMap::new();
    let mut browser_desktop_map: HashMap<u64, String> = HashMap::new();
    let mut last_fg_before_deck: Option<isize> = None;
    let mut last_fg_before_voice: Option<isize> = None;
    let last_external_fg_shared = Arc::new(AtomicIsize::new(0));
    let mut voice_opened_from_home = false;
    let mut voice_overlay_open = false;
    let mut voice_overlay_preview_open = false;
    let mut last_detected_tone: Option<String> = None;
    let mut top_hud_visible = false;
    let mut last_hud_sample_at = Instant::now() - Duration::from_secs(10);
    let mut overview_open = false;
    let mut alarm_ringing = false;
    let mut turrets_working = false;
    let mut last_monitor_rect = cursor_monitor_rect();
    let voice_overlay_flag = Arc::new(AtomicBool::new(false));
    let mic_duck_flag = Arc::new(AtomicBool::new(false));
    let tts_duck_flag = Arc::new(AtomicBool::new(false));
    let audio_duck_enabled_shared = Arc::new(AtomicBool::new(cfg.settings.audio_duck_enabled));
    let should_speak_now = |c: &AppConfig| -> bool {
        // Only mute TTS automatically when an ACTUAL fullscreen D3D/Vulkan game is foreground!
        // Leaving Alt+Tab filter preset on "gaming" while browsing desktop/Douyin must NOT silence Cyberus!
        c.settings.ai.tts_enabled
            && !(c.settings.ai.mute_tts_in_game && is_fullscreen_game_active())
    };
    let orb_whisper_cache: Arc<RwLock<(u64, String, String)>> =
        Arc::new(RwLock::new((0, String::new(), String::new())));
    let last_active_turret_text: Arc<RwLock<String>> = Arc::new(RwLock::new(String::new()));
    let alarms_store = Arc::new(std::sync::Mutex::new(load_alarms(&data_dir)));
    init_played_today_store(&data_dir);
    let orb_corner_shared = Arc::new(RwLock::new(cfg.settings.orb_corner.clone()));
    let orb_enabled_shared = Arc::new(AtomicBool::new(cfg.settings.orb_enabled));
    let always_listen_shared = Arc::new(AtomicBool::new(cfg.settings.ai.always_listen_enabled));
    let auto_pause_game_shared = Arc::new(AtomicBool::new(cfg.settings.ai.auto_pause_listen_in_game));
    let hide_taskbar_shared = Arc::new(AtomicBool::new(cfg.settings.hide_taskbar));
    let desktop_mode_shared = Arc::new(AtomicBool::new(cfg.settings.desktop_mode));
    let has_open_web_shared = Arc::new(AtomicBool::new(false));

    let voice_ctrl = VoiceSessionController::default();
    let p_vwarm = proxy.clone();
    let vof_warm = Arc::clone(&voice_overlay_flag);
    voice_ctrl.warm_up(move |ev| {
        let ev_name = ev.get("ev").and_then(|v| v.as_str()).unwrap_or("");
        if matches!(ev_name, "daemon_ready" | "ambient_level" | "wake_preview" | "wake_cancel" | "wake_only" | "wake_command" | "alarm_dismiss") {
            let _ = p_vwarm.send_event(UserEvent::VoiceServiceEvent(ev));
            return;
        }
        let payload = json!({
            "type": "voice_event",
            "event": ev,
        });
        if vof_warm.load(Ordering::Relaxed) {
            let _ = p_vwarm.send_event(UserEvent::SendToVoiceOverlay(payload));
        } else {
            let _ = p_vwarm.send_event(UserEvent::SendToHome(payload));
        }
    });

    // Enable always-on hands-free wake-word service & push custom wake aliases right after daemon warms up
    {
        let vc_init = voice_ctrl.clone();
        let al_init = Arc::clone(&always_listen_shared);
        let mut init_words = cfg.settings.ai.wake_aliases.clone();
        if !cfg.settings.ai.assistant_name.trim().is_empty() {
            init_words.push(cfg.settings.ai.assistant_name.clone());
        }
        thread::spawn(move || {
            for delay_ms in [2600u64, 4200u64] {
                thread::sleep(Duration::from_millis(delay_ms));
                vc_init.set_wake_words(&init_words);
                if al_init.load(Ordering::Relaxed) {
                    vc_init.set_watch_mode(true);
                }
            }
        });
    }

    // Background 1s Alarm Scheduler + Adaptive Orb Background Sampler + Auto-Pause-In-Game Watchdog
    {
        let p_bg = proxy.clone();
        let ddir_bg = data_dir.clone();
        let alarms_bg = Arc::clone(&alarms_store);
        let orb_corner_bg = Arc::clone(&orb_corner_shared);
        let orb_en_bg = Arc::clone(&orb_enabled_shared);
        let al_bg = Arc::clone(&always_listen_shared);
        let ap_bg = Arc::clone(&auto_pause_game_shared);
        let _gm_bg = Arc::clone(&gaming_mode_shared);
        let ht_bg = Arc::clone(&hide_taskbar_shared);
        let dm_bg = Arc::clone(&desktop_mode_shared);
        let home_raw_bg = hwnd.0 as isize;
        let hw_bg = Arc::clone(&has_open_web_shared);
        thread::spawn(move || {
            let mut tick = 0u32;
            let mut last_want_watch: Option<bool> = None;
            let mut was_in_fs_game = false;
            let mut last_todo_day = local_date_key_now();
            loop {
                thread::sleep(Duration::from_secs(1));
                tick = tick.wrapping_add(1);

                // 0. Daily todo list midnight refresh check (every 60s)
                if tick % 60 == 0 {
                    let today = local_date_key_now();
                    if today != last_todo_day {
                        last_todo_day = today.clone();
                        let _ = p_bg.send_event(UserEvent::DailyTodoRefresh(today));
                    }
                }

                // 1. Check due alarms every 1s
                let now = now_secs();
                let mut due: Vec<AlarmItem> = Vec::new();
                if let Ok(mut list) = alarms_bg.lock() {
                    let mut changed = false;
                    for a in list.iter_mut() {
                        if !a.fired && now >= a.trigger_at {
                            a.fired = true;
                            due.push(a.clone());
                            changed = true;
                        }
                    }
                    if changed {
                        // Keep unexpired + last 8 fired history
                        list.retain(|a| !a.fired || now.saturating_sub(a.trigger_at) < 3600);
                        save_alarms(&ddir_bg, &list);
                    }
                }
                for a in due {
                    let _ = p_bg.send_event(UserEvent::AlarmTriggered(a));
                }

                let now_ms_bg = raw_monotonic_ms();
                let last_drag_end = LAST_MOUSE_DRAG_END_MS.load(Ordering::Relaxed);
                let mouse_dragging = is_left_mouse_button_down()
                    || is_foreground_in_movesize()
                    || is_os_window_movesize_active()
                    || (last_drag_end > 0 && now_ms_bg.saturating_sub(last_drag_end) < 750);

                let in_fs_game = is_fullscreen_game_active();

                // 2. Sample background luminance behind Cyberus Orb & re-assert topmost Z-order every 4s.
                //    SKIPPED while an active fullscreen/borderless game (VALORANT/LoL) is foreground OR left mouse
                //    button is down, so GDI BitBlt + HWND_TOPMOST NEVER disturb DXGI Independent Flip / MPO!
                if tick % 4 == 0 && !mouse_dragging && !in_fs_game {
                    let is_light = if orb_en_bg.load(Ordering::Relaxed) {
                        let corner = orb_corner_bg.read().ok().map(|g| g.clone()).unwrap_or_else(|| "bottom_right".into());
                        sample_corner_is_light_bg(&corner)
                    } else {
                        false
                    };
                    let _ = p_bg.send_event(UserEvent::OrbBgTick(is_light));
                }

                // 3. Auto-pause always-on wake-word ONLY when an ACTUAL fullscreen game is foreground (0% mic distraction in VALORANT/LOL!)
                if tick % 2 == 0 {
                    let enabled = al_bg.load(Ordering::Relaxed);
                    let pause_game = ap_bg.load(Ordering::Relaxed) && in_fs_game;
                    let want = enabled && !pause_game;
                    if last_want_watch != Some(want) {
                        last_want_watch = Some(want);
                        let _ = p_bg.send_event(UserEvent::GameWatchSync(want));
                    }
                }

                // 4. Pause 4K wallpaper video decoding ONLY when fullscreen game is active OR a maximized
                //    external app completely covers 100% of the monitor (never pause while Interstellar Lock is active!).
                //    Compares against shared WP_VIDEO_HARD_PAUSED so fast <1s Deck toggles or Alt+1/2/3 switches never desync!
                let locked_now = INTERSTELLAR_LOCKED_MIRROR.load(Ordering::Relaxed);
                let fully_occluded = !HOME_AWAKE_MIRROR.load(Ordering::Relaxed)
                    && is_monitor_fully_occluded_by_external_app(HWND(home_raw_bg as *mut _));
                let want_wp_pause = !locked_now && (in_fs_game || fully_occluded);
                if !mouse_dragging && want_wp_pause != WP_VIDEO_HARD_PAUSED.load(Ordering::Relaxed) {
                    let _ = p_bg.send_event(UserEvent::WallpaperVideoPause(want_wp_pause));
                }
                if in_fs_game != was_in_fs_game {
                    let _ = p_bg.send_event(UserEvent::SideCardsGameSync(in_fs_game));
                }
                if in_fs_game && !was_in_fs_game {
                    // Instant Game-Entry Boost: release WebView2 working-set RAM the second VALORANT/LOL enters fullscreen!
                    thread::spawn(|| {
                        let _ = trim_immersivedeck_process_tree_memory();
                    });
                }
                was_in_fs_game = in_fs_game;
                if ht_bg.load(Ordering::Relaxed) && !in_fs_game && !mouse_dragging {
                    ensure_windows_taskbar_hidden_fast();
                }
                if dm_bg.load(Ordering::Relaxed) && !in_fs_game && !mouse_dragging {
                    ensure_desktop_backdrop_visible(HWND(home_raw_bg as *mut _));
                }
                if tick % 3 == 0 && !in_fs_game && !mouse_dragging {
                    let _ = p_bg.send_event(UserEvent::PeriodicRefreshWindows);
                }
                // 5. Audio ducking watchdog: never let QQMusic / games stay stuck ducked if a TTS event was dropped!
                if tick % 3 == 0 {
                    let _ = unduck_if_stale(12);
                }
                // 6. Automatic Long-Run Hygiene (zero lag even running 24/7!):
                //    - Every 15 min: trim WebView2/Python working-set RAM (skipped while a built-in 4K video window is open!) + prune JS caches
                //    - Every 30 min: prune stale disk HTTP/TTS/preview caches (strictly keeps cookies & voice packs)
                if tick > 0 && tick % 900 == 0 {
                    let _ = p_bg.send_event(UserEvent::SendToHome(json!({ "type": "periodic_gc_hygiene" })));
                    if !hw_bg.load(Ordering::Relaxed) {
                        thread::spawn(|| {
                            let _ = trim_immersivedeck_process_tree_memory();
                        });
                    }
                }
                if tick > 0 && tick % 1800 == 0 {
                    let ddir_p = ddir_bg.clone();
                    thread::spawn(move || {
                        let _ = prune_stale_caches(&ddir_p, false);
                    });
                }
            }
        });
    }

    let tts_ctrl = TtsSessionController::default();
    tts_ctrl.configure_engine(&cfg, &load_tts_api_key(&data_dir));
    let p_twarm = proxy.clone();
    tts_ctrl.warm_up(&data_dir, move |ev| {
        let kind = ev.get("ev").and_then(|v| v.as_str()).unwrap_or("");
        let gen = ev.get("gen").and_then(|v| v.as_u64()).unwrap_or(0);
        if kind == "ready" || kind == "ready_next" {
            if let Some(path) = ev.get("path").and_then(|v| v.as_str()) {
                let _ = p_twarm.send_event(UserEvent::SendToHome(json!({
                    "type": if kind == "ready_next" { "tts_audio_next" } else { "tts_audio_ready" },
                    "path": path,
                    "gen": gen,
                })));
            }
        } else if kind == "fallback" {
            if let Some(text) = ev.get("text").and_then(|v| v.as_str()) {
                let _ = p_twarm.send_event(UserEvent::SendToHome(json!({
                    "type": "tts_fallback",
                    "text": text,
                    "gen": gen,
                })));
            }
        } else if kind == "provider_warn" {
            if let Some(msg) = ev.get("msg").and_then(|v| v.as_str()) {
                let _ = p_twarm.send_event(UserEvent::SendToHome(json!({
                    "type": "toast",
                    "message": format!("⚠ 云端语音提示：{}（已自动回退免费语音）", msg),
                })));
            }
        } else if kind == "pack_progress" || kind == "pack_ready" {
            let _ = p_twarm.send_event(UserEvent::SendToHome(json!({
                "type": "voice_pack_event",
                "event": ev,
            })));
        }
    });
    // Pre-warm Cyberus wake greeting MP3 cache in background right after startup so Alt+V / Orb click speaks in <15ms!
    {
        let tts_warm = tts_ctrl.clone();
        let pack_warm = resolve_voice_pack_for_task(&cfg, "chat");
        let greetings_warm = all_wake_greetings(&cfg.settings.ai.user_title);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(1600));
            let _ = tts_warm.prewarm_phrases(&greetings_warm, &pack_warm.voice, &pack_warm.rate, &pack_warm.pitch);
        });
    }

    let audio_ctrl = AudioReactiveController::default();
    let music_playing_flag = Arc::new(AtomicBool::new(false));
    let home_awake_flag = Arc::new(AtomicBool::new(false));
    let p_audio = proxy.clone();
    audio_ctrl.start(move |frame| {
        let _ = p_audio.send_event(UserEvent::AudioFrame(frame));
    });

    // Lightweight per-app WASAPI audio + IME/Battery status watcher (ONLY polls while Home is awake -> 0% CPU in games!)
    let p_app_audio = proxy.clone();
    let ha_app_audio = Arc::clone(&home_awake_flag);
    thread::spawn(move || {
        let mut last_sig = String::new();
        let mut last_sys_sig = String::new();
        loop {
            if !ha_app_audio.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(650));
                continue;
            }
            let sessions = query_app_audio_states();
            let sig: String = sessions
                .iter()
                .map(|s| format!("{}:{}:{}:{:.1}", s.process, s.active as u8, s.muted as u8, s.peak))
                .collect::<Vec<_>>()
                .join("|");
            if sig != last_sig {
                last_sig = sig;
                let _ = p_app_audio.send_event(UserEvent::SendToHome(json!({
                    "type": "app_audio_states",
                    "sessions": sessions,
                })));
            }
            let sys_st = query_deck_system_status();
            let sys_sig = format!(
                "{}:{}:{}:{}",
                sys_st.ime_label,
                sys_st.is_chinese as u8,
                sys_st.battery_pct.unwrap_or(-1),
                sys_st.charging as u8
            );
            if sys_sig != last_sys_sig {
                last_sys_sig = sys_sig;
                let _ = p_app_audio.send_event(UserEvent::SendToHome(json!({
                    "type": "system_status",
                    "status": sys_st,
                })));
            }
            thread::sleep(Duration::from_millis(750));
        }
    });

    let music_ctrl = MusicWatcherController::default();
    let last_music_state: Arc<RwLock<Option<Value>>> = Arc::new(RwLock::new(None));
    let p_music = proxy.clone();
    let mp_flag_ref = Arc::clone(&music_playing_flag);
    let ha_flag_ref = Arc::clone(&home_awake_flag);
    let audio_ctrl_m = audio_ctrl.clone();
    let last_music_ref = Arc::clone(&last_music_state);
    let data_dir_music = data_dir.clone();
    let last_auto_fav_title = Arc::new(RwLock::new(String::new()));
    let last_seen_title_key = Arc::new(RwLock::new(String::new()));
    let prev_track_title_key = Arc::new(RwLock::new(String::new()));
    let marked_played_title_key = Arc::new(RwLock::new(String::new()));
    let last_repeat_skip_at = Arc::new(RwLock::new(Instant::now() - Duration::from_secs(60)));
    let consecutive_repeat_skips = Arc::new(AtomicU32::new(0));
    let last_scope_advance_at = Arc::new(RwLock::new(Instant::now() - Duration::from_secs(60)));
    let last_idle_music_sig = Arc::new(RwLock::new(String::new()));
    music_ctrl.start(move |st| {
        let is_playing = st.get("active").and_then(|v| v.as_bool()).unwrap_or(false)
            && st.get("playing").and_then(|v| v.as_bool()).unwrap_or(false);
        mp_flag_ref.store(is_playing, Ordering::Relaxed);
        audio_ctrl_m.set_active(is_playing && ha_flag_ref.load(Ordering::Relaxed));
        if let Ok(mut g) = last_music_ref.write() {
            *g = Some(st.clone());
        }
        // 0) No-Repeat-Today live guard + Seamless Auto-Next:
        //    - Only records a song as "played today" after >=20s of actual listening (so quick skips / back clicks never blacklist!).
        //    - Never auto-skips if user switched back to the previous track or explicitly requested the song.
        //    - Before any song finishes (dur - 2.2s), directly advances via ImmersiveDeck's unplayed-today queue
        //      so QQMusic NEVER loops back to its stale internal playlist!
        if is_playing {
            let pos = st.get("pos").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let dur = st.get("dur").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let title = st.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let artist = st.get("artist").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let title_key = normalize_song_title_key(&title);
            if !title_key.is_empty() && title_key != "immersivedeck" {
                let (is_new_track, is_back_to_prev) = {
                    let cur = last_seen_title_key.read().ok().map(|g| g.clone()).unwrap_or_default();
                    let prev = prev_track_title_key.read().ok().map(|g| g.clone()).unwrap_or_default();
                    (cur != title_key, !prev.is_empty() && prev == title_key)
                };
                if is_new_track {
                    let old_cur = last_seen_title_key.read().ok().map(|g| g.clone()).unwrap_or_default();
                    if !old_cur.is_empty() {
                        if let Ok(mut pg) = prev_track_title_key.write() {
                            *pg = old_cur;
                        }
                    }
                    if let Ok(mut g) = last_seen_title_key.write() {
                        *g = title_key.clone();
                    }
                    let explicit_ok = is_explicit_music_replay_allowed(&title);
                    let already_played = was_song_played_today("", &title);
                    if pos <= 10.0 && !explicit_ok && !is_back_to_prev && already_played {
                        let can_skip = last_repeat_skip_at
                            .read()
                            .map(|t| t.elapsed() >= Duration::from_millis(3000))
                            .unwrap_or(false);
                        let skips = consecutive_repeat_skips.fetch_add(1, Ordering::Relaxed) + 1;
                        if can_skip && skips <= 3 {
                            if let Ok(mut t) = last_repeat_skip_at.write() {
                                *t = Instant::now();
                            }
                            let p_skip = p_music.clone();
                            thread::spawn(move || {
                                if get_active_music_scope_summary().is_some() {
                                    let _ = step_locked_music_scope(1);
                                    let _ = p_skip.send_event(UserEvent::SendToHome(json!({
                                        "type": "music_scope_state",
                                        "summary": get_active_music_scope_summary(),
                                    })));
                                } else {
                                    let _ = play_next_unplayed_random_song();
                                }
                            });
                        }
                    } else {
                        consecutive_repeat_skips.store(0, Ordering::Relaxed);
                    }
                }
                // Only mark a song as "played today" once actually listened to >= 20s (or >= 35% of duration)!
                let listened_enough = pos >= 20.0 || (dur > 15.0 && pos >= dur * 0.35);
                if listened_enough {
                    let need_mark = marked_played_title_key
                        .read()
                        .map(|g| *g != title_key)
                        .unwrap_or(false);
                    if need_mark {
                        if let Ok(mut g) = marked_played_title_key.write() {
                            *g = title_key.clone();
                        }
                        mark_song_played_today("", &title);
                    }
                }
            }
            // 1) Auto-harvest songs listened to >35s into local favorite library for future "喜欢里面的..." filtering
            if pos >= 35.0 && !title.is_empty() && title_key != "immersivedeck" {
                let need_save = last_auto_fav_title
                    .read()
                    .map(|g| *g != title)
                    .unwrap_or(false);
                if need_save {
                    if let Ok(mut g) = last_auto_fav_title.write() {
                        *g = title.clone();
                    }
                    let dd = data_dir_music.clone();
                    thread::spawn(move || {
                        add_favorite_song(&dd, String::new(), title, artist);
                    });
                }
            }
            // 2) Seamless End-of-Track Auto-Advance (both locked scope AND free random mode!):
            //    Intercepts right before the track ends so QQMusic NEVER falls back into its old stale queue!
            if dur > 15.0 && pos >= dur - 2.2 {
                let can_step = last_scope_advance_at
                    .read()
                    .map(|t| t.elapsed() >= Duration::from_secs(7))
                    .unwrap_or(false);
                if can_step {
                    if let Ok(mut t) = last_scope_advance_at.write() {
                        *t = Instant::now();
                    }
                    let p_adv = p_music.clone();
                    thread::spawn(move || {
                        if get_active_music_scope_summary().is_some() {
                            let _ = step_locked_music_scope(1);
                            let _ = p_adv.send_event(UserEvent::SendToHome(json!({
                                "type": "music_scope_state",
                                "summary": get_active_music_scope_summary(),
                            })));
                        } else {
                            let _ = play_next_unplayed_random_song();
                        }
                    });
                }
            }
        }
        if !is_playing {
            let idle_sig = format!(
                "{}|{}|{}|{}",
                st.get("active").and_then(|v| v.as_bool()).unwrap_or(false) as u8,
                st.get("title").and_then(|v| v.as_str()).unwrap_or(""),
                st.get("artist").and_then(|v| v.as_str()).unwrap_or(""),
                st.get("lyric").and_then(|v| v.as_str()).unwrap_or("")
            );
            if let Ok(mut prev) = last_idle_music_sig.write() {
                if *prev == idle_sig {
                    return;
                }
                *prev = idle_sig;
            }
        } else if let Ok(mut prev) = last_idle_music_sig.write() {
            prev.clear();
        }
        if !ha_flag_ref.load(Ordering::Relaxed) && !INTERSTELLAR_LOCKED_MIRROR.load(Ordering::Relaxed) {
            HOME_MUSIC_DIRTY.store(true, Ordering::Relaxed);
            return;
        }
        let _ = p_music.send_event(UserEvent::SendToHome(json!({
            "type": "music_state",
            "music": st,
        })));
    });

    // Global Hotkey Manager (safe RegisterHotKey, no WH_KEYBOARD_LL)
    let hotkey_mgr = GlobalHotKeyManager::new().ok();
    let mut current_hotkey = build_global_hotkey(&cfg.settings.hotkey).ok();
    let home_dock_hk = build_global_hotkey("Alt+D").ok();
    let voice_hk = build_global_hotkey(&cfg.settings.ai.voice_hotkey).ok();
    let hide_cyberus_hk = build_global_hotkey("Alt+Shift+V").ok();
    let overview_direct_hk = build_global_hotkey("Ctrl+Alt+F12").ok();
    let overview_reverse_hk = build_global_hotkey("Ctrl+Alt+Shift+F12").ok();
    let native_alttab_hk = build_global_hotkey("Ctrl+Alt+F10").ok();
    let native_alttab_rev_hk = build_global_hotkey("Ctrl+Alt+Shift+F10").ok();
    // Desktop 1/2/3 quick-switch hotkeys (Alt+1 / Alt+2 / Alt+3); Alt+4 and Alt+F4 stay 100% untouched!
    let desktop_hks = [
        build_global_hotkey("Alt+1").ok(),
        build_global_hotkey("Alt+2").ok(),
        build_global_hotkey("Alt+3").ok(),
    ];
    let lock_screen_hk = build_global_hotkey("Alt+L").ok();
    let screenshot_hk = build_global_hotkey("Alt+A").ok();
    let sysmon_hk = build_global_hotkey("Alt+G").ok();
    let clipboard_hk = build_global_hotkey("Ctrl+Alt+F11").ok();
    let clipboard_alt_hk = build_global_hotkey("Alt+V").ok();
    let mut primary_hk_id = 0u32;
    let mut home_dock_hk_id = 0u32;
    let mut voice_hk_id = 0u32;
    let mut hide_cyberus_hk_id = 0u32;
    let mut overview_direct_hk_id = 0u32;
    let mut overview_reverse_hk_id = 0u32;
    let mut native_alttab_hk_id = 0u32;
    let mut native_alttab_rev_hk_id = 0u32;
    let mut desktop_hk_ids = [0u32; 3];
    let mut lock_screen_hk_id = 0u32;
    let mut screenshot_hk_id = 0u32;
    let mut sysmon_hk_id = 0u32;
    let mut clipboard_hk_id = 0u32;
    let mut clipboard_alt_hk_id = 0u32;
    if let Some(mgr) = &hotkey_mgr {
        if let Some(hk) = current_hotkey {
            if mgr.register(hk).is_ok() {
                primary_hk_id = hk.id();
            }
        }
        if let Some(dhk) = home_dock_hk {
            if dhk.id() != primary_hk_id && mgr.register(dhk).is_ok() {
                home_dock_hk_id = dhk.id();
            }
        }
        if let Some(vhk) = voice_hk {
            if vhk.id() != primary_hk_id && vhk.id() != home_dock_hk_id && mgr.register(vhk).is_ok() {
                voice_hk_id = vhk.id();
            }
        }
        if let Some(hhk) = hide_cyberus_hk {
            if hhk.id() != primary_hk_id
                && hhk.id() != home_dock_hk_id
                && hhk.id() != voice_hk_id
                && mgr.register(hhk).is_ok()
            {
                hide_cyberus_hk_id = hhk.id();
            }
        }
        if let Some(ohk) = overview_direct_hk {
            if ohk.id() != primary_hk_id
                && ohk.id() != home_dock_hk_id
                && ohk.id() != voice_hk_id
                && ohk.id() != hide_cyberus_hk_id
                && mgr.register(ohk).is_ok()
            {
                overview_direct_hk_id = ohk.id();
            }
        }
        if let Some(orhk) = overview_reverse_hk {
            if mgr.register(orhk).is_ok() {
                overview_reverse_hk_id = orhk.id();
            }
        }
        if let Some(nahk) = native_alttab_hk {
            if mgr.register(nahk).is_ok() {
                native_alttab_hk_id = nahk.id();
            }
        }
        if let Some(narhk) = native_alttab_rev_hk {
            if mgr.register(narhk).is_ok() {
                native_alttab_rev_hk_id = narhk.id();
            }
        }
        for (slot, maybe_hk) in desktop_hks.into_iter().enumerate() {
            if let Some(dk) = maybe_hk {
                let id = dk.id();
                if id != primary_hk_id
                    && id != home_dock_hk_id
                    && id != voice_hk_id
                    && id != hide_cyberus_hk_id
                    && id != overview_direct_hk_id
                    && mgr.register(dk).is_ok()
                {
                    desktop_hk_ids[slot] = id;
                }
            }
        }
        if let Some(lhk) = lock_screen_hk {
            let id = lhk.id();
            if id != primary_hk_id
                && id != home_dock_hk_id
                && id != voice_hk_id
                && id != hide_cyberus_hk_id
                && id != overview_direct_hk_id
                && !desktop_hk_ids.contains(&id)
                && mgr.register(lhk).is_ok()
            {
                lock_screen_hk_id = id;
            }
        }
        if let Some(shk) = screenshot_hk {
            let id = shk.id();
            if id != primary_hk_id
                && id != home_dock_hk_id
                && id != voice_hk_id
                && id != hide_cyberus_hk_id
                && id != overview_direct_hk_id
                && !desktop_hk_ids.contains(&id)
                && id != lock_screen_hk_id
                && mgr.register(shk).is_ok()
            {
                screenshot_hk_id = id;
            }
        }
        if let Some(ghk) = sysmon_hk {
            let id = ghk.id();
            if id != primary_hk_id
                && id != home_dock_hk_id
                && id != voice_hk_id
                && id != hide_cyberus_hk_id
                && id != overview_direct_hk_id
                && !desktop_hk_ids.contains(&id)
                && id != lock_screen_hk_id
                && id != screenshot_hk_id
                && mgr.register(ghk).is_ok()
            {
                sysmon_hk_id = id;
            }
        }
        if let Some(cbhk) = clipboard_hk {
            let id = cbhk.id();
            if id != primary_hk_id
                && id != home_dock_hk_id
                && id != voice_hk_id
                && id != hide_cyberus_hk_id
                && id != overview_direct_hk_id
                && !desktop_hk_ids.contains(&id)
                && id != lock_screen_hk_id
                && id != screenshot_hk_id
                && id != sysmon_hk_id
                && mgr.register(cbhk).is_ok()
            {
                clipboard_hk_id = id;
            }
        }
        if let Some(cb_alt) = clipboard_alt_hk {
            let id = cb_alt.id();
            if id != primary_hk_id && id != voice_hk_id && id != clipboard_hk_id && mgr.register(cb_alt).is_ok() {
                clipboard_alt_hk_id = id;
            }
        }
    }

    // Live read-only Antigravity dual-turret telemetry & cyberpunk war-room watcher
    let p_ai_stream = proxy.clone();
    let p_ai_done = proxy.clone();
    let p_ai_turrets = proxy.clone();
    spawn_antigravity_watcher(
        data_dir.clone(),
        move |tag, line| {
            let _ = p_ai_stream.send_event(UserEvent::SendToHome(json!({
                "type": "ai_stream_line",
                "tag": tag,
                "line": line,
            })));
        },
        move |msg| {
            let _ = p_ai_done.send_event(UserEvent::SendToHome(json!({
                "type": "task_done_banner",
                "title": "炮塔作战达成",
                "detail": msg,
                "speak": true,
            })));
        },
        move |turrets| {
            let _ = p_ai_turrets.send_event(UserEvent::SendToHome(json!({
                "type": "turret_telemetry",
                "turrets": turrets,
            })));
        },
    );

    // System Tray
    let tray_menu = Menu::new();
    let mi_show = MenuItem::new("打开 / 收起沉浸大屏", true, None);
    let mi_rescan = MenuItem::new("重新扫描 Steam / WeGame 游戏", true, None);
    let mi_quit = MenuItem::new("退出 ImmersiveDeck", true, None);
    let _ = tray_menu.append(&mi_show);
    let _ = tray_menu.append(&mi_rescan);
    let _ = tray_menu.append(&mi_quit);

    let (rgba, iw, ih) = make_tray_rgba_icon();
    let tray_icon = Icon::from_rgba(rgba, iw, ih).ok();
    let mut tray_builder = TrayIconBuilder::new()
        .with_tooltip("ImmersiveDeck · 沉浸式游戏与影音大屏")
        .with_menu(Box::new(tray_menu));
    if let Some(ic) = tray_icon {
        tray_builder = tray_builder.with_icon(ic);
    }
    let _tray = tray_builder.build().ok();

    // Background poller for tray menu / hotkeys / external foreground switch / Win+D desktop reveal
    let p_events = proxy.clone();
    let id_show = mi_show.id().clone();
    let id_rescan = mi_rescan.id().clone();
    let id_quit = mi_quit.id().clone();
    let home_hwnd_raw = hwnd.0 as isize;
    let orb_hwnd_raw = orb_hwnd.0 as isize;
    let voice_ov_hwnd_raw = voice_ov_hwnd.0 as isize;
    let top_hud_hwnd_raw = top_hud_hwnd.0 as isize;
    let side_cards_hwnd_raw = side_cards_hwnd.0 as isize;
    let clipboard_hwnd_raw = clipboard_hwnd.0 as isize;
    let last_ext_fg_poll = Arc::clone(&last_external_fg_shared);
    thread::spawn(move || {
        let mut was_desktop_fg = false;
        let mut was_home_fg = false;
        let mut was_task_view = false;
        let mut was_lmb_down = false;
        let mut prev_fg_raw = 0isize;
        let mut prev_fg_rect_hwnd = 0isize;
        let mut prev_fg_rect: Option<(i32, i32, i32, i32)> = None;
        let mut prev_open_normal = count_open_normal_windows();
        let mut tick_count = 0u32;
        let mut win_tab_release_ticks = 0u8;
        let mut win_tab_hold_start_ms = 0u64;
        let mut win_tab_last_repeat_ms = 0u64;
        let mut alt_tab_release_ticks = 0u8;
        let mut alt_tab_hold_start_ms = 0u64;
        let mut alt_tab_last_repeat_ms = 0u64;
        loop {
            while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
                if ev.state == HotKeyState::Pressed {
                    if home_dock_hk_id != 0 && ev.id == home_dock_hk_id {
                        let _ = p_events.send_event(UserEvent::HomeDockHotkey);
                    } else if voice_hk_id != 0 && ev.id == voice_hk_id {
                        let _ = p_events.send_event(UserEvent::VoiceCopilotHotkey);
                    } else if hide_cyberus_hk_id != 0 && ev.id == hide_cyberus_hk_id {
                        let _ = p_events.send_event(UserEvent::ToggleCyberusVisibilityHotkey);
                    } else if overview_direct_hk_id != 0 && ev.id == overview_direct_hk_id {
                        let _ = p_events.send_event(UserEvent::OverviewDirectHotkey(1));
                    } else if overview_reverse_hk_id != 0 && ev.id == overview_reverse_hk_id {
                        let _ = p_events.send_event(UserEvent::OverviewDirectHotkey(-1));
                    } else if native_alttab_hk_id != 0 && ev.id == native_alttab_hk_id {
                        let _ = p_events.send_event(UserEvent::NativeAltTabHotkey(1));
                    } else if native_alttab_rev_hk_id != 0 && ev.id == native_alttab_rev_hk_id {
                        let _ = p_events.send_event(UserEvent::NativeAltTabHotkey(-1));
                    } else if desktop_hk_ids[0] != 0 && ev.id == desktop_hk_ids[0] {
                        let _ = p_events.send_event(UserEvent::SwitchDesktopSlot(0));
                    } else if desktop_hk_ids[1] != 0 && ev.id == desktop_hk_ids[1] {
                        let _ = p_events.send_event(UserEvent::SwitchDesktopSlot(1));
                    } else if desktop_hk_ids[2] != 0 && ev.id == desktop_hk_ids[2] {
                        let _ = p_events.send_event(UserEvent::SwitchDesktopSlot(2));
                    } else if lock_screen_hk_id != 0 && ev.id == lock_screen_hk_id {
                        let _ = p_events.send_event(UserEvent::InterstellarLockHotkey);
                    } else if screenshot_hk_id != 0 && ev.id == screenshot_hk_id {
                        let _ = p_events.send_event(UserEvent::ScreenshotHotkey);
                    } else if sysmon_hk_id != 0 && ev.id == sysmon_hk_id {
                        let _ = p_events.send_event(UserEvent::SysMonitorHotkey);
                    } else if (clipboard_hk_id != 0 && ev.id == clipboard_hk_id)
                        || (clipboard_alt_hk_id != 0 && ev.id == clipboard_alt_hk_id)
                    {
                        let _ = p_events.send_event(UserEvent::ClipboardHotkey);
                    } else {
                        let _ = p_events.send_event(UserEvent::HotkeyTriggered);
                    }
                }
            }
            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                if ev.id == id_show {
                    let _ = p_events.send_event(UserEvent::TrayToggle);
                } else if ev.id == id_rescan {
                    let _ = p_events.send_event(UserEvent::TrayRescan);
                } else if ev.id == id_quit {
                    let _ = p_events.send_event(UserEvent::TrayQuit);
                }
            }
            if OVERVIEW_WIN_TAB_ACTIVE.load(Ordering::Relaxed)
                && !OVERVIEW_WINTAB_VIA_BRIDGE.load(Ordering::Relaxed)
            {
                let now_ms = raw_monotonic_ms();
                if is_win_tab_tab_key_held() {
                    if win_tab_hold_start_ms == 0 {
                        win_tab_hold_start_ms = now_ms;
                        win_tab_last_repeat_ms = now_ms;
                    } else if now_ms.saturating_sub(win_tab_hold_start_ms) >= 290
                        && now_ms.saturating_sub(win_tab_last_repeat_ms) >= 96
                    {
                        win_tab_last_repeat_ms = now_ms;
                        let _ = p_events.send_event(UserEvent::OverviewHoldRepeatTick);
                    }
                } else {
                    win_tab_hold_start_ms = 0;
                }
                let elapsed_ms =
                    now_ms.saturating_sub(OVERVIEW_WIN_TAB_OPENED_MS.load(Ordering::Relaxed));
                if elapsed_ms >= 65 && !is_win_tab_any_key_held() {
                    win_tab_release_ticks = win_tab_release_ticks.saturating_add(1);
                    if win_tab_release_ticks >= 2 {
                        win_tab_release_ticks = 0;
                        win_tab_hold_start_ms = 0;
                        OVERVIEW_WIN_TAB_ACTIVE.store(false, Ordering::Relaxed);
                        let _ = p_events.send_event(UserEvent::RawWinReleased);
                    }
                } else {
                    win_tab_release_ticks = 0;
                }
            } else {
                win_tab_release_ticks = 0;
                win_tab_hold_start_ms = 0;
            }
            if NATIVE_ALTTAB_ACTIVE.load(Ordering::Relaxed)
                && !NATIVE_ALTTAB_VIA_BRIDGE.load(Ordering::Relaxed)
            {
                let now_ms = raw_monotonic_ms();
                if is_alt_tab_tab_key_held() {
                    if alt_tab_hold_start_ms == 0 {
                        alt_tab_hold_start_ms = now_ms;
                        alt_tab_last_repeat_ms = now_ms;
                    } else if now_ms.saturating_sub(alt_tab_hold_start_ms) >= 290
                        && now_ms.saturating_sub(alt_tab_last_repeat_ms) >= 96
                    {
                        alt_tab_last_repeat_ms = now_ms;
                        let _ = p_events.send_event(UserEvent::NativeAltTabHoldRepeatTick);
                    }
                } else {
                    alt_tab_hold_start_ms = 0;
                }
                let elapsed_ms =
                    now_ms.saturating_sub(NATIVE_ALTTAB_OPENED_MS.load(Ordering::Relaxed));
                if elapsed_ms >= 65 && !is_alt_tab_any_key_held() {
                    alt_tab_release_ticks = alt_tab_release_ticks.saturating_add(1);
                    if alt_tab_release_ticks >= 2 {
                        alt_tab_release_ticks = 0;
                        alt_tab_hold_start_ms = 0;
                        NATIVE_ALTTAB_ACTIVE.store(false, Ordering::Relaxed);
                        let _ = p_events.send_event(UserEvent::RawAltReleased);
                    }
                } else {
                    alt_tab_release_ticks = 0;
                }
            } else {
                alt_tab_release_ticks = 0;
                alt_tab_hold_start_ms = 0;
            }
            while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = ev
                {
                    let _ = p_events.send_event(UserEvent::TrayToggle);
                }
            }
            // Skip foreground/TaskView/Win+D polling while dragging ANY window — INCLUDING elevated (0x3000 Admin)
            // windows like WeGame where UIPI hides GetAsyncKeyState(VK_LBUTTON)!
            // Detects drags via: (1) LMB held, (2) Win32 GUI_INMOVESIZE, and (3) live foreground GetWindowRect movement!
            let fg_raw = get_foreground_hwnd_raw();
            let is_home_or_overlay_fg = fg_raw == home_hwnd_raw
                || fg_raw == orb_hwnd_raw
                || fg_raw == voice_ov_hwnd_raw
                || fg_raw == top_hud_hwnd_raw
                || fg_raw == side_cards_hwnd_raw
                || fg_raw == clipboard_hwnd_raw;
            let now_ms_poll = raw_monotonic_ms();
            let lmb_now = is_left_mouse_button_down();
            let in_movesize = is_foreground_in_movesize() || is_os_window_movesize_active();
            let mut fg_rect_moving = false;
            if fg_raw != 0 && !is_home_or_overlay_fg {
                if let Some(rc) = get_window_rect_tuple(HWND(fg_raw as *mut _)) {
                    if fg_raw == prev_fg_rect_hwnd {
                        if let Some(prev_rc) = prev_fg_rect {
                            if rc != prev_rc {
                                fg_rect_moving = true;
                            }
                        }
                    }
                    prev_fg_rect_hwnd = fg_raw;
                    prev_fg_rect = Some(rc);
                }
            } else {
                prev_fg_rect_hwnd = 0;
                prev_fg_rect = None;
            }
            // Only stamp LAST_MOUSE_DRAG_END_MS on an ACTUAL window drag/resize (NOT ordinary clicks like clicking X to close a window!)
            if in_movesize || fg_rect_moving {
                LAST_MOUSE_DRAG_END_MS.store(now_ms_poll, Ordering::Relaxed);
            }
            let _ = was_lmb_down;
            was_lmb_down = lmb_now;
            let last_up_ms = LAST_MOUSE_DRAG_END_MS.load(Ordering::Relaxed);
            let dragging_now = lmb_now
                || in_movesize
                || fg_rect_moving
                || (last_up_ms > 0 && now_ms_poll.saturating_sub(last_up_ms) < 700);

            let fg_changed = fg_raw != prev_fg_raw;
            prev_fg_raw = fg_raw;
            if !dragging_now && !is_home_or_overlay_fg && fg_raw != 0 && fg_changed {
                if let Some(ext) = capture_other_foreground_hwnd(HWND(home_hwnd_raw as *mut _)) {
                    if !is_windows_desktop_foreground() {
                        last_ext_fg_poll.store(ext, Ordering::Relaxed);
                    }
                }
            }
            if !dragging_now
                && !is_home_or_overlay_fg
                && fg_raw != 0
                && (was_home_fg
                    || (HOME_AWAKE_MIRROR.load(Ordering::Relaxed)
                        && fg_changed
                        && !is_windows_desktop_foreground()))
            {
                let _ = p_events.send_event(UserEvent::ExternalAppActivated);
            }
            was_home_fg = is_home_or_overlay_fg;

            // Fallback Task View watcher: only run EnumWindows when foreground HWND changes or every 8th tick (~96ms)
            if !dragging_now && (fg_changed || tick_count % 8 == 0) {
                let tv_now = is_windows_task_view_open(HWND(home_hwnd_raw as *mut _));
                if tv_now && !was_task_view {
                    let _ = p_events.send_event(UserEvent::WinTabTriggered);
                }
                was_task_view = tv_now;
            }

            // Hook-free Win+D detection: detect Explorer desktop focus every 12ms (1 frame, <0.002ms single HWND check!)
            // while running full EnumWindows window-count check only on foreground changes or every 16th tick (~192ms).
            tick_count = tick_count.wrapping_add(1);
            let is_desk = !dragging_now && is_windows_desktop_foreground();
            let mut fire_desk = is_desk && !was_desktop_fg;
            was_desktop_fg = is_desk;
            if !dragging_now && (fg_changed || tick_count % 16 == 0) {
                let open_normal = count_open_normal_windows();
                if prev_open_normal > 0 && open_normal == 0 {
                    fire_desk = true;
                }
                prev_open_normal = open_normal;
            }
            if fire_desk {
                suppress_win_search_ms(950);
                let _ = p_events.send_event(UserEvent::DesktopShownHook);
            }
            thread::sleep(Duration::from_millis(12));
        }
    });

    // Wake existing instance when a second ImmersiveDeck.exe is launched
    let p_wake = proxy.clone();
    spawn_single_instance_wakeup(move || {
        let _ = p_wake.send_event(UserEvent::TrayShow);
    });

    let cached_running_windows: Arc<RwLock<Vec<RunningWindow>>> =
        Arc::new(RwLock::new(list_running_windows(&icons_dir)));
    let cache_for_refresh = Arc::clone(&cached_running_windows);
    let running_refresh_seq = Arc::new(AtomicU64::new(0));
    let seq_for_refresh = Arc::clone(&running_refresh_seq);
    let spawn_running_windows_refresh =
        move |p: EventLoopProxy<UserEvent>, ic: PathBuf, bwins: Vec<Value>| {
            let cache_ref = Arc::clone(&cache_for_refresh);
            let seq_ref = Arc::clone(&seq_for_refresh);
            let my_seq = seq_ref.fetch_add(1, Ordering::Relaxed) + 1;
            thread::spawn(move || {
                // Stage 1 (~1-2ms): EnumWindows + cached icons ONLY -> push immediately to UI (<10ms end-to-end!)
                let wins = list_running_windows(&ic);
                if seq_ref.load(Ordering::Relaxed) != my_seq {
                    return;
                }
                if let Ok(mut g) = cache_ref.write() {
                    *g = wins.clone();
                }
                let _ = p.send_event(UserEvent::SendToHome(json!({
                    "type": "running_windows_result",
                    "windows": wins,
                    "browser_windows": bwins,
                })));
                // Stage 2 (async background): full process snapshot for tray residents, never blocking top-bar updates!
                let trays = list_tray_residents(&ic, &wins);
                if seq_ref.load(Ordering::Relaxed) != my_seq {
                    return;
                }
                let _ = p.send_event(UserEvent::SendToHome(json!({
                    "type": "tray_residents_result",
                    "tray_residents": trays,
                })));
            });
        };

    let snapshot_cached_running_windows = {
        let cache_ref = Arc::clone(&cached_running_windows);
        let ic_fallback = icons_dir.clone();
        move || -> Vec<RunningWindow> {
            if let Ok(g) = cache_ref.read() {
                if !g.is_empty() {
                    return g
                        .iter()
                        .cloned()
                        .map(|mut w| {
                            w.is_minimized = is_window_minimized(HWND(w.hwnd as *mut _));
                            w
                        })
                        .collect();
                }
            }
            let fresh = list_running_windows(&ic_fallback);
            if let Ok(mut g) = cache_ref.write() {
                *g = fresh.clone();
            }
            fresh
        }
    };

    let mut periodic_preview_tick = 0u32;
    let mut interstellar_locked = false;
    let sd_awake = Arc::clone(&home_awake_flag);
    let sd_mp = Arc::clone(&music_playing_flag);
    let sd_audio = audio_ctrl.clone();
    let sd_proxy = proxy.clone();
    let sd_bounds_init = Arc::new(AtomicBool::new(false));
    let show_deck = move |window: &tao::window::Window,
                          hwnd: HWND,
                          home_wv: &WebView,
                          bring_to_front: bool,
                          cur_w: &mut u32,
                          cur_h: &mut u32,
                          is_visible: &mut bool,
                          is_deck_raised: &mut bool,
                          last_raised_at: &mut Instant,
                          last_fg_before_deck: &mut Option<isize>| {
        if bring_to_front {
            if let Some(other) = capture_restorable_external_foreground_hwnd(hwnd) {
                *last_fg_before_deck = Some(other);
            }
            *last_raised_at = Instant::now();
        }
        window.set_visible(true);
        let (_x, _y, w, h) = show_fullscreen_on_cursor_monitor(hwnd, bring_to_front);
        let next_w = w.max(640) as u32;
        let next_h = h.max(480) as u32;
        if !sd_bounds_init.swap(true, Ordering::Relaxed) || next_w != *cur_w || next_h != *cur_h {
            *cur_w = next_w;
            *cur_h = next_h;
            let _ = home_wv.set_bounds(full_rect(*cur_w, *cur_h));
        }
        let _ = home_wv.set_visible(true);
        sd_awake.store(bring_to_front, Ordering::Relaxed);
        HOME_AWAKE_MIRROR.store(bring_to_front, Ordering::Relaxed);
        sd_audio.set_active(bring_to_front && sd_mp.load(Ordering::Relaxed));
        if bring_to_front {
            WP_VIDEO_HARD_PAUSED.store(false, Ordering::Relaxed);
            if HOME_STATE_DIRTY.load(Ordering::Relaxed) || HOME_MUSIC_DIRTY.load(Ordering::Relaxed) {
                let _ = sd_proxy.send_event(UserEvent::FlushDeferredHomeSync);
            }
        }
        let _ = home_wv.evaluate_script(if bring_to_front {
            "window.__deckPause && window.__deckPause(false);"
        } else {
            "window.__deckPause && window.__deckPause(true);"
        });
        if bring_to_front {
            window.set_focus();
            let _ = home_wv.focus();
        }
        *is_visible = true;
        *is_deck_raised = bring_to_front;
    };

    let hd_awake = Arc::clone(&home_awake_flag);
    let hd_audio = audio_ctrl.clone();
    let hide_or_lower_deck = move |window: &tao::window::Window,
                                   hwnd: HWND,
                                   home_wv: &WebView,
                                   desktop_mode: bool,
                                   is_visible: &mut bool,
                                   is_deck_raised: &mut bool,
                                   last_fg_before_deck: Option<isize>,
                                   restore_prev_focus: bool| {
        *is_deck_raised = false;
        hd_awake.store(false, Ordering::Relaxed);
        HOME_AWAKE_MIRROR.store(false, Ordering::Relaxed);
        hd_audio.set_active(false);
        if desktop_mode {
            // Strip TOPMOST with SWP_NOACTIVATE first, hand off foreground while ImmersiveDeck still
            // holds the foreground lock (critical for 0x3000 elevated games like VALORANT!), then sink to HWND_BOTTOM.
            set_dynamic_topmost(hwnd, false);
            if restore_prev_focus {
                handoff_focus_away_from(hwnd, last_fg_before_deck);
            }
            set_pinned_to_bottom(hwnd, true);
            *is_visible = true;
        } else {
            window.set_visible(false);
            *is_visible = false;
            if restore_prev_focus {
                handoff_focus_away_from(hwnd, last_fg_before_deck);
            }
        }
        let pause_vid_now = !INTERSTELLAR_LOCKED_MIRROR.load(Ordering::Relaxed)
            && (!desktop_mode
                || is_fullscreen_game_active()
                || is_monitor_fully_occluded_by_external_app(hwnd));
        WP_VIDEO_HARD_PAUSED.store(pause_vid_now, Ordering::Relaxed);
        let _ = home_wv.evaluate_script(if pause_vid_now {
            "window.__setWallpaperVideoPaused && window.__setWallpaperVideoPaused(true); window.__deckPause && window.__deckPause(true, true);"
        } else {
            "window.__deckPause && window.__deckPause(true, false);"
        });
    };

    event_loop.run(move |event, elwt, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::NewEvents(StartCause::Init) => {
                // Recover any app sessions left ducked by a prior unclean exit / hot-deploy!
                let _ = recover_stuck_ducked_sessions();
                if cfg.settings.hide_taskbar {
                    set_windows_taskbar_visible(false);
                }
                if !start_in_tray {
                    show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                    if cfg.settings.boot_warp_enabled {
                        let p_boot = proxy.clone();
                        thread::spawn(move || {
                            thread::sleep(Duration::from_millis(160));
                            let _ = p_boot.send_event(UserEvent::SendToHome(json!({
                                "type": "play_interstellar_boot",
                                "mode": "boot",
                            })));
                        });
                    }
                } else if cfg.settings.desktop_mode {
                    show_deck(&window, hwnd, &home_wv, false, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                }
                if cfg.settings.orb_enabled {
                    let (_, _, sw, sh) = show_cyberus_orb_in_corner(
                        orb_hwnd,
                        &cfg.settings.orb_corner,
                        cfg.settings.orb_offset_x,
                        cfg.settings.orb_offset_y,
                    );
                    let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                    let _ = orb_wv.set_visible(true);
                    let is_light = sample_corner_is_light_bg(&cfg.settings.orb_corner);
                    eval_orb(&orb_wv, &json!({
                        "type": "orb_state",
                        "mode": if cfg.settings.ai.always_listen_enabled { "idle" } else { "paused" },
                        "is_light_bg": is_light,
                    }));
                }
                // Sync pending todos onto Top-Right Cyber HUD at startup if any are unfinished
                if cfg.settings.top_hud_enabled && cfg.todos.iter().any(|t| !t.done) {
                    let (hw, hh) = show_top_hud_overlay_top_right(
                        top_hud_hwnd,
                        cfg.settings.hud_offset_x,
                        cfg.settings.hud_offset_y,
                    );
                    let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                    let _ = top_hud_wv.set_visible(true);
                    top_hud_visible = true;
                    eval_top_hud(&top_hud_wv, &json!({ "type": "hud_font", "font_px": cfg.settings.hud_font_px }));
                    eval_top_hud(&top_hud_wv, &json!({
                        "type": "hud_palette",
                        "theme": cfg.settings.top_hud_theme,
                        "palette": sample_top_right_bg_adaptive_palette(),
                    }));
                    eval_top_hud(&top_hud_wv, &json!({
                        "type": "hud_sync_todos",
                        "todos": cfg.todos,
                    }));
                }
                // Silent background cache hygiene 8s after boot (never touches cookies / logins / offline voice packs)
                {
                    let ddir_clean = data_dir.clone();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_secs(8));
                        let _ = prune_stale_caches(&ddir_clean, false);
                    });
                }
            }
            Event::WindowEvent { window_id, event: win_ev, .. } => {
                if window_id == home_win_id {
                    match win_ev {
                        WindowEvent::CloseRequested => {
                            overview_open = false;
                            hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, true);
                        }
                        WindowEvent::Focused(focused) => {
                            if is_visible {
                                if focused || is_exact_window_foreground(hwnd) {
                                    is_deck_raised = !is_pinned_to_bottom();
                                    if is_deck_raised {
                                        home_awake_flag.store(true, Ordering::Relaxed);
                                        HOME_AWAKE_MIRROR.store(true, Ordering::Relaxed);
                                        WP_VIDEO_HARD_PAUSED.store(false, Ordering::Relaxed);
                                        audio_ctrl.set_active(music_playing_flag.load(Ordering::Relaxed));
                                        if HOME_STATE_DIRTY.swap(false, Ordering::Relaxed) {
                                            sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                                        }
                                        let _ = home_wv.evaluate_script("window.__setWallpaperVideoPaused && window.__setWallpaperVideoPaused(false); window.__deckPause && window.__deckPause(false);");
                                        spawn_running_windows_refresh(
                                            proxy.clone(),
                                            icons_dir.clone(),
                                            browser_windows_payload(&browser_wins),
                                        );
                                    }
                                } else {
                                    let fg_now = get_foreground_hwnd_raw();
                                    let fg_is_own_window = fg_now == hwnd.0 as isize
                                        || fg_now == orb_hwnd.0 as isize
                                        || fg_now == voice_ov_hwnd.0 as isize
                                        || fg_now == top_hud_hwnd.0 as isize
                                        || fg_now == side_cards_hwnd.0 as isize;
                                    // Only count cursor-over-overlay as staying on Deck when NO external window took foreground!
                                    // Otherwise switching to a game while cursor rests near the corner/edge leaves Deck stuck raised.
                                    let focus_on_own_overlay = fg_is_own_window
                                        || (fg_now == 0 && (is_cursor_inside_window(orb_hwnd) || is_cursor_inside_window(side_cards_hwnd)));
                                    if !interstellar_locked
                                        && !voice_overlay_open
                                        && !voice_overlay_preview_open
                                        && !focus_on_own_overlay
                                        && last_raised_at.elapsed() >= Duration::from_millis(360)
                                        && last_win_d_at.elapsed() >= Duration::from_millis(1150)
                                    {
                                        // Respect 360ms raise grace window & keep Main Deck intact while interacting with Cyberus Orb / VoiceOverlay!
                                        overview_open = false;
                                        is_deck_raised = false;
                                        home_awake_flag.store(false, Ordering::Relaxed);
                                        HOME_AWAKE_MIRROR.store(false, Ordering::Relaxed);
                                        audio_ctrl.set_active(false);
                                        set_dynamic_topmost(hwnd, false);
                                        if cfg.settings.desktop_mode {
                                            set_pinned_to_bottom(hwnd, true);
                                        }
                                        let _ = home_wv.evaluate_script("window.__deckPause && window.__deckPause(true);");
                                    }
                                }
                            }
                        }
                        WindowEvent::Resized(sz) => {
                            if sz.width > 0 && sz.height > 0 && (sz.width != cur_w || sz.height != cur_h) {
                                cur_w = sz.width;
                                cur_h = sz.height;
                                let _ = home_wv.set_bounds(full_rect(cur_w, cur_h));
                            }
                        }
                        WindowEvent::ScaleFactorChanged { .. } => {
                            let _ = proxy.send_event(UserEvent::DisplayChanged);
                        }
                        _ => {}
                    }
                } else if window_id == clipboard_win_id {
                    match win_ev {
                        WindowEvent::Focused(true) => {
                            if clipboard_open {
                                let _ = clipboard_wv.focus();
                            }
                        }
                        WindowEvent::Focused(false) => {
                            if clipboard_open
                                && !cfg.settings.clipboard_pinned
                                && clipboard_opened_at.elapsed() >= Duration::from_millis(260)
                            {
                                clipboard_open = false;
                                set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open || screenshot_active || long_shot_active.load(Ordering::Relaxed));
                                hide_overlay_window(clipboard_hwnd);
                                let _ = clipboard_wv.set_visible(false);
                            }
                        }
                        WindowEvent::Moved(_) => {
                            if clipboard_open {
                                if let Some((cx, cy)) = get_window_top_left(clipboard_hwnd) {
                                    cfg.settings.clipboard_pos_x = Some(cx);
                                    cfg.settings.clipboard_pos_y = Some(cy);
                                }
                            }
                        }
                        _ => {}
                    }
                } else if let Some(idx) = browser_wins.iter().position(|b| b.window.id() == window_id) {
                    match win_ev {
                        WindowEvent::CloseRequested => {
                            let removed = browser_wins.remove(idx);
                            stage_memory.prune_browser(removed.win_id);
                            if let Some(it) = cfg.items.iter_mut().find(|i| i.id == removed.item_id) {
                                if is_safe_http_url(&removed.url) {
                                    it.last_url = Some(removed.url);
                                    save_config_async(&config_path, &cfg);
                                }
                            }
                            spawn_running_windows_refresh(
                                proxy.clone(),
                                icons_dir.clone(),
                                browser_windows_payload(&browser_wins),
                            );
                        }
                        WindowEvent::Resized(sz) => {
                            if sz.width > 0 && sz.height > 0 {
                                let _ = browser_wins[idx].webview.set_bounds(full_rect(sz.width, sz.height));
                            }
                        }
                        _ => {}
                    }
                }
            }
            Event::UserEvent(ue) => match ue {
                UserEvent::HotkeyTriggered => {
                    if interstellar_locked {
                        set_interstellar_lock_topmost(hwnd, true);
                        return;
                    }
                    // 180ms debounce prevents rapid Alt+Q mashing from ever racing Z-order transitions
                    if last_hotkey_at.elapsed() < Duration::from_millis(180) {
                        return;
                    }
                    last_hotkey_at = Instant::now();
                    let should_hide = is_deck_raised && !is_pinned_to_bottom() && is_exact_window_foreground(hwnd);
                    if should_hide {
                        overview_open = false;
                        if let Some((StageTarget::BuiltinBrowser(wid), _)) = stage_memory.resolve_live_target(
                            |id| browser_wins.iter().any(|b| b.win_id == id),
                            is_window_alive,
                        ) {
                            if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                let _ = show_app_window_fullscreen(bw.hwnd, true);
                                bw.window.set_focus();
                                let _ = bw.webview.focus();
                                return;
                            }
                        }
                        hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, true);
                    } else {
                        if cfg.settings.suppress_hotkey_in_fullscreen_game && is_fullscreen_game_active() {
                            return;
                        }
                        if let Some(st) = capture_current_stage_target(hwnd, &browser_wins, is_deck_raised) {
                            stage_memory.record(st, &cfg.settings.active_desktop_id);
                        }
                        overview_open = false;
                        show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                        spawn_running_windows_refresh(
                            proxy.clone(),
                            icons_dir.clone(),
                            browser_windows_payload(&browser_wins),
                        );
                        spawn_overview_batch_previews(
                            proxy.clone(),
                            data_dir.clone(),
                            browser_wins.iter().map(|b| (format!("web-{}", b.win_id), b.hwnd.0 as isize)).collect(),
                            320,
                        );
                    }
                }
                UserEvent::ExternalAppActivated => {
                    let fg_now = get_foreground_hwnd_raw();
                    let focus_on_own_overlay = fg_now == hwnd.0 as isize
                        || fg_now == orb_hwnd.0 as isize
                        || fg_now == voice_ov_hwnd.0 as isize
                        || fg_now == top_hud_hwnd.0 as isize
                        || fg_now == side_cards_hwnd.0 as isize
                        || fg_now == clipboard_hwnd.0 as isize
                        || is_cursor_inside_window(orb_hwnd)
                        || is_cursor_inside_window(side_cards_hwnd);
                    let needs_lower = is_deck_raised || !is_pinned_to_bottom() || overview_open || sysmon_open;
                    if is_visible
                        && needs_lower
                        && !voice_overlay_open
                        && !focus_on_own_overlay
                        && cfg.settings.desktop_mode
                        && last_raised_at.elapsed() >= Duration::from_millis(360)
                        && last_win_d_at.elapsed() >= Duration::from_millis(1150)
                    {
                        overview_open = false;
                        sysmon_open = false;
                        sysmon_opened_over_external = false;
                        filehub_opened_over_external = false;
                        is_deck_raised = false;
                        home_awake_flag.store(false, Ordering::Relaxed);
                        HOME_AWAKE_MIRROR.store(false, Ordering::Relaxed);
                        audio_ctrl.set_active(false);
                        set_dynamic_topmost(hwnd, false);
                        set_pinned_to_bottom(hwnd, true);
                        let _ = home_wv.evaluate_script("window.__deckPause && window.__deckPause(true);");
                    }
                }
                UserEvent::DisplayChanged => {
                    // Push live physical resolution & Hz badge to Main Deck HUD immediately (no forced resolution lock!)
                    let (dw, dh, dhz) = current_display_mode_brief();
                    eval_home(&home_wv, &json!({
                        "type": "display_mode_badge",
                        "width": dw,
                        "height": dh,
                        "hz": dhz,
                    }));
                    // Instant zero-flicker refit of Main Deck, Cyberus Orb, Top-Right HUD, Voice Overlay,
                    // and active Built-in Web Windows when monitor switches between 4K and 1080p 300Hz (or DPI changes)!
                    last_monitor_rect = cursor_monitor_rect();
                    if cfg.settings.hide_taskbar {
                        set_windows_taskbar_visible(false);
                    }
                    if is_visible {
                        let bring_front = is_deck_raised && !is_pinned_to_bottom();
                        let (_x, _y, w, h) = show_fullscreen_on_cursor_monitor(hwnd, bring_front);
                        cur_w = w.max(640) as u32;
                        cur_h = h.max(480) as u32;
                        let _ = home_wv.set_bounds(full_rect(cur_w, cur_h));
                        let _ = home_wv.evaluate_script("window.__onDisplayChanged && window.__onDisplayChanged();");
                    }
                    if cfg.settings.orb_enabled {
                        let (_, _, sw, sh) = show_cyberus_orb_in_corner(
                            orb_hwnd,
                            &cfg.settings.orb_corner,
                            cfg.settings.orb_offset_x,
                            cfg.settings.orb_offset_y,
                        );
                        let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                        eval_orb(
                            &orb_wv,
                            &json!({
                                "type": "orb_bg",
                                "is_light_bg": sample_corner_is_light_bg(&cfg.settings.orb_corner),
                            }),
                        );
                    }
                    if top_hud_visible && cfg.settings.top_hud_enabled {
                        let (hw, hh) = show_top_hud_overlay_top_right(
                            top_hud_hwnd,
                            cfg.settings.hud_offset_x,
                            cfg.settings.hud_offset_y,
                        );
                        let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                    }
                    if side_cards_visible && side_cards_enabled_in_cfg(&cfg) && !side_cards_in_game_hidden && !interstellar_locked {
                        let (scw, sch) = show_side_cards_overlay_right_edge(side_cards_hwnd);
                        let _ = side_cards_wv.set_bounds(full_rect(scw.max(220) as u32, sch.max(280) as u32));
                    }
                    if voice_overlay_open {
                        let (ow, oh) = show_voice_overlay_centered(voice_ov_hwnd, cfg.settings.voice_offset_y);
                        let _ = voice_ov_wv.set_bounds(full_rect(ow.max(520) as u32, oh.max(300) as u32));
                    }
                    for bw in &browser_wins {
                        if let Some((bw_w, bw_h)) = refit_app_window_to_monitor_noactivate(bw.hwnd) {
                            let _ = bw.webview.set_bounds(full_rect(bw_w.max(320) as u32, bw_h.max(240) as u32));
                        }
                    }
                }
                UserEvent::WinDRawPressed => {
                    if interstellar_locked {
                        set_interstellar_lock_topmost(hwnd, true);
                        return;
                    }
                    // Never block intentional Win+D in borderless fullscreen games (VALORANT / LoL)!
                    if last_win_d_at.elapsed() < Duration::from_millis(120) {
                        return;
                    }
                    last_win_d_at = Instant::now();
                    last_win_d_raw_handled_at = Instant::now();
                    win_search_seq = win_search_seq.wrapping_add(1);
                    search_restore_seq = search_restore_seq.wrapping_add(1);
                    let had_search_over_stage = search_opened_over_stage.take().is_some();
                    overview_opened_by_win_tab = false;
                    OVERVIEW_WIN_TAB_ACTIVE.store(false, Ordering::Relaxed);
                    suppress_win_search_ms(950);
                    dismiss_windows_start_menu_if_open();

                    // Toggle-back check: if user is ALREADY on the clean desktop (e.g. came here via Win+D or Alt+1/2/3)
                    // and has a live Win+D snapshot OR StageMemory target, probe whether any JS panel is open;
                    // if none is open, immediately toggle back to the previously open app(s)!
                    let has_live_win_d_target = win_d_snapshot_ext.iter().any(|&h| is_window_alive(h))
                        || win_d_snapshot_browsers
                            .iter()
                            .any(|wid| browser_wins.iter().any(|b| b.win_id == *wid))
                        || stage_memory
                            .resolve_live_target(
                                |wid| browser_wins.iter().any(|b| b.win_id == wid),
                                is_window_alive,
                            )
                            .is_some();
                    let on_clean_desktop = is_deck_raised
                        && !is_pinned_to_bottom()
                        && (is_window_or_owned_foreground(hwnd)
                            || is_windows_desktop_foreground()
                            || count_open_normal_windows() == 0)
                        && !overview_open
                        && !voice_overlay_open
                        && !voice_overlay_preview_open
                        && !had_search_over_stage;
                    if on_clean_desktop && has_live_win_d_target {
                        win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                        last_stage_restore_at = Instant::now();
                        eval_home(&home_wv, &json!({ "type": "win_d_on_desktop_probe" }));
                        return;
                    }

                    // Leaving active app(s) or built-in browser for desktop: snapshot ALL open windows BEFORE minimizing!
                    // Also fallback to `last_external_fg_shared` / `last_fg_before_deck` in case Explorer won the 1ms race.
                    let visible_ext_now = list_visible_normal_window_hwnds();
                    let open_bw_ids: Vec<u64> = browser_wins
                        .iter()
                        .filter(|b| !is_window_minimized(b.hwnd))
                        .map(|b| b.win_id)
                        .collect();
                    let last_ext_tracked = last_external_fg_shared.load(Ordering::Relaxed);
                    let live_stage = capture_current_stage_target(hwnd, &browser_wins, is_deck_raised);
                    let primary_stage = resolve_win_d_fallback_target(
                        live_stage,
                        &visible_ext_now,
                        last_ext_tracked,
                        last_fg_before_deck,
                        &open_bw_ids,
                        is_window_alive,
                    );
                    if let Some(st) = primary_stage {
                        stage_memory.record(st, &cfg.settings.active_desktop_id);
                    }
                    let mut snap_ext = visible_ext_now;
                    if let Some(StageTarget::ExternalWindow(ph)) = primary_stage {
                        if ph != 0 && is_window_alive(ph) {
                            snap_ext.retain(|&x| x != ph);
                            snap_ext.insert(0, ph);
                        }
                    } else if snap_ext.is_empty() && last_ext_tracked != 0 && is_window_alive(last_ext_tracked) {
                        snap_ext.push(last_ext_tracked);
                    }
                    if !snap_ext.is_empty() || !open_bw_ids.is_empty() {
                        win_d_snapshot_ext = snap_ext;
                        win_d_snapshot_browsers = open_bw_ids;
                    }
                    // Immediately stop & dismiss Cyberus Voice Overlay, listening, and TTS playback!
                    if voice_overlay_open || voice_overlay_preview_open {
                        voice_overlay_open = false;
                        voice_overlay_preview_open = false;
                        voice_overlay_flag.store(false, Ordering::Relaxed);
                        set_raw_escape_enabled(false);
                        voice_ctrl.stop();
                        mic_duck_flag.store(false, Ordering::Relaxed);
                        tts_duck_flag.store(false, Ordering::Relaxed);
                        let _ = duck_other_app_audio(false, 1.0);
                        hide_overlay_window(voice_ov_hwnd);
                        let _ = voice_ov_wv.set_visible(false);
                        voice_opened_from_home = false;
                        if cfg.settings.orb_enabled && !alarm_ringing {
                            let mode = if turrets_working {
                                "working"
                            } else if cfg.settings.ai.always_listen_enabled {
                                "idle"
                            } else {
                                "paused"
                            };
                            eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": mode }));
                        }
                    }
                    eval_home(&home_wv, &json!({ "type": "stop_tts" }));
                    eval_home(&home_wv, &json!({ "type": "voice_dim", "on": false }));
                    overview_open = false;
                    eval_home(&home_wv, &json!({ "type": "dismiss_all_panels" }));
                    // Raise ImmersiveDeck backdrop FIRST before minimizing apps so the old Windows desktop NEVER flashes!
                    if cfg.settings.desktop_mode {
                        ensure_desktop_backdrop_visible(hwnd);
                    }
                    minimize_other_normal_windows(None);
                    for bw in &browser_wins {
                        if !is_window_minimized(bw.hwnd) {
                            minimize_window(bw.hwnd);
                        }
                    }
                    show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                    raise_deck_above_lingering_windows(hwnd);
                    if cfg.settings.orb_enabled {
                        reassert_overlay_topmost(orb_hwnd);
                    }
                    if top_hud_visible && cfg.settings.top_hud_enabled {
                        reassert_overlay_topmost(top_hud_hwnd);
                    }
                    if side_cards_visible {
                        reassert_overlay_topmost(side_cards_hwnd);
                    }
                    // Follow-up guard: catch Explorer's delayed Win+D bounce/restore (including elevated 0x3000 WeGame
                    // popping back out when ShowDesktop exits) and hold ImmersiveDeck cleanly above it!
                    let home_raw = hwnd.0 as isize;
                    let orb_raw_g = if cfg.settings.orb_enabled { orb_hwnd.0 as isize } else { 0 };
                    let hud_raw_g = if top_hud_visible && cfg.settings.top_hud_enabled { top_hud_hwnd.0 as isize } else { 0 };
                    let sc_raw_g = if side_cards_visible { side_cards_hwnd.0 as isize } else { 0 };
                    let keep_tb = cfg.settings.hide_taskbar;
                    let my_guard_seq = win_d_guard_seq.fetch_add(1, Ordering::Relaxed) + 1;
                    let guard_ref = Arc::clone(&win_d_guard_seq);
                    thread::spawn(move || {
                        let h = HWND(home_raw as *mut _);
                        for wait_ms in [55u64, 125u64, 230u64, 390u64] {
                            thread::sleep(Duration::from_millis(wait_ms));
                            if guard_ref.load(Ordering::Relaxed) != my_guard_seq {
                                break;
                            }
                            if count_open_normal_windows() > 0 {
                                minimize_other_normal_windows(None);
                            }
                            if keep_tb {
                                ensure_windows_taskbar_hidden_fast();
                            }
                            if count_open_normal_windows() > 0 || !is_exact_window_foreground(h) {
                                raise_deck_above_lingering_windows(h);
                                for ov_raw in [orb_raw_g, hud_raw_g, sc_raw_g] {
                                    if ov_raw != 0 {
                                        reassert_overlay_topmost(HWND(ov_raw as *mut _));
                                    }
                                }
                            } else {
                                ensure_desktop_backdrop_visible(h);
                                restore_and_focus_window(h);
                            }
                        }
                    });
                    spawn_running_windows_refresh(
                        proxy.clone(),
                        icons_dir.clone(),
                        browser_windows_payload(&browser_wins),
                    );
                    spawn_overview_batch_previews(
                        proxy.clone(),
                        data_dir.clone(),
                        browser_wins.iter().map(|b| (format!("web-{}", b.win_id), b.hwnd.0 as isize)).collect(),
                        320,
                    );
                }
                UserEvent::WinTabTriggered => {
                    if interstellar_locked {
                        set_interstellar_lock_topmost(hwnd, true);
                        return;
                    }
                    if cfg.settings.suppress_hotkey_in_fullscreen_game && is_fullscreen_game_active() {
                        return;
                    }
                    let dir = if is_shift_key_held() { -1 } else { 1 };
                    if overview_open {
                        // Repeated Tab presses while holding Win ALWAYS cycle Overview cards (Shift reverses direction!).
                        if last_overview_cycle_at.elapsed() >= Duration::from_millis(75) {
                            last_overview_cycle_at = Instant::now();
                            last_win_tab_at = Instant::now();
                            suppress_win_search_ms(700);
                            overview_opened_by_win_tab = true;
                            OVERVIEW_WIN_TAB_ACTIVE.store(true, Ordering::Relaxed);
                            OVERVIEW_WIN_TAB_OPENED_MS.store(raw_monotonic_ms(), Ordering::Relaxed);
                            if !is_window_or_owned_foreground(hwnd) {
                                restore_and_focus_window(hwnd);
                            }
                            eval_home(&home_wv, &json!({ "type": "cycle_overview", "delta": dir }));
                        }
                        return;
                    }
                    if last_win_tab_at.elapsed() < Duration::from_millis(80) {
                        return;
                    }
                    last_win_tab_at = Instant::now();
                    last_overview_cycle_at = Instant::now();
                    let home_raw = hwnd.0 as isize;
                    let keep_tb = cfg.settings.hide_taskbar;
                    let p_wt = proxy.clone();
                    let log_path = data_dir.join("wintab_diag.log");
                    // Ultra-fast Task View dismissal: the exact millisecond XamlExplorerHostIslandWindow
                    // appears, immediately release Win/Tab logically + send clean Escape (NO 160ms wait!),
                    // then immediately raise ImmersiveDeck Mission Control (~25-40ms total!).
                    thread::spawn(move || {
                        let h = HWND(home_raw as *mut _);
                        let started = Instant::now();
                        let mut saw_tv = false;
                        let mut dismissed_count = 0u32;
                        let mut sample_fg = String::new();
                        while started.elapsed() < Duration::from_millis(180) {
                            if is_windows_task_view_open(h) {
                                saw_tv = true;
                                if sample_fg.is_empty() {
                                    sample_fg = describe_foreground_window();
                                }
                                if dismiss_windows_task_view_if_open(h) {
                                    dismissed_count += 1;
                                }
                                thread::sleep(Duration::from_millis(14));
                                if is_windows_task_view_open(h) {
                                    if dismiss_windows_task_view_if_open(h) {
                                        dismissed_count += 1;
                                    }
                                    thread::sleep(Duration::from_millis(14));
                                }
                                break;
                            }
                            thread::sleep(Duration::from_millis(8));
                        }
                        if sample_fg.is_empty() {
                            sample_fg = describe_foreground_window();
                        }
                        let after_fg = describe_foreground_window();
                        let _ = std::fs::write(
                            &log_path,
                            format!(
                                "ts={} saw_tv={} dismissed={} elapsed={}ms\nBEFORE: {}\nAFTER:  {}\n",
                                now_secs(),
                                saw_tv,
                                dismissed_count,
                                started.elapsed().as_millis(),
                                sample_fg,
                                after_fg
                            ),
                        );
                        if keep_tb {
                            set_windows_taskbar_visible(false);
                        }
                        let _ = p_wt.send_event(UserEvent::WinTabOpenOverview(dir));
                    });
                }
                UserEvent::SwitchDesktopSlot(slot) => {
                    if interstellar_locked {
                        return;
                    }
                    // Never block intentional Alt+1/2/3 desktop switching inside borderless fullscreen games!
                    if last_desktop_hk_at.elapsed() < Duration::from_millis(100) {
                        return;
                    }
                    last_desktop_hk_at = Instant::now();
                    win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                    if let Some(desk) = cfg.settings.desktop_spaces.get(slot).cloned() {
                        let target_mode = if cfg.settings.mode_profiles.iter().any(|p| p.id == desk.mode_id) {
                            desk.mode_id.clone()
                        } else {
                            "all".to_string()
                        };
                        let is_gaming_desk = target_mode == "gaming"
                            || desk.id == "desktop-2"
                            || desk.name.contains("游戏");
                        let fg_now = get_foreground_hwnd_raw();
                        let snap_to_game = if is_gaming_desk {
                            find_running_game_window_hwnd().filter(|&gh| gh != fg_now)
                        } else {
                            None
                        };
                        let on_clean_desktop = is_deck_raised
                            && !is_pinned_to_bottom()
                            && is_exact_window_foreground(hwnd)
                            && !overview_open
                            && !sysmon_open
                            && !voice_overlay_open
                            && !voice_overlay_preview_open;
                        let is_same_desktop = desk.id == cfg.settings.active_desktop_id;

                        // Re-pressing the SAME active Alt+1/2/3 while already on the clean desktop:
                        // Probe JS first (just like Win+D): if any modal/drawer or card-hall view is open,
                        // dismiss it to reveal the live desktop wallpaper; only toggle back to StageMemory
                        // if the user was ALREADY looking at the clean live wallpaper!
                        if on_clean_desktop
                            && is_same_desktop
                            && snap_to_game.is_none()
                            && stage_memory
                                .resolve_live_target(
                                    |wid| browser_wins.iter().any(|b| b.win_id == wid),
                                    is_window_alive,
                                )
                                .is_some()
                        {
                            last_stage_restore_at = Instant::now();
                            eval_home(&home_wv, &json!({ "type": "win_d_on_desktop_probe" }));
                            return;
                        }

                        // Leaving an active app or built-in browser via Alt+1/2/3: remember it BEFORE raising desktop!
                        if !on_clean_desktop {
                            if let Some(st) = capture_current_stage_target(hwnd, &browser_wins, is_deck_raised) {
                                stage_memory.record(st, &cfg.settings.active_desktop_id);
                            }
                        }

                        cfg.settings.active_desktop_id = desk.id.clone();
                        cfg.settings.active_mode = target_mode.clone();
                        gaming_mode_shared.store(target_mode == "gaming", Ordering::Relaxed);
                        if !browser_wins.is_empty() {
                            let allow_web = builtin_web_allowed(&cfg);
                            for bw in &browser_wins {
                                set_window_alttab_visibility(bw.hwnd, allow_web);
                            }
                        }

                        if let Some(game_hwnd) = snap_to_game {
                            // Alt+2 -> active VALORANT/LoL match: 0ms focus handoff WITHOUT spinning up 4K wallpaper decoder!
                            HOME_STATE_DIRTY.store(true, Ordering::Relaxed);
                            stage_memory.record(StageTarget::ExternalWindow(game_hwnd), &desk.id);
                            hide_or_lower_deck(
                                &window,
                                hwnd,
                                &home_wv,
                                cfg.settings.desktop_mode,
                                &mut is_visible,
                                &mut is_deck_raised,
                                Some(game_hwnd),
                                true,
                            );
                        } else {
                            // Alt+1 / Alt+2 (already in game or no game) / Alt+3:
                            // Single DWM lift + 150-byte fast-switch IPC (warm pooled <video> crossfades in <2ms, zero 100KB state_sync!)
                            ensure_desktop_backdrop_visible(hwnd);
                            set_home_wallpaper_video_paused(&home_wv, false);
                            if !overview_open {
                                sysmon_open = false;
                                sysmon_opened_over_external = false;
                                show_deck(
                                    &window,
                                    hwnd,
                                    &home_wv,
                                    true,
                                    &mut cur_w,
                                    &mut cur_h,
                                    &mut is_visible,
                                    &mut is_deck_raised,
                                    &mut last_raised_at,
                                    &mut last_fg_before_deck,
                                );
                                // Cleanly tuck away any un-minimized built-in browser behind the switched desktop
                                // (already remembered in stage_memory so Win+D or re-pressing Alt+N restores it in 1ms!)
                                for bw in &browser_wins {
                                    if !is_window_minimized(bw.hwnd) {
                                        minimize_window(bw.hwnd);
                                    }
                                }
                                // Ensure elevated windows like WeGame (0x3000) never occlude the switched desktop wallpaper!
                                raise_deck_above_lingering_windows(hwnd);
                            }
                            eval_home(
                                &home_wv,
                                &json!({
                                    "type": "desktop_fast_switch",
                                    "active_desktop_id": desk.id,
                                    "active_mode": target_mode,
                                    "show_wallpaper_home": !overview_open,
                                    "dismiss_panels": !overview_open,
                                }),
                            );
                        }

                        // Offload config save, mode filter, window minimization & refresh completely off the hot UI switch thread!
                        save_config_async(&config_path, &cfg);
                        if cfg.settings.vpn_gaming_auto_direct {
                            let target_vpn_mode = if is_gaming_desk { "direct" } else { "rule" };
                            let p_vpn_auto = proxy.clone();
                            thread::spawn(move || {
                                if let Ok(snap) = set_vpn_mode(target_vpn_mode) {
                                    let _ = p_vpn_auto.send_event(UserEvent::SendToHome(json!({
                                        "type": "vpn_snapshot",
                                        "snapshot": snap,
                                    })));
                                }
                            });
                        }
                        let hw_notes = spawn_mode_hardware_automation(&cfg, &mode_hw_gen);
                        let mname = cfg
                            .settings
                            .mode_profiles
                            .iter()
                            .find(|p| p.id == target_mode)
                            .map(|p| format!("{} {}", p.icon, p.name))
                            .unwrap_or_else(|| target_mode.clone());
                        let mut summary = format!("{} 已切至「{}」(Alt+{}) · {}", desk.icon, desk.name, slot + 1, mname);
                        if !hw_notes.is_empty() {
                            summary.push_str(&format!(" · {}", hw_notes.join(" · ")));
                        }
                        if snap_to_game.is_none() {
                            send_toast(&home_wv, &summary);
                        }
                        if top_hud_visible && cfg.settings.top_hud_enabled {
                            eval_top_hud(&top_hud_wv, &json!({
                                "type": "hud_danmaku",
                                "speaker": format!("桌面 {}", slot + 1),
                                "text": summary,
                                "tone_style": "",
                            }));
                        }

                        let cfg_clone = cfg.clone();
                        let data_dir_clone = data_dir.clone();
                        let mode_for_min = target_mode.clone();
                        let profiles_for_min = cfg.settings.mode_profiles.clone();
                        let p_after = proxy.clone();
                        let ic_after = icons_dir.clone();
                        let bwins_after = browser_windows_payload(&browser_wins);
                        thread::spawn(move || {
                            sync_active_mode_filter(&data_dir_clone, &cfg_clone);
                            let minimized = minimize_disallowed_windows(&mode_for_min, &profiles_for_min);
                            if minimized > 0 {
                                thread::sleep(Duration::from_millis(220));
                                let wins = list_running_windows(&ic_after);
                                let _ = p_after.send_event(UserEvent::SendToHome(json!({
                                    "type": "running_windows_result",
                                    "windows": wins,
                                    "browser_windows": bwins_after,
                                })));
                            }
                        });
                    }
                }
                UserEvent::InterstellarLockHotkey => {
                    if interstellar_locked {
                        set_interstellar_lock_topmost(hwnd, true);
                        return;
                    }
                    interstellar_locked = true;
                    INTERSTELLAR_LOCKED_MIRROR.store(true, Ordering::Relaxed);
                    overview_open = false;
                    if voice_overlay_open {
                        voice_overlay_open = false;
                        hide_overlay_window(voice_ov_hwnd);
                    }
                    if cfg.settings.orb_enabled {
                        hide_overlay_window(orb_hwnd);
                    }
                    if side_cards_visible {
                        side_cards_visible = false;
                        hide_overlay_window(side_cards_hwnd);
                        let _ = side_cards_wv.set_visible(false);
                    }
                    ensure_desktop_backdrop_visible(hwnd);
                    set_home_wallpaper_video_paused(&home_wv, false);
                    sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                    show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                    set_interstellar_lock_topmost(hwnd, true);
                    eval_home(&home_wv, &json!({
                        "type": "enter_interstellar_lock",
                        "has_pin": cfg.settings.lock_pin_hash.is_some(),
                    }));
                }
                UserEvent::FileHubHotkey => {
                    if interstellar_locked
                        || (cfg.settings.suppress_hotkey_in_fullscreen_game && is_fullscreen_game_active())
                        || last_filehub_hk_at.elapsed() < Duration::from_millis(240)
                    {
                        return;
                    }
                    last_filehub_hk_at = Instant::now();
                    let deck_fg = is_deck_raised && !is_pinned_to_bottom() && is_exact_window_foreground(hwnd);
                    if !deck_fg {
                        filehub_opened_over_external = true;
                        if let Some(st) = capture_current_stage_target(hwnd, &browser_wins, is_deck_raised) {
                            stage_memory.record(st, &cfg.settings.active_desktop_id);
                        }
                    }
                    overview_open = false;
                    show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                    eval_home(&home_wv, &json!({ "type": "toggle_file_hub" }));
                }
                UserEvent::DailyTodoRefresh(today) => {
                    let (changed, evicted) = refresh_todos_for_day(&mut cfg, &today);
                    let cal_rem_changed = sync_calendar_reminders_to_todos(
                        &cfg.calendar_events,
                        &mut cfg.todos,
                        local_solar_today(),
                        now_secs(),
                    );
                    if cal_rem_changed {
                        let _ = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
                    }
                    if changed || cal_rem_changed {
                        save_config_async(&config_path, &cfg);
                        if !evicted.is_empty() {
                            eval_home(&home_wv, &json!({
                                "type": "todo_evict_anim",
                                "evicted": evicted,
                                "reason": "daily",
                            }));
                        }
                        sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                        eval_top_hud(&top_hud_wv, &json!({
                            "type": "hud_todos",
                            "todos": &cfg.todos,
                        }));
                    }
                }
                UserEvent::SnapHudHotkey => {
                    if interstellar_locked
                        || (cfg.settings.suppress_hotkey_in_fullscreen_game && is_fullscreen_game_active())
                        || last_snap_hk_at.elapsed() < Duration::from_millis(240)
                    {
                        return;
                    }
                    last_snap_hk_at = Instant::now();
                    let fg_ext = capture_restorable_external_foreground_hwnd(hwnd).unwrap_or(0);
                    if fg_ext != 0 {
                        snap_target_hwnd = fg_ext;
                    }
                    let target_title = if snap_target_hwnd != 0 {
                        snapshot_cached_running_windows()
                            .into_iter()
                            .find(|w| w.hwnd == snap_target_hwnd)
                            .map(|w| w.title)
                            .unwrap_or_else(|| "当前活动窗口".into())
                    } else {
                        "请选择要分屏的窗口".into()
                    };
                    overview_open = false;
                    show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                    eval_home(&home_wv, &json!({
                        "type": "open_snap_hud",
                        "hwnd": snap_target_hwnd,
                        "title": target_title,
                    }));
                }
                UserEvent::SysMonitorHotkey => {
                    if interstellar_locked {
                        return;
                    }
                    if last_sysmon_hk_at.elapsed() < Duration::from_millis(240) {
                        return;
                    }
                    last_sysmon_hk_at = Instant::now();
                    let deck_fg = is_deck_raised && !is_pinned_to_bottom() && is_exact_window_foreground(hwnd);
                    if sysmon_open && deck_fg {
                        sysmon_open = false;
                        eval_home(&home_wv, &json!({
                            "type": "toggle_sysmon_cockpit",
                            "open": false,
                        }));
                        if sysmon_opened_over_external {
                            sysmon_opened_over_external = false;
                            if let Some((StageTarget::BuiltinBrowser(wid), _)) = stage_memory.resolve_live_target(
                                |id| browser_wins.iter().any(|b| b.win_id == id),
                                is_window_alive,
                            ) {
                                if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                    win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                    hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                    let _ = show_app_window_fullscreen(bw.hwnd, true);
                                    bw.window.set_focus();
                                    let _ = bw.webview.focus();
                                    return;
                                }
                            }
                            hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, true);
                        }
                    } else {
                        sysmon_opened_over_external = !deck_fg;
                        if !deck_fg {
                            if let Some(st) = capture_current_stage_target(hwnd, &browser_wins, is_deck_raised) {
                                stage_memory.record(st, &cfg.settings.active_desktop_id);
                            }
                        }
                        overview_open = false;
                        sysmon_open = true;
                        show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                        eval_home(&home_wv, &json!({
                            "type": "toggle_sysmon_cockpit",
                            "open": true,
                        }));
                        let p_sm = proxy.clone();
                        let ic = icons_dir.clone();
                        thread::spawn(move || {
                            let (hw, procs, trays) = capture_system_monitor_snapshot(&ic);
                            let mixer = get_audio_mixer_snapshot(&ic);
                            let _ = p_sm.send_event(UserEvent::SendToHome(json!({
                                "type": "sysmon_snapshot",
                                "hardware": hw,
                                "processes": procs,
                                "tray_residents": trays,
                                "mixer": mixer,
                            })));
                        });
                    }
                }
                UserEvent::ScreenshotHotkey => {
                    if interstellar_locked {
                        return;
                    }
                    if last_screenshot_hk_at.elapsed() < Duration::from_millis(260) {
                        return;
                    }
                    last_screenshot_hk_at = Instant::now();
                    if long_shot_active.load(Ordering::Relaxed) {
                        long_shot_stop.store(true, Ordering::Relaxed);
                        return;
                    }
                    if screenshot_active {
                        screenshot_active = false;
                        set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open);
                        hide_overlay_window(screenshot_hwnd);
                        let _ = screenshot_wv.set_visible(false);
                        let (had_orb, had_hud, had_sc) = screenshot_hid_overlays;
                        if had_orb && cfg.settings.orb_enabled {
                            let (_, _, sw, sh) = show_cyberus_orb_in_corner(orb_hwnd, &cfg.settings.orb_corner, cfg.settings.orb_offset_x, cfg.settings.orb_offset_y);
                            let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                            let _ = orb_wv.set_visible(true);
                        }
                        if had_hud && cfg.settings.top_hud_enabled {
                            let (hw, hh) = show_top_hud_overlay_top_right(top_hud_hwnd, cfg.settings.hud_offset_x, cfg.settings.hud_offset_y);
                            let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                            let _ = top_hud_wv.set_visible(true);
                        }
                        if had_sc && side_cards_enabled_in_cfg(&cfg) && !side_cards_in_game_hidden {
                            let (scw, sch) = show_side_cards_overlay_right_edge(side_cards_hwnd);
                            let _ = side_cards_wv.set_bounds(full_rect(scw.max(220) as u32, sch.max(280) as u32));
                            let _ = side_cards_wv.set_visible(true);
                            side_cards_visible = true;
                        }
                        return;
                    }

                    let had_orb = cfg.settings.orb_enabled;
                    let had_hud = top_hud_visible;
                    let had_sc = side_cards_visible;
                    screenshot_hid_overlays = (had_orb, had_hud, had_sc);
                    if had_orb { hide_overlay_window(orb_hwnd); }
                    if had_hud { hide_overlay_window(top_hud_hwnd); }
                    if had_sc {
                        hide_overlay_window(side_cards_hwnd);
                        side_cards_visible = false;
                    }

                    let mon = cursor_monitor_rect();
                    screenshot_mon_rect = mon;
                    let mut exclude = vec![
                        screenshot_hwnd.0 as isize,
                        orb_hwnd.0 as isize,
                        top_hud_hwnd.0 as isize,
                        side_cards_hwnd.0 as isize,
                        voice_ov_hwnd.0 as isize,
                    ];
                    if is_pinned_to_bottom() {
                        exclude.push(hwnd.0 as isize);
                    }
                    match capture_monitor_for_studio(mon, &data_dir, &exclude) {
                        Ok(cap) => {
                            let ts = now_secs();
                            let encoded_path: String = url::form_urlencoded::byte_serialize(
                                cap.png_path.to_string_lossy().as_bytes(),
                            )
                            .collect();
                            let image_url = format!(
                                "http://127.0.0.1:{}/media?token={}&path={}&t={}",
                                media_server.port, media_server.token, encoded_path, ts
                            );
                            let init_payload = json!({
                                "image_url": image_url,
                                "mon_w": cap.mon_w,
                                "mon_h": cap.mon_h,
                                "snap_rects": cap.snap_rects,
                            });
                            let _ = screenshot_wv.set_bounds(full_rect(cap.mon_w.max(320) as u32, cap.mon_h.max(240) as u32));
                            show_screenshot_overlay_fullscreen(screenshot_hwnd, cap.mon_x, cap.mon_y, cap.mon_w, cap.mon_h);
                            screenshot_win.set_visible(true);
                            let _ = screenshot_wv.set_visible(true);
                            show_screenshot_overlay_fullscreen(screenshot_hwnd, cap.mon_x, cap.mon_y, cap.mon_w, cap.mon_h);
                            let js = format!("window.__initStudio && window.__initStudio({});", init_payload);
                            let _ = screenshot_wv.evaluate_script(&js);
                            screenshot_win.set_focus();
                            let _ = screenshot_wv.focus();
                            screenshot_active = true;
                            set_raw_escape_enabled(true);
                        }
                        Err(e) => {
                            if had_orb {
                                let (_, _, sw, sh) = show_cyberus_orb_in_corner(orb_hwnd, &cfg.settings.orb_corner, cfg.settings.orb_offset_x, cfg.settings.orb_offset_y);
                                let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                            }
                            if had_hud {
                                let (hw, hh) = show_top_hud_overlay_top_right(top_hud_hwnd, cfg.settings.hud_offset_x, cfg.settings.hud_offset_y);
                                let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                            }
                            if had_sc {
                                let (scw, sch) = show_side_cards_overlay_right_edge(side_cards_hwnd);
                                let _ = side_cards_wv.set_bounds(full_rect(scw.max(220) as u32, sch.max(280) as u32));
                                side_cards_visible = true;
                            }
                            send_toast(&home_wv, &format!("截图启动失败: {}", e));
                        }
                    }
                }
                UserEvent::ScreenshotStudioIpc(raw) => {
                    let restore_overlays = |had: (bool, bool, bool), cfg_ref: &AppConfig, sc_hidden: bool, sc_vis: &mut bool| {
                        if had.0 && cfg_ref.settings.orb_enabled {
                            let (_, _, sw, sh) = show_cyberus_orb_in_corner(orb_hwnd, &cfg_ref.settings.orb_corner, cfg_ref.settings.orb_offset_x, cfg_ref.settings.orb_offset_y);
                            let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                            let _ = orb_wv.set_visible(true);
                        }
                        if had.1 && cfg_ref.settings.top_hud_enabled {
                            let (hw, hh) = show_top_hud_overlay_top_right(top_hud_hwnd, cfg_ref.settings.hud_offset_x, cfg_ref.settings.hud_offset_y);
                            let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                            let _ = top_hud_wv.set_visible(true);
                        }
                        if had.2 && side_cards_enabled_in_cfg(cfg_ref) && !sc_hidden {
                            let (scw, sch) = show_side_cards_overlay_right_edge(side_cards_hwnd);
                            let _ = side_cards_wv.set_bounds(full_rect(scw.max(220) as u32, sch.max(280) as u32));
                            let _ = side_cards_wv.set_visible(true);
                            *sc_vis = true;
                        }
                    };
                    if let Ok(msg) = serde_json::from_str::<Value>(&raw) {
                        match msg.get("type").and_then(|v| v.as_str()).unwrap_or("") {
                            "studio_cancel" => {
                                screenshot_active = false;
                                set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open);
                                hide_overlay_window(screenshot_hwnd);
                                let _ = screenshot_wv.set_visible(false);
                                restore_overlays(screenshot_hid_overlays, &cfg, side_cards_in_game_hidden, &mut side_cards_visible);
                            }
                            "studio_copy_color" => {
                                if let Some(hex) = msg.get("hex").and_then(|v| v.as_str()) {
                                    copy_text_to_clipboard(hex);
                                }
                            }
                            "studio_commit" => {
                                screenshot_active = false;
                                set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open);
                                hide_overlay_window(screenshot_hwnd);
                                let _ = screenshot_wv.set_visible(false);
                                restore_overlays(screenshot_hid_overlays, &cfg, side_cards_in_game_hidden, &mut side_cards_visible);

                                let action = msg.get("action").and_then(|v| v.as_str()).unwrap_or("copy");
                                let data_url = msg.get("data_url").and_then(|v| v.as_str()).unwrap_or("");
                                let rx = msg.get("rect").and_then(|r| r.get("x")).and_then(|v| v.as_i64()).unwrap_or(100) as i32;
                                let ry = msg.get("rect").and_then(|r| r.get("y")).and_then(|v| v.as_i64()).unwrap_or(100) as i32;
                                let rw = msg.get("rect").and_then(|r| r.get("w")).and_then(|v| v.as_i64()).unwrap_or(320) as i32;
                                let rh = msg.get("rect").and_then(|r| r.get("h")).and_then(|v| v.as_i64()).unwrap_or(240) as i32;
                                if let Ok((_, png_bytes)) = decode_base64_data_url(data_url) {
                                    let _ = copy_png_bytes_to_clipboard(&png_bytes);
                                    match action {
                                        "copy" => {
                                            let note = format!("📋 截图已复制到剪贴板 ({}×{})", rw, rh);
                                            send_toast(&home_wv, &note);
                                            if top_hud_visible && cfg.settings.top_hud_enabled {
                                                eval_top_hud(&top_hud_wv, &json!({ "type": "hud_danmaku", "speaker": "截图", "text": note, "tone_style": "" }));
                                            }
                                        }
                                        "save" => {
                                            match save_png_bytes_to_pictures(&png_bytes, "shot") {
                                                Ok(p) => {
                                                    let note = format!("💾 截图已保存并复制：{}", p.file_name().and_then(|s| s.to_str()).unwrap_or("shot.png"));
                                                    send_toast(&home_wv, &note);
                                                    if top_hud_visible && cfg.settings.top_hud_enabled {
                                                        eval_top_hud(&top_hud_wv, &json!({ "type": "hud_danmaku", "speaker": "截图", "text": note, "tone_style": "" }));
                                                    }
                                                }
                                                Err(e) => send_toast(&home_wv, &e),
                                            }
                                        }
                                        "pin" => {
                                            let pid = next_pin_id;
                                            next_pin_id += 1;
                                            let pin_file = data_dir.join("assets").join("screenshots").join(format!("pin_{}.png", pid));
                                            if let Some(parent) = pin_file.parent() {
                                                let _ = std::fs::create_dir_all(parent);
                                            }
                                            if std::fs::write(&pin_file, &png_bytes).is_ok() {
                                                let (mon_x, mon_y, _, _) = screenshot_mon_rect;
                                                let pw_w = (rw + 8).clamp(110, 1800);
                                                let pw_h = (rh + 8).clamp(80, 1200);
                                                if let Ok(pwin) = WindowBuilder::new()
                                                    .with_title("")
                                                    .with_decorations(false)
                                                    .with_undecorated_shadow(false)
                                                    .with_transparent(true)
                                                    .with_always_on_top(true)
                                                    .with_resizable(false)
                                                    .with_visible(false)
                                                    .build(elwt)
                                                {
                                                    let phwnd = HWND(pwin.hwnd() as *mut _);
                                                    let pin_url = format!("http://127.0.0.1:{}/ui/pin_window.html", media_server.port);
                                                    let p_pin = proxy.clone();
                                                    let enc_p: String = url::form_urlencoded::byte_serialize(
                                                        pin_file.to_string_lossy().as_bytes(),
                                                    )
                                                    .collect();
                                                    let img_url = format!(
                                                        "http://127.0.0.1:{}/media?token={}&path={}&t={}",
                                                        media_server.port, media_server.token, enc_p, now_secs()
                                                    );
                                                    let init_js = format!(
                                                        "window.addEventListener('DOMContentLoaded',()=>{{window.__setPinImage&&window.__setPinImage({});}});",
                                                        serde_json::to_string(&img_url).unwrap_or_else(|_| "\"\"".into())
                                                    );
                                                    if let Ok(pwv) = WebViewBuilder::with_web_context(&mut home_ctx)
                                                        .with_url(&pin_url)
                                                        .with_transparent(true)
                                                        .with_background_color((0, 0, 0, 0))
                                                        .with_bounds(full_rect(pw_w as u32, pw_h as u32))
                                                        .with_initialization_script(&init_js)
                                                        .with_ipc_handler(move |req| {
                                                            let _ = p_pin.send_event(UserEvent::PinWindowIpc(pid, req.body().to_string()));
                                                        })
                                                        .build_as_child(&pwin)
                                                    {
                                                        show_pin_window_at(phwnd, mon_x + rx - 4, mon_y + ry - 4, pw_w, pw_h);
                                                        pin_wins.push(PinWin {
                                                            pin_id: pid,
                                                            window: pwin,
                                                            hwnd: phwnd,
                                                            webview: pwv,
                                                            png_bytes,
                                                            orig_w: pw_w,
                                                            orig_h: pw_h,
                                                        });
                                                        if top_hud_visible && cfg.settings.top_hud_enabled {
                                                            eval_top_hud(&top_hud_wv, &json!({ "type": "hud_danmaku", "speaker": "贴图", "text": "📌 已置顶贴图（拖动移动 · 滚轮缩放 · 双击/右键关闭）", "tone_style": "" }));
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        "ask_cyberus" => {
                                            let saved = save_png_bytes_to_pictures(&png_bytes, "cyberus").ok();
                                            let path_txt = saved
                                                .as_ref()
                                                .map(|p| p.to_string_lossy().to_string())
                                                .unwrap_or_default();
                                            show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                            eval_home(&home_wv, &json!({
                                                "type": "open_copilot_with_screenshot",
                                                "path": path_txt,
                                                "width": rw,
                                                "height": rh,
                                            }));
                                            send_toast(&home_wv, "✨ 截图已复制并送入赛博斯中控（可直接 Ctrl+V 粘贴或输入提问）");
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            "studio_start_long_shot" => {
                                screenshot_active = false;
                                hide_overlay_window(screenshot_hwnd);
                                let _ = screenshot_wv.set_visible(false);
                                restore_overlays(screenshot_hid_overlays, &cfg, side_cards_in_game_hidden, &mut side_cards_visible);

                                let rx = msg.get("rect").and_then(|r| r.get("x")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                                let ry = msg.get("rect").and_then(|r| r.get("y")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                                let rw = msg.get("rect").and_then(|r| r.get("w")).and_then(|v| v.as_i64()).unwrap_or(400) as i32;
                                let rh = msg.get("rect").and_then(|r| r.get("h")).and_then(|v| v.as_i64()).unwrap_or(400) as i32;
                                let (mon_x, mon_y, _, _) = screenshot_mon_rect;
                                let abs_x = mon_x + rx;
                                let abs_y = mon_y + ry;

                                long_shot_active.store(true, Ordering::Relaxed);
                                long_shot_stop.store(false, Ordering::Relaxed);
                                long_shot_cancel.store(false, Ordering::Relaxed);
                                long_shot_manual.store(false, Ordering::Relaxed);
                                long_shot_pin_on_finish.store(false, Ordering::Relaxed);
                                set_raw_escape_enabled(true);

                                let (lhw, lhh) = show_longshot_hud_near_rect(longshot_hud_hwnd, abs_x, abs_y, rw, rh);
                                let _ = longshot_hud_wv.set_bounds(full_rect(lhw.max(300) as u32, lhh.max(52) as u32));
                                let _ = longshot_hud_wv.set_visible(true);
                                let _ = longshot_hud_wv.evaluate_script(&format!(
                                    "window.__updateLongShotHud && window.__updateLongShotHud({{\"frames\":1,\"height\":{},\"manual\":false}});",
                                    rh
                                ));

                                let p_ls = proxy.clone();
                                let stop_flag = Arc::clone(&long_shot_stop);
                                let cancel_flag = Arc::clone(&long_shot_cancel);
                                let manual_flag = Arc::clone(&long_shot_manual);
                                let pin_flag = Arc::clone(&long_shot_pin_on_finish);
                                let active_flag = Arc::clone(&long_shot_active);
                                thread::spawn(move || {
                                    thread::sleep(Duration::from_millis(180));
                                    let res = (|| -> Result<Option<(PathBuf, Vec<u8>, u32, u32, bool)>, String> {
                                        let w = rw.max(40) as usize;
                                        let h = rh.max(40) as usize;
                                        let first = capture_region_rgba(abs_x, abs_y, rw, rh)?;
                                        let mut canvas = first.clone();
                                        let mut canvas_h = h;
                                        let mut prev = first;
                                        let mut frames = 1usize;
                                        let mut stale = 0u8;
                                        let cx = abs_x + rw / 2;
                                        let cy = abs_y + rh / 2;
                                        for _ in 0..240 {
                                            if stop_flag.load(Ordering::Relaxed) || cancel_flag.load(Ordering::Relaxed) {
                                                break;
                                            }
                                            let is_manual = manual_flag.load(Ordering::Relaxed);
                                            if !is_manual {
                                                send_wheel_down_at(cx, cy, 3);
                                                thread::sleep(Duration::from_millis(250));
                                            } else {
                                                thread::sleep(Duration::from_millis(150));
                                            }
                                            if stop_flag.load(Ordering::Relaxed) || cancel_flag.load(Ordering::Relaxed) {
                                                break;
                                            }
                                            let next = capture_region_rgba(abs_x, abs_y, rw, rh)?;
                                            match stitch_next_scroll_frame(&mut canvas, &mut canvas_h, &prev, &next, w, h, 24000) {
                                                StitchOutcome::Appended { total_height, .. } => {
                                                    frames += 1;
                                                    stale = 0;
                                                    prev = next;
                                                    let _ = p_ls.send_event(UserEvent::LongShotProgress(frames, total_height));
                                                }
                                                StitchOutcome::NoChange => {
                                                    if !is_manual {
                                                        stale += 1;
                                                        prev = next;
                                                        if stale >= 3 {
                                                            break;
                                                        }
                                                    }
                                                }
                                                StitchOutcome::MaxHeightReached => break,
                                            }
                                        }
                                        if cancel_flag.load(Ordering::Relaxed) {
                                            return Ok(None);
                                        }
                                        let png_bytes = encode_rgba_to_png_bytes(w as u32, canvas_h as u32, &canvas)?;
                                        let _ = copy_rgba_to_clipboard(w as u32, canvas_h as u32, &canvas);
                                        let path = save_png_bytes_to_pictures(&png_bytes, "longshot")?;
                                        Ok(Some((path, png_bytes, w as u32, canvas_h as u32, pin_flag.load(Ordering::Relaxed))))
                                    })();
                                    active_flag.store(false, Ordering::Relaxed);
                                    let _ = p_ls.send_event(UserEvent::LongShotFinished(res));
                                });
                            }
                            _ => {}
                        }
                    }
                }
                UserEvent::PinWindowIpc(pid, raw) => {
                    if let Ok(msg) = serde_json::from_str::<Value>(&raw) {
                        match msg.get("type").and_then(|v| v.as_str()).unwrap_or("") {
                            "pin_drag" => {
                                if let Some(pw) = pin_wins.iter().find(|p| p.pin_id == pid) {
                                    let _ = pw.window.drag_window();
                                }
                            }
                            "pin_scale" => {
                                let sc = msg.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.35, 3.0);
                                if let Some(pw) = pin_wins.iter().find(|p| p.pin_id == pid) {
                                    let nw = ((pw.orig_w as f64) * sc).round() as i32;
                                    let nh = ((pw.orig_h as f64) * sc).round() as i32;
                                    let (fw, fh) = resize_pin_window_centered(pw.hwnd, nw, nh);
                                    let _ = pw.webview.set_bounds(full_rect(fw as u32, fh as u32));
                                }
                            }
                            "pin_copy" => {
                                if let Some(pw) = pin_wins.iter().find(|p| p.pin_id == pid) {
                                    let _ = copy_png_bytes_to_clipboard(&pw.png_bytes);
                                    send_toast(&home_wv, "📋 贴图已复制到剪贴板");
                                }
                            }
                            "pin_save" => {
                                if let Some(pw) = pin_wins.iter().find(|p| p.pin_id == pid) {
                                    match save_png_bytes_to_pictures(&pw.png_bytes, "pin") {
                                        Ok(p) => send_toast(&home_wv, &format!("💾 贴图已保存：{}", p.file_name().and_then(|s| s.to_str()).unwrap_or("pin.png"))),
                                        Err(e) => send_toast(&home_wv, &e),
                                    }
                                }
                            }
                            "pin_close" => {
                                pin_wins.retain(|p| p.pin_id != pid);
                            }
                            _ => {}
                        }
                    }
                }
                UserEvent::LongShotHudIpc(raw) => {
                    if let Ok(msg) = serde_json::from_str::<Value>(&raw) {
                        match msg.get("type").and_then(|v| v.as_str()).unwrap_or("") {
                            "ls_toggle_manual" => {
                                let m = msg.get("manual").and_then(|v| v.as_bool()).unwrap_or(false);
                                long_shot_manual.store(m, Ordering::Relaxed);
                            }
                            "ls_finish" => {
                                let pin = msg.get("pin").and_then(|v| v.as_bool()).unwrap_or(false);
                                long_shot_pin_on_finish.store(pin, Ordering::Relaxed);
                                long_shot_stop.store(true, Ordering::Relaxed);
                            }
                            "ls_cancel" => {
                                long_shot_cancel.store(true, Ordering::Relaxed);
                                long_shot_stop.store(true, Ordering::Relaxed);
                            }
                            _ => {}
                        }
                    }
                }
                UserEvent::LongShotProgress(frames, total_h) => {
                    let is_m = long_shot_manual.load(Ordering::Relaxed);
                    let _ = longshot_hud_wv.evaluate_script(&format!(
                        "window.__updateLongShotHud && window.__updateLongShotHud({{\"frames\":{},\"height\":{},\"manual\":{}}});",
                        frames, total_h, is_m
                    ));
                }
                UserEvent::LongShotFinished(res) => {
                    hide_overlay_window(longshot_hud_hwnd);
                    let _ = longshot_hud_wv.set_visible(false);
                    set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open || screenshot_active || clipboard_open);
                    match res {
                        Ok(None) => {
                            send_toast(&home_wv, "已取消长截图");
                        }
                        Ok(Some((path, png_bytes, w, h, want_pin))) => {
                            let note = format!(
                                "✅ 长截图完成 ({}×{})，已复制并保存：{}",
                                w,
                                h,
                                path.file_name().and_then(|s| s.to_str()).unwrap_or("longshot.png")
                            );
                            send_toast(&home_wv, &note);
                            if top_hud_visible && cfg.settings.top_hud_enabled {
                                eval_top_hud(&top_hud_wv, &json!({
                                    "type": "hud_danmaku",
                                    "speaker": "长截图完成",
                                    "text": note,
                                    "tone_style": "",
                                }));
                            }
                            if want_pin {
                                let pid = next_pin_id;
                                next_pin_id += 1;
                                let pin_file = data_dir.join("assets").join("screenshots").join(format!("pin_{}.png", pid));
                                if std::fs::write(&pin_file, &png_bytes).is_ok() {
                                    let (mx, my, mw, mh) = cursor_monitor_rect();
                                    let max_h = (mh as f64 * 0.72).min(960.0);
                                    let scale = (max_h / (h.max(1) as f64)).min(1.0);
                                    let pw_w = (((w as f64) * scale).round() as i32 + 8).clamp(180, 1200);
                                    let pw_h = (((h as f64) * scale).round() as i32 + 8).clamp(180, 960);
                                    if let Ok(pwin) = WindowBuilder::new()
                                        .with_title("")
                                        .with_decorations(false)
                                        .with_undecorated_shadow(false)
                                        .with_transparent(true)
                                        .with_always_on_top(true)
                                        .with_resizable(false)
                                        .with_visible(false)
                                        .build(elwt)
                                    {
                                        let phwnd = HWND(pwin.hwnd() as *mut _);
                                        let pin_url = format!("http://127.0.0.1:{}/ui/pin_window.html", media_server.port);
                                        let p_pin = proxy.clone();
                                        let enc_p: String = url::form_urlencoded::byte_serialize(
                                            pin_file.to_string_lossy().as_bytes(),
                                        )
                                        .collect();
                                        let img_url = format!(
                                            "http://127.0.0.1:{}/media?token={}&path={}&t={}",
                                            media_server.port, media_server.token, enc_p, now_secs()
                                        );
                                        let init_js = format!(
                                            "window.addEventListener('DOMContentLoaded',()=>{{window.__setPinImage&&window.__setPinImage({});}});",
                                            serde_json::to_string(&img_url).unwrap_or_else(|_| "\"\"".into())
                                        );
                                        if let Ok(pwv) = WebViewBuilder::with_web_context(&mut home_ctx)
                                            .with_url(&pin_url)
                                            .with_transparent(true)
                                            .with_background_color((0, 0, 0, 0))
                                            .with_bounds(full_rect(pw_w as u32, pw_h as u32))
                                            .with_initialization_script(&init_js)
                                            .with_ipc_handler(move |req| {
                                                let _ = p_pin.send_event(UserEvent::PinWindowIpc(pid, req.body().to_string()));
                                            })
                                            .build_as_child(&pwin)
                                        {
                                            show_pin_window_at(phwnd, mx + (mw - pw_w) / 2, my + (mh - pw_h) / 2, pw_w, pw_h);
                                            pin_wins.push(PinWin {
                                                pin_id: pid,
                                                window: pwin,
                                                hwnd: phwnd,
                                                webview: pwv,
                                                png_bytes,
                                                orig_w: pw_w,
                                                orig_h: pw_h,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            send_toast(&home_wv, &format!("长截图失败: {}", e));
                        }
                    }
                }
                UserEvent::ClipboardHotkey => {
                    if interstellar_locked {
                        return;
                    }
                    if last_clipboard_hk_at.elapsed() < Duration::from_millis(220) {
                        return;
                    }
                    last_clipboard_hk_at = Instant::now();
                    suppress_win_search_ms(950);
                    if clipboard_open {
                        clipboard_open = false;
                        set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open || screenshot_active || long_shot_active.load(Ordering::Relaxed));
                        hide_overlay_window(clipboard_hwnd);
                        let _ = clipboard_wv.set_visible(false);
                        if let Some(prev) = clipboard_prev_stage.take() {
                            match prev {
                                StageTarget::BuiltinBrowser(wid) => {
                                    if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                        let _ = show_app_window_fullscreen(bw.hwnd, true);
                                        let _ = bw.webview.focus();
                                    }
                                }
                                StageTarget::ExternalWindow(h) => {
                                    restore_and_focus_window(HWND(h as *mut _));
                                }
                            }
                        }
                        return;
                    }
                    clipboard_prev_stage = capture_current_stage_target(hwnd, &browser_wins, is_deck_raised);
                    let items_snap = clip_history
                        .lock()
                        .map(|g| g.items.clone())
                        .unwrap_or_default();
                    let payload = json!({
                        "items": items_snap,
                        "stickers": list_clipboard_stickers(&data_dir),
                        "media_base": format!("http://127.0.0.1:{}", media_server.port),
                        "media_token": media_server.token,
                        "pinned_window": cfg.settings.clipboard_pinned,
                        "reset": true,
                    });
                    let saved_pos = if cfg.settings.clipboard_pinned {
                        cfg.settings.clipboard_pos_x.zip(cfg.settings.clipboard_pos_y)
                    } else {
                        None
                    };
                    let (cw, ch) = show_clipboard_overlay_at(clipboard_hwnd, saved_pos);
                    let _ = clipboard_wv.set_bounds(full_rect(cw.max(360) as u32, ch.max(420) as u32));
                    clipboard_win.set_visible(true);
                    let _ = clipboard_wv.set_visible(true);
                    let js = format!("window.__setClipboardData && window.__setClipboardData({});", payload);
                    let _ = clipboard_wv.evaluate_script(&js);
                    clipboard_win.set_focus();
                    let _ = clipboard_wv.focus();
                    clipboard_open = true;
                    clipboard_opened_at = Instant::now();
                    set_raw_escape_enabled(
                        !cfg.settings.clipboard_pinned
                            || voice_overlay_open
                            || voice_overlay_preview_open
                            || screenshot_active
                            || long_shot_active.load(Ordering::Relaxed),
                    );
                }
                UserEvent::ClipboardHistoryUpdated => {
                    if clipboard_open {
                        let items_snap = clip_history
                            .lock()
                            .map(|g| g.items.clone())
                            .unwrap_or_default();
                        let payload = json!({
                            "items": items_snap,
                            "stickers": list_clipboard_stickers(&data_dir),
                            "media_base": format!("http://127.0.0.1:{}", media_server.port),
                            "media_token": media_server.token,
                            "pinned_window": cfg.settings.clipboard_pinned,
                            "reset": false,
                        });
                        let js = format!("window.__setClipboardData && window.__setClipboardData({});", payload);
                        let _ = clipboard_wv.evaluate_script(&js);
                    }
                }
                UserEvent::ClipboardStickerImported(picked_opt) => {
                    if let Some(src) = picked_opt {
                        let src_path = Path::new(&src);
                        if src_path.is_file() {
                            let st_dir = data_dir.join("assets").join("stickers");
                            let _ = std::fs::create_dir_all(&st_dir);
                            let ext = src_path
                                .extension()
                                .and_then(|s| s.to_str())
                                .unwrap_or("png")
                                .to_ascii_lowercase();
                            let dst = st_dir.join(format!("sticker_{}.{}", now_secs(), ext));
                            let _ = std::fs::copy(src_path, &dst);
                        }
                    }
                    let items_snap = clip_history.lock().map(|g| g.items.clone()).unwrap_or_default();
                    let payload = json!({
                        "items": items_snap,
                        "stickers": list_clipboard_stickers(&data_dir),
                        "media_base": format!("http://127.0.0.1:{}", media_server.port),
                        "media_token": media_server.token,
                        "pinned_window": cfg.settings.clipboard_pinned,
                        "reset": false,
                    });
                    let saved_pos = if cfg.settings.clipboard_pinned {
                        cfg.settings.clipboard_pos_x.zip(cfg.settings.clipboard_pos_y)
                    } else {
                        None
                    };
                    let (cw, ch) = show_clipboard_overlay_at(clipboard_hwnd, saved_pos);
                    let _ = clipboard_wv.set_bounds(full_rect(cw.max(360) as u32, ch.max(420) as u32));
                    clipboard_win.set_visible(true);
                    let _ = clipboard_wv.set_visible(true);
                    let js = format!("window.__setClipboardData && window.__setClipboardData({});", payload);
                    let _ = clipboard_wv.evaluate_script(&js);
                    clipboard_win.set_focus();
                    let _ = clipboard_wv.focus();
                    clipboard_open = true;
                }
                UserEvent::ClipboardStudioIpc(raw) => {
                    if let Ok(msg) = serde_json::from_str::<Value>(&raw) {
                        let push_cb_ui = |ch_ref: &Arc<std::sync::Mutex<ClipboardHistory>>, pinned_now: bool| {
                            let items_snap = ch_ref.lock().map(|g| g.items.clone()).unwrap_or_default();
                            let payload = json!({
                                "items": items_snap,
                                "stickers": list_clipboard_stickers(&data_dir),
                                "media_base": format!("http://127.0.0.1:{}", media_server.port),
                                "media_token": media_server.token,
                                "pinned_window": pinned_now,
                                "reset": false,
                            });
                            let js = format!("window.__setClipboardData && window.__setClipboardData({});", payload);
                            let _ = clipboard_wv.evaluate_script(&js);
                        };
                        let focus_paste_target = |prev_stage: &mut Option<StageTarget>,
                                                  browser_wins_ref: &[BrowserWin],
                                                  pinned_now: bool| {
                            let target = if pinned_now {
                                let ext = last_external_fg_shared.load(Ordering::Relaxed);
                                if ext != 0
                                    && ext != clipboard_hwnd.0 as isize
                                    && ext != hwnd.0 as isize
                                    && is_window_alive(ext)
                                {
                                    Some(StageTarget::ExternalWindow(ext))
                                } else {
                                    prev_stage.clone()
                                }
                            } else {
                                prev_stage.take()
                            };
                            if let Some(prev) = target {
                                match prev {
                                    StageTarget::BuiltinBrowser(wid) => {
                                        if let Some(bw) = browser_wins_ref.iter().find(|b| b.win_id == wid) {
                                            let _ = show_app_window_fullscreen(bw.hwnd, true);
                                            bw.window.set_focus();
                                            let _ = bw.webview.focus();
                                        }
                                    }
                                    StageTarget::ExternalWindow(h) => {
                                        restore_and_focus_window(HWND(h as *mut _));
                                    }
                                }
                            }
                        };
                        match msg.get("type").and_then(|v| v.as_str()).unwrap_or("") {
                            "cb_drag_window" => {
                                clipboard_opened_at = Instant::now();
                                let _ = clipboard_win.drag_window();
                                clipboard_opened_at = Instant::now();
                                if let Some((cx, cy)) = get_window_top_left(clipboard_hwnd) {
                                    cfg.settings.clipboard_pos_x = Some(cx);
                                    cfg.settings.clipboard_pos_y = Some(cy);
                                    if cfg.settings.clipboard_pinned {
                                        save_config_async(&config_path, &cfg);
                                    }
                                }
                            }
                            "cb_toggle_pin_window" => {
                                cfg.settings.clipboard_pinned = !cfg.settings.clipboard_pinned;
                                if cfg.settings.clipboard_pinned {
                                    if let Some((cx, cy)) = get_window_top_left(clipboard_hwnd) {
                                        cfg.settings.clipboard_pos_x = Some(cx);
                                        cfg.settings.clipboard_pos_y = Some(cy);
                                    }
                                }
                                save_config_async(&config_path, &cfg);
                                set_raw_escape_enabled(
                                    voice_overlay_open
                                        || voice_overlay_preview_open
                                        || screenshot_active
                                        || long_shot_active.load(Ordering::Relaxed)
                                        || (clipboard_open && !cfg.settings.clipboard_pinned),
                                );
                                let _ = clipboard_wv.evaluate_script(&format!(
                                    "window.__setClipboardPinned && window.__setClipboardPinned({});",
                                    if cfg.settings.clipboard_pinned { "true" } else { "false" }
                                ));
                            }
                            "cb_close" => {
                                if cfg.settings.clipboard_pinned {
                                    if let Some((cx, cy)) = get_window_top_left(clipboard_hwnd) {
                                        cfg.settings.clipboard_pos_x = Some(cx);
                                        cfg.settings.clipboard_pos_y = Some(cy);
                                        save_config_async(&config_path, &cfg);
                                    }
                                }
                                clipboard_open = false;
                                set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open || screenshot_active || long_shot_active.load(Ordering::Relaxed));
                                hide_overlay_window(clipboard_hwnd);
                                let _ = clipboard_wv.set_visible(false);
                                if let Some(prev) = clipboard_prev_stage.take() {
                                    match prev {
                                        StageTarget::BuiltinBrowser(wid) => {
                                            if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                                let _ = show_app_window_fullscreen(bw.hwnd, true);
                                                let _ = bw.webview.focus();
                                            }
                                        }
                                        StageTarget::ExternalWindow(h) => {
                                            restore_and_focus_window(HWND(h as *mut _));
                                        }
                                    }
                                }
                            }
                            "cb_pin" => {
                                if let Some(id) = msg.get("id").and_then(|v| v.as_u64()) {
                                    if let Ok(mut g) = clip_history.lock() {
                                        if g.toggle_pin(id) {
                                            g.save(&clip_history_path);
                                        }
                                    }
                                    push_cb_ui(&clip_history, cfg.settings.clipboard_pinned);
                                }
                            }
                            "cb_delete" => {
                                if let Some(id) = msg.get("id").and_then(|v| v.as_u64()) {
                                    if let Ok(mut g) = clip_history.lock() {
                                        if g.delete_item(id) {
                                            g.save(&clip_history_path);
                                        }
                                    }
                                    push_cb_ui(&clip_history, cfg.settings.clipboard_pinned);
                                }
                            }
                            "cb_clear" => {
                                if let Ok(mut g) = clip_history.lock() {
                                    g.clear_unpinned();
                                    g.save(&clip_history_path);
                                }
                                push_cb_ui(&clip_history, cfg.settings.clipboard_pinned);
                            }
                            "cb_paste_text" => {
                                if let Some(txt) = msg.get("text").and_then(|v| v.as_str()) {
                                    let pinned_now = cfg.settings.clipboard_pinned;
                                    if msg.get("record_history").and_then(|v| v.as_bool()).unwrap_or(false) {
                                        if let Ok(mut g) = clip_history.lock() {
                                            if g.push_text(txt.to_string()) {
                                                g.save(&clip_history_path);
                                            }
                                        }
                                    }
                                    if !pinned_now {
                                        clipboard_open = false;
                                        set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open || screenshot_active || long_shot_active.load(Ordering::Relaxed));
                                        hide_overlay_window(clipboard_hwnd);
                                        let _ = clipboard_wv.set_visible(false);
                                    } else {
                                        push_cb_ui(&clip_history, true);
                                    }
                                    clip_suppress_seq.store(true, Ordering::Relaxed);
                                    copy_text_to_clipboard(txt);
                                    focus_paste_target(&mut clipboard_prev_stage, &browser_wins, pinned_now);
                                    thread::spawn(|| {
                                        thread::sleep(Duration::from_millis(85));
                                        send_ctrl_v_paste();
                                    });
                                }
                            }
                            "cb_copy_text" => {
                                if let Some(txt) = msg.get("text").and_then(|v| v.as_str()) {
                                    let pinned_now = cfg.settings.clipboard_pinned;
                                    if msg.get("record_history").and_then(|v| v.as_bool()).unwrap_or(false) {
                                        if let Ok(mut g) = clip_history.lock() {
                                            if g.push_text(txt.to_string()) {
                                                g.save(&clip_history_path);
                                            }
                                        }
                                    }
                                    clip_suppress_seq.store(true, Ordering::Relaxed);
                                    copy_text_to_clipboard(txt);
                                    if !pinned_now {
                                        clipboard_open = false;
                                        set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open || screenshot_active || long_shot_active.load(Ordering::Relaxed));
                                        hide_overlay_window(clipboard_hwnd);
                                        let _ = clipboard_wv.set_visible(false);
                                        focus_paste_target(&mut clipboard_prev_stage, &browser_wins, false);
                                    } else {
                                        push_cb_ui(&clip_history, true);
                                    }
                                }
                            }
                            "cb_paste_image_file" => {
                                if let Some(pth) = msg.get("path").and_then(|v| v.as_str()) {
                                    let p_buf = PathBuf::from(pth);
                                    let pinned_now = cfg.settings.clipboard_pinned;
                                    if !pinned_now {
                                        clipboard_open = false;
                                        set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open || screenshot_active || long_shot_active.load(Ordering::Relaxed));
                                        hide_overlay_window(clipboard_hwnd);
                                        let _ = clipboard_wv.set_visible(false);
                                    }
                                    if p_buf.is_file() {
                                        clip_suppress_seq.store(true, Ordering::Relaxed);
                                        if copy_image_file_to_clipboard(&p_buf).is_ok() {
                                            focus_paste_target(&mut clipboard_prev_stage, &browser_wins, pinned_now);
                                            thread::spawn(|| {
                                                thread::sleep(Duration::from_millis(95));
                                                send_ctrl_v_paste();
                                            });
                                        }
                                    }
                                }
                            }
                            "cb_save_sticker_from_clip" => {
                                if let Some(id) = msg.get("id").and_then(|v| v.as_u64()) {
                                    let img_path = clip_history
                                        .lock()
                                        .ok()
                                        .and_then(|g| g.items.iter().find(|i| i.id == id).and_then(|i| i.image_path.clone()));
                                    if let Some(src) = img_path {
                                        let src_p = Path::new(&src);
                                        if src_p.is_file() {
                                            let st_dir = data_dir.join("assets").join("stickers");
                                            let _ = std::fs::create_dir_all(&st_dir);
                                            let ext = src_p.extension().and_then(|s| s.to_str()).unwrap_or("png");
                                            let dst = st_dir.join(format!("sticker_{}_{}.{}", now_secs(), id, ext));
                                            let _ = std::fs::copy(src_p, &dst);
                                        }
                                    }
                                    push_cb_ui(&clip_history, cfg.settings.clipboard_pinned);
                                }
                            }
                            "cb_import_sticker" => {
                                clipboard_open = false;
                                hide_overlay_window(clipboard_hwnd);
                                let _ = clipboard_wv.set_visible(false);
                                let p_imp = proxy.clone();
                                thread::spawn(move || {
                                    let picked = pick_path_dialog("cover");
                                    let _ = p_imp.send_event(UserEvent::ClipboardStickerImported(picked));
                                });
                            }
                            "cb_delete_sticker" => {
                                if let Some(pth) = msg.get("path").and_then(|v| v.as_str()) {
                                    let st_dir = data_dir.join("assets").join("stickers");
                                    let target = PathBuf::from(pth);
                                    if target.starts_with(&st_dir) {
                                        let _ = std::fs::remove_file(&target);
                                    }
                                    push_cb_ui(&clip_history, cfg.settings.clipboard_pinned);
                                }
                            }
                            "cb_copy" => {
                                if let Some(id) = msg.get("id").and_then(|v| v.as_u64()) {
                                    let pinned_now = cfg.settings.clipboard_pinned;
                                    let entry_opt = clip_history
                                        .lock()
                                        .ok()
                                        .and_then(|g| g.items.iter().find(|i| i.id == id).cloned());
                                    if let Some(entry) = entry_opt {
                                        clip_suppress_seq.store(true, Ordering::Relaxed);
                                        let _ = restore_entry_to_clipboard(&entry);
                                    }
                                    if !pinned_now {
                                        clipboard_open = false;
                                        set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open || screenshot_active || long_shot_active.load(Ordering::Relaxed));
                                        hide_overlay_window(clipboard_hwnd);
                                        let _ = clipboard_wv.set_visible(false);
                                        focus_paste_target(&mut clipboard_prev_stage, &browser_wins, false);
                                    }
                                }
                            }
                            "cb_paste" => {
                                if let Some(id) = msg.get("id").and_then(|v| v.as_u64()) {
                                    let pinned_now = cfg.settings.clipboard_pinned;
                                    let entry_opt = clip_history
                                        .lock()
                                        .ok()
                                        .and_then(|g| g.items.iter().find(|i| i.id == id).cloned());
                                    if !pinned_now {
                                        clipboard_open = false;
                                        set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open || screenshot_active || long_shot_active.load(Ordering::Relaxed));
                                        hide_overlay_window(clipboard_hwnd);
                                        let _ = clipboard_wv.set_visible(false);
                                    }
                                    if let Some(entry) = entry_opt {
                                        clip_suppress_seq.store(true, Ordering::Relaxed);
                                        if restore_entry_to_clipboard(&entry).is_ok() {
                                            focus_paste_target(&mut clipboard_prev_stage, &browser_wins, pinned_now);
                                            thread::spawn(move || {
                                                thread::sleep(Duration::from_millis(75));
                                                send_ctrl_v_paste();
                                            });
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                UserEvent::SessionUnlocked => {
                    if cfg.settings.unlock_warp_enabled && !interstellar_locked && !is_fullscreen_game_active() {
                        ensure_desktop_backdrop_visible(hwnd);
                        set_home_wallpaper_video_paused(&home_wv, false);
                        sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                        show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                        raise_deck_above_lingering_windows(hwnd);
                        eval_home(&home_wv, &json!({
                            "type": "play_interstellar_boot",
                            "mode": "unlock",
                        }));
                    }
                }
                UserEvent::OverviewDirectHotkey(hk_dir) => {
                    if interstellar_locked {
                        set_interstellar_lock_topmost(hwnd, true);
                        return;
                    }
                    if cfg.settings.suppress_hotkey_in_fullscreen_game && is_fullscreen_game_active() {
                        return;
                    }
                    if last_win_tab_at.elapsed() < Duration::from_millis(50) {
                        return;
                    }
                    last_win_tab_at = Instant::now();
                    let dir = if hk_dir < 0 || is_shift_key_held() { -1 } else { 1 };
                    suppress_win_search_ms(700);
                    if native_alttab_open {
                        native_alttab_open = false;
                        NATIVE_ALTTAB_ACTIVE.store(false, Ordering::Relaxed);
                        NATIVE_ALTTAB_VIA_BRIDGE.store(false, Ordering::Relaxed);
                        eval_side_cards(&side_cards_wv, &json!({ "type": "switcher_cancel" }));
                    }
                    if cfg.settings.hide_taskbar {
                        set_windows_taskbar_visible(false);
                    }
                    if overview_open {
                        // Repeated Win+Tab while Mission Control is open cycles through windows (Shift reverses!);
                        // only releasing ALL chord keys activates the highlighted window, while ESC/backdrop dismisses it.
                        overview_opened_by_win_tab = true;
                        OVERVIEW_WIN_TAB_ACTIVE.store(true, Ordering::Relaxed);
                        OVERVIEW_WIN_TAB_OPENED_MS.store(raw_monotonic_ms(), Ordering::Relaxed);
                        if !is_window_or_owned_foreground(hwnd) {
                            restore_and_focus_window(hwnd);
                        }
                        if last_overview_cycle_at.elapsed() >= Duration::from_millis(50) {
                            last_overview_cycle_at = Instant::now();
                            eval_home(&home_wv, &json!({ "type": "cycle_overview", "delta": dir }));
                        }
                    } else {
                        last_overview_cycle_at = Instant::now();
                        let prev_fg_hwnd = capture_other_foreground_hwnd(hwnd).unwrap_or(0);
                        if let Some(st) = capture_current_stage_target(hwnd, &browser_wins, is_deck_raised) {
                            stage_memory.record(st, &cfg.settings.active_desktop_id);
                        }
                        overview_open = true;
                        if side_cards_visible {
                            side_cards_visible = false;
                            hide_overlay_window(side_cards_hwnd);
                            let _ = side_cards_wv.set_visible(false);
                        }
                        overview_opened_by_win_tab = true;
                        OVERVIEW_WIN_TAB_ACTIVE.store(true, Ordering::Relaxed);
                        OVERVIEW_WIN_TAB_OPENED_MS.store(raw_monotonic_ms(), Ordering::Relaxed);
                        search_opened_over_stage = None;
                        let cached_wins = snapshot_cached_running_windows();
                        let bwins_now = browser_windows_payload(&browser_wins);
                        show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                        eval_home(&home_wv, &json!({
                            "type": "open_overview",
                            "from_win_tab": true,
                            "reverse": dir < 0,
                            "prev_fg_hwnd": prev_fg_hwnd,
                            "windows": cached_wins,
                            "browser_windows": bwins_now,
                        }));
                        spawn_running_windows_refresh(
                            proxy.clone(),
                            icons_dir.clone(),
                            browser_windows_payload(&browser_wins),
                        );
                        spawn_overview_batch_previews(
                            proxy.clone(),
                            data_dir.clone(),
                            browser_wins.iter().map(|b| (format!("web-{}", b.win_id), b.hwnd.0 as isize)).collect(),
                            260,
                        );
                    }
                }
                UserEvent::OverviewHoldRepeatTick => {
                    if overview_open && overview_opened_by_win_tab && OVERVIEW_WIN_TAB_ACTIVE.load(Ordering::Relaxed) {
                        let dir = if is_shift_key_held() { -1 } else { 1 };
                        last_overview_cycle_at = Instant::now();
                        suppress_win_search_ms(700);
                        eval_home(&home_wv, &json!({ "type": "cycle_overview", "delta": dir, "repeat": true }));
                    }
                }
                UserEvent::WinTabOpenOverview(dir) => {
                    if cfg.settings.hide_taskbar {
                        set_windows_taskbar_visible(false);
                    }
                    let prev_fg_hwnd = capture_other_foreground_hwnd(hwnd).unwrap_or(0);
                    if let Some(st) = capture_current_stage_target(hwnd, &browser_wins, is_deck_raised) {
                        stage_memory.record(st, &cfg.settings.active_desktop_id);
                    }
                    overview_open = true;
                    if side_cards_visible {
                        side_cards_visible = false;
                        hide_overlay_window(side_cards_hwnd);
                        let _ = side_cards_wv.set_visible(false);
                    }
                    overview_opened_by_win_tab = true;
                    OVERVIEW_WIN_TAB_ACTIVE.store(true, Ordering::Relaxed);
                    OVERVIEW_WIN_TAB_OPENED_MS.store(raw_monotonic_ms(), Ordering::Relaxed);
                    search_opened_over_stage = None;
                    let cached_wins = snapshot_cached_running_windows();
                    let bwins_now = browser_windows_payload(&browser_wins);
                    show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                    eval_home(&home_wv, &json!({
                        "type": "open_overview",
                        "from_win_tab": true,
                        "reverse": dir < 0,
                        "prev_fg_hwnd": prev_fg_hwnd,
                        "windows": cached_wins,
                        "browser_windows": bwins_now,
                    }));
                    spawn_running_windows_refresh(
                        proxy.clone(),
                        icons_dir.clone(),
                        browser_windows_payload(&browser_wins),
                    );
                    spawn_overview_batch_previews(
                        proxy.clone(),
                        data_dir.clone(),
                        browser_wins.iter().map(|b| (format!("web-{}", b.win_id), b.hwnd.0 as isize)).collect(),
                        260,
                    );
                }
                UserEvent::RawWinReleased | UserEvent::WinTabBridgeConfirm => {
                    if overview_open && overview_opened_by_win_tab {
                        overview_opened_by_win_tab = false;
                        OVERVIEW_WIN_TAB_ACTIVE.store(false, Ordering::Relaxed);
                        OVERVIEW_WINTAB_VIA_BRIDGE.store(false, Ordering::Relaxed);
                        eval_home(&home_wv, &json!({ "type": "confirm_overview_selected" }));
                    }
                }
                UserEvent::WinTabBridgeCancel => {
                    if overview_open {
                        overview_open = false;
                        overview_opened_by_win_tab = false;
                        OVERVIEW_WIN_TAB_ACTIVE.store(false, Ordering::Relaxed);
                        OVERVIEW_WINTAB_VIA_BRIDGE.store(false, Ordering::Relaxed);
                        eval_home(&home_wv, &json!({ "type": "close_overview" }));
                    }
                }
                UserEvent::NativeAltTabHotkey(hk_dir) => {
                    if interstellar_locked {
                        return;
                    }
                    if last_native_alttab_at.elapsed() < Duration::from_millis(35) {
                        return;
                    }
                    last_native_alttab_at = Instant::now();
                    let dir = if hk_dir < 0 || is_shift_key_held() { -1 } else { 1 };
                    if overview_open {
                        overview_open = false;
                        overview_opened_by_win_tab = false;
                        OVERVIEW_WIN_TAB_ACTIVE.store(false, Ordering::Relaxed);
                        OVERVIEW_WINTAB_VIA_BRIDGE.store(false, Ordering::Relaxed);
                        eval_home(&home_wv, &json!({ "type": "close_overview" }));
                    }
                    let first_open = !native_alttab_open;
                    if first_open || alttab_cards.is_empty() {
                        let wins_snap = snapshot_cached_running_windows();
                        let (cards_vec, payload) = build_side_cards_payload(
                            &cfg,
                            &wins_snap,
                            &browser_wins,
                            &side_cards_previews,
                            &media_server,
                        );
                        if cards_vec.is_empty() {
                            return;
                        }
                        let n = cards_vec.len();
                        alttab_selected_idx = if n <= 1 {
                            0
                        } else if dir < 0 {
                            n - 1
                        } else {
                            1
                        };
                        alttab_cards = cards_vec;
                        if !side_cards_visible {
                            let (scw, sch) = show_side_cards_overlay_right_edge(side_cards_hwnd);
                            let _ = side_cards_wv.set_bounds(full_rect(scw.max(220) as u32, sch.max(280) as u32));
                            let _ = side_cards_wv.set_visible(true);
                            side_cards_visible = true;
                        }
                        reassert_overlay_topmost(side_cards_hwnd);
                        eval_side_cards(&side_cards_wv, &payload);
                    } else {
                        let n = alttab_cards.len();
                        alttab_selected_idx =
                            ((alttab_selected_idx as isize + dir as isize).rem_euclid(n as isize))
                                as usize;
                        if !side_cards_visible {
                            let (scw, sch) = show_side_cards_overlay_right_edge(side_cards_hwnd);
                            let _ = side_cards_wv.set_bounds(full_rect(scw.max(220) as u32, sch.max(280) as u32));
                            let _ = side_cards_wv.set_visible(true);
                            side_cards_visible = true;
                        }
                        reassert_overlay_topmost(side_cards_hwnd);
                    }
                    native_alttab_open = true;
                    NATIVE_ALTTAB_ACTIVE.store(true, Ordering::Relaxed);
                    NATIVE_ALTTAB_OPENED_MS.store(raw_monotonic_ms(), Ordering::Relaxed);
                    eval_side_cards(&side_cards_wv, &json!({
                        "type": "switcher_step",
                        "delta": dir,
                        "first_open": first_open,
                        "active_idx": alttab_selected_idx,
                    }));
                }
                UserEvent::NativeAltTabHoldRepeatTick => {
                    if native_alttab_open && NATIVE_ALTTAB_ACTIVE.load(Ordering::Relaxed) && !alttab_cards.is_empty() {
                        let dir = if is_shift_key_held() { -1 } else { 1 };
                        let n = alttab_cards.len();
                        alttab_selected_idx =
                            ((alttab_selected_idx as isize + dir as isize).rem_euclid(n as isize))
                                as usize;
                        eval_side_cards(&side_cards_wv, &json!({
                            "type": "switcher_step",
                            "delta": dir,
                            "first_open": false,
                            "active_idx": alttab_selected_idx,
                        }));
                    }
                }
                UserEvent::NativeAltTabCancel => {
                    if native_alttab_open {
                        native_alttab_open = false;
                        alttab_cards.clear();
                        NATIVE_ALTTAB_ACTIVE.store(false, Ordering::Relaxed);
                        NATIVE_ALTTAB_VIA_BRIDGE.store(false, Ordering::Relaxed);
                        eval_side_cards(&side_cards_wv, &json!({ "type": "switcher_cancel" }));
                        let want_sc = side_cards_enabled_in_cfg(&cfg)
                            && !side_cards_in_game_hidden
                            && !interstellar_locked
                            && !overview_open
                            && !is_fullscreen_game_active();
                        if !want_sc && side_cards_visible {
                            side_cards_visible = false;
                            hide_overlay_window(side_cards_hwnd);
                            let _ = side_cards_wv.set_visible(false);
                        }
                    }
                }
                UserEvent::RawAltReleased => {
                    if native_alttab_open {
                        native_alttab_open = false;
                        NATIVE_ALTTAB_ACTIVE.store(false, Ordering::Relaxed);
                        NATIVE_ALTTAB_VIA_BRIDGE.store(false, Ordering::Relaxed);
                        let chosen = alttab_cards.get(alttab_selected_idx).cloned();
                        alttab_cards.clear();
                        eval_side_cards(&side_cards_wv, &json!({ "type": "switcher_cancel" }));
                        let want_sc = side_cards_enabled_in_cfg(&cfg)
                            && !side_cards_in_game_hidden
                            && !interstellar_locked
                            && !overview_open
                            && !is_fullscreen_game_active();
                        if !want_sc && side_cards_visible {
                            side_cards_visible = false;
                            hide_overlay_window(side_cards_hwnd);
                            let _ = side_cards_wv.set_visible(false);
                        }
                        if let Some(cur) = chosen {
                            let kind = cur.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                            if kind == "win" {
                                if let Some(h) = cur.get("hwnd").and_then(|v| v.as_i64()) {
                                    if h != 0 {
                                        win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                        let all_wins = snapshot_cached_running_windows();
                                        // Keep other open apps visible on screen so Alt+Tab & clicked apps coexist naturally!
                                        if focus_external_window_with_backdrop(hwnd, h as isize, &all_wins, false) {
                                            is_deck_raised = false;
                                            home_awake_flag.store(false, Ordering::Relaxed);
                                            HOME_AWAKE_MIRROR.store(false, Ordering::Relaxed);
                                            audio_ctrl.set_active(false);
                                            let _ = home_wv.evaluate_script("window.__deckPause && window.__deckPause(true);");
                                            stage_memory.record(StageTarget::ExternalWindow(h as isize), &cfg.settings.active_desktop_id);
                                        }
                                    }
                                }
                            } else if kind == "web" {
                                if let Some(wid) = cur.get("win_id").and_then(|v| v.as_u64()) {
                                    if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                        win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                        hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                        let _ = show_app_window_fullscreen(bw.hwnd, true);
                                        bw.window.set_focus();
                                        let _ = bw.webview.focus();
                                        stage_memory.record(StageTarget::BuiltinBrowser(wid), &cfg.settings.active_desktop_id);
                                    }
                                }
                            } else if kind == "item" {
                                if let Some(iid) = cur.get("item_id").and_then(|v| v.as_str()) {
                                    if let Some(item) = cfg.items.iter().find(|i| i.id == iid).cloned() {
                                        if item.kind == ItemKind::Web {
                                            let target_url = item.last_url.clone().unwrap_or_else(|| item.target.clone());
                                            let _ = proxy.send_event(UserEvent::HomeIpc(
                                                json!({
                                                    "type": "open_web",
                                                    "item_id": item.id,
                                                    "url": target_url,
                                                })
                                                .to_string(),
                                            ));
                                        } else {
                                            let _ = launch_target(&item.target, item.launch_args.as_deref());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                UserEvent::SearchDismissRestore(seq, target_stage) => {
                    if seq != search_restore_seq || overview_open || voice_overlay_open {
                        return;
                    }
                    if is_exact_window_foreground(hwnd) {
                        match target_stage {
                            StageTarget::BuiltinBrowser(wid) => {
                                if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                    hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                    let _ = show_app_window_fullscreen(bw.hwnd, true);
                                    bw.window.set_focus();
                                    let _ = bw.webview.focus();
                                }
                            }
                            StageTarget::ExternalWindow(target_hwnd) => {
                                if target_hwnd != 0 {
                                    hide_or_lower_deck(
                                        &window,
                                        hwnd,
                                        &home_wv,
                                        cfg.settings.desktop_mode,
                                        &mut is_visible,
                                        &mut is_deck_raised,
                                        Some(target_hwnd),
                                        true,
                                    );
                                }
                            }
                        }
                    }
                }
                UserEvent::WinSearchTriggered => {
                    if !cfg.settings.win_key_deck_search {
                        return;
                    }
                    if last_win_tab_at.elapsed() < Duration::from_millis(750)
                        || last_win_d_at.elapsed() < Duration::from_millis(950)
                        || is_win_search_suppressed()
                    {
                        return;
                    }
                    if cfg.settings.suppress_hotkey_in_fullscreen_game && is_fullscreen_game_active() {
                        return;
                    }
                    // 75ms post-release grace check: if 'D' (sloppy Win↓->Win↑->D↓ rollover), another key,
                    // elevated Win+D DesktopShownHook, or Win+Tab arrives within 75ms, cancel Search silently!
                    win_search_seq = win_search_seq.wrapping_add(1);
                    let tok = win_search_seq;
                    let trig_ms = raw_monotonic_ms();
                    let p_ws = proxy.clone();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(75));
                        let _ = p_ws.send_event(UserEvent::WinSearchConfirmed(tok, trig_ms));
                    });
                }
                UserEvent::WinSearchConfirmed(tok, trig_ms) => {
                    if interstellar_locked || tok != win_search_seq || !cfg.settings.win_key_deck_search {
                        return;
                    }
                    if last_win_tab_at.elapsed() < Duration::from_millis(750)
                        || last_win_d_at.elapsed() < Duration::from_millis(950)
                        || is_win_search_suppressed()
                        || last_non_win_key_ms() >= trig_ms
                        || is_windows_desktop_foreground()
                    {
                        return;
                    }
                    if cfg.settings.suppress_hotkey_in_fullscreen_game && is_fullscreen_game_active() {
                        return;
                    }
                    let already_fg = is_exact_window_foreground(hwnd);
                    if voice_overlay_open {
                        voice_overlay_open = false;
                        voice_overlay_preview_open = false;
                        voice_overlay_flag.store(false, Ordering::Relaxed);
                        set_raw_escape_enabled(false);
                        eval_home(&home_wv, &json!({ "type": "voice_dim", "on": false }));
                        hide_overlay_window(voice_ov_hwnd);
                        let _ = voice_ov_wv.set_visible(false);
                    }
                    overview_open = false;
                    dismiss_windows_start_menu_if_open();
                    if cfg.settings.hide_taskbar {
                        set_windows_taskbar_visible(false);
                    }
                    if already_fg {
                        eval_home(&home_wv, &json!({ "type": "toggle_deck_search" }));
                    } else {
                        search_restore_seq = search_restore_seq.wrapping_add(1);
                        search_opened_over_stage = capture_current_stage_target(hwnd, &browser_wins, is_deck_raised);
                        if let Some(st) = search_opened_over_stage {
                            stage_memory.record(st, &cfg.settings.active_desktop_id);
                        }
                        show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                        eval_home(&home_wv, &json!({ "type": "open_deck_search" }));
                    }
                    if top_hud_visible && cfg.settings.top_hud_enabled {
                        eval_top_hud(&top_hud_wv, &json!({
                            "type": "hud_palette",
                            "theme": cfg.settings.top_hud_theme,
                            "palette": { "is_light": false, "fg": "#e2f7ff", "accent": "#5ef2ff", "glow": "rgba(56,189,248,0.55)" },
                        }));
                    }
                    // Guard against late-arriving Windows Start Menu / Explorer re-showing Shell_TrayWnd after bare Win tap
                    let keep_tb_hidden = cfg.settings.hide_taskbar;
                    let home_raw = hwnd.0 as isize;
                    let refocus_home = !already_fg;
                    thread::spawn(move || {
                        for wait_ms in [95u64, 140u64] {
                            thread::sleep(Duration::from_millis(wait_ms));
                            dismiss_windows_start_menu_if_open();
                            if keep_tb_hidden {
                                set_windows_taskbar_visible(false);
                            }
                            if refocus_home {
                                restore_and_focus_window(HWND(home_raw as *mut _));
                            }
                        }
                    });
                    spawn_running_windows_refresh(
                        proxy.clone(),
                        icons_dir.clone(),
                        browser_windows_payload(&browser_wins),
                    );
                }
                UserEvent::MusicScopeActivated { count, first_song, scope_desc, tone_style, summary } => {
                    let reply = build_music_scope_persona_reply(
                        &cfg,
                        tone_style.as_deref(),
                        &scope_desc,
                        count,
                        &first_song,
                    );
                    eval_home(&home_wv, &json!({
                        "type": "music_scope_state",
                        "summary": summary,
                    }));
                    eval_home(&home_wv, &json!({
                        "type": "toast",
                        "message": format!("🔒 已锁定「{}」({} 首) · 首曲：{}", scope_desc, count, first_song),
                    }));
                    if should_speak_now(&cfg) {
                        let (v, r, p_hz) = resolve_tts_for_tone_or_pack(&cfg, tone_style.as_deref(), "chat");
                        let _ = tts_ctrl.speak_styled(&reply, &v, &r, &p_hz, now_secs());
                    }
                    if cfg.settings.top_hud_enabled {
                        if !top_hud_visible {
                            let (hw, hh) = show_top_hud_overlay_top_right(
                                top_hud_hwnd,
                                cfg.settings.hud_offset_x,
                                cfg.settings.hud_offset_y,
                            );
                            let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                            let _ = top_hud_wv.set_visible(true);
                            top_hud_visible = true;
                        }
                        let pal = sample_top_right_bg_adaptive_palette();
                        eval_top_hud(&top_hud_wv, &json!({
                            "type": "hud_palette",
                            "theme": cfg.settings.top_hud_theme,
                            "palette": pal,
                        }));
                        eval_top_hud(&top_hud_wv, &json!({
                            "type": "hud_danmaku",
                            "speaker": cfg.settings.ai.assistant_name,
                            "text": reply,
                            "tone_style": tone_style.as_deref().unwrap_or(""),
                        }));
                    }
                }
                UserEvent::DoubleAltTriggered => {
                    if cfg.settings.suppress_hotkey_in_fullscreen_game && is_fullscreen_game_active() {
                        return;
                    }
                    if overview_open && is_exact_window_foreground(hwnd) {
                        overview_open = false;
                        eval_home(&home_wv, &json!({ "type": "close_overview" }));
                        hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, false);
                    } else {
                        overview_open = true;
                        overview_opened_by_win_tab = true;
                        search_opened_over_stage = None;
                        show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                        eval_home(&home_wv, &json!({ "type": "open_overview" }));
                        spawn_running_windows_refresh(
                            proxy.clone(),
                            icons_dir.clone(),
                            browser_windows_payload(&browser_wins),
                        );
                        spawn_overview_batch_previews(
                            proxy.clone(),
                            data_dir.clone(),
                            browser_wins.iter().map(|b| (format!("web-{}", b.win_id), b.hwnd.0 as isize)).collect(),
                            60,
                        );
                    }
                }
                UserEvent::ToggleCyberusVisibilityHotkey => {
                    if last_voice_hk_at.elapsed() < Duration::from_millis(240) {
                        return;
                    }
                    last_voice_hk_at = Instant::now();
                    // Alt+Shift+V: Instant global Hide <-> Show toggle for Cyberus Orb, Top-Right HUD & Voice Overlay!
                    let any_visible = voice_overlay_open || cfg.settings.orb_enabled || top_hud_visible;
                    if any_visible {
                        if voice_overlay_open {
                            voice_overlay_open = false;
                            voice_overlay_preview_open = false;
                            voice_overlay_flag.store(false, Ordering::Relaxed);
                            set_raw_escape_enabled(false);
                            voice_ctrl.stop();
                            eval_home(&home_wv, &json!({ "type": "stop_tts" }));
                            eval_home(&home_wv, &json!({ "type": "voice_dim", "on": false }));
                            mic_duck_flag.store(false, Ordering::Relaxed);
                            tts_duck_flag.store(false, Ordering::Relaxed);
                            let _ = duck_other_app_audio(false, 1.0);
                            hide_overlay_window(voice_ov_hwnd);
                            let _ = voice_ov_wv.set_visible(false);
                            if voice_opened_from_home {
                                last_raised_at = Instant::now();
                                window.set_focus();
                                let _ = home_wv.focus();
                            } else if let Some(prev) = last_fg_before_voice.take() {
                                restore_and_focus_window(HWND(prev as *mut _));
                            }
                            voice_opened_from_home = false;
                        }
                        cfg.settings.orb_enabled = false;
                        orb_enabled_shared.store(false, Ordering::Relaxed);
                        hide_overlay_window(orb_hwnd);
                        let _ = orb_wv.set_visible(false);
                        if top_hud_visible {
                            top_hud_visible = false;
                            hide_overlay_window(top_hud_hwnd);
                            let _ = top_hud_wv.set_visible(false);
                        }
                        save_config_async(&config_path, &cfg);
                        sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                        send_toast(&home_wv, "🙈 已隐藏赛博斯悬浮球（按 Alt+Shift+V 恢复 · Alt+V 随时呼出）");
                    } else {
                        cfg.settings.orb_enabled = true;
                        orb_enabled_shared.store(true, Ordering::Relaxed);
                        let (_, _, sw, sh) = show_cyberus_orb_in_corner(
                            orb_hwnd,
                            &cfg.settings.orb_corner,
                            cfg.settings.orb_offset_x,
                            cfg.settings.orb_offset_y,
                        );
                        let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                        let _ = orb_wv.set_visible(true);
                        eval_orb(&orb_wv, &json!({
                            "type": "orb_state",
                            "mode": if cfg.settings.ai.always_listen_enabled { "idle" } else { "paused" },
                            "is_light_bg": sample_corner_is_light_bg(&cfg.settings.orb_corner),
                        }));
                        save_config_async(&config_path, &cfg);
                        sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                        send_toast(&home_wv, "✨ 已恢复显示赛博斯悬浮球（按 Alt+Shift+V 随时隐藏）");
                    }
                }
                UserEvent::RawEscapePressed => {
                    if clipboard_open && (!cfg.settings.clipboard_pinned || get_foreground_hwnd_raw() == clipboard_hwnd.0 as isize) {
                        clipboard_open = false;
                        set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open || screenshot_active || long_shot_active.load(Ordering::Relaxed));
                        hide_overlay_window(clipboard_hwnd);
                        let _ = clipboard_wv.set_visible(false);
                        if let Some(prev) = clipboard_prev_stage.take() {
                            match prev {
                                StageTarget::BuiltinBrowser(wid) => {
                                    if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                        let _ = show_app_window_fullscreen(bw.hwnd, true);
                                        let _ = bw.webview.focus();
                                    }
                                }
                                StageTarget::ExternalWindow(h) => {
                                    restore_and_focus_window(HWND(h as *mut _));
                                }
                            }
                        }
                        return;
                    }
                    if long_shot_active.load(Ordering::Relaxed) {
                        long_shot_stop.store(true, Ordering::Relaxed);
                        return;
                    }
                    if screenshot_active {
                        screenshot_active = false;
                        set_raw_escape_enabled(voice_overlay_open || voice_overlay_preview_open);
                        hide_overlay_window(screenshot_hwnd);
                        let _ = screenshot_wv.set_visible(false);
                        let (had_orb, had_hud, had_sc) = screenshot_hid_overlays;
                        if had_orb && cfg.settings.orb_enabled {
                            let (_, _, sw, sh) = show_cyberus_orb_in_corner(orb_hwnd, &cfg.settings.orb_corner, cfg.settings.orb_offset_x, cfg.settings.orb_offset_y);
                            let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                            let _ = orb_wv.set_visible(true);
                        }
                        if had_hud && cfg.settings.top_hud_enabled {
                            let (hw, hh) = show_top_hud_overlay_top_right(top_hud_hwnd, cfg.settings.hud_offset_x, cfg.settings.hud_offset_y);
                            let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                            let _ = top_hud_wv.set_visible(true);
                        }
                        if had_sc && side_cards_enabled_in_cfg(&cfg) && !side_cards_in_game_hidden {
                            let (scw, sch) = show_side_cards_overlay_right_edge(side_cards_hwnd);
                            let _ = side_cards_wv.set_bounds(full_rect(scw.max(220) as u32, sch.max(280) as u32));
                            let _ = side_cards_wv.set_visible(true);
                            side_cards_visible = true;
                        }
                        return;
                    }
                    if voice_overlay_open || voice_overlay_preview_open {
                        last_voice_esc_dismiss_at = Instant::now();
                        voice_overlay_open = false;
                        voice_overlay_preview_open = false;
                        voice_overlay_flag.store(false, Ordering::Relaxed);
                        set_raw_escape_enabled(false);
                        voice_ctrl.stop();
                        eval_home(&home_wv, &json!({ "type": "stop_tts" }));
                        eval_home(&home_wv, &json!({ "type": "voice_dim", "on": false }));
                        mic_duck_flag.store(false, Ordering::Relaxed);
                        tts_duck_flag.store(false, Ordering::Relaxed);
                        let _ = duck_other_app_audio(false, 1.0);
                        hide_overlay_window(voice_ov_hwnd);
                        let _ = voice_ov_wv.set_visible(false);
                        if cfg.settings.orb_enabled && !alarm_ringing {
                            let mode = if turrets_working {
                                "working"
                            } else if cfg.settings.ai.always_listen_enabled {
                                "idle"
                            } else {
                                "paused"
                            };
                            eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": mode }));
                        }
                        if voice_opened_from_home {
                            last_raised_at = Instant::now();
                            window.set_focus();
                            let _ = home_wv.focus();
                        } else if let Some(prev) = last_fg_before_voice.take() {
                            restore_and_focus_window(HWND(prev as *mut _));
                        }
                        voice_opened_from_home = false;
                    }
                }
                UserEvent::VoiceCopilotHotkey => {
                    if interstellar_locked {
                        return;
                    }
                    if last_voice_hk_at.elapsed() < Duration::from_millis(240) {
                        return;
                    }
                    last_voice_hk_at = Instant::now();
                    if voice_overlay_open {
                        // Instant 0ms hide when pressing Alt+V while Voice Overlay is already open!
                        voice_overlay_open = false;
                        voice_overlay_preview_open = false;
                        voice_overlay_flag.store(false, Ordering::Relaxed);
                        set_raw_escape_enabled(false);
                        voice_ctrl.stop();
                        eval_home(&home_wv, &json!({ "type": "stop_tts" }));
                        eval_home(&home_wv, &json!({ "type": "voice_dim", "on": false }));
                        mic_duck_flag.store(false, Ordering::Relaxed);
                        tts_duck_flag.store(false, Ordering::Relaxed);
                        let _ = duck_other_app_audio(false, 1.0);
                        hide_overlay_window(voice_ov_hwnd);
                        let _ = voice_ov_wv.set_visible(false);
                        if voice_opened_from_home {
                            last_raised_at = Instant::now();
                            window.set_focus();
                            let _ = home_wv.focus();
                        } else if let Some(prev) = last_fg_before_voice.take() {
                            restore_and_focus_window(HWND(prev as *mut _));
                        }
                        voice_opened_from_home = false;
                        return;
                    }
                    // System-topmost transparent frameless Voice Overlay floats directly OVER Main Deck OR games/videos!
                    // If user is on Main Deck (or after Win+D, even when clicking Cyberus Orb!), keep Main Deck right behind VoiceOverlay and NEVER pop up a minimized app!
                    let fg_now = get_foreground_hwnd_raw();
                    let on_own_overlay = fg_now == hwnd.0 as isize
                        || fg_now == orb_hwnd.0 as isize
                        || fg_now == voice_ov_hwnd.0 as isize
                        || fg_now == top_hud_hwnd.0 as isize;
                    let any_open_browser = browser_wins.iter().any(|b| !is_window_minimized(b.hwnd));
                    let from_home = is_exact_window_foreground(hwnd)
                        || (is_deck_raised && !is_pinned_to_bottom() && on_own_overlay)
                        || is_windows_desktop_foreground()
                        || (count_open_normal_windows() == 0 && !any_open_browser);
                    voice_opened_from_home = from_home;
                    if from_home {
                        last_fg_before_voice = None;
                        last_raised_at = Instant::now();
                        if !is_visible || !is_deck_raised || (cfg.settings.desktop_mode && is_pinned_to_bottom()) {
                            show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                        } else if !is_exact_window_foreground(hwnd) {
                            window.set_focus();
                            let _ = home_wv.focus();
                        }
                    } else {
                        last_fg_before_voice = capture_other_foreground_hwnd(voice_ov_hwnd).or_else(|| {
                            let prev = last_external_fg_shared.load(Ordering::Relaxed);
                            if prev != 0 { Some(prev) } else { None }
                        });
                    }
                    voice_overlay_open = true;
                    voice_overlay_flag.store(true, Ordering::Relaxed);
                    set_raw_escape_enabled(true);
                    let (ow, oh) = show_voice_overlay_centered(voice_ov_hwnd, cfg.settings.voice_offset_y);
                    let _ = voice_ov_wv.set_bounds(full_rect(ow.max(520) as u32, oh.max(300) as u32));
                    let _ = voice_ov_wv.set_visible(true);
                    eval_home(&home_wv, &json!({ "type": "stop_tts" }));
                    eval_home(&home_wv, &json!({ "type": "voice_dim", "on": true }));
                    tts_duck_flag.store(false, Ordering::Relaxed);
                    mic_duck_flag.store(true, Ordering::Relaxed);
                    if cfg.settings.audio_duck_enabled {
                        let _ = duck_other_app_audio(true, 0.16);
                    }
                    let wake_greeting = build_wake_greeting(&cfg.settings.ai.user_title, now_secs());
                    let spoke_greeting = if should_speak_now(&cfg) {
                        let pack = resolve_voice_pack_for_task(&cfg, "chat");
                        tts_ctrl.speak_styled(&wake_greeting, &pack.voice, &pack.rate, &pack.pitch, now_secs())
                    } else {
                        false
                    };
                    eval_voice_overlay(&voice_ov_wv, &json!({
                        "type": "overlay_open",
                        "assistant_name": cfg.settings.ai.assistant_name,
                        "greeting": wake_greeting,
                        "style": cfg.settings.voice_style,
                        "accent": cfg.settings.voice_accent,
                        "scale_pct": cfg.settings.voice_scale_pct,
                        "font_px": cfg.settings.voice_font_px,
                    }));
                    if spoke_greeting {
                        let p_delayed = proxy.clone();
                        let vof_check = Arc::clone(&voice_overlay_flag);
                        thread::spawn(move || {
                            thread::sleep(Duration::from_millis(380));
                            if vof_check.load(Ordering::Relaxed) {
                                let _ = p_delayed.send_event(UserEvent::VoiceOverlayIpc(
                                    json!({ "type": "start_voice_listen" }).to_string(),
                                ));
                            }
                        });
                    } else {
                        let p = proxy.clone();
                        let vof = Arc::clone(&voice_overlay_flag);
                        let mdf = Arc::clone(&mic_duck_flag);
                        let tdf = Arc::clone(&tts_duck_flag);
                        voice_ctrl.start(&data_dir, move |ev| {
                            let ev_name = ev.get("ev").and_then(|v| v.as_str()).unwrap_or("");
                            if matches!(ev_name, "ambient_level" | "wake_preview" | "wake_cancel" | "wake_only" | "wake_command" | "alarm_dismiss") {
                                let _ = p.send_event(UserEvent::VoiceServiceEvent(ev));
                                return;
                            }
                            if matches!(ev_name, "final" | "timeout" | "stopped" | "error") {
                                mdf.store(false, Ordering::Relaxed);
                                if !tdf.load(Ordering::Relaxed) {
                                    let _ = duck_other_app_audio(false, 1.0);
                                }
                            }
                            let payload = json!({ "type": "voice_event", "event": ev });
                            if vof.load(Ordering::Relaxed) {
                                let _ = p.send_event(UserEvent::SendToVoiceOverlay(payload));
                            } else {
                                let _ = p.send_event(UserEvent::SendToHome(payload));
                            }
                        });
                    }
                    if cfg.settings.orb_enabled && !alarm_ringing {
                        eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": "listening" }));
                        eval_orb(&orb_wv, &json!({ "type": "orb_level", "level": 0 }));
                    }
                }
                UserEvent::HomeDockHotkey => {
                    if interstellar_locked {
                        set_interstellar_lock_topmost(hwnd, true);
                        return;
                    }
                    if cfg.settings.suppress_hotkey_in_fullscreen_game && is_fullscreen_game_active() {
                        return;
                    }
                    overview_open = false;
                    eval_home(&home_wv, &json!({ "type": "close_overview" }));
                    show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                    spawn_running_windows_refresh(
                        proxy.clone(),
                        icons_dir.clone(),
                        browser_windows_payload(&browser_wins),
                    );
                }
                UserEvent::DesktopShownHook => {
                    if last_win_d_raw_handled_at.elapsed() < Duration::from_millis(650)
                        || last_stage_restore_at.elapsed() < Duration::from_millis(950)
                    {
                        // Already handled & guarded by WinDRawPressed or a toggle-back stage restore — skip duplicate bounce!
                        return;
                    }
                    let from_win_d = is_windows_desktop_foreground()
                        || last_win_d_at.elapsed() <= Duration::from_millis(900)
                        || count_open_normal_windows() == 0;
                    if !from_win_d && browser_wins.iter().any(|b| is_window_or_owned_foreground(b.hwnd)) {
                        return;
                    }
                    if from_win_d {
                        let visible_ext_now = list_visible_normal_window_hwnds();
                        let open_bw_ids: Vec<u64> = browser_wins
                            .iter()
                            .filter(|b| !is_window_minimized(b.hwnd))
                            .map(|b| b.win_id)
                            .collect();
                        let last_ext_tracked = last_external_fg_shared.load(Ordering::Relaxed);
                        let live_stage = capture_current_stage_target(hwnd, &browser_wins, is_deck_raised);
                        let primary_stage = resolve_win_d_fallback_target(
                            live_stage,
                            &visible_ext_now,
                            last_ext_tracked,
                            last_fg_before_deck,
                            &open_bw_ids,
                            is_window_alive,
                        );
                        if let Some(st) = primary_stage {
                            stage_memory.record(st, &cfg.settings.active_desktop_id);
                        }
                        let mut snap_ext = visible_ext_now;
                        if let Some(StageTarget::ExternalWindow(ph)) = primary_stage {
                            if ph != 0 && is_window_alive(ph) {
                                snap_ext.retain(|&x| x != ph);
                                snap_ext.insert(0, ph);
                            }
                        } else if snap_ext.is_empty() && last_ext_tracked != 0 && is_window_alive(last_ext_tracked) {
                            snap_ext.push(last_ext_tracked);
                        }
                        if !snap_ext.is_empty() || !open_bw_ids.is_empty() {
                            win_d_snapshot_ext = snap_ext;
                            win_d_snapshot_browsers = open_bw_ids;
                        }
                        last_win_d_at = Instant::now();
                        overview_opened_by_win_tab = false;
                        OVERVIEW_WIN_TAB_ACTIVE.store(false, Ordering::Relaxed);
                        win_search_seq = win_search_seq.wrapping_add(1);
                        suppress_win_search_ms(950);
                        dismiss_windows_start_menu_if_open();
                        // Dismiss Cyberus Voice Overlay & TTS if open (matches WinDRawPressed even when triggered from elevated apps like WeGame!)
                        if voice_overlay_open || voice_overlay_preview_open {
                            voice_overlay_open = false;
                            voice_overlay_preview_open = false;
                            voice_overlay_flag.store(false, Ordering::Relaxed);
                            set_raw_escape_enabled(false);
                            voice_ctrl.stop();
                            mic_duck_flag.store(false, Ordering::Relaxed);
                            tts_duck_flag.store(false, Ordering::Relaxed);
                            let _ = duck_other_app_audio(false, 1.0);
                            hide_overlay_window(voice_ov_hwnd);
                            let _ = voice_ov_wv.set_visible(false);
                            voice_opened_from_home = false;
                            if cfg.settings.orb_enabled && !alarm_ringing {
                                let mode = if turrets_working {
                                    "working"
                                } else if cfg.settings.ai.always_listen_enabled {
                                    "idle"
                                } else {
                                    "paused"
                                };
                                eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": mode }));
                            }
                        }
                        eval_home(&home_wv, &json!({ "type": "stop_tts" }));
                        eval_home(&home_wv, &json!({ "type": "voice_dim", "on": false }));
                        // Way 1: Win+D minimizes all windows and reveals the CURRENT desktop's independent wallpaper home
                        // while keeping ALL running apps across all desktops visible in the top dock!
                        minimize_other_normal_windows(None);
                        for bw in &browser_wins {
                            if !is_window_minimized(bw.hwnd) {
                                minimize_window(bw.hwnd);
                            }
                        }
                    }
                    overview_open = false;
                    if from_win_d {
                        eval_home(&home_wv, &json!({ "type": "dismiss_all_panels" }));
                    } else {
                        eval_home(&home_wv, &json!({ "type": "close_overview" }));
                    }
                    show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                    if from_win_d {
                        raise_deck_above_lingering_windows(hwnd);
                        if cfg.settings.orb_enabled {
                            reassert_overlay_topmost(orb_hwnd);
                        }
                        if top_hud_visible && cfg.settings.top_hud_enabled {
                            reassert_overlay_topmost(top_hud_hwnd);
                        }
                        if side_cards_visible {
                            reassert_overlay_topmost(side_cards_hwnd);
                        }
                        let home_raw = hwnd.0 as isize;
                        let orb_raw_g = if cfg.settings.orb_enabled { orb_hwnd.0 as isize } else { 0 };
                        let hud_raw_g = if top_hud_visible && cfg.settings.top_hud_enabled { top_hud_hwnd.0 as isize } else { 0 };
                        let sc_raw_g = if side_cards_visible { side_cards_hwnd.0 as isize } else { 0 };
                        let keep_tb = cfg.settings.hide_taskbar;
                        let my_guard_seq = win_d_guard_seq.fetch_add(1, Ordering::Relaxed) + 1;
                        let guard_ref = Arc::clone(&win_d_guard_seq);
                        thread::spawn(move || {
                            let h = HWND(home_raw as *mut _);
                            for wait_ms in [55u64, 125u64, 230u64, 390u64] {
                                thread::sleep(Duration::from_millis(wait_ms));
                                if guard_ref.load(Ordering::Relaxed) != my_guard_seq {
                                    break;
                                }
                                if count_open_normal_windows() > 0 {
                                    minimize_other_normal_windows(None);
                                }
                                if keep_tb {
                                    ensure_windows_taskbar_hidden_fast();
                                }
                                if count_open_normal_windows() > 0 || !is_exact_window_foreground(h) {
                                    raise_deck_above_lingering_windows(h);
                                    for ov_raw in [orb_raw_g, hud_raw_g, sc_raw_g] {
                                        if ov_raw != 0 {
                                            reassert_overlay_topmost(HWND(ov_raw as *mut _));
                                        }
                                    }
                                }
                            }
                        });
                    }
                    spawn_running_windows_refresh(
                        proxy.clone(),
                        icons_dir.clone(),
                        browser_windows_payload(&browser_wins),
                    );
                    if from_win_d {
                        spawn_overview_batch_previews(
                            proxy.clone(),
                            data_dir.clone(),
                            browser_wins.iter().map(|b| (format!("web-{}", b.win_id), b.hwnd.0 as isize)).collect(),
                            320,
                        );
                    }
                }
                UserEvent::TrayShow => {
                    show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                }
                UserEvent::TrayToggle => {
                    let is_fg = is_deck_raised && !is_pinned_to_bottom() && is_exact_window_foreground(hwnd);
                    if is_fg {
                        overview_open = false;
                        hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, true);
                    } else {
                        show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                    }
                }
                UserEvent::TrayRescan => {
                    let p = proxy.clone();
                    let ic = icons_dir.clone();
                    thread::spawn(move || {
                        let games = scan_default_game_libraries(&ic);
                        let _ = p.send_event(UserEvent::ApplyRescannedGames(games));
                    });
                }
                UserEvent::TrayQuit => {
                    let _ = std::fs::write(data_dir.join("manual_quit.flag"), b"1");
                    alttab_supervisor.stop();
                    shutdown_org_studio_server();
                    let _ = lan_share.stop();
                    set_windows_taskbar_visible(true);
                    let _ = clear_dead_local_system_proxy_if_needed();
                    sync_last_open_webs(&mut cfg, &browser_wins);
                    let _ = save_config(&config_path, &cfg);
                    let _ = duck_other_app_audio(false, 1.0);
                    voice_ctrl.shutdown();
                    tts_ctrl.shutdown();
                    music_ctrl.shutdown();
                    audio_ctrl.shutdown();
                    browser_wins.clear();
                    *control_flow = ControlFlow::Exit;
                }
                UserEvent::QuitAndRestoreWindows => {
                    let _ = std::fs::write(data_dir.join("manual_quit.flag"), b"1");
                    alttab_supervisor.stop();
                    shutdown_org_studio_server();
                    let _ = lan_share.stop();
                    // Preserve auto_start & scheduled task so next Windows boot always launches ImmersiveDeck;
                    // manual_quit.flag pauses Guardian only for the remainder of the current boot session.
                    restore_external_windows_integrations();
                    let _ = restore_captured_baseline();
                    set_windows_taskbar_visible(true);
                    let _ = clear_dead_local_system_proxy_if_needed();
                    sync_last_open_webs(&mut cfg, &browser_wins);
                    let _ = save_config(&config_path, &cfg);
                    let _ = duck_other_app_audio(false, 1.0);
                    voice_ctrl.shutdown();
                    tts_ctrl.shutdown();
                    music_ctrl.shutdown();
                    audio_ctrl.shutdown();
                    browser_wins.clear();
                    *control_flow = ControlFlow::Exit;
                }
                UserEvent::SendToHome(val) => {
                    // Sync Cyberus Orb color state live with active turrets / streaming tasks!
                    let ev_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    if ev_type == "overview_previews_batch" {
                        if let Some(items) = val.get("items").and_then(|v| v.as_array()) {
                            for it in items {
                                if let (Some(k), Some(p)) = (
                                    it.get("key").and_then(|v| v.as_str()),
                                    it.get("path").and_then(|v| v.as_str()),
                                ) {
                                    side_cards_previews.insert(k.to_string(), p.to_string());
                                }
                            }
                        }
                    } else if ev_type == "overview_preview_ready" {
                        if let (Some(k), Some(p)) = (
                            val.get("key").and_then(|v| v.as_str()),
                            val.get("path").and_then(|v| v.as_str()),
                        ) {
                            side_cards_previews.insert(k.to_string(), p.to_string());
                        }
                    }
                    if matches!(ev_type, "running_windows_result" | "overview_previews_batch" | "overview_preview_ready")
                        && !native_alttab_open
                    {
                        let want_sc = side_cards_enabled_in_cfg(&cfg)
                            && !side_cards_in_game_hidden
                            && !interstellar_locked
                            && !overview_open
                            && !is_fullscreen_game_active();
                        if want_sc {
                            let wins_snap = snapshot_cached_running_windows();
                            let (cards_vec, payload) = build_side_cards_payload(
                                &cfg,
                                &wins_snap,
                                &browser_wins,
                                &side_cards_previews,
                                &media_server,
                            );
                            if !cards_vec.is_empty() {
                                if !side_cards_visible {
                                    let (scw, sch) = show_side_cards_overlay_right_edge(side_cards_hwnd);
                                    let _ = side_cards_wv.set_bounds(full_rect(scw.max(220) as u32, sch.max(280) as u32));
                                    let _ = side_cards_wv.set_visible(true);
                                    side_cards_visible = true;
                                } else {
                                    reassert_overlay_topmost(side_cards_hwnd);
                                }
                                eval_side_cards(&side_cards_wv, &payload);
                            } else if side_cards_visible {
                                side_cards_visible = false;
                                hide_overlay_window(side_cards_hwnd);
                                let _ = side_cards_wv.set_visible(false);
                            }
                        } else if side_cards_visible {
                            side_cards_visible = false;
                            hide_overlay_window(side_cards_hwnd);
                            let _ = side_cards_wv.set_visible(false);
                        }
                    }
                    if matches!(ev_type, "tts_audio_ready" | "tts_fallback") {
                        if should_speak_now(&cfg) {
                            tts_duck_flag.store(true, Ordering::Relaxed);
                            voice_ctrl.set_tts_playing(true);
                            if cfg.settings.audio_duck_enabled {
                                let _ = duck_other_app_audio(true, 0.16);
                            }
                        } else {
                            voice_ctrl.set_tts_playing(false);
                        }
                    }
                    if ev_type == "turret_telemetry" {
                        let first_active_label = val
                            .get("turrets")
                            .and_then(|v| v.as_array())
                            .and_then(|arr| {
                                arr.iter().find(|t| t.get("is_active").and_then(|b| b.as_bool()).unwrap_or(false))
                            })
                            .and_then(|t| {
                                t.get("current_step")
                                    .and_then(|s| s.as_str())
                                    .filter(|s| !s.trim().is_empty())
                                    .or_else(|| t.get("topic").and_then(|s| s.as_str()))
                            })
                            .unwrap_or("")
                            .to_string();
                        if let Ok(mut g) = last_active_turret_text.write() {
                            *g = first_active_label;
                        }
                    }
                    if ev_type == "turret_telemetry" && !alarm_ringing && !voice_overlay_open {
                        let any_active = val
                            .get("turrets")
                            .and_then(|v| v.as_array())
                            .map(|arr| arr.iter().any(|t| t.get("is_active").and_then(|b| b.as_bool()).unwrap_or(false)))
                            .unwrap_or(false);
                        turrets_working = any_active;
                        if cfg.settings.top_hud_enabled && (any_active || top_hud_visible) {
                            if any_active && !top_hud_visible {
                                let (hw, hh) = show_top_hud_overlay_top_right(
                                    top_hud_hwnd,
                                    cfg.settings.hud_offset_x,
                                    cfg.settings.hud_offset_y,
                                );
                                let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                                let _ = top_hud_wv.set_visible(true);
                                top_hud_visible = true;
                                eval_top_hud(&top_hud_wv, &json!({ "type": "hud_font", "font_px": cfg.settings.hud_font_px }));
                                let pal = sample_top_right_bg_adaptive_palette();
                                eval_top_hud(&top_hud_wv, &json!({
                                    "type": "hud_palette",
                                    "theme": cfg.settings.top_hud_theme,
                                    "palette": pal,
                                }));
                            }
                            eval_top_hud(&top_hud_wv, &json!({
                                "type": "hud_sync_turrets",
                                "turrets": val.get("turrets").cloned().unwrap_or_else(|| json!([])),
                            }));
                        }
                        if cfg.settings.orb_enabled {
                            let mode = if any_active {
                                "working"
                            } else if cfg.settings.ai.always_listen_enabled {
                                "idle"
                            } else {
                                "paused"
                            };
                            eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": mode }));
                        }
                    } else if ev_type == "ai_stream_line" && !alarm_ringing && cfg.settings.orb_enabled {
                        // Tint the orb quietly to 'working' without injecting fake voice audio levels
                        eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": "working" }));
                    }
                    // Mirror live AI stream & completion events into Top-Right Floating Cyber HUD (floats over games!)
                    // Only push ai_stream_line when tied to an explicit user job (job_id > 0);
                    // background Antigravity turret watcher lines are deduplicated into 1 single turret row via hud_sync_turrets!
                    let is_user_job_stream = ev_type == "ai_stream_line"
                        && val.get("job_id").and_then(|v| v.as_u64()).unwrap_or(0) > 0;
                    if cfg.settings.top_hud_enabled
                        && (is_user_job_stream || matches!(ev_type, "task_done_banner" | "script_tool_result"))
                    {
                        if !top_hud_visible {
                            let (hw, hh) = show_top_hud_overlay_top_right(
                                top_hud_hwnd,
                                cfg.settings.hud_offset_x,
                                cfg.settings.hud_offset_y,
                            );
                            let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                            let _ = top_hud_wv.set_visible(true);
                            top_hud_visible = true;
                            eval_top_hud(&top_hud_wv, &json!({ "type": "hud_font", "font_px": cfg.settings.hud_font_px }));
                            last_hud_sample_at = Instant::now() - Duration::from_secs(10);
                        }
                        if last_hud_sample_at.elapsed() >= Duration::from_millis(2200) {
                            last_hud_sample_at = Instant::now();
                            let pal = sample_top_right_bg_adaptive_palette();
                            eval_top_hud(
                                &top_hud_wv,
                                &json!({
                                    "type": "hud_palette",
                                    "theme": cfg.settings.top_hud_theme,
                                    "palette": pal,
                                }),
                            );
                        }
                        if is_user_job_stream {
                            let tag = val.get("tag").and_then(|v| v.as_str()).unwrap_or("λ");
                            let line = val.get("line").and_then(|v| v.as_str()).unwrap_or("");
                            let jid = val.get("job_id").and_then(|v| v.as_u64()).unwrap_or(0);
                            if !line.trim().is_empty() {
                                let key = format!("job-{}", jid);
                                eval_top_hud(
                                    &top_hud_wv,
                                    &json!({
                                        "type": "hud_push",
                                        "id": key,
                                        "tag": tag,
                                        "text": line,
                                        "status": "running",
                                        "fade_ms": 0,
                                    }),
                                );
                            }
                            if voice_overlay_open {
                                eval_voice_overlay(&voice_ov_wv, &val);
                            }
                        } else if ev_type == "task_done_banner" {
                            let title = val.get("title").and_then(|v| v.as_str()).unwrap_or("已完成");
                            let detail = val.get("detail").and_then(|v| v.as_str()).unwrap_or(title);
                            let jid = val.get("job_id").and_then(|v| v.as_u64()).unwrap_or(0);
                            let key = if jid > 0 { format!("job-{}", jid) } else { format!("done-{}", now_secs()) };
                            eval_top_hud(
                                &top_hud_wv,
                                &json!({
                                    "type": "hud_push",
                                    "id": key,
                                    "tag": "✓",
                                    "text": detail,
                                    "status": "done",
                                    "fade_ms": 4200,
                                }),
                            );
                        } else if ev_type == "script_tool_result" {
                            let name = val.get("name").and_then(|v| v.as_str()).unwrap_or("脚本");
                            let jid = val.get("job_id").and_then(|v| v.as_u64()).unwrap_or(0);
                            let key = if jid > 0 { format!("job-{}", jid) } else { format!("scr-{}", now_secs()) };
                            eval_top_hud(
                                &top_hud_wv,
                                &json!({
                                    "type": "hud_push",
                                    "id": key,
                                    "tag": "✓",
                                    "text": format!("{} 执行完成", name),
                                    "status": "done",
                                    "fade_ms": 4200,
                                }),
                            );
                        }
                    }
                    if !home_awake_flag.load(Ordering::Relaxed)
                        && !interstellar_locked
                        && !voice_overlay_open
                    {
                        if ev_type == "music_state" {
                            HOME_MUSIC_DIRTY.store(true, Ordering::Relaxed);
                            return;
                        }
                        let is_bg_turret_stream = ev_type == "ai_stream_line" && !is_user_job_stream;
                        if is_bg_turret_stream
                            || matches!(
                                ev_type,
                                "app_audio_states"
                                    | "system_status"
                                    | "turret_telemetry"
                                    | "periodic_gc_hygiene"
                            )
                        {
                            return;
                        }
                    }
                    eval_home(&home_wv, &val);
                }
                UserEvent::SendToVoiceOverlay(val) => {
                    if cfg.settings.orb_enabled && !alarm_ringing
                        && val.get("type").and_then(|v| v.as_str()) == Some("voice_event")
                    {
                        let ev_kind = val.pointer("/event/ev").and_then(|v| v.as_str()).unwrap_or("");
                        if ev_kind == "level" {
                            let v = val.pointer("/event/v").and_then(|x| x.as_u64()).unwrap_or(0);
                            eval_orb(&orb_wv, &json!({ "type": "orb_level", "level": v }));
                        } else if matches!(ev_kind, "final" | "timeout" | "stopped" | "error") {
                            eval_orb(&orb_wv, &json!({ "type": "orb_level", "level": 0 }));
                        }
                    }
                    if val.get("type").and_then(|v| v.as_str()) == Some("ai_plan_result")
                        && val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false)
                    {
                        if let Some(speech) = val.pointer("/plan/reply_speech").and_then(|v| v.as_str()) {
                            let clean_sp = speech.trim();
                            if !clean_sp.is_empty() && cfg.settings.top_hud_enabled {
                                let tone = val.pointer("/plan/tone_style").and_then(|v| v.as_str()).unwrap_or("");
                                if !top_hud_visible {
                                    let (hw, hh) = show_top_hud_overlay_top_right(
                                        top_hud_hwnd,
                                        cfg.settings.hud_offset_x,
                                        cfg.settings.hud_offset_y,
                                    );
                                    let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                                    let _ = top_hud_wv.set_visible(true);
                                    top_hud_visible = true;
                                }
                                let pal = sample_top_right_bg_adaptive_palette();
                                eval_top_hud(&top_hud_wv, &json!({
                                    "type": "hud_palette",
                                    "theme": cfg.settings.top_hud_theme,
                                    "palette": pal,
                                }));
                                eval_top_hud(&top_hud_wv, &json!({
                                    "type": "hud_danmaku",
                                    "speaker": cfg.settings.ai.assistant_name,
                                    "text": clean_sp,
                                    "tone_style": tone,
                                }));
                            }
                        }
                    }
                    eval_voice_overlay(&voice_ov_wv, &val);
                }
                UserEvent::SendToTopHud(val) => {
                    if cfg.settings.top_hud_enabled {
                        if !top_hud_visible {
                            let (hw, hh) = show_top_hud_overlay_top_right(
                                top_hud_hwnd,
                                cfg.settings.hud_offset_x,
                                cfg.settings.hud_offset_y,
                            );
                            let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                            let _ = top_hud_wv.set_visible(true);
                            top_hud_visible = true;
                            eval_top_hud(&top_hud_wv, &json!({ "type": "hud_font", "font_px": cfg.settings.hud_font_px }));
                        }
                        let pal = sample_top_right_bg_adaptive_palette();
                        eval_top_hud(&top_hud_wv, &json!({
                            "type": "hud_palette",
                            "theme": cfg.settings.top_hud_theme,
                            "palette": pal,
                        }));
                        eval_top_hud(&top_hud_wv, &val);
                    }
                }
                UserEvent::VoiceServiceEvent(ev) => {
                    let ev_name = ev.get("ev").and_then(|v| v.as_str()).unwrap_or("");
                    match ev_name {
                        "daemon_ready" => {
                            let mut words = cfg.settings.ai.wake_aliases.clone();
                            if !cfg.settings.ai.assistant_name.trim().is_empty() {
                                words.push(cfg.settings.ai.assistant_name.clone());
                            }
                            voice_ctrl.set_wake_words(&words);
                            if cfg.settings.ai.always_listen_enabled {
                                voice_ctrl.set_watch_mode(true);
                            }
                        }
                        "ambient_level" => {
                            if cfg.settings.orb_enabled {
                                static LAST_ORB_AMBIENT: AtomicU64 = AtomicU64::new(0);
                                let v = ev.get("v").and_then(|x| x.as_u64()).unwrap_or(0);
                                let quantized = if v < 5 { 0 } else { v };
                                let prev = LAST_ORB_AMBIENT.swap(quantized, Ordering::Relaxed);
                                if quantized > 0 || prev > 0 {
                                    eval_orb(&orb_wv, &json!({ "type": "orb_level", "level": quantized }));
                                }
                            }
                        }
                        "alarm_dismiss" => {
                            if alarm_ringing {
                                let _ = proxy.send_event(UserEvent::DismissAlarm);
                            }
                        }
                        "wake_preview" => {
                            if !voice_overlay_open || !mic_duck_flag.load(Ordering::Relaxed) {
                                if !voice_overlay_open {
                                    let fg_now = get_foreground_hwnd_raw();
                                    let on_own_overlay = fg_now == hwnd.0 as isize
                                        || fg_now == orb_hwnd.0 as isize
                                        || fg_now == voice_ov_hwnd.0 as isize
                                        || fg_now == top_hud_hwnd.0 as isize
                                        || fg_now == side_cards_hwnd.0 as isize;
                                    let any_open_browser = browser_wins.iter().any(|b| !is_window_minimized(b.hwnd));
                                    let from_home = is_exact_window_foreground(hwnd)
                                        || (is_deck_raised && !is_pinned_to_bottom() && on_own_overlay)
                                        || is_windows_desktop_foreground()
                                        || (count_open_normal_windows() == 0 && !any_open_browser);
                                    voice_opened_from_home = from_home;
                                    if from_home {
                                        last_fg_before_voice = None;
                                    } else {
                                        last_fg_before_voice = capture_other_foreground_hwnd(voice_ov_hwnd);
                                    }
                                }
                                voice_overlay_open = true;
                                voice_overlay_preview_open = true;
                                voice_overlay_flag.store(true, Ordering::Relaxed);
                                set_raw_escape_enabled(true);
                                eval_home(&home_wv, &json!({ "type": "voice_dim", "on": true }));
                                let (ow, oh) = show_voice_overlay_centered(voice_ov_hwnd, cfg.settings.voice_offset_y);
                                let _ = voice_ov_wv.set_bounds(full_rect(ow.max(520) as u32, oh.max(300) as u32));
                                let _ = voice_ov_wv.set_visible(true);
                                eval_voice_overlay(&voice_ov_wv, &json!({
                                    "type": "overlay_wake_preview",
                                    "assistant_name": cfg.settings.ai.assistant_name,
                                    "style": cfg.settings.voice_style,
                                    "accent": cfg.settings.voice_accent,
                                    "scale_pct": cfg.settings.voice_scale_pct,
                                    "font_px": cfg.settings.voice_font_px,
                                }));
                                if cfg.settings.orb_enabled && !alarm_ringing {
                                    eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": "listening" }));
                                }
                            }
                        }
                        "wake_cancel" => {
                            if voice_overlay_preview_open {
                                voice_overlay_preview_open = false;
                                voice_overlay_open = false;
                                voice_overlay_flag.store(false, Ordering::Relaxed);
                                set_raw_escape_enabled(false);
                                eval_home(&home_wv, &json!({ "type": "voice_dim", "on": false }));
                                eval_voice_overlay(&voice_ov_wv, &json!({ "type": "force_dissolve", "return_focus": false }));
                                if cfg.settings.orb_enabled && !alarm_ringing {
                                    eval_orb(
                                        &orb_wv,
                                        &json!({
                                            "type": "orb_state",
                                            "mode": if cfg.settings.ai.always_listen_enabled { "idle" } else { "paused" }
                                        }),
                                    );
                                }
                            }
                        }
                        "wake_only" => {
                            if voice_overlay_preview_open || (voice_overlay_open && !mic_duck_flag.load(Ordering::Relaxed)) {
                                voice_overlay_preview_open = false;
                                voice_overlay_open = true;
                                voice_overlay_flag.store(true, Ordering::Relaxed);
                                set_raw_escape_enabled(true);
                                eval_home(&home_wv, &json!({ "type": "voice_dim", "on": true }));
                                let (ow, oh) = show_voice_overlay_centered(voice_ov_hwnd, cfg.settings.voice_offset_y);
                                let _ = voice_ov_wv.set_bounds(full_rect(ow.max(520) as u32, oh.max(300) as u32));
                                let _ = voice_ov_wv.set_visible(true);
                                let wake_greeting = build_wake_greeting(&cfg.settings.ai.user_title, now_secs());
                                let spoke = if should_speak_now(&cfg) {
                                    let pack = resolve_voice_pack_for_task(&cfg, "chat");
                                    tts_ctrl.speak_styled(&wake_greeting, &pack.voice, &pack.rate, &pack.pitch, now_secs())
                                } else {
                                    false
                                };
                                eval_voice_overlay(&voice_ov_wv, &json!({
                                    "type": "overlay_open",
                                    "assistant_name": cfg.settings.ai.assistant_name,
                                    "greeting": wake_greeting,
                                    "style": cfg.settings.voice_style,
                                    "accent": cfg.settings.voice_accent,
                                    "scale_pct": cfg.settings.voice_scale_pct,
                                    "font_px": cfg.settings.voice_font_px,
                                }));
                                if spoke {
                                    let p_delayed = proxy.clone();
                                    let vof_check = Arc::clone(&voice_overlay_flag);
                                    thread::spawn(move || {
                                        thread::sleep(Duration::from_millis(380));
                                        if vof_check.load(Ordering::Relaxed) {
                                            let _ = p_delayed.send_event(UserEvent::VoiceOverlayIpc(
                                                json!({ "type": "start_voice_listen" }).to_string(),
                                            ));
                                        }
                                    });
                                } else {
                                    let _ = proxy.send_event(UserEvent::VoiceOverlayIpc(
                                        json!({ "type": "start_voice_listen" }).to_string(),
                                    ));
                                }
                            } else if !voice_overlay_open {
                                let _ = proxy.send_event(UserEvent::VoiceCopilotHotkey);
                            }
                        }
                        "wake_command" => {
                            let cmd_text = ev.get("command").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                            if !cmd_text.is_empty() && (!voice_overlay_open || voice_overlay_preview_open || !mic_duck_flag.load(Ordering::Relaxed)) {
                                let already_preview = voice_overlay_preview_open;
                                voice_overlay_preview_open = false;
                                if !already_preview {
                                    if !voice_overlay_open {
                                        let fg_now = get_foreground_hwnd_raw();
                                        let on_own_overlay = fg_now == hwnd.0 as isize
                                            || fg_now == orb_hwnd.0 as isize
                                            || fg_now == voice_ov_hwnd.0 as isize
                                            || fg_now == top_hud_hwnd.0 as isize
                                            || fg_now == side_cards_hwnd.0 as isize;
                                        let any_open_browser = browser_wins.iter().any(|b| !is_window_minimized(b.hwnd));
                                        let from_home = is_exact_window_foreground(hwnd)
                                            || (is_deck_raised && !is_pinned_to_bottom() && on_own_overlay)
                                            || is_windows_desktop_foreground()
                                            || (count_open_normal_windows() == 0 && !any_open_browser);
                                        voice_opened_from_home = from_home;
                                        if from_home {
                                            last_fg_before_voice = None;
                                        } else {
                                            last_fg_before_voice = capture_other_foreground_hwnd(voice_ov_hwnd);
                                        }
                                    }
                                    voice_overlay_open = true;
                                    voice_overlay_flag.store(true, Ordering::Relaxed);
                                    set_raw_escape_enabled(true);
                                    eval_home(&home_wv, &json!({ "type": "voice_dim", "on": true }));
                                    let (ow, oh) = show_voice_overlay_centered(voice_ov_hwnd, cfg.settings.voice_offset_y);
                                    let _ = voice_ov_wv.set_bounds(full_rect(ow.max(520) as u32, oh.max(300) as u32));
                                    let _ = voice_ov_wv.set_visible(true);
                                }
                                eval_voice_overlay(&voice_ov_wv, &json!({
                                    "type": "overlay_wake_command",
                                    "command": cmd_text,
                                    "style": cfg.settings.voice_style,
                                    "accent": cfg.settings.voice_accent,
                                    "scale_pct": cfg.settings.voice_scale_pct,
                                    "font_px": cfg.settings.voice_font_px,
                                }));
                                if cfg.settings.orb_enabled && !alarm_ringing {
                                    eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": "working" }));
                                }
                            }
                        }
                        _ => {}
                    }
                }
                UserEvent::OrbBgTick(is_light) => {
                    let last_drag_ms = LAST_MOUSE_DRAG_END_MS.load(Ordering::Relaxed);
                    if is_fullscreen_game_active()
                        || is_left_mouse_button_down()
                        || is_foreground_in_movesize()
                        || (last_drag_ms > 0 && raw_monotonic_ms().saturating_sub(last_drag_ms) < 750)
                    {
                        return;
                    }
                    let cur_mon = cursor_monitor_rect();
                    if cur_mon != last_monitor_rect {
                        last_monitor_rect = cur_mon;
                        let _ = proxy.send_event(UserEvent::DisplayChanged);
                    }
                    if cfg.settings.orb_enabled {
                        reassert_overlay_topmost(orb_hwnd);
                        eval_orb(&orb_wv, &json!({ "type": "orb_bg", "is_light_bg": is_light }));
                    }
                    if voice_overlay_open {
                        reassert_overlay_topmost(voice_ov_hwnd);
                    }
                    if side_cards_visible && side_cards_enabled_in_cfg(&cfg) && !side_cards_in_game_hidden && !interstellar_locked && !overview_open {
                        if is_fullscreen_game_active() {
                            side_cards_in_game_hidden = true;
                            side_cards_visible = false;
                            hide_overlay_window(side_cards_hwnd);
                            let _ = side_cards_wv.set_visible(false);
                        } else {
                            reassert_overlay_topmost(side_cards_hwnd);
                        }
                    }
                    if cfg.settings.top_hud_enabled {
                        // Ensure pending todos keep Top-Right HUD visible even when switching into borderless games
                        if !top_hud_visible && cfg.todos.iter().any(|t| !t.done) {
                            let (hw, hh) = show_top_hud_overlay_top_right(
                                top_hud_hwnd,
                                cfg.settings.hud_offset_x,
                                cfg.settings.hud_offset_y,
                            );
                            let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                            let _ = top_hud_wv.set_visible(true);
                            top_hud_visible = true;
                            eval_top_hud(&top_hud_wv, &json!({ "type": "hud_font", "font_px": cfg.settings.hud_font_px }));
                            eval_top_hud(&top_hud_wv, &json!({ "type": "hud_sync_todos", "todos": cfg.todos }));
                        }
                        if top_hud_visible {
                            reassert_overlay_topmost(top_hud_hwnd);
                            let pal = if is_exact_window_foreground(hwnd) {
                                compute_adaptive_hud_palette(14, 18, 28)
                            } else {
                                sample_top_right_bg_adaptive_palette()
                            };
                            eval_top_hud(&top_hud_wv, &json!({
                                "type": "hud_palette",
                                "theme": cfg.settings.top_hud_theme,
                                "palette": pal,
                            }));
                        }
                    }
                }
                UserEvent::WallpaperVideoPause(paused) => {
                    set_home_wallpaper_video_paused(&home_wv, paused);
                }
                UserEvent::SideCardsGameSync(in_game) => {
                    side_cards_in_game_hidden = in_game;
                    if native_alttab_open {
                        return;
                    }
                    if in_game || !side_cards_enabled_in_cfg(&cfg) || interstellar_locked || overview_open {
                        if side_cards_visible {
                            side_cards_visible = false;
                            hide_overlay_window(side_cards_hwnd);
                            let _ = side_cards_wv.set_visible(false);
                        }
                    } else {
                        spawn_running_windows_refresh(
                            proxy.clone(),
                            icons_dir.clone(),
                            browser_windows_payload(&browser_wins),
                        );
                    }
                }
                UserEvent::SideCardsIpc(raw) => {
                    if let Ok(msg) = serde_json::from_str::<Value>(&raw) {
                        if msg.get("type").and_then(|v| v.as_str()) == Some("activate_side_card") {
                            let kind = msg.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                            win_d_snapshot_ext.clear();
                            win_d_snapshot_browsers.clear();
                            if kind == "win" {
                                if let Some(h) = msg.get("hwnd").and_then(|v| v.as_i64()) {
                                    if h != 0 {
                                        win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                        last_stage_restore_at = Instant::now();
                                        let all_wins = snapshot_cached_running_windows();
                                        // Keep other open apps visible on screen so Alt+Tab & clicked apps coexist naturally!
                                        if focus_external_window_with_backdrop(hwnd, h as isize, &all_wins, false) {
                                            is_deck_raised = false;
                                            home_awake_flag.store(false, Ordering::Relaxed);
                                            HOME_AWAKE_MIRROR.store(false, Ordering::Relaxed);
                                            audio_ctrl.set_active(false);
                                            let _ = home_wv.evaluate_script("window.__deckPause && window.__deckPause(true);");
                                            stage_memory.record(StageTarget::ExternalWindow(h as isize), &cfg.settings.active_desktop_id);
                                        } else {
                                            eval_top_hud(
                                                &top_hud_wv,
                                                &json!({
                                                    "type": "hud_push",
                                                    "id": "uipi-sidecard-warn",
                                                    "tag": "🛡",
                                                    "text": "该窗口以管理员权限运行，系统限制非管理员一键拉起",
                                                    "status": "warn",
                                                    "fade_ms": 3400,
                                                }),
                                            );
                                            send_toast(&home_wv, "🛡 该窗口以管理员权限运行，请用 Alt+Tab 或任务栏切换");
                                        }
                                        if side_cards_visible {
                                            reassert_overlay_topmost(side_cards_hwnd);
                                        }
                                    }
                                }
                            } else if kind == "web" {
                                if let Some(wid) = msg.get("win_id").and_then(|v| v.as_u64()) {
                                    if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                        win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                        last_stage_restore_at = Instant::now();
                                        hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                        let _ = show_app_window_fullscreen(bw.hwnd, true);
                                        bw.window.set_focus();
                                        let _ = bw.webview.focus();
                                        stage_memory.record(StageTarget::BuiltinBrowser(wid), &cfg.settings.active_desktop_id);
                                        if side_cards_visible {
                                            reassert_overlay_topmost(side_cards_hwnd);
                                        }
                                    }
                                }
                            } else if kind == "item" {
                                if let Some(iid) = msg.get("item_id").and_then(|v| v.as_str()) {
                                    if let Some(item) = cfg.items.iter().find(|i| i.id == iid).cloned() {
                                        if item.kind == ItemKind::Web {
                                            let target_url = item.last_url.clone().unwrap_or_else(|| item.target.clone());
                                            let _ = proxy.send_event(UserEvent::HomeIpc(
                                                json!({
                                                    "type": "open_web",
                                                    "item_id": item.id,
                                                    "url": target_url,
                                                })
                                                .to_string(),
                                            ));
                                        } else {
                                            let target = item.target.clone();
                                            let args = item.launch_args.clone();
                                            thread::spawn(move || {
                                                let _ = launch_target(&target, args.as_deref());
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                UserEvent::GameWatchSync(want_watch) => {
                    voice_ctrl.set_watch_mode(want_watch);
                    if cfg.settings.orb_enabled && !alarm_ringing && !voice_overlay_open {
                        let mode = if turrets_working {
                            "working"
                        } else if want_watch {
                            "idle"
                        } else {
                            "paused"
                        };
                        eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": mode }));
                    }
                }
                UserEvent::FlushDeferredHomeSync => {
                    if home_awake_flag.load(Ordering::Relaxed) || interstellar_locked {
                        if HOME_STATE_DIRTY.load(Ordering::Relaxed) {
                            sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                        }
                        if HOME_MUSIC_DIRTY.swap(false, Ordering::Relaxed) {
                            if let Ok(g) = last_music_state.read() {
                                if let Some(ref mst) = *g {
                                    eval_home(&home_wv, &json!({
                                        "type": "music_state",
                                        "music": mst,
                                    }));
                                }
                            }
                        }
                    }
                }
                UserEvent::WindowCountChangedRefresh => {
                    // Never drop OS window lifecycle events due to ordinary mouse clicks (like clicking 'X' to close)!
                    // Updating the top-bar JSON list does not touch external window focus or Z-order.
                    if native_alttab_open || is_os_window_movesize_active() {
                        return;
                    }
                    if is_visible && !interstellar_locked && !is_fullscreen_game_active() {
                        spawn_running_windows_refresh(
                            proxy.clone(),
                            icons_dir.clone(),
                            browser_windows_payload(&browser_wins),
                        );
                    }
                }
                UserEvent::PeriodicRefreshWindows => {
                    let last_drag_ms = LAST_MOUSE_DRAG_END_MS.load(Ordering::Relaxed);
                    if is_left_mouse_button_down()
                        || is_foreground_in_movesize()
                        || native_alttab_open
                        || (last_drag_ms > 0 && raw_monotonic_ms().saturating_sub(last_drag_ms) < 750)
                    {
                        return;
                    }
                    let want_sc = side_cards_enabled_in_cfg(&cfg)
                        && !side_cards_in_game_hidden
                        && !interstellar_locked
                        && !overview_open;
                    if (is_visible && is_deck_raised && home_awake_flag.load(Ordering::Relaxed)) || want_sc {
                        spawn_running_windows_refresh(
                            proxy.clone(),
                            icons_dir.clone(),
                            browser_windows_payload(&browser_wins),
                        );
                        periodic_preview_tick = periodic_preview_tick.wrapping_add(1);
                        // Only call PrintWindow when Overview or Side Cards actually need live thumbnails!
                        if (overview_open || (side_cards_visible && want_sc)) && (overview_open || periodic_preview_tick % 6 == 1) {
                            spawn_overview_batch_previews(
                                proxy.clone(),
                                data_dir.clone(),
                                browser_wins.iter().map(|b| (format!("web-{}", b.win_id), b.hwnd.0 as isize)).collect(),
                                0,
                            );
                        }
                    }
                }
                UserEvent::AlarmTriggered(alarm) => {
                    alarm_ringing = true;
                    // 1. STRICT Audio Priority Enforcement: 音响 > 主机扬声器 > 显示器 > 耳机 (even if headphones were active!)
                    let switched_dev = enforce_alarm_audio_priority().ok();
                    let _ = set_master_mute(Some(false));
                    let _ = set_master_volume_percent(58);

                    // 2. Activate bare-phrase voice alarm dismiss ("好了 / shut up / 关闭 / 我知道了")
                    voice_ctrl.set_alarm_ringing(true);

                    // 3. Ensure Cyberus Orb is visible in URGENT ALARM mode (plays melodic cyber-chime loop!)
                    let (_, _, sw, sh) = show_cyberus_orb_in_corner(
                        orb_hwnd,
                        &cfg.settings.orb_corner,
                        cfg.settings.orb_offset_x,
                        cfg.settings.orb_offset_y,
                    );
                    let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                    let _ = orb_wv.set_visible(true);
                    eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": "alarm" }));

                    // 4. Speak crisp alarm alert over forced Speaker/Laptop (NEVER speak dismiss keywords so mic never self-dismisses!)
                    let dev_note = switched_dev
                        .as_ref()
                        .map(|d| format!("（已自动外放至 {}）", d.name))
                        .unwrap_or_default();
                    let spoken = format!(
                        "{}，{}，时间到啦！",
                        cfg.settings.ai.user_title,
                        alarm.label
                    );
                    let pack = resolve_voice_pack_for_task(&cfg, "turret");
                    if cfg.settings.ai.tts_enabled {
                        let _ = tts_ctrl.speak_styled(&spoken, &pack.voice, &pack.rate, &pack.pitch, now_secs());
                    }

                    // 5. Show Top-Right HUD alert banner
                    let (hw, hh) = show_top_hud_overlay_top_right(
                        top_hud_hwnd,
                        cfg.settings.hud_offset_x,
                        cfg.settings.hud_offset_y,
                    );
                    let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                    let _ = top_hud_wv.set_visible(true);
                    top_hud_visible = true;
                    eval_top_hud(&top_hud_wv, &json!({
                        "type": "hud_push",
                        "id": format!("alarm-{}", alarm.id),
                        "tag": "⏰",
                        "text": format!("闹钟响铃：{} {}", alarm.label, dev_note),
                        "status": "running",
                        "fade_ms": 0,
                    }));
                    sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                }
                UserEvent::DismissAlarm => {
                    if alarm_ringing {
                        alarm_ringing = false;
                        voice_ctrl.set_alarm_ringing(false);
                        eval_orb(&orb_wv, &json!({ "type": "orb_stop_alarm_sound" }));
                        if cfg.settings.orb_enabled {
                            let mode = if turrets_working {
                                "working"
                            } else if cfg.settings.ai.always_listen_enabled {
                                "idle"
                            } else {
                                "paused"
                            };
                            eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": mode }));
                        } else {
                            hide_overlay_window(orb_hwnd);
                        }
                        if cfg.settings.top_hud_enabled {
                            eval_top_hud(&top_hud_wv, &json!({
                                "type": "hud_dismiss_prefix",
                                "prefix": "alarm-",
                            }));
                            eval_top_hud(&top_hud_wv, &json!({
                                "type": "hud_push",
                                "id": "alarm-dismissed",
                                "tag": "✓",
                                "text": "闹钟已关闭",
                                "status": "done",
                                "fade_ms": 2200,
                            }));
                        }
                        // Clean any old alarm items out of left todos so dismissed alarms never linger there!
                        let before_len = cfg.todos.len();
                        cfg.todos.retain(|t| !t.text.contains("闹钟"));
                        if cfg.todos.len() != before_len {
                            save_config_async(&config_path, &cfg);
                        }
                        sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                        let pack = resolve_voice_pack_for_task(&cfg, "chat");
                        if should_speak_now(&cfg) {
                            let _ = tts_ctrl.speak_styled("收到，闹钟已经关掉啦。", &pack.voice, &pack.rate, &pack.pitch, now_secs());
                        }
                    }
                }
                UserEvent::OrbIpc(raw) => {
                    if let Ok(msg) = serde_json::from_str::<Value>(&raw) {
                        let mtype = msg.get("type").and_then(|v| v.as_str()).unwrap_or("");
                        match mtype {
                            "orb_hover" => {
                                let hovered = msg.get("hovered").and_then(|v| v.as_bool()).unwrap_or(false);
                                if !hovered {
                                    if top_hud_visible {
                                        eval_top_hud(&top_hud_wv, &json!({ "type": "hud_orb_whisper", "show": false }));
                                    }
                                } else {
                                    let active_task = last_active_turret_text
                                        .read()
                                        .ok()
                                        .map(|g| g.clone())
                                        .unwrap_or_default();
                                    let music_info = last_music_state
                                        .read()
                                        .ok()
                                        .and_then(|g| {
                                            g.as_ref().and_then(|m| {
                                                if m.get("active").and_then(|x| x.as_bool()).unwrap_or(false)
                                                    && m.get("playing").and_then(|x| x.as_bool()).unwrap_or(false)
                                                {
                                                    let t = m.get("title").and_then(|x| x.as_str()).unwrap_or("");
                                                    if !t.is_empty() { Some(format!("《{}》", t)) } else { None }
                                                } else {
                                                    None
                                                }
                                            })
                                        })
                                        .unwrap_or_default();
                                    let sig = format!("{}|{}", active_task, music_info);
                                    let now = now_secs();
                                    let cached = orb_whisper_cache
                                        .read()
                                        .ok()
                                        .and_then(|g| {
                                            if !g.2.is_empty() && g.1 == sig && now.saturating_sub(g.0) < 600 {
                                                Some(g.2.clone())
                                            } else {
                                                None
                                            }
                                        });
                                    if let Some(txt) = cached {
                                        let _ = proxy.send_event(UserEvent::SendToTopHud(json!({
                                            "type": "hud_orb_whisper",
                                            "show": true,
                                            "text": txt,
                                        })));
                                    } else {
                                        let api_key = load_api_key(&data_dir);
                                        let base_url = cfg.settings.ai.api_base_url.clone();
                                        let model = cfg.settings.ai.model.clone();
                                        let aname = cfg.settings.ai.assistant_name.clone();
                                        let utitle = cfg.settings.ai.user_title.clone();
                                        let cache_ref = Arc::clone(&orb_whisper_cache);
                                        let p = proxy.clone();
                                        thread::spawn(move || {
                                            if let Some(txt) = fetch_orb_ai_whisper(
                                                &base_url,
                                                &api_key,
                                                &model,
                                                &aname,
                                                &utitle,
                                                &active_task,
                                                &music_info,
                                            ) {
                                                if let Ok(mut g) = cache_ref.write() {
                                                    *g = (now_secs(), sig, txt.clone());
                                                }
                                                let _ = p.send_event(UserEvent::SendToTopHud(json!({
                                                    "type": "hud_orb_whisper",
                                                    "show": true,
                                                    "text": txt,
                                                })));
                                            }
                                        });
                                    }
                                }
                            }
                            "orb_wake_voice" => {
                                let _ = proxy.send_event(UserEvent::VoiceCopilotHotkey);
                            }
                            "orb_dismiss_alarm" => {
                                let _ = proxy.send_event(UserEvent::DismissAlarm);
                            }
                            "orb_toggle_tts" => {
                                let next = !cfg.settings.ai.tts_enabled;
                                cfg.settings.ai.tts_enabled = next;
                                if !next {
                                    cfg.settings.top_hud_enabled = true;
                                    tts_duck_flag.store(false, Ordering::Relaxed);
                                    eval_home(&home_wv, &json!({ "type": "stop_tts" }));
                                    if !mic_duck_flag.load(Ordering::Relaxed) {
                                        let _ = duck_other_app_audio(false, 1.0);
                                    }
                                }
                                save_config_async(&config_path, &cfg);
                                let _ = proxy.send_event(UserEvent::SendToTopHud(json!({
                                    "type": "hud_push",
                                    "id": "tts-mute-toggle",
                                    "tag": if next { "🔊" } else { "🔇" },
                                    "text": if next { "语音播报已恢复" } else { "语音播报已静音 · 仅右上角静默展示" },
                                    "status": "done",
                                    "fade_ms": 3400,
                                })));
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            }
                            "orb_toggle_watch" => {
                                let next = !cfg.settings.ai.always_listen_enabled;
                                cfg.settings.ai.always_listen_enabled = next;
                                always_listen_shared.store(next, Ordering::Relaxed);
                                voice_ctrl.set_watch_mode(next);
                                save_config_async(&config_path, &cfg);
                                eval_orb(&orb_wv, &json!({
                                    "type": "orb_state",
                                    "mode": if next { "idle" } else { "paused" },
                                }));
                                if cfg.settings.top_hud_enabled {
                                    let (hw, hh) = show_top_hud_overlay_top_right(
                                        top_hud_hwnd,
                                        cfg.settings.hud_offset_x,
                                        cfg.settings.hud_offset_y,
                                    );
                                    let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                                    let _ = top_hud_wv.set_visible(true);
                                    top_hud_visible = true;
                                    eval_top_hud(&top_hud_wv, &json!({
                                        "type": "hud_push",
                                        "id": "watch-toggle",
                                        "tag": "🎙",
                                        "text": if next { "赛博斯常驻唤醒：已开启（喊「赛博斯」即响应）" } else { "赛博斯常驻唤醒：已暂停（按 Alt+V 仍可用）" },
                                        "status": "done",
                                        "fade_ms": 3200,
                                    }));
                                }
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            }
                            "orb_drag_move" => {
                                let _ = drag_cyberus_orb_to_cursor(orb_hwnd);
                            }
                            "orb_drag_end" => {
                                let (corner, ox, oy) = persist_cyberus_orb_position_from_hwnd(orb_hwnd);
                                cfg.settings.orb_corner = corner.clone();
                                cfg.settings.orb_offset_x = ox;
                                cfg.settings.orb_offset_y = oy;
                                if let Ok(mut g) = orb_corner_shared.write() {
                                    *g = corner.clone();
                                }
                                save_config_async(&config_path, &cfg);
                                eval_orb(&orb_wv, &json!({ "type": "orb_bg", "is_light_bg": sample_corner_is_light_bg(&corner) }));
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            }
                            "orb_cycle_corner" => {
                                let next_corner = match cfg.settings.orb_corner.as_str() {
                                    "bottom_right" => "bottom_left",
                                    "bottom_left" => "top_left",
                                    "top_left" => "top_right",
                                    _ => "bottom_right",
                                };
                                cfg.settings.orb_corner = next_corner.to_string();
                                if let Ok(mut g) = orb_corner_shared.write() {
                                    *g = next_corner.to_string();
                                }
                                save_config_async(&config_path, &cfg);
                                let (_, _, sw, sh) = show_cyberus_orb_in_corner(
                                    orb_hwnd,
                                    next_corner,
                                    cfg.settings.orb_offset_x,
                                    cfg.settings.orb_offset_y,
                                );
                                let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                                eval_orb(&orb_wv, &json!({ "type": "orb_bg", "is_light_bg": sample_corner_is_light_bg(next_corner) }));
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            }
                            _ => {}
                        }
                        if matches!(
                            mtype,
                            "orb_drag_end" | "orb_toggle_tts" | "orb_toggle_watch" | "orb_cycle_corner" | "orb_dismiss_alarm"
                        ) && is_deck_raised
                            && !is_pinned_to_bottom()
                            && get_foreground_hwnd_raw() == orb_hwnd.0 as isize
                        {
                            last_raised_at = Instant::now();
                            window.set_focus();
                            let _ = home_wv.focus();
                        }
                    }
                }
                UserEvent::TopHudIpc(raw) => {
                    if let Ok(msg) = serde_json::from_str::<Value>(&raw) {
                        if msg.get("type").and_then(|v| v.as_str()) == Some("top_hud_idle") {
                            top_hud_visible = false;
                            hide_overlay_window(top_hud_hwnd);
                        }
                    }
                }
                UserEvent::VoiceOverlayIpc(raw) => {
                    if let Ok(msg) = serde_json::from_str::<Value>(&raw) {
                        let mtype = msg.get("type").and_then(|v| v.as_str()).unwrap_or("");
                        match mtype {
                            "voice_overlay_closed" => {
                                let was_ov_fg = is_exact_window_foreground(voice_ov_hwnd);
                                voice_overlay_open = false;
                                voice_overlay_preview_open = false;
                                voice_overlay_flag.store(false, Ordering::Relaxed);
                                set_raw_escape_enabled(false);
                                eval_home(&home_wv, &json!({ "type": "voice_dim", "on": false }));
                                voice_ctrl.stop();
                                mic_duck_flag.store(false, Ordering::Relaxed);
                                if !tts_duck_flag.load(Ordering::Relaxed) {
                                    let _ = duck_other_app_audio(false, 1.0);
                                }
                                hide_overlay_window(voice_ov_hwnd);
                                let _ = voice_ov_wv.set_visible(false);
                                if cfg.settings.orb_enabled && !alarm_ringing {
                                    let mode = if turrets_working {
                                        "working"
                                    } else if cfg.settings.ai.always_listen_enabled {
                                        "idle"
                                    } else {
                                        "paused"
                                    };
                                    eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": mode }));
                                }
                                let want_return = msg.get("return_focus").and_then(|v| v.as_bool()).unwrap_or(true);
                                let from_home = voice_opened_from_home;
                                voice_opened_from_home = false;
                                if want_return && was_ov_fg {
                                    if from_home {
                                        last_raised_at = Instant::now();
                                        window.set_focus();
                                        let _ = home_wv.focus();
                                    } else if last_fg_before_voice.is_some() {
                                        handoff_focus_away_from(voice_ov_hwnd, last_fg_before_voice);
                                    }
                                }
                            }
                            "overlay_style_pick" => {
                                if let Some(st) = msg.get("style").and_then(|v| v.as_str()) {
                                    if matches!(st, "prism" | "orb" | "minimal" | "hacker") {
                                        cfg.settings.voice_style = st.to_string();
                                        save_config_async(&config_path, &cfg);
                                        sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                    }
                                }
                            }
                            "start_voice_listen" => {
                                mic_duck_flag.store(true, Ordering::Relaxed);
                                if cfg.settings.audio_duck_enabled {
                                    let _ = duck_other_app_audio(true, 0.16);
                                }
                                let p = proxy.clone();
                                let vof = Arc::clone(&voice_overlay_flag);
                                let mdf = Arc::clone(&mic_duck_flag);
                                let tdf = Arc::clone(&tts_duck_flag);
                                voice_ctrl.start(&data_dir, move |ev| {
                                    let ev_name = ev.get("ev").and_then(|v| v.as_str()).unwrap_or("");
                                    if matches!(ev_name, "final" | "timeout" | "stopped" | "error") {
                                        mdf.store(false, Ordering::Relaxed);
                                        if !tdf.load(Ordering::Relaxed) {
                                            let _ = duck_other_app_audio(false, 1.0);
                                        }
                                    }
                                    let payload = json!({ "type": "voice_event", "event": ev });
                                    if vof.load(Ordering::Relaxed) {
                                        let _ = p.send_event(UserEvent::SendToVoiceOverlay(payload));
                                    } else {
                                        let _ = p.send_event(UserEvent::SendToHome(payload));
                                    }
                                });
                            }
                            "stop_voice_listen" => {
                                voice_ctrl.stop();
                                mic_duck_flag.store(false, Ordering::Relaxed);
                                if !tts_duck_flag.load(Ordering::Relaxed) {
                                    let _ = duck_other_app_audio(false, 1.0);
                                }
                            }
                            "overlay_ai_plan" => {
                                let user_text = msg.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                                let req_id = msg.get("req_id").and_then(|v| v.as_u64()).unwrap_or(0);
                                if user_text.is_empty()
                                    || is_ambient_noise_utterance(&user_text)
                                    || is_self_wake_greeting_echo(&user_text, &cfg.settings.ai.user_title)
                                {
                                    eval_voice_overlay(&voice_ov_wv, &json!({ "type": "force_dissolve", "return_focus": true }));
                                    return;
                                }
                                let history: Vec<ChatTurn> = msg
                                    .get("history")
                                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                                    .unwrap_or_default();
                                let is_music_active = last_music_state
                                    .read()
                                    .ok()
                                    .and_then(|g| {
                                        g.as_ref().map(|v| {
                                            v.get("active").and_then(|x| x.as_bool()).unwrap_or(false)
                                                && v.get("playing").and_then(|x| x.as_bool()).unwrap_or(false)
                                        })
                                    })
                                    .unwrap_or(false);
                                if let Some(mut fast_plan) = try_fast_local_intent_with_context(&user_text, &history, &cfg, is_music_active) {
                                    let mut task_kind = "chat";
                                    if fast_plan.plan_steps.first().map(|s| s.tool.as_str()) == Some("query_turrets") {
                                        task_kind = "turret";
                                        let turrets = get_cached_live_turrets(&data_dir);
                                        let pack = resolve_voice_pack_for_task(&cfg, "turret");
                                        fast_plan.reply_speech = build_turret_status_briefing(&turrets, &pack);
                                        // Keep overlay open slightly longer for war-room briefing + follow-up turret fire!
                                        fast_plan.auto_execute = false;
                                        fast_plan.plan_steps.clear();
                                        let _ = proxy.send_event(UserEvent::SendToHome(json!({
                                            "type": "turret_telemetry",
                                            "turrets": turrets,
                                        })));
                                    }
                                    last_detected_tone = fast_plan.tone_style.clone();
                                    let switched_pack = fast_plan
                                        .plan_steps
                                        .iter()
                                        .find(|s| s.tool == "switch_voice_pack")
                                        .and_then(|s| s.args.get("pack_id").and_then(|v| v.as_str()));
                                    if should_speak_now(&cfg) && !fast_plan.reply_speech.trim().is_empty() {
                                        tts_duck_flag.store(true, Ordering::Relaxed);
                                        if cfg.settings.audio_duck_enabled {
                                            let _ = duck_other_app_audio(true, 0.16);
                                        }
                                        let (v, r, p_hz) = resolve_tts_for_plan(&cfg, &fast_plan, task_kind);
                                        let _ = tts_ctrl.speak_styled_for_pack(&fast_plan.reply_speech, &v, &r, &p_hz, switched_pack, now_secs());
                                    }
                                    if !fast_plan.reply_speech.trim().is_empty() && cfg.settings.top_hud_enabled {
                                        if !top_hud_visible {
                                            let (hw, hh) = show_top_hud_overlay_top_right(
                                                top_hud_hwnd,
                                                cfg.settings.hud_offset_x,
                                                cfg.settings.hud_offset_y,
                                            );
                                            let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                                            let _ = top_hud_wv.set_visible(true);
                                            top_hud_visible = true;
                                        }
                                        let pal = sample_top_right_bg_adaptive_palette();
                                        eval_top_hud(&top_hud_wv, &json!({
                                            "type": "hud_palette",
                                            "theme": cfg.settings.top_hud_theme,
                                            "palette": pal,
                                        }));
                                        eval_top_hud(&top_hud_wv, &json!({
                                            "type": "hud_danmaku",
                                            "speaker": cfg.settings.ai.assistant_name,
                                            "text": fast_plan.reply_speech,
                                            "tone_style": fast_plan.tone_style.as_deref().unwrap_or(""),
                                        }));
                                    }
                                    eval_voice_overlay(
                                        &voice_ov_wv,
                                        &json!({
                                            "type": "ai_plan_result",
                                            "ok": true,
                                            "plan": fast_plan,
                                            "req_id": req_id,
                                        }),
                                    );
                                    return;
                                }
                                let api_key = load_api_key(&data_dir);
                                let base_url = cfg.settings.ai.api_base_url.clone();
                                let model = cfg.settings.ai.model.clone();
                                let cfg_clone = cfg.clone();
                                let ddir_ov = data_dir.clone();
                                let p = proxy.clone();
                                let ic = icons_dir.clone();
                                let tts_ov = tts_ctrl.clone();
                                let media_lines = collect_live_media_context_lines(&last_music_state, &browser_wins);
                                thread::spawn(move || {
                                    let mut rtitles = media_lines;
                                    for w in list_running_windows(&ic) {
                                        rtitles.push(format!("{}({})", w.title, w.process_name));
                                    }
                                    let turrets_txt = if mentions_coding_or_turret_context(&user_text) {
                                        format_turrets_for_prompt(&get_cached_live_turrets(&ddir_ov))
                                    } else {
                                        String::new()
                                    };
                                    match request_ai_plan(&base_url, &api_key, &model, &user_text, &history, None, &cfg_clone, &rtitles, &turrets_txt) {
                                        Ok(plan) => {
                                            let allow_tts = cfg_clone.settings.ai.tts_enabled
                                                && !(cfg_clone.settings.ai.mute_tts_in_game
                                                    && is_fullscreen_game_active());
                                            if allow_tts && !plan.reply_speech.trim().is_empty() {
                                                let switched_pack = plan
                                                    .plan_steps
                                                    .iter()
                                                    .find(|s| s.tool == "switch_voice_pack")
                                                    .and_then(|s| s.args.get("pack_id").and_then(|v| v.as_str()));
                                                let (v, r, p_hz) = resolve_tts_for_plan(&cfg_clone, &plan, "chat");
                                                let _ = tts_ov.speak_styled_for_pack(&plan.reply_speech, &v, &r, &p_hz, switched_pack, now_secs());
                                            }
                                            let _ = p.send_event(UserEvent::SendToVoiceOverlay(json!({
                                                "type": "ai_plan_result",
                                                "ok": true,
                                                "plan": plan,
                                                "req_id": req_id,
                                            })));
                                        }
                                        Err(err) => {
                                            let _ = p.send_event(UserEvent::SendToVoiceOverlay(json!({
                                                "type": "ai_plan_result",
                                                "ok": false,
                                                "error": err,
                                                "req_id": req_id,
                                            })));
                                        }
                                    }
                                });
                            }
                            "overlay_ai_execute" => {
                                let steps = msg.get("steps").cloned().unwrap_or_else(|| json!([]));
                                let task_title = msg.get("task_title").and_then(|v| v.as_str()).unwrap_or("语音指令").to_string();
                                let reply_speech = msg.get("reply_speech").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                let already_spoke = msg.get("already_spoke").and_then(|v| v.as_bool()).unwrap_or(!reply_speech.is_empty());
                                let jid = now_secs();
                                let is_async_ov = steps
                                    .as_array()
                                    .map(|arr| {
                                        arr.iter().any(|s| {
                                            matches!(
                                                s.get("tool").and_then(|t| t.as_str()).unwrap_or(""),
                                                "delegate_to_antigravity" | "fire_turret" | "self_dev_modify" | "gui_operate" | "run_script_tool"
                                            )
                                        })
                                    })
                                    .unwrap_or(false);
                                // Immediately reflect on Top-Right HUD: async tasks stay compact & persistent until done!
                                if cfg.settings.top_hud_enabled {
                                    if !top_hud_visible {
                                        let (hw, hh) = show_top_hud_overlay_top_right(
                                            top_hud_hwnd,
                                            cfg.settings.hud_offset_x,
                                            cfg.settings.hud_offset_y,
                                        );
                                        let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                                        let _ = top_hud_wv.set_visible(true);
                                        top_hud_visible = true;
                                    }
                                    let pal = sample_top_right_bg_adaptive_palette();
                                    eval_top_hud(&top_hud_wv, &json!({
                                        "type": "hud_palette",
                                        "theme": cfg.settings.top_hud_theme,
                                        "palette": pal,
                                    }));
                                    eval_top_hud(&top_hud_wv, &json!({
                                        "type": "hud_push",
                                        "id": format!("job-{}", jid),
                                        "tag": if is_async_ov { "λ" } else { "⚡" },
                                        "text": if is_async_ov { task_title.clone() } else if !reply_speech.is_empty() { reply_speech } else { task_title.clone() },
                                        "status": if is_async_ov { "running" } else { "done" },
                                        "fade_ms": if is_async_ov { 0 } else { 4200 },
                                    }));
                                }
                                let tone_arg = msg
                                    .get("tone_style")
                                    .and_then(|v| v.as_str())
                                    .filter(|s| !s.trim().is_empty())
                                    .map(|s| s.to_string())
                                    .or_else(|| last_detected_tone.clone());
                                let _ = proxy.send_event(UserEvent::HomeIpc(
                                    json!({
                                        "type": "ai_execute_plan",
                                        "steps": steps,
                                        "task_title": task_title,
                                        "job_id": jid,
                                        "already_spoke": already_spoke,
                                        "tone_style": tone_arg,
                                    })
                                    .to_string(),
                                ));
                            }
                            _ => {}
                        }
                    }
                }
                UserEvent::AudioFrame(f) => {
                    let js = format!(
                        "window.__onAudioFrame&&window.__onAudioFrame({:.3},{:.3},{:.3},{:.3},{:.3});",
                        f.bass, f.mid, f.high, f.pitch, f.beat
                    );
                    let _ = home_wv.evaluate_script(&js);
                }
                UserEvent::NavigateContentInPlace(wid, url) => {
                    if let Some(bw) = browser_wins.iter_mut().find(|b| b.win_id == wid) {
                        bw.url = url.clone();
                        let _ = bw.webview.load_url(&url);
                    }
                }
                UserEvent::ApplyRescannedGames(games) => {
                    let added = merge_scanned_games(&mut cfg, games);
                    save_config_async(&config_path, &cfg);
                    if let Ok(mut roots) = allow_roots.write() {
                        *roots = collect_allow_roots(&cfg, &data_dir);
                    }
                    sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                    send_toast(&home_wv, &format!("游戏库扫描完成，新增 {} 款游戏", added));
                }
                UserEvent::ApplyBookmarkImports(items) => {
                    let mut count = 0usize;
                    for item in items {
                        if !cfg.items.iter().any(|e| e.target.eq_ignore_ascii_case(&item.target)) {
                            cfg.items.insert(0, item);
                            count += 1;
                        }
                    }
                    save_config_async(&config_path, &cfg);
                    if let Ok(mut roots) = allow_roots.write() {
                        *roots = collect_allow_roots(&cfg, &data_dir);
                    }
                    sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                    send_toast(&home_wv, &format!("成功导入 {} 个网址并补全封面！", count));
                }
                UserEvent::ContentIpc(wid, body) => {
                    let Ok(msg) = serde_json::from_str::<Value>(&body) else { return };
                    let kind = msg.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    match kind {
                        "return_home" => {
                            if let Some(bw) = browser_wins.iter_mut().find(|b| b.win_id == wid) {
                                if let Some(u) = msg.get("url").and_then(|v| v.as_str()) {
                                    if is_safe_http_url(u) {
                                        bw.url = u.to_string();
                                        if !bw.incognito {
                                            if let Some(it) = cfg.items.iter_mut().find(|i| i.id == bw.item_id) {
                                                it.last_url = Some(u.to_string());
                                                save_config_async(&config_path, &cfg);
                                            }
                                        }
                                    }
                                }
                                let _ = bw.webview.evaluate_script("window.__imdeckPauseMedia && window.__imdeckPauseMedia();");
                                minimize_window(bw.hwnd);
                            }
                            show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                            sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            spawn_running_windows_refresh(
                                proxy.clone(),
                                icons_dir.clone(),
                                browser_windows_payload(&browser_wins),
                            );
                        }
                        "open_in_edge_app" => {
                            let u_opt = msg.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let bw_incog = browser_wins
                                .iter()
                                .find(|b| b.win_id == wid)
                                .map(|b| b.incognito)
                                .unwrap_or(false)
                                || cfg.settings.browser_incognito_mode;
                            if launch_url_in_edge_app(&u_opt, bw_incog) {
                                if let Some(pos) = browser_wins.iter().position(|b| b.win_id == wid) {
                                    let _ = browser_wins.remove(pos);
                                }
                                has_open_web_shared.store(!browser_wins.is_empty(), Ordering::Relaxed);
                                spawn_running_windows_refresh(
                                    proxy.clone(),
                                    icons_dir.clone(),
                                    browser_windows_payload(&browser_wins),
                                );
                            }
                        }
                        "close_self" => {
                            if let Some(pos) = browser_wins.iter().position(|b| b.win_id == wid) {
                                let removed = browser_wins.remove(pos);
                                if !removed.incognito {
                                    let u_opt = msg.get("url").and_then(|v| v.as_str()).unwrap_or(&removed.url);
                                    if is_safe_http_url(u_opt) {
                                        if let Some(it) = cfg.items.iter_mut().find(|i| i.id == removed.item_id) {
                                            it.last_url = Some(u_opt.to_string());
                                            save_config_async(&config_path, &cfg);
                                        }
                                    }
                                }
                            }
                            has_open_web_shared.store(!browser_wins.is_empty(), Ordering::Relaxed);
                            show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                            spawn_running_windows_refresh(
                                proxy.clone(),
                                icons_dir.clone(),
                                browser_windows_payload(&browser_wins),
                            );
                        }
                        "web_url_changed" => {
                            if let Some(u) = msg.get("url").and_then(|v| v.as_str()) {
                                if is_safe_http_url(u) {
                                    let page_title = msg.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
                                    let mut item_id = String::new();
                                    let mut bw_incog = false;
                                    if let Some(bw) = browser_wins.iter_mut().find(|b| b.win_id == wid) {
                                        bw.url = u.to_string();
                                        item_id = bw.item_id.clone();
                                        bw_incog = bw.incognito;
                                        if !page_title.is_empty() {
                                            let display_title = if bw.incognito && !page_title.starts_with("🕶") {
                                                format!("🕶 {}", page_title)
                                            } else {
                                                page_title.to_string()
                                            };
                                            bw.title = display_title.clone();
                                            bw.window.set_title(&display_title);
                                        }
                                    }
                                    if !bw_incog {
                                        if let Some(it) = cfg.items.iter_mut().find(|i| i.id == item_id) {
                                            it.last_url = Some(u.to_string());
                                        }
                                        record_recent_visit(&mut cfg, &item_id, page_title, u);
                                        sync_last_open_webs(&mut cfg, &browser_wins);
                                        let evicted = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
                                        save_config_async(&config_path, &cfg);
                                        if !evicted.is_empty() {
                                            eval_home(&home_wv, &json!({ "type": "todo_evict_anim", "evicted": evicted }));
                                        }
                                        sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                        if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                            push_recent_to_content(&bw.webview, &cfg.recent_visits);
                                        }
                                    }
                                    spawn_running_windows_refresh(
                                        proxy.clone(),
                                        icons_dir.clone(),
                                        browser_windows_payload(&browser_wins),
                                    );
                                }
                            }
                        }
                        "request_recent" => {
                            if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                if bw.incognito {
                                    let _ = bw.webview.evaluate_script(
                                        "window.__imdeckSetIncognito && window.__imdeckSetIncognito(true);",
                                    );
                                } else {
                                    push_recent_to_content(&bw.webview, &cfg.recent_visits);
                                }
                            }
                        }
                        "web_open_recent" => {
                            if let Some(u) = msg.get("url").and_then(|v| v.as_str()) {
                                if is_safe_http_url(u) {
                                    if let Some(bw) = browser_wins.iter_mut().find(|b| b.win_id == wid) {
                                        bw.url = u.to_string();
                                        let _ = bw.webview.load_url(u);
                                    }
                                }
                            }
                        }
                        "web_nav" => {
                            if msg.get("action").and_then(|v| v.as_str()) == Some("external") {
                                if let Some(u) = msg.get("url").and_then(|v| v.as_str()) {
                                    if is_safe_http_url(u) {
                                        let _ = launch_target(u, None);
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                UserEvent::HomeIpc(body) => {
                    let Ok(msg) = serde_json::from_str::<Value>(&body) else { return };
                    let kind = msg.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    match kind {
                        "init" => {
                            let deck_paused_now = !is_deck_raised && !interstellar_locked;
                            let wp_paused_now = deck_paused_now
                                && (!cfg.settings.desktop_mode
                                    || is_fullscreen_game_active()
                                    || is_monitor_fully_occluded_by_external_app(hwnd));
                            let _ = home_wv.evaluate_script(if deck_paused_now {
                                "window.__deckPause && window.__deckPause(true);"
                            } else {
                                "window.__deckPause && window.__deckPause(false);"
                            });
                            set_home_wallpaper_video_paused(&home_wv, wp_paused_now);
                            sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                            let (dw, dh, dhz) = current_display_mode_brief();
                            eval_home(&home_wv, &json!({
                                "type": "display_mode_badge",
                                "width": dw,
                                "height": dh,
                                "hz": dhz,
                            }));
                            eval_home(&home_wv, &json!({
                                "type": "system_status",
                                "status": query_deck_system_status(),
                            }));
                            eval_home(&home_wv, &json!({
                                "type": "music_scope_state",
                                "summary": get_active_music_scope_summary(),
                            }));
                            if let Ok(g) = last_music_state.read() {
                                if let Some(ref mst) = *g {
                                    eval_home(&home_wv, &json!({
                                        "type": "music_state",
                                        "music": mst,
                                    }));
                                }
                            }
                            spawn_running_windows_refresh(
                                proxy.clone(),
                                icons_dir.clone(),
                                browser_windows_payload(&browser_wins),
                            );
                        }
                        "scan_wallpapers" => {
                            let p = proxy.clone();
                            thread::spawn(move || {
                                let wps = scan_wallpaper_engine_library();
                                let has_we = find_wallpaper_engine_exe().is_some();
                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                    "type": "wallpapers_result",
                                    "wallpapers": wps,
                                    "has_we": has_we,
                                })));
                            });
                        }
                        "apply_we_scene" => {
                            let proj = msg.get("project_json").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let title = msg.get("title").and_then(|v| v.as_str()).unwrap_or("动态场景壁纸").to_string();
                            if !proj.is_empty() {
                                if let Some(we_exe) = find_wallpaper_engine_exe() {
                                    let _ = std::process::Command::new(&we_exe)
                                        .args(["-control", "openWallpaper", "-file", &proj])
                                        .spawn();
                                    send_toast(&home_wv, &format!("已通过 Wallpaper Engine 切换场景：{}", title));
                                } else {
                                    send_toast(&home_wv, "未找到 wallpaper64.exe，视频/网页壁纸可直接内置播放");
                                }
                            }
                        }
                        "set_lockscreen_file" => {
                            let raw_path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            if !raw_path.is_empty() {
                                let p_res = proxy.clone();
                                let ddir = data_dir.clone();
                                send_toast(&home_wv, "🔒 正在写入 Windows 系统锁屏壁纸...");
                                thread::spawn(move || {
                                    let msg_text = match set_windows_lockscreen_wallpaper(Path::new(&raw_path), &ddir) {
                                        Ok(_) => "🔒 已设为 Windows 系统锁屏壁纸（按 Win+L 即可查看）".to_string(),
                                        Err(e) => format!("⚠ {}", e),
                                    };
                                    let _ = p_res.send_event(UserEvent::SendToHome(json!({
                                        "type": "toast",
                                        "message": msg_text,
                                    })));
                                });
                            }
                        }
                        "set_lockscreen_image_data" => {
                            let data_url = msg.get("data_url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if !data_url.is_empty() {
                                let p_res = proxy.clone();
                                let ddir = data_dir.clone();
                                send_toast(&home_wv, "📸 正在保存 4K 画面并设为系统锁屏壁纸...");
                                thread::spawn(move || {
                                    let res = decode_base64_data_url(&data_url).and_then(|(ext, bytes)| {
                                        let assets = ddir.join("assets");
                                        let _ = std::fs::create_dir_all(&assets);
                                        let tmp_file = assets.join(format!("lockscreen_capture.{}", ext));
                                        std::fs::write(&tmp_file, &bytes)
                                            .map_err(|e| format!("写入截图失败: {}", e))?;
                                        set_windows_lockscreen_wallpaper(&tmp_file, &ddir)
                                    });
                                    let msg_text = match res {
                                        Ok(_) => "🔒 已将当前 4K 壁纸画面设为 Windows 锁屏壁纸（按 Win+L 查看）".to_string(),
                                        Err(e) => format!("⚠ {}", e),
                                    };
                                    let _ = p_res.send_event(UserEvent::SendToHome(json!({
                                        "type": "toast",
                                        "message": msg_text,
                                    })));
                                });
                            }
                        }
                        "open_lockscreen_settings" => {
                            let _ = std::process::Command::new("cmd")
                                .args(["/c", "start", "", "ms-settings:lockscreen"])
                                .spawn();
                        }
                        "open_voice_overlay" => {
                            let _ = proxy.send_event(UserEvent::VoiceCopilotHotkey);
                        }
                        "enter_interstellar_lock" => {
                            let _ = proxy.send_event(UserEvent::InterstellarLockHotkey);
                        }
                        "unlock_interstellar_lock" => {
                            let pin = msg.get("pin").and_then(|v| v.as_str()).unwrap_or("");
                            let ok = match cfg.settings.lock_pin_hash.as_deref() {
                                Some(expected) if !expected.is_empty() => verify_lock_pin(pin, expected),
                                _ => true,
                            };
                            if ok {
                                interstellar_locked = false;
                                INTERSTELLAR_LOCKED_MIRROR.store(false, Ordering::Relaxed);
                                set_interstellar_lock_topmost(hwnd, false);
                                if cfg.settings.orb_enabled {
                                    let (_, _, sw, sh) = show_cyberus_orb_in_corner(
                                        orb_hwnd,
                                        &cfg.settings.orb_corner,
                                        cfg.settings.orb_offset_x,
                                        cfg.settings.orb_offset_y,
                                    );
                                    let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                                    let _ = orb_wv.set_visible(true);
                                }
                                eval_home(&home_wv, &json!({ "type": "interstellar_unlock_result", "ok": true }));
                                if side_cards_enabled_in_cfg(&cfg) && !is_fullscreen_game_active() {
                                    side_cards_in_game_hidden = false;
                                    spawn_running_windows_refresh(
                                        proxy.clone(),
                                        icons_dir.clone(),
                                        browser_windows_payload(&browser_wins),
                                    );
                                }
                            } else {
                                eval_home(&home_wv, &json!({ "type": "interstellar_unlock_result", "ok": false, "error": "密码错误，请重试" }));
                            }
                        }
                        "set_lock_pin" => {
                            let pin = msg.get("pin").and_then(|v| v.as_str()).unwrap_or("");
                            match hash_lock_pin(pin) {
                                Ok(hashed) => {
                                    cfg.settings.lock_pin_hash = Some(hashed);
                                    save_config_async(&config_path, &cfg);
                                    sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                                    send_toast(&home_wv, "🔐 星际锁屏密码已设置（按 Alt+L 即可体验）");
                                }
                                Err(e) => {
                                    send_toast(&home_wv, &format!("⚠ {}", e));
                                }
                            }
                        }
                        "clear_lock_pin" => {
                            cfg.settings.lock_pin_hash = None;
                            save_config_async(&config_path, &cfg);
                            sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                            send_toast(&home_wv, "✨ 已取消星际锁屏密码（改为一键跃迁解锁）");
                        }
                        "preview_boot_warp" => {
                            ensure_desktop_backdrop_visible(hwnd);
                            set_home_wallpaper_video_paused(&home_wv, false);
                            show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                            raise_deck_above_lingering_windows(hwnd);
                            eval_home(&home_wv, &json!({
                                "type": "play_interstellar_boot",
                                "mode": "preview",
                            }));
                        }
                        "set_lock_wallpaper" => {
                            let path_opt = msg.get("path").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(|s| s.to_string());
                            let kind = msg.get("kind").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let sync_win = msg.get("sync_windows").and_then(|v| v.as_bool()).unwrap_or(false);
                            cfg.settings.lock_wallpaper_path = path_opt.clone();
                            cfg.settings.lock_wallpaper_kind = if path_opt.is_some() { kind } else { String::new() };
                            if let Ok(mut w) = allow_roots.write() {
                                *w = collect_allow_roots(&cfg, &data_dir);
                            }
                            save_config_async(&config_path, &cfg);
                            sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                            if sync_win {
                                if let Some(ref p) = path_opt {
                                    let p_res = proxy.clone();
                                    let ddir = data_dir.clone();
                                    let p_clone = p.clone();
                                    thread::spawn(move || {
                                        let msg_text = match set_windows_lockscreen_wallpaper(Path::new(&p_clone), &ddir) {
                                            Ok(_) => "🌌 已同步设为星际锁屏 & Windows 系统锁屏壁纸".to_string(),
                                            Err(e) => format!("🌌 星际锁屏壁纸已更新（系统同步提示：{}）", e),
                                        };
                                        let _ = p_res.send_event(UserEvent::SendToHome(json!({
                                            "type": "toast",
                                            "message": msg_text,
                                        })));
                                    });
                                }
                            } else {
                                send_toast(&home_wv, if path_opt.is_some() { "🌌 已更新星际锁屏专属 4K 壁纸" } else { "✨ 星际锁屏已恢复跟随当前桌面壁纸" });
                            }
                        }
                        "refresh_music" => {
                            if let Ok(g) = last_music_state.read() {
                                if let Some(ref mst) = *g {
                                    eval_home(&home_wv, &json!({
                                        "type": "music_state",
                                        "music": mst,
                                    }));
                                    send_toast(&home_wv, "已同步当前播放音乐与歌词");
                                } else {
                                    send_toast(&home_wv, "正在侦测本机播放中的音乐（QQ音乐 / 网易云 / Spotify）...");
                                }
                            }
                        }
                        "list_audio_devices" => {
                            let p = proxy.clone();
                            thread::spawn(move || {
                                let devs = list_audio_output_devices();
                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                    "type": "audio_devices_result",
                                    "devices": devs,
                                })));
                            });
                        }
                        "probe_display" => {
                            let p = proxy.clone();
                            let styles = cfg.display_styles.clone();
                            thread::spawn(move || {
                                let snap = probe_primary_monitor();
                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                    "type": "display_snapshot",
                                    "snapshot": snap,
                                    "styles": styles,
                                })));
                            });
                        }
                        "set_display_vcp" => {
                            let code = msg.get("code").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                            let val = msg.get("value").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                            let refresh = msg.get("refresh").and_then(|v| v.as_bool()).unwrap_or(false);
                            if code > 0 {
                                let gen = next_display_generation();
                                let p = proxy.clone();
                                let styles = cfg.display_styles.clone();
                                thread::spawn(move || {
                                    match set_vcp_value_for_gen(gen, code, val) {
                                        Ok(true) => {
                                            if refresh && is_latest_display_generation(gen) {
                                                let snap = probe_primary_monitor();
                                                if is_latest_display_generation(gen) {
                                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                                        "type": "display_snapshot",
                                                        "snapshot": snap,
                                                        "styles": styles,
                                                    })));
                                                }
                                            }
                                        }
                                        Ok(false) => {}
                                        Err(e) => {
                                            if is_latest_display_generation(gen) {
                                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                                    "type": "toast",
                                                    "message": e,
                                                })));
                                            }
                                        }
                                    }
                                });
                            }
                        }
                        "set_display_mode" => {
                            let w = msg.get("width").and_then(|v| v.as_u64()).map(|v| v as u32);
                            let h = msg.get("height").and_then(|v| v.as_u64()).map(|v| v as u32);
                            let hz = msg.get("hz").and_then(|v| v.as_u64()).map(|v| v as u32);
                            let p = proxy.clone();
                            let styles = cfg.display_styles.clone();
                            thread::spawn(move || match set_display_mode(w, h, hz) {
                                Ok(ok_msg) => {
                                    let _ = p.send_event(UserEvent::DisplayChanged);
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "toast",
                                        "message": format!("🖥️ {}", ok_msg),
                                    })));
                                    thread::sleep(Duration::from_millis(900));
                                    let _ = p.send_event(UserEvent::DisplayChanged);
                                    let snap = probe_primary_monitor();
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "display_snapshot",
                                        "snapshot": snap,
                                        "styles": styles,
                                    })));
                                }
                                Err(e) => {
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "toast",
                                        "message": e,
                                    })));
                                }
                            });
                        }
                        "apply_display_style" => {
                            let id_or_q = msg
                                .get("id")
                                .or_else(|| msg.get("query"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .trim()
                                .to_ascii_lowercase();
                            let picked = cfg.display_styles.iter().find(|s| {
                                s.id.eq_ignore_ascii_case(&id_or_q)
                                    || s.name.to_ascii_lowercase().contains(&id_or_q)
                            }).cloned();
                            if let Some(st) = picked {
                                let gen = next_display_generation();
                                let p = proxy.clone();
                                thread::spawn(move || {
                                    match apply_style_values_for_gen(
                                        gen,
                                        st.brightness,
                                        st.contrast,
                                        Some(st.sharpness),
                                        st.color_preset,
                                        st.red,
                                        st.green,
                                        st.blue,
                                        st.scene_mode,
                                    ) {
                                        Ok(true) => {
                                            if !is_latest_display_generation(gen) {
                                                return;
                                            }
                                            let _ = p.send_event(UserEvent::SendToHome(json!({
                                                "type": "toast",
                                                "message": format!("🎨 显示器已切换为「{}」风格", st.name),
                                            })));
                                        }
                                        Ok(false) => {}
                                        Err(e) => {
                                            if is_latest_display_generation(gen) {
                                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                                    "type": "toast",
                                                    "message": e,
                                                })));
                                            }
                                        }
                                    }
                                });
                            }
                        }
                        "save_display_style" => {
                            let name = msg.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
                            if !name.is_empty() {
                                let new_id = format!("custom_{}", now_secs());
                                let preset = DisplayStylePreset {
                                    id: new_id.clone(),
                                    name: name.chars().take(16).collect(),
                                    brightness: msg.get("brightness").and_then(|v| v.as_u64()).unwrap_or(0).min(100) as u32,
                                    contrast: msg.get("contrast").and_then(|v| v.as_u64()).unwrap_or(50).min(100) as u32,
                                    sharpness: msg.get("sharpness").and_then(|v| v.as_u64()).unwrap_or(5).min(100) as u32,
                                    color_preset: msg.get("color_preset").and_then(|v| v.as_u64()).unwrap_or(0x0B) as u32,
                                    red: msg.get("red").and_then(|v| v.as_u64()).unwrap_or(50).min(100) as u32,
                                    green: msg.get("green").and_then(|v| v.as_u64()).unwrap_or(50).min(100) as u32,
                                    blue: msg.get("blue").and_then(|v| v.as_u64()).unwrap_or(50).min(100) as u32,
                                    scene_mode: msg.get("scene_mode").and_then(|v| v.as_u64()).map(|v| v as u32),
                                    builtin: false,
                                };
                                cfg.display_styles.retain(|s| s.name != preset.name || s.builtin);
                                cfg.display_styles.push(preset.clone());
                                save_config_async(&config_path, &cfg);
                                eval_home(&home_wv, &json!({
                                    "type": "display_styles_updated",
                                    "styles": cfg.display_styles,
                                    "active_style_id": new_id,
                                }));
                                send_toast(&home_wv, &format!("✨ 已保存自定义屏幕风格「{}」", preset.name));
                            }
                        }
                        "delete_display_style" => {
                            let id = msg.get("id").and_then(|v| v.as_str()).unwrap_or("");
                            let before = cfg.display_styles.len();
                            cfg.display_styles.retain(|s| s.builtin || s.id != id);
                            if cfg.display_styles.len() != before {
                                save_config_async(&config_path, &cfg);
                                eval_home(&home_wv, &json!({
                                    "type": "display_styles_updated",
                                    "styles": cfg.display_styles,
                                }));
                                send_toast(&home_wv, "已删除自定义屏幕风格");
                            }
                        }
                        "restore_display_baseline" => {
                            let p = proxy.clone();
                            let styles = cfg.display_styles.clone();
                            thread::spawn(move || match restore_captured_baseline() {
                                Ok(ok_msg) => {
                                    let snap = probe_primary_monitor();
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "display_snapshot",
                                        "snapshot": snap,
                                        "styles": styles,
                                    })));
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "toast",
                                        "message": format!("↩ {}", ok_msg),
                                    })));
                                }
                                Err(e) => {
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "toast",
                                        "message": e,
                                    })));
                                }
                            });
                        }
                        "switch_audio_device" => {
                            let target = msg.get("target").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            if !target.is_empty() {
                                let p = proxy.clone();
                                thread::spawn(move || match switch_audio_output_device(&target) {
                                    Ok(dev) => {
                                        let devs = list_audio_output_devices();
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "audio_devices_result",
                                            "devices": devs,
                                        })));
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "toast",
                                            "message": format!("🔊 声音已秒切至：{}", dev.name),
                                        })));
                                    }
                                    Err(e) => {
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "toast",
                                            "message": e,
                                        })));
                                    }
                                });
                            }
                        }
                        "adjust_volume" => {
                            let delta = msg.get("delta").and_then(|v| v.as_i64()).unwrap_or(0).clamp(-30, 30) as i32;
                            if delta != 0 {
                                if let Ok(pct) = adjust_master_volume_delta(delta) {
                                    eval_home(&home_wv, &json!({
                                        "type": "volume_updated",
                                        "percent": pct,
                                    }));
                                }
                            }
                        }
                        "toggle_app_mute" => {
                            let browser_id = msg.get("browser_id").and_then(|v| v.as_u64());
                            let process_name = msg.get("process_name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let label = msg.get("label").and_then(|v| v.as_str()).unwrap_or("应用").to_string();
                            if let Some(bid) = browser_id {
                                if let Some(bw) = browser_wins.iter().find(|b| b.win_id == bid) {
                                    let js = r#"(()=>{window.__imdeckMuted=!window.__imdeckMuted;document.querySelectorAll('video,audio').forEach(el=>{el.muted=window.__imdeckMuted;});})();"#;
                                    let _ = bw.webview.evaluate_script(js);
                                    eval_home(&home_wv, &json!({
                                        "type": "browser_mute_toggled",
                                        "browser_id": bid,
                                    }));
                                }
                            } else if !process_name.is_empty() {
                                let p = proxy.clone();
                                thread::spawn(move || {
                                    match toggle_process_audio_mute(&process_name, None) {
                                        Ok(muted) => {
                                            let sessions = query_app_audio_states();
                                            let _ = p.send_event(UserEvent::SendToHome(json!({
                                                "type": "app_audio_states",
                                                "sessions": sessions,
                                            })));
                                            let _ = p.send_event(UserEvent::SendToHome(json!({
                                                "type": "app_mute_feedback",
                                                "process": process_name,
                                                "muted": muted,
                                                "label": label,
                                            })));
                                        }
                                        Err(e) => {
                                            let _ = p.send_event(UserEvent::SendToHome(json!({
                                                "type": "toast",
                                                "message": e,
                                            })));
                                        }
                                    }
                                });
                            }
                        }
                        "fetch_window_whispers" => {
                            let local_time = msg.get("local_time").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let period = msg.get("period").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let items: Vec<(String, String, String)> = msg
                                .get("items")
                                .and_then(|v| v.as_array())
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(|it| {
                                            let k = it.get("key")?.as_str()?.to_string();
                                            let t = it.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                            let a = it.get("app").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                            Some((k, t, a))
                                        })
                                        .collect()
                                })
                                .unwrap_or_default();
                            if !items.is_empty() {
                                let base_url = cfg.settings.ai.api_base_url.clone();
                                let model = cfg.settings.ai.model.clone();
                                let api_key = load_api_key(&data_dir);
                                let p = proxy.clone();
                                thread::spawn(move || {
                                    if let Ok(whispers) = fetch_window_whispers_batch(
                                        &base_url, &api_key, &model, &local_time, &period, &items,
                                    ) {
                                        if !whispers.is_empty() {
                                            let _ = p.send_event(UserEvent::SendToHome(json!({
                                                "type": "window_whispers_ready",
                                                "whispers": whispers,
                                            })));
                                        }
                                    }
                                });
                            }
                        }
                        "spotlight_ai_search" => {
                            let req_id = msg.get("req_id").and_then(|v| v.as_u64()).unwrap_or(0);
                            let query = msg.get("query").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let candidates: Vec<(String, String, String)> = msg
                                .get("candidates")
                                .and_then(|v| v.as_array())
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(|it| {
                                            let id = it.get("id").and_then(|v| v.as_str())?.to_string();
                                            let n = it.get("n").and_then(|v| v.as_str())?.to_string();
                                            let k = it.get("k").and_then(|v| v.as_str()).unwrap_or("app").to_string();
                                            Some((id, n, k))
                                        })
                                        .collect()
                                })
                                .unwrap_or_default();
                            let api_key = load_api_key(&data_dir);
                            if !api_key.trim().is_empty() && !query.is_empty() && !candidates.is_empty() {
                                let base_url = cfg.settings.ai.api_base_url.clone();
                                let model = cfg.settings.ai.model.clone();
                                let p = proxy.clone();
                                thread::spawn(move || {
                                    let matches = fetch_spotlight_ai_matches(&base_url, &api_key, &model, &query, &candidates)
                                        .unwrap_or_default();
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "spotlight_ai_result",
                                        "req_id": req_id,
                                        "query": query,
                                        "matches": matches,
                                    })));
                                });
                            } else {
                                eval_home(&home_wv, &json!({
                                    "type": "spotlight_ai_result",
                                    "req_id": req_id,
                                    "query": query,
                                    "matches": [],
                                }));
                            }
                        }
                        "fetch_song_story" => {
                            let title = msg.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let artist = msg.get("artist").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let lyric = msg.get("lyric").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let key = msg.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if !title.is_empty() {
                                let ddir = data_dir.clone();
                                let base_url = cfg.settings.ai.api_base_url.clone();
                                let model = cfg.settings.ai.model.clone();
                                let api_key = load_api_key(&data_dir);
                                let p = proxy.clone();
                                thread::spawn(move || {
                                    let story = fetch_or_load_song_story(
                                        &ddir, &base_url, &api_key, &model, &title, &artist, &lyric,
                                    )
                                    .unwrap_or_else(|_| immersive_deck::ai_copilot::parse_song_story_json("", &title, &artist));
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "song_story_ready",
                                        "key": key,
                                        "story": story,
                                    })));
                                });
                            }
                        }
                        "list_running_windows" => {
                            spawn_running_windows_refresh(
                                proxy.clone(),
                                icons_dir.clone(),
                                browser_windows_payload(&browser_wins),
                            );
                        }
                        "bring_to_front" => {
                            show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                        }
                        "overview_dismissed" => {
                            overview_open = false;
                            overview_opened_by_win_tab = false;
                            OVERVIEW_WIN_TAB_ACTIVE.store(false, Ordering::Relaxed);
                            if let Some((StageTarget::BuiltinBrowser(wid), _)) = stage_memory.resolve_live_target(
                                |id| browser_wins.iter().any(|b| b.win_id == id),
                                is_window_alive,
                            ) {
                                if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                    win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                    hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                    let _ = show_app_window_fullscreen(bw.hwnd, true);
                                    bw.window.set_focus();
                                    let _ = bw.webview.focus();
                                    return;
                                }
                            }
                            hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, true);
                        }
                        "overview_stay_home" => {
                            overview_open = false;
                            overview_opened_by_win_tab = false;
                            OVERVIEW_WIN_TAB_ACTIVE.store(false, Ordering::Relaxed);
                        }
                        "win_d_probe_result" => {
                            let had_panels = msg.get("had_panels").and_then(|v| v.as_bool()).unwrap_or(false);
                            if !had_panels {
                                let live_snap_ext: Vec<isize> = win_d_snapshot_ext
                                    .drain(..)
                                    .filter(|&h| h != 0 && is_window_alive(h))
                                    .collect();
                                let live_snap_bw: Vec<u64> = win_d_snapshot_browsers
                                    .drain(..)
                                    .filter(|wid| browser_wins.iter().any(|b| b.win_id == *wid))
                                    .collect();
                                let resolved = stage_memory
                                    .resolve_live_target(
                                        |wid| browser_wins.iter().any(|b| b.win_id == wid),
                                        is_window_alive,
                                    )
                                    .or_else(|| {
                                        live_snap_ext
                                            .first()
                                            .map(|&h| (StageTarget::ExternalWindow(h), Some(cfg.settings.active_desktop_id.clone())))
                                    })
                                    .or_else(|| {
                                        live_snap_bw
                                            .last()
                                            .map(|&wid| (StageTarget::BuiltinBrowser(wid), Some(cfg.settings.active_desktop_id.clone())))
                                    });
                                if let Some((target, saved_desk_id)) = resolved {
                                    win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                    last_stage_restore_at = Instant::now();
                                    overview_open = false;
                                    overview_opened_by_win_tab = false;
                                    OVERVIEW_WIN_TAB_ACTIVE.store(false, Ordering::Relaxed);
                                    let orb_raw_g = if cfg.settings.orb_enabled { orb_hwnd.0 as isize } else { 0 };
                                    let hud_raw_g = if top_hud_visible && cfg.settings.top_hud_enabled { top_hud_hwnd.0 as isize } else { 0 };
                                    let sc_raw_g = if side_cards_visible { side_cards_hwnd.0 as isize } else { 0 };
                                    match target {
                                        StageTarget::BuiltinBrowser(wid) => {
                                            if !builtin_web_allowed(&cfg) {
                                                let revert_desk = saved_desk_id
                                                    .as_deref()
                                                    .and_then(|id| cfg.settings.desktop_spaces.iter().find(|d| d.id == id))
                                                    .filter(|d| is_allowed_in_mode(&d.mode_id, &cfg.settings.mode_profiles, "ImmersiveDeck", true))
                                                    .or_else(|| {
                                                        cfg.settings.desktop_spaces.iter().find(|d| {
                                                            is_allowed_in_mode(&d.mode_id, &cfg.settings.mode_profiles, "ImmersiveDeck", true)
                                                        })
                                                    })
                                                    .cloned();
                                                if let Some(rd) = revert_desk {
                                                    cfg.settings.active_desktop_id = rd.id;
                                                    cfg.settings.active_mode = rd.mode_id.clone();
                                                    gaming_mode_shared.store(rd.mode_id == "gaming", Ordering::Relaxed);
                                                    save_config_async(&config_path, &cfg);
                                                    let ddir_bg = data_dir.clone();
                                                    let cfg_bg = cfg.clone();
                                                    thread::spawn(move || sync_active_mode_filter(&ddir_bg, &cfg_bg));
                                                    HOME_STATE_DIRTY.store(true, Ordering::Relaxed);
                                                }
                                            }
                                            for &eh in live_snap_ext.iter().rev() {
                                                restore_window_no_activate(eh);
                                            }
                                            if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                                let _ = show_app_window_fullscreen(bw.hwnd, true);
                                                bw.window.set_focus();
                                                let _ = bw.webview.focus();
                                                stage_memory.record(StageTarget::BuiltinBrowser(wid), &cfg.settings.active_desktop_id);
                                                spawn_stage_restore_guard(
                                                    hwnd,
                                                    StageTarget::BuiltinBrowser(wid),
                                                    bw.hwnd.0 as isize,
                                                    live_snap_ext,
                                                    cfg.settings.hide_taskbar,
                                                    orb_raw_g,
                                                    hud_raw_g,
                                                    sc_raw_g,
                                                    &win_d_guard_seq,
                                                );
                                            }
                                        }
                                        StageTarget::ExternalWindow(ext_h) => {
                                            let all_wins = snapshot_cached_running_windows();
                                            let target_proc = all_wins
                                                .iter()
                                                .find(|w| w.hwnd == ext_h)
                                                .map(|w| w.process_name.clone())
                                                .unwrap_or_default();
                                            if !target_proc.is_empty()
                                                && !is_allowed_in_mode(&cfg.settings.active_mode, &cfg.settings.mode_profiles, &target_proc, false)
                                            {
                                                let revert_desk = saved_desk_id
                                                    .as_deref()
                                                    .and_then(|id| cfg.settings.desktop_spaces.iter().find(|d| d.id == id))
                                                    .filter(|d| is_allowed_in_mode(&d.mode_id, &cfg.settings.mode_profiles, &target_proc, false))
                                                    .or_else(|| {
                                                        cfg.settings.desktop_spaces.iter().find(|d| {
                                                            is_allowed_in_mode(&d.mode_id, &cfg.settings.mode_profiles, &target_proc, false)
                                                        })
                                                    })
                                                    .cloned();
                                                if let Some(rd) = revert_desk {
                                                    cfg.settings.active_desktop_id = rd.id;
                                                    cfg.settings.active_mode = rd.mode_id.clone();
                                                    gaming_mode_shared.store(rd.mode_id == "gaming", Ordering::Relaxed);
                                                    save_config_async(&config_path, &cfg);
                                                    let ddir_bg = data_dir.clone();
                                                    let cfg_bg = cfg.clone();
                                                    thread::spawn(move || sync_active_mode_filter(&ddir_bg, &cfg_bg));
                                                    HOME_STATE_DIRTY.store(true, Ordering::Relaxed);
                                                }
                                            }
                                            // Restore secondary open windows bottom-to-top first, then bring the primary window to top & focus!
                                            for &eh in live_snap_ext.iter().rev() {
                                                if eh != ext_h {
                                                    restore_window_no_activate(eh);
                                                }
                                            }
                                            for &bwid in &live_snap_bw {
                                                if let Some(bw) = browser_wins.iter().find(|b| b.win_id == bwid) {
                                                    let _ = show_app_window_fullscreen(bw.hwnd, false);
                                                }
                                            }
                                            if focus_external_window_with_backdrop(hwnd, ext_h, &all_wins, false) {
                                                is_deck_raised = false;
                                                home_awake_flag.store(false, Ordering::Relaxed);
                                                HOME_AWAKE_MIRROR.store(false, Ordering::Relaxed);
                                                audio_ctrl.set_active(false);
                                                let _ = home_wv.evaluate_script("window.__deckPause && window.__deckPause(true);");
                                                stage_memory.record(StageTarget::ExternalWindow(ext_h), &cfg.settings.active_desktop_id);
                                                spawn_stage_restore_guard(
                                                    hwnd,
                                                    StageTarget::ExternalWindow(ext_h),
                                                    ext_h,
                                                    live_snap_ext,
                                                    cfg.settings.hide_taskbar,
                                                    orb_raw_g,
                                                    hud_raw_g,
                                                    sc_raw_g,
                                                    &win_d_guard_seq,
                                                );
                                            }
                                        }
                                    }
                                    return;
                                }
                            }
                            // Either panels were open (now swept clean) or saved stage was closed: stay cleanly on desktop!
                            if cfg.settings.desktop_mode {
                                ensure_desktop_backdrop_visible(hwnd);
                            }
                            minimize_other_normal_windows(None);
                            for bw in &browser_wins {
                                if !is_window_minimized(bw.hwnd) {
                                    minimize_window(bw.hwnd);
                                }
                            }
                            raise_deck_above_lingering_windows(hwnd);
                            if side_cards_visible {
                                reassert_overlay_topmost(side_cards_hwnd);
                            }
                        }
                        "search_dismissed" => {
                            if let Some(prev_stage) = search_opened_over_stage.take() {
                                search_restore_seq = search_restore_seq.wrapping_add(1);
                                let seq = search_restore_seq;
                                let p_sr = proxy.clone();
                                thread::spawn(move || {
                                    thread::sleep(Duration::from_millis(260));
                                    let _ = p_sr.send_event(UserEvent::SearchDismissRestore(seq, prev_stage));
                                });
                            }
                        }
                        "search_executed" => {
                            search_restore_seq = search_restore_seq.wrapping_add(1);
                            search_opened_over_stage = None;
                        }
                        "switch_desktop" => {
                            if let Some(did) = msg.get("id").and_then(|v| v.as_str()) {
                                if let Some(slot_idx) = cfg.settings.desktop_spaces.iter().position(|d| d.id == did) {
                                    let desk = cfg.settings.desktop_spaces[slot_idx].clone();
                                    let target_mode = if cfg.settings.mode_profiles.iter().any(|p| p.id == desk.mode_id) {
                                        desk.mode_id.clone()
                                    } else {
                                        "all".to_string()
                                    };
                                    cfg.settings.active_desktop_id = desk.id.clone();
                                    cfg.settings.active_mode = target_mode.clone();
                                    gaming_mode_shared.store(target_mode == "gaming", Ordering::Relaxed);
                                    save_config_async(&config_path, &cfg);
                                    if !browser_wins.is_empty() {
                                        let allow_web = builtin_web_allowed(&cfg);
                                        for bw in &browser_wins {
                                            set_window_alttab_visibility(bw.hwnd, allow_web);
                                        }
                                    }
                                    let hw_notes = spawn_mode_hardware_automation(&cfg, &mode_hw_gen);
                                    set_home_wallpaper_video_paused(&home_wv, false);
                                    eval_home(
                                        &home_wv,
                                        &json!({
                                            "type": "desktop_fast_switch",
                                            "active_desktop_id": desk.id,
                                            "active_mode": target_mode,
                                            "show_wallpaper_home": true,
                                        }),
                                    );
                                    let cfg_clone = cfg.clone();
                                    let data_dir_clone = data_dir.clone();
                                    let mode_for_min = target_mode.clone();
                                    let profiles_for_min = cfg.settings.mode_profiles.clone();
                                    let p_after = proxy.clone();
                                    let ic_after = icons_dir.clone();
                                    let bwins_after = browser_windows_payload(&browser_wins);
                                    thread::spawn(move || {
                                        sync_active_mode_filter(&data_dir_clone, &cfg_clone);
                                        let minimized = minimize_disallowed_windows(&mode_for_min, &profiles_for_min);
                                        if minimized > 0 {
                                            thread::sleep(Duration::from_millis(220));
                                            let wins = list_running_windows(&ic_after);
                                            let _ = p_after.send_event(UserEvent::SendToHome(json!({
                                                "type": "running_windows_result",
                                                "windows": wins,
                                                "browser_windows": bwins_after,
                                            })));
                                        }
                                    });
                                    let mname = cfg
                                        .settings
                                        .mode_profiles
                                        .iter()
                                        .find(|p| p.id == target_mode)
                                        .map(|p| format!("{} {}", p.icon, p.name))
                                        .unwrap_or_else(|| target_mode.clone());
                                    let hk_hint = if slot_idx < 3 { format!(" (Alt+{})", slot_idx + 1) } else { String::new() };
                                    let mut summary = format!("{} 已切至「{}」{} · {}", desk.icon, desk.name, hk_hint, mname);
                                    if !hw_notes.is_empty() {
                                        summary.push_str(&format!(" · {}", hw_notes.join(" · ")));
                                    }
                                    send_toast(&home_wv, &summary);
                                }
                            }
                        }
                        "create_desktop" => {
                            let idx_num = cfg.settings.desktop_spaces.len() + 1;
                            let name = msg
                                .get("name")
                                .and_then(|v| v.as_str())
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(|s| s.to_string())
                                .unwrap_or_else(|| format!("桌面 {}", idx_num));
                            let icon = msg
                                .get("icon")
                                .and_then(|v| v.as_str())
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .unwrap_or("✨")
                                .to_string();
                            let req_mode = msg
                                .get("mode_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("all");
                            let mode_id = if cfg.settings.mode_profiles.iter().any(|p| p.id == req_mode) {
                                req_mode.to_string()
                            } else {
                                "all".to_string()
                            };
                            let new_id = format!("desktop-{}", now_secs());
                            cfg.settings.desktop_spaces.push(DesktopSpace {
                                id: new_id.clone(),
                                name: name.clone(),
                                icon,
                                mode_id: mode_id.clone(),
                                wallpaper_path: None,
                                wallpaper_kind: String::new(),
                                wallpaper_preview_path: None,
                            });
                            cfg.settings.active_desktop_id = new_id;
                            cfg.settings.active_mode = mode_id.clone();
                            gaming_mode_shared.store(mode_id == "gaming", Ordering::Relaxed);
                            save_config_async(&config_path, &cfg);
                            sync_active_mode_filter(&data_dir, &cfg);
                            sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            send_toast(&home_wv, &format!("✨ 已新建并切换至「{}」", name));
                        }
                        "update_desktop" => {
                            if let Some(raw) = msg.get("desktop") {
                                if let Ok(mut desk) = serde_json::from_value::<DesktopSpace>(raw.clone()) {
                                    if !cfg.settings.mode_profiles.iter().any(|p| p.id == desk.mode_id) {
                                        desk.mode_id = "all".to_string();
                                    }
                                    let is_active = desk.id == cfg.settings.active_desktop_id;
                                    if let Some(slot) = cfg.settings.desktop_spaces.iter_mut().find(|d| d.id == desk.id) {
                                        let mode_changed = slot.mode_id != desk.mode_id;
                                        *slot = desk.clone();
                                        if is_active {
                                            cfg.settings.active_mode = desk.mode_id.clone();
                                            gaming_mode_shared.store(desk.mode_id == "gaming", Ordering::Relaxed);
                                        }
                                        save_config_async(&config_path, &cfg);
                                        if let Ok(mut w) = allow_roots.write() {
                                            *w = collect_allow_roots(&cfg, &data_dir);
                                        }
                                        if is_active {
                                            sync_active_mode_filter(&data_dir, &cfg);
                                            let allow_web = builtin_web_allowed(&cfg);
                                            for bw in &browser_wins {
                                                set_window_alttab_visibility(bw.hwnd, allow_web);
                                            }
                                            if mode_changed {
                                                let _ = minimize_disallowed_windows(&desk.mode_id, &cfg.settings.mode_profiles);
                                                let _ = spawn_mode_hardware_automation(&cfg, &mode_hw_gen);
                                            }
                                        }
                                        sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                    }
                                }
                            }
                        }
                        "delete_desktop" => {
                            if let Some(did) = msg.get("id").and_then(|v| v.as_str()) {
                                if cfg.settings.desktop_spaces.len() <= 1 {
                                    send_toast(&home_wv, "至少保留 1 个桌面");
                                } else if let Some(pos) = cfg.settings.desktop_spaces.iter().position(|d| d.id == did) {
                                    let removed = cfg.settings.desktop_spaces.remove(pos);
                                    if cfg.settings.active_desktop_id == did {
                                        let next_desk = cfg.settings.desktop_spaces[pos.saturating_sub(1).min(cfg.settings.desktop_spaces.len() - 1)].clone();
                                        cfg.settings.active_desktop_id = next_desk.id.clone();
                                        cfg.settings.active_mode = next_desk.mode_id.clone();
                                        gaming_mode_shared.store(next_desk.mode_id == "gaming", Ordering::Relaxed);
                                        sync_active_mode_filter(&data_dir, &cfg);
                                        let _ = spawn_mode_hardware_automation(&cfg, &mode_hw_gen);
                                    }
                                    let evicted = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
                                    save_config_async(&config_path, &cfg);
                                    if !evicted.is_empty() {
                                        eval_home(&home_wv, &json!({ "type": "todo_evict_anim", "evicted": evicted }));
                                    }
                                    sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                    send_toast(&home_wv, &format!("已删除桌面「{}」", removed.name));
                                }
                            }
                        }
                        "create_mode_profile" => {
                            let name = msg
                                .get("name")
                                .and_then(|v| v.as_str())
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .unwrap_or("自定义模式")
                                .to_string();
                            let icon = msg
                                .get("icon")
                                .and_then(|v| v.as_str())
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .unwrap_or("⚡")
                                .to_string();
                            let new_id = format!("mode-{}", now_secs());
                            cfg.settings.mode_profiles.push(ModeProfile {
                                id: new_id.clone(),
                                name: name.clone(),
                                icon,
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
                            });
                            save_config_async(&config_path, &cfg);
                            sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            eval_home(&home_wv, &json!({ "type": "select_edit_mode", "mode_id": new_id }));
                            send_toast(&home_wv, &format!("✨ 已新建独立模式「{}」", name));
                        }
                        "delete_mode_profile" => {
                            if let Some(mid) = msg.get("id").and_then(|v| v.as_str()) {
                                if matches!(mid, "all" | "gaming" | "cinema" | "work") {
                                    send_toast(&home_wv, "内置基础模式不可删除，可直接编辑其配置");
                                } else if let Some(pos) = cfg.settings.mode_profiles.iter().position(|p| p.id == mid) {
                                    let removed = cfg.settings.mode_profiles.remove(pos);
                                    for d in &mut cfg.settings.desktop_spaces {
                                        if d.mode_id == mid {
                                            d.mode_id = "all".to_string();
                                        }
                                    }
                                    if cfg.settings.active_mode == mid {
                                        cfg.settings.active_mode = "all".to_string();
                                        sync_active_mode_filter(&data_dir, &cfg);
                                    }
                                    let evicted = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
                                    save_config_async(&config_path, &cfg);
                                    if !evicted.is_empty() {
                                        eval_home(&home_wv, &json!({ "type": "todo_evict_anim", "evicted": evicted }));
                                    }
                                    sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                    send_toast(&home_wv, &format!("已删除自定义模式「{}」", removed.name));
                                }
                            }
                        }
                        "set_workspace_mode" => {
                            if let Some(mode) = msg.get("mode").and_then(|v| v.as_str()) {
                                if cfg.settings.mode_profiles.iter().any(|p| p.id == mode) {
                                    cfg.settings.active_mode = mode.to_string();
                                    gaming_mode_shared.store(mode == "gaming", Ordering::Relaxed);
                                    if let Some(desk) = cfg.settings.desktop_spaces.iter_mut().find(|d| d.id == cfg.settings.active_desktop_id) {
                                        desk.mode_id = mode.to_string();
                                    }
                                    save_config_async(&config_path, &cfg);
                                    sync_active_mode_filter(&data_dir, &cfg);
                                    let allow_web = builtin_web_allowed(&cfg);
                                    for bw in &browser_wins {
                                        set_window_alttab_visibility(bw.hwnd, allow_web);
                                    }
                                    // Immediately minimize non-whitelisted open windows so the screen clears cleanly!
                                    let minimized = minimize_disallowed_windows(mode, &cfg.settings.mode_profiles);
                                    if let Ok(mut w) = allow_roots.write() {
                                        *w = collect_allow_roots(&cfg, &data_dir);
                                    }
                                    let hw_notes = spawn_mode_hardware_automation(&cfg, &mode_hw_gen);
                                    set_home_wallpaper_video_paused(&home_wv, false);
                                    sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                                    eval_home(&home_wv, &json!({ "type": "show_wallpaper_home" }));
                                    spawn_running_windows_refresh(
                                        proxy.clone(),
                                        icons_dir.clone(),
                                        browser_windows_payload(&browser_wins),
                                    );
                                    let mname = cfg
                                        .settings
                                        .mode_profiles
                                        .iter()
                                        .find(|p| p.id == mode)
                                        .map(|p| format!("{} {}", p.icon, p.name))
                                        .unwrap_or_else(|| mode.to_string());
                                    let mut toast = if minimized > 0 {
                                        format!("已切至「{}」，自动收起 {} 个非白名单窗口", mname, minimized)
                                    } else {
                                        format!("已切换至「{}」", mname)
                                    };
                                    if !hw_notes.is_empty() {
                                        toast.push_str(&format!(" · {}", hw_notes.join(" · ")));
                                    }
                                    send_toast(&home_wv, &toast);
                                }
                            }
                        }
                        "tts_playback_state" => {
                            let playing = msg.get("playing").and_then(|v| v.as_bool()).unwrap_or(false);
                            tts_duck_flag.store(playing, Ordering::Relaxed);
                            voice_ctrl.set_tts_playing(playing);
                            if playing {
                                if cfg.settings.audio_duck_enabled {
                                    let _ = duck_other_app_audio(true, 0.16);
                                }
                            } else if !mic_duck_flag.load(Ordering::Relaxed) {
                                let _ = duck_other_app_audio(false, 1.0);
                            }
                        }
                        "tts_speak" => {
                            let txt = msg.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let gen = msg.get("gen").and_then(|v| v.as_u64()).unwrap_or(0);
                            let task_kind = msg.get("task_kind").and_then(|v| v.as_str()).unwrap_or("chat");
                            let tone_style = msg.get("tone_style").and_then(|v| v.as_str());
                            if !txt.is_empty() && cfg.settings.top_hud_enabled {
                                if !top_hud_visible {
                                    let (hw, hh) = show_top_hud_overlay_top_right(
                                        top_hud_hwnd,
                                        cfg.settings.hud_offset_x,
                                        cfg.settings.hud_offset_y,
                                    );
                                    let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                                    let _ = top_hud_wv.set_visible(true);
                                    top_hud_visible = true;
                                    eval_top_hud(&top_hud_wv, &json!({ "type": "hud_font", "font_px": cfg.settings.hud_font_px }));
                                }
                                let pal = sample_top_right_bg_adaptive_palette();
                                eval_top_hud(&top_hud_wv, &json!({
                                    "type": "hud_palette",
                                    "theme": cfg.settings.top_hud_theme,
                                    "palette": pal,
                                }));
                                eval_top_hud(&top_hud_wv, &json!({
                                    "type": "hud_danmaku",
                                    "speaker": cfg.settings.ai.assistant_name,
                                    "text": txt,
                                    "tone_style": tone_style.unwrap_or(""),
                                }));
                            }
                            if should_speak_now(&cfg) && !txt.is_empty() {
                                let (voice, rate, pitch) = resolve_tts_for_tone_or_pack(&cfg, tone_style, task_kind);
                                if !tts_ctrl.speak_styled(&txt, &voice, &rate, &pitch, gen) {
                                    let dd = data_dir.clone();
                                    let p = proxy.clone();
                                    thread::spawn(move || {
                                        if let Some(mp3_path) = synthesize_cyber_tts(&dd, &txt, &voice) {
                                            let _ = p.send_event(UserEvent::SendToHome(json!({
                                                "type": "tts_audio_ready",
                                                "path": mp3_path,
                                                "gen": gen,
                                            })));
                                        } else {
                                            let _ = p.send_event(UserEvent::SendToHome(json!({
                                                "type": "tts_fallback",
                                                "text": txt,
                                                "gen": gen,
                                            })));
                                        }
                                    });
                                }
                            }
                        }
                        "audition_voice_pack" => {
                            let pack_id = msg.get("pack_id").and_then(|v| v.as_str()).unwrap_or("");
                            let gen = msg.get("gen").and_then(|v| v.as_u64()).unwrap_or(now_secs());
                            let packs = list_voice_packs(&data_dir, &cfg);
                            if let Some(pack) = packs.into_iter().find(|p| p.id == pack_id) {
                                let _ = tts_ctrl.speak_styled_for_pack(&pack.sample, &pack.voice, &pack.rate, &pack.pitch, Some(&pack.id), gen);
                            }
                        }
                        "save_tts_engine" => {
                            if let Some(prov) = msg.get("tts_provider").and_then(|v| v.as_str()) {
                                let p = prov.trim().to_ascii_lowercase();
                                cfg.settings.ai.tts_provider = if matches!(p.as_str(), "fish" | "siliconflow") { p } else { "edge".into() };
                            }
                            if let Some(m) = msg.get("tts_model").and_then(|v| v.as_str()) {
                                cfg.settings.ai.tts_model = m.trim().to_string();
                            }
                            if let Some(ref_val) = msg.get("custom_voice_ref").and_then(|v| v.as_str()) {
                                let pid = msg
                                    .get("pack_id")
                                    .and_then(|v| v.as_str())
                                    .filter(|s| !s.trim().is_empty())
                                    .unwrap_or(&cfg.settings.ai.active_voice_pack)
                                    .to_string();
                                let clean_ref = ref_val.trim();
                                if clean_ref.is_empty() {
                                    cfg.settings.ai.tts_custom_voices.remove(&pid);
                                } else {
                                    cfg.settings.ai.tts_custom_voices.insert(pid, clean_ref.to_string());
                                }
                            }
                            if let Some(k) = msg.get("tts_api_key").and_then(|v| v.as_str()) {
                                if !k.trim().is_empty() {
                                    let _ = save_tts_api_key(&data_dir, k.trim());
                                }
                            }
                            save_config_async(&config_path, &cfg);
                            tts_ctrl.configure_engine(&cfg, &load_tts_api_key(&data_dir));
                            sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            let label = match cfg.settings.ai.tts_provider.as_str() {
                                "siliconflow" => "硅基流动 CosyVoice2/IndexTTS",
                                "fish" => "Fish Audio 情感语音",
                                _ => "免费 Edge Neural",
                            };
                            send_toast(&home_wv, &format!("🎭 已切换语音引擎：{}", label));
                            if msg.get("audition").and_then(|v| v.as_bool()).unwrap_or(false) {
                                let pack = resolve_voice_pack_for_task(&cfg, "chat");
                                let _ = tts_ctrl.speak_styled_for_pack(&pack.sample, &pack.voice, &pack.rate, &pack.pitch, Some(&pack.id), now_secs());
                            }
                        }
                        "open_external_url" => {
                            if let Some(u) = msg.get("url").and_then(|v| v.as_str()) {
                                if is_safe_http_url(u) {
                                    let _ = launch_target(u, None);
                                }
                            }
                        }
                        "download_voice_pack" => {
                            let pack_id = msg.get("pack_id").and_then(|v| v.as_str()).unwrap_or("");
                            let packs = list_voice_packs(&data_dir, &cfg);
                            if let Some(pack) = packs.into_iter().find(|p| p.id == pack_id) {
                                let _ = tts_ctrl.download_pack(&pack);
                                send_toast(&home_wv, &format!("⬇ 正在下载缓存「{}」离线语音套件...", pack.name));
                            }
                        }
                        "nudge_overlay_pos" => {
                            let target = msg.get("target").and_then(|v| v.as_str()).unwrap_or("hud");
                            let dx = msg.get("dx").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                            let dy = msg.get("dy").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                            let reset = msg.get("reset").and_then(|v| v.as_bool()).unwrap_or(false);
                            match target {
                                "orb" => {
                                    if reset {
                                        cfg.settings.orb_offset_x = 24;
                                        cfg.settings.orb_offset_y = 58;
                                    } else {
                                        cfg.settings.orb_offset_x = (cfg.settings.orb_offset_x + dx).clamp(8, 600);
                                        cfg.settings.orb_offset_y = (cfg.settings.orb_offset_y - dy).clamp(12, 600);
                                    }
                                    if cfg.settings.orb_enabled {
                                        let (_, _, sw, sh) = show_cyberus_orb_in_corner(orb_hwnd, &cfg.settings.orb_corner, cfg.settings.orb_offset_x, cfg.settings.orb_offset_y);
                                        let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                                    }
                                }
                                "voice" => {
                                    if reset {
                                        cfg.settings.voice_offset_y = 0;
                                    } else {
                                        cfg.settings.voice_offset_y = (cfg.settings.voice_offset_y + dy).clamp(-320, 320);
                                    }
                                    if voice_overlay_open {
                                        let (ow, oh) = show_voice_overlay_centered(voice_ov_hwnd, cfg.settings.voice_offset_y);
                                        let _ = voice_ov_wv.set_bounds(full_rect(ow.max(520) as u32, oh.max(300) as u32));
                                    }
                                }
                                _ => {
                                    if reset {
                                        cfg.settings.hud_offset_x = 24;
                                        cfg.settings.hud_offset_y = 68;
                                    } else {
                                        cfg.settings.hud_offset_x = (cfg.settings.hud_offset_x + dx).clamp(8, 900);
                                        cfg.settings.hud_offset_y = (cfg.settings.hud_offset_y + dy).clamp(16, 760);
                                    }
                                    let (hw, hh) = show_top_hud_overlay_top_right(top_hud_hwnd, cfg.settings.hud_offset_x, cfg.settings.hud_offset_y);
                                    let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                                    let _ = top_hud_wv.set_visible(true);
                                    top_hud_visible = true;
                                    eval_top_hud(&top_hud_wv, &json!({
                                        "type": "hud_palette",
                                        "theme": cfg.settings.top_hud_theme,
                                        "palette": sample_top_right_bg_adaptive_palette(),
                                    }));
                                    eval_top_hud(&top_hud_wv, &json!({
                                        "type": "hud_push",
                                        "id": "hud-nudge-preview",
                                        "tag": "✦",
                                        "text": format!("悬浮位置已调整 (距顶 {}px · 距右 {}px)", cfg.settings.hud_offset_y, cfg.settings.hud_offset_x),
                                        "status": "done",
                                        "fade_ms": 3400,
                                    }));
                                }
                            }
                            save_config_async(&config_path, &cfg);
                            sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                        }
                        "cancel_alarm" => {
                            if let Some(aid) = msg.get("id").and_then(|v| v.as_str()) {
                                if let Ok(mut list) = alarms_store.lock() {
                                    list.retain(|a| a.id != aid);
                                    save_alarms(&data_dir, &list);
                                }
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                send_toast(&home_wv, "闹钟已取消");
                            }
                        }
                        "dismiss_alarm_now" => {
                            let _ = proxy.send_event(UserEvent::DismissAlarm);
                        }
                        "refresh_turrets" => {
                            let ddir = data_dir.clone();
                            let p = proxy.clone();
                            thread::spawn(move || {
                                let turrets = inspect_live_turrets(&ddir);
                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                    "type": "turret_telemetry",
                                    "turrets": turrets,
                                })));
                            });
                        }
                        "complete_todo_by_id" => {
                            if let Some(tid) = msg.get("id").and_then(|v| v.as_str()) {
                                if let Some(td) = cfg.todos.iter_mut().find(|t| t.id == tid) {
                                    td.done = true;
                                    let evicted = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
                                    save_config_async(&config_path, &cfg);
                                    if !evicted.is_empty() {
                                        eval_home(&home_wv, &json!({ "type": "todo_evict_anim", "evicted": evicted }));
                                    }
                                    sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                }
                            }
                        }
                        "list_agy_sessions" => {
                            let ddir = data_dir.clone();
                            let p = proxy.clone();
                            thread::spawn(move || {
                                let sessions = list_antigravity_sessions(&ddir);
                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                    "type": "agy_sessions_result",
                                    "sessions": sessions,
                                    "has_cua": find_cua_driver_bin().is_some(),
                                    "has_agy": find_agy_cli().is_some(),
                                })));
                            });
                        }
                        "run_self_dev" => {
                            let prompt = msg.get("prompt").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            if !prompt.is_empty() {
                                let _ = proxy.send_event(UserEvent::HomeIpc(
                                    json!({
                                        "type": "ai_execute_plan",
                                        "steps": [{
                                            "tool": "self_dev_modify",
                                            "args": { "prompt": prompt },
                                            "label": format!("专属改装 · {}", prompt.chars().take(20).collect::<String>()),
                                            "kind": "antigravity"
                                        }],
                                        "task_title": prompt,
                                        "job_id": now_secs(),
                                        "already_spoke": true,
                                    })
                                    .to_string(),
                                ));
                            }
                        }
                        "run_agy_session" => {
                            let prompt = msg.get("prompt").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let session_id = msg.get("session_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let session_source = msg.get("session_source").and_then(|v| v.as_str()).unwrap_or("latest_app").trim().to_string();
                            if !prompt.is_empty() {
                                let tid = format!("ai-task-{}", now_secs());
                                let title_short: String = format!("CLI续跑 · {}", prompt.chars().take(24).collect::<String>());
                                cfg.todos.retain(|t| t.text != title_short);
                                cfg.todos.insert(
                                    0,
                                    TodoItem {
                                        id: tid.clone(),
                                        text: title_short,
                                        done: false,
                                        created_at: now_secs(),
                                    },
                                );
                                let evicted = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
                                save_config_async(&config_path, &cfg);
                                if !evicted.is_empty() {
                                    eval_home(&home_wv, &json!({ "type": "todo_evict_anim", "evicted": evicted }));
                                }
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);

                                let target = Some((session_id, session_source));
                                let p_stream = proxy.clone();
                                let p_done = proxy.clone();
                                let tid_done = tid.clone();
                                let launched = spawn_antigravity_cli_task(
                                    data_dir.clone(),
                                    prompt,
                                    target,
                                    move |tag, line| {
                                        let _ = p_stream.send_event(UserEvent::SendToHome(json!({
                                            "type": "ai_stream_line",
                                            "tag": tag,
                                            "line": line,
                                        })));
                                    },
                                    move |ok, summary| {
                                        let _ = p_done.send_event(UserEvent::HomeIpc(
                                            json!({ "type": "complete_todo_by_id", "id": tid_done }).to_string(),
                                        ));
                                        let _ = p_done.send_event(UserEvent::SendToHome(json!({
                                            "type": "task_done_banner",
                                            "title": if ok { "反重力 CLI 续跑完成" } else { "反重力 CLI 提示" },
                                            "detail": summary,
                                            "ok": ok,
                                            "speak": true,
                                        })));
                                    },
                                );
                                if !launched {
                                    send_toast(&home_wv, "未检测到 agy.exe，请先安装 Antigravity CLI");
                                }
                            }
                        }
                        "translate_shell_strategy" => {
                            let shell = msg.get("shell").and_then(|v| v.as_str()).unwrap_or("powershell").to_string();
                            let prompt = msg.get("prompt").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let cwd = msg.get("cwd").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if !prompt.is_empty() {
                                let p = proxy.clone();
                                thread::spawn(move || {
                                    match translate_nl_to_shell_strategy(&shell, &prompt, &cwd) {
                                        Ok(strategy) => {
                                            let _ = p.send_event(UserEvent::SendToHome(json!({
                                                "type": "shell_strategy_result",
                                                "ok": true,
                                                "strategy": strategy,
                                            })));
                                        }
                                        Err(err) => {
                                            let _ = p.send_event(UserEvent::SendToHome(json!({
                                                "type": "shell_strategy_result",
                                                "ok": false,
                                                "error": err,
                                            })));
                                        }
                                    }
                                });
                            }
                        }
                        "exec_embedded_shell" => {
                            let shell = msg.get("shell").and_then(|v| v.as_str()).unwrap_or("powershell").to_string();
                            let cmd = msg.get("cmd").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let cwd = msg.get("cwd").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let p = proxy.clone();
                            thread::spawn(move || {
                                let (ok, output, next_cwd) = run_embedded_shell(&shell, &cmd, &cwd);
                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                    "type": "embedded_shell_result",
                                    "shell": shell,
                                    "cmd": cmd,
                                    "ok": ok,
                                    "output": output,
                                    "cwd": next_cwd,
                                })));
                            });
                        }
                        "start_voice_listen" => {
                            voice_overlay_flag.store(false, Ordering::Relaxed);
                            mic_duck_flag.store(true, Ordering::Relaxed);
                            if cfg.settings.audio_duck_enabled {
                                let _ = duck_other_app_audio(true, 0.16);
                            }
                            let p = proxy.clone();
                            let vof = Arc::clone(&voice_overlay_flag);
                            let mdf = Arc::clone(&mic_duck_flag);
                            let tdf = Arc::clone(&tts_duck_flag);
                            voice_ctrl.start(&data_dir, move |ev| {
                                let ev_name = ev.get("ev").and_then(|v| v.as_str()).unwrap_or("");
                                if matches!(ev_name, "final" | "timeout" | "stopped" | "error") {
                                    mdf.store(false, Ordering::Relaxed);
                                    if !tdf.load(Ordering::Relaxed) {
                                        let _ = duck_other_app_audio(false, 1.0);
                                    }
                                }
                                let payload = json!({
                                    "type": "voice_event",
                                    "event": ev,
                                });
                                if vof.load(Ordering::Relaxed) {
                                    let _ = p.send_event(UserEvent::SendToVoiceOverlay(payload));
                                } else {
                                    let _ = p.send_event(UserEvent::SendToHome(payload));
                                }
                            });
                        }
                        "stop_voice_listen" => {
                            voice_ctrl.stop();
                            mic_duck_flag.store(false, Ordering::Relaxed);
                            if !tts_duck_flag.load(Ordering::Relaxed) {
                                let _ = duck_other_app_audio(false, 1.0);
                            }
                        }
                        "open_system_action" => {
                            if let Some(act) = msg.get("action").and_then(|v| v.as_str()) {
                                if act == "quit_deck" {
                                    let _ = proxy.send_event(UserEvent::TrayQuit);
                                    return;
                                }
                                if act == "quit_and_restore_windows" {
                                    let _ = proxy.send_event(UserEvent::QuitAndRestoreWindows);
                                    return;
                                }
                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, false);
                                match open_system_action(act) {
                                    Ok(m) => send_toast(&home_wv, &m),
                                    Err(e) => send_toast(&home_wv, &e),
                                }
                            }
                        }
                        "media_control" => {
                            if let Some(act) = msg.get("action").and_then(|v| v.as_str()) {
                                match smart_send_media_action(act, &last_music_state) {
                                    Ok(m) => {
                                        send_toast(&home_wv, &m);
                                        eval_home(&home_wv, &json!({
                                            "type": "music_scope_state",
                                            "summary": get_active_music_scope_summary(),
                                        }));
                                    }
                                    Err(e) => send_toast(&home_wv, &e),
                                }
                            }
                        }
                        "toggle_ime" => {
                            let force_zh = msg.get("force_chinese").and_then(|v| v.as_bool());
                            let st = toggle_ime_chinese_english(force_zh);
                            eval_home(&home_wv, &json!({
                                "type": "system_status",
                                "status": st,
                            }));
                            send_toast(&home_wv, if st.is_chinese { "⌨️ 已切换为中文输入法" } else { "⌨️ 已切换为英文输入法" });
                        }
                        "set_system_dpi" => {
                            let pct = msg.get("percent").and_then(|v| v.as_u64()).unwrap_or(100) as u32;
                            match set_system_dpi_percent(pct) {
                                Ok(m) => {
                                    send_toast(&home_wv, &m);
                                    eval_home(&home_wv, &json!({
                                        "type": "system_status",
                                        "status": query_deck_system_status(),
                                    }));
                                }
                                Err(e) => send_toast(&home_wv, &e),
                            }
                        }
                        "toggle_elevated_autostart" => {
                            let enable = msg
                                .get("enable")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(!is_current_process_elevated());
                            if enable && !cfg.settings.auto_start {
                                cfg.settings.auto_start = true;
                                save_config_async(&config_path, &cfg);
                            }
                            let p_elev = proxy.clone();
                            send_toast(
                                &home_wv,
                                if enable {
                                    "🛡️ 请在弹出的系统 UAC 窗口中点「是」，完成后将自动以最高权限重启（以后开机免弹窗）"
                                } else {
                                    "🛡️ 请在弹出的系统 UAC 窗口中点「是」，完成后将退回普通权限重启"
                                },
                            );
                            thread::spawn(move || {
                                if let Err(err) = launch_self_elevated_mode(enable) {
                                    let _ = p_elev.send_event(UserEvent::SendToHome(json!({
                                        "type": "toast",
                                        "message": err,
                                    })));
                                }
                            });
                        }
                        "toggle_taskbar" => {
                            let hide = msg
                                .get("hide")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(!cfg.settings.hide_taskbar);
                            cfg.settings.hide_taskbar = hide;
                            hide_taskbar_shared.store(hide, Ordering::Relaxed);
                            save_config_async(&config_path, &cfg);
                            set_windows_taskbar_visible(!hide);
                            sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            send_toast(
                                &home_wv,
                                if hide {
                                    "🪟 已隐藏 Windows 任务栏（退出软件自动恢复）"
                                } else {
                                    "🪟 已恢复显示 Windows 任务栏"
                                },
                            );
                        }
                        "clear_music_scope" => {
                            clear_active_music_scope();
                            eval_home(&home_wv, &json!({
                                "type": "music_scope_state",
                                "summary": Value::Null,
                            }));
                            send_toast(&home_wv, "🎵 已清空歌单范围限制，恢复自由随机播放");
                        }
                        "trigger_screenshot" => {
                            let _ = proxy.send_event(UserEvent::ScreenshotHotkey);
                        }
                        "trigger_sysmon" => {
                            let _ = proxy.send_event(UserEvent::SysMonitorHotkey);
                        }
                        "trigger_clipboard" => {
                            let _ = proxy.send_event(UserEvent::ClipboardHotkey);
                        }
                        "org_studio_ensure" => {
                            let p_os = proxy.clone();
                            thread::spawn(move || match ensure_org_studio_server() {
                                Ok(url) => {
                                    let _ = p_os.send_event(UserEvent::SendToHome(json!({
                                        "type": "org_studio_ready",
                                        "ok": true,
                                        "url": url,
                                    })));
                                }
                                Err(err) => {
                                    let _ = p_os.send_event(UserEvent::SendToHome(json!({
                                        "type": "org_studio_ready",
                                        "ok": false,
                                        "error": err,
                                    })));
                                }
                            });
                        }
                        "org_studio_popout" => {
                            let sub_path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("/").to_string();
                            let p_os = proxy.clone();
                            thread::spawn(move || match ensure_org_studio_server() {
                                Ok(url) => {
                                    let base = url.trim_end_matches('/');
                                    let clean_sub = if sub_path.starts_with('/') {
                                        sub_path
                                    } else {
                                        format!("/{}", sub_path)
                                    };
                                    let full_url = format!("{}{}", base, clean_sub);
                                    let is_creator = clean_sub.starts_with("/creator");
                                    let ok = launch_url_in_edge_app(&full_url, false);
                                    let _ = p_os.send_event(UserEvent::SendToHome(json!({
                                        "type": "toast",
                                        "message": if ok {
                                            if is_creator {
                                                "🎬 已在独立窗口打开 Creator Studio 流水线看板"
                                            } else {
                                                "🏛️ 已在独立窗口打开 Org Studio"
                                            }
                                        } else {
                                            "打开独立窗口失败，请检查 Edge 安装"
                                        },
                                    })));
                                }
                                Err(err) => {
                                    let _ = p_os.send_event(UserEvent::SendToHome(json!({
                                        "type": "toast",
                                        "message": err,
                                    })));
                                }
                            });
                        }
                        "sysmon_set_open" => {
                            let open = msg.get("open").and_then(|v| v.as_bool()).unwrap_or(false);
                            let restore_prev = msg.get("restore_prev").and_then(|v| v.as_bool()).unwrap_or(false);
                            sysmon_open = open;
                            if !open && restore_prev && sysmon_opened_over_external {
                                sysmon_opened_over_external = false;
                                if let Some((StageTarget::BuiltinBrowser(wid), _)) = stage_memory.resolve_live_target(
                                    |id| browser_wins.iter().any(|b| b.win_id == id),
                                    is_window_alive,
                                ) {
                                    if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                        win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                        hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                        let _ = show_app_window_fullscreen(bw.hwnd, true);
                                        bw.window.set_focus();
                                        let _ = bw.webview.focus();
                                        return;
                                    }
                                }
                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, true);
                            } else if !open {
                                sysmon_opened_over_external = false;
                            }
                        }
                        "sysmon_get_snapshot" => {
                            let p_sm = proxy.clone();
                            let ic = icons_dir.clone();
                            thread::spawn(move || {
                                let (hw, procs, trays) = capture_system_monitor_snapshot(&ic);
                                let mixer = get_audio_mixer_snapshot(&ic);
                                let _ = p_sm.send_event(UserEvent::SendToHome(json!({
                                    "type": "sysmon_snapshot",
                                    "hardware": hw,
                                    "processes": procs,
                                    "tray_residents": trays,
                                    "mixer": mixer,
                                })));
                            });
                        }
                        "sysmon_list_startup" => {
                            let p_st = proxy.clone();
                            let ic = icons_dir.clone();
                            thread::spawn(move || {
                                let items = list_startup_entries(&ic);
                                let _ = p_st.send_event(UserEvent::SendToHome(json!({
                                    "type": "sysmon_startup_result",
                                    "items": items,
                                })));
                            });
                        }
                        "sysmon_list_ports" => {
                            let p_pt = proxy.clone();
                            thread::spawn(move || {
                                let ports = list_network_ports();
                                let _ = p_pt.send_event(UserEvent::SendToHome(json!({
                                    "type": "sysmon_ports_result",
                                    "ports": ports,
                                })));
                            });
                        }
                        // ===== VisionOS File Hub (Alt+E) =====
                        "fh_init" => {
                            let req_path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let p_fh = proxy.clone();
                            thread::spawn(move || {
                                let drives = list_drives();
                                let pins = list_quick_pins();
                                match list_directory(&req_path) {
                                    Ok((cur_path, entries)) => {
                                        let _ = p_fh.send_event(UserEvent::SendToHome(json!({
                                            "type": "fh_init_result",
                                            "drives": drives,
                                            "pins": pins,
                                            "path": cur_path,
                                            "entries": entries,
                                        })));
                                    }
                                    Err(e) => {
                                        let _ = p_fh.send_event(UserEvent::SendToHome(json!({
                                            "type": "fh_init_result",
                                            "drives": drives,
                                            "pins": pins,
                                            "path": req_path,
                                            "entries": [],
                                            "error": e,
                                        })));
                                    }
                                }
                            });
                        }
                        "fh_list" => {
                            let req_path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let p_fh = proxy.clone();
                            thread::spawn(move || match list_directory(&req_path) {
                                Ok((cur_path, entries)) => {
                                    let _ = p_fh.send_event(UserEvent::SendToHome(json!({
                                        "type": "fh_list_result",
                                        "path": cur_path,
                                        "entries": entries,
                                    })));
                                }
                                Err(e) => {
                                    let _ = p_fh.send_event(UserEvent::SendToHome(json!({
                                        "type": "toast",
                                        "message": e,
                                    })));
                                }
                            });
                        }
                        "fh_preview" => {
                            let req_path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let p_fh = proxy.clone();
                            let port = media_server.port;
                            let tok = media_server.token.clone();
                            thread::spawn(move || {
                                let stream_url = authorize_temp_preview_file(Path::new(&req_path)).map(|_| {
                                    format!(
                                        "http://127.0.0.1:{}/media?token={}&path={}",
                                        port,
                                        percent_encode(&tok),
                                        percent_encode(&req_path)
                                    )
                                });
                                match read_file_preview(&req_path, stream_url) {
                                    Ok(preview) => {
                                        let _ = p_fh.send_event(UserEvent::SendToHome(json!({
                                            "type": "fh_preview_result",
                                            "preview": preview,
                                        })));
                                    }
                                    Err(e) => {
                                        let _ = p_fh.send_event(UserEvent::SendToHome(json!({
                                            "type": "toast",
                                            "message": e,
                                        })));
                                    }
                                }
                            });
                        }
                        "fh_search" => {
                            let query = msg.get("query").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let root = msg.get("root").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let from_spotlight = msg.get("from_spotlight").and_then(|v| v.as_bool()).unwrap_or(false);
                            let seq_counter = if from_spotlight { &FH_SPOTLIGHT_SEQ } else { &FH_SEARCH_SEQ };
                            let seq = seq_counter.fetch_add(1, Ordering::AcqRel) + 1;
                            let p_fh = proxy.clone();
                            thread::spawn(move || {
                                let hits = search_files_fast(&query, root.as_deref(), if from_spotlight { 12 } else { 80 });
                                let latest = if from_spotlight {
                                    FH_SPOTLIGHT_SEQ.load(Ordering::Acquire)
                                } else {
                                    FH_SEARCH_SEQ.load(Ordering::Acquire)
                                };
                                if seq != latest {
                                    return;
                                }
                                let _ = p_fh.send_event(UserEvent::SendToHome(json!({
                                    "type": if from_spotlight { "spotlight_file_hits" } else { "fh_search_result" },
                                    "query": query,
                                    "entries": hits,
                                })));
                            });
                        }
                        "fh_radar" => {
                            let req_path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let seq = FH_RADAR_SEQ.fetch_add(1, Ordering::AcqRel) + 1;
                            let p_fh = proxy.clone();
                            thread::spawn(move || match scan_disk_radar(&req_path) {
                                Ok(items) => {
                                    if FH_RADAR_SEQ.load(Ordering::Acquire) != seq {
                                        return;
                                    }
                                    let _ = p_fh.send_event(UserEvent::SendToHome(json!({
                                        "type": "fh_radar_result",
                                        "path": req_path,
                                        "items": items,
                                    })));
                                }
                                Err(e) => {
                                    if FH_RADAR_SEQ.load(Ordering::Acquire) != seq {
                                        return;
                                    }
                                    let _ = p_fh.send_event(UserEvent::SendToHome(json!({
                                        "type": "toast",
                                        "message": e,
                                    })));
                                }
                            });
                        }
                        "fh_mkdir" => {
                            let parent = msg.get("parent").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let name = msg.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let p_fh = proxy.clone();
                            thread::spawn(move || match create_directory(&parent, &name) {
                                Ok(_) => {
                                    if let Ok((cur_path, entries)) = list_directory(&parent) {
                                        let _ = p_fh.send_event(UserEvent::SendToHome(json!({
                                            "type": "fh_list_result",
                                            "path": cur_path,
                                            "entries": entries,
                                            "toast": format!("📁 已新建文件夹「{}」", name),
                                        })));
                                    }
                                }
                                Err(e) => {
                                    let _ = p_fh.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                }
                            });
                        }
                        "fh_rename" => {
                            let path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let new_name = msg.get("new_name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let parent = msg.get("parent").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let p_fh = proxy.clone();
                            thread::spawn(move || match rename_entry(&path, &new_name) {
                                Ok(_) => {
                                    if let Ok((cur_path, entries)) = list_directory(&parent) {
                                        let _ = p_fh.send_event(UserEvent::SendToHome(json!({
                                            "type": "fh_list_result",
                                            "path": cur_path,
                                            "entries": entries,
                                            "toast": format!("✏️ 已重命名为「{}」", new_name),
                                        })));
                                    }
                                }
                                Err(e) => {
                                    let _ = p_fh.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                }
                            });
                        }
                        "fh_delete_trash" => {
                            let path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let parent = msg.get("parent").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let p_fh = proxy.clone();
                            thread::spawn(move || match delete_to_recycle_bin(&path) {
                                Ok(()) => {
                                    if let Ok((cur_path, entries)) = list_directory(&parent) {
                                        let _ = p_fh.send_event(UserEvent::SendToHome(json!({
                                            "type": "fh_list_result",
                                            "path": cur_path,
                                            "entries": entries,
                                            "toast": "🗑 已安全移入回收站",
                                        })));
                                    }
                                }
                                Err(e) => {
                                    let _ = p_fh.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                }
                            });
                        }
                        "fh_closed" => {
                            let restore_prev = msg.get("restore_prev").and_then(|v| v.as_bool()).unwrap_or(false);
                            if restore_prev && filehub_opened_over_external {
                                filehub_opened_over_external = false;
                                if let Some((StageTarget::BuiltinBrowser(wid), _)) = stage_memory.resolve_live_target(
                                    |id| browser_wins.iter().any(|b| b.win_id == id),
                                    is_window_alive,
                                ) {
                                    if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                        win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                        hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                        let _ = show_app_window_fullscreen(bw.hwnd, true);
                                        bw.window.set_focus();
                                        let _ = bw.webview.focus();
                                        return;
                                    }
                                }
                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, true);
                            } else {
                                filehub_opened_over_external = false;
                            }
                        }
                        "launch_installed_app" => {
                            let path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let title = msg.get("title").and_then(|v| v.as_str()).unwrap_or("应用").to_string();
                            if !path.is_empty() {
                                win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                let p_launch = proxy.clone();
                                thread::spawn(move || {
                                    if let Err(e) = launch_target(&path, None) {
                                        let _ = p_launch.send_event(UserEvent::SendToHome(json!({
                                            "type": "toast",
                                            "message": format!("启动「{}」失败: {}", title, e),
                                        })));
                                    }
                                });
                            }
                        }
                        "fh_open" => {
                            let path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if !path.is_empty() {
                                filehub_opened_over_external = false;
                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                thread::spawn(move || {
                                    let _ = launch_target(&path, None);
                                });
                            }
                        }
                        "fh_reveal" => {
                            let path = msg.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if !path.is_empty() {
                                filehub_opened_over_external = false;
                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                thread::spawn(move || {
                                    let _ = reveal_in_explorer(&path);
                                });
                            }
                        }
                        // ===== VisionOS Control Center (Wi-Fi / Bluetooth / Power / Mic) =====
                        "cc_get_snapshot" => {
                            if !CC_SNAP_IN_FLIGHT.swap(true, Ordering::AcqRel) {
                                let p_cc = proxy.clone();
                                thread::spawn(move || {
                                    let snap = capture_control_center_snapshot();
                                    CC_SNAP_IN_FLIGHT.store(false, Ordering::Release);
                                    let _ = p_cc.send_event(UserEvent::SendToHome(json!({
                                        "type": "cc_snapshot",
                                        "snapshot": snap,
                                    })));
                                });
                            }
                        }
                        "cc_set_power_mode" => {
                            let mode = msg.get("mode").and_then(|v| v.as_str()).unwrap_or("balanced").to_string();
                            let p_cc = proxy.clone();
                            thread::spawn(move || match set_windows_power_mode(&mode) {
                                Ok(toast) => {
                                    let snap = capture_control_center_fast_state();
                                    let _ = p_cc.send_event(UserEvent::SendToHome(json!({
                                        "type": "cc_snapshot",
                                        "snapshot": snap,
                                        "toast": toast,
                                    })));
                                }
                                Err(e) => {
                                    let _ = p_cc.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                }
                            });
                        }
                        "cc_set_mic_mute" => {
                            let muted = msg.get("muted").and_then(|v| v.as_bool()).unwrap_or(false);
                            let p_cc = proxy.clone();
                            thread::spawn(move || match set_mic_mute(muted) {
                                Ok(m) => {
                                    let snap = capture_control_center_fast_state();
                                    let _ = p_cc.send_event(UserEvent::SendToHome(json!({
                                        "type": "cc_snapshot",
                                        "snapshot": snap,
                                        "toast": if m { "🎙 麦克风已硬件静音" } else { "🎙 麦克风已恢复开启" },
                                    })));
                                }
                                Err(e) => {
                                    let _ = p_cc.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                }
                            });
                        }
                        "cc_connect_wifi" => {
                            let ssid = msg.get("ssid").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let p_cc = proxy.clone();
                            thread::spawn(move || match connect_wifi_ssid(&ssid) {
                                Ok(toast) => {
                                    let _ = p_cc.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": toast })));
                                    thread::sleep(Duration::from_millis(1200));
                                    let snap = capture_control_center_snapshot();
                                    let _ = p_cc.send_event(UserEvent::SendToHome(json!({
                                        "type": "cc_snapshot",
                                        "snapshot": snap,
                                    })));
                                }
                                Err(e) => {
                                    let _ = p_cc.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                }
                            });
                        }
                        // ===== LAN Phone <-> PC Instant Share =====
                        "lan_share_status" => {
                            eval_home(&home_wv, &json!({
                                "type": "lan_share_state",
                                "status": lan_share.status(),
                            }));
                        }
                        "lan_share_start" => {
                            let p_ls = proxy.clone();
                            let ls_ref = Arc::clone(&lan_share);
                            let ls_cb_ref = Arc::clone(&lan_share);
                            match ls_ref.start(move |rec| {
                                if rec.kind == "text" {
                                    if let Some(ref txt) = rec.text {
                                        let _ = copy_text_to_clipboard(txt);
                                    }
                                }
                                let toast = if rec.kind == "file" {
                                    format!("📱 收到手机文件：{}", rec.name)
                                } else {
                                    "📱 收到手机文字，已写入电脑剪贴板".into()
                                };
                                let _ = p_ls.send_event(UserEvent::SendToHome(json!({
                                    "type": "lan_share_state",
                                    "status": ls_cb_ref.status(),
                                    "toast": toast,
                                })));
                            }) {
                                Ok(st) => {
                                    eval_home(&home_wv, &json!({
                                        "type": "lan_share_state",
                                        "status": st,
                                        "toast": "📱 局域网快传已开启，手机扫码即连",
                                    }));
                                }
                                Err(e) => send_toast(&home_wv, &e),
                            }
                        }
                        "lan_share_stop" => {
                            let st = lan_share.stop();
                            eval_home(&home_wv, &json!({
                                "type": "lan_share_state",
                                "status": st,
                                "toast": "📱 已关闭局域网快传端口",
                            }));
                        }
                        "lan_share_send_text" => {
                            let text = msg.get("text").and_then(|v| v.as_str()).unwrap_or("");
                            match lan_share.share_pc_text(text) {
                                Ok(st) => eval_home(&home_wv, &json!({
                                    "type": "lan_share_state",
                                    "status": st,
                                    "toast": "📤 已推送文字到手机端列表",
                                })),
                                Err(e) => send_toast(&home_wv, &e),
                            }
                        }
                        "lan_share_pick_file" => {
                            let ls_ref = Arc::clone(&lan_share);
                            let p_ls = proxy.clone();
                            thread::spawn(move || {
                                if let Some(picked) = pick_path_dialog("all") {
                                    match ls_ref.share_pc_file(&picked) {
                                        Ok(st) => {
                                            let _ = p_ls.send_event(UserEvent::SendToHome(json!({
                                                "type": "lan_share_state",
                                                "status": st,
                                                "toast": "📤 已添加到手机下载列表",
                                            })));
                                        }
                                        Err(e) => {
                                            let _ = p_ls.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                        }
                                    }
                                }
                            });
                        }
                        // ===== System Notification Center & DND =====
                        "notif_get_all" => {
                            let p_nt = proxy.clone();
                            let dnd = notif_dnd_manual.load(Ordering::Relaxed);
                            let game_dnd = cfg.settings.active_mode == "gaming";
                            gaming_mode_shared.store(game_dnd, Ordering::Relaxed);
                            thread::spawn(move || {
                                let items = read_windows_notifications(40);
                                let _ = p_nt.send_event(UserEvent::SendToHome(json!({
                                    "type": "sys_notifications_result",
                                    "items": items,
                                    "dnd_manual": dnd,
                                    "dnd_gaming": game_dnd,
                                })));
                            });
                        }
                        "notif_set_dnd" => {
                            let on = msg.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
                            notif_dnd_manual.store(on, Ordering::Relaxed);
                            eval_home(&home_wv, &json!({
                                "type": "sys_notifications_dnd",
                                "dnd_manual": on,
                                "dnd_gaming": cfg.settings.active_mode == "gaming",
                            }));
                            send_toast(&home_wv, if on { "🔕 已开启免打扰：新通知静默收纳" } else { "🔔 已关闭免打扰：恢复玻璃气泡提醒" });
                        }
                        // ===== Visual Window Snap HUD (Alt+W) =====
                        "snap_open_hud" => {
                            let _ = proxy.send_event(UserEvent::SnapHudHotkey);
                        }
                        "snap_apply_layout" => {
                            let target = msg.get("hwnd").and_then(|v| v.as_i64()).map(|n| n as isize).unwrap_or(snap_target_hwnd);
                            let layout = msg.get("layout").and_then(|v| v.as_str()).unwrap_or("left").to_string();
                            if target != 0 {
                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                snap_window_layout(target, &layout);
                            } else {
                                send_toast(&home_wv, "请先在列表中选择一个要分屏的运行窗口");
                            }
                        }
                        "sysmon_toggle_startup" => {
                            let source = msg.get("source").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let name = msg.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let enabled = msg.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
                            let p_st = proxy.clone();
                            let ic = icons_dir.clone();
                            thread::spawn(move || {
                                match set_startup_entry_enabled(&source, &name, enabled) {
                                    Ok(toast) => {
                                        thread::sleep(Duration::from_millis(320));
                                        let items = list_startup_entries(&ic);
                                        let _ = p_st.send_event(UserEvent::SendToHome(json!({
                                            "type": "sysmon_startup_result",
                                            "items": items,
                                            "toast": toast,
                                        })));
                                    }
                                    Err(e) => {
                                        let items = list_startup_entries(&ic);
                                        let _ = p_st.send_event(UserEvent::SendToHome(json!({
                                            "type": "sysmon_startup_result",
                                            "items": items,
                                            "toast": e,
                                        })));
                                    }
                                }
                            });
                        }
                        "sysmon_kill_group" => {
                            let pids: Vec<u32> = msg
                                .get("pids")
                                .and_then(|v| v.as_array())
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(|x| x.as_u64().map(|n| n as u32))
                                        .collect()
                                })
                                .unwrap_or_default();
                            let label = msg
                                .get("label")
                                .and_then(|v| v.as_str())
                                .unwrap_or("进程组")
                                .to_string();
                            let group_id = msg
                                .get("group_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let force = msg.get("force").and_then(|v| v.as_bool()).unwrap_or(false);
                            let p_sm = proxy.clone();
                            let ic = icons_dir.clone();
                            let bwins = browser_windows_payload(&browser_wins);
                            thread::spawn(move || {
                                match terminate_process_group_ext(&pids, force, false) {
                                    Ok(out) => {
                                        thread::sleep(Duration::from_millis(160));
                                        let (hw, procs, trays) = capture_system_monitor_snapshot(&ic);
                                        let mixer = get_audio_mixer_snapshot(&ic);
                                        let wins = list_running_windows(&ic);
                                        if !out.remaining_pids.is_empty() {
                                            let toast = format!(
                                                "「{}」拦截了温和关闭（可能有未保存内容或最小化到托盘），5 秒内点「强杀」可强制结束",
                                                label
                                            );
                                            let _ = p_sm.send_event(UserEvent::SendToHome(json!({
                                                "type": "sysmon_graceful_blocked",
                                                "group_id": group_id,
                                                "pids": out.remaining_pids,
                                                "label": label,
                                            })));
                                            let _ = p_sm.send_event(UserEvent::SendToHome(json!({
                                                "type": "sysmon_snapshot",
                                                "hardware": hw,
                                                "processes": procs,
                                                "tray_residents": trays,
                                                "mixer": mixer,
                                                "toast": toast,
                                            })));
                                        } else {
                                            let mode_str = if out.used_force { "已强制结束" } else { "已温和退出" };
                                            let proxy_note = if out.cleared_dead_proxy {
                                                " · 已自动清理失效系统代理"
                                            } else {
                                                ""
                                            };
                                            let toast = if out.denied_count > 0 {
                                                format!(
                                                    "{}「{}」{} 个进程（{} 个需管理员权限）{}",
                                                    mode_str, label, out.closed_count, out.denied_count, proxy_note
                                                )
                                            } else {
                                                format!(
                                                    "{}「{}」（{} 个进程）{}",
                                                    mode_str, label, out.closed_count, proxy_note
                                                )
                                            };
                                            let _ = p_sm.send_event(UserEvent::SendToHome(json!({
                                                "type": "sysmon_snapshot",
                                                "hardware": hw,
                                                "processes": procs,
                                                "tray_residents": trays,
                                                "mixer": mixer,
                                                "toast": toast,
                                            })));
                                        }
                                        let _ = p_sm.send_event(UserEvent::SendToHome(json!({
                                            "type": "running_windows_result",
                                            "windows": wins,
                                            "browser_windows": bwins,
                                            "tray_residents": trays,
                                        })));
                                    }
                                    Err(e) => {
                                        let _ = p_sm.send_event(UserEvent::SendToHome(json!({
                                            "type": "toast",
                                            "message": e,
                                        })));
                                    }
                                }
                            });
                        }
                        "sysmon_restart_explorer" => {
                            let p_re = proxy.clone();
                            let ic = icons_dir.clone();
                            let bwins = browser_windows_payload(&browser_wins);
                            thread::spawn(move || {
                                match restart_windows_explorer() {
                                    Ok(toast) => {
                                        thread::sleep(Duration::from_millis(450));
                                        let (hw, procs, trays) = capture_system_monitor_snapshot(&ic);
                                        let mixer = get_audio_mixer_snapshot(&ic);
                                        let wins = list_running_windows(&ic);
                                        let _ = p_re.send_event(UserEvent::SendToHome(json!({
                                            "type": "sysmon_snapshot",
                                            "hardware": hw,
                                            "processes": procs,
                                            "tray_residents": trays,
                                            "mixer": mixer,
                                            "toast": toast,
                                        })));
                                        let _ = p_re.send_event(UserEvent::SendToHome(json!({
                                            "type": "running_windows_result",
                                            "windows": wins,
                                            "browser_windows": bwins,
                                            "tray_residents": trays,
                                        })));
                                    }
                                    Err(e) => {
                                        let _ = p_re.send_event(UserEvent::SendToHome(json!({
                                            "type": "toast",
                                            "message": e,
                                        })));
                                    }
                                }
                            });
                        }
                        "tray_wake" => {
                            let exe_path = msg.get("exe_path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let hidden_hwnd = msg.get("hidden_hwnd").and_then(|v| v.as_i64()).map(|n| n as isize);
                            let label = msg.get("label").and_then(|v| v.as_str()).unwrap_or("后台应用").to_string();
                            sysmon_open = false;
                            sysmon_opened_over_external = false;
                            overview_open = false;
                            hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                            let p_tw = proxy.clone();
                            let ic = icons_dir.clone();
                            let bwins = browser_windows_payload(&browser_wins);
                            thread::spawn(move || {
                                match wake_tray_resident(&exe_path, hidden_hwnd) {
                                    Ok(_) => {
                                        thread::sleep(Duration::from_millis(380));
                                        let wins = list_running_windows(&ic);
                                        let trays = list_tray_residents(&ic, &wins);
                                        let _ = p_tw.send_event(UserEvent::SendToHome(json!({
                                            "type": "running_windows_result",
                                            "windows": wins,
                                            "browser_windows": bwins,
                                            "tray_residents": trays,
                                        })));
                                    }
                                    Err(e) => {
                                        let _ = p_tw.send_event(UserEvent::SendToHome(json!({
                                            "type": "toast",
                                            "message": format!("唤起「{}」失败：{}", label, e),
                                        })));
                                    }
                                }
                            });
                        }
                        "tray_quit" => {
                            let pids: Vec<u32> = msg
                                .get("pids")
                                .and_then(|v| v.as_array())
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(|x| x.as_u64().map(|n| n as u32))
                                        .collect()
                                })
                                .unwrap_or_default();
                            let label = msg.get("label").and_then(|v| v.as_str()).unwrap_or("后台应用").to_string();
                            let force = msg.get("force").and_then(|v| v.as_bool()).unwrap_or(false);
                            let from_cockpit = msg.get("from_cockpit").and_then(|v| v.as_bool()).unwrap_or(false);
                            let p_tq = proxy.clone();
                            let ic = icons_dir.clone();
                            let bwins = browser_windows_payload(&browser_wins);
                            thread::spawn(move || {
                                match terminate_process_group_ext(&pids, force, true) {
                                    Ok(out) => {
                                        thread::sleep(Duration::from_millis(200));
                                        let wins = list_running_windows(&ic);
                                        let trays = list_tray_residents(&ic, &wins);
                                        let proxy_note = if out.cleared_dead_proxy {
                                            " · 已自动清理失效系统代理"
                                        } else {
                                            ""
                                        };
                                        let toast = format!(
                                            "已退出后台「{}」（{} 个进程）{}",
                                            label, out.closed_count, proxy_note
                                        );
                                        if from_cockpit {
                                            let (hw, procs, trays_full) = capture_system_monitor_snapshot(&ic);
                                            let mixer = get_audio_mixer_snapshot(&ic);
                                            let _ = p_tq.send_event(UserEvent::SendToHome(json!({
                                                "type": "sysmon_snapshot",
                                                "hardware": hw,
                                                "processes": procs,
                                                "tray_residents": trays_full,
                                                "mixer": mixer,
                                                "toast": toast,
                                            })));
                                        } else {
                                            let _ = p_tq.send_event(UserEvent::SendToHome(json!({
                                                "type": "toast",
                                                "message": toast,
                                            })));
                                        }
                                        let _ = p_tq.send_event(UserEvent::SendToHome(json!({
                                            "type": "running_windows_result",
                                            "windows": wins,
                                            "browser_windows": bwins,
                                            "tray_residents": trays,
                                        })));
                                    }
                                    Err(e) => {
                                        let _ = p_tq.send_event(UserEvent::SendToHome(json!({
                                            "type": "toast",
                                            "message": e,
                                        })));
                                    }
                                }
                            });
                        }
                        "mixer_set_app_volume" => {
                            let process = msg.get("process").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let volume = msg.get("volume").and_then(|v| v.as_u64()).map(|n| n.min(100) as u8);
                            let muted = msg.get("muted").and_then(|v| v.as_bool());
                            if !process.is_empty() {
                                enqueue_app_volume_cmd(process, volume, muted);
                            }
                        }
                        "mixer_set_master_volume" => {
                            let volume = msg.get("volume").and_then(|v| v.as_u64()).map(|n| n.min(100) as u8);
                            let muted = msg.get("muted").and_then(|v| v.as_bool());
                            enqueue_master_volume_cmd(volume, muted);
                        }
                        "open_peripheral_driver" => {
                            let url = msg.get("url").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let name = msg.get("name").and_then(|v| v.as_str()).unwrap_or("外设网页驱动").to_string();
                            let kill_conflict = msg.get("kill_conflict").and_then(|v| v.as_bool()).unwrap_or(false);
                            let ignore_conflict = msg.get("ignore_conflict").and_then(|v| v.as_bool()).unwrap_or(false);
                            if is_safe_http_url(&url) {
                                if !ignore_conflict {
                                    if let Some(conflict) = detect_conflicting_hid_drivers(&url) {
                                        if !kill_conflict {
                                            eval_home(
                                                &home_wv,
                                                &json!({
                                                    "type": "peripheral_driver_conflict",
                                                    "url": url,
                                                    "name": name,
                                                    "conflict_name": conflict.display_name,
                                                    "conflict_pids": conflict.pids,
                                                }),
                                            );
                                            return;
                                        }
                                        let _ = terminate_process_group_ext(&conflict.pids, true, true);
                                        thread::sleep(Duration::from_millis(240));
                                    }
                                }
                                overview_open = false;
                                sysmon_open = false;
                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                if launch_url_in_edge_app(&url, false) {
                                    let prefix = if kill_conflict {
                                        "⚡ 已退出本地冲突驱动并用 Edge 打开"
                                    } else {
                                        "⚡ 已用 Edge 独立窗打开"
                                    };
                                    send_toast(&home_wv, &format!("{}「{}」（支持 WebHID）", prefix, name));
                                } else {
                                    send_toast(&home_wv, "打开 Edge 独立窗失败，请检查 Microsoft Edge 安装");
                                }
                                if kill_conflict {
                                    let p_drv = proxy.clone();
                                    let ic = icons_dir.clone();
                                    let bwins = browser_windows_payload(&browser_wins);
                                    thread::spawn(move || {
                                        let wins = list_running_windows(&ic);
                                        let trays = list_tray_residents(&ic, &wins);
                                        let _ = p_drv.send_event(UserEvent::SendToHome(json!({
                                            "type": "running_windows_result",
                                            "windows": wins,
                                            "browser_windows": bwins,
                                            "tray_residents": trays,
                                        })));
                                    });
                                }
                            } else {
                                send_toast(&home_wv, "驱动网址无效（需以 https:// 或 http:// 开头）");
                            }
                        }
                        "save_peripheral_drivers" => {
                            if let Some(arr) = msg.get("drivers").and_then(|v| v.as_array()) {
                                let mut parsed: Vec<PeripheralDriver> = Vec::new();
                                for item in arr {
                                    if let Ok(mut drv) = serde_json::from_value::<PeripheralDriver>(item.clone()) {
                                        drv.name = drv.name.trim().to_string();
                                        drv.url = drv.url.trim().to_string();
                                        if !drv.name.is_empty() && is_safe_http_url(&drv.url) {
                                            if drv.id.trim().is_empty() {
                                                drv.id = format!("drv-{}", parsed.len() + 1);
                                            }
                                            if drv.icon.trim().is_empty() {
                                                drv.icon = match drv.device_type.as_str() {
                                                    "keyboard" => "⌨️".into(),
                                                    "mouse" => "🖱️".into(),
                                                    "audio" => "🎧".into(),
                                                    _ => "🎛️".into(),
                                                };
                                            }
                                            parsed.push(drv);
                                        }
                                    }
                                }
                                cfg.peripheral_drivers = parsed;
                                save_config_async(&config_path, &cfg);
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                send_toast(&home_wv, "🎛️ 外设网页驱动列表已保存");
                            }
                        }
                        "vpn_get_snapshot" => {
                            let p_vpn = proxy.clone();
                            thread::spawn(move || {
                                let snap = fetch_vpn_snapshot();
                                let _ = p_vpn.send_event(UserEvent::SendToHome(json!({
                                    "type": "vpn_snapshot",
                                    "snapshot": snap,
                                })));
                            });
                        }
                        "vpn_set_mode" => {
                            let mode = msg.get("mode").and_then(|v| v.as_str()).unwrap_or("rule").to_string();
                            let p_vpn = proxy.clone();
                            thread::spawn(move || {
                                match set_vpn_mode(&mode) {
                                    Ok(snap) => {
                                        let label = match snap.mode.as_str() {
                                            "global" => "全局模式",
                                            "direct" => "直连模式",
                                            _ => "规则模式",
                                        };
                                        let _ = p_vpn.send_event(UserEvent::SendToHome(json!({
                                            "type": "vpn_snapshot",
                                            "snapshot": snap,
                                            "toast": format!("🌐 VPN 已切换至{}", label),
                                        })));
                                    }
                                    Err(e) => {
                                        let _ = p_vpn.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                    }
                                }
                            });
                        }
                        "vpn_set_tun" => {
                            let enable = msg.get("enable").and_then(|v| v.as_bool()).unwrap_or(false);
                            let p_vpn = proxy.clone();
                            thread::spawn(move || {
                                match set_vpn_tun(enable) {
                                    Ok(snap) => {
                                        let _ = p_vpn.send_event(UserEvent::SendToHome(json!({
                                            "type": "vpn_snapshot",
                                            "snapshot": snap,
                                            "toast": if enable { "🛡️ TUN 虚拟网卡已开启" } else { "🛡️ TUN 虚拟网卡已关闭" },
                                        })));
                                    }
                                    Err(e) => {
                                        let _ = p_vpn.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                    }
                                }
                            });
                        }
                        "vpn_set_system_proxy" => {
                            let enable = msg.get("enable").and_then(|v| v.as_bool()).unwrap_or(true);
                            let port = msg.get("port").and_then(|v| v.as_u64()).unwrap_or(7897) as u16;
                            let p_vpn = proxy.clone();
                            thread::spawn(move || {
                                match set_windows_system_proxy(enable, port) {
                                    Ok(()) => {
                                        let snap = fetch_vpn_snapshot();
                                        let _ = p_vpn.send_event(UserEvent::SendToHome(json!({
                                            "type": "vpn_snapshot",
                                            "snapshot": snap,
                                            "toast": if enable { "🌐 系统代理已开启" } else { "🌐 系统代理已关闭" },
                                        })));
                                    }
                                    Err(e) => {
                                        let _ = p_vpn.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                    }
                                }
                            });
                        }
                        "vpn_select_node" => {
                            let group = msg.get("group").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let node = msg.get("node").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if !group.is_empty() && !node.is_empty() {
                                let p_vpn = proxy.clone();
                                thread::spawn(move || {
                                    match select_vpn_node(&group, &node) {
                                        Ok(snap) => {
                                            let _ = p_vpn.send_event(UserEvent::SendToHome(json!({
                                                "type": "vpn_snapshot",
                                                "snapshot": snap,
                                                "toast": format!("⚡ 已切至节点：{}", node),
                                            })));
                                        }
                                        Err(e) => {
                                            let _ = p_vpn.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                        }
                                    }
                                });
                            }
                        }
                        "vpn_test_group" => {
                            let group = msg.get("group").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if !group.is_empty() {
                                let p_vpn = proxy.clone();
                                thread::spawn(move || {
                                    match test_vpn_group_delays(&group) {
                                        Ok((delays, snap)) => {
                                            let _ = p_vpn.send_event(UserEvent::SendToHome(json!({
                                                "type": "vpn_snapshot",
                                                "snapshot": snap,
                                                "toast": format!("⚡ 测速完成：{} 个节点响应", delays.len()),
                                            })));
                                        }
                                        Err(e) => {
                                            let _ = p_vpn.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                        }
                                    }
                                });
                            }
                        }
                        "vpn_set_gaming_auto_direct" => {
                            let on = msg.get("enable").and_then(|v| v.as_bool()).unwrap_or(false);
                            cfg.settings.vpn_gaming_auto_direct = on;
                            save_config_async(&config_path, &cfg);
                            sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            send_toast(&home_wv, if on { "🎮 已开启：切游戏桌面自动直连，回日常桌面自动恢复规则" } else { "已关闭游戏桌面自动直连" });
                        }
                        "favorite_current_song" => {
                            let (title, artist) = last_music_state
                                .read()
                                .ok()
                                .and_then(|g| {
                                    g.as_ref().map(|v| (
                                        v.get("title").and_then(|x| x.as_str()).unwrap_or("").trim().to_string(),
                                        v.get("artist").and_then(|x| x.as_str()).unwrap_or("").trim().to_string(),
                                    ))
                                })
                                .unwrap_or_default();
                            if !title.is_empty() {
                                let dd = data_dir.clone();
                                let t_c = title.clone();
                                let a_c = artist.clone();
                                thread::spawn(move || {
                                    add_favorite_song(&dd, String::new(), t_c, a_c);
                                });
                                send_toast(&home_wv, &format!("♥ 已收藏《{}》到喜欢库", title));
                            } else {
                                send_toast(&home_wv, "当前没有正在播放的歌曲可收藏");
                            }
                        }
                        "calendar_get_month" => {
                            let today = local_solar_today();
                            let year = msg
                                .get("year")
                                .and_then(|v| v.as_i64())
                                .map(|v| (v as i32).clamp(1900, 2100))
                                .unwrap_or(today.year);
                            let month = msg
                                .get("month")
                                .and_then(|v| v.as_u64())
                                .map(|v| (v as u8).clamp(1, 12))
                                .unwrap_or(today.month);
                            let view = build_calendar_month_view(year, month, today, &cfg.calendar_events);
                            eval_home(
                                &home_wv,
                                &json!({
                                    "type": "calendar_month_result",
                                    "view": view,
                                }),
                            );
                        }
                        "calendar_preview_input" => {
                            let raw_date = msg.get("raw_date").and_then(|v| v.as_str()).unwrap_or("");
                            let input_cal = msg
                                .get("input_calendar")
                                .and_then(|v| v.as_str())
                                .unwrap_or("solar");
                            let cel_mode = msg
                                .get("celebrate_mode")
                                .and_then(|v| v.as_str())
                                .unwrap_or("lunar");
                            let is_leap = msg
                                .get("orig_is_leap")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            let kind = msg
                                .get("kind")
                                .and_then(|v| v.as_str())
                                .unwrap_or("birthday");
                            let today = local_solar_today();
                            if let Some((y, m, d, is_id_card)) = parse_id_or_date_input(raw_date) {
                                let probe = CalendarEvent {
                                    id: "preview".into(),
                                    name: "预览".into(),
                                    kind: kind.to_string(),
                                    input_calendar: input_cal.to_string(),
                                    celebrate_mode: "both".to_string(),
                                    orig_year: y,
                                    orig_month: m,
                                    orig_day: d,
                                    orig_is_leap: is_leap && input_cal == "lunar",
                                    remind_days: 3,
                                    note: String::new(),
                                };
                                if let Some(origin) = resolve_event_origin(&probe) {
                                    let occs_this = project_event_in_solar_year(&probe, today.year, today);
                                    let occs_next = project_event_in_solar_year(&probe, today.year + 1, today);
                                    let pick = |cal: &str| {
                                        occs_this
                                            .iter()
                                            .chain(occs_next.iter())
                                            .filter(|o| o.occ_calendar == cal && o.days_until >= 0)
                                            .min_by_key(|o| o.days_until)
                                            .cloned()
                                    };
                                    eval_home(
                                        &home_wv,
                                        &json!({
                                            "type": "calendar_preview_result",
                                            "ok": true,
                                            "is_id_card": is_id_card,
                                            "parsed_year": y,
                                            "parsed_month": m,
                                            "parsed_day": d,
                                            "celebrate_mode": cel_mode,
                                            "origin": origin,
                                            "next_lunar": pick("lunar"),
                                            "next_solar": pick("solar"),
                                        }),
                                    );
                                } else {
                                    eval_home(
                                        &home_wv,
                                        &json!({
                                            "type": "calendar_preview_result",
                                            "ok": false,
                                            "error": "日期超出 1900~2100 支持范围或无效农历日",
                                        }),
                                    );
                                }
                            } else {
                                eval_home(
                                    &home_wv,
                                    &json!({
                                        "type": "calendar_preview_result",
                                        "ok": false,
                                        "error": "支持 1998-05-12、19980512 或直接粘贴 18 位身份证号（仅提取出生日期、绝不保存号码）",
                                    }),
                                );
                            }
                        }
                        "calendar_upsert_event" => {
                            let name = msg
                                .get("name")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            let raw_date = msg.get("raw_date").and_then(|v| v.as_str()).unwrap_or("");
                            let parsed = if !raw_date.trim().is_empty() {
                                parse_id_or_date_input(raw_date).map(|(y, m, d, _)| (y, m, d))
                            } else {
                                match (
                                    msg.get("orig_year").and_then(|v| v.as_i64()),
                                    msg.get("orig_month").and_then(|v| v.as_u64()),
                                    msg.get("orig_day").and_then(|v| v.as_u64()),
                                ) {
                                    (Some(y), Some(m), Some(d)) => Some((y as i32, m as u8, d as u8)),
                                    _ => None,
                                }
                            };
                            if name.is_empty() {
                                send_toast(&home_wv, "请填写姓名或纪念日名称");
                                return;
                            }
                            let Some((orig_year, orig_month, orig_day)) = parsed else {
                                send_toast(&home_wv, "日期格式无效（支持 1998-05-12 / 19980512 / 18位身份证号）");
                                return;
                            };
                            let input_calendar = match msg.get("input_calendar").and_then(|v| v.as_str()) {
                                Some("lunar") => "lunar".to_string(),
                                _ => "solar".to_string(),
                            };
                            let celebrate_mode = match msg.get("celebrate_mode").and_then(|v| v.as_str()) {
                                Some("solar") => "solar".to_string(),
                                Some("both") => "both".to_string(),
                                _ => "lunar".to_string(),
                            };
                            let kind = match msg.get("kind").and_then(|v| v.as_str()) {
                                Some("anniversary") => "anniversary".to_string(),
                                Some("event") => "event".to_string(),
                                _ => "birthday".to_string(),
                            };
                            let orig_is_leap = input_calendar == "lunar"
                                && msg.get("orig_is_leap").and_then(|v| v.as_bool()).unwrap_or(false);
                            let remind_days = msg
                                .get("remind_days")
                                .and_then(|v| v.as_u64())
                                .map(|v| (v as u8).min(30))
                                .unwrap_or(3);
                            let note = msg
                                .get("note")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            let existing_id = msg
                                .get("id")
                                .and_then(|v| v.as_str())
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty());
                            let id = existing_id.clone().unwrap_or_else(|| format!("cal-{}", now_secs()));
                            let ev = CalendarEvent {
                                id: id.clone(),
                                name: name.clone(),
                                kind,
                                input_calendar,
                                celebrate_mode,
                                orig_year,
                                orig_month,
                                orig_day,
                                orig_is_leap,
                                remind_days,
                                note,
                            };
                            if resolve_event_origin(&ev).is_none() {
                                send_toast(&home_wv, "该日期无法换算，请检查年月日范围 (1900~2100)");
                                return;
                            }
                            if let Some(slot) = cfg.calendar_events.iter_mut().find(|e| e.id == id) {
                                *slot = ev;
                            } else {
                                cfg.calendar_events.push(ev);
                            }
                            let today = local_solar_today();
                            // Clear stale reminders for this edited event before re-syncing
                            let rem_prefix = format!("calrem-{}-", id);
                            cfg.todos.retain(|t| !t.id.starts_with(&rem_prefix));
                            let rem_added = sync_calendar_reminders_to_todos(
                                &cfg.calendar_events,
                                &mut cfg.todos,
                                today,
                                now_secs(),
                            );
                            if rem_added {
                                let _ = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
                            }
                            save_config_async(&config_path, &cfg);
                            sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                            if cfg.settings.top_hud_enabled {
                                if rem_added && !top_hud_visible {
                                    let (hw, hh) = show_top_hud_overlay_top_right(
                                        top_hud_hwnd,
                                        cfg.settings.hud_offset_x,
                                        cfg.settings.hud_offset_y,
                                    );
                                    let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                                    let _ = top_hud_wv.set_visible(true);
                                    top_hud_visible = true;
                                    eval_top_hud(&top_hud_wv, &json!({ "type": "hud_font", "font_px": cfg.settings.hud_font_px }));
                                }
                                if top_hud_visible {
                                    eval_top_hud(&top_hud_wv, &json!({ "type": "hud_sync_todos", "todos": cfg.todos }));
                                }
                            }
                            let view_y = msg
                                .get("view_year")
                                .and_then(|v| v.as_i64())
                                .map(|v| (v as i32).clamp(1900, 2100))
                                .unwrap_or(today.year);
                            let view_m = msg
                                .get("view_month")
                                .and_then(|v| v.as_u64())
                                .map(|v| (v as u8).clamp(1, 12))
                                .unwrap_or(today.month);
                            let view = build_calendar_month_view(view_y, view_m, today, &cfg.calendar_events);
                            eval_home(&home_wv, &json!({ "type": "calendar_month_result", "view": view }));
                            send_toast(&home_wv, &format!("🎂 已保存「{}」并自动标注今年公历/农历", name));
                        }
                        "calendar_delete_event" => {
                            if let Some(id) = msg.get("id").and_then(|v| v.as_str()) {
                                cfg.calendar_events.retain(|e| e.id != id);
                                let rem_prefix = format!("calrem-{}-", id);
                                cfg.todos.retain(|t| !t.id.starts_with(&rem_prefix));
                                save_config_async(&config_path, &cfg);
                                sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                                if cfg.settings.top_hud_enabled && top_hud_visible {
                                    eval_top_hud(&top_hud_wv, &json!({ "type": "hud_sync_todos", "todos": cfg.todos }));
                                }
                                let today = local_solar_today();
                                let view_y = msg
                                    .get("view_year")
                                    .and_then(|v| v.as_i64())
                                    .map(|v| (v as i32).clamp(1900, 2100))
                                    .unwrap_or(today.year);
                                let view_m = msg
                                    .get("view_month")
                                    .and_then(|v| v.as_u64())
                                    .map(|v| (v as u8).clamp(1, 12))
                                    .unwrap_or(today.month);
                                let view = build_calendar_month_view(view_y, view_m, today, &cfg.calendar_events);
                                eval_home(&home_wv, &json!({ "type": "calendar_month_result", "view": view }));
                                send_toast(&home_wv, "已删除日历记录");
                            }
                        }
                        "add_todo" => {
                            if let Some(text) = msg.get("text").and_then(|v| v.as_str()) {
                                let t = text.trim();
                                if !t.is_empty() {
                                    cfg.todos.insert(
                                        0,
                                        TodoItem {
                                            id: format!("todo-{}", now_secs()),
                                            text: t.to_string(),
                                            done: false,
                                            created_at: now_secs(),
                                        },
                                    );
                                    let evicted = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
                                    save_config_async(&config_path, &cfg);
                                    if !evicted.is_empty() {
                                        eval_home(&home_wv, &json!({ "type": "todo_evict_anim", "evicted": evicted }));
                                    }
                                    sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                    if cfg.settings.top_hud_enabled {
                                        if !top_hud_visible {
                                            let (hw, hh) = show_top_hud_overlay_top_right(top_hud_hwnd, cfg.settings.hud_offset_x, cfg.settings.hud_offset_y);
                                            let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                                            let _ = top_hud_wv.set_visible(true);
                                            top_hud_visible = true;
                                            eval_top_hud(&top_hud_wv, &json!({ "type": "hud_font", "font_px": cfg.settings.hud_font_px }));
                                        }
                                        eval_top_hud(&top_hud_wv, &json!({ "type": "hud_sync_todos", "todos": cfg.todos }));
                                    }
                                }
                            }
                        }
                        "toggle_todo" => {
                            if let Some(id) = msg.get("id").and_then(|v| v.as_str()) {
                                let mut completed_text: Option<String> = None;
                                if let Some(td) = cfg.todos.iter_mut().find(|t| t.id == id) {
                                    td.done = !td.done;
                                    if td.done {
                                        completed_text = Some(td.text.clone());
                                    }
                                }
                                save_config_async(&config_path, &cfg);
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                if cfg.settings.top_hud_enabled {
                                    eval_top_hud(&top_hud_wv, &json!({ "type": "hud_sync_todos", "todos": cfg.todos }));
                                }
                                if let Some(txt) = completed_text {
                                    eval_home(
                                        &home_wv,
                                        &json!({
                                            "type": "task_done_banner",
                                            "title": "待办任务已完成",
                                            "detail": txt,
                                            "speak": false,
                                        }),
                                    );
                                }
                            }
                        }
                        "delete_todo" => {
                            if let Some(id) = msg.get("id").and_then(|v| v.as_str()) {
                                cfg.todos.retain(|t| t.id != id);
                                save_config_async(&config_path, &cfg);
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                if cfg.settings.top_hud_enabled {
                                    eval_top_hud(&top_hud_wv, &json!({ "type": "hud_sync_todos", "todos": cfg.todos }));
                                }
                            }
                        }
                        "get_system_diagnostics" => {
                            let ddir_d = data_dir.clone();
                            let p_d = proxy.clone();
                            thread::spawn(move || {
                                let mut diag = run_environment_diagnostics(&ddir_d);
                                let (ram_mb, proc_cnt) = measure_process_tree_memory_mb();
                                if let Some(obj) = diag.as_object_mut() {
                                    obj.insert(
                                        "memory".into(),
                                        json!({
                                            "total_mb": ram_mb,
                                            "proc_count": proc_cnt,
                                            "auto_trim_mins": 15,
                                            "auto_cache_mins": 30,
                                        }),
                                    );
                                }
                                let _ = p_d.send_event(UserEvent::SendToHome(json!({
                                    "type": "system_diagnostics",
                                    "diagnostics": diag,
                                })));
                            });
                        }
                        "clean_caches" => {
                            let ddir_c = data_dir.clone();
                            let p_c = proxy.clone();
                            eval_home(&home_wv, &json!({ "type": "periodic_gc_hygiene" }));
                            thread::spawn(move || {
                                let res = prune_stale_caches(&ddir_c, true);
                                let (ram_before, ram_after, trimmed) = trim_immersivedeck_process_tree_memory();
                                let ram_freed = (ram_before - ram_after).max(0.0);
                                let mut diag = run_environment_diagnostics(&ddir_c);
                                let (ram_mb, proc_cnt) = measure_process_tree_memory_mb();
                                if let Some(obj) = diag.as_object_mut() {
                                    obj.insert(
                                        "memory".into(),
                                        json!({
                                            "total_mb": ram_mb,
                                            "proc_count": proc_cnt,
                                            "auto_trim_mins": 15,
                                            "auto_cache_mins": 30,
                                        }),
                                    );
                                }
                                let freed = res["freed_mb"].as_f64().unwrap_or(0.0);
                                let cnt = res["removed_files"].as_u64().unwrap_or(0);
                                let _ = p_c.send_event(UserEvent::SendToHome(json!({
                                    "type": "system_diagnostics",
                                    "diagnostics": diag,
                                })));
                                let _ = p_c.send_event(UserEvent::SendToHome(json!({
                                    "type": "toast",
                                    "message": format!(
                                        "⚡ 已释放内存 {:.0} MB（瘦身 {} 个进程）+ 清理缓存 {:.1} MB（{} 个临时文件，登录态已保留）",
                                        ram_freed, trimmed, freed, cnt
                                    ),
                                })));
                            });
                        }
                        "reload_home_ui" => {
                            thread::spawn(|| {
                                let _ = trim_immersivedeck_process_tree_memory();
                            });
                            let _ = home_wv.evaluate_script("window.location.reload();");
                        }
                        "save_ai_config" => {
                            if let Some(url) = msg.get("api_base_url").and_then(|v| v.as_str()) {
                                if !url.trim().is_empty() {
                                    cfg.settings.ai.api_base_url = url.trim().to_string();
                                }
                            }
                            if let Some(m) = msg.get("model").and_then(|v| v.as_str()) {
                                if !m.trim().is_empty() {
                                    cfg.settings.ai.model = m.trim().to_string();
                                }
                            }
                            if let Some(tts) = msg.get("tts_enabled").and_then(|v| v.as_bool()) {
                                cfg.settings.ai.tts_enabled = tts;
                            }
                            if let Some(v) = msg.get("tts_voice").and_then(|v| v.as_str()) {
                                if !v.trim().is_empty() {
                                    cfg.settings.ai.tts_voice = v.trim().to_string();
                                }
                            }
                            if let Some(hw) = msg.get("hotwords").and_then(|v| v.as_str()) {
                                let parsed: Vec<String> = hw
                                    .split(|c| c == ',' || c == '，' || c == '\n' || c == ';' || c == '；')
                                    .map(|s| s.trim().to_string())
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                if !parsed.is_empty() {
                                    cfg.settings.ai.hotwords = parsed;
                                }
                            }
                            if let Some(key) = msg.get("api_key").and_then(|v| v.as_str()) {
                                if !key.trim().is_empty() {
                                    let _ = save_api_key(&data_dir, key);
                                }
                            }
                            save_config_async(&config_path, &cfg);
                            sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            send_toast(&home_wv, "AI 语音副驾驶配置已保存");
                        }
                        "save_script_tool" => {
                            if let Some(raw) = msg.get("tool") {
                                if let Ok(st) = serde_json::from_value::<ScriptTool>(raw.clone()) {
                                    if let Some(slot) = cfg.script_tools.iter_mut().find(|s| s.id == st.id) {
                                        *slot = st;
                                    } else {
                                        cfg.script_tools.push(st);
                                    }
                                    let evicted = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
                                    save_config_async(&config_path, &cfg);
                                    if !evicted.is_empty() {
                                        eval_home(&home_wv, &json!({ "type": "todo_evict_anim", "evicted": evicted }));
                                    }
                                    sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                    send_toast(&home_wv, "封装脚本工具已保存");
                                }
                            }
                        }
                        "delete_script_tool" => {
                            if let Some(id) = msg.get("id").and_then(|v| v.as_str()) {
                                cfg.script_tools.retain(|s| s.id != id);
                                save_config_async(&config_path, &cfg);
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                send_toast(&home_wv, "已删除该封装脚本");
                            }
                        }
                        "run_script_tool" => {
                            if let Some(id) = msg.get("id").and_then(|v| v.as_str()) {
                                if let Some(st) = cfg.script_tools.iter().find(|s| s.id == id).cloned() {
                                    let p = proxy.clone();
                                    thread::spawn(move || {
                                        let res = run_script_tool_ps(&st.command_ps);
                                        let (ok, text) = match res {
                                            Ok(out) => (true, out),
                                            Err(err) => (false, err),
                                        };
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "script_tool_result",
                                            "name": st.name,
                                            "ok": ok,
                                            "output": text,
                                        })));
                                    });
                                }
                            }
                        }
                        "ai_plan" => {
                            let user_text = msg.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let req_id = msg.get("req_id").and_then(|v| v.as_u64()).unwrap_or(0);
                            if user_text.is_empty() || is_ambient_noise_utterance(&user_text) {
                                return;
                            }
                            let history: Vec<ChatTurn> = msg
                                .get("history")
                                .and_then(|v| serde_json::from_value(v.clone()).ok())
                                .unwrap_or_default();
                            let pending_summary = msg
                                .get("pending_plan_summary")
                                .and_then(|v| v.as_str())
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty());

                            // Tier-0: 0ms Local Fast-Path Intent Router (context-aware of currently playing music!)
                            let is_music_active = last_music_state
                                .read()
                                .ok()
                                .and_then(|g| {
                                    g.as_ref().map(|v| {
                                        v.get("active").and_then(|x| x.as_bool()).unwrap_or(false)
                                            && v.get("playing").and_then(|x| x.as_bool()).unwrap_or(false)
                                    })
                                })
                                .unwrap_or(false);
                            if let Some(mut fast_plan) = try_fast_local_intent_with_context(&user_text, &history, &cfg, is_music_active) {
                                if fast_plan.plan_steps.first().map(|s| s.tool.as_str()) == Some("query_turrets") {
                                    let turrets = get_cached_live_turrets(&data_dir);
                                    let pack = resolve_voice_pack_for_task(&cfg, "turret");
                                    fast_plan.reply_speech = build_turret_status_briefing(&turrets, &pack);
                                    fast_plan.plan_steps.clear();
                                    eval_home(&home_wv, &json!({
                                        "type": "turret_telemetry",
                                        "turrets": turrets,
                                    }));
                                }
                                eval_home(
                                    &home_wv,
                                    &json!({
                                        "type": "ai_plan_result",
                                        "ok": true,
                                        "plan": fast_plan,
                                        "req_id": req_id,
                                    }),
                                );
                                return;
                            }

                            let api_key = load_api_key(&data_dir);
                            let base_url = cfg.settings.ai.api_base_url.clone();
                            let model = cfg.settings.ai.model.clone();
                            let cfg_clone = cfg.clone();
                            let ddir_ai = data_dir.clone();
                            let p = proxy.clone();
                            let ic = icons_dir.clone();
                            let btitles = collect_live_media_context_lines(&last_music_state, &browser_wins);
                            thread::spawn(move || {
                                let mut rtitles = btitles;
                                for w in list_running_windows(&ic) {
                                    rtitles.push(format!("{}({})", w.title, w.process_name));
                                }
                                let turrets_txt = if mentions_coding_or_turret_context(&user_text) {
                                    format_turrets_for_prompt(&get_cached_live_turrets(&ddir_ai))
                                } else {
                                    String::new()
                                };
                                match request_ai_plan(
                                    &base_url,
                                    &api_key,
                                    &model,
                                    &user_text,
                                    &history,
                                    pending_summary.as_deref(),
                                    &cfg_clone,
                                    &rtitles,
                                    &turrets_txt,
                                ) {
                                    Ok(plan) => {
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "ai_plan_result",
                                            "ok": true,
                                            "plan": plan,
                                            "req_id": req_id,
                                        })));
                                    }
                                    Err(err) => {
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "ai_plan_result",
                                            "ok": false,
                                            "error": err,
                                            "req_id": req_id,
                                        })));
                                    }
                                }
                            });
                        }
                        "ai_execute_plan" => {
                            let steps: Vec<AiPlanStep> = msg
                                .get("steps")
                                .and_then(|v| serde_json::from_value(v.clone()).ok())
                                .unwrap_or_default();
                            let task_title = msg
                                .get("task_title")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            let already_spoke = msg
                                .get("already_spoke")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            let job_id = msg.get("job_id").and_then(|v| v.as_u64()).unwrap_or(0);
                            let has_manage_todo = steps.iter().any(|s| s.tool == "manage_todo");
                            let exec_tone_style = msg
                                .get("tone_style")
                                .and_then(|v| v.as_str())
                                .filter(|s| !s.trim().is_empty())
                                .map(|s| s.to_string())
                                .or_else(|| last_detected_tone.clone());
                            let is_meta_or_alarm = !steps.is_empty()
                                && steps.iter().all(|s| {
                                    matches!(
                                        s.tool.as_str(),
                                        "set_alarm"
                                            | "dismiss_alarm"
                                            | "dismiss_voice"
                                            | "update_preferences"
                                            | "toggle_tts_mute"
                                            | "update_font_size"
                                            | "update_voice_style"
                                            | "nudge_overlay"
                                            | "deck_nav"
                                            | "toggle_always_listen"
                                            | "toggle_cyberus_orb"
                                            | "set_music_scope"
                                            | "clear_music_scope"
                                            | "favorite_current_song"
                                            | "toggle_taskbar"
                                            | "toggle_ime"
                                            | "set_system_dpi"
                                            | "trigger_screenshot"
                                            | "vpn_control"
                                    )
                                });
                            let has_async_work = steps.iter().any(|s| {
                                s.tool == "run_script_tool"
                                    || s.tool == "delegate_to_antigravity"
                                    || s.tool == "fire_turret"
                                    || s.tool == "self_dev_modify"
                                    || s.tool == "gui_operate"
                            });
                            let task_id = format!("ai-task-{}", now_secs());
                            let fallback_label = steps
                                .iter()
                                .map(|s| s.label.as_str())
                                .collect::<Vec<_>>()
                                .join(" · ");
                            let mut logs: Vec<String> = Vec::new();
                            let mut script_jobs: Vec<(String, String)> = Vec::new();
                            let mut delegated_to_agy = false;
                            let mut delegated_via_cli = false;
                            let mut delegated_gui = false;
                            let mut should_dismiss_copilot = false;
                            let mut any_step_failed = false;

                            // After dispatching a user task, enter a peaceful 30s calm window so Cyberus stays quiet
                            // unless the user explicitly says "再帮我..." / "还有一个事..." / "顺便..." / "对了..."!
                            if !steps.is_empty() {
                                voice_ctrl.set_cooldown(30);
                            }
                            for step in steps {
                                match step.tool.as_str() {
                                    "toggle_tts_mute" => {
                                        if let Some(on) = step.args.get("tts_enabled").and_then(|v| v.as_bool()) {
                                            cfg.settings.ai.tts_enabled = on;
                                            if !on {
                                                cfg.settings.top_hud_enabled = true;
                                                tts_duck_flag.store(false, Ordering::Relaxed);
                                                eval_home(&home_wv, &json!({ "type": "stop_tts" }));
                                                if !mic_duck_flag.load(Ordering::Relaxed) {
                                                    let _ = duck_other_app_audio(false, 1.0);
                                                }
                                            }
                                        }
                                        if let Some(gm) = step.args.get("mute_in_game").and_then(|v| v.as_bool()) {
                                            cfg.settings.ai.mute_tts_in_game = gm;
                                        }
                                        save_config_async(&config_path, &cfg);
                                        let _ = proxy.send_event(UserEvent::SendToTopHud(json!({
                                            "type": "hud_push",
                                            "id": "tts-mute-toggle",
                                            "tag": if cfg.settings.ai.tts_enabled { "🔊" } else { "🔇" },
                                            "text": if cfg.settings.ai.tts_enabled { "语音播报已开启" } else { "语音播报已静音 · 仅右上角静默展示" },
                                            "status": "done",
                                            "fade_ms": 3600,
                                        })));
                                        logs.push(if cfg.settings.ai.tts_enabled {
                                            "语音播报已开启".into()
                                        } else {
                                            "语音播报已静音，仅右上角静默展示".into()
                                        });
                                    }
                                    "self_dev_modify" => {
                                        let prompt = step
                                            .args
                                            .get("prompt")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or(&step.label)
                                            .to_string();
                                        let p_stream = proxy.clone();
                                        let p_done = proxy.clone();
                                        let tid_done = task_id.clone();
                                        let ddir_done = data_dir.clone();
                                        let prompt_rec = prompt.clone();
                                        let _ = proxy.send_event(UserEvent::SendToHome(json!({
                                            "type": "self_dev_state",
                                            "running": true,
                                            "current_task": prompt.clone(),
                                            "session_id": read_self_dev_session_id(&data_dir).unwrap_or_default(),
                                            "history": load_self_dev_history(&data_dir),
                                        })));
                                        let launched = spawn_self_dev_cli_task(
                                            data_dir.clone(),
                                            prompt.clone(),
                                            move |tag, line| {
                                                let _ = p_stream.send_event(UserEvent::SendToHome(json!({
                                                    "type": "ai_stream_line",
                                                    "tag": tag,
                                                    "line": line,
                                                    "job_id": job_id,
                                                })));
                                            },
                                            move |ok, summary| {
                                                append_self_dev_history(
                                                    &ddir_done,
                                                    SelfDevRecord {
                                                        id: format!("sd-{}", now_secs()),
                                                        prompt: prompt_rec.clone(),
                                                        summary: summary.chars().take(80).collect(),
                                                        ok,
                                                        finished_at: now_secs(),
                                                    },
                                                );
                                                let _ = p_done.send_event(UserEvent::SendToHome(json!({
                                                    "type": "self_dev_state",
                                                    "running": false,
                                                    "current_task": "",
                                                    "session_id": read_self_dev_session_id(&ddir_done).unwrap_or_default(),
                                                    "history": load_self_dev_history(&ddir_done),
                                                })));
                                                let _ = p_done.send_event(UserEvent::HomeIpc(
                                                    json!({ "type": "complete_todo_by_id", "id": tid_done }).to_string(),
                                                ));
                                                let _ = p_done.send_event(UserEvent::SendToHome(json!({
                                                    "type": "task_done_banner",
                                                    "title": if ok { "主舱专属改装已完成" } else { "主舱改装提示" },
                                                    "detail": summary,
                                                    "job_id": job_id,
                                                    "ok": ok,
                                                    "speak": true,
                                                })));
                                            },
                                        );
                                        if launched {
                                            delegated_to_agy = true;
                                            delegated_via_cli = true;
                                            logs.push("已派发至专属自我迭代 CLI 会话后台修改并热更新".into());
                                        } else {
                                            any_step_failed = true;
                                            logs.push("未检测到 agy.exe CLI".into());
                                        }
                                    }
                                    "dismiss_voice" => {
                                        if voice_overlay_open {
                                            eval_voice_overlay(&voice_ov_wv, &json!({ "type": "force_dissolve", "return_focus": true }));
                                        }
                                        should_dismiss_copilot = true;
                                        logs.push("已收起语音中控".into());
                                    }
                                    "trigger_screenshot" => {
                                        if voice_overlay_open {
                                            voice_overlay_open = false;
                                            voice_overlay_flag.store(false, Ordering::Relaxed);
                                            hide_overlay_window(voice_ov_hwnd);
                                            let _ = voice_ov_wv.set_visible(false);
                                        }
                                        should_dismiss_copilot = true;
                                        let p_sc_ai = proxy.clone();
                                        thread::spawn(move || {
                                            thread::sleep(Duration::from_millis(120));
                                            let _ = p_sc_ai.send_event(UserEvent::ScreenshotHotkey);
                                        });
                                        logs.push("已启动原生截图工作台".into());
                                    }
                                    "vpn_control" => {
                                        let op = step.args.get("op").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                        let mode_arg = step.args.get("mode").and_then(|v| v.as_str()).unwrap_or("rule").to_string();
                                        let kw_arg = step.args.get("keyword").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                        let enable_arg = step.args.get("enable").and_then(|v| v.as_bool()).unwrap_or(true);
                                        let p_vpn_ai = proxy.clone();
                                        thread::spawn(move || {
                                            let msg_out = match op.as_str() {
                                                "mode" => set_vpn_mode(&mode_arg).map(|s| (s, format!("🌐 VPN 已切换至 {} 模式", mode_arg))),
                                                "tun" => set_vpn_tun(enable_arg).map(|s| (s, if enable_arg { "🛡️ TUN 模式已开启".into() } else { "🛡️ TUN 模式已关闭".into() })),
                                                "system_proxy" => {
                                                    let cur = fetch_vpn_snapshot();
                                                    set_windows_system_proxy(enable_arg, cur.mixed_port).map(|_| (fetch_vpn_snapshot(), if enable_arg { "🌐 系统代理已开启".into() } else { "🌐 系统代理已关闭".into() }))
                                                }
                                                "select_keyword" => select_vpn_node_by_keyword(&kw_arg).map(|(_, node, s)| (s, format!("⚡ 已切至最优节点：{}", node))),
                                                "test_delay" => {
                                                    let cur = fetch_vpn_snapshot();
                                                    let grp = cur.active_group.clone();
                                                    if grp.is_empty() {
                                                        Err("未找到代理策略组".into())
                                                    } else {
                                                        test_vpn_group_delays(&grp).map(|(d, s)| (s, format!("⚡ 测速完成：{} 个节点已更新延迟", d.len())))
                                                    }
                                                }
                                                _ => Err("未知 VPN 指令".into()),
                                            };
                                            match msg_out {
                                                Ok((snap, note)) => {
                                                    let _ = p_vpn_ai.send_event(UserEvent::SendToHome(json!({
                                                        "type": "vpn_snapshot",
                                                        "snapshot": snap,
                                                        "toast": note,
                                                    })));
                                                }
                                                Err(e) => {
                                                    let _ = p_vpn_ai.send_event(UserEvent::SendToHome(json!({ "type": "toast", "message": e })));
                                                }
                                            }
                                        });
                                        logs.push("已下发 VPN 控制指令".into());
                                    }
                                    "update_font_size" => {
                                        let target = step.args.get("target").and_then(|v| v.as_str()).unwrap_or("both");
                                        let delta = step.args.get("delta").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                                        let exact_px = step.args.get("exact_px").and_then(|v| v.as_i64()).map(|n| n as i32);
                                        let reset = step.args.get("reset").and_then(|v| v.as_bool()).unwrap_or(false);
                                        if target == "voice" || target == "both" {
                                            cfg.settings.voice_font_px = if reset {
                                                15
                                            } else if let Some(px) = exact_px {
                                                px.clamp(11, 22)
                                            } else {
                                                (cfg.settings.voice_font_px + delta).clamp(11, 22)
                                            };
                                            eval_voice_overlay(&voice_ov_wv, &json!({
                                                "type": "overlay_style",
                                                "style": cfg.settings.voice_style,
                                                "accent": cfg.settings.voice_accent,
                                                "scale_pct": cfg.settings.voice_scale_pct,
                                                "font_px": cfg.settings.voice_font_px,
                                            }));
                                        }
                                        if target == "hud" || target == "both" {
                                            cfg.settings.hud_font_px = if reset {
                                                11
                                            } else if let Some(px) = exact_px {
                                                px.clamp(9, 18)
                                            } else {
                                                (cfg.settings.hud_font_px + delta).clamp(9, 18)
                                            };
                                            eval_top_hud(&top_hud_wv, &json!({
                                                "type": "hud_font",
                                                "font_px": cfg.settings.hud_font_px,
                                            }));
                                        }
                                        save_config_async(&config_path, &cfg);
                                        logs.push(format!("字体大小已更新 (语音 {}px · 悬浮任务 {}px)", cfg.settings.voice_font_px, cfg.settings.hud_font_px));
                                    }
                                    "update_voice_style" => {
                                        if let Some(st) = step.args.get("style").and_then(|v| v.as_str()) {
                                            if matches!(st, "prism" | "orb" | "minimal" | "hacker") {
                                                cfg.settings.voice_style = st.to_string();
                                            }
                                        }
                                        if let Some(ac) = step.args.get("accent").and_then(|v| v.as_str()) {
                                            if matches!(ac, "cyan" | "violet" | "rose" | "amber" | "emerald" | "crimson") {
                                                cfg.settings.voice_accent = ac.to_string();
                                            }
                                        }
                                        let sd = step.args.get("scale_delta").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                                        if sd != 0 {
                                            cfg.settings.voice_scale_pct = (cfg.settings.voice_scale_pct + sd).clamp(80, 125);
                                        }
                                        if let Some(dk) = step.args.get("audio_duck").and_then(|v| v.as_bool()) {
                                            cfg.settings.audio_duck_enabled = dk;
                                            audio_duck_enabled_shared.store(dk, Ordering::Relaxed);
                                            if !dk {
                                                let _ = duck_other_app_audio(false, 1.0);
                                            }
                                        }
                                        save_config_async(&config_path, &cfg);
                                        eval_voice_overlay(&voice_ov_wv, &json!({
                                            "type": "overlay_style",
                                            "style": cfg.settings.voice_style,
                                            "accent": cfg.settings.voice_accent,
                                            "scale_pct": cfg.settings.voice_scale_pct,
                                        }));
                                        logs.push("语音中控样式已更新".into());
                                    }
                                    "deck_nav" => {
                                        let act = step.args.get("action").and_then(|v| v.as_str()).unwrap_or("show_main_deck");
                                        match act {
                                            "show_main_deck" => {
                                                overview_open = false;
                                                for bw in &browser_wins {
                                                    minimize_window(bw.hwnd);
                                                }
                                                for w in list_running_windows(&icons_dir) {
                                                    if !w.is_minimized {
                                                        minimize_window(HWND(w.hwnd as *mut _));
                                                    }
                                                }
                                                voice_opened_from_home = true;
                                                last_fg_before_voice = None;
                                                show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                                logs.push("已切回主舱 (Win+D)".into());
                                            }
                                            "win_search" => {
                                                if voice_overlay_open {
                                                    voice_overlay_open = false;
                                                    voice_overlay_flag.store(false, Ordering::Relaxed);
                                                    eval_home(&home_wv, &json!({ "type": "voice_dim", "on": false }));
                                                    hide_overlay_window(voice_ov_hwnd);
                                                    let _ = voice_ov_wv.set_visible(false);
                                                }
                                                overview_open = false;
                                                dismiss_windows_start_menu_if_open();
                                                show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                                eval_home(&home_wv, &json!({ "type": "open_deck_search" }));
                                                logs.push("已拉起主舱全域搜索".into());
                                            }
                                            "toggle_main_deck" => {
                                                let _ = proxy.send_event(UserEvent::HotkeyTriggered);
                                                logs.push("主舱状态已切换".into());
                                            }
                                            "go_back" => {
                                                if voice_opened_from_home || is_exact_window_foreground(hwnd) {
                                                    eval_home(&home_wv, &json!({ "type": "deck_go_back" }));
                                                } else if let Some(prev_h) = last_fg_before_voice {
                                                    if let Some(bw) = browser_wins.iter().find(|b| (b.hwnd.0 as isize) == prev_h) {
                                                        restore_and_focus_window(bw.hwnd);
                                                        let _ = bw.webview.evaluate_script(
                                                            "if(window.history.length>1){window.history.back();}else{window.ipc&&window.ipc.postMessage(JSON.stringify({type:'return_home',url:location.href}));}"
                                                        );
                                                    } else {
                                                        handoff_focus_away_from(voice_ov_hwnd, Some(prev_h));
                                                        thread::spawn(|| {
                                                            thread::sleep(Duration::from_millis(90));
                                                            send_nav_shortcut("alt_left");
                                                        });
                                                    }
                                                } else {
                                                    eval_home(&home_wv, &json!({ "type": "deck_go_back" }));
                                                }
                                                logs.push("已返回上一级".into());
                                            }
                                            _ => {}
                                        }
                                    }
                                    "update_preferences" => {
                                        let kind = step.args.get("kind").and_then(|v| v.as_str()).unwrap_or("set_name");
                                        let val = step.args.get("value").and_then(|v| v.as_str()).unwrap_or("").trim();
                                        if !val.is_empty() {
                                            match kind {
                                                "set_name" => {
                                                    cfg.settings.ai.assistant_name = val.to_string();
                                                    if !cfg.settings.ai.wake_aliases.iter().any(|w| w.eq_ignore_ascii_case(val)) {
                                                        cfg.settings.ai.wake_aliases.insert(0, val.to_string());
                                                    }
                                                }
                                                "add_alias" => {
                                                    if !cfg.settings.ai.wake_aliases.iter().any(|w| w.eq_ignore_ascii_case(val)) {
                                                        cfg.settings.ai.wake_aliases.push(val.to_string());
                                                    }
                                                }
                                                _ => {
                                                    cfg.settings.ai.user_title = val.to_string();
                                                }
                                            }
                                            save_config_async(&config_path, &cfg);
                                            let mut words = cfg.settings.ai.wake_aliases.clone();
                                            words.push(cfg.settings.ai.assistant_name.clone());
                                            voice_ctrl.set_wake_words(&words);
                                            sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                            logs.push(format!("个人偏好已保存：{}", val));
                                        }
                                    }
                                    "nudge_overlay" => {
                                        let target = step.args.get("target").and_then(|v| v.as_str()).unwrap_or("hud").to_string();
                                        let dx = step.args.get("dx").and_then(|v| v.as_i64()).unwrap_or(0);
                                        let dy = step.args.get("dy").and_then(|v| v.as_i64()).unwrap_or(0);
                                        let reset = step.args.get("reset").and_then(|v| v.as_bool()).unwrap_or(false);
                                        let _ = proxy.send_event(UserEvent::HomeIpc(
                                            json!({
                                                "type": "nudge_overlay_pos",
                                                "target": target,
                                                "dx": dx,
                                                "dy": dy,
                                                "reset": reset,
                                            })
                                            .to_string(),
                                        ));
                                        logs.push("悬浮层位置已实时调整".into());
                                    }
                                    "set_alarm" => {
                                        let delay = step.args.get("delay_secs").and_then(|v| v.as_u64()).unwrap_or(60).max(3);
                                        let label = step.args.get("label").and_then(|v| v.as_str()).unwrap_or("时间到啦").to_string();
                                        let disp = step.args.get("time_display").and_then(|v| v.as_str()).unwrap_or("定时").to_string();
                                        let item = AlarmItem {
                                            id: format!("alm-{}", now_secs()),
                                            trigger_at: now_secs() + delay,
                                            label: label.clone(),
                                            time_display: disp.clone(),
                                            fired: false,
                                        };
                                        if let Ok(mut list) = alarms_store.lock() {
                                            list.push(item);
                                            save_alarms(&data_dir, &list);
                                        }
                                        logs.push(format!("已设闹钟：{}（{} · 响铃优先音响/外放）", disp, label));
                                    }
                                    "dismiss_alarm" => {
                                        let _ = proxy.send_event(UserEvent::DismissAlarm);
                                        logs.push("已关闭响铃闹钟".into());
                                    }
                                    "toggle_always_listen" => {
                                        let on = step.args.get("enabled").and_then(|v| v.as_bool()).unwrap_or(!cfg.settings.ai.always_listen_enabled);
                                        cfg.settings.ai.always_listen_enabled = on;
                                        always_listen_shared.store(on, Ordering::Relaxed);
                                        voice_ctrl.set_watch_mode(on);
                                        save_config_async(&config_path, &cfg);
                                        if cfg.settings.orb_enabled && !alarm_ringing {
                                            eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": if on { "idle" } else { "paused" } }));
                                        }
                                        logs.push(if on { "赛博斯常驻唤醒监听已开启".into() } else { "赛博斯常驻唤醒监听已关闭".into() });
                                    }
                                    "toggle_cyberus_orb" => {
                                        let on = step.args.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
                                        cfg.settings.orb_enabled = on;
                                        orb_enabled_shared.store(on, Ordering::Relaxed);
                                        if let Some(c) = step.args.get("corner").and_then(|v| v.as_str()) {
                                            cfg.settings.orb_corner = c.to_string();
                                            if let Ok(mut g) = orb_corner_shared.write() {
                                                *g = c.to_string();
                                            }
                                        }
                                        save_config_async(&config_path, &cfg);
                                        if on {
                                            let (_, _, sw, sh) = show_cyberus_orb_in_corner(
                                                orb_hwnd,
                                                &cfg.settings.orb_corner,
                                                cfg.settings.orb_offset_x,
                                                cfg.settings.orb_offset_y,
                                            );
                                            let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                                            let _ = orb_wv.set_visible(true);
                                            eval_orb(&orb_wv, &json!({
                                                "type": "orb_state",
                                                "mode": if cfg.settings.ai.always_listen_enabled { "idle" } else { "paused" },
                                                "is_light_bg": sample_corner_is_light_bg(&cfg.settings.orb_corner),
                                            }));
                                        } else {
                                            hide_overlay_window(orb_hwnd);
                                        }
                                        logs.push(if on { "赛博斯悬浮微球已更新".into() } else { "赛博斯悬浮微球已隐藏".into() });
                                    }
                                    "open_nexus" => {
                                        let tab = step.args.get("tab").and_then(|v| v.as_str()).unwrap_or("quick");
                                        show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                        eval_home(&home_wv, &json!({ "type": "open_nexus_hub", "tab": tab }));
                                        logs.push("战略中枢 NEXUS 已展开".into());
                                    }
                                    "display_control" => {
                                        let action = step.args.get("action").and_then(|v| v.as_str()).unwrap_or("");
                                        match action {
                                            "open_panel" => {
                                                show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                                eval_home(&home_wv, &json!({ "type": "open_nexus_hub", "tab": "display" }));
                                                logs.push("已展开显示器快捷设置".into());
                                            }
                                            "set_refresh_rate" | "set_resolution" => {
                                                let w = step.args.get("width").and_then(|v| v.as_u64()).map(|v| v as u32);
                                                let h = step.args.get("height").and_then(|v| v.as_u64()).map(|v| v as u32);
                                                let hz = step.args.get("hz").and_then(|v| v.as_u64()).map(|v| v as u32);
                                                let p = proxy.clone();
                                                thread::spawn(move || {
                                                    if set_display_mode(w, h, hz).is_ok() {
                                                        let _ = p.send_event(UserEvent::DisplayChanged);
                                                    }
                                                });
                                                logs.push("正在切换显示模式".into());
                                            }
                                            "apply_style" => {
                                                let q = step.args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim().to_ascii_lowercase();
                                                if let Some(st) = cfg.display_styles.iter().find(|s| {
                                                    s.id.eq_ignore_ascii_case(&q) || s.name.to_ascii_lowercase().contains(&q)
                                                }).cloned() {
                                                    let sname = st.name.clone();
                                                    let gen = next_display_generation();
                                                    thread::spawn(move || {
                                                        let _ = apply_style_values_for_gen(gen, st.brightness, st.contrast, Some(st.sharpness), st.color_preset, st.red, st.green, st.blue, st.scene_mode);
                                                    });
                                                    logs.push(format!("显示器已切换为「{}」风格", sname));
                                                } else {
                                                    logs.push("未找到匹配的屏幕风格预设".into());
                                                }
                                            }
                                            "set_vcp" => {
                                                let code = step.args.get("code").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                                                let val = step.args.get("value").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                                                let gen = next_display_generation();
                                                thread::spawn(move || {
                                                    let _ = set_vcp_value_for_gen(gen, code, val);
                                                });
                                                logs.push(format!("显示器参数 0x{:02X} 已调至 {}", code, val));
                                            }
                                            "restore_baseline" => {
                                                thread::spawn(|| {
                                                    let _ = restore_captured_baseline();
                                                });
                                                logs.push("正在还原显示器初始画质".into());
                                            }
                                            _ => logs.push("未知的显示器控制动作".into()),
                                        }
                                    }
                                    "switch_voice_pack" => {
                                        let pid = step.args.get("pack_id").and_then(|v| v.as_str()).unwrap_or("cyberus_tactical");
                                        cfg.settings.ai.active_voice_pack = pid.to_string();
                                        cfg.settings.ai.disabled_voice_packs.retain(|d| d != pid);
                                        cfg.settings.ai.task_voice_routing.remove("chat");
                                        last_detected_tone = None;
                                        let pack = resolve_voice_pack_for_task(&cfg, "chat");
                                        cfg.settings.ai.tts_voice = pack.voice.clone();
                                        save_config_async(&config_path, &cfg);
                                        tts_ctrl.configure_engine(&cfg, &load_tts_api_key(&data_dir));
                                        sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                        logs.push(format!("赛博斯语音已切换为「{}」", pack.name));
                                    }
                                    "fire_turret" => {
                                        let slot = step.args.get("slot").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
                                        let prompt = step
                                            .args
                                            .get("prompt")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or(&step.label)
                                            .to_string();
                                        let turrets = inspect_live_turrets(&data_dir);
                                        let picked = turrets
                                            .iter()
                                            .find(|t| t.slot == slot)
                                            .or_else(|| turrets.first());
                                        let target_session = picked.map(|t| (t.session_id.clone(), t.source.clone()));
                                        let callsign = picked.map(|t| t.callsign.clone()).unwrap_or_else(|| format!("{}号炮塔", slot));
                                        let p_stream = proxy.clone();
                                        let p_done = proxy.clone();
                                        let tid_done = task_id.clone();
                                        let launched_cli = spawn_antigravity_cli_task(
                                            data_dir.clone(),
                                            prompt.clone(),
                                            target_session,
                                            move |tag, line| {
                                                let _ = p_stream.send_event(UserEvent::SendToHome(json!({
                                                    "type": "ai_stream_line",
                                                    "tag": tag,
                                                    "line": line,
                                                    "job_id": job_id,
                                                })));
                                            },
                                            move |ok, summary| {
                                                let _ = p_done.send_event(UserEvent::HomeIpc(
                                                    json!({ "type": "complete_todo_by_id", "id": tid_done }).to_string(),
                                                ));
                                                let _ = p_done.send_event(UserEvent::SendToHome(json!({
                                                    "type": "task_done_banner",
                                                    "title": if ok { format!("{} 作战达成", callsign) } else { format!("{} 战况提示", callsign) },
                                                    "detail": summary,
                                                    "job_id": job_id,
                                                    "ok": ok,
                                                    "speak": true,
                                                })));
                                            },
                                        );
                                        if launched_cli {
                                            delegated_to_agy = true;
                                            delegated_via_cli = true;
                                            logs.push(format!("已对 {} 号炮塔免确认开火，实时战况同步至作战区", slot));
                                        }
                                    }
                                    "toggle_top_hud" => {
                                        let enabled = step.args.get("enabled").and_then(|v| v.as_bool()).unwrap_or(!cfg.settings.top_hud_enabled);
                                        cfg.settings.top_hud_enabled = enabled;
                                        if let Some(th) = step.args.get("theme").and_then(|v| v.as_str()) {
                                            if matches!(th, "auto" | "cyan" | "violet" | "amber" | "emerald" | "ink") {
                                                cfg.settings.top_hud_theme = th.to_string();
                                            }
                                        }
                                        save_config_async(&config_path, &cfg);
                                        if !enabled {
                                            top_hud_visible = false;
                                            eval_top_hud(&top_hud_wv, &json!({ "type": "hud_clear" }));
                                            hide_overlay_window(top_hud_hwnd);
                                            logs.push("已关闭右上角顶层任务悬浮窗".into());
                                        } else {
                                            let (hw, hh) = show_top_hud_overlay_top_right(
                                                top_hud_hwnd,
                                                cfg.settings.hud_offset_x,
                                                cfg.settings.hud_offset_y,
                                            );
                                            let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                                            let _ = top_hud_wv.set_visible(true);
                                            top_hud_visible = true;
                                            let pal = sample_top_right_bg_adaptive_palette();
                                            eval_top_hud(&top_hud_wv, &json!({
                                                "type": "hud_palette",
                                                "theme": cfg.settings.top_hud_theme,
                                                "palette": pal,
                                            }));
                                            eval_top_hud(&top_hud_wv, &json!({
                                                "type": "hud_push",
                                                "id": "hud-welcome",
                                                "tag": "✦",
                                                "text": "顶层任务悬浮在线 · 点击可快消",
                                                "status": "done",
                                                "fade_ms": 4200,
                                            }));
                                            logs.push("已开启右上角顶层任务悬浮窗".into());
                                        }
                                    }
                                    "switch_mode" => {
                                        let mode = step.args.get("mode").and_then(|v| v.as_str()).unwrap_or("all");
                                        if cfg.settings.mode_profiles.iter().any(|p| p.id == mode) {
                                            cfg.settings.active_mode = mode.to_string();
                                            save_config_async(&config_path, &cfg);
                                            sync_active_mode_filter(&data_dir, &cfg);
                                            let allow_web = builtin_web_allowed(&cfg);
                                            for bw in &browser_wins {
                                                set_window_alttab_visibility(bw.hwnd, allow_web);
                                            }
                                            let n = minimize_disallowed_windows(mode, &cfg.settings.mode_profiles);
                                            logs.push(format!("已切换至 {} 模式（收起 {} 个非白名单窗口）", mode, n));
                                        }
                                    }
                                    "toggle_incognito_browser" => {
                                        let enabled = step
                                            .args
                                            .get("enabled")
                                            .and_then(|v| v.as_bool())
                                            .unwrap_or(!cfg.settings.browser_incognito_mode);
                                        cfg.settings.browser_incognito_mode = enabled;
                                        save_config_async(&config_path, &cfg);
                                        sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                                        let msg_txt = if enabled {
                                            "🕶 已开启全局无痕浏览模式（后续主舱与赛博斯打开的网页全部不留痕）"
                                        } else {
                                            "已关闭无痕浏览模式，恢复正常浏览"
                                        };
                                        send_toast(&home_wv, msg_txt);
                                        logs.push(msg_txt.into());
                                    }
                                    "calendar_action" => {
                                        let act = step
                                            .args
                                            .get("action")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("open");
                                        let today = local_solar_today();
                                        if act == "add" {
                                            let name = step
                                                .args
                                                .get("name")
                                                .and_then(|v| v.as_str())
                                                .unwrap_or("")
                                                .trim()
                                                .to_string();
                                            let raw_date = step
                                                .args
                                                .get("raw_date")
                                                .and_then(|v| v.as_str())
                                                .unwrap_or("");
                                            if !name.is_empty() {
                                                if let Some((oy, om, od, _)) = parse_id_or_date_input(raw_date) {
                                                    let input_cal = match step.args.get("input_calendar").and_then(|v| v.as_str()) {
                                                        Some("lunar") => "lunar".to_string(),
                                                        _ => "solar".to_string(),
                                                    };
                                                    let cel_mode = match step.args.get("celebrate_mode").and_then(|v| v.as_str()) {
                                                        Some("solar") => "solar".to_string(),
                                                        Some("both") => "both".to_string(),
                                                        _ => "lunar".to_string(),
                                                    };
                                                    let kind = match step.args.get("kind").and_then(|v| v.as_str()) {
                                                        Some("anniversary") => "anniversary".to_string(),
                                                        Some("event") => "event".to_string(),
                                                        _ => "birthday".to_string(),
                                                    };
                                                    let orig_is_leap = input_cal == "lunar"
                                                        && step.args.get("orig_is_leap").and_then(|v| v.as_bool()).unwrap_or(false);
                                                    let remind_days = step
                                                        .args
                                                        .get("remind_days")
                                                        .and_then(|v| v.as_u64())
                                                        .map(|v| (v as u8).min(30))
                                                        .unwrap_or(3);
                                                    let ev = CalendarEvent {
                                                        id: format!("cal-{}", now_secs()),
                                                        name: name.clone(),
                                                        kind,
                                                        input_calendar: input_cal,
                                                        celebrate_mode: cel_mode,
                                                        orig_year: oy,
                                                        orig_month: om,
                                                        orig_day: od,
                                                        orig_is_leap,
                                                        remind_days,
                                                        note: String::new(),
                                                    };
                                                    if resolve_event_origin(&ev).is_some() {
                                                        cfg.calendar_events.push(ev);
                                                        let rem_added = sync_calendar_reminders_to_todos(
                                                            &cfg.calendar_events,
                                                            &mut cfg.todos,
                                                            today,
                                                            now_secs(),
                                                        );
                                                        if rem_added {
                                                            let _ = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
                                                        }
                                                        save_config_async(&config_path, &cfg);
                                                        sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                                                        if cfg.settings.top_hud_enabled && top_hud_visible {
                                                            eval_top_hud(&top_hud_wv, &json!({ "type": "hud_sync_todos", "todos": cfg.todos }));
                                                        }
                                                        let view = build_calendar_month_view(today.year, today.month, today, &cfg.calendar_events);
                                                        eval_home(&home_wv, &json!({ "type": "calendar_month_result", "view": view }));
                                                        let tip = format!("🎂 已为「{}」加入万年历并自动换算今年公历/农历", name);
                                                        send_toast(&home_wv, &tip);
                                                        logs.push(tip);
                                                    } else {
                                                        logs.push("日期超出 1900~2100 范围，已打开日历供手动确认".into());
                                                    }
                                                } else {
                                                    show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                                    eval_home(&home_wv, &json!({ "type": "open_calendar_modal" }));
                                                    logs.push("未识别到具体年月日，已打开万年历".into());
                                                }
                                            }
                                        } else if act == "query_upcoming" {
                                            let upcoming = build_upcoming_occurrences(&cfg.calendar_events, today);
                                            let summary = if upcoming.is_empty() {
                                                "日历里暂时还没有登记生日或纪念日，我已帮你打开万年历，填上出生日期就能自动换算今年公历和农历。".to_string()
                                            } else {
                                                let top: Vec<String> = upcoming
                                                    .iter()
                                                    .take(3)
                                                    .map(|o| {
                                                        let cal_lbl = if o.occ_calendar == "lunar" { "农历" } else { "公历" };
                                                        let d_lbl = if o.days_until == 0 {
                                                            "就是今天".to_string()
                                                        } else if o.days_until == 1 {
                                                            "就在明天".to_string()
                                                        } else {
                                                            format!("还有{}天", o.days_until)
                                                        };
                                                        format!("{}（{}，今年公历{} / 农历{}，{}）", o.name, cal_lbl, o.solar_md, o.lunar_md, d_lbl)
                                                    })
                                                    .collect();
                                                format!("最近即将过生或纪念日：{}", top.join("；"))
                                            };
                                            show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                            if let Some(first) = upcoming.first() {
                                                eval_home(&home_wv, &json!({
                                                    "type": "open_calendar_modal",
                                                    "year": first.solar_date.year,
                                                    "month": first.solar_date.month,
                                                    "focus_iso": first.solar_iso,
                                                }));
                                            } else {
                                                eval_home(&home_wv, &json!({ "type": "open_calendar_modal" }));
                                            }
                                            send_toast(&home_wv, &summary);
                                            logs.push(summary);
                                        } else {
                                            show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                            eval_home(&home_wv, &json!({ "type": "open_calendar_modal" }));
                                            logs.push("已打开万年历与生日管家".into());
                                        }
                                    }
                                    "open_web" => {
                                        let url = step.args.get("url").and_then(|v| v.as_str()).unwrap_or("");
                                        let item_id = step
                                            .args
                                            .get("item_id")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("builtin-browser");
                                        let pause_other = step
                                            .args
                                            .get("pause_other_audio")
                                            .and_then(|v| v.as_bool())
                                            .unwrap_or(false)
                                            || is_video_streaming_url(url);
                                        let use_incognito = step
                                            .args
                                            .get("incognito")
                                            .and_then(|v| v.as_bool())
                                            .unwrap_or(cfg.settings.browser_incognito_mode);
                                        if is_safe_http_url(url) {
                                            should_dismiss_copilot = true;
                                            let _ = proxy.send_event(UserEvent::HomeIpc(
                                                json!({
                                                    "type": "open_web",
                                                    "item_id": item_id,
                                                    "url": url,
                                                    "pause_other_audio": pause_other,
                                                    "incognito": use_incognito,
                                                })
                                                .to_string(),
                                            ));
                                            if use_incognito {
                                                logs.push(format!("🕶 已以无痕模式打开 {}", step.label));
                                            } else {
                                                logs.push(format!("已无边框打开 {}", step.label));
                                            }
                                        }
                                    }
                                    "resume_music" => {
                                        let return_back = step.args.get("return_back").and_then(|v| v.as_bool()).unwrap_or(false);
                                        // 1. Pause all open built-in video browser windows first so video audio never clashes with music!
                                        for bw in &browser_wins {
                                            let _ = bw.webview.evaluate_script("window.__imdeckPauseMedia && window.__imdeckPauseMedia();");
                                        }
                                        let (m_active, m_playing) = last_music_state
                                            .read()
                                            .ok()
                                            .and_then(|g| {
                                                g.as_ref().map(|v| {
                                                    (
                                                        v.get("active").and_then(|x| x.as_bool()).unwrap_or(false),
                                                        v.get("playing").and_then(|x| x.as_bool()).unwrap_or(false),
                                                    )
                                                })
                                            })
                                            .unwrap_or((false, false));
                                        if m_active {
                                            if !m_playing {
                                                let _ = send_media_key("play_pause");
                                            }
                                            if return_back {
                                                if voice_opened_from_home {
                                                    show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                                } else if let Some(prev_h) = last_fg_before_voice {
                                                    handoff_focus_away_from(voice_ov_hwnd, Some(prev_h));
                                                }
                                            }
                                            logs.push(if return_back {
                                                "已暂停视频并恢复 QQ 音乐播放，保持在当前界面".into()
                                            } else {
                                                "已恢复 QQ 音乐播放".into()
                                            });
                                        } else if let Some(qq_card) = cfg.items.iter().find(|i| {
                                            let t = i.target.to_ascii_lowercase();
                                            t.contains("qqmusic") || i.title.contains("QQ音乐") || i.title.contains("QQ 音乐")
                                        }) {
                                            let target = qq_card.target.clone();
                                            let _ = launch_target(&target, None);
                                            let prev_opt = if voice_opened_from_home {
                                                Some(hwnd.0 as isize)
                                            } else {
                                                last_fg_before_voice
                                            };
                                            let ov_raw = voice_ov_hwnd.0 as isize;
                                            thread::spawn(move || {
                                                thread::sleep(Duration::from_millis(1250));
                                                let _ = send_media_key("play_pause");
                                                if return_back {
                                                    thread::sleep(Duration::from_millis(220));
                                                    handoff_focus_away_from(HWND(ov_raw as *mut _), prev_opt);
                                                }
                                            });
                                            logs.push("已拉起 QQ 音乐并恢复播放".into());
                                        } else {
                                            let _ = send_media_key("play_pause");
                                            logs.push("已尝试恢复系统音乐播放".into());
                                        }
                                    }
                                    "launch_app" => {
                                        let item_id = step.args.get("item_id").and_then(|v| v.as_str()).unwrap_or("");
                                        if cfg.items.iter().any(|i| i.id == item_id) {
                                            should_dismiss_copilot = true;
                                            let _ = proxy.send_event(UserEvent::HomeIpc(
                                                json!({ "type": "launch_item", "item_id": item_id }).to_string(),
                                            ));
                                            logs.push(format!("已启动 {}", step.label));
                                        }
                                    }
                                    "media_control" => {
                                        let act = step.args.get("action").and_then(|v| v.as_str()).unwrap_or("play_pause");
                                        if let Ok(m) = smart_send_media_action(act, &last_music_state) {
                                            eval_home(&home_wv, &json!({
                                                "type": "music_scope_state",
                                                "summary": get_active_music_scope_summary(),
                                            }));
                                            logs.push(m);
                                        }
                                    }
                                    "set_system_dpi" => {
                                        let pct = step.args.get("percent").and_then(|v| v.as_u64()).unwrap_or(100) as u32;
                                        match set_system_dpi_percent(pct) {
                                            Ok(m) => {
                                                eval_home(&home_wv, &json!({
                                                    "type": "system_status",
                                                    "status": query_deck_system_status(),
                                                }));
                                                logs.push(m);
                                            }
                                            Err(e) => {
                                                any_step_failed = true;
                                                logs.push(e);
                                            }
                                        }
                                    }
                                    "toggle_taskbar" => {
                                        let hide = step.args.get("hide").and_then(|v| v.as_bool()).unwrap_or(true);
                                        cfg.settings.hide_taskbar = hide;
                                        hide_taskbar_shared.store(hide, Ordering::Relaxed);
                                        save_config_async(&config_path, &cfg);
                                        set_windows_taskbar_visible(!hide);
                                        sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                        logs.push(if hide { "已隐藏 Windows 任务栏".into() } else { "已恢复 Windows 任务栏".into() });
                                    }
                                    "toggle_ime" => {
                                        let force_zh = step.args.get("force_chinese").and_then(|v| v.as_bool());
                                        let st = toggle_ime_chinese_english(force_zh);
                                        eval_home(&home_wv, &json!({
                                            "type": "system_status",
                                            "status": st,
                                        }));
                                        logs.push(if st.is_chinese { "已切回中文输入法".into() } else { "已切换为英文输入法".into() });
                                    }
                                    "clear_music_scope" => {
                                        clear_active_music_scope();
                                        eval_home(&home_wv, &json!({
                                            "type": "music_scope_state",
                                            "summary": Value::Null,
                                        }));
                                        logs.push("已清空歌单范围限制，恢复随机播放".into());
                                    }
                                    "favorite_current_song" => {
                                        let (title, artist) = last_music_state
                                            .read()
                                            .ok()
                                            .and_then(|g| {
                                                g.as_ref().map(|v| (
                                                    v.get("title").and_then(|x| x.as_str()).unwrap_or("").trim().to_string(),
                                                    v.get("artist").and_then(|x| x.as_str()).unwrap_or("").trim().to_string(),
                                                ))
                                            })
                                            .unwrap_or_default();
                                        if !title.is_empty() {
                                            let dd = data_dir.clone();
                                            let t_c = title.clone();
                                            let a_c = artist.clone();
                                            thread::spawn(move || {
                                                add_favorite_song(&dd, String::new(), t_c, a_c);
                                            });
                                            logs.push(format!("已收藏《{}》到喜欢库", title));
                                        } else {
                                            logs.push("当前未检测到正在播放的歌曲".into());
                                        }
                                    }
                                    "set_music_scope" => {
                                        if let Ok(scope) = serde_json::from_value::<MusicFilterScope>(step.args.clone()) {
                                            // Pause any open built-in video tabs cleanly so music takes the stage
                                            for bw in &browser_wins {
                                                if is_video_streaming_url(&bw.url) {
                                                    let _ = bw.webview.evaluate_script(
                                                        "document.querySelectorAll('video,audio').forEach(m=>{try{m.pause();}catch(_){}});",
                                                    );
                                                }
                                            }
                                            let dd = data_dir.clone();
                                            let p = proxy.clone();
                                            let tone = exec_tone_style.clone();
                                            let scope_desc_fallback = scope.describe();
                                            logs.push(format!("正在筛选并锁定「{}」歌单", scope_desc_fallback));
                                            thread::spawn(move || {
                                                match activate_music_scope(&dd, &scope) {
                                                    Ok((count, first_song, scope_desc)) => {
                                                        let _ = p.send_event(UserEvent::MusicScopeActivated {
                                                            count,
                                                            first_song,
                                                            scope_desc,
                                                            tone_style: tone,
                                                            summary: get_active_music_scope_summary(),
                                                        });
                                                    }
                                                    Err(err) => {
                                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                                            "type": "toast",
                                                            "message": err,
                                                        })));
                                                    }
                                                }
                                            });
                                        }
                                    }
                                    "open_system" => {
                                        let act = step.args.get("action").and_then(|v| v.as_str()).unwrap_or("settings");
                                        if let Ok(m) = open_system_action(act) {
                                            hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, false);
                                            logs.push(m);
                                        }
                                    }
                                    "manage_todo" => {
                                        let act = step.args.get("action").and_then(|v| v.as_str()).unwrap_or("add");
                                        let txt = step.args.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
                                        if act == "complete" && !txt.is_empty() {
                                            if let Some(td) = cfg.todos.iter_mut().find(|t| t.text.contains(txt)) {
                                                td.done = true;
                                                logs.push(format!("已完成待办：{}", td.text));
                                            }
                                        } else if !txt.is_empty() {
                                            cfg.todos.insert(
                                                0,
                                                TodoItem {
                                                    id: format!("todo-{}", now_secs()),
                                                    text: txt.to_string(),
                                                    done: false,
                                                    created_at: now_secs(),
                                                },
                                            );
                                            let evicted = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
                                            if !evicted.is_empty() {
                                                eval_home(&home_wv, &json!({ "type": "todo_evict_anim", "evicted": evicted }));
                                            }
                                            logs.push(format!("已添加待办：{}", txt));
                                        }
                                        save_config_async(&config_path, &cfg);
                                    }
                                    "search_videos" => {
                                        let q = step.args.get("query").and_then(|v| v.as_str()).unwrap_or("");
                                        eval_home(&home_wv, &json!({ "type": "open_theater_search", "query": q }));
                                        logs.push(format!("已打开高光录像馆并搜索「{}」", q));
                                    }
                                    "play_song" => {
                                        let q = step.args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                                        if !q.is_empty() {
                                            logs.push(format!("正在直连 QQ 音乐秒播「{}」", q));
                                            let p = proxy.clone();
                                            let jid = job_id;
                                            thread::spawn(move || {
                                                match play_song_in_qqmusic(&q) {
                                                    Ok(track_label) => {
                                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                                            "type": "ai_stream_line",
                                                            "tag": "MUSIC",
                                                            "line": format!("直连 QQ 音乐秒播：{}", track_label),
                                                            "job_id": jid,
                                                        })));
                                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                                            "type": "toast",
                                                            "message": format!("🎵 已秒切：{}", track_label),
                                                        })));
                                                    }
                                                    Err(err) => {
                                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                                            "type": "toast",
                                                            "message": err,
                                                        })));
                                                    }
                                                }
                                            });
                                        }
                                    }
                                    "switch_audio_device" => {
                                        let target = step.args.get("target").and_then(|v| v.as_str()).unwrap_or("").trim();
                                        if !target.is_empty() {
                                            match switch_audio_output_device(target) {
                                                Ok(dev) => {
                                                    let devs = list_audio_output_devices();
                                                    eval_home(&home_wv, &json!({
                                                        "type": "audio_devices_result",
                                                        "devices": devs,
                                                    }));
                                                    logs.push(format!("已将声音输出秒切至 {}", dev.name));
                                                }
                                                Err(e) => {
                                                    any_step_failed = true;
                                                    logs.push(e);
                                                }
                                            }
                                        }
                                    }
                                    "update_whitelist" => {
                                        let mode = step.args.get("mode").and_then(|v| v.as_str()).unwrap_or("cinema");
                                        let act = step.args.get("action").and_then(|v| v.as_str()).unwrap_or("add");
                                        let proc_name = step.args.get("process").and_then(|v| v.as_str()).unwrap_or("").trim();
                                        if !proc_name.is_empty() {
                                            if let Some(prof) = cfg.settings.mode_profiles.iter_mut().find(|p| p.id == mode) {
                                                if act == "remove" {
                                                    prof.whitelist_processes.retain(|x| !x.eq_ignore_ascii_case(proc_name));
                                                    logs.push(format!("已从 {} 白名单移除 {}", prof.name, proc_name));
                                                } else if !prof.whitelist_processes.iter().any(|x| x.eq_ignore_ascii_case(proc_name)) {
                                                    prof.whitelist_processes.push(proc_name.to_string());
                                                    logs.push(format!("已将 {} 加入 {} 白名单", proc_name, prof.name));
                                                }
                                                save_config_async(&config_path, &cfg);
                                                sync_active_mode_filter(&data_dir, &cfg);
                                            }
                                        }
                                    }
                                    "run_script_tool" => {
                                        let sid = step.args.get("script_id").and_then(|v| v.as_str()).unwrap_or("");
                                        if let Some(st) = cfg.script_tools.iter().find(|s| s.id == sid) {
                                            script_jobs.push((st.name.clone(), st.command_ps.clone()));
                                            logs.push(format!("正在后台执行封装脚本：{}", st.name));
                                        }
                                    }
                                    "desktop_control" => {
                                        let act = step.args.get("action").and_then(|v| v.as_str()).unwrap_or("");
                                        let val = step
                                            .args
                                            .get("value")
                                            .and_then(|v| v.as_str().map(|s| s.to_string()).or_else(|| v.as_i64().map(|n| n.to_string())));
                                        match act {
                                            "focus_window" => {
                                                let q = val.as_deref().unwrap_or("");
                                                if let Some((th, title)) = find_matching_window_hwnd(q, &browser_wins, &icons_dir) {
                                                    should_dismiss_copilot = true;
                                                    hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, false);
                                                    let all_wins = list_running_windows(&icons_dir);
                                                    focus_external_window_with_backdrop(hwnd, th, &all_wins, false);
                                                    logs.push(format!("已切换到 {}", title));
                                                } else {
                                                    any_step_failed = true;
                                                    logs.push(format!("没找到正在运行的「{}」窗口", q));
                                                }
                                            }
                                            "close_window" => {
                                                let q = val.as_deref().unwrap_or("");
                                                if let Some((th, title)) = find_matching_window_hwnd(q, &browser_wins, &icons_dir) {
                                                    close_external_window(th);
                                                    logs.push(format!("已关闭 {}", title));
                                                } else {
                                                    any_step_failed = true;
                                                    logs.push(format!("没找到包含「{}」的窗口", q));
                                                }
                                            }
                                            "snap_left" | "snap_right" | "maximize_window" => {
                                                let layout = match act {
                                                    "snap_left" => "left",
                                                    "snap_right" => "right",
                                                    _ => "maximize",
                                                };
                                                let q = val.as_deref().unwrap_or("");
                                                if let Some((th, title)) = find_matching_window_hwnd(q, &browser_wins, &icons_dir) {
                                                    should_dismiss_copilot = true;
                                                    hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, false);
                                                    snap_window_layout(th, layout);
                                                    let pos_cn = if layout == "left" { "左半屏" } else if layout == "right" { "右半屏" } else { "最大化" };
                                                    logs.push(format!("已把 {} 摆到{}", title, pos_cn));
                                                } else {
                                                    any_step_failed = true;
                                                    logs.push(format!("没找到正在运行的「{}」窗口", q));
                                                }
                                            }
                                            _ => match run_desktop_control(act, val.as_deref()) {
                                                Ok(m) => logs.push(m),
                                                Err(e) => {
                                                    any_step_failed = true;
                                                    logs.push(e);
                                                }
                                            },
                                        }
                                    }
                                    "gui_operate" => {
                                        let goal = step
                                            .args
                                            .get("goal")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or(&step.label)
                                            .to_string();
                                        let uses_cua = find_cua_driver_bin().is_some();
                                        // Only lower ImmersiveDeck if falling back to foreground PyAutoGUI;
                                        // embedded cua-driver runs in background delivery mode without stealing focus!
                                        if !uses_cua {
                                            hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, false);
                                        }
                                        let p_stream = proxy.clone();
                                        let p_done = proxy.clone();
                                        let tid_done = task_id.clone();
                                        let api_key = load_api_key(&data_dir);
                                        let engine = spawn_gui_agent_task(
                                            cfg.settings.ai.api_base_url.clone(),
                                            api_key,
                                            cfg.settings.ai.model.clone(),
                                            goal.clone(),
                                            move |tag, line| {
                                                let _ = p_stream.send_event(UserEvent::SendToHome(json!({
                                                    "type": "ai_stream_line",
                                                    "tag": tag,
                                                    "line": line,
                                                    "job_id": job_id,
                                                })));
                                            },
                                            move |ok, summary| {
                                                let _ = p_done.send_event(UserEvent::HomeIpc(
                                                    json!({ "type": "complete_todo_by_id", "id": tid_done }).to_string(),
                                                ));
                                                let _ = p_done.send_event(UserEvent::SendToHome(json!({
                                                    "type": "task_done_banner",
                                                    "title": if ok { "CUA 后台操作完成" } else { "CUA 安全确认提示" },
                                                    "detail": summary,
                                                    "job_id": job_id,
                                                    "ok": ok,
                                                    "speak": true,
                                                })));
                                            },
                                        );
                                        if let Some(eng) = engine {
                                            delegated_gui = true;
                                            if eng == "cua" {
                                                logs.push("已启用嵌入式 CUA 后台无打扰驱动（不抢鼠标不切窗，高危操作自动暂停确认）".into());
                                            } else {
                                                logs.push("已接管鼠标键盘开始自动操作界面（按 Esc 随时秒停）".into());
                                            }
                                        } else {
                                            logs.push("未找到 cua_agent.py / gui_agent.py 桌面操作模块".into());
                                        }
                                    }
                                    "restore_web_history" => {
                                        let targets: Vec<RecentEntry> = if !cfg.last_open_webs.is_empty() {
                                            cfg.last_open_webs.clone()
                                        } else {
                                            cfg.recent_visits.iter().take(1).cloned().collect()
                                        };
                                        if targets.is_empty() {
                                            logs.push("暂无可恢复的历史浏览网页".into());
                                        } else {
                                            for r in &targets {
                                                let _ = proxy.send_event(UserEvent::HomeIpc(
                                                    json!({
                                                        "type": "open_web",
                                                        "item_id": if r.item_id.is_empty() { "builtin-browser" } else { &r.item_id },
                                                        "url": r.url,
                                                    })
                                                    .to_string(),
                                                ));
                                            }
                                            logs.push(format!("已恢复上次浏览的 {} 个网页", targets.len()));
                                        }
                                    }
                                    "search_web_history" => {
                                        let query = step
                                            .args
                                            .get("query")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("")
                                            .trim()
                                            .to_string();
                                        let open_mode = step
                                            .args
                                            .get("open_mode")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("builtin")
                                            .trim()
                                            .to_ascii_lowercase();
                                        let open_panel = step
                                            .args
                                            .get("open_panel")
                                            .and_then(|v| v.as_bool())
                                            .unwrap_or(false);
                                        if open_panel || query.is_empty() {
                                            show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                            eval_home(&home_wv, &json!({ "type": "open_history_modal", "query": "" }));
                                            let top_names: Vec<String> = find_matching_recent_visits(&cfg.recent_visits, "")
                                                .into_iter()
                                                .take(3)
                                                .map(|r| format!("《{}》", clean_history_display_title(&r.title, &r.url)))
                                                .collect();
                                            if top_names.is_empty() {
                                                logs.push("已打开浏览历史面板（当前暂无记录）".into());
                                            } else {
                                                logs.push(format!("已打开浏览历史，最近看过：{}", top_names.join("、")));
                                            }
                                        } else {
                                            let matches = find_matching_recent_visits(&cfg.recent_visits, &query);
                                            if let Some(hit) = matches.first() {
                                                let hit_url = hit.url.clone();
                                                let hit_item_id = if hit.item_id.is_empty() {
                                                    "builtin-browser".to_string()
                                                } else {
                                                    hit.item_id.clone()
                                                };
                                                let hit_disp = clean_history_display_title(&hit.title, &hit.url);
                                                if is_video_streaming_url(&hit_url) {
                                                    pause_other_playing_audio(&last_music_state, &browser_wins, Some(&hit_item_id));
                                                }
                                                if open_mode == "edge" {
                                                    let _ = proxy.send_event(UserEvent::HomeIpc(
                                                        json!({
                                                            "type": "open_web_in_edge",
                                                            "url": hit_url,
                                                            "item_id": hit_item_id,
                                                            "title": hit.title,
                                                        })
                                                        .to_string(),
                                                    ));
                                                    logs.push(format!("已从历史找到《{}》，正在用 Edge 4K 影院打开", hit_disp));
                                                } else {
                                                    let _ = proxy.send_event(UserEvent::HomeIpc(
                                                        json!({
                                                            "type": "open_web",
                                                            "item_id": hit_item_id,
                                                            "url": hit_url,
                                                        })
                                                        .to_string(),
                                                    ));
                                                    logs.push(format!("已从历史找到《{}》，正在为你打开", hit_disp));
                                                }
                                            } else {
                                                show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                                eval_home(&home_wv, &json!({ "type": "open_history_modal", "query": query }));
                                                logs.push(format!("历史里暂未找到「{}」，已为你打开历史面板查看", query));
                                            }
                                        }
                                    }
                                    "delegate_to_antigravity" => {
                                        let prompt = step
                                            .args
                                            .get("prompt")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or(&step.label)
                                            .to_string();
                                        let resume_latest = step
                                            .args
                                            .get("resume_latest_app")
                                            .and_then(|v| v.as_bool())
                                            .unwrap_or(false);
                                        let explicit_sid = step
                                            .args
                                            .get("session_id")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("")
                                            .trim()
                                            .to_string();
                                        let explicit_src = step
                                            .args
                                            .get("session_source")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("")
                                            .trim()
                                            .to_string();
                                        let target_session = if !explicit_sid.is_empty() {
                                            Some((explicit_sid, if explicit_src.is_empty() { "app".into() } else { explicit_src }))
                                        } else if resume_latest {
                                            Some((String::new(), "latest_app".into()))
                                        } else {
                                            None
                                        };
                                        let _ = std::fs::write(data_dir.join("last_antigravity_task.txt"), &prompt);
                                        let p_stream = proxy.clone();
                                        let p_done = proxy.clone();
                                        let tid_done = task_id.clone();
                                        let launched_cli = spawn_antigravity_cli_task(
                                            data_dir.clone(),
                                            prompt.clone(),
                                            target_session,
                                            move |tag, line| {
                                                let _ = p_stream.send_event(UserEvent::SendToHome(json!({
                                                    "type": "ai_stream_line",
                                                    "tag": tag,
                                                    "line": line,
                                                    "job_id": job_id,
                                                })));
                                            },
                                            move |ok, summary| {
                                                let _ = p_done.send_event(UserEvent::HomeIpc(
                                                    json!({ "type": "complete_todo_by_id", "id": tid_done }).to_string(),
                                                ));
                                                let _ = p_done.send_event(UserEvent::SendToHome(json!({
                                                    "type": "task_done_banner",
                                                    "title": if ok { "反重力 CLI 任务完成" } else { "反重力 CLI 任务提示" },
                                                    "detail": summary,
                                                    "job_id": job_id,
                                                    "ok": ok,
                                                    "speak": true,
                                                })));
                                            },
                                        );
                                        if launched_cli {
                                            delegated_to_agy = true;
                                            delegated_via_cli = true;
                                            logs.push("已直连反重力 CLI 专属会话后台自主执行（免粘贴、自动放权），完成后会语音通知你".into());
                                        } else {
                                            copy_text_to_clipboard(&prompt);
                                            let all_wins = list_running_windows(&icons_dir);
                                            if let Some(ag) = all_wins
                                                .iter()
                                                .find(|w| w.process_name.eq_ignore_ascii_case("Antigravity"))
                                            {
                                                focus_external_window_with_backdrop(hwnd, ag.hwnd, &all_wins, false);
                                            } else if let Some(ag_card) = cfg
                                                .items
                                                .iter()
                                                .find(|i| i.target.to_ascii_lowercase().contains("antigravity.exe"))
                                            {
                                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, false);
                                                let _ = launch_target(&ag_card.target, None);
                                            }
                                            delegated_to_agy = true;
                                            logs.push("已拉起反重力并复制指令到剪贴板".into());
                                        }
                                    }
                                    _ => {}
                                }
                            }

                            // Auto-log executed AI tasks into the AI 领域 left task queue (skip alarms & quick control commands!)
                            if !has_manage_todo && !is_meta_or_alarm && !logs.is_empty() {
                                let label = if !task_title.is_empty() {
                                    task_title
                                } else {
                                    fallback_label
                                };
                                let clean_lbl = label.trim().trim_end_matches(&['。', '.', '！', '!', '？', '?'][..]).trim();
                                if !clean_lbl.is_empty() {
                                    cfg.todos.retain(|t| t.text != clean_lbl);
                                    cfg.todos.insert(
                                        0,
                                        TodoItem {
                                            id: task_id.clone(),
                                            text: clean_lbl.to_string(),
                                            done: !has_async_work,
                                            created_at: now_secs(),
                                        },
                                    );
                                    let evicted = prune_todos_to_cap(&mut cfg.todos, MAX_DAILY_TODOS);
                                    if !evicted.is_empty() {
                                        eval_home(&home_wv, &json!({ "type": "todo_evict_anim", "evicted": evicted }));
                                    }
                                    save_config_async(&config_path, &cfg);
                                }
                            }

                            sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            spawn_running_windows_refresh(
                                proxy.clone(),
                                icons_dir.clone(),
                                browser_windows_payload(&browser_wins),
                            );

                            for (sname, cmd_ps) in script_jobs {
                                let p = proxy.clone();
                                let tid_s = task_id.clone();
                                thread::spawn(move || {
                                    let (ok, output) = match run_script_tool_ps(&cmd_ps) {
                                        Ok(o) => (true, o),
                                        Err(e) => (false, e),
                                    };
                                    let _ = p.send_event(UserEvent::HomeIpc(
                                        json!({ "type": "complete_todo_by_id", "id": tid_s }).to_string(),
                                    ));
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "script_tool_result",
                                        "name": sname,
                                        "job_id": job_id,
                                        "ok": ok,
                                        "output": output,
                                    })));
                                });
                            }

                            let summary_speech = if delegated_gui {
                                "好嘞，我先接管键鼠帮你点一下，按 Esc 随时可以叫停。".to_string()
                            } else if delegated_via_cli {
                                "收到，已经直接交给反重力 CLI 专属会话去跑啦，完全不用你动手，搞定我喊你。".to_string()
                            } else if delegated_to_agy {
                                "已经拉起反重力并把指令复制到剪贴板了，粘贴回车就行。".to_string()
                            } else if logs.is_empty() {
                                "好嘞，已经给你办妥啦。".to_string()
                            } else {
                                logs.join("，")
                            };
                            eval_home(
                                &home_wv,
                                &json!({
                                    "type": "ai_exec_result",
                                    "summary_speech": summary_speech,
                                    "already_spoke": already_spoke && !delegated_to_agy && !delegated_gui && !any_step_failed,
                                    "close_copilot": should_dismiss_copilot,
                                    "job_id": job_id,
                                    "is_async": has_async_work,
                                    "ok": !any_step_failed,
                                    "logs": logs,
                                }),
                            );
                            if delegated_via_cli {
                                eval_home(
                                    &home_wv,
                                    &json!({
                                        "type": "task_done_banner",
                                        "title": "反重力 CLI 已接管执行",
                                        "detail": "正在独立会话后台自动运行，无需复制粘贴",
                                        "speak": false,
                                    }),
                                );
                            }
                        }
                        "update_mode_profile" => {
                            if let Some(raw) = msg.get("profile") {
                                if let Ok(prof) = serde_json::from_value::<ModeProfile>(raw.clone()) {
                                    if let Some(slot) = cfg
                                        .settings
                                        .mode_profiles
                                        .iter_mut()
                                        .find(|p| p.id == prof.id)
                                    {
                                        let is_active_mode = prof.id == cfg.settings.active_mode;
                                        *slot = prof;
                                        save_config_async(&config_path, &cfg);
                                        if let Ok(mut w) = allow_roots.write() {
                                            *w = collect_allow_roots(&cfg, &data_dir);
                                        }
                                        sync_active_mode_filter(&data_dir, &cfg);
                                        let allow_web = builtin_web_allowed(&cfg);
                                        for bw in &browser_wins {
                                            set_window_alttab_visibility(bw.hwnd, allow_web);
                                        }
                                        if is_active_mode {
                                            let _ = spawn_mode_hardware_automation(&cfg, &mode_hw_gen);
                                        }
                                        sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                        spawn_running_windows_refresh(
                                            proxy.clone(),
                                            icons_dir.clone(),
                                            browser_windows_payload(&browser_wins),
                                        );
                                        send_toast(&home_wv, "模式独立配置已保存并立即生效");
                                    }
                                }
                            }
                        }
                        "assign_window_desktop" => {
                            if let Some(did) = msg.get("desktop_id").and_then(|v| v.as_str()) {
                                if let Some(desk) = cfg.settings.desktop_spaces.iter().find(|d| d.id == did).cloned() {
                                    if let Some(h) = msg.get("hwnd").and_then(|v| v.as_i64()) {
                                        window_desktop_map.insert(h as isize, desk.id.clone());
                                        eval_home(&home_wv, &json!({
                                            "type": "window_desktop_map_sync",
                                            "windows": window_desktop_map.iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<HashMap<_, _>>(),
                                            "browsers": browser_desktop_map.iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<HashMap<_, _>>(),
                                        }));
                                        send_toast(&home_wv, &format!("已将窗口归属至「{} {}」", desk.icon, desk.name));
                                    } else if let Some(bid) = msg.get("browser_id").and_then(|v| v.as_u64()) {
                                        browser_desktop_map.insert(bid, desk.id.clone());
                                        eval_home(&home_wv, &json!({
                                            "type": "window_desktop_map_sync",
                                            "windows": window_desktop_map.iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<HashMap<_, _>>(),
                                            "browsers": browser_desktop_map.iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<HashMap<_, _>>(),
                                        }));
                                        send_toast(&home_wv, &format!("已将网页归属至「{} {}」", desk.icon, desk.name));
                                    }
                                }
                            }
                        }
                        "focus_browser_win" => {
                            if let Some(wid) = msg.get("win_id").and_then(|v| v.as_u64()) {
                                win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                overview_open = false;
                                overview_opened_by_win_tab = false;
                                OVERVIEW_WIN_TAB_ACTIVE.store(false, Ordering::Relaxed);
                                // Auto-route to the desktop owning this built-in web window!
                                let primary_id = cfg.settings.desktop_spaces.first().map(|d| d.id.clone()).unwrap_or_else(|| "desktop-1".into());
                                let target_desk_id = browser_desktop_map
                                    .get(&wid)
                                    .filter(|id| cfg.settings.desktop_spaces.iter().any(|d| &d.id == *id))
                                    .cloned()
                                    .unwrap_or_else(|| {
                                        let specialized: Vec<&DesktopSpace> = cfg.settings.desktop_spaces.iter()
                                            .filter(|d| d.mode_id != "all")
                                            .filter(|d| is_allowed_in_mode(&d.mode_id, &cfg.settings.mode_profiles, "ImmersiveDeck", true))
                                            .collect();
                                        if specialized.len() == 1 {
                                            specialized[0].id.clone()
                                        } else {
                                            cfg.settings.active_desktop_id.clone()
                                        }
                                    });
                                if cfg.settings.active_desktop_id != primary_id {
                                    browser_desktop_map.insert(wid, cfg.settings.active_desktop_id.clone());
                                } else if target_desk_id != cfg.settings.active_desktop_id {
                                    if let Some(desk) = cfg.settings.desktop_spaces.iter().find(|d| d.id == target_desk_id).cloned() {
                                        cfg.settings.active_desktop_id = desk.id.clone();
                                        cfg.settings.active_mode = desk.mode_id.clone();
                                        gaming_mode_shared.store(desk.mode_id == "gaming", Ordering::Relaxed);
                                        save_config_async(&config_path, &cfg);
                                        let ddir_bg = data_dir.clone();
                                        let cfg_bg = cfg.clone();
                                        thread::spawn(move || sync_active_mode_filter(&ddir_bg, &cfg_bg));
                                        let allow_web = builtin_web_allowed(&cfg);
                                        for bw in &browser_wins {
                                            set_window_alttab_visibility(bw.hwnd, allow_web);
                                        }
                                        let _ = spawn_mode_hardware_automation(&cfg, &mode_hw_gen);
                                        sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                    }
                                }
                                // Click-to-toggle: if this built-in web tab is ALREADY open & un-minimized while Main Deck is behind it, minimize it!
                                let already_open = browser_wins
                                    .iter()
                                    .find(|b| b.win_id == wid)
                                    .map(|b| !is_window_minimized(b.hwnd))
                                    .unwrap_or(false);
                                let other_bw_open = browser_wins
                                    .iter()
                                    .any(|b| b.win_id != wid && !is_window_minimized(b.hwnd));
                                let cached_ext = snapshot_cached_running_windows();
                                let ext_open = cached_ext.iter().any(|w| !w.is_minimized);
                                if already_open && !other_bw_open && !ext_open && is_pinned_to_bottom() {
                                    if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                        minimize_window(bw.hwnd);
                                    }
                                    show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                    return;
                                }
                                // Single-focus stage isolation ("点什么只出什么"): minimize all OTHER browser & external windows!
                                for other_bw in &browser_wins {
                                    if other_bw.win_id != wid {
                                        minimize_window(other_bw.hwnd);
                                    }
                                }
                                if let Some(bw) = browser_wins.iter().find(|b| b.win_id == wid) {
                                    hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                    let _ = show_app_window_fullscreen(bw.hwnd, true);
                                    bw.window.set_focus();
                                    let _ = bw.webview.focus();
                                    stage_memory.record(StageTarget::BuiltinBrowser(wid), &cfg.settings.active_desktop_id);
                                }
                            }
                        }
                        "close_browser_win" => {
                            if let Some(wid) = msg.get("win_id").and_then(|v| v.as_u64()) {
                                if let Some(pos) = browser_wins.iter().position(|b| b.win_id == wid) {
                                    let removed = browser_wins.remove(pos);
                                    stage_memory.prune_browser(removed.win_id);
                                    if let Some(it) = cfg.items.iter_mut().find(|i| i.id == removed.item_id) {
                                        if is_safe_http_url(&removed.url) {
                                            it.last_url = Some(removed.url);
                                            save_config_async(&config_path, &cfg);
                                        }
                                    }
                                    spawn_running_windows_refresh(
                                        proxy.clone(),
                                        icons_dir.clone(),
                                        browser_windows_payload(&browser_wins),
                                    );
                                    send_toast(&home_wv, "已关闭内置网页窗口并释放显存");
                                }
                            }
                        }
                        "request_window_preview" => {
                            let seq = msg.get("seq").and_then(|v| v.as_u64()).unwrap_or(0);
                            let key = msg.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let target_hwnd = if let Some(bwid) = msg.get("browser_id").and_then(|v| v.as_u64()) {
                                browser_wins.iter().find(|b| b.win_id == bwid).map(|b| b.hwnd.0 as isize)
                            } else {
                                msg.get("hwnd").and_then(|v| v.as_i64()).map(|h| h as isize)
                            };
                            if let Some(th) = target_hwnd {
                                let out_path = data_dir
                                    .join("assets")
                                    .join("previews")
                                    .join(format!("win_hd_{}.png", th as usize));
                                let p = proxy.clone();
                                thread::spawn(move || {
                                    let fresh = capture_window_preview_png(th, &out_path).unwrap_or(false);
                                    let has_img = fresh || out_path.is_file();
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "window_preview_ready",
                                        "key": key,
                                        "seq": seq,
                                        "path": if has_img { out_path.to_string_lossy().to_string() } else { String::new() },
                                        "minimized": !fresh,
                                    })));
                                });
                            }
                        }
                        "focus_running_window" => {
                            if let Some(h) = msg.get("hwnd").and_then(|v| v.as_i64()) {
                                win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                                overview_open = false;
                                overview_opened_by_win_tab = false;
                                OVERVIEW_WIN_TAB_ACTIVE.store(false, Ordering::Relaxed);
                                // Instant <0.01ms cached window snapshot (zero EnumWindows/icon I/O on UI thread!)
                                let all_wins = snapshot_cached_running_windows();
                                let target_proc = all_wins
                                    .iter()
                                    .find(|w| w.hwnd == h as isize)
                                    .map(|w| w.process_name.clone())
                                    .unwrap_or_default();
                                let target_is_game = is_actual_game_process_stem(&target_proc);
                                let primary_id = cfg
                                    .settings
                                    .desktop_spaces
                                    .first()
                                    .map(|d| d.id.clone())
                                    .unwrap_or_else(|| "desktop-1".into());
                                let owner_desk_id = resolve_window_desktop_id(
                                    &cfg,
                                    &window_desktop_map,
                                    h as isize,
                                    &target_proc,
                                    false,
                                );
                                if cfg.settings.active_desktop_id != primary_id && !window_desktop_map.contains_key(&(h as isize)) {
                                    window_desktop_map.insert(h as isize, cfg.settings.active_desktop_id.clone());
                                } else if owner_desk_id != cfg.settings.active_desktop_id {
                                    if let Some(desk) = cfg.settings.desktop_spaces.iter().find(|d| d.id == owner_desk_id).cloned() {
                                        cfg.settings.active_desktop_id = desk.id.clone();
                                        cfg.settings.active_mode = desk.mode_id.clone();
                                        gaming_mode_shared.store(desk.mode_id == "gaming", Ordering::Relaxed);
                                        save_config_async(&config_path, &cfg);
                                        let ddir_bg = data_dir.clone();
                                        let cfg_bg = cfg.clone();
                                        thread::spawn(move || sync_active_mode_filter(&ddir_bg, &cfg_bg));
                                        let allow_web = builtin_web_allowed(&cfg);
                                        for bw in &browser_wins {
                                            set_window_alttab_visibility(bw.hwnd, allow_web);
                                        }
                                        let hw_notes = spawn_mode_hardware_automation(&cfg, &mode_hw_gen);
                                        if target_is_game {
                                            // Entering active game match (e.g. VALORANT via Win+Tab): defer heavy 4K wallpaper
                                            // state_sync so switching into the game NEVER spins up a 250MB MP4 decoder!
                                            HOME_STATE_DIRTY.store(true, Ordering::Relaxed);
                                        } else {
                                            sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                            let mut msg_txt = format!("{} 已切回「{}」", desk.icon, desk.name);
                                            if !hw_notes.is_empty() {
                                                msg_txt.push_str(&format!(" · {}", hw_notes.join(" · ")));
                                            }
                                            send_toast(&home_wv, &msg_txt);
                                        }
                                    }
                                }
                                eval_home(&home_wv, &json!({
                                    "type": "window_desktop_map_sync",
                                    "windows": window_desktop_map.iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<HashMap<_, _>>(),
                                    "browsers": browser_desktop_map.iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<HashMap<_, _>>(),
                                }));
                                // Multi-window coexistence: bring clicked app to foreground WITHOUT minimizing other open apps!
                                let force_focus = msg.get("force_focus").and_then(|v| v.as_bool()).unwrap_or(false);
                                let outcome = if force_focus {
                                    if focus_external_window_with_backdrop(hwnd, h as isize, &all_wins, false) {
                                        WindowFocusOutcome::Focused
                                    } else {
                                        WindowFocusOutcome::BlockedElevated
                                    }
                                } else {
                                    toggle_or_focus_external_window_with_backdrop(
                                        hwnd,
                                        h as isize,
                                        &all_wins,
                                        false,
                                    )
                                };
                                match outcome {
                                    WindowFocusOutcome::Minimized => {
                                        show_deck(&window, hwnd, &home_wv, true, &mut cur_w, &mut cur_h, &mut is_visible, &mut is_deck_raised, &mut last_raised_at, &mut last_fg_before_deck);
                                    }
                                    WindowFocusOutcome::Focused => {
                                        is_deck_raised = false;
                                        home_awake_flag.store(false, Ordering::Relaxed);
                                        HOME_AWAKE_MIRROR.store(false, Ordering::Relaxed);
                                        audio_ctrl.set_active(false);
                                        if target_is_game {
                                            WP_VIDEO_HARD_PAUSED.store(true, Ordering::Relaxed);
                                            let _ = home_wv.evaluate_script("window.__setWallpaperVideoPaused && window.__setWallpaperVideoPaused(true); window.__deckPause && window.__deckPause(true, true);");
                                        } else {
                                            let _ = home_wv.evaluate_script("window.__deckPause && window.__deckPause(true);");
                                        }
                                        stage_memory.record(StageTarget::ExternalWindow(h as isize), &cfg.settings.active_desktop_id);
                                        // NEVER call PrintWindow(PW_RENDERFULLCONTENT) on an active D3D11/DXGI game window
                                        // right after focusing it (causes VALORANT black-frame / input hitch)!
                                        if !target_is_game {
                                            let hd_path = data_dir
                                                .join("previews")
                                                .join(format!("win_hd_{}.png", h as usize));
                                            let th_val = h as isize;
                                            thread::spawn(move || {
                                                thread::sleep(Duration::from_millis(220));
                                                let _ = capture_window_preview_png(th_val, &hd_path);
                                            });
                                        }
                                    }
                                    WindowFocusOutcome::BlockedElevated => {
                                        send_toast(&home_wv, "该窗口以管理员权限运行且已最小化，请按 Alt+Tab 切回");
                                    }
                                }
                            }
                        }
                        "close_running_window" => {
                            if let Some(h) = msg.get("hwnd").and_then(|v| v.as_i64()) {
                                stage_memory.prune_external(h as isize);
                                close_external_window(h as isize);
                                let p = proxy.clone();
                                let ic = icons_dir.clone();
                                let bwins = browser_windows_payload(&browser_wins);
                                thread::spawn(move || {
                                    thread::sleep(Duration::from_millis(260));
                                    let mut wins = list_running_windows(&ic);
                                    if wins.iter().any(|w| w.hwnd == h as isize) {
                                        thread::sleep(Duration::from_millis(520));
                                        wins = list_running_windows(&ic);
                                    }
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "running_windows_result",
                                        "windows": wins,
                                        "browser_windows": bwins,
                                    })));
                                });
                            }
                        }
                        "dismiss_voice_overlay" => {
                            let _ = proxy.send_event(UserEvent::RawEscapePressed);
                        }
                        "hide_window" => {
                            if last_voice_esc_dismiss_at.elapsed() < Duration::from_millis(320) {
                                return;
                            }
                            overview_open = false;
                            hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, false);
                        }
                        "open_web" => {
                            let item_id = msg.get("item_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let url = msg.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if !is_safe_http_url(&url) {
                                send_toast(&home_wv, "仅支持 http:// 或 https:// 网址");
                                return;
                            }
                            win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                            let should_pause_other = msg
                                .get("pause_other_audio")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false)
                                || is_video_streaming_url(&url);
                            if should_pause_other {
                                pause_other_playing_audio(&last_music_state, &browser_wins, Some(&item_id));
                            }
                            overview_open = false;
                            let allow_web = builtin_web_allowed(&cfg);

                            let navigate_exact = msg
                                .get("navigate_exact")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            let use_incognito = msg
                                .get("incognito")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(cfg.settings.browser_incognito_mode);

                            // If this site card already has an open window with matching incognito mode, focus it!
                            if item_id != "builtin-browser" {
                                if let Some(existing) = browser_wins
                                    .iter_mut()
                                    .find(|b| b.item_id == item_id && b.incognito == use_incognito)
                                {
                                    let existing_wid = existing.win_id;
                                    if navigate_exact && !existing.url.eq_ignore_ascii_case(&url) {
                                        let _ = existing.webview.load_url(&url);
                                        existing.url = url.clone();
                                    }
                                    hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, None, false);
                                    let _ = show_app_window_fullscreen(existing.hwnd, true);
                                    existing.window.set_focus();
                                    let _ = existing.webview.focus();
                                    stage_memory.record(StageTarget::BuiltinBrowser(existing_wid), &cfg.settings.active_desktop_id);
                                    return;
                                }
                            }

                            if browser_wins.len() >= MAX_BROWSER_WINDOWS {
                                send_toast(
                                    &home_wv,
                                    &format!("最多同时开启 {} 个内置网页窗口，请先关闭不需要的窗口", MAX_BROWSER_WINDOWS),
                                );
                                return;
                            }

                            let (mut card_title, brand_key, mut accent_color) = cfg
                                .items
                                .iter()
                                .find(|i| i.id == item_id)
                                .map(|i| (i.title.clone(), i.brand_key.clone(), i.accent_color.clone()))
                                .unwrap_or_else(|| {
                                    let (bk, col) = detect_brand(&url);
                                    (
                                        if use_incognito {
                                            "无痕极速浏览器".to_string()
                                        } else {
                                            "内置极速浏览器".to_string()
                                        },
                                        bk,
                                        col,
                                    )
                                });
                            if use_incognito {
                                if !card_title.starts_with("🕶") {
                                    card_title = format!("🕶 {}", card_title);
                                }
                                accent_color = "#a855f7".to_string();
                            }

                            let bw_win = match WindowBuilder::new()
                                .with_title(&card_title)
                                .with_decorations(false)
                                .with_undecorated_shadow(false)
                                .with_resizable(false)
                                .with_visible(false)
                                .build(elwt)
                            {
                                Ok(w) => w,
                                Err(e) => {
                                    send_toast(&home_wv, &format!("创建独立网页窗口失败: {}", e));
                                    return;
                                }
                            };

                            let bw_hwnd = HWND(bw_win.hwnd() as *mut _);
                            let (_x, _y, bw_w, bw_h) = show_app_window_fullscreen(bw_hwnd, allow_web);
                            let wid = next_browser_id;
                            next_browser_id += 1;

                            let cp = proxy.clone();
                            let nav_p = proxy.clone();
                            let wv = match WebViewBuilder::with_web_context(&mut content_ctx)
                                .with_incognito(use_incognito)
                                .with_url(&url)
                                .with_user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36 Edg/136.0.0.0")
                                .with_bounds(full_rect(bw_w.max(640) as u32, bw_h.max(480) as u32))
                                .with_background_color((6, 7, 11, 255))
                                .with_initialization_script(ISLAND_INIT_SCRIPT)
                                .with_ipc_handler(move |req| {
                                    let _ = cp.send_event(UserEvent::ContentIpc(wid, req.body().to_string()));
                                })
                                .with_new_window_req_handler(move |new_url| {
                                    if is_safe_http_url(&new_url) {
                                        let _ = nav_p.send_event(UserEvent::NavigateContentInPlace(wid, new_url));
                                    }
                                    false
                                })
                                .build_as_child(&bw_win)
                            {
                                Ok(w) => w,
                                Err(e) => {
                                    send_toast(&home_wv, &format!("创建内置网页视图失败: {}", e));
                                    return;
                                }
                            };

                            let _ = wv.zoom(if get_system_dpi_percent() >= 140 { 0.78 } else { 1.0 });
                            if use_incognito {
                                let _ = wv.evaluate_script(
                                    "window.__imdeckSetIncognito && window.__imdeckSetIncognito(true);",
                                );
                            } else {
                                record_recent_visit(&mut cfg, &item_id, &card_title, &url);
                                save_config_async(&config_path, &cfg);
                                push_recent_to_content(&wv, &cfg.recent_visits);
                            }
                            hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, false);
                            let _ = show_app_window_fullscreen(bw_hwnd, allow_web);
                            bw_win.set_focus();
                            let _ = wv.focus();

                            browser_wins.push(BrowserWin {
                                win_id: wid,
                                item_id,
                                title: card_title,
                                url,
                                brand_key,
                                accent_color,
                                incognito: use_incognito,
                                window: bw_win,
                                hwnd: bw_hwnd,
                                webview: wv,
                            });
                            stage_memory.record(StageTarget::BuiltinBrowser(wid), &cfg.settings.active_desktop_id);
                            has_open_web_shared.store(true, Ordering::Relaxed);
                            if !use_incognito {
                                sync_last_open_webs(&mut cfg, &browser_wins);
                                save_config_async(&config_path, &cfg);
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            }

                            spawn_running_windows_refresh(
                                proxy.clone(),
                                icons_dir.clone(),
                                browser_windows_payload(&browser_wins),
                            );
                        }
                        "restore_last_webs" => {
                            let targets: Vec<RecentEntry> = if !cfg.last_open_webs.is_empty() {
                                cfg.last_open_webs.clone()
                            } else {
                                cfg.recent_visits.iter().take(1).cloned().collect()
                            };
                            if targets.is_empty() {
                                eval_home(&home_wv, &json!({ "type": "toast", "message": "暂无可恢复的历史浏览记录" }));
                            } else {
                                for r in &targets {
                                    let _ = proxy.send_event(UserEvent::HomeIpc(
                                        json!({
                                            "type": "open_web",
                                            "item_id": if r.item_id.is_empty() { "builtin-browser" } else { &r.item_id },
                                            "url": r.url,
                                        })
                                        .to_string(),
                                    ));
                                }
                                eval_home(&home_wv, &json!({ "type": "toast", "message": format!("已恢复 {} 个上次浏览的网页", targets.len()) }));
                            }
                        }
                        "delete_recent_visit" => {
                            if let Some(u) = msg.get("url").and_then(|v| v.as_str()) {
                                cfg.recent_visits.retain(|r| !r.url.eq_ignore_ascii_case(u));
                                cfg.last_open_webs.retain(|r| !r.url.eq_ignore_ascii_case(u));
                                save_config_async(&config_path, &cfg);
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                for bw in &browser_wins {
                                    push_recent_to_content(&bw.webview, &cfg.recent_visits);
                                }
                            }
                        }
                        "open_web_in_edge" | "open_url_edge_app" => {
                            let url = msg.get("url").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                            let item_id = msg.get("item_id").and_then(|v| v.as_str()).unwrap_or("builtin-browser").to_string();
                            let title = msg.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let use_incognito = msg
                                .get("incognito")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(cfg.settings.browser_incognito_mode);
                            win_d_guard_seq.fetch_add(1, Ordering::Relaxed);
                            if launch_url_in_edge_app(&url, use_incognito) {
                                if is_video_streaming_url(&url) {
                                    pause_other_playing_audio(&last_music_state, &browser_wins, Some(&item_id));
                                }
                                if !use_incognito {
                                    record_recent_visit(&mut cfg, &item_id, &title, &url);
                                    save_config_async(&config_path, &cfg);
                                    sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                }
                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, false);
                                let toast_msg = if use_incognito {
                                    "🕶 已通过无痕 Edge 独立窗打开（不留痕）"
                                } else if url.contains("gemini.google.com") {
                                    "✨ 已通过 Edge 无边框独立窗打开 Gemini Ultra"
                                } else if url.contains("aistudio.google.com") {
                                    "🔑 已通过 Edge 独立窗打开 Google AI Studio"
                                } else {
                                    "🎬 已通过 Edge 4K 独立影院打开"
                                };
                                eval_home(&home_wv, &json!({ "type": "toast", "message": toast_msg }));
                            }
                        }
                        "clear_recent_visits" => {
                            cfg.recent_visits.clear();
                            cfg.last_open_webs.clear();
                            save_config_async(&config_path, &cfg);
                            sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                            for bw in &browser_wins {
                                push_recent_to_content(&bw.webview, &cfg.recent_visits);
                            }
                            eval_home(&home_wv, &json!({ "type": "toast", "message": "已清空历史浏览记录" }));
                        }
                        "quit_app" => {
                            let _ = std::fs::write(data_dir.join("manual_quit.flag"), b"1");
                            set_windows_taskbar_visible(true);
                            sync_last_open_webs(&mut cfg, &browser_wins);
                            let _ = save_config(&config_path, &cfg);
                            voice_ctrl.shutdown();
                            tts_ctrl.shutdown();
                            music_ctrl.shutdown();
                            browser_wins.clear();
                            *control_flow = ControlFlow::Exit;
                        }
                        "launch_item" => {
                            let item_id = msg.get("item_id").and_then(|v| v.as_str()).unwrap_or("");
                            if let Some(item) = cfg.items.iter_mut().find(|i| i.id == item_id) {
                                item.last_used_at = Some(now_secs());
                                let target = item.target.clone();
                                let args = item.launch_args.clone();
                                let is_game = item.kind == ItemKind::Game;

                                // Hard-destroy all built-in browser windows on game launch for 0MB VRAM overhead!
                                if is_game {
                                    let saved: Vec<(String, String)> = browser_wins
                                        .drain(..)
                                        .map(|b| (b.item_id, b.url))
                                        .collect();
                                    for (sid, surl) in saved {
                                        if let Some(web_it) = cfg.items.iter_mut().find(|i| i.id == sid) {
                                            web_it.last_url = Some(surl);
                                        }
                                    }
                                }
                                save_config_async(&config_path, &cfg);
                                overview_open = false;
                                hide_or_lower_deck(&window, hwnd, &home_wv, cfg.settings.desktop_mode, &mut is_visible, &mut is_deck_raised, last_fg_before_deck, false);
                                // If this desktop app is ALREADY running, immediately restore & focus its existing window in <1ms!
                                let mut focused_existing = false;
                                if !is_game {
                                    if let Some(stem) = Path::new(&target)
                                        .file_stem()
                                        .and_then(|s| s.to_str())
                                        .map(|s| s.to_ascii_lowercase())
                                    {
                                        let all_wins = snapshot_cached_running_windows();
                                        if let Some(existing) = all_wins
                                            .iter()
                                            .find(|w| w.process_name.eq_ignore_ascii_case(&stem))
                                        {
                                            focused_existing = focus_external_window_with_backdrop(
                                                hwnd,
                                                existing.hwnd,
                                                &all_wins,
                                                false,
                                            );
                                        }
                                    }
                                }
                                if !focused_existing {
                                    let p = proxy.clone();
                                    thread::spawn(move || {
                                        if let Err(e) = launch_target(&target, args.as_deref()) {
                                            let _ = p.send_event(UserEvent::TrayShow);
                                            let _ = p.send_event(UserEvent::SendToHome(json!({
                                                "type": "toast",
                                                "message": e,
                                            })));
                                        }
                                    });
                                }
                            }
                        }
                        "update_settings" => {
                            if let Some(raw) = msg.get("settings") {
                                if let Ok(mut next) = serde_json::from_value::<AppSettings>(raw.clone()) {
                                    if next.hotkey != cfg.settings.hotkey {
                                        match validate_hotkey(&next.hotkey).and_then(|_| build_global_hotkey(&next.hotkey)) {
                                            Ok(new_hk) => {
                                                if let Some(mgr) = &hotkey_mgr {
                                                    if let Some(old) = current_hotkey {
                                                        let _ = mgr.unregister(old);
                                                    }
                                                    if mgr.register(new_hk).is_ok() {
                                                        current_hotkey = Some(new_hk);
                                                        update_primary_raw_hotkey(&next.hotkey);
                                                        send_toast(&home_wv, &format!("全局快捷键已更新为 {}", next.hotkey));
                                                    } else {
                                                        if let Some(old) = current_hotkey {
                                                            let _ = mgr.register(old);
                                                        }
                                                        next.hotkey = cfg.settings.hotkey.clone();
                                                        send_toast(&home_wv, "该快捷键被系统占用，已恢复原快捷键");
                                                    }
                                                } else {
                                                    next.hotkey = cfg.settings.hotkey.clone();
                                                    send_toast(&home_wv, "全局热键管理器未初始化，无法更改");
                                                }
                                            }
                                            Err(err) => {
                                                next.hotkey = cfg.settings.hotkey.clone();
                                                send_toast(&home_wv, &err);
                                            }
                                        }
                                    }
                                    if next.auto_start != cfg.settings.auto_start {
                                        if let Ok(exe) = std::env::current_exe() {
                                            let _ = set_auto_start(next.auto_start, &exe);
                                        }
                                    }
                                    let hud_changed = next.top_hud_enabled != cfg.settings.top_hud_enabled
                                        || next.top_hud_theme != cfg.settings.top_hud_theme
                                        || next.hud_offset_x != cfg.settings.hud_offset_x
                                        || next.hud_offset_y != cfg.settings.hud_offset_y;
                                    let orb_changed = next.orb_enabled != cfg.settings.orb_enabled
                                        || next.orb_corner != cfg.settings.orb_corner
                                        || next.orb_offset_x != cfg.settings.orb_offset_x
                                        || next.orb_offset_y != cfg.settings.orb_offset_y;
                                    let wake_changed = next.ai.assistant_name != cfg.settings.ai.assistant_name
                                        || next.ai.wake_aliases != cfg.settings.ai.wake_aliases;
                                    let watch_changed = next.ai.always_listen_enabled != cfg.settings.ai.always_listen_enabled
                                        || next.ai.auto_pause_listen_in_game != cfg.settings.ai.auto_pause_listen_in_game
                                        || next.active_mode != cfg.settings.active_mode;
                                    let taskbar_changed = next.hide_taskbar != cfg.settings.hide_taskbar;
                                    let voice_pack_changed = next.ai.active_voice_pack != cfg.settings.ai.active_voice_pack
                                        || next.ai.user_title != cfg.settings.ai.user_title;
                                    cfg.settings = next;
                                    save_config_async(&config_path, &cfg);
                                    tts_ctrl.configure_engine(&cfg, &load_tts_api_key(&data_dir));
                                    if voice_pack_changed {
                                        let tts_warm = tts_ctrl.clone();
                                        let pack_warm = resolve_voice_pack_for_task(&cfg, "chat");
                                        let greetings_warm = all_wake_greetings(&cfg.settings.ai.user_title);
                                        thread::spawn(move || {
                                            let _ = tts_warm.prewarm_phrases(&greetings_warm, &pack_warm.voice, &pack_warm.rate, &pack_warm.pitch);
                                        });
                                    }
                                    set_win_search_enabled(cfg.settings.win_key_deck_search);
                                    alttab_supervisor.sync(cfg.settings.native_alttab_enabled, hwnd.0 as isize);
                                    if taskbar_changed {
                                        hide_taskbar_shared.store(cfg.settings.hide_taskbar, Ordering::Relaxed);
                                        set_windows_taskbar_visible(!cfg.settings.hide_taskbar);
                                    }
                                    desktop_mode_shared.store(cfg.settings.desktop_mode, Ordering::Relaxed);
                                    let is_gaming = cfg.settings.active_mode == "gaming";
                                    gaming_mode_shared.store(is_gaming, Ordering::Relaxed);
                                    if wake_changed {
                                        let mut words = cfg.settings.ai.wake_aliases.clone();
                                        words.push(cfg.settings.ai.assistant_name.clone());
                                        voice_ctrl.set_wake_words(&words);
                                    }
                                    if watch_changed {
                                        always_listen_shared.store(cfg.settings.ai.always_listen_enabled, Ordering::Relaxed);
                                        auto_pause_game_shared.store(cfg.settings.ai.auto_pause_listen_in_game, Ordering::Relaxed);
                                        let want = cfg.settings.ai.always_listen_enabled
                                            && !(cfg.settings.ai.auto_pause_listen_in_game && is_fullscreen_game_active());
                                        voice_ctrl.set_watch_mode(want);
                                        if cfg.settings.orb_enabled && !alarm_ringing {
                                            eval_orb(&orb_wv, &json!({ "type": "orb_state", "mode": if want { "idle" } else { "paused" } }));
                                        }
                                    }
                                    if orb_changed {
                                        orb_enabled_shared.store(cfg.settings.orb_enabled, Ordering::Relaxed);
                                        if let Ok(mut g) = orb_corner_shared.write() {
                                            *g = cfg.settings.orb_corner.clone();
                                        }
                                        if cfg.settings.orb_enabled {
                                            let (_, _, sw, sh) = show_cyberus_orb_in_corner(
                                                orb_hwnd,
                                                &cfg.settings.orb_corner,
                                                cfg.settings.orb_offset_x,
                                                cfg.settings.orb_offset_y,
                                            );
                                            let _ = orb_wv.set_bounds(full_rect(sw as u32, sh as u32));
                                            let _ = orb_wv.set_visible(true);
                                            eval_orb(&orb_wv, &json!({
                                                "type": "orb_state",
                                                "mode": if cfg.settings.ai.always_listen_enabled { "idle" } else { "paused" },
                                                "is_light_bg": sample_corner_is_light_bg(&cfg.settings.orb_corner),
                                            }));
                                        } else {
                                            hide_overlay_window(orb_hwnd);
                                        }
                                    }
                                    if hud_changed {
                                        if !cfg.settings.top_hud_enabled {
                                            top_hud_visible = false;
                                            eval_top_hud(&top_hud_wv, &json!({ "type": "hud_clear" }));
                                            hide_overlay_window(top_hud_hwnd);
                                        } else {
                                            let (hw, hh) = show_top_hud_overlay_top_right(
                                                top_hud_hwnd,
                                                cfg.settings.hud_offset_x,
                                                cfg.settings.hud_offset_y,
                                            );
                                            let _ = top_hud_wv.set_bounds(full_rect(hw.max(300) as u32, hh.max(200) as u32));
                                            let _ = top_hud_wv.set_visible(true);
                                            top_hud_visible = true;
                                            let pal = sample_top_right_bg_adaptive_palette();
                                            eval_top_hud(&top_hud_wv, &json!({
                                                "type": "hud_palette",
                                                "theme": cfg.settings.top_hud_theme,
                                                "palette": pal,
                                            }));
                                            eval_top_hud(&top_hud_wv, &json!({
                                                "type": "hud_push",
                                                "id": "hud-theme-preview",
                                                "tag": "✦",
                                                "text": "顶层悬浮配色已更新 · 点击可快消",
                                                "status": "done",
                                                "fade_ms": 3600,
                                            }));
                                        }
                                    }
                                    sync_active_mode_filter(&data_dir, &cfg);
                                    if let Ok(mut roots) = allow_roots.write() {
                                        *roots = collect_allow_roots(&cfg, &data_dir);
                                    }
                                    sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                                    if !side_cards_enabled_in_cfg(&cfg) {
                                        if side_cards_visible {
                                            side_cards_visible = false;
                                            hide_overlay_window(side_cards_hwnd);
                                            let _ = side_cards_wv.set_visible(false);
                                        }
                                    } else if !interstellar_locked && !overview_open && !is_fullscreen_game_active() {
                                        side_cards_in_game_hidden = false;
                                        spawn_running_windows_refresh(
                                            proxy.clone(),
                                            icons_dir.clone(),
                                            browser_windows_payload(&browser_wins),
                                        );
                                    }
                                }
                            }
                        }
                        "upsert_item" => {
                            if let Some(raw) = msg.get("item") {
                                if let Ok(mut item) = serde_json::from_value::<DeckItem>(raw.clone()) {
                                    if item.kind == ItemKind::Web && item.brand_key.is_none() {
                                        let (bk, col) = detect_brand(&item.target);
                                        item.brand_key = bk;
                                        item.accent_color = col;
                                    }
                                    if let Some(pos) = cfg.items.iter().position(|i| i.id == item.id) {
                                        cfg.items[pos] = item;
                                    } else {
                                        cfg.items.insert(0, item);
                                    }
                                    save_config_async(&config_path, &cfg);
                                    if let Ok(mut roots) = allow_roots.write() {
                                        *roots = collect_allow_roots(&cfg, &data_dir);
                                    }
                                    sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                    send_toast(&home_wv, "卡片已保存");
                                }
                            }
                        }
                        "delete_item" => {
                            if let Some(id) = msg.get("item_id").and_then(|v| v.as_str()) {
                                cfg.items.retain(|i| i.id != id);
                                save_config_async(&config_path, &cfg);
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                send_toast(&home_wv, "卡片已删除");
                            }
                        }
                        "rescan_games" => {
                            let p = proxy.clone();
                            let ic = icons_dir.clone();
                            thread::spawn(move || {
                                let games = scan_default_game_libraries(&ic);
                                let _ = p.send_event(UserEvent::ApplyRescannedGames(games));
                            });
                        }
                        "scan_bookmarks" => {
                            let p = proxy.clone();
                            thread::spawn(move || {
                                let bms = scan_browser_bookmarks();
                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                    "type": "bookmarks_result",
                                    "bookmarks": bms,
                                })));
                            });
                        }
                        "scan_apps" => {
                            let p = proxy.clone();
                            let ic = icons_dir.clone();
                            thread::spawn(move || {
                                let apps = scan_installed_apps(&ic);
                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                    "type": "apps_result",
                                    "apps": apps,
                                })));
                            });
                        }
                        "scan_videos" => {
                            let p = proxy.clone();
                            let folders = cfg.settings.video_folders.clone();
                            thread::spawn(move || {
                                let vids = scan_video_folders(&folders);
                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                    "type": "videos_result",
                                    "videos": vids,
                                })));
                            });
                        }
                        "import_bookmarks" => {
                            if let Some(arr) = msg.get("bookmarks").and_then(|v| v.as_array()).cloned() {
                                let p = proxy.clone();
                                let adir = assets_dir.clone();
                                thread::spawn(move || {
                                    let mut created = Vec::new();
                                    for (idx, b) in arr.iter().enumerate() {
                                        let url = b.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                        let title = b.get("title").and_then(|v| v.as_str()).unwrap_or("网页").to_string();
                                        let folder = b.get("folder").and_then(|v| v.as_str()).unwrap_or("浏览器书签");
                                        if !(url.starts_with("http://") || url.starts_with("https://")) {
                                            continue;
                                        }
                                        let meta = fetch_and_cache_url_metadata(&url, &adir).ok();
                                        let (brand_key, accent_color) = meta
                                            .as_ref()
                                            .map(|m| (m.brand_key.clone(), m.accent_color.clone()))
                                            .unwrap_or_else(|| detect_brand(&url));
                                        created.push(DeckItem {
                                            id: format!("web-bm-{}-{}", now_secs(), idx),
                                            kind: ItemKind::Web,
                                            title,
                                            subtitle: format!("{} · 零边框沉浸打开", folder),
                                            category_id: "web".into(),
                                            target: url,
                                            launch_args: None,
                                            cover_path: meta.as_ref().and_then(|m| m.cover_path.clone()),
                                            bg_media_path: meta.as_ref().and_then(|m| m.cover_path.clone()),
                                            icon_path: meta.as_ref().and_then(|m| m.icon_path.clone()),
                                            accent_color,
                                            brand_key,
                                            hidden: false,
                                            pinned: false,
                                            last_used_at: None,
                                            last_url: None,
                                        });
                                    }
                                    let _ = p.send_event(UserEvent::ApplyBookmarkImports(created));
                                });
                            }
                        }
                        "import_apps" => {
                            if let Some(arr) = msg.get("apps").and_then(|v| v.as_array()) {
                                let mut added = 0usize;
                                for (idx, a) in arr.iter().enumerate() {
                                    let title = a.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                    let target = a.get("target_path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                    let icon = a.get("icon_path").and_then(|v| v.as_str()).map(|s| s.to_string());
                                    if title.is_empty() || target.is_empty() {
                                        continue;
                                    }
                                    if cfg.items.iter().any(|i| i.target.eq_ignore_ascii_case(&target)) {
                                        continue;
                                    }
                                    cfg.items.insert(0, DeckItem {
                                        id: format!("app-{}-{}", now_secs(), idx),
                                        kind: ItemKind::App,
                                        title,
                                        subtitle: "常用软件 · 一键启动".into(),
                                        category_id: "app".into(),
                                        target,
                                        launch_args: None,
                                        cover_path: None,
                                        bg_media_path: None,
                                        icon_path: icon,
                                        accent_color: "#4f8cff".into(),
                                        brand_key: None,
                                        hidden: false,
                                        pinned: false,
                                        last_used_at: None,
                                        last_url: None,
                                    });
                                    added += 1;
                                }
                                save_config_async(&config_path, &cfg);
                                sync_home_state(&home_wv, &cfg, &media_server, &data_dir);
                                send_toast(&home_wv, &format!("已添加 {} 款常用软件", added));
                            }
                        }
                        "fetch_url_meta" => {
                            if let Some(url) = msg.get("url").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                                let p = proxy.clone();
                                let adir = assets_dir.clone();
                                thread::spawn(move || match fetch_and_cache_url_metadata(&url, &adir) {
                                    Ok(meta) => {
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "url_meta_result",
                                            "meta": meta,
                                        })));
                                    }
                                    Err(err) => {
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "url_meta_result",
                                            "error": err,
                                        })));
                                    }
                                });
                            }
                        }
                        "pick_file" => {
                            let field = msg.get("field").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let fkind = msg.get("kind").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            set_dynamic_topmost(hwnd, false);
                            let p = proxy.clone();
                            thread::spawn(move || {
                                let path = pick_path_dialog(&fkind);
                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                    "type": "pick_file_result",
                                    "field": field,
                                    "path": path,
                                })));
                            });
                        }
                        "open_external_video" => {
                            if let Some(p) = msg.get("path").and_then(|v| v.as_str()) {
                                set_dynamic_topmost(hwnd, false);
                                let _ = launch_target(p, None);
                            }
                        }
                        "gemini_studio_status" => {
                            let ddir = data_dir.clone();
                            let p = proxy.clone();
                            thread::spawn(move || {
                                let key = load_gemini_api_key(&ddir);
                                let history = load_studio_history(&ddir);
                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                    "type": "gemini_studio_status",
                                    "has_key": !key.is_empty(),
                                    "key_mask": mask_api_key(&key),
                                    "history": history,
                                })));
                            });
                        }
                        "gemini_save_key" => {
                            let key = msg.get("api_key").and_then(|v| v.as_str()).unwrap_or("").trim();
                            match save_gemini_api_key(&data_dir, key) {
                                Ok(_) => {
                                    let effective = load_gemini_api_key(&data_dir);
                                    let history = load_studio_history(&data_dir);
                                    eval_home(&home_wv, &json!({
                                        "type": "gemini_studio_status",
                                        "has_key": !effective.is_empty(),
                                        "key_mask": mask_api_key(&effective),
                                        "history": history,
                                    }));
                                    send_toast(&home_wv, if effective.is_empty() {
                                        "已清空本地 Gemini API Key"
                                    } else {
                                        "✨ 已安全保存 Google Gemini API Key 到本机"
                                    });
                                }
                                Err(e) => send_toast(&home_wv, &format!("⚠ {}", e)),
                            }
                        }
                        "gemini_pick_ref" => {
                            let target = msg.get("target").and_then(|v| v.as_str()).unwrap_or("banana").to_string();
                            set_dynamic_topmost(hwnd, false);
                            let p = proxy.clone();
                            let roots_arc = allow_roots.clone();
                            thread::spawn(move || {
                                let picked = pick_path_dialog("cover");
                                if let Some(ref pth) = picked {
                                    if let Some(parent) = Path::new(pth).parent() {
                                        if let Ok(mut w) = roots_arc.write() {
                                            if !w.iter().any(|r| r == parent) {
                                                w.push(parent.to_path_buf());
                                            }
                                        }
                                    }
                                }
                                let _ = p.send_event(UserEvent::SendToHome(json!({
                                    "type": "gemini_ref_picked",
                                    "target": target,
                                    "path": picked,
                                })));
                            });
                        }
                        "gemini_text_run" => {
                            let req_id = msg.get("req_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let model = msg.get("model").and_then(|v| v.as_str()).unwrap_or("gemini-4-hydrogen").to_string();
                            let prompt = msg.get("prompt").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let system_instruction = msg.get("system_instruction").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let ref_image = msg.get("ref_image").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let prev_id = msg.get("previous_interaction_id").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let api_key = load_gemini_api_key(&data_dir);
                            let p = proxy.clone();
                            thread::spawn(move || {
                                match run_text_creation(
                                    &api_key,
                                    &model,
                                    &prompt,
                                    system_instruction.as_deref(),
                                    ref_image.as_deref(),
                                    prev_id.as_deref(),
                                ) {
                                    Ok(res) => {
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "gemini_text_result",
                                            "ok": true,
                                            "req_id": req_id,
                                            "interaction_id": res.interaction_id,
                                            "model": res.model,
                                            "text": res.text,
                                        })));
                                    }
                                    Err(err) => {
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "gemini_text_result",
                                            "ok": false,
                                            "req_id": req_id,
                                            "error": err,
                                        })));
                                    }
                                }
                            });
                        }
                        "gemini_banana_run" => {
                            let req_id = msg.get("req_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let model = msg.get("model").and_then(|v| v.as_str()).unwrap_or("gemini-nano-banana-2.1").to_string();
                            let prompt = msg.get("prompt").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let aspect_ratio = msg.get("aspect_ratio").and_then(|v| v.as_str()).unwrap_or("16:9").to_string();
                            let image_size = msg.get("image_size").and_then(|v| v.as_str()).unwrap_or("2K").to_string();
                            let ref_image = msg.get("ref_image").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let prev_id = msg.get("previous_interaction_id").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let api_key = load_gemini_api_key(&data_dir);
                            let ddir = data_dir.clone();
                            let p = proxy.clone();
                            thread::spawn(move || {
                                match run_banana_generation(
                                    &api_key,
                                    &ddir,
                                    &model,
                                    &prompt,
                                    &aspect_ratio,
                                    &image_size,
                                    ref_image.as_deref(),
                                    prev_id.as_deref(),
                                ) {
                                    Ok(res) => {
                                        let history = load_studio_history(&ddir);
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "gemini_banana_result",
                                            "ok": true,
                                            "req_id": req_id,
                                            "interaction_id": res.interaction_id,
                                            "model": res.model,
                                            "image_path": res.image_path,
                                            "text": res.text,
                                            "aspect_ratio": res.aspect_ratio,
                                            "image_size": res.image_size,
                                            "item": res.item,
                                            "history": history,
                                        })));
                                    }
                                    Err(err) => {
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "gemini_banana_result",
                                            "ok": false,
                                            "req_id": req_id,
                                            "error": err,
                                        })));
                                    }
                                }
                            });
                        }
                        "gemini_tts_run" => {
                            let req_id = msg.get("req_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let model = msg.get("model").and_then(|v| v.as_str()).unwrap_or("gemini-3.8-flash-tts").to_string();
                            let text = msg.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let voice = msg.get("voice").and_then(|v| v.as_str()).unwrap_or("Kore").to_string();
                            let style = msg.get("style").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let api_key = load_gemini_api_key(&data_dir);
                            let ddir = data_dir.clone();
                            let p = proxy.clone();
                            thread::spawn(move || {
                                match run_tts_generation(
                                    &api_key,
                                    &ddir,
                                    &model,
                                    &text,
                                    &voice,
                                    style.as_deref(),
                                ) {
                                    Ok(res) => {
                                        let history = load_studio_history(&ddir);
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "gemini_tts_result",
                                            "ok": true,
                                            "req_id": req_id,
                                            "interaction_id": res.interaction_id,
                                            "model": res.model,
                                            "audio_path": res.audio_path,
                                            "voice": res.voice,
                                            "style": res.style,
                                            "item": res.item,
                                            "history": history,
                                        })));
                                    }
                                    Err(err) => {
                                        let _ = p.send_event(UserEvent::SendToHome(json!({
                                            "type": "gemini_tts_result",
                                            "ok": false,
                                            "req_id": req_id,
                                            "error": err,
                                        })));
                                    }
                                }
                            });
                        }
                        "gemini_copy_image" => {
                            if let Some(p_str) = msg.get("path").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                                let p = proxy.clone();
                                thread::spawn(move || {
                                    let message = match copy_image_file_to_clipboard(Path::new(&p_str)) {
                                        Ok(()) => "📋 已复制图片到剪贴板，可直接 Ctrl+V 粘贴".to_string(),
                                        Err(e) => format!("⚠ 复制图片失败: {}", e),
                                    };
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "toast",
                                        "message": message,
                                    })));
                                });
                            }
                        }
                        "gemini_set_wallpaper" => {
                            if let Some(p_str) = msg.get("path").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                                let mut applied_name = "当前桌面".to_string();
                                if let Some(slot) = cfg
                                    .settings
                                    .desktop_spaces
                                    .iter_mut()
                                    .find(|d| d.id == cfg.settings.active_desktop_id)
                                {
                                    slot.wallpaper_path = Some(p_str.to_string());
                                    slot.wallpaper_kind = "image".to_string();
                                    slot.wallpaper_preview_path = None;
                                    applied_name = slot.name.clone();
                                } else {
                                    cfg.settings.global_wallpaper_path = Some(p_str.to_string());
                                    cfg.settings.global_wallpaper_kind = "image".to_string();
                                }
                                if let Ok(mut w) = allow_roots.write() {
                                    *w = collect_allow_roots(&cfg, &data_dir);
                                }
                                save_config_async(&config_path, &cfg);
                                sync_home_state_force(&home_wv, &cfg, &media_server, &data_dir);
                                send_toast(&home_wv, &format!("🖼️ 已将 Nano Banana 作品设为「{}」壁纸", applied_name));
                            }
                        }
                        "gemini_delete_history" => {
                            if let Some(id) = msg.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                                let ddir = data_dir.clone();
                                let p = proxy.clone();
                                thread::spawn(move || {
                                    let history = delete_studio_history_item(&ddir, &id);
                                    let key = load_gemini_api_key(&ddir);
                                    let _ = p.send_event(UserEvent::SendToHome(json!({
                                        "type": "gemini_studio_status",
                                        "has_key": !key.is_empty(),
                                        "key_mask": mask_api_key(&key),
                                        "history": history,
                                    })));
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    });
}

static OVERVIEW_BATCH_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

fn list_clipboard_stickers(data_dir: &Path) -> Vec<Value> {
    let st_dir = data_dir.join("assets").join("stickers");
    let Ok(entries) = std::fs::read_dir(&st_dir) else {
        return Vec::new();
    };
    let mut files: Vec<(u64, PathBuf, String)> = Vec::new();
    for e in entries.flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let ext = p
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif") {
            continue;
        }
        let mtime = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let name = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("表情")
            .to_string();
        files.push((mtime, p, name));
    }
    files.sort_by(|a, b| b.0.cmp(&a.0));
    files
        .into_iter()
        .take(60)
        .map(|(_, p, name)| {
            json!({
                "path": p.to_string_lossy().to_string(),
                "name": name,
            })
        })
        .collect()
}

fn spawn_overview_batch_previews(
    proxy: EventLoopProxy<UserEvent>,
    data_dir: PathBuf,
    browser_targets: Vec<(String, isize)>,
    delay_ms: u64,
) {
    if OVERVIEW_BATCH_IN_FLIGHT.swap(true, Ordering::AcqRel) {
        return;
    }
    thread::spawn(move || {
        if delay_ms > 0 {
            thread::sleep(Duration::from_millis(delay_ms));
        }
        let previews_dir = data_dir.join("previews");
        let icons_dir = data_dir.join("icons");
        let _ = std::fs::create_dir_all(&previews_dir);
        let mut batch_items: Vec<Value> = Vec::new();

        for (key, th) in browser_targets {
            let out_path = previews_dir.join(format!("ov_{}.png", key));
            let fresh = capture_window_preview_png(th, &out_path).unwrap_or(false);
            if fresh || out_path.is_file() {
                batch_items.push(json!({
                    "key": key,
                    "path": out_path.to_string_lossy().to_string(),
                }));
            }
        }

        let wins = list_running_windows(&icons_dir);
        for w in wins.into_iter().take(16) {
            let key = format!("win-{}", w.hwnd);
            let out_path = previews_dir.join(format!("win_hd_{}.png", w.hwnd as usize));
            let fresh = if !w.is_minimized {
                capture_window_preview_png(w.hwnd, &out_path).unwrap_or(false)
            } else {
                false
            };
            if fresh || out_path.is_file() {
                batch_items.push(json!({
                    "key": key,
                    "path": out_path.to_string_lossy().to_string(),
                }));
            }
        }

        if !batch_items.is_empty() {
            let _ = proxy.send_event(UserEvent::SendToHome(json!({
                "type": "overview_previews_batch",
                "items": batch_items,
            })));
        }
        OVERVIEW_BATCH_IN_FLIGHT.store(false, Ordering::Release);
    });
}

#[cfg(test)]
mod win_d_tests {
    use super::*;

    #[test]
    fn resolve_win_d_fallback_handles_explorer_foreground_race() {
        let alive = |h: isize| matches!(h, 101 | 202 | 303);
        // 1. Live target always wins
        assert_eq!(
            resolve_win_d_fallback_target(
                Some(StageTarget::BuiltinBrowser(7)),
                &[101],
                202,
                Some(303),
                &[9],
                alive,
            ),
            Some(StageTarget::BuiltinBrowser(7))
        );
        // 2. When Explorer already switched fg to Progman (live_target == None), use top visible external window
        assert_eq!(
            resolve_win_d_fallback_target(None, &[101, 202], 202, Some(303), &[], alive),
            Some(StageTarget::ExternalWindow(101))
        );
        // 3. When Explorer already minimized visible windows 1ms earlier, fallback to last_external_fg_shared
        assert_eq!(
            resolve_win_d_fallback_target(None, &[], 202, Some(303), &[], alive),
            Some(StageTarget::ExternalWindow(202))
        );
        // 4. When last_external_fg_shared is stale/dead, fallback to last_fg_before_deck
        assert_eq!(
            resolve_win_d_fallback_target(None, &[], 999, Some(303), &[], alive),
            Some(StageTarget::ExternalWindow(303))
        );
        // 5. Fallback to open built-in browser if no external window is alive
        assert_eq!(
            resolve_win_d_fallback_target(None, &[], 0, None, &[4, 8], alive),
            Some(StageTarget::BuiltinBrowser(8))
        );
    }
}
