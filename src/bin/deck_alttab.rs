#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Clean-room, ultra-lightweight (~2.5 MB RAM, zero UI/WebView2) `Alt + Tab` & `Win + Tab`
//! micro-bridge for `ImmersiveDeck`.
//! - Keeps `ImmersiveDeck.exe` 100% free of `WH_KEYBOARD_LL` hooks (Vanguard/ACE anti-cheat safety)
//! - Intercepts both `Alt + Tab` and `Win + Tab` natively without requiring PowerToys
//! - Passes through 100% untouched inside fullscreen games or when `ImmersiveDeck` is closed
//! - Self-terminates immediately when its parent `ImmersiveDeck.exe` exits.

use immersive_deck::alttab_bridge::{
    AltTabHookMachine, BridgeAction, HookDisposition, VK_D_U32, VK_LWIN_U32, VK_RWIN_U32,
    WM_DECK_ALTTAB_BRIDGE,
};
use immersive_deck::window_mgr::is_fullscreen_game_active;
use std::path::Path;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, BOOL, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, STILL_ACTIVE,
    WPARAM,
};
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcessId, GetExitCodeProcess, OpenProcess,
    QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, GetAsyncKeyState, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_CONTROL, VK_LCONTROL,
    VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
    VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW,
    EnumWindows, GetForegroundWindow, GetMessageW, GetWindowLongW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindow, KillTimer, PostMessageW, PostQuitMessage, RegisterClassW,
    SetTimer, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, GWL_EXSTYLE, HHOOK,
    HWND_MESSAGE, KBDLLHOOKSTRUCT, LLKHF_ALTDOWN, LLKHF_INJECTED, MSG, WH_KEYBOARD_LL,
    WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WNDCLASSW,
    WS_EX_TOOLWINDOW,
};

static HOST_HWND: AtomicIsize = AtomicIsize::new(0);
static HOST_PID: AtomicU32 = AtomicU32::new(0);
static START_AT: OnceLock<Instant> = OnceLock::new();
static MACHINE: OnceLock<Mutex<AltTabHookMachine>> = OnceLock::new();

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn now_ms() -> u64 {
    START_AT.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return true;
    }
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code).is_ok() && code == STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(h);
        ok
    }
}

fn discover_host_hwnd() -> isize {
    struct FindCtx {
        my_pid: u32,
        found: isize,
    }
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut FindCtx);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.my_pid {
            return BOOL(1);
        }
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return BOOL(1);
        };
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let mut stem = String::new();
        if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
            .is_ok()
            && len > 0
        {
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            stem = Path::new(&full)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
        }
        let _ = CloseHandle(h);
        if matches!(stem.as_str(), "immersivedeck" | "immersive-deck" | "immersive_deck") {
            let mut tbuf = [0u16; 128];
            let tn = GetWindowTextW(hwnd, &mut tbuf);
            let title = if tn > 0 {
                String::from_utf16_lossy(&tbuf[..tn as usize])
            } else {
                String::new()
            };
            // Note: ImmersiveDeck's main desktop HWND carries WS_EX_TOOLWINDOW (0x90) in desktop_mode
            // so its title ("ImmersiveDeck" / "Immersive Deck") is the authoritative identifier!
            if title.eq_ignore_ascii_case("ImmersiveDeck") || title.contains("Immersive Deck") {
                ctx.found = hwnd.0 as isize;
                return BOOL(0);
            }
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if (ex & WS_EX_TOOLWINDOW.0) == 0 && ctx.found == 0 {
                ctx.found = hwnd.0 as isize;
            }
        }
        BOOL(1)
    }

    let mut ctx = FindCtx {
        my_pid: unsafe { GetCurrentProcessId() },
        found: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut FindCtx as isize));
    }
    ctx.found
}

fn resolve_live_host_hwnd() -> Option<HWND> {
    let cached = HOST_HWND.load(Ordering::Relaxed);
    if cached != 0 {
        let h = HWND(cached as *mut _);
        if unsafe { IsWindow(h).as_bool() } {
            return Some(h);
        }
    }
    let found = discover_host_hwnd();
    if found != 0 {
        HOST_HWND.store(found, Ordering::Relaxed);
        Some(HWND(found as *mut _))
    } else {
        None
    }
}

fn is_external_fullscreen_game() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let mut fg_pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut fg_pid));
        let host_pid = HOST_PID.load(Ordering::Relaxed);
        if fg_pid != 0 && (fg_pid == host_pid || fg_pid == GetCurrentProcessId()) {
            return false;
        }
    }
    is_fullscreen_game_active()
}

fn dispatch_bridge_action(action: BridgeAction) {
    if let Some(host) = resolve_live_host_hwnd() {
        unsafe {
            let mut host_pid = HOST_PID.load(Ordering::Relaxed);
            if host_pid == 0 {
                GetWindowThreadProcessId(host, Some(&mut host_pid));
            }
            if host_pid != 0 {
                let _ = AllowSetForegroundWindow(host_pid);
            }
            let _ = AllowSetForegroundWindow(u32::MAX);
            let _ = PostMessageW(
                host,
                WM_DECK_ALTTAB_BRIDGE,
                WPARAM(action.to_wparam()),
                LPARAM(0),
            );
        }
    }
}

unsafe fn query_async_alt() -> bool {
    ((GetAsyncKeyState(VK_MENU.0 as i32) as u16) & 0x8000) != 0
        || ((GetAsyncKeyState(VK_LMENU.0 as i32) as u16) & 0x8000) != 0
        || ((GetAsyncKeyState(VK_RMENU.0 as i32) as u16) & 0x8000) != 0
}

unsafe fn query_async_win() -> bool {
    ((GetAsyncKeyState(VK_LWIN.0 as i32) as u16) & 0x8000) != 0
        || ((GetAsyncKeyState(VK_RWIN.0 as i32) as u16) & 0x8000) != 0
}

unsafe fn query_async_shift() -> bool {
    ((GetAsyncKeyState(VK_SHIFT.0 as i32) as u16) & 0x8000) != 0
        || ((GetAsyncKeyState(VK_LSHIFT.0 as i32) as u16) & 0x8000) != 0
        || ((GetAsyncKeyState(VK_RSHIFT.0 as i32) as u16) & 0x8000) != 0
}

unsafe fn query_async_ctrl() -> bool {
    ((GetAsyncKeyState(VK_CONTROL.0 as i32) as u16) & 0x8000) != 0
        || ((GetAsyncKeyState(VK_LCONTROL.0 as i32) as u16) & 0x8000) != 0
        || ((GetAsyncKeyState(VK_RCONTROL.0 as i32) as u16) & 0x8000) != 0
}

unsafe fn query_async_tab() -> bool {
    ((GetAsyncKeyState(VK_TAB.0 as i32) as u16) & 0x8000) != 0
}

unsafe extern "system" fn ll_kbd_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && lparam.0 != 0 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let msg = wparam.0 as u32;
        let is_keydown = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_keyup = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        if is_keydown || is_keyup {
            let is_injected = (kb.flags.0 & LLKHF_INJECTED.0) != 0;
            let ll_alt = (kb.flags.0 & LLKHF_ALTDOWN.0) != 0;
            let os_alt = ll_alt || query_async_alt();
            let os_win = query_async_win();
            let os_shift = query_async_shift();
            let os_ctrl = query_async_ctrl();

            let need_host_check =
                (kb.vkCode == 0x09 && is_keydown && !is_injected)
                    || (kb.vkCode == VK_D_U32 && is_keydown && os_win && !os_alt && !os_ctrl);
            let host_ready = if need_host_check {
                resolve_live_host_hwnd().is_some() && !is_external_fullscreen_game()
            } else {
                true
            };

            let cell = MACHINE.get_or_init(|| Mutex::new(AltTabHookMachine::new()));
            if let Ok(mut m) = cell.lock() {
                let win_d_res = if kb.vkCode == VK_D_U32
                    || (is_keyup && matches!(kb.vkCode, VK_LWIN_U32 | VK_RWIN_U32) && m.is_win_d_active())
                {
                    m.on_win_d_key(kb.vkCode, is_keyup, os_win, os_alt, os_ctrl, host_ready)
                } else {
                    None
                };
                let (disp, act) = if let Some(res) = win_d_res {
                    res
                } else {
                    m.on_key(
                        kb.vkCode,
                        is_keyup,
                        is_injected,
                        os_alt,
                        os_win,
                        os_shift,
                        host_ready,
                        now_ms(),
                    )
                };
                drop(m);
                if let Some(a) = act {
                    dispatch_bridge_action(a);
                }
                match disp {
                    HookDisposition::Swallow { suppress_menu_tap } => {
                        if suppress_menu_tap {
                            // Suppress Alt menu bar / Win Start Menu activation on chord release
                            keybd_event(0xFF, 0, KEYBD_EVENT_FLAGS(0), 0);
                            keybd_event(0xFF, 0, KEYEVENTF_KEYUP, 0);
                        }
                        return LRESULT(1);
                    }
                    HookDisposition::PassThroughWithMenuSuppress => {
                        // Suppress Windows Start Menu pop before letting physical VK_LWIN/VK_RWIN keyup pass through
                        keybd_event(0xFF, 0, KEYBD_EVENT_FLAGS(0), 0);
                        keybd_event(0xFF, 0, KEYEVENTF_KEYUP, 0);
                    }
                    HookDisposition::PassThrough => {}
                }
            }
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

unsafe extern "system" fn bridge_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TIMER {
        let host_pid = HOST_PID.load(Ordering::Relaxed);
        if host_pid != 0 && !is_pid_alive(host_pid) {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        let os_alt = query_async_alt();
        let os_win = query_async_win();
        let os_tab = query_async_tab();
        if let Some(cell) = MACHINE.get() {
            if let Ok(mut m) = cell.lock() {
                if let Some(act) = m.poll_watchdog(os_alt, os_win, os_tab) {
                    drop(m);
                    dispatch_bridge_action(act);
                }
            }
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn parse_cli_args() {
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--host-hwnd" if i + 1 < args.len() => {
                if let Ok(v) = args[i + 1].parse::<isize>() {
                    HOST_HWND.store(v, Ordering::Relaxed);
                }
                i += 2;
            }
            "--host-pid" if i + 1 < args.len() => {
                if let Ok(v) = args[i + 1].parse::<u32>() {
                    HOST_PID.store(v, Ordering::Relaxed);
                }
                i += 2;
            }
            _ => i += 1,
        }
    }
}

fn main() {
    parse_cli_args();
    let _ = START_AT.set(Instant::now());
    let _ = MACHINE.set(Mutex::new(AltTabHookMachine::new()));

    unsafe {
        let mtx_name = wide_z("Local\\ImmersiveDeck_AltTabBridge_v1");
        let Ok(_mtx) = CreateMutexW(None, true, PCWSTR(mtx_name.as_ptr())) else {
            return;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }

        let cls_name = wide_z("ImmersiveDeck_AltTabBridgeMsgWnd");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(bridge_wndproc),
            lpszClassName: PCWSTR(cls_name.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let Ok(msg_hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(cls_name.as_ptr()),
            PCWSTR::null(),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            None,
            None,
        ) else {
            return;
        };

        let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_kbd_proc), None, 0) else {
            return;
        };
        let _ = SetTimer(msg_hwnd, 1, 60, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = KillTimer(msg_hwnd, 1);
        let _ = UnhookWindowsHookEx(hook);
    }
}
