use crate::config::{is_allowed_in_mode, validate_hotkey, ModeProfile, ParsedHotkey};
use crate::scanners::apps::extract_file_icon_png;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, BOOL, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, LRESULT, POINT,
    RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DwmSetWindowAttribute, DWMNCRP_DISABLED, DWMWA_BORDER_COLOR,
    DWMWA_CLOAKED, DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateEllipticRgn, CreateSolidBrush,
    DeleteDC, DeleteObject, GetDC, GetDIBits, GetMonitorInfoW, GetObjectW, MonitorFromPoint,
    MonitorFromWindow, ReleaseDC, SelectObject, SetWindowRgn, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY, SRCCOPY,
};
use windows::Win32::System::Threading::{
    AttachThreadInput, CreateEventW, CreateMutexW, GetCurrentProcessId, GetCurrentThreadId,
    OpenEventW, OpenProcess, QueryFullProcessImageNameW, SetEvent, WaitForSingleObject,
    EVENT_MODIFY_STATE, INFINITE, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, GetAsyncKeyState, GetKeyboardLayout, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_MEDIA_NEXT_TRACK,
    VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RAWKEYBOARD, RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEKEYBOARD,
};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, SHQueryUserNotificationState, ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE,
    APPBARDATA, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, CallWindowProcW, EnumWindows, FindWindowExW, GetAncestor, GetClassLongPtrW,
    GetClassNameW, GetClientRect, GetCursorPos, GetForegroundWindow, GetIconInfo, GetSystemMetrics, GetWindowLongW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsChild, IsIconic, IsWindow, IsWindowVisible,
    IsZoomed, PostMessageW, SendMessageTimeoutW, SetClassLongPtrW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowLongW, SetWindowPos, SetWindowTextW, ShowWindow, ShowWindowAsync,
    SwitchToThisWindow, SystemParametersInfoW, GA_ROOT, GA_ROOTOWNER, GCLP_HBRBACKGROUND, GCLP_HICON, GCLP_HICONSM,
    GWLP_WNDPROC, GWL_EXSTYLE, GWL_STYLE, HICON, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOP,
    HWND_TOPMOST, ICON_BIG, ICON_SMALL, ICON_SMALL2, ICONINFO, RI_KEY_BREAK, SMTO_ABORTIFHUNG,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SPIF_SENDCHANGE, SPI_SETWORKAREA, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW,
    SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINDOWPOS, WM_CLOSE, WM_GETICON,
    WM_INPUT, WM_WINDOWPOSCHANGING, WNDPROC,
    WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_EX_WINDOWEDGE, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_VISIBLE,
};

const WAKE_EVENT_NAME: &str = "Local\\ImmersiveDeck_WakeEvent_v1";

static PINNED_TO_BOTTOM: AtomicBool = AtomicBool::new(false);
static DESKTOP_BACKDROP_LOCKED: AtomicBool = AtomicBool::new(false);
static ORIG_WNDPROC: AtomicIsize = AtomicIsize::new(0);
static WIN_D_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static DOUBLE_ALT_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static PRIMARY_HK_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static VOICE_HK_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static SCREENSHOT_HK_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static SYSMON_HK_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static FILEHUB_HK_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static SNAP_HK_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static CLIPBOARD_HK_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static WIN_SEARCH_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static WIN_SEARCH_ENABLED: AtomicBool = AtomicBool::new(true);
static WIN_SEARCH_SUPPRESS_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static LAST_NON_WIN_KEY_MS: AtomicU64 = AtomicU64::new(0);
static RAW_ESCAPE_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static RAW_ESCAPE_ENABLED: AtomicBool = AtomicBool::new(false);
static WIN_TAB_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static WIN_RELEASE_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static ALT_RELEASE_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static ALTTAB_BRIDGE_CALLBACK: OnceLock<Box<dyn Fn(crate::alttab_bridge::BridgeAction) + Send + Sync>> =
    OnceLock::new();
static RAW_WIN_PHYSICALLY_DOWN: AtomicBool = AtomicBool::new(false);
static DISPLAY_CHANGE_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static SESSION_UNLOCK_CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
const WM_DISPLAYCHANGE_MSG: u32 = 0x007E;
const WM_WTSSESSION_CHANGE_MSG: u32 = 0x02B1;
const WTS_SESSION_UNLOCK_EVENT: usize = 0x8;
static WIN_D_DETECTOR: Mutex<WinDDetector> = Mutex::new(WinDDetector::new());
static WIN_SEARCH_DETECTOR: Mutex<WinSearchDetector> = Mutex::new(WinSearchDetector::new());
static WIN_TAB_DETECTOR: Mutex<WinTabDetector> = Mutex::new(WinTabDetector::new());
static WIN_TAB_KEY_TRACKER: Mutex<WinTabKeyTracker> = Mutex::new(WinTabKeyTracker::new());
static ALT_TAB_KEY_TRACKER: Mutex<AltTabKeyTracker> = Mutex::new(AltTabKeyTracker::new());
static DOUBLE_ALT_DETECTOR: Mutex<DoubleAltDetector> = Mutex::new(DoubleAltDetector::new());
static PRIMARY_HK_DETECTOR: Mutex<RawHotkeyDetector> = Mutex::new(RawHotkeyDetector::default_alt_q());
static VOICE_HK_DETECTOR: Mutex<RawHotkeyDetector> = Mutex::new(RawHotkeyDetector::default_alt_v());
static SCREENSHOT_HK_DETECTOR: Mutex<RawHotkeyDetector> = Mutex::new(RawHotkeyDetector::default_alt_a());
static SYSMON_HK_DETECTOR: Mutex<RawHotkeyDetector> = Mutex::new(RawHotkeyDetector::default_alt_g());
static FILEHUB_HK_DETECTOR: Mutex<RawHotkeyDetector> = Mutex::new(RawHotkeyDetector::default_alt_e());
static SNAP_HK_DETECTOR: Mutex<RawHotkeyDetector> = Mutex::new(RawHotkeyDetector::default_alt_w());
static CLIPBOARD_HK_DETECTOR: Mutex<RawHotkeyDetector> = Mutex::new(RawHotkeyDetector::default_alt_v());
static START_INSTANT: OnceLock<Instant> = OnceLock::new();

const VK_TAB_U16: u16 = 0x09;
const VK_F10_U16: u16 = 0x79;
const VK_F12_U16: u16 = 0x7B;
const VK_ESCAPE_U16: u16 = 0x1B;
const VK_LWIN_U16: u16 = 0x5B;
const VK_RWIN_U16: u16 = 0x5C;
const VK_A_U16: u16 = 0x41;
const VK_D_U16: u16 = 0x44;
const VK_E_U16: u16 = 0x45;
const VK_G_U16: u16 = 0x47;
const VK_Q_U16: u16 = 0x51;
const VK_V_U16: u16 = 0x56;
const VK_W_U16: u16 = 0x57;
const VK_MENU_U16: u16 = 0x12;
const VK_LMENU_U16: u16 = 0xA4;
const VK_RMENU_U16: u16 = 0xA5;
const VK_CONTROL_U16: u16 = 0x11;
const VK_LCONTROL_U16: u16 = 0xA2;
const VK_RCONTROL_U16: u16 = 0xA3;
const VK_SHIFT_U16: u16 = 0x10;
const VK_LSHIFT_U16: u16 = 0xA0;
const VK_RSHIFT_U16: u16 = 0xA1;

fn monotonic_ms() -> u64 {
    START_INSTANT.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Hook-free Raw Input (`WM_INPUT`) detector for `Win + Tab` to replace ugly Windows 11 Task View
/// with ImmersiveDeck Mission Control (100% Riot Vanguard safe, never affects `Alt + Tab`).
#[derive(Debug, Clone, Copy)]
pub struct WinTabDetector {
    win_down: bool,
    fired: bool,
}

impl WinTabDetector {
    pub const fn new() -> Self {
        Self {
            win_down: false,
            fired: false,
        }
    }

    pub fn on_key(&mut self, vkey: u16, is_break: bool) -> bool {
        self.on_key_with_injected(vkey, is_break, false)
    }

    pub fn on_key_with_injected(&mut self, vkey: u16, is_break: bool, is_injected: bool) -> bool {
        if matches!(vkey, VK_LWIN_U16 | VK_RWIN_U16) {
            if !is_injected {
                self.win_down = !is_break;
                if is_break {
                    self.fired = false;
                }
            }
            false
        } else if vkey == VK_TAB_U16 && !is_injected {
            if is_break {
                self.fired = false;
                false
            } else if self.win_down && !self.fired {
                self.fired = true;
                true
            } else {
                false
            }
        } else {
            false
        }
    }
}

/// Tracks physical multi-key hold/release state for `Win + Tab` (and `Win + Shift + Tab`)
/// across both native Windows and PowerToys Keyboard Manager (`Win + Tab -> Ctrl + Alt + F12`), ensuring:
/// - Releasing `Tab` while `Win` is still held only cycles selection and keeps Mission Control open.
/// - Holding `Tab` continuously exposes `tab_held() == true` for smooth fast-repeat cycling.
/// - Adding `Shift` (`Win + Shift + Tab`) reverses direction and waits until ALL chord keys (`Win`, `Tab`, and `Shift`) are released before confirming!
#[derive(Debug, Clone, Copy, Default)]
pub struct WinTabKeyTracker {
    pub win_phys_down: bool,
    pub tab_phys_down: bool,
    pub remap_f12_down: bool,
    pub shift_phys_down: bool,
    pub shift_used_in_chord: bool,
}

impl WinTabKeyTracker {
    pub const fn new() -> Self {
        Self {
            win_phys_down: false,
            tab_phys_down: false,
            remap_f12_down: false,
            shift_phys_down: false,
            shift_used_in_chord: false,
        }
    }

    pub fn tab_held(&self) -> bool {
        self.tab_phys_down || self.remap_f12_down
    }

    pub fn any_held(&self) -> bool {
        self.win_phys_down
            || self.tab_phys_down
            || self.remap_f12_down
            || (self.shift_used_in_chord && self.shift_phys_down)
    }

    pub fn sync_os_shift(&mut self, os_shift_down: bool) {
        if !os_shift_down {
            self.shift_phys_down = false;
            if !self.any_held() {
                self.shift_used_in_chord = false;
            }
        }
    }

    pub fn on_raw_key(
        &mut self,
        vkey: u16,
        is_break: bool,
        is_injected: bool,
        logical_win_down: bool,
    ) -> bool {
        let was_held = self.any_held();
        if matches!(vkey, VK_LWIN_U16 | VK_RWIN_U16) && !is_injected {
            self.win_phys_down = !is_break;
            if !is_break && self.shift_phys_down && (self.tab_phys_down || self.remap_f12_down) {
                self.shift_used_in_chord = true;
            }
        } else if vkey == VK_TAB_U16 && !is_injected {
            if !is_break {
                self.tab_phys_down = true;
                if self.shift_phys_down && self.win_phys_down {
                    self.shift_used_in_chord = true;
                }
            } else {
                let was_unswallowed_tab = self.tab_phys_down;
                self.tab_phys_down = false;
                self.remap_f12_down = false;
                if !was_unswallowed_tab && !logical_win_down {
                    // Physical Tab DOWN was swallowed by PowerToys while Win was held,
                    // and physical Tab UP passed un-swallowed — proving physical Win was
                    // already released before Tab while Tab was held.
                    self.win_phys_down = false;
                }
            }
        } else if vkey == VK_F12_U16 && is_injected {
            self.remap_f12_down = !is_break;
            if !is_break && self.shift_phys_down {
                self.shift_used_in_chord = true;
            }
        } else if matches!(vkey, VK_SHIFT_U16 | VK_LSHIFT_U16 | VK_RSHIFT_U16) && !is_injected {
            self.shift_phys_down = !is_break;
            if !is_break && (self.win_phys_down || self.tab_phys_down || self.remap_f12_down) {
                self.shift_used_in_chord = true;
            }
        }
        let now_held = self.any_held();
        if !now_held {
            self.shift_used_in_chord = false;
        }
        was_held && is_break && !now_held
    }
}

/// Hook-free physical multi-key tracker for native `ImmersiveDeck` 3D `Alt + Tab` Side Switcher
/// (`Alt + Tab -> Ctrl + Alt + F10` optional remapping path, zero `WH_KEYBOARD_LL` in `ImmersiveDeck`).
#[derive(Debug, Clone, Copy, Default)]
pub struct AltTabKeyTracker {
    pub alt_phys_down: bool,
    pub tab_phys_down: bool,
    pub remap_f10_down: bool,
    pub shift_phys_down: bool,
    pub shift_used_in_chord: bool,
}

impl AltTabKeyTracker {
    pub const fn new() -> Self {
        Self {
            alt_phys_down: false,
            tab_phys_down: false,
            remap_f10_down: false,
            shift_phys_down: false,
            shift_used_in_chord: false,
        }
    }

    pub fn tab_held(&self) -> bool {
        self.tab_phys_down || self.remap_f10_down
    }

    pub fn any_held(&self) -> bool {
        self.alt_phys_down
            || self.tab_phys_down
            || self.remap_f10_down
            || (self.shift_used_in_chord && self.shift_phys_down)
    }

    pub fn sync_os_modifiers(&mut self, os_alt_down: bool, os_shift_down: bool) {
        if !os_shift_down {
            self.shift_phys_down = false;
        }
        if !os_alt_down && !self.remap_f10_down && !self.tab_phys_down {
            self.alt_phys_down = false;
        }
        if !self.any_held() {
            self.shift_used_in_chord = false;
        }
    }

    pub fn on_raw_key(
        &mut self,
        vkey: u16,
        is_break: bool,
        is_injected: bool,
        logical_alt_down: bool,
    ) -> bool {
        let was_held = self.any_held();
        if matches!(vkey, VK_MENU_U16 | VK_LMENU_U16 | VK_RMENU_U16) && !is_injected {
            self.alt_phys_down = !is_break;
        } else if vkey == VK_TAB_U16 && !is_injected {
            if !is_break {
                self.tab_phys_down = true;
                if self.shift_phys_down && self.alt_phys_down {
                    self.shift_used_in_chord = true;
                }
            } else {
                let was_unswallowed = self.tab_phys_down;
                self.tab_phys_down = false;
                self.remap_f10_down = false;
                if !was_unswallowed && !logical_alt_down {
                    self.alt_phys_down = false;
                }
            }
        } else if vkey == VK_F10_U16 && is_injected {
            self.remap_f10_down = !is_break;
            if !is_break && self.shift_phys_down {
                self.shift_used_in_chord = true;
            }
        } else if matches!(vkey, VK_SHIFT_U16 | VK_LSHIFT_U16 | VK_RSHIFT_U16) && !is_injected {
            self.shift_phys_down = !is_break;
            if !is_break && (self.alt_phys_down || self.tab_phys_down || self.remap_f10_down) {
                self.shift_used_in_chord = true;
            }
        }
        let now_held = self.any_held();
        if !now_held {
            self.shift_used_in_chord = false;
        }
        was_held && is_break && !now_held
    }
}

/// Hook-free Raw Input (`WM_INPUT`) detector for bare `Win` tap OR `Win + Q` to summon Main Deck Search.
/// Never false-triggers on `Win+D`, `Win+E`, `Win+L`, `Win+Tab`, `Win+Shift+S`, etc.!
#[derive(Debug, Clone, Copy)]
pub struct WinSearchDetector {
    win_down: bool,
    win_down_ms: u64,
    dirty: bool,
    fired_win_q: bool,
    last_other_down_ms: u64,
}

impl WinSearchDetector {
    pub const fn new() -> Self {
        Self {
            win_down: false,
            win_down_ms: 0,
            dirty: false,
            fired_win_q: false,
            last_other_down_ms: 0,
        }
    }

    pub fn on_key(&mut self, vkey: u16, is_break: bool, now_ms: u64) -> bool {
        self.on_key_with_injected(vkey, is_break, now_ms, false)
    }

    pub fn on_key_with_injected(
        &mut self,
        vkey: u16,
        is_break: bool,
        now_ms: u64,
        injected: bool,
    ) -> bool {
        // Ignore ONLY our own harmless 0xE8 Start-Menu mask key so bare-Win detection stays crisp.
        // Do NOT ignore 0xFF or injected Win/shortcut keys from PowerToys (e.g. Win+Tab -> Ctrl+Alt+F12)!
        if vkey == 0xE8 {
            return false;
        }
        if injected {
            // Any synthetic key injected while Win is held (such as PowerToys releasing Win / sending 0xFF / Ctrl+Alt+F12)
            // marks this Win chord dirty so releasing physical Win NEVER false-triggers Spotlight Search!
            if self.win_down {
                self.dirty = true;
            }
            return false;
        }
        let is_win = matches!(vkey, VK_LWIN_U16 | VK_RWIN_U16);
        if is_win {
            if !is_break {
                if !self.win_down {
                    self.win_down = true;
                    self.win_down_ms = now_ms;
                    // If another key (e.g. 'D' in fast Win+D rollover) was just pressed <= 180ms ago, mark dirty!
                    self.dirty = self.last_other_down_ms > 0
                        && now_ms.saturating_sub(self.last_other_down_ms) <= 180;
                    self.fired_win_q = false;
                }
                false
            } else {
                let was_clean = self.win_down && !self.dirty && !self.fired_win_q;
                let held_ms = now_ms.saturating_sub(self.win_down_ms);
                self.win_down = false;
                self.dirty = false;
                self.fired_win_q = false;
                was_clean && held_ms <= 380
            }
        } else if self.win_down {
            if vkey == VK_Q_U16 && !is_break && !self.dirty && !self.fired_win_q {
                self.dirty = true;
                self.fired_win_q = true;
                return true;
            }
            // BOTH key-down AND key-up of any other key while Win is held (e.g. D UP from fast D->Win->D-up->Win-up rollover)
            // immediately mark this Win chord dirty so releasing Win NEVER false-fires Spotlight Search!
            self.dirty = true;
            if !is_break {
                self.last_other_down_ms = now_ms.max(1);
            }
            false
        } else {
            if !is_break {
                self.last_other_down_ms = now_ms.max(1);
            }
            false
        }
    }
}

/// Pure keyboard-state machine for hook-free Raw Input (`WM_INPUT`) Double-Tap Alt detection.
/// Never false-triggers on Alt+Tab, Alt+Q, Alt+D, Alt+F4, etc.
#[derive(Debug, Clone, Copy)]
pub struct DoubleAltDetector {
    alt_down: bool,
    dirty_during_alt: bool,
    last_clean_release_ms: u64,
}

impl DoubleAltDetector {
    pub const fn new() -> Self {
        Self {
            alt_down: false,
            dirty_during_alt: false,
            last_clean_release_ms: 0,
        }
    }

    pub fn mark_external_chord_dirty(&mut self) {
        if self.alt_down {
            self.dirty_during_alt = true;
        }
        self.last_clean_release_ms = 0;
    }

    pub fn on_key(&mut self, vkey: u16, is_break: bool, now_ms: u64) -> bool {
        let is_alt = matches!(vkey, VK_MENU_U16 | VK_LMENU_U16 | VK_RMENU_U16);
        if is_alt {
            if !is_break {
                if !self.alt_down {
                    self.alt_down = true;
                    self.dirty_during_alt = false;
                }
                false
            } else {
                let was_down = self.alt_down;
                let was_clean = was_down && !self.dirty_during_alt;
                self.alt_down = false;
                self.dirty_during_alt = false;
                if was_clean {
                    if self.last_clean_release_ms > 0
                        && now_ms.saturating_sub(self.last_clean_release_ms) <= 380
                    {
                        self.last_clean_release_ms = 0;
                        return true;
                    }
                    self.last_clean_release_ms = now_ms.max(1);
                } else {
                    self.last_clean_release_ms = 0;
                }
                false
            }
        } else {
            if !is_break {
                if self.alt_down {
                    self.dirty_during_alt = true;
                }
                self.last_clean_release_ms = 0;
            }
            false
        }
    }
}

/// Pure keyboard-state machine for hook-free Raw Input (`WM_INPUT`) primary hotkey fallback (e.g. `Alt+Q`).
/// Guarantees wake works even when ImmersiveDeck is hidden/minimized or another app stole `RegisterHotKey`.
#[derive(Debug, Clone, Copy)]
pub struct RawHotkeyDetector {
    need_alt: bool,
    need_ctrl: bool,
    need_shift: bool,
    need_win: bool,
    target_vk: u16,
    alt_down: bool,
    ctrl_down: bool,
    shift_down: bool,
    win_down: bool,
    key_held: bool,
}

impl RawHotkeyDetector {
    pub const fn default_alt_q() -> Self {
        Self {
            need_alt: true,
            need_ctrl: false,
            need_shift: false,
            need_win: false,
            target_vk: VK_Q_U16,
            alt_down: false,
            ctrl_down: false,
            shift_down: false,
            win_down: false,
            key_held: false,
        }
    }

    pub const fn default_alt_v() -> Self {
        Self {
            need_alt: true,
            need_ctrl: false,
            need_shift: false,
            need_win: false,
            target_vk: VK_V_U16,
            alt_down: false,
            ctrl_down: false,
            shift_down: false,
            win_down: false,
            key_held: false,
        }
    }

    pub const fn default_alt_a() -> Self {
        Self {
            need_alt: true,
            need_ctrl: false,
            need_shift: false,
            need_win: false,
            target_vk: VK_A_U16,
            alt_down: false,
            ctrl_down: false,
            shift_down: false,
            win_down: false,
            key_held: false,
        }
    }

    pub const fn default_alt_g() -> Self {
        Self {
            need_alt: true,
            need_ctrl: false,
            need_shift: false,
            need_win: false,
            target_vk: VK_G_U16,
            alt_down: false,
            ctrl_down: false,
            shift_down: false,
            win_down: false,
            key_held: false,
        }
    }

    pub const fn default_alt_e() -> Self {
        Self {
            need_alt: true,
            need_ctrl: false,
            need_shift: false,
            need_win: false,
            target_vk: VK_E_U16,
            alt_down: false,
            ctrl_down: false,
            shift_down: false,
            win_down: false,
            key_held: false,
        }
    }

    pub const fn default_alt_w() -> Self {
        Self {
            need_alt: true,
            need_ctrl: false,
            need_shift: false,
            need_win: false,
            target_vk: VK_W_U16,
            alt_down: false,
            ctrl_down: false,
            shift_down: false,
            win_down: false,
            key_held: false,
        }
    }

    pub fn configure(&mut self, spec: &str) {
        if let Ok(parsed) = validate_hotkey(spec) {
            if let Some(vk) = hotkey_name_to_vk(&parsed.key) {
                self.need_alt = parsed.alt;
                self.need_ctrl = parsed.ctrl;
                self.need_shift = parsed.shift;
                self.need_win = parsed.super_key;
                self.target_vk = vk;
                self.key_held = false;
            }
        }
    }

    pub fn on_key(&mut self, vkey: u16, is_break: bool) -> bool {
        self.on_key_verified(
            vkey,
            is_break,
            false,
            self.alt_down,
            self.ctrl_down,
            self.shift_down,
            self.win_down,
        )
    }

    /// OS-verified Raw Input handler: ignores synthetic/injected keys and self-heals
    /// any modifier bit whose live `GetAsyncKeyState` is no longer held (e.g. if an elevated
    /// window, lock screen, or PowerToys remap swallowed a physical key-up event).
    pub fn on_key_verified(
        &mut self,
        vkey: u16,
        is_break: bool,
        is_injected: bool,
        os_alt: bool,
        os_ctrl: bool,
        os_shift: bool,
        os_win: bool,
    ) -> bool {
        if is_injected {
            return false;
        }
        match vkey {
            VK_MENU_U16 | VK_LMENU_U16 | VK_RMENU_U16 => {
                self.alt_down = !is_break;
                if is_break {
                    self.key_held = false;
                }
                false
            }
            VK_CONTROL_U16 | VK_LCONTROL_U16 | VK_RCONTROL_U16 => {
                self.ctrl_down = !is_break;
                if is_break {
                    self.key_held = false;
                }
                false
            }
            VK_SHIFT_U16 | VK_LSHIFT_U16 | VK_RSHIFT_U16 => {
                self.shift_down = !is_break;
                if is_break {
                    self.key_held = false;
                }
                false
            }
            VK_LWIN_U16 | VK_RWIN_U16 => {
                self.win_down = !is_break;
                if is_break {
                    self.key_held = false;
                }
                false
            }
            k if k == self.target_vk => {
                if !os_alt {
                    self.alt_down = false;
                }
                if !os_ctrl {
                    self.ctrl_down = false;
                }
                if !os_shift {
                    self.shift_down = false;
                }
                if !os_win {
                    self.win_down = false;
                }
                if is_break {
                    self.key_held = false;
                    false
                } else if !self.key_held
                    && self.alt_down == self.need_alt
                    && self.ctrl_down == self.need_ctrl
                    && self.shift_down == self.need_shift
                    && self.win_down == self.need_win
                {
                    self.key_held = true;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
}

fn hotkey_name_to_vk(key: &str) -> Option<u16> {
    if key.len() == 1 {
        let b = key.as_bytes()[0];
        if b.is_ascii_uppercase() || b.is_ascii_digit() {
            return Some(b as u16);
        }
        if b == b'`' {
            return Some(0xC0);
        }
    }
    match key {
        "Space" => Some(0x20),
        "Backspace" => Some(0x08),
        "Pause" => Some(0x13),
        "Insert" => Some(0x2D),
        "Home" => Some(0x24),
        "F1" => Some(0x70),
        "F2" => Some(0x71),
        "F3" => Some(0x72),
        "F4" => Some(0x73),
        "F5" => Some(0x74),
        "F6" => Some(0x75),
        "F7" => Some(0x76),
        "F8" => Some(0x77),
        "F9" => Some(0x78),
        "F10" => Some(0x79),
        "F11" => Some(0x7A),
        "F12" => Some(0x7B),
        _ => None,
    }
}

pub fn set_primary_raw_hotkey_callback<F>(spec: &str, on_trigger: F)
where
    F: Fn() + Send + Sync + 'static,
{
    if let Ok(mut d) = PRIMARY_HK_DETECTOR.lock() {
        d.configure(spec);
    }
    let _ = PRIMARY_HK_CALLBACK.set(Box::new(on_trigger));
}

pub fn update_primary_raw_hotkey(spec: &str) {
    if let Ok(mut d) = PRIMARY_HK_DETECTOR.lock() {
        d.configure(spec);
    }
}

pub fn set_voice_raw_hotkey_callback<F>(spec: &str, on_trigger: F)
where
    F: Fn() + Send + Sync + 'static,
{
    if let Ok(mut d) = VOICE_HK_DETECTOR.lock() {
        d.configure(spec);
    }
    let _ = VOICE_HK_CALLBACK.set(Box::new(on_trigger));
}

pub fn set_screenshot_raw_hotkey_callback<F>(spec: &str, on_trigger: F)
where
    F: Fn() + Send + Sync + 'static,
{
    if let Ok(mut d) = SCREENSHOT_HK_DETECTOR.lock() {
        d.configure(spec);
    }
    let _ = SCREENSHOT_HK_CALLBACK.set(Box::new(on_trigger));
}

pub fn set_sysmon_raw_hotkey_callback<F>(spec: &str, on_trigger: F)
where
    F: Fn() + Send + Sync + 'static,
{
    if let Ok(mut d) = SYSMON_HK_DETECTOR.lock() {
        d.configure(spec);
    }
    let _ = SYSMON_HK_CALLBACK.set(Box::new(on_trigger));
}

pub fn set_filehub_raw_hotkey_callback<F>(spec: &str, on_trigger: F)
where
    F: Fn() + Send + Sync + 'static,
{
    if let Ok(mut d) = FILEHUB_HK_DETECTOR.lock() {
        d.configure(spec);
    }
    let _ = FILEHUB_HK_CALLBACK.set(Box::new(on_trigger));
}

pub fn set_snap_raw_hotkey_callback<F>(spec: &str, on_trigger: F)
where
    F: Fn() + Send + Sync + 'static,
{
    if let Ok(mut d) = SNAP_HK_DETECTOR.lock() {
        d.configure(spec);
    }
    let _ = SNAP_HK_CALLBACK.set(Box::new(on_trigger));
}

pub fn set_clipboard_raw_hotkey_callback<F>(spec: &str, on_trigger: F)
where
    F: Fn() + Send + Sync + 'static,
{
    if let Ok(mut d) = CLIPBOARD_HK_DETECTOR.lock() {
        d.configure(spec);
    }
    let _ = CLIPBOARD_HK_CALLBACK.set(Box::new(on_trigger));
}

/// Pure keyboard-state machine for hook-free Raw Input (`WM_INPUT`) Win+D detection.
#[derive(Debug, Clone, Copy)]
pub struct WinDDetector {
    lwin: bool,
    rwin: bool,
    d_held: bool,
}

impl WinDDetector {
    pub const fn new() -> Self {
        Self {
            lwin: false,
            rwin: false,
            d_held: false,
        }
    }

    /// Feeds one Raw Input key event (`vkey`, `is_break` = keyup). Returns `true` exactly once on Win+D press.
    pub fn on_key(&mut self, vkey: u16, is_break: bool) -> bool {
        self.on_key_verified(vkey, is_break, false, self.lwin, self.rwin)
    }

    /// OS-verified Raw Input handler for `Win + D`:
    /// - Ignores synthetic/injected events (e.g. PowerToys remaps) so `lwin`/`rwin` never corrupt.
    /// - Cross-checks live `GetAsyncKeyState(VK_LWIN/VK_RWIN)` before firing on `D`, automatically
    ///   self-healing stuck `lwin`/`rwin` flags if an elevated window or lock screen dropped a keyup!
    pub fn on_key_verified(
        &mut self,
        vkey: u16,
        is_break: bool,
        is_injected: bool,
        os_lwin: bool,
        os_rwin: bool,
    ) -> bool {
        if is_injected {
            // Remote desktop clients (ToDesk / RDP / RustDesk) deliver Win+D via SendInput (`hDevice == 0`),
            // where OS GetAsyncKeyState(VK_LWIN/VK_RWIN) is genuinely held down while VK_D arrives.
            if vkey == VK_D_U16 {
                if is_break {
                    self.d_held = false;
                    return false;
                }
                if (os_lwin || os_rwin) && !self.d_held {
                    self.d_held = true;
                    return true;
                }
            }
            return false;
        }
        match vkey {
            VK_LWIN_U16 => {
                self.lwin = !is_break;
                if is_break {
                    self.d_held = false;
                }
                false
            }
            VK_RWIN_U16 => {
                self.rwin = !is_break;
                if is_break {
                    self.d_held = false;
                }
                false
            }
            VK_D_U16 => {
                if !os_lwin {
                    self.lwin = false;
                }
                if !os_rwin {
                    self.rwin = false;
                }
                if is_break {
                    self.d_held = false;
                    false
                } else if (self.lwin || self.rwin) && (os_lwin || os_rwin) && !self.d_held {
                    self.d_held = true;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
}

pub fn set_pinned_to_bottom(hwnd: HWND, pinned: bool) {
    if pinned {
        // CRITICAL: Strip WS_EX_TOPMOST BEFORE enabling PINNED_TO_BOTTOM!
        // Otherwise `imdeck_wndproc` intercepts `WM_WINDOWPOSCHANGING` and rewrites
        // `HWND_NOTOPMOST` -> `HWND_BOTTOM`, leaving ImmersiveDeck glued at the bottom
        // of the TOPMOST band covering all restored normal apps!
        PINNED_TO_BOTTOM.store(false, Ordering::Relaxed);
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        PINNED_TO_BOTTOM.store(true, Ordering::Relaxed);
        send_to_desktop_bottom(hwnd);
    } else {
        PINNED_TO_BOTTOM.store(false, Ordering::Relaxed);
    }
}

/// Pure helper for `WM_WINDOWPOSCHANGING`: decides whether `hwndInsertAfter` should be rewritten
/// to `HWND_BOTTOM` when `pinned_to_bottom` is enabled. Never intercepts `HWND_NOTOPMOST` so
/// stripping `WS_EX_TOPMOST` always succeeds cleanly!
#[inline]
pub fn should_force_bottom_zorder(pinned_to_bottom: bool, insert_after_raw: isize) -> bool {
    pinned_to_bottom && insert_after_raw != HWND_NOTOPMOST.0 as isize
}

pub fn set_desktop_backdrop_locked(locked: bool) {
    DESKTOP_BACKDROP_LOCKED.store(locked, Ordering::Relaxed);
}

pub fn is_pinned_to_bottom() -> bool {
    PINNED_TO_BOTTOM.load(Ordering::Relaxed)
}

unsafe extern "system" fn imdeck_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_SYSCOMMAND_MSG: u32 = 0x0112;
    if msg == WM_SYSCOMMAND_MSG
        && DESKTOP_BACKDROP_LOCKED.load(Ordering::Relaxed)
        && ((wparam.0 & 0xFFF0) == 0xF020)
    {
        // Never allow Windows Win+D or Explorer to minimize the living 4K desktop backdrop!
        return LRESULT(0);
    }
    if msg == WM_WINDOWPOSCHANGING {
        let wp = lparam.0 as *mut WINDOWPOS;
        if !wp.is_null() {
            if DESKTOP_BACKDROP_LOCKED.load(Ordering::Relaxed) {
                (*wp).flags.0 &= !0x0080; // clear SWP_HIDEWINDOW
            }
            if should_force_bottom_zorder(
                PINNED_TO_BOTTOM.load(Ordering::Relaxed),
                (*wp).hwndInsertAfter.0 as isize,
            ) {
                (*wp).hwndInsertAfter = HWND_BOTTOM;
                (*wp).flags &= !SWP_NOZORDER;
            }
        }
    } else if msg == WM_DISPLAYCHANGE_MSG {
        if let Some(cb) = DISPLAY_CHANGE_CALLBACK.get() {
            cb();
        }
    } else if msg == crate::alttab_bridge::WM_DECK_ALTTAB_BRIDGE {
        if let Ok(mut dbl) = DOUBLE_ALT_DETECTOR.lock() {
            dbl.mark_external_chord_dirty();
        }
        if let Some(act) = crate::alttab_bridge::BridgeAction::from_wparam(wparam.0) {
            if let Some(cb) = ALTTAB_BRIDGE_CALLBACK.get() {
                cb(act);
            }
        }
        return LRESULT(0);
    } else if msg == WM_WTSSESSION_CHANGE_MSG && wparam.0 == WTS_SESSION_UNLOCK_EVENT {
        if let Some(cb) = SESSION_UNLOCK_CALLBACK.get() {
            cb();
        }
    } else if msg == WM_INPUT {
        let mut size: u32 = 0;
        let hdr_size = std::mem::size_of::<RAWINPUTHEADER>() as u32;
        let hraw = HRAWINPUT(lparam.0 as *mut _);
        if GetRawInputData(hraw, RID_INPUT, None, &mut size, hdr_size) == 0 && size > 0 && size <= 1024 {
            let min_kb_bytes = std::mem::size_of::<RAWINPUTHEADER>() + std::mem::size_of::<RAWKEYBOARD>();
            // Allocate at least size_of::<RAWINPUT>() bytes (48B on x64) even though keyboard events are 40B
            // (24B header + 16B RAWKEYBOARD < 48B union with RAWMOUSE!) so reading *const RAWINPUT is always safe.
            let alloc_len = (size as usize).max(std::mem::size_of::<RAWINPUT>());
            let mut buf = vec![0u8; alloc_len];
            let got = GetRawInputData(
                hraw,
                RID_INPUT,
                Some(buf.as_mut_ptr() as *mut _),
                &mut size,
                hdr_size,
            );
            if got != u32::MAX && (got as usize) >= min_kb_bytes {
                let raw = &*(buf.as_ptr() as *const RAWINPUT);
                if raw.header.dwType == RIM_TYPEKEYBOARD.0 {
                    let kb = raw.data.keyboard;
                    let is_break = (kb.Flags as u32 & RI_KEY_BREAK) != 0;
                    let is_injected = raw.header.hDevice.0.is_null();
                    if kb.VKey == VK_ESCAPE_U16
                        && !is_break
                        && !is_injected
                        && RAW_ESCAPE_ENABLED.load(Ordering::Relaxed)
                    {
                        if let Some(cb) = RAW_ESCAPE_CALLBACK.get() {
                            cb();
                        }
                    }
                    let now_ms = monotonic_ms();
                    if !is_break && !matches!(kb.VKey, VK_LWIN_U16 | VK_RWIN_U16 | VK_Q_U16 | 0xE8) {
                        LAST_NON_WIN_KEY_MS.store(now_ms, Ordering::Relaxed);
                    }
                    let os_lwin = (GetAsyncKeyState(VK_LWIN_U16 as i32) as u16 & 0x8000) != 0;
                    let os_rwin = (GetAsyncKeyState(VK_RWIN_U16 as i32) as u16 & 0x8000) != 0;
                    let os_win = os_lwin || os_rwin;
                    let os_alt = ((GetAsyncKeyState(VK_MENU_U16 as i32) as u16 & 0x8000) != 0)
                        || ((GetAsyncKeyState(VK_LMENU_U16 as i32) as u16 & 0x8000) != 0)
                        || ((GetAsyncKeyState(VK_RMENU_U16 as i32) as u16 & 0x8000) != 0);
                    let os_ctrl = ((GetAsyncKeyState(VK_CONTROL_U16 as i32) as u16 & 0x8000) != 0)
                        || ((GetAsyncKeyState(VK_LCONTROL_U16 as i32) as u16 & 0x8000) != 0)
                        || ((GetAsyncKeyState(VK_RCONTROL_U16 as i32) as u16 & 0x8000) != 0);
                    let os_shift = ((GetAsyncKeyState(VK_SHIFT_U16 as i32) as u16 & 0x8000) != 0)
                        || ((GetAsyncKeyState(VK_LSHIFT_U16 as i32) as u16 & 0x8000) != 0)
                        || ((GetAsyncKeyState(VK_RSHIFT_U16 as i32) as u16 & 0x8000) != 0);

                    let win_d = WIN_D_DETECTOR
                        .lock()
                        .map(|mut d| d.on_key_verified(kb.VKey, is_break, is_injected, os_lwin, os_rwin))
                        .unwrap_or(false);
                    if win_d {
                        suppress_win_search_ms(950);
                        if let Some(cb) = WIN_D_CALLBACK.get() {
                            cb();
                        }
                    }
                    let dbl_alt = DOUBLE_ALT_DETECTOR
                        .lock()
                        .map(|mut d| d.on_key(kb.VKey, is_break, monotonic_ms()))
                        .unwrap_or(false);
                    if dbl_alt {
                        if let Some(cb) = DOUBLE_ALT_CALLBACK.get() {
                            cb();
                        }
                    }
                    let primary_hk = PRIMARY_HK_DETECTOR
                        .lock()
                        .map(|mut d| d.on_key_verified(kb.VKey, is_break, is_injected, os_alt, os_ctrl, os_shift, os_win))
                        .unwrap_or(false);
                    if primary_hk {
                        if let Some(cb) = PRIMARY_HK_CALLBACK.get() {
                            cb();
                        }
                    }
                    let voice_hk = VOICE_HK_DETECTOR
                        .lock()
                        .map(|mut d| d.on_key_verified(kb.VKey, is_break, is_injected, os_alt, os_ctrl, os_shift, os_win))
                        .unwrap_or(false);
                    if voice_hk {
                        if let Some(cb) = VOICE_HK_CALLBACK.get() {
                            cb();
                        }
                    }
                    let screenshot_hk = SCREENSHOT_HK_DETECTOR
                        .lock()
                        .map(|mut d| d.on_key_verified(kb.VKey, is_break, is_injected, os_alt, os_ctrl, os_shift, os_win))
                        .unwrap_or(false);
                    if screenshot_hk {
                        if let Some(cb) = SCREENSHOT_HK_CALLBACK.get() {
                            cb();
                        }
                    }
                    let sysmon_hk = SYSMON_HK_DETECTOR
                        .lock()
                        .map(|mut d| d.on_key_verified(kb.VKey, is_break, is_injected, os_alt, os_ctrl, os_shift, os_win))
                        .unwrap_or(false);
                    if sysmon_hk {
                        if let Some(cb) = SYSMON_HK_CALLBACK.get() {
                            cb();
                        }
                    }
                    let filehub_hk = FILEHUB_HK_DETECTOR
                        .lock()
                        .map(|mut d| d.on_key_verified(kb.VKey, is_break, is_injected, os_alt, os_ctrl, os_shift, os_win))
                        .unwrap_or(false);
                    if filehub_hk {
                        if let Some(cb) = FILEHUB_HK_CALLBACK.get() {
                            cb();
                        }
                    }
                    let snap_hk = SNAP_HK_DETECTOR
                        .lock()
                        .map(|mut d| d.on_key_verified(kb.VKey, is_break, is_injected, os_alt, os_ctrl, os_shift, os_win))
                        .unwrap_or(false);
                    if snap_hk {
                        if let Some(cb) = SNAP_HK_CALLBACK.get() {
                            cb();
                        }
                    }
                    let cb_hk = CLIPBOARD_HK_DETECTOR
                        .lock()
                        .map(|mut d| d.on_key_verified(kb.VKey, is_break, is_injected, os_alt, os_ctrl, os_shift, os_win))
                        .unwrap_or(false);
                    if cb_hk {
                        if let Some(cb) = CLIPBOARD_HK_CALLBACK.get() {
                            cb();
                        }
                    }
                    if matches!(kb.VKey, VK_LWIN_U16 | VK_RWIN_U16) && !is_injected {
                        RAW_WIN_PHYSICALLY_DOWN.store(!is_break, Ordering::Relaxed);
                    }
                    // Hook-free Windows Start Menu suppression (unassigned 0xE8 mask proven on Win11):
                    // Injecting unassigned virtual key 0xE8 on Win DOWN tells win32k "not a bare Win tap"
                    // so Windows Start Menu NEVER opens, while Win+D / Win+E / Win+I / Win+Shift+S all work 100%!
                    if matches!(kb.VKey, VK_LWIN_U16 | VK_RWIN_U16)
                        && !is_break
                        && !is_injected
                        && WIN_SEARCH_ENABLED.load(Ordering::Relaxed)
                        && !is_fullscreen_game_active()
                    {
                        keybd_event(0xE8, 0, KEYBD_EVENT_FLAGS(0), 0);
                        keybd_event(0xE8, 0, KEYEVENTF_KEYUP, 0);
                    }
                    let logical_win_down = os_win;
                    let both_win_tab_released = WIN_TAB_KEY_TRACKER
                        .lock()
                        .map(|mut t| {
                            if !matches!(kb.VKey, VK_SHIFT_U16 | VK_LSHIFT_U16 | VK_RSHIFT_U16) {
                                t.sync_os_shift(os_shift);
                            }
                            t.on_raw_key(kb.VKey, is_break, is_injected, logical_win_down)
                        })
                        .unwrap_or(false);
                    if both_win_tab_released {
                        RAW_WIN_PHYSICALLY_DOWN.store(false, Ordering::Relaxed);
                        if let Some(cb) = WIN_RELEASE_CALLBACK.get() {
                            cb();
                        }
                    }
                    let both_alt_tab_released = ALT_TAB_KEY_TRACKER
                        .lock()
                        .map(|mut t| {
                            if !matches!(kb.VKey, VK_SHIFT_U16 | VK_LSHIFT_U16 | VK_RSHIFT_U16) {
                                t.sync_os_modifiers(os_alt, os_shift);
                            }
                            t.on_raw_key(kb.VKey, is_break, is_injected, os_alt)
                        })
                        .unwrap_or(false);
                    if both_alt_tab_released {
                        if let Some(cb) = ALT_RELEASE_CALLBACK.get() {
                            cb();
                        }
                    }
                    let win_tab = WIN_TAB_DETECTOR
                        .lock()
                        .map(|mut d| d.on_key_with_injected(kb.VKey, is_break, is_injected))
                        .unwrap_or(false);
                    if win_tab {
                        suppress_win_search_ms(950);
                        if let Some(cb) = WIN_TAB_CALLBACK.get() {
                            cb();
                        }
                    }
                    let win_search = WIN_SEARCH_DETECTOR
                        .lock()
                        .map(|mut d| d.on_key_with_injected(kb.VKey, is_break, now_ms, is_injected))
                        .unwrap_or(false);
                    if win_search && now_ms >= WIN_SEARCH_SUPPRESS_UNTIL_MS.load(Ordering::Relaxed) {
                        if let Some(cb) = WIN_SEARCH_CALLBACK.get() {
                            cb();
                        }
                    }
                }
            }
        }
    }

    let orig = ORIG_WNDPROC.load(Ordering::Relaxed);
    if orig != 0 {
        let proc: WNDPROC = std::mem::transmute(orig);
        CallWindowProcW(proc, hwnd, msg, wparam, lparam)
    } else {
        LRESULT(0)
    }
}

pub fn set_win_search_callback<F>(on_win_search: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let _ = WIN_SEARCH_CALLBACK.set(Box::new(on_win_search));
}

pub fn set_win_search_enabled(enabled: bool) {
    WIN_SEARCH_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn suppress_win_search_ms(duration_ms: u64) {
    let until = monotonic_ms().saturating_add(duration_ms);
    WIN_SEARCH_SUPPRESS_UNTIL_MS.store(until, Ordering::Relaxed);
    if let Ok(mut d) = WIN_SEARCH_DETECTOR.lock() {
        if d.win_down {
            d.dirty = true;
        }
    }
}

pub fn is_win_search_suppressed() -> bool {
    monotonic_ms() < WIN_SEARCH_SUPPRESS_UNTIL_MS.load(Ordering::Relaxed)
}

pub fn raw_monotonic_ms() -> u64 {
    monotonic_ms()
}

pub fn last_non_win_key_ms() -> u64 {
    LAST_NON_WIN_KEY_MS.load(Ordering::Relaxed)
}

pub fn set_raw_escape_callback<F>(on_escape: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let _ = RAW_ESCAPE_CALLBACK.set(Box::new(on_escape));
}

pub fn set_raw_escape_enabled(enabled: bool) {
    RAW_ESCAPE_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn set_win_tab_callback<F>(on_win_tab: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let _ = WIN_TAB_CALLBACK.set(Box::new(on_win_tab));
}

pub fn is_raw_win_physically_down() -> bool {
    RAW_WIN_PHYSICALLY_DOWN.load(Ordering::Relaxed)
}

/// Returns `true` if ANY key participating in `Win + Tab` (or `Win + Shift + Tab`) is still held down.
/// Never clears `win_phys_down` merely because PowerToys injected logical `LWin UP` on `Tab DOWN`,
/// so releasing `Tab` while still holding `Win` keeps Mission Control Overview open for cycling!
pub fn is_win_tab_any_key_held() -> bool {
    let os_shift = is_shift_key_held();
    let tracker_held = WIN_TAB_KEY_TRACKER
        .lock()
        .map(|mut t| {
            t.sync_os_shift(os_shift);
            t.any_held()
        })
        .unwrap_or(false);
    if tracker_held {
        return true;
    }
    unsafe {
        let lwin = (GetAsyncKeyState(0x5B) as u16 & 0x8000) != 0;
        let rwin = (GetAsyncKeyState(0x5C) as u16 & 0x8000) != 0;
        let tab = (GetAsyncKeyState(0x09) as u16 & 0x8000) != 0;
        let f12 = (GetAsyncKeyState(0x7B) as u16 & 0x8000) != 0;
        lwin || rwin || tab || f12
    }
}

/// Returns `true` while the `Tab` key (or PowerToys' remapped `F12`) is continuously held down during `Win + Tab`,
/// powering smooth continuous hold-to-fast-cycle!
pub fn is_win_tab_tab_key_held() -> bool {
    let tracker_tab = WIN_TAB_KEY_TRACKER
        .lock()
        .map(|t| t.tab_held())
        .unwrap_or(false);
    if tracker_tab {
        return true;
    }
    unsafe {
        let tab = (GetAsyncKeyState(0x09) as u16 & 0x8000) != 0;
        let f12 = (GetAsyncKeyState(0x7B) as u16 & 0x8000) != 0;
        tab || f12
    }
}

pub fn is_shift_key_held() -> bool {
    unsafe {
        ((GetAsyncKeyState(VK_SHIFT_U16 as i32) as u16 & 0x8000) != 0)
            || ((GetAsyncKeyState(VK_LSHIFT_U16 as i32) as u16 & 0x8000) != 0)
            || ((GetAsyncKeyState(VK_RSHIFT_U16 as i32) as u16 & 0x8000) != 0)
    }
}

pub fn is_alt_tab_any_key_held() -> bool {
    let os_shift = is_shift_key_held();
    let os_alt = unsafe {
        ((GetAsyncKeyState(VK_MENU_U16 as i32) as u16 & 0x8000) != 0)
            || ((GetAsyncKeyState(VK_LMENU_U16 as i32) as u16 & 0x8000) != 0)
            || ((GetAsyncKeyState(VK_RMENU_U16 as i32) as u16 & 0x8000) != 0)
    };
    let tracker_held = ALT_TAB_KEY_TRACKER
        .lock()
        .map(|mut t| {
            t.sync_os_modifiers(os_alt, os_shift);
            t.any_held()
        })
        .unwrap_or(false);
    if tracker_held {
        return true;
    }
    unsafe {
        let tab = (GetAsyncKeyState(0x09) as u16 & 0x8000) != 0;
        let f10 = (GetAsyncKeyState(VK_F10_U16 as i32) as u16 & 0x8000) != 0;
        os_alt || tab || f10
    }
}

pub fn is_alt_tab_tab_key_held() -> bool {
    let tracker_tab = ALT_TAB_KEY_TRACKER
        .lock()
        .map(|t| t.tab_held())
        .unwrap_or(false);
    if tracker_tab {
        return true;
    }
    unsafe {
        let tab = (GetAsyncKeyState(0x09) as u16 & 0x8000) != 0;
        let f10 = (GetAsyncKeyState(VK_F10_U16 as i32) as u16 & 0x8000) != 0;
        tab || f10
    }
}

pub fn set_alt_release_callback<F>(on_alt_release: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let _ = ALT_RELEASE_CALLBACK.set(Box::new(on_alt_release));
}

pub fn set_alttab_bridge_callback<F>(on_bridge: F)
where
    F: Fn(crate::alttab_bridge::BridgeAction) + Send + Sync + 'static,
{
    let _ = ALTTAB_BRIDGE_CALLBACK.set(Box::new(on_bridge));
}

pub fn is_win_tab_chord_held() -> bool {
    is_win_tab_any_key_held()
}

pub fn set_win_release_callback<F>(on_win_release: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let _ = WIN_RELEASE_CALLBACK.set(Box::new(on_win_release));
}

pub fn set_display_change_callback<F>(on_display_change: F)
where
    F: Fn() + Send + Sync + 'static,
{
    let _ = DISPLAY_CHANGE_CALLBACK.set(Box::new(on_display_change));
}

/// Installs the desktop Z-order pin subclass (`WM_WINDOWPOSCHANGING`) and hook-free Raw Input
/// keyboard listener (`WM_INPUT`) for `Win + D` and `Double-Alt` detection.
pub fn install_desktop_subclass<F1, F2>(hwnd: HWND, on_win_d: F1, on_double_alt: F2)
where
    F1: Fn() + Send + Sync + 'static,
    F2: Fn() + Send + Sync + 'static,
{
    let _ = WIN_D_CALLBACK.set(Box::new(on_win_d));
    let _ = DOUBLE_ALT_CALLBACK.set(Box::new(on_double_alt));
    let _ = START_INSTANT.set(Instant::now());
    unsafe {
        if ORIG_WNDPROC.load(Ordering::Relaxed) == 0 {
            let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, imdeck_wndproc as *const () as isize);
            ORIG_WNDPROC.store(prev, Ordering::Relaxed);
        }
        let _ = windows::Win32::UI::WindowsAndMessaging::ChangeWindowMessageFilterEx(
            hwnd,
            crate::alttab_bridge::WM_DECK_ALTTAB_BRIDGE,
            windows::Win32::UI::WindowsAndMessaging::MSGFLT_ALLOW,
            None,
        );
        let rid = RAWINPUTDEVICE {
            usUsagePage: 0x01, // HID_USAGE_PAGE_GENERIC
            usUsage: 0x06,     // HID_USAGE_GENERIC_KEYBOARD
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        };
        let _ = RegisterRawInputDevices(&[rid], std::mem::size_of::<RAWINPUTDEVICE>() as u32);
        register_wts_session_notification(hwnd);
    }
}

pub fn set_session_unlock_callback<F: Fn() + Send + Sync + 'static>(cb: F) {
    let _ = SESSION_UNLOCK_CALLBACK.set(Box::new(cb));
}

fn register_wts_session_notification(hwnd: HWND) {
    use windows::core::{s, w};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    unsafe {
        if let Ok(hmod) = LoadLibraryW(w!("wtsapi32.dll")) {
            if let Some(proc_fn) = GetProcAddress(hmod, s!("WTSRegisterSessionNotification")) {
                type WtsRegisterFn = unsafe extern "system" fn(HWND, u32) -> BOOL;
                let register_fn: WtsRegisterFn = std::mem::transmute(proc_fn);
                let _ = register_fn(hwnd, 0); // NOTIFY_FOR_THIS_SESSION
            }
        }
    }
}

pub fn set_interstellar_lock_topmost(hwnd: HWND, locked: bool) {
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        if locked {
            PINNED_TO_BOTTOM.store(false, Ordering::Relaxed);
            if IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
            force_foreground(hwnd);
        } else {
            let _ = SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

static DARK_BG_BRUSH: OnceLock<isize> = OnceLock::new();

unsafe fn shared_dark_bg_brush() -> isize {
    *DARK_BG_BRUSH.get_or_init(|| {
        CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x000B0706)).0 as isize
    })
}

pub fn apply_appwindow_borderless_style(hwnd: HWND, in_alttab: bool) {
    unsafe {
        let dark_brush = shared_dark_bg_brush();
        if GetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND) != dark_brush as usize {
            SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, dark_brush);
        }

        let no_border: u32 = 0xFFFFFFFE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &no_border as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let no_round: u32 = DWMWCP_DONOTROUND.0 as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &no_round as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        let style = (WS_POPUP.0
            | WS_VISIBLE.0
            | WS_CLIPCHILDREN.0
            | WS_CLIPSIBLINGS.0
            | WS_MINIMIZEBOX.0
            | WS_SYSMENU.0) as i32;
        if GetWindowLongW(hwnd, GWL_STYLE) != style {
            let _ = SetWindowLongW(hwnd, GWL_STYLE, style);
        }

        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let base_ex = ex
            & !((WS_EX_APPWINDOW.0
                | WS_EX_TOOLWINDOW.0
                | WS_EX_WINDOWEDGE.0
                | WS_EX_CLIENTEDGE.0
                | WS_EX_DLGMODALFRAME.0) as i32);
        let next_ex = if in_alttab {
            base_ex | (WS_EX_APPWINDOW.0 as i32)
        } else {
            base_ex | (WS_EX_TOOLWINDOW.0 as i32)
        };
        if ex != next_ex {
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, next_ex);
        }
    }
}

pub fn refit_app_window_to_monitor_noactivate(hwnd: HWND) -> Option<(i32, i32)> {
    unsafe {
        if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        let (x, y, w, h) = cursor_monitor_rect();
        let _ = SetWindowPos(
            hwnd,
            HWND_TOP,
            x,
            y,
            w,
            h,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        let mut cr = windows::Win32::Foundation::RECT::default();
        if GetClientRect(hwnd, &mut cr).is_ok() && (cr.right - cr.left) > 0 && (cr.bottom - cr.top) > 0 {
            return Some((cr.right - cr.left, cr.bottom - cr.top));
        }
        Some((w, h))
    }
}

pub fn show_app_window_fullscreen(hwnd: HWND, in_alttab: bool) -> (i32, i32, i32, i32) {
    let (x, y, w, h) = cursor_monitor_rect();
    unsafe {
        apply_appwindow_borderless_style(hwnd, in_alttab);
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetWindowPos(
            hwnd,
            HWND_TOP,
            x,
            y,
            w,
            h,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        );
        force_foreground(hwnd);
        let mut cr = windows::Win32::Foundation::RECT::default();
        if GetClientRect(hwnd, &mut cr).is_ok() && (cr.right - cr.left) > 0 && (cr.bottom - cr.top) > 0 {
            return (x, y, cr.right - cr.left, cr.bottom - cr.top);
        }
    }
    (x, y, w, h)
}

pub fn set_window_alttab_visibility(hwnd: HWND, in_alttab: bool) {
    unsafe {
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let base_ex = ex & !((WS_EX_APPWINDOW.0 | WS_EX_TOOLWINDOW.0) as i32);
        let next_ex = if in_alttab {
            base_ex | (WS_EX_APPWINDOW.0 as i32)
        } else {
            base_ex | (WS_EX_TOOLWINDOW.0 as i32)
        };
        if next_ex != ex {
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, next_ex);
            let _ = SetWindowPos(
                hwnd,
                HWND::default(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        if !in_alttab && !IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        }
    }
}

pub fn minimize_window(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_MINIMIZE);
    }
}

pub fn restore_and_focus_window(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            SwitchToThisWindow(hwnd, true);
        }
        force_foreground(hwnd);
    }
}

/// Raises ImmersiveDeck cleanly above lingering non-topmost windows (such as elevated WeGame / G-Menu
/// that Explorer pops back out when ShowDesktop exits), then immediately restores NOTOPMOST so clicking
/// any app or opening Alt+Tab brings it right back on top without fighting!
pub fn raise_deck_above_lingering_windows(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    // If an elevated (`0x3000` High-integrity) window like WeGame blocked `ShowWindowAsync(SW_MINIMIZE)` via UIPI,
    // keep Main Deck in `HWND_TOPMOST` while raised on Home so Explorer's ShowDesktop exit can NEVER pop WeGame
    // in front of Main Deck! As soon as the user switches to any app (Dock / Win+Tab / Alt+Tab), `set_dynamic_topmost(false)`
    // + `set_pinned_to_bottom(true)` drops Main Deck right back to `HWND_BOTTOM`.
    let has_unminimized_elevated = count_open_normal_windows() > 0;
    unsafe {
        PINNED_TO_BOTTOM.store(false, Ordering::Relaxed);
        if IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
        let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
        if !has_unminimized_elevated {
            let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
        }
        force_foreground(hwnd);
    }
}

pub fn is_exact_window_foreground(hwnd: HWND) -> bool {
    unsafe { GetForegroundWindow() == hwnd }
}

pub fn is_window_or_owned_foreground(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        if fg == hwnd {
            return true;
        }
        GetAncestor(fg, GA_ROOTOWNER) == hwnd || IsChild(hwnd, fg).as_bool()
    }
}

pub fn is_window_alive(raw: isize) -> bool {
    if raw == 0 {
        return false;
    }
    unsafe {
        let h = HWND(raw as *mut _);
        IsWindow(h).as_bool() && IsWindowVisible(h).as_bool()
    }
}

/// Identifies the active foreground stage before transitioning to the desktop (either a built-in WebView2
/// browser window owned by ImmersiveDeck or an external Win32 application window).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageTarget {
    BuiltinBrowser(u64),
    ExternalWindow(isize),
}

/// Remembers the user's most recent active stage (built-in browser or external app) across `Win+D`
/// and `Alt+1/2/3` desktop transitions so pressing `Win+D` again (or re-pressing the active `Alt+1/2/3`)
/// toggles cleanly back into that previous stage.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StageMemory {
    pub last_target: Option<StageTarget>,
    pub last_desktop_id: Option<String>,
}

impl StageMemory {
    pub fn record(&mut self, target: StageTarget, desktop_id: &str) {
        self.last_target = Some(target);
        if !desktop_id.is_empty() {
            self.last_desktop_id = Some(desktop_id.to_string());
        }
    }

    pub fn prune_browser(&mut self, win_id: u64) {
        if self.last_target == Some(StageTarget::BuiltinBrowser(win_id)) {
            self.last_target = None;
        }
    }

    pub fn prune_external(&mut self, raw_hwnd: isize) {
        if self.last_target == Some(StageTarget::ExternalWindow(raw_hwnd)) {
            self.last_target = None;
        }
    }

    pub fn resolve_live_target<FB, FE>(
        &mut self,
        browser_exists: FB,
        external_alive: FE,
    ) -> Option<(StageTarget, Option<String>)>
    where
        FB: Fn(u64) -> bool,
        FE: Fn(isize) -> bool,
    {
        match self.last_target {
            Some(StageTarget::BuiltinBrowser(wid)) => {
                if browser_exists(wid) {
                    Some((StageTarget::BuiltinBrowser(wid), self.last_desktop_id.clone()))
                } else {
                    self.last_target = None;
                    None
                }
            }
            Some(StageTarget::ExternalWindow(h)) => {
                if external_alive(h) {
                    Some((StageTarget::ExternalWindow(h), self.last_desktop_id.clone()))
                } else {
                    self.last_target = None;
                    None
                }
            }
            None => None,
        }
    }
}

pub fn get_foreground_hwnd_raw() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

pub fn is_cursor_inside_window(hwnd: HWND) -> bool {
    unsafe {
        if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let mut pt = POINT::default();
        let mut wr = RECT::default();
        if GetCursorPos(&mut pt).is_ok() && GetWindowRect(hwnd, &mut wr).is_ok() {
            return pt.x >= wr.left - 8
                && pt.x <= wr.right + 8
                && pt.y >= wr.top - 8
                && pt.y <= wr.bottom + 8;
        }
        false
    }
}

pub fn is_ignored_shell_helper_stem(stem: &str) -> bool {
    matches!(
        stem.trim().to_ascii_lowercase().as_str(),
        "deck-alttab"
            | "deck_alttab"
            | "textinputhost"
            | "applicationframehost"
            | "shellexperiencehost"
            | "startmenuexperiencehost"
            | "searchhost"
    )
}

/// Immediately minimizes all currently open external windows that are NOT allowed by `active_mode`.
/// Returns how many windows were minimized.
pub fn minimize_disallowed_windows(active_mode: &str, profiles: &[ModeProfile]) -> usize {
    if active_mode == "all" {
        return 0;
    }
    struct Ctx<'a> {
        my_pid: u32,
        active_mode: &'a str,
        profiles: &'a [ModeProfile],
        minimized: usize,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
            return BOOL(1);
        }
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }
        if GetWindowTextLengthW(hwnd) <= 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.my_pid {
            return BOOL(1);
        }
        let mut cbuf = [0u16; 48];
        let cn = GetClassNameW(hwnd, &mut cbuf);
        if cn > 0 {
            let cls = String::from_utf16_lossy(&cbuf[..cn as usize]);
            if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                return BOOL(1);
            }
        }
        let proc_name = query_process_exe(pid)
            .as_deref()
            .and_then(|p| Path::new(p).file_stem().and_then(|s| s.to_str()))
            .unwrap_or("")
            .to_string();
        if proc_name.is_empty() || is_ignored_shell_helper_stem(&proc_name) || is_game_window_exempt_from_invasive_win32(&proc_name, "") {
            return BOOL(1);
        }
        if !is_allowed_in_mode(ctx.active_mode, ctx.profiles, &proc_name, false) {
            let _ = ShowWindowAsync(hwnd, SW_MINIMIZE);
            ctx.minimized += 1;
        }
        BOOL(1)
    }

    let mut ctx = Ctx {
        my_pid: unsafe { GetCurrentProcessId() },
        active_mode,
        profiles,
        minimized: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.minimized
}

/// Pure layout geometry calculator for VisionOS 12-zone visual window snapping.
pub fn compute_snap_rect(left: i32, top: i32, w: i32, h: i32, layout: &str) -> Option<(i32, i32, i32, i32)> {
    let hw = w / 2;
    let hh = h / 2;
    let t1 = w / 3;
    let w70 = (w * 70) / 100;
    match layout {
        "left" => Some((left, top, hw, h)),
        "right" => Some((left + hw, top, w - hw, h)),
        "left_70" => Some((left, top, w70, h)),
        "right_30" => Some((left + w70, top, w - w70, h)),
        "three_left" => Some((left, top, t1, h)),
        "three_mid" => Some((left + t1, top, t1, h)),
        "three_right" => Some((left + t1 * 2, top, w - t1 * 2, h)),
        "top_left" => Some((left, top, hw, hh)),
        "top_right" => Some((left + hw, top, w - hw, hh)),
        "bottom_left" => Some((left, top + hh, hw, h - hh)),
        "bottom_right" => Some((left + hw, top + hh, w - hw, h - hh)),
        "center_80" => {
            let cw = (w * 80) / 100;
            let ch = (h * 84) / 100;
            Some((left + (w - cw) / 2, top + (h - ch) / 2, cw, ch))
        }
        "pip_br" => {
            let pw = ((w * 32) / 100).max(420);
            let ph = ((h * 34) / 100).max(260);
            let pad = 20;
            Some((left + w - pw - pad, top + h - ph - pad, pw, ph))
        }
        _ => None,
    }
}

/// Smoothly snaps any native or built-in window to 13 rich layouts (halves, 7:3, thirds,
/// quadrants, center-80% focus, bottom-right PiP, or maximized) on its monitor.
pub fn is_left_mouse_button_down() -> bool {
    unsafe { (GetAsyncKeyState(0x01) as u16 & 0x8000) != 0 }
}

/// Zero-hook Windows 11 Top-Edge Drag-to-Snap state machine.
/// Triggers ONLY when a genuine external window is being dragged (position changes while size stays constant)
/// and the cursor reaches the top 10px edge of the monitor and holds there for >= 180ms.
#[derive(Debug, Default, Clone)]
pub struct TopEdgeDragState {
    pub tracking_hwnd: isize,
    pub start_rect: (i32, i32, i32, i32), // (left, top, width, height)
    pub confirmed_move: bool,
    pub top_edge_since_ms: Option<u64>,
    pub triggered_for_drag: bool,
}

impl TopEdgeDragState {
    pub fn reset(&mut self) {
        self.tracking_hwnd = 0;
        self.start_rect = (0, 0, 0, 0);
        self.confirmed_move = false;
        self.top_edge_since_ms = None;
        self.triggered_for_drag = false;
    }

    pub fn step(
        &mut self,
        lbutton_down: bool,
        fg_hwnd: isize,
        rect: (i32, i32, i32, i32),
        cursor_y: i32,
        mon_top: i32,
        now_ms: u64,
    ) -> Option<isize> {
        if !lbutton_down || fg_hwnd == 0 {
            self.reset();
            return None;
        }
        if self.tracking_hwnd != fg_hwnd {
            self.tracking_hwnd = fg_hwnd;
            self.start_rect = rect;
            self.confirmed_move = false;
            self.top_edge_since_ms = None;
            self.triggered_for_drag = false;
            return None;
        }
        if self.triggered_for_drag {
            return None;
        }
        let (sl, st, sw, sh) = self.start_rect;
        let (l, t, w, h) = rect;
        // True window move = position moved >= 16px while window dimensions didn't resize
        let moved = (l - sl).abs() >= 16 || (t - st).abs() >= 16;
        let same_size = (w - sw).abs() <= 4 && (h - sh).abs() <= 4;
        if moved && same_size {
            self.confirmed_move = true;
        }
        if !self.confirmed_move {
            self.top_edge_since_ms = None;
            return None;
        }
        if cursor_y <= mon_top + 10 {
            let since = *self.top_edge_since_ms.get_or_insert(now_ms);
            if now_ms.saturating_sub(since) >= 180 {
                self.triggered_for_drag = true;
                return Some(fg_hwnd);
            }
        } else {
            self.top_edge_since_ms = None;
        }
        None
    }
}

/// Polls one tick of zero-hook Top-Edge Drag-to-Snap detection (call ONLY from a background thread).
pub fn poll_top_edge_drag_snap(
    imdeck_hwnd: HWND,
    state: &mut TopEdgeDragState,
    now_ms: u64,
) -> Option<isize> {
    let down = is_left_mouse_button_down();
    if !down {
        state.reset();
        return None;
    }
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == imdeck_hwnd || !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            state.reset();
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() {
            state.reset();
            return None;
        }
        let mut rc = RECT::default();
        if GetWindowRect(fg, &mut rc).is_err() {
            return None;
        }
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return None;
        }
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return None;
        }
        let rect_tuple = (rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top);
        if let Some(target_hwnd) = state.step(true, fg.0 as isize, rect_tuple, pt.y, mi.rcMonitor.top, now_ms) {
            // Cleanly end the native OS drag loop so Windows Aero maximize doesn't fight our Snap HUD
            const WM_CANCELMODE_RAW: u32 = 0x001F;
            let _ = PostMessageW(fg, WM_CANCELMODE_RAW, WPARAM(0), LPARAM(0));
            return Some(target_hwnd);
        }
    }
    None
}

pub fn snap_window_layout(hwnd_raw: isize, layout: &str) {
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            let r = mi.rcWork;
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            if layout == "maximize" {
                let _ = ShowWindow(hwnd, SW_MAXIMIZE);
            } else if let Some((x, y, sw, sh)) = compute_snap_rect(r.left, r.top, w, h, layout) {
                let _ = SetWindowPos(hwnd, HWND_TOP, x, y, sw, sh, SWP_SHOWWINDOW);
            }
        }
        let _ = SetForegroundWindow(hwnd);
        let _ = BringWindowToTop(hwnd);
    }
}

#[link(name = "user32")]
extern "system" {
    fn PrintWindow(hwnd: HWND, hdc_blt: HDC, n_flags: u32) -> BOOL;
}

/// Captures a crisp downscaled live PNG snapshot of any visible top-level window (native or WebView2)
/// using `PrintWindow(PW_RENDERFULLCONTENT)`. Returns `Ok(true)` on fresh capture, `Ok(false)` if minimized.
pub fn capture_window_preview_png(hwnd_raw: isize, out_path: &Path) -> Result<bool, String> {
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return Ok(false);
        }
        let mut rc = RECT::default();
        if GetWindowRect(hwnd, &mut rc).is_err() {
            return Err("GetWindowRect failed".into());
        }
        let src_w = (rc.right - rc.left).max(0) as u32;
        let src_h = (rc.bottom - rc.top).max(0) as u32;
        if src_w < 32 || src_h < 32 || src_w > 8192 || src_h > 4608 {
            return Ok(false);
        }

        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err("GetDC failed".into());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        let hbm = CreateCompatibleBitmap(screen_dc, src_w as i32, src_h as i32);
        if mem_dc.is_invalid() || hbm.is_invalid() {
            if !hbm.is_invalid() {
                let _ = DeleteObject(hbm);
            }
            if !mem_dc.is_invalid() {
                let _ = DeleteDC(mem_dc);
            }
            let _ = ReleaseDC(None, screen_dc);
            return Err("CreateCompatibleBitmap failed".into());
        }

        let old_obj = SelectObject(mem_dc, hbm);
        // PW_RENDERFULLCONTENT (2) captures DWM/GPU-accelerated Chrome/Edge/WebView2/Electron windows cleanly!
        let ok = PrintWindow(hwnd, mem_dc, 2).as_bool() || PrintWindow(hwnd, mem_dc, 0).as_bool();
        let _ = SelectObject(mem_dc, old_obj);

        let mut bgra = vec![0u8; (src_w as usize) * (src_h as usize) * 4];
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: src_w as i32,
                biHeight: -(src_h as i32), // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = if ok {
            GetDIBits(
                mem_dc,
                hbm,
                0,
                src_h,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        let _ = DeleteObject(hbm);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);

        if lines <= 0 {
            return Ok(false);
        }

        // High-DPI Retina 960x540 downscale with true 2D Box-Area averaging (razor-sharp Chinese text!)
        let max_w = 960.0f32;
        let max_h = 540.0f32;
        let scale = (max_w / src_w as f32).min(max_h / src_h as f32).min(1.0);
        let dst_w = ((src_w as f32 * scale).round() as u32).max(16);
        let dst_h = ((src_h as f32 * scale).round() as u32).max(16);
        let mut rgba = vec![0u8; (dst_w as usize) * (dst_h as usize) * 4];

        let sw_usize = src_w as usize;
        let dw_usize = dst_w as usize;
        let inv_scale_x = src_w as f32 / dst_w as f32;
        let inv_scale_y = src_h as f32 / dst_h as f32;

        for dy in 0..dst_h {
            let sy0 = ((dy as f32) * inv_scale_y).floor() as usize;
            let sy1 = (((dy + 1) as f32) * inv_scale_y).ceil().min(src_h as f32) as usize;
            let sy1 = sy1.max(sy0 + 1).min(src_h as usize);
            let dy_row = (dy as usize) * dw_usize;
            for dx in 0..dst_w {
                let sx0 = ((dx as f32) * inv_scale_x).floor() as usize;
                let sx1 = (((dx + 1) as f32) * inv_scale_x).ceil().min(src_w as f32) as usize;
                let sx1 = sx1.max(sx0 + 1).min(sw_usize);

                let mut sum_r: u32 = 0;
                let mut sum_g: u32 = 0;
                let mut sum_b: u32 = 0;
                let mut cnt: u32 = 0;
                for sy in sy0..sy1 {
                    let row_off = sy * sw_usize;
                    for sx in sx0..sx1 {
                        let si = (row_off + sx) * 4;
                        sum_b += bgra[si] as u32;
                        sum_g += bgra[si + 1] as u32;
                        sum_r += bgra[si + 2] as u32;
                        cnt += 1;
                    }
                }
                let di = (dy_row + dx as usize) * 4;
                let denom = cnt.max(1);
                rgba[di] = (sum_r / denom) as u8;
                rgba[di + 1] = (sum_g / denom) as u8;
                rgba[di + 2] = (sum_b / denom) as u8;
                rgba[di + 3] = 255;
            }
        }

        if let Some(parent) = out_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp_path = out_path.with_extension("tmp.png");
        let file = std::fs::File::create(&tmp_path).map_err(|e| e.to_string())?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), dst_w, dst_h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
        drop(writer);
        let _ = std::fs::rename(&tmp_path, out_path);
        Ok(true)
    }
}

/// Sends a standard Windows hardware media key (works natively with QQMusic, NetEase, Spotify, Edge, etc.).
pub fn send_media_key(action: &str) -> Result<&'static str, String> {
    let vk = match action.trim().to_ascii_lowercase().as_str() {
        "play_pause" | "toggle" | "pause" | "play" => (VK_MEDIA_PLAY_PAUSE.0 as u8, "已切换播放/暂停"),
        "next" => (VK_MEDIA_NEXT_TRACK.0 as u8, "已切换下一首"),
        "prev" | "previous" => (VK_MEDIA_PREV_TRACK.0 as u8, "已切换上一首"),
        "mute" => (VK_VOLUME_MUTE.0 as u8, "已切换静音"),
        "vol_up" => (VK_VOLUME_UP.0 as u8, "已调高音量"),
        "vol_down" => (VK_VOLUME_DOWN.0 as u8, "已调低音量"),
        other => return Err(format!("不支持的媒体指令: {}", other)),
    };
    unsafe {
        keybd_event(vk.0, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(vk.0, 0, KEYEVENTF_KEYUP, 0);
    }
    Ok(vk.1)
}

/// Sends native Win32 navigation key chords (`win_q` -> Win+Q search, `alt_left` -> Back in Explorer/Browser/Apps, `win_d` -> Show Desktop).
pub fn send_nav_shortcut(kind: &str) {
    unsafe {
        match kind {
            "win_q" => {
                // VK_LWIN (0x5B) + 'Q' (0x51)
                keybd_event(0x5B, 0, KEYBD_EVENT_FLAGS(0), 0);
                keybd_event(0x51, 0, KEYBD_EVENT_FLAGS(0), 0);
                keybd_event(0x51, 0, KEYEVENTF_KEYUP, 0);
                keybd_event(0x5B, 0, KEYEVENTF_KEYUP, 0);
            }
            "alt_left" => {
                // VK_MENU (0x12) + VK_LEFT (0x25)
                keybd_event(0x12, 0, KEYBD_EVENT_FLAGS(0), 0);
                keybd_event(0x25, 0, KEYBD_EVENT_FLAGS(0), 0);
                keybd_event(0x25, 0, KEYEVENTF_KEYUP, 0);
                keybd_event(0x12, 0, KEYEVENTF_KEYUP, 0);
            }
            "win_d" => {
                // VK_LWIN (0x5B) + 'D' (0x44)
                keybd_event(0x5B, 0, KEYBD_EVENT_FLAGS(0), 0);
                keybd_event(0x44, 0, KEYBD_EVENT_FLAGS(0), 0);
                keybd_event(0x44, 0, KEYEVENTF_KEYUP, 0);
                keybd_event(0x5B, 0, KEYEVENTF_KEYUP, 0);
            }
            _ => {}
        }
    }
}

/// Copies UTF-8 text losslessly into the Windows clipboard via native Win32 `CF_UNICODETEXT` (<1ms).
/// Avoids PowerShell 5.1 stdin GBK (CP936) decoding mojibake on Chinese text, emojis, and kaomoji!
pub fn copy_text_to_clipboard(text: &str) {
    let _ = crate::clipboard_mgr::write_text_to_clipboard_fast(text);
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn try_acquire_single_instance() -> Option<HANDLE> {
    unsafe {
        let name = wide_z("Local\\ImmersiveDeck_SingleInstance_v1");
        let h = CreateMutexW(None, true, PCWSTR(name.as_ptr())).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let ev_name = wide_z(WAKE_EVENT_NAME);
            if let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(ev_name.as_ptr())) {
                let _ = SetEvent(ev);
            }
            return None;
        }
        Some(h)
    }
}

pub fn spawn_single_instance_wakeup<F: Fn() + Send + 'static>(on_wake: F) {
    std::thread::spawn(move || unsafe {
        let ev_name = wide_z(WAKE_EVENT_NAME);
        let Ok(ev) = CreateEventW(None, false, false, PCWSTR(ev_name.as_ptr())) else {
            return;
        };
        loop {
            let res = WaitForSingleObject(ev, INFINITE);
            if res.0 == 0 {
                on_wake();
            } else {
                break;
            }
        }
    });
}

pub fn should_suppress_for_quns(state: i32) -> bool {
    state == QUNS_RUNNING_D3D_FULL_SCREEN.0
}

pub fn is_non_game_desktop_stem(stem: &str) -> bool {
    let low = stem.trim().to_ascii_lowercase();
    matches!(
        low.as_str(),
        "immersivedeck"
            | "immersive-deck"
            | "immersive_deck"
            | "deck-alttab"
            | "deck_alttab"
            | "explorer"
            | "startmenuexperiencehost"
            | "searchhost"
            | "shellexperiencehost"
            | "antigravity"
            | "code"
            | "wechat"
            | "weixin"
            | "qq"
            | "qqmusic"
            | "chrome"
            | "msedge"
            | "firefox"
            | "windowsterminal"
            | "clash verge"
            | "wallpaper64"
            | "wallpaper32"
            | "wallpaperservice64"
            | "wallpaperservice32"
            | "lively"
            | "livelywpf"
            | "wegame"
            | "wegame_env"
            | "steam"
            | "steamwebhelper"
            | "riotclientux"
            | "epicgameslauncher"
    )
}

pub fn is_borderless_or_fullscreen_game_window(
    win_w: i32,
    win_h: i32,
    mon_w: i32,
    mon_h: i32,
    style: u32,
    stem: &str,
    quns_d3d_fs: bool,
) -> bool {
    if mon_w <= 0 || mon_h <= 0 {
        return false;
    }
    if !stem.is_empty() && is_non_game_desktop_stem(stem) {
        return false;
    }
    const WS_CAPTION_BITS: u32 = 0x00C0_0000;
    if (style & WS_CAPTION_BITS) == WS_CAPTION_BITS {
        return false;
    }
    if win_w < mon_w - 2 || win_h < mon_h - 2 {
        return false;
    }
    is_actual_game_process_stem(stem) || quns_d3d_fs
}

pub fn is_fullscreen_game_active() -> bool {
    unsafe {
        // Inspect the ACTUAL foreground window first (<0.002ms with cached PID->stem):
        // - Recognizes 2560x1439 (mh - 1) Borderless Windowed Unreal/VALORANT games even when Windows
        //   SHQueryUserNotificationState reports QUNS_ACCEPTS_NOTIFICATIONS (5) instead of D3D_FULL_SCREEN (3)!
        // - Still falls back to QUNS_RUNNING_D3D_FULL_SCREEN for unlisted exclusive-fullscreen D3D games,
        //   while never false-triggering when Alt-Tabbed out to Antigravity / Desktop / WeChat!
        let fg = GetForegroundWindow();
        if fg.0.is_null() || !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() {
            return false;
        }
        let stem = query_process_exe_stem(pid).unwrap_or_default();
        if !stem.is_empty() && is_non_game_desktop_stem(&stem) {
            return false;
        }
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        const WS_CAPTION_BITS: u32 = 0x00C0_0000;
        if (style & WS_CAPTION_BITS) == WS_CAPTION_BITS {
            return false;
        }
        let mut rc = RECT::default();
        if GetWindowRect(fg, &mut rc).is_err() {
            return false;
        }
        let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return false;
        }
        let mw = mi.rcMonitor.right - mi.rcMonitor.left;
        let mh = mi.rcMonitor.bottom - mi.rcMonitor.top;
        let win_w = rc.right - rc.left;
        let win_h = rc.bottom - rc.top;
        if win_w < mw - 2 || win_h < mh - 2 {
            return false;
        }
        if is_actual_game_process_stem(&stem) {
            return true;
        }
        let quns_fs = match SHQueryUserNotificationState() {
            Ok(state) => should_suppress_for_quns(state.0),
            Err(_) => false,
        };
        is_borderless_or_fullscreen_game_window(win_w, win_h, mw, mh, style, &stem, quns_fs)
    }
}

/// Collects `ImmersiveDeck.exe` and all of its descendant processes (Edge WebView2 renderers/GPU +
/// companion Python voice/TTS/music workers) via a lightweight `CreateToolhelp32Snapshot` scan.
fn collect_immersivedeck_tree_pids() -> Vec<u32> {
    use windows::core::s;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    let my_pid = unsafe { GetCurrentProcessId() };
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    unsafe {
        let Ok(k32) = LoadLibraryA(s!("kernel32.dll")) else {
            return vec![my_pid];
        };
        let Some(p_snap) = GetProcAddress(k32, s!("CreateToolhelp32Snapshot")) else {
            return vec![my_pid];
        };
        let Some(p_first) = GetProcAddress(k32, s!("Process32FirstW")) else {
            return vec![my_pid];
        };
        let Some(p_next) = GetProcAddress(k32, s!("Process32NextW")) else {
            return vec![my_pid];
        };
        let create_snap: unsafe extern "system" fn(u32, u32) -> HANDLE = std::mem::transmute(p_snap);
        let first_fn: unsafe extern "system" fn(HANDLE, *mut ProcessEntry32W) -> i32 = std::mem::transmute(p_first);
        let next_fn: unsafe extern "system" fn(HANDLE, *mut ProcessEntry32W) -> i32 = std::mem::transmute(p_next);

        const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
        let snap = create_snap(TH32CS_SNAPPROCESS, 0);
        if snap.is_invalid() {
            return vec![my_pid];
        }
        let mut pe: ProcessEntry32W = std::mem::zeroed();
        pe.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
        if first_fn(snap, &mut pe) != 0 {
            loop {
                pairs.push((pe.th32_process_id, pe.th32_parent_process_id));
                if next_fn(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }

    let mut tree = vec![my_pid];
    let mut i = 0;
    while i < tree.len() {
        let parent = tree[i];
        for &(pid, ppid) in &pairs {
            if ppid == parent && pid != 0 && !tree.contains(&pid) {
                tree.push(pid);
            }
        }
        i += 1;
    }
    tree
}

fn query_pid_working_set_bytes(pid: u32) -> u64 {
    use windows::core::s;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCounters {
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
    }

    unsafe {
        let Ok(k32) = LoadLibraryA(s!("kernel32.dll")) else {
            return 0;
        };
        let Some(p_mem) = GetProcAddress(k32, s!("K32GetProcessMemoryInfo")) else {
            return 0;
        };
        let get_mem: unsafe extern "system" fn(HANDLE, *mut ProcessMemoryCounters, u32) -> i32 =
            std::mem::transmute(p_mem);
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return 0;
        };
        let mut pmc = ProcessMemoryCounters {
            cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
            ..Default::default()
        };
        let ok = get_mem(h, &mut pmc, pmc.cb);
        let _ = CloseHandle(h);
        if ok != 0 {
            pmc.working_set_size as u64
        } else {
            0
        }
    }
}

/// Measures live RAM working set (MB) and process count for ImmersiveDeck + its WebView2 & Python worker tree.
pub fn measure_process_tree_memory_mb() -> (f64, usize) {
    let pids = collect_immersivedeck_tree_pids();
    let total_bytes: u64 = pids.iter().map(|&pid| query_pid_working_set_bytes(pid)).sum();
    let mb = ((total_bytes as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0;
    (mb, pids.len())
}

/// Gently trims unused OS working-set pages across ImmersiveDeck + all its WebView2 & Python child processes
/// without reloading pages or losing any web login state. Returns `(before_mb, after_mb, trimmed_procs)`.
pub fn trim_immersivedeck_process_tree_memory() -> (f64, f64, usize) {
    use windows::core::s;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    use windows::Win32::System::Threading::PROCESS_ACCESS_RIGHTS;

    let pids = collect_immersivedeck_tree_pids();
    let before_bytes: u64 = pids.iter().map(|&pid| query_pid_working_set_bytes(pid)).sum();
    let mut trimmed = 0usize;

    unsafe {
        if let Ok(k32) = LoadLibraryA(s!("kernel32.dll")) {
            if let Some(p_trim) = GetProcAddress(k32, s!("SetProcessWorkingSetSize")) {
                let trim_fn: unsafe extern "system" fn(HANDLE, usize, usize) -> i32 =
                    std::mem::transmute(p_trim);
                // PROCESS_SET_QUOTA (0x0100) | PROCESS_QUERY_LIMITED_INFORMATION (0x1000)
                let rights = PROCESS_ACCESS_RIGHTS(0x0100 | 0x1000);
                for &pid in &pids {
                    if let Ok(h) = OpenProcess(rights, false, pid) {
                        if trim_fn(h, usize::MAX, usize::MAX) != 0 {
                            trimmed += 1;
                        }
                        let _ = CloseHandle(h);
                    }
                }
            }
        }
    }

    let after_bytes: u64 = pids.iter().map(|&pid| query_pid_working_set_bytes(pid)).sum();
    let to_mb = |b: u64| (((b as f64) / (1024.0 * 1024.0)) * 10.0).round() / 10.0;
    (to_mb(before_bytes), to_mb(after_bytes), trimmed)
}

pub fn cursor_monitor_rect() -> (i32, i32, i32, i32) {
    unsafe {
        let mut pt = POINT::default();
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            let r = mi.rcMonitor;
            return (r.left, r.top, r.right - r.left, r.bottom - r.top);
        }
        (0, 0, 1920, 1080)
    }
}

pub fn apply_toolwindow_overlay_style(hwnd: HWND) {
    unsafe {
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let clean_ex = (ex
            & !((WS_EX_APPWINDOW.0 | WS_EX_WINDOWEDGE.0 | WS_EX_CLIENTEDGE.0 | WS_EX_DLGMODALFRAME.0) as i32))
            | (WS_EX_TOOLWINDOW.0 as i32);
        if ex != clean_ex {
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, clean_ex);
        }
        // Set Progman (GetShellWindow) as non-child owner so Windows Win+D ("Show Desktop")
        // NEVER minimizes or hides ImmersiveDeck -> 0ms instant Win+D with ZERO old desktop flash!
        let shell = windows::Win32::UI::WindowsAndMessaging::GetShellWindow();
        if !shell.0.is_null() {
            let cur_parent = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_HWNDPARENT,
            );
            if cur_parent != shell.0 as isize {
                let _ = SetWindowLongPtrW(
                    hwnd,
                    windows::Win32::UI::WindowsAndMessaging::GWLP_HWNDPARENT,
                    shell.0 as isize,
                );
            }
        }
    }
}

fn force_foreground(hwnd: HWND) {
    unsafe {
        let _ = AllowSetForegroundWindow(u32::MAX);
        let fg = GetForegroundWindow();
        let mut fg_pid = 0u32;
        let fg_tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, Some(&mut fg_pid))
        } else {
            0
        };
        let mut target_pid = 0u32;
        let target_tid = if !hwnd.0.is_null() {
            GetWindowThreadProcessId(hwnd, Some(&mut target_pid))
        } else {
            0
        };
        if target_pid != 0 {
            let _ = AllowSetForegroundWindow(target_pid);
        }
        let fg_is_game = !fg.0.is_null() && is_hwnd_actual_game(fg);
        let target_is_game = !hwnd.0.is_null() && is_hwnd_actual_game(hwnd);
        let my_tid = GetCurrentThreadId();
        // CRITICAL: NEVER call AttachThreadInput on an active game thread (VALORANT / Unreal / Vanguard)!
        // Attaching input queues across a RawInput/DXGI game process can freeze or break mouse/keyboard input.
        let attach_fg = fg_tid != 0 && fg_tid != my_tid && !fg_is_game;
        let attach_target = target_tid != 0 && target_tid != my_tid && target_tid != fg_tid && !target_is_game;
        if attach_fg {
            let _ = AttachThreadInput(fg_tid, my_tid, true);
        }
        if attach_target {
            let _ = AttachThreadInput(target_tid, my_tid, true);
        }
        if target_is_game {
            // Non-invasive activation for borderless/fullscreen D3D/DXGI games (e.g. VALORANT):
            // NEVER AttachThreadInput onto the game thread, NEVER toggle HWND_TOPMOST (breaks Direct Flip),
            // but DO raise `hwnd` in the normal Z-order band (`HWND_TOP`) so foreground normal apps
            // (like Antigravity / Edge / WeChat) cannot cover the game when switching via Alt+Tab!
            let _ = BringWindowToTop(hwnd);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
            let _ = SetForegroundWindow(hwnd);
            if GetForegroundWindow() != hwnd {
                // Place the previous non-game foreground window cleanly behind the game without activating it
                if !fg.0.is_null() && fg != hwnd && !fg_is_game {
                    let _ = SetWindowPos(
                        fg,
                        hwnd,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                SwitchToThisWindow(hwnd, true);
                let _ = SetForegroundWindow(hwnd);
            }
        } else {
            let _ = BringWindowToTop(hwnd);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
            let _ = SetForegroundWindow(hwnd);
            if GetForegroundWindow() != hwnd || !fg_is_game {
                SwitchToThisWindow(hwnd, true);
            }
        }
        if attach_target {
            let _ = AttachThreadInput(target_tid, my_tid, false);
        }
        if attach_fg {
            let _ = AttachThreadInput(fg_tid, my_tid, false);
        }
    }
}

/// Captures the current foreground window handle if it belongs to another process/window (not `my_hwnd`).
pub fn capture_other_foreground_hwnd(my_hwnd: HWND) -> Option<isize> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == my_hwnd {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        Some(fg.0 as isize)
    }
}

/// Like `capture_other_foreground_hwnd`, but ignores Windows desktop/shell chrome (`Progman`, `WorkerW`,
/// `Shell_TrayWnd`, Start Menu, Task View) and shell helper overlays (`deck-alttab`, `SearchHost`)
/// so `StageMemory` only ever records real user application windows.
pub fn capture_restorable_external_foreground_hwnd(my_hwnd: HWND) -> Option<isize> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == my_hwnd {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        let mut cls_buf = [0u16; 128];
        let cls_len = GetClassNameW(fg, &mut cls_buf);
        let cls = if cls_len > 0 {
            String::from_utf16_lossy(&cls_buf[..cls_len as usize])
        } else {
            String::new()
        };
        if matches!(
            cls.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "NotifyIconOverflowWindow"
                | "Windows.UI.Core.CoreWindow"
                | "XamlExplorerHostIslandWindow"
                | "MultitaskingViewFrame"
        ) {
            return None;
        }
        if let Some(stem) = query_process_exe_stem(pid) {
            if is_ignored_shell_helper_stem(&stem) {
                return None;
            }
        }
        Some(fg.0 as isize)
    }
}

/// Hands Windows foreground focus cleanly back to `preferred` (or the next visible normal window)
/// when ImmersiveDeck lowers to desktop bottom, preventing `Alt+Q` from ever getting focus-stuck.
pub fn handoff_focus_away_from(my_hwnd: HWND, preferred: Option<isize>) {
    unsafe {
        if let Some(raw) = preferred {
            let target = HWND(raw as *mut _);
            if !target.0.is_null()
                && target != my_hwnd
                && IsWindowVisible(target).as_bool()
                && !IsIconic(target).as_bool()
            {
                let mut target_pid = 0u32;
                GetWindowThreadProcessId(target, Some(&mut target_pid));
                if target_pid != 0 {
                    let _ = AllowSetForegroundWindow(target_pid);
                }
                force_foreground(target);
                return;
            }
        }
        // Fallback: activate the first visible non-minimized external normal window
        struct PickCtx {
            my_pid: u32,
            found: isize,
        }
        unsafe extern "system" fn pick_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam.0 as *mut PickCtx);
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return BOOL(1);
            }
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
                return BOOL(1);
            }
            if GetWindowTextLengthW(hwnd) <= 0 {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == ctx.my_pid {
                return BOOL(1);
            }
            let mut cbuf = [0u16; 48];
            let cn = GetClassNameW(hwnd, &mut cbuf);
            if cn > 0 {
                let cls = String::from_utf16_lossy(&cbuf[..cn as usize]);
                if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                    return BOOL(1);
                }
            }
            if let Some(stem) = query_process_exe_stem(pid) {
                if is_ignored_shell_helper_stem(&stem) {
                    return BOOL(1);
                }
            }
            ctx.found = hwnd.0 as isize;
            BOOL(0)
        }
        let mut ctx = PickCtx {
            my_pid: GetCurrentProcessId(),
            found: 0,
        };
        let _ = EnumWindows(Some(pick_cb), LPARAM(&mut ctx as *mut PickCtx as isize));
        if ctx.found != 0 {
            force_foreground(HWND(ctx.found as *mut _));
        }
    }
}

pub fn send_to_desktop_bottom(hwnd: HWND) {
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

pub fn is_window_foreground(hwnd: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg == hwnd {
            return true;
        }
        if !fg.0.is_null() {
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            return pid == GetCurrentProcessId();
        }
        false
    }
}

pub fn is_same_process_foreground() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        pid == GetCurrentProcessId()
    }
}

pub fn is_windows_desktop_foreground() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(fg, &mut buf);
        if n <= 0 {
            return false;
        }
        let cls = String::from_utf16_lossy(&buf[..n as usize]);
        cls == "Progman" || cls == "WorkerW"
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningWindow {
    pub hwnd: isize,
    pub title: String,
    pub process_name: String,
    pub icon_path: Option<String>,
    pub is_minimized: bool,
}

static PID_EXE_CACHE: OnceLock<Mutex<std::collections::HashMap<u32, (u64, String, String)>>> =
    OnceLock::new();
const PID_EXE_CACHE_TTL_MS: u64 = 12_000;

fn query_process_exe_cached(pid: u32) -> Option<(String, String)> {
    if pid == 0 {
        return None;
    }
    let now = monotonic_ms();
    let cache = PID_EXE_CACHE.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(g) = cache.lock() {
        if let Some((ts, full, stem)) = g.get(&pid) {
            if now.saturating_sub(*ts) <= PID_EXE_CACHE_TTL_MS {
                return Some((full.clone(), stem.clone()));
            }
        }
    }
    let full = unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if ok && len > 0 {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            return None;
        }
    };
    let stem = Path::new(&full)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if let Ok(mut g) = cache.lock() {
        if g.len() >= 256 {
            g.retain(|_, (ts, _, _)| now.saturating_sub(*ts) <= PID_EXE_CACHE_TTL_MS);
            if g.len() >= 256 {
                g.clear();
            }
        }
        g.insert(pid, (now, full.clone(), stem.clone()));
    }
    Some((full, stem))
}

fn query_process_exe(pid: u32) -> Option<String> {
    query_process_exe_cached(pid).map(|(full, _)| full)
}

fn save_hicon_to_png(hicon: HICON, out_png: &Path) -> bool {
    if hicon.0.is_null() {
        return false;
    }
    unsafe {
        let mut info = ICONINFO::default();
        if GetIconInfo(hicon, &mut info).is_err() {
            return false;
        }
        let hbm: HBITMAP = info.hbmColor;
        let ok = if !hbm.0.is_null() {
            let mut bm = BITMAP::default();
            if GetObjectW(hbm, std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) != 0 {
                let w = bm.bmWidth.unsigned_abs();
                let h = bm.bmHeight.unsigned_abs();
                if w > 0 && h > 0 && w <= 512 && h <= 512 {
                    let mut bi = BITMAPINFO {
                        bmiHeader: BITMAPINFOHEADER {
                            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: w as i32,
                            biHeight: -(h as i32),
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB.0,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    let mut bgra = vec![0u8; (w * h * 4) as usize];
                    let hdc = CreateCompatibleDC(None);
                    let lines = if !hdc.is_invalid() {
                        let l = GetDIBits(hdc, hbm, 0, h, Some(bgra.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
                        let _ = DeleteDC(hdc);
                        l
                    } else {
                        0
                    };
                    if lines > 0 {
                        let mut has_alpha = false;
                        for px in bgra.chunks_exact_mut(4) {
                            px.swap(0, 2);
                            if px[3] > 0 {
                                has_alpha = true;
                            }
                        }
                        if !has_alpha {
                            for px in bgra.chunks_exact_mut(4) {
                                px[3] = 255;
                            }
                        }
                        if let Some(p) = out_png.parent() {
                            let _ = std::fs::create_dir_all(p);
                        }
                        if let Ok(file) = std::fs::File::create(out_png) {
                            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
                            enc.set_color(png::ColorType::Rgba);
                            enc.set_depth(png::BitDepth::Eight);
                            enc.write_header().and_then(|mut wr| wr.write_image_data(&bgra)).is_ok()
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };
        if !info.hbmColor.0.is_null() {
            let _ = DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.0.is_null() {
            let _ = DeleteObject(info.hbmMask);
        }
        ok
    }
}

static ICON_MISS_CACHE: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();

fn extract_hwnd_icon_png(hwnd: HWND, exe_opt: Option<&str>, out_png: &Path) -> Option<String> {
    if out_png.is_file() {
        return Some(out_png.to_string_lossy().to_string());
    }
    let cache_key = out_png.to_string_lossy().to_string();
    let miss_set = ICON_MISS_CACHE.get_or_init(|| Mutex::new(std::collections::HashSet::new()));
    if miss_set.lock().map(|g| g.contains(&cache_key)).unwrap_or(false) {
        return None;
    }
    unsafe {
        // 1. Query the live window's own HICON (works universally for QQMusic, Electron, UWP, Qt, etc.)
        let mut hicon = HICON::default();
        for kind in [ICON_BIG as usize, ICON_SMALL2 as usize, ICON_SMALL as usize] {
            let mut res: usize = 0;
            let sent = SendMessageTimeoutW(
                hwnd,
                WM_GETICON,
                WPARAM(kind),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                45,
                Some(&mut res),
            );
            if sent.0 != 0 && res != 0 {
                hicon = HICON(res as *mut _);
                break;
            }
        }
        if hicon.0.is_null() {
            let c1 = GetClassLongPtrW(hwnd, GCLP_HICON);
            if c1 != 0 {
                hicon = HICON(c1 as *mut _);
            } else {
                let c2 = GetClassLongPtrW(hwnd, GCLP_HICONSM);
                if c2 != 0 {
                    hicon = HICON(c2 as *mut _);
                }
            }
        }
        if !hicon.0.is_null() && save_hicon_to_png(hicon, out_png) {
            return Some(cache_key);
        }
    }
    // 2. Fallback to executable shell icon
    let res = exe_opt.and_then(|exe| {
        extract_file_icon_png(Path::new(exe), out_png).map(|p| p.to_string_lossy().to_string())
    });
    if res.is_none() {
        if let Ok(mut g) = miss_set.lock() {
            g.insert(cache_key);
        }
    }
    res
}

pub fn list_running_windows(icon_cache_dir: &Path) -> Vec<RunningWindow> {
    struct Ctx<'a> {
        my_pid: u32,
        icon_cache_dir: &'a Path,
        out: Vec<RunningWindow>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
            return BOOL(1);
        }
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }

        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return BOOL(1);
        }
        let mut tbuf = vec![0u16; (len + 1) as usize];
        let read = GetWindowTextW(hwnd, &mut tbuf);
        if read <= 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&tbuf[..read as usize]).trim().to_string();
        if title.is_empty() || title == "Program Manager" || title == "ImmersiveDeck" {
            return BOOL(1);
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.my_pid {
            return BOOL(1);
        }

        let exe_opt = query_process_exe(pid);
        let process_name = exe_opt
            .as_deref()
            .and_then(|p| Path::new(p).file_stem().and_then(|s| s.to_str()))
            .unwrap_or("App")
            .to_string();

        let lower_proc = process_name.to_ascii_lowercase();
        if is_ignored_shell_helper_stem(&lower_proc) {
            return BOOL(1);
        }

        let safe: String = lower_proc
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let out_png = ctx.icon_cache_dir.join(format!("run_v2_{}.png", safe));
        let icon_path = extract_hwnd_icon_png(hwnd, exe_opt.as_deref(), &out_png);

        ctx.out.push(RunningWindow {
            hwnd: hwnd.0 as isize,
            title,
            process_name,
            icon_path,
            is_minimized: IsIconic(hwnd).as_bool(),
        });
        BOOL(1)
    }

    let mut ctx = Ctx {
        my_pid: unsafe { GetCurrentProcessId() },
        icon_cache_dir,
        out: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.out
}

/// Ultra-fast (<0.2ms, zero icon extraction) lookup of the first un-minimized external window
/// allowed in `mode_id`, so `Alt+2` (Game Desktop) can snap straight back into VALORANT/LoL in 1ms!
pub fn find_first_visible_window_for_mode(mode_id: &str, profiles: &[ModeProfile]) -> Option<isize> {
    struct FastCtx<'a> {
        my_pid: u32,
        mode_id: &'a str,
        profiles: &'a [ModeProfile],
        found: Option<isize>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut FastCtx);
        if ctx.found.is_some() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
            return BOOL(1);
        }
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }
        if GetWindowTextLengthW(hwnd) <= 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.my_pid {
            return BOOL(1);
        }
        let stem = query_process_exe_stem(pid).unwrap_or_default();
        if is_ignored_shell_helper_stem(&stem) {
            return BOOL(1);
        }
        if crate::config::is_allowed_in_mode(ctx.mode_id, ctx.profiles, &stem, false) {
            ctx.found = Some(hwnd.0 as isize);
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut ctx = FastCtx {
        my_pid: std::process::id(),
        mode_id,
        profiles,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut FastCtx as isize));
    }
    ctx.found
}

pub fn has_visible_allowed_window_fast(mode_id: &str, profiles: &[ModeProfile]) -> bool {
    find_first_visible_window_for_mode(mode_id, profiles).is_some()
}

/// Returns true only for actual game executables (never QQMusic, WeChat, WeGame launcher, Clash, etc.)
/// so `Alt+2` (Game Desktop) snaps straight back into VALORANT / LoL instead of music/chat apps!
pub fn is_actual_game_process_stem(stem: &str) -> bool {
    let s = stem.trim().to_ascii_lowercase();
    if s.is_empty() {
        return false;
    }
    if matches!(
        s.as_str(),
        "valorant"
            | "valorant-win64-shipping"
            | "league of legends"
            | "deltaforce"
            | "deltaforceclient-win64-shipping"
            | "cs2"
            | "csgo"
            | "dota2"
            | "tslgame"
            | "naraka"
            | "narakabladepoint"
            | "genshinimpact"
            | "yuanshen"
            | "starrail"
            | "zenlesszonezero"
            | "client-win64-shipping"
            | "b1-win64-shipping"
            | "cyberpunk2077"
            | "eldenring"
            | "overwatch"
            | "r5apex"
            | "palworld-win64-shipping"
            | "crossfire"
            | "gogotown"
            | "go-go town"
    ) {
        return true;
    }
    s.ends_with("-win64-shipping") || s.ends_with("-win64-test")
}

/// Pure policy helper: active game windows (VALORANT / LoL / Unreal / etc.) must NEVER receive
/// invasive Win32 operations (`AttachThreadInput`, `SW_MINIMIZE` / `WM_SYSCOMMAND(SC_MINIMIZE)`,
/// or `HWND_TOPMOST -> HWND_NOTOPMOST` swapchain thrashing), which can freeze DXGI/RawInput loops.
pub fn is_game_window_exempt_from_invasive_win32(proc_stem: &str, class_name: &str) -> bool {
    if is_actual_game_process_stem(proc_stem) {
        return true;
    }
    let c = class_name.trim().to_ascii_lowercase();
    c == "valorantunrealwindow" || c == "unrealwindow" || c == "riotwindowclass"
}

fn is_hwnd_actual_game(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let stem = if pid != 0 {
            query_process_exe_stem(pid).unwrap_or_default()
        } else {
            String::new()
        };
        let mut cbuf = [0u16; 64];
        let cn = GetClassNameW(hwnd, &mut cbuf);
        let cls = if cn > 0 {
            String::from_utf16_lossy(&cbuf[..cn as usize])
        } else {
            String::new()
        };
        is_game_window_exempt_from_invasive_win32(&stem, &cls)
    }
}

/// Finds a visible, un-minimized actual game window (VALORANT, LoL, DeltaForce, Unreal Shipping games, etc.)
/// so `Alt+2` can immediately transfer focus straight back into the active match.
pub fn find_running_game_window_hwnd() -> Option<isize> {
    struct GameCtx {
        my_pid: u32,
        found: Option<isize>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut GameCtx);
        if ctx.found.is_some() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
            return BOOL(1);
        }
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }
        if GetWindowTextLengthW(hwnd) <= 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.my_pid {
            return BOOL(1);
        }
        if let Some(stem) = query_process_exe_stem(pid) {
            if is_actual_game_process_stem(&stem) {
                ctx.found = Some(hwnd.0 as isize);
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut ctx = GameCtx {
        my_pid: std::process::id(),
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut GameCtx as isize));
    }
    ctx.found
}

pub fn count_open_normal_windows() -> usize {
    struct CountCtx {
        my_pid: u32,
        count: usize,
    }
    unsafe extern "system" fn count_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut CountCtx);
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
            return BOOL(1);
        }
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }
        if GetWindowTextLengthW(hwnd) <= 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.my_pid {
            return BOOL(1);
        }
        let mut cbuf = [0u16; 48];
        let cn = GetClassNameW(hwnd, &mut cbuf);
        if cn > 0 {
            let cls = String::from_utf16_lossy(&cbuf[..cn as usize]);
            if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                return BOOL(1);
            }
        }
        if let Some(stem) = query_process_exe_stem(pid) {
            if is_ignored_shell_helper_stem(&stem) {
                return BOOL(1);
            }
        }
        ctx.count += 1;
        BOOL(1)
    }

    let mut ctx = CountCtx {
        my_pid: unsafe { GetCurrentProcessId() },
        count: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(count_cb), LPARAM(&mut ctx as *mut CountCtx as isize));
    }
    ctx.count
}

/// Returns `true` ONLY when an external normal window (another app, NOT Cyberus overlays or windowed popups
/// like WeGame) is maximized or covers >=95% of the active monitor so 0 pixels of the desktop wallpaper are visible.
pub fn is_monitor_fully_occluded_by_external_app(imdeck_hwnd: HWND) -> bool {
    let (mx, my, mw, mh) = cursor_monitor_rect();
    struct OccCtx {
        my_pid: u32,
        imdeck_raw: isize,
        mx: i32,
        my: i32,
        mw: i32,
        mh: i32,
        occluded: bool,
    }
    unsafe extern "system" fn occ_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut OccCtx);
        if hwnd.0 as isize == ctx.imdeck_raw
            || !IsWindowVisible(hwnd).as_bool()
            || IsIconic(hwnd).as_bool()
        {
            return BOOL(1);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.my_pid {
            return BOOL(1);
        }
        let mut cbuf = [0u16; 48];
        let cn = GetClassNameW(hwnd, &mut cbuf);
        if cn > 0 {
            let cls = String::from_utf16_lossy(&cbuf[..cn as usize]);
            if matches!(
                cls.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return BOOL(1);
            }
        }
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }
        if GetWindowTextLengthW(hwnd) <= 0 {
            return BOOL(1);
        }
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_err() {
            return BOOL(1);
        }
        let cx = (wr.left + wr.right) / 2;
        let cy = (wr.top + wr.bottom) / 2;
        let on_mon = cx >= ctx.mx && cx < ctx.mx + ctx.mw && cy >= ctx.my && cy < ctx.my + ctx.mh;
        if !on_mon {
            return BOOL(1);
        }
        let w = wr.right - wr.left;
        let h = wr.bottom - wr.top;
        let covers_screen = IsZoomed(hwnd).as_bool()
            || (w >= ctx.mw - 20 && h >= ctx.mh - 72);
        if !covers_screen {
            return BOOL(1);
        }
        if let Some(stem) = query_process_exe_stem(pid) {
            if is_ignored_shell_helper_stem(&stem) {
                return BOOL(1);
            }
        }
        ctx.occluded = true;
        BOOL(0)
    }

    let mut ctx = OccCtx {
        my_pid: unsafe { GetCurrentProcessId() },
        imdeck_raw: imdeck_hwnd.0 as isize,
        mx,
        my,
        mw,
        mh,
        occluded: false,
    };
    unsafe {
        let _ = EnumWindows(Some(occ_cb), LPARAM(&mut ctx as *mut OccCtx as isize));
    }
    ctx.occluded
}

/// Sends Explorer's official non-toggling `MIN_ALL` (`WM_COMMAND 419`) to `Shell_TrayWnd` so even
/// elevated windows (like WeGame / G-Menu) that block non-elevated `ShowWindow(SW_MINIMIZE)` via UIPI
/// are cleanly minimized on `Win + D` without ever toggling backward.
pub fn minimize_all_via_shell() {
    unsafe {
        const WM_COMMAND_MSG: u32 = 0x0111;
        const MIN_ALL_CMD: usize = 419;
        let cls: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
        if let Ok(tray) = FindWindowExW(
            HWND::default(),
            HWND::default(),
            PCWSTR::from_raw(cls.as_ptr()),
            PCWSTR::null(),
        ) {
            if !tray.0.is_null() {
                let _ = PostMessageW(tray, WM_COMMAND_MSG, WPARAM(MIN_ALL_CMD), LPARAM(0));
            }
        }
    }
}

/// Lists all currently visible, non-minimized, non-cloaked normal external windows in top-to-bottom Z-order.
/// Used by `Win+D` to snapshot every open app before minimizing so pressing `Win+D` again restores them all cleanly.
pub fn list_visible_normal_window_hwnds() -> Vec<isize> {
    struct ListCtx {
        my_pid: u32,
        out: Vec<isize>,
    }
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut ListCtx);
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
            return BOOL(1);
        }
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }
        if GetWindowTextLengthW(hwnd) <= 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.my_pid {
            return BOOL(1);
        }
        let mut cbuf = [0u16; 48];
        let cn = GetClassNameW(hwnd, &mut cbuf);
        if cn > 0 {
            let cls = String::from_utf16_lossy(&cbuf[..cn as usize]);
            if matches!(
                cls.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Windows.UI.Core.CoreWindow"
                    | "MultitaskingViewFrame"
            ) {
                return BOOL(1);
            }
        }
        if let Some(stem) = query_process_exe_stem(pid) {
            if is_ignored_shell_helper_stem(&stem) {
                return BOOL(1);
            }
        }
        ctx.out.push(hwnd.0 as isize);
        BOOL(1)
    }

    let mut ctx = ListCtx {
        my_pid: unsafe { GetCurrentProcessId() },
        out: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut ListCtx as isize));
    }
    ctx.out
}

/// Restores a minimized external window without stealing final focus (used to restore secondary windows
/// during a two-way `Win+D` toggle-back before focusing the primary active window on top).
pub fn restore_window_no_activate(hwnd_val: isize) {
    if hwnd_val == 0 {
        return;
    }
    let hwnd = HWND(hwnd_val as *mut _);
    unsafe {
        if !IsWindow(hwnd).as_bool() {
            return;
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindowAsync(hwnd, SW_RESTORE);
            }
        } else if !is_hwnd_actual_game(hwnd) {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
}

pub fn minimize_other_normal_windows(exclude_hwnd: Option<isize>) {
    struct MinCtx {
        my_pid: u32,
        exclude: isize,
    }
    unsafe extern "system" fn min_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &*(lparam.0 as *const MinCtx);
        if hwnd.0 as isize == ctx.exclude || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
            return BOOL(1);
        }
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }
        if GetWindowTextLengthW(hwnd) <= 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.my_pid {
            return BOOL(1);
        }
        let mut is_custom_popup = (GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_POPUP.0) != 0;
        let mut cbuf = [0u16; 48];
        let cn = GetClassNameW(hwnd, &mut cbuf);
        let cls = if cn > 0 {
            String::from_utf16_lossy(&cbuf[..cn as usize])
        } else {
            String::new()
        };
        if !cls.is_empty() {
            if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                return BOOL(1);
            }
            if cls.starts_with("Cef") || cls.starts_with("Qt") {
                is_custom_popup = true;
            }
        }
        let stem = query_process_exe_stem(pid).unwrap_or_default();
        if !stem.is_empty() && is_ignored_shell_helper_stem(&stem) {
            return BOOL(1);
        }
        // CRITICAL: Never send SW_MINIMIZE / WM_SYSCOMMAND(SC_MINIMIZE) to active borderless games
        // (e.g. VALORANTUnrealWindow which has WS_POPUP set!). ImmersiveDeck already covers 100% of
        // the screen cleanly above it, keeping the game's DXGI swapchain & input loop 100% healthy.
        if is_game_window_exempt_from_invasive_win32(&stem, &cls) {
            return BOOL(1);
        }
        let _ = ShowWindowAsync(hwnd, SW_MINIMIZE);
        if is_custom_popup {
            const WM_SYSCOMMAND_MSG: u32 = 0x0112;
            const SC_MINIMIZE_CMD: usize = 0xF020;
            let _ = PostMessageW(hwnd, WM_SYSCOMMAND_MSG, WPARAM(SC_MINIMIZE_CMD), LPARAM(0));
        }
        BOOL(1)
    }

    let ctx = MinCtx {
        my_pid: unsafe { GetCurrentProcessId() },
        exclude: exclude_hwnd.unwrap_or(0),
    };
    unsafe {
        let _ = EnumWindows(Some(min_cb), LPARAM(&ctx as *const MinCtx as isize));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowFocusOutcome {
    Focused,
    Minimized,
    BlockedElevated,
}

pub fn is_window_minimized(hwnd: HWND) -> bool {
    unsafe { IsIconic(hwnd).as_bool() }
}

/// Ensures Main Deck stays silently visible as the desktop backdrop (`HWND_BOTTOM`) whenever
/// `desktop_mode` is active, so fast window switches / Win+D NEVER flash the old Windows desktop!
pub fn ensure_desktop_backdrop_visible(imdeck_hwnd: HWND) {
    if imdeck_hwnd.0.is_null() {
        return;
    }
    unsafe {
        if IsIconic(imdeck_hwnd).as_bool() || !IsWindowVisible(imdeck_hwnd).as_bool() {
            let _ = ShowWindow(imdeck_hwnd, SW_SHOWNOACTIVATE);
            if is_pinned_to_bottom() {
                send_to_desktop_bottom(imdeck_hwnd);
            }
        }
    }
}

/// Click-to-toggle single-window focus ("点一下打开，再点一下收起/最小化"):
/// - If `target_val` is ALREADY open (un-minimized) as the active solo app on top of Main Deck, minimizes it cleanly!
/// - Otherwise restores & focuses `target_val` FIRST while keeping Main Deck continuously visible underneath,
///   then minimizes other windows so fast switching NEVER flashes the old Windows desktop!
pub fn toggle_or_focus_external_window_with_backdrop(
    imdeck_hwnd: HWND,
    target_val: isize,
    all_running: &[RunningWindow],
    minimize_others: bool,
) -> WindowFocusOutcome {
    let target = HWND(target_val as *mut _);
    if target.0.is_null() {
        return WindowFocusOutcome::BlockedElevated;
    }
    unsafe {
        ensure_desktop_backdrop_visible(imdeck_hwnd);
        let target_iconic = IsIconic(target).as_bool();
        let other_open_exists = all_running
            .iter()
            .any(|w| w.hwnd != target_val && !w.is_minimized);
        // If user clicked the pill of the ALREADY-open solo window (and Main Deck is pinned beneath it), toggle it closed (minimize) —
        // EXCEPT active games (VALORANT/LoL) which must never be force-minimized!
        if !target_iconic && !other_open_exists && is_pinned_to_bottom() && !is_hwnd_actual_game(target) {
            let _ = ShowWindowAsync(target, SW_MINIMIZE);
            return WindowFocusOutcome::Minimized;
        }
        focus_external_window_core(imdeck_hwnd, target, target_val, target_iconic, all_running, minimize_others)
    }
}

unsafe fn focus_external_window_core(
    imdeck_hwnd: HWND,
    target: HWND,
    target_val: isize,
    target_iconic: bool,
    all_running: &[RunningWindow],
    minimize_others: bool,
) -> WindowFocusOutcome {
        let mut target_pid = 0u32;
        GetWindowThreadProcessId(target, Some(&mut target_pid));
        let _ = AllowSetForegroundWindow(u32::MAX);
        if target_pid != 0 {
            let _ = AllowSetForegroundWindow(target_pid);
        }
        let target_is_game = is_hwnd_actual_game(target);
        // Strip WS_EX_TOPMOST (with SWP_NOACTIVATE) first so ImmersiveDeck KEEPS its foreground lock
        // while transferring activation directly to elevated 0x3000 games like VALORANT!
        // Dropping ImmersiveDeck to HWND_BOTTOM BEFORE activating `target` lets Windows auto-activate a
        // random background 0x2000 window in between, causing UIPI to reject SetForegroundWindow(VALORANT).
        if target_is_game {
            set_dynamic_topmost(imdeck_hwnd, false);
            if target_iconic {
                SwitchToThisWindow(target, true);
                let _ = ShowWindowAsync(target, SW_RESTORE);
            }
            force_foreground(target);
            set_pinned_to_bottom(imdeck_hwnd, true);
            send_to_desktop_bottom(imdeck_hwnd);
            if GetForegroundWindow() != target {
                SwitchToThisWindow(target, true);
                let _ = SetForegroundWindow(target);
            }
        } else {
            set_pinned_to_bottom(imdeck_hwnd, true);
            // Bring target window on screen & focus cleanly above ImmersiveDeck backdrop!
            if target_iconic {
                let _ = ShowWindow(target, SW_RESTORE);
                if IsIconic(target).as_bool() {
                    let _ = ShowWindowAsync(target, SW_RESTORE);
                }
                SwitchToThisWindow(target, true);
            } else {
                let _ = ShowWindow(target, SW_SHOW);
            }
            let _ = SetWindowPos(
                target,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
            let _ = SetWindowPos(
                target,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
            force_foreground(target);
            send_to_desktop_bottom(imdeck_hwnd);
        }

        // Minimize other un-minimized windows AFTER target is already covering the screen (async so busy external apps never stall UI!)
        if minimize_others {
            for w in all_running {
                if w.hwnd != target_val && !w.is_minimized {
                    let other = HWND(w.hwnd as *mut _);
                    if !other.0.is_null() && !is_hwnd_actual_game(other) {
                        let _ = ShowWindowAsync(other, SW_MINIMIZE);
                    }
                }
            }
        }
        if IsIconic(target).as_bool() {
            WindowFocusOutcome::BlockedElevated
        } else {
            WindowFocusOutcome::Focused
        }
}

/// Force-focuses target external window without EVER toggle-minimizing it (used by Win+Tab / Mission Control release-to-activate!).
pub fn focus_external_window_with_backdrop(
    imdeck_hwnd: HWND,
    target_val: isize,
    all_running: &[RunningWindow],
    minimize_others: bool,
) -> bool {
    let target = HWND(target_val as *mut _);
    if target.0.is_null() {
        return false;
    }
    unsafe {
        let target_iconic = IsIconic(target).as_bool();
        focus_external_window_core(imdeck_hwnd, target, target_val, target_iconic, all_running, minimize_others)
            != WindowFocusOutcome::BlockedElevated
    }
}

pub fn focus_external_window(hwnd_val: isize) {
    let hwnd = HWND(hwnd_val as *mut _);
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        force_foreground(hwnd);
    }
}

pub fn close_external_window(hwnd_val: isize) {
    let hwnd = HWND(hwnd_val as *mut _);
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

pub fn show_fullscreen_on_cursor_monitor(hwnd: HWND, bring_to_front: bool) -> (i32, i32, i32, i32) {
    let (x, y, w, h) = cursor_monitor_rect();
    unsafe {
        // 1. Reuse static dark window class brush (#06070b -> BGR 0x000B0706) — zero GDI handle leak!
        let dark_brush = shared_dark_bg_brush();
        let mut frame_changed = false;
        if GetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND) != dark_brush as usize {
            SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, dark_brush);
            frame_changed = true;
            // Apply Win11 DWM border/corner disable once when styling the window class
            let no_border: u32 = 0xFFFFFFFE; // DWMWA_COLOR_NONE
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &no_border as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            let no_round: u32 = DWMWCP_DONOTROUND.0 as u32;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &no_round as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
        }

        // 2. Strip WS_OVERLAPPEDWINDOW / WS_THICKFRAME / WS_CAPTION / WS_BORDER only if style actually differs
        let popup_style = (WS_POPUP.0 | WS_VISIBLE.0 | WS_CLIPCHILDREN.0 | WS_CLIPSIBLINGS.0) as i32;
        if GetWindowLongW(hwnd, GWL_STYLE) != popup_style {
            let _ = SetWindowLongW(hwnd, GWL_STYLE, popup_style);
            frame_changed = true;
        }
        let prev_ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        apply_toolwindow_overlay_style(hwnd);
        if GetWindowLongW(hwnd, GWL_EXSTYLE) != prev_ex {
            frame_changed = true;
        }

        let mut wr = RECT::default();
        let rect_matches = GetWindowRect(hwnd, &mut wr).is_ok()
            && wr.left == x
            && wr.top == y
            && (wr.right - wr.left) == w
            && (wr.bottom - wr.top) == h;
        let swp_frame = if frame_changed {
            SWP_FRAMECHANGED
        } else {
            windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(0)
        };
        let swp_geom = if rect_matches && !frame_changed {
            SWP_NOMOVE | SWP_NOSIZE
        } else {
            windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(0)
        };

        // Brief TOPMOST -> NOTOPMOST lift breaks Windows 11 foreground lock cleanly when waking from background,
        // while immediately clearing TOPMOST so floating HUD / Alt+Tab glass overlays render cleanly ON TOP of ImmersiveDeck!
        PINNED_TO_BOTTOM.store(!bring_to_front, Ordering::Relaxed);
        if bring_to_front {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            if !IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, swp_frame | swp_geom | SWP_SHOWWINDOW);
            let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, x, y, w, h, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
            force_foreground(hwnd);
        } else {
            let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = SetWindowPos(hwnd, HWND_BOTTOM, x, y, w, h, swp_frame | swp_geom | SWP_SHOWWINDOW | SWP_NOACTIVATE);
        }

        let mut cr = windows::Win32::Foundation::RECT::default();
        if GetClientRect(hwnd, &mut cr).is_ok() && (cr.right - cr.left) > 0 && (cr.bottom - cr.top) > 0 {
            return (x, y, cr.right - cr.left, cr.bottom - cr.top);
        }
    }
    (x, y, w, h)
}

pub fn set_dynamic_topmost(hwnd: HWND, topmost: bool) {
    unsafe {
        let z = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let _ = SetWindowPos(hwnd, z, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

#[repr(C)]
struct DwmMargins {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

#[repr(C)]
struct SystemPowerStatusRaw {
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
    system_status_flag: u8,
    battery_life_time: u32,
    battery_full_life_time: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemPowerStatus(lp_system_power_status: *mut SystemPowerStatusRaw) -> i32;
    fn LoadLibraryA(lp_lib_file_name: *const u8) -> isize;
    fn GetProcAddress(h_module: isize, lp_proc_name: *const u8) -> *const std::ffi::c_void;
}

unsafe fn dwm_extend_frame_full(hwnd: HWND) {
    static DWM_EXTEND_FN: OnceLock<Option<usize>> = OnceLock::new();
    let fp_opt = *DWM_EXTEND_FN.get_or_init(|| {
        let h = LoadLibraryA(b"dwmapi.dll\0".as_ptr());
        if h == 0 {
            return None;
        }
        let p = GetProcAddress(h, b"DwmExtendFrameIntoClientArea\0".as_ptr());
        if p.is_null() {
            None
        } else {
            Some(p as usize)
        }
    });
    if let Some(addr) = fp_opt {
        let f: extern "system" fn(HWND, *const DwmMargins) -> i32 = std::mem::transmute(addr);
        let margins = DwmMargins { left: -1, right: -1, top: -1, bottom: -1 };
        let _ = f(hwnd, &margins);
    }
}

unsafe fn imm_get_default_ime_wnd(hwnd: HWND) -> HWND {
    static IMM_FN: OnceLock<Option<usize>> = OnceLock::new();
    let fp_opt = *IMM_FN.get_or_init(|| {
        let h = LoadLibraryA(b"imm32.dll\0".as_ptr());
        if h == 0 {
            return None;
        }
        let p = GetProcAddress(h, b"ImmGetDefaultIMEWnd\0".as_ptr());
        if p.is_null() {
            None
        } else {
            Some(p as usize)
        }
    });
    if let Some(addr) = fp_opt {
        let f: extern "system" fn(HWND) -> HWND = std::mem::transmute(addr);
        f(hwnd)
    } else {
        HWND(std::ptr::null_mut())
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DeckSystemStatus {
    pub is_chinese: bool,
    pub ime_label: String,
    pub battery_pct: Option<i32>,
    pub charging: bool,
    pub dpi_percent: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct LuidRaw {
    low_part: u32,
    high_part: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct DisplayConfigPathSourceInfo {
    adapter_id: LuidRaw,
    id: u32,
    mode_info_idx: u32,
    status_flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct DisplayConfigPathTargetInfo {
    adapter_id: LuidRaw,
    id: u32,
    mode_info_idx: u32,
    output_technology: u32,
    rotation: u32,
    scaling: u32,
    refresh_num: u32,
    refresh_den: u32,
    scan_line_ordering: u32,
    target_available: i32,
    status_flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct DisplayConfigPathInfo {
    source_info: DisplayConfigPathSourceInfo,
    target_info: DisplayConfigPathTargetInfo,
    flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DisplayConfigModeInfo {
    info_type: u32,
    id: u32,
    adapter_id: LuidRaw,
    data: [u8; 48],
}

impl Default for DisplayConfigModeInfo {
    fn default() -> Self {
        Self {
            info_type: 0,
            id: 0,
            adapter_id: LuidRaw::default(),
            data: [0u8; 48],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct DisplayConfigDeviceInfoHeader {
    req_type: i32,
    size: u32,
    adapter_id: LuidRaw,
    id: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct DisplayConfigSourceDpiScaleGet {
    header: DisplayConfigDeviceInfoHeader,
    min_scale_rel: i32,
    cur_scale_rel: i32,
    max_scale_rel: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct DisplayConfigSourceDpiScaleSet {
    header: DisplayConfigDeviceInfoHeader,
    scale_rel: i32,
}

const WINDOWS_DPI_STEPS: &[u32] = &[100, 125, 150, 175, 200, 225, 250, 300, 350, 400];

/// Queries the current live Windows system DPI scaling percentage (e.g. 100, 125, 150).
pub fn get_system_dpi_percent() -> u32 {
    static GET_DPI_FN: OnceLock<Option<usize>> = OnceLock::new();
    unsafe {
        let fp_opt = *GET_DPI_FN.get_or_init(|| {
            let h = LoadLibraryA(b"user32.dll\0".as_ptr());
            if h == 0 {
                return None;
            }
            let p = GetProcAddress(h, b"GetDpiForSystem\0".as_ptr());
            if p.is_null() { None } else { Some(p as usize) }
        });
        if let Some(addr) = fp_opt {
            let f: extern "system" fn() -> u32 = std::mem::transmute(addr);
            let dpi = f();
            if dpi >= 96 {
                return ((dpi as f32 * 100.0 / 96.0).round() as u32).clamp(100, 400);
            }
        }
        let hdc = GetDC(None);
        if !hdc.is_invalid() {
            let logx = windows::Win32::Graphics::Gdi::GetDeviceCaps(hdc, windows::Win32::Graphics::Gdi::LOGPIXELSX);
            let _ = ReleaseDC(None, hdc);
            if logx >= 96 {
                return ((logx as f32 * 100.0 / 96.0).round() as u32).clamp(100, 400);
            }
        }
    }
    100
}

/// Switches Windows display DPI scale (e.g. 100%, 125%, 150%) WITHOUT changing physical resolution or 320Hz refresh rate!
/// Automatically clears Windows' legacy `Win8DpiScaling=1` custom scaling lock if present so 100% takes real effect.
pub fn set_system_dpi_percent(target_pct: u32) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let target_idx = WINDOWS_DPI_STEPS
        .iter()
        .position(|&v| v == target_pct)
        .ok_or_else(|| format!("仅支持系统标准缩放档位：100%、125%、150%、175%、200%（收到 {}%）", target_pct))?
        as i32;

    // Detect whether Windows custom scaling lock (`Win8DpiScaling = 1`) is blocking live DisplayConfig DPI changes!
    let had_custom_lock = std::process::Command::new("reg")
        .args(["query", r"HKCU\Control Panel\Desktop", "/v", "Win8DpiScaling"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("0x1"))
        .unwrap_or(false);

    // Clear legacy custom lock & write matching LogPixels + WindowMetrics AppliedDPI cleanly in HKCU
    let log_pixels = ((target_pct * 96) / 100).to_string();
    let _ = std::process::Command::new("reg")
        .args(["add", r"HKCU\Control Panel\Desktop", "/v", "Win8DpiScaling", "/t", "REG_DWORD", "/d", "0", "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let _ = std::process::Command::new("reg")
        .args(["add", r"HKCU\Control Panel\Desktop", "/v", "LogPixels", "/t", "REG_DWORD", "/d", &log_pixels, "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let _ = std::process::Command::new("reg")
        .args(["add", r"HKCU\Control Panel\Desktop\WindowMetrics", "/v", "AppliedDPI", "/t", "REG_DWORD", "/d", &log_pixels, "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    unsafe {
        let h = LoadLibraryA(b"user32.dll\0".as_ptr());
        if h == 0 {
            return Err("无法加载 user32.dll".into());
        }
        let p_sizes = GetProcAddress(h, b"GetDisplayConfigBufferSizes\0".as_ptr());
        let p_query = GetProcAddress(h, b"QueryDisplayConfig\0".as_ptr());
        let p_get = GetProcAddress(h, b"DisplayConfigGetDeviceInfo\0".as_ptr());
        let p_set = GetProcAddress(h, b"DisplayConfigSetDeviceInfo\0".as_ptr());
        if p_sizes.is_null() || p_query.is_null() || p_get.is_null() || p_set.is_null() {
            return Err("当前 Windows 版本不支持动态 DisplayConfig DPI 切换".into());
        }
        let f_sizes: extern "system" fn(u32, *mut u32, *mut u32) -> i32 = std::mem::transmute(p_sizes);
        let f_query: extern "system" fn(
            u32,
            *mut u32,
            *mut DisplayConfigPathInfo,
            *mut u32,
            *mut DisplayConfigModeInfo,
            *mut std::ffi::c_void,
        ) -> i32 = std::mem::transmute(p_query);
        let f_get: extern "system" fn(*mut DisplayConfigSourceDpiScaleGet) -> i32 = std::mem::transmute(p_get);
        let f_set: extern "system" fn(*const DisplayConfigSourceDpiScaleSet) -> i32 = std::mem::transmute(p_set);

        let mut num_paths = 0u32;
        let mut num_modes = 0u32;
        if f_sizes(2, &mut num_paths, &mut num_modes) != 0 || num_paths == 0 {
            return Err("未检测到活动显示器路径".into());
        }
        let mut paths = vec![DisplayConfigPathInfo::default(); num_paths as usize];
        let mut modes = vec![DisplayConfigModeInfo::default(); num_modes as usize];
        if f_query(
            2,
            &mut num_paths,
            paths.as_mut_ptr(),
            &mut num_modes,
            modes.as_mut_ptr(),
            std::ptr::null_mut(),
        ) != 0
            || num_paths == 0
        {
            return Err("查询显示器配置失败".into());
        }

        let mut applied = 0usize;
        for path in paths.iter().take(num_paths as usize) {
            let mut get_req = DisplayConfigSourceDpiScaleGet {
                header: DisplayConfigDeviceInfoHeader {
                    req_type: -3, // DISPLAYCONFIG_DEVICE_INFO_GET_DPI_SCALE
                    size: std::mem::size_of::<DisplayConfigSourceDpiScaleGet>() as u32,
                    adapter_id: path.source_info.adapter_id,
                    id: path.source_info.id,
                },
                ..Default::default()
            };
            if f_get(&mut get_req) != 0 {
                continue;
            }
            let rec_idx = (-get_req.min_scale_rel).max(0);
            let rel = (target_idx - rec_idx).clamp(get_req.min_scale_rel, get_req.max_scale_rel);
            let set_req = DisplayConfigSourceDpiScaleSet {
                header: DisplayConfigDeviceInfoHeader {
                    req_type: -4, // DISPLAYCONFIG_DEVICE_INFO_SET_DPI_SCALE
                    size: std::mem::size_of::<DisplayConfigSourceDpiScaleSet>() as u32,
                    adapter_id: path.source_info.adapter_id,
                    id: path.source_info.id,
                },
                scale_rel: rel,
            };
            if f_set(&set_req) == 0 {
                applied += 1;
            }
        }
        if applied > 0 {
            if had_custom_lock {
                Ok(format!(
                    "已解除 Windows 自定义 150% 缩放锁定并设为 {}%（2K 舒适比例），注销重登一次 Windows 即可让微信/浏览器全部生效，不影响 320Hz 切游戏！",
                    target_pct
                ))
            } else {
                Ok(format!(
                    "已将全局软件缩放实时切换为 {}%（不改变分辨率与 320Hz 刷新率，游戏秒切零影响）",
                    target_pct
                ))
            }
        } else {
            Err("应用系统 DPI 缩放未成功，请在 Windows 显示设置中调整".into())
        }
    }
}

/// Enumerates ALL `Shell_TrayWnd` and `Shell_SecondaryTrayWnd` windows across monitors,
/// returning `(all_trays, explorer_primary)`.
unsafe fn enumerate_all_windows_trays() -> (Vec<HWND>, Option<HWND>) {
    let primary: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
    let secondary: Vec<u16> = "Shell_SecondaryTrayWnd\0".encode_utf16().collect();
    let mut trays = Vec::new();
    let mut explorer_primary: Option<HWND> = None;
    let mut first_primary: Option<HWND> = None;

    let mut prev = HWND(std::ptr::null_mut());
    loop {
        match FindWindowExW(HWND(std::ptr::null_mut()), prev, PCWSTR(primary.as_ptr()), PCWSTR::null()) {
            Ok(h) if !h.0.is_null() => {
                trays.push(h);
                if first_primary.is_none() {
                    first_primary = Some(h);
                }
                if explorer_primary.is_none() {
                    let mut pid = 0u32;
                    GetWindowThreadProcessId(h, Some(&mut pid));
                    if query_process_exe_stem(pid).as_deref() == Some("explorer") {
                        explorer_primary = Some(h);
                    }
                }
                prev = h;
            }
            _ => break,
        }
    }

    let mut prev2 = HWND(std::ptr::null_mut());
    loop {
        match FindWindowExW(HWND(std::ptr::null_mut()), prev2, PCWSTR(secondary.as_ptr()), PCWSTR::null()) {
            Ok(h) if !h.0.is_null() => {
                trays.push(h);
                prev2 = h;
            }
            _ => break,
        }
    }
    (trays, explorer_primary.or(first_primary))
}


/// Ultra-fast (<0.01ms) guard: if Windows Explorer re-showed Shell_TrayWnd or re-shrank the desktop
/// work area (e.g. after Alt+Tab from a fullscreen game or wake from sleep), hide & reclaim immediately.
pub fn ensure_windows_taskbar_hidden_fast() {
    unsafe {
        let (trays, primary_hwnd) = enumerate_all_windows_trays();
        let mut any_was_visible = false;
        for h in trays {
            if IsWindowVisible(h).as_bool() {
                let _ = ShowWindow(h, SW_HIDE);
                any_was_visible = true;
            }
        }
        // Only re-sync work area when the taskbar actually became visible again (avoid 15s SPI_SETWORKAREA flashes during drags!)
        if any_was_visible {
            sync_workarea_for_taskbar_ext(false, primary_hwnd, true);
        }
    }
}

static SAVED_TASKBAR_APPBAR_STATE: OnceLock<Mutex<Option<isize>>> = OnceLock::new();

/// Refits any currently-maximized (`IsZoomed`) normal windows on the primary monitor
/// so they immediately expand down to cover the reclaimed bottom taskbar area (zero flicker).
unsafe fn refit_maximized_windows_to_workarea(full_rc: RECT) {
    struct Ctx {
        my_pid: u32,
        full: RECT,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &*(lparam.0 as *const Ctx);
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || !IsZoomed(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == ctx.my_pid {
            return BOOL(1);
        }
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_err() {
            return BOOL(1);
        }
        let on_monitor = wr.left >= ctx.full.left - 32 && wr.right <= ctx.full.right + 32;
        let gap = ctx.full.bottom - wr.bottom;
        if on_monitor && gap > 6 && gap <= 120 {
            let new_w = wr.right - wr.left;
            let new_h = (ctx.full.bottom - wr.top).max(wr.bottom - wr.top);
            let _ = SetWindowPos(
                hwnd,
                None,
                wr.left,
                wr.top,
                new_w,
                new_h,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE | SWP_FRAMECHANGED,
            );
        }
        BOOL(1)
    }
    let ctx = Ctx {
        my_pid: GetCurrentProcessId(),
        full: full_rc,
    };
    let _ = EnumWindows(Some(cb), LPARAM(&ctx as *const Ctx as isize));
}

/// Syncs Windows 11 taskbar AppBar state (`SHAppBarMessage(ABM_SETSTATE)`) + desktop work area:
/// - Hidden taskbar => switch Shell_TrayWnd to `ABS_AUTOHIDE` so Explorer releases the 48–72px bottom
///   work-area reservation and EVERY maximized window covers 100% of the screen edge-to-edge, then keep `SW_HIDE`.
/// - Visible taskbar => restore the original AppBar state cleanly so the taskbar reserves its space again.
unsafe fn sync_workarea_for_taskbar(taskbar_visible: bool, primary_tray: Option<HWND>) {
    sync_workarea_for_taskbar_ext(taskbar_visible, primary_tray, true);
}

unsafe fn sync_workarea_for_taskbar_ext(
    taskbar_visible: bool,
    primary_tray: Option<HWND>,
    broadcast_change: bool,
) {
    let Some(h_tray) = primary_tray else {
        return;
    };
    let state_store = SAVED_TASKBAR_APPBAR_STATE.get_or_init(|| Mutex::new(None));
    let mut abd = APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: h_tray,
        ..Default::default()
    };
    let cur_ab_state = SHAppBarMessage(ABM_GETSTATE, &mut abd) as isize;
    let is_autohide = (cur_ab_state & (ABS_AUTOHIDE as isize)) != 0;

    if !taskbar_visible {
        if !is_autohide {
            if let Ok(mut g) = state_store.lock() {
                if g.is_none() {
                    *g = Some(cur_ab_state);
                }
            }
            abd.lParam = LPARAM(ABS_AUTOHIDE as isize);
            let _ = SHAppBarMessage(ABM_SETSTATE, &mut abd);
            // Re-hide immediately in case Explorer briefly showed Shell_TrayWnd during ABM_SETSTATE
            let _ = ShowWindow(h_tray, SW_HIDE);
        }
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            if mi.rcWork != mi.rcMonitor {
                let mut target = mi.rcMonitor;
                let flags = if !is_autohide || broadcast_change {
                    SPIF_SENDCHANGE
                } else {
                    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)
                };
                let _ = SystemParametersInfoW(
                    SPI_SETWORKAREA,
                    0,
                    Some(&mut target as *mut RECT as *mut std::ffi::c_void),
                    flags,
                );
            }
            if !is_autohide {
                refit_maximized_windows_to_workarea(mi.rcMonitor);
            }
        }
    } else {
        let orig = state_store.lock().ok().and_then(|mut g| g.take()).unwrap_or(0);
        if is_autohide && (orig & (ABS_AUTOHIDE as isize)) == 0 {
            abd.lParam = LPARAM(orig);
            let _ = SHAppBarMessage(ABM_SETSTATE, &mut abd);
        }
    }
}

/// Hides or restores the Windows taskbar (`Shell_TrayWnd` + secondary monitor taskbars) cleanly
/// and reclaims/restores the desktop work area (`SPI_SETWORKAREA`) so maximized windows fill 100% edge-to-edge!
pub fn set_windows_taskbar_visible(visible: bool) {
    let cmd = if visible { SW_SHOW } else { SW_HIDE };
    unsafe {
        let (trays, primary_hwnd) = enumerate_all_windows_trays();
        for h in trays {
            let _ = ShowWindow(h, cmd);
        }
        sync_workarea_for_taskbar(visible, primary_hwnd);
    }
}

/// Dismisses Windows Start Menu / Search Flyout quietly if it began opening on a bare Win tap.
pub fn dismiss_windows_start_menu_if_open() {
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.0.is_null() {
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if let Some(stem) = query_process_exe_stem(pid) {
                if matches!(stem.as_str(), "startmenuexperiencehost" | "searchhost" | "shellexperiencehost") {
                    keybd_event(0x1B, 0, KEYBD_EVENT_FLAGS(0), 0); // VK_ESCAPE
                    keybd_event(0x1B, 0, KEYEVENTF_KEYUP, 0);
                    let _ = ShowWindow(fg, SW_HIDE);
                    return;
                }
            }
        }
        // Fallback: check cheap GetClassNameW FIRST before DwmGetWindowAttribute/OpenProcess!
        unsafe extern "system" fn hide_start_cb(hwnd: HWND, _lparam: LPARAM) -> BOOL {
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let mut cbuf = [0u16; 64];
            let cn = GetClassNameW(hwnd, &mut cbuf);
            if cn <= 0 {
                return BOOL(1);
            }
            let cls = String::from_utf16_lossy(&cbuf[..cn as usize]);
            if !matches!(
                cls.as_str(),
                "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow"
            ) {
                return BOOL(1);
            }
            let mut cloaked: u32 = 0;
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut _,
                std::mem::size_of::<u32>() as u32,
            )
            .is_ok()
                && cloaked != 0
            {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if let Some(stem) = query_process_exe_stem(pid) {
                if matches!(stem.as_str(), "startmenuexperiencehost" | "searchhost") {
                    let _ = PostMessageW(hwnd, 0x0006 /* WM_ACTIVATE */, WPARAM(0), LPARAM(0));
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
            BOOL(1)
        }
        let _ = EnumWindows(Some(hide_start_cb), LPARAM(0));
    }
}

/// Detects whether Windows 10/11 native `Win + Tab` Task View is currently open or foreground
/// (including Windows 11 24H2/25H2 `ShellHost.exe` / `explorer.exe` `Windows.UI.Core.CoreWindow`
/// titled `DesktopWindowXamlSource` and `MultitaskingViewFrame` / `XamlExplorerHostIslandWindow`).
/// Deliberately excludes `ShellExperienceHost` so Quick Settings / Notification Center never false-trigger!
fn find_open_windows_task_view_hwnd(ignore_hwnd: HWND) -> Option<HWND> {
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.0.is_null() && fg != ignore_hwnd {
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if let Some(stem) = query_process_exe_stem(pid) {
                if matches!(stem.as_str(), "explorer" | "shellhost") {
                    let mut cbuf = [0u16; 128];
                    let cn = GetClassNameW(fg, &mut cbuf);
                    if cn > 0 {
                        let cls = String::from_utf16_lossy(&cbuf[..cn as usize]);
                        if matches!(
                            cls.as_str(),
                            "MultitaskingViewFrame"
                                | "XamlExplorerHostIslandWindow"
                                | "Windows.UI.Core.CoreWindow"
                                | "ApplicationManager_DesktopShellWindow"
                        ) {
                            return Some(fg);
                        }
                    }
                }
            }
        }
        let mut found: isize = 0;
        unsafe extern "system" fn probe_tv_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            // Check class name FIRST (zero DWM IPC / OpenProcess for 99% of normal windows!)
            let mut cbuf = [0u16; 96];
            let cn = GetClassNameW(hwnd, &mut cbuf);
            if cn <= 0 {
                return BOOL(1);
            }
            let cls = String::from_utf16_lossy(&cbuf[..cn as usize]);
            let is_direct_cls = matches!(
                cls.as_str(),
                "MultitaskingViewFrame" | "XamlExplorerHostIslandWindow"
            );
            if !is_direct_cls && cls != "Windows.UI.Core.CoreWindow" {
                return BOOL(1);
            }
            let mut cloaked: u32 = 0;
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut _,
                std::mem::size_of::<u32>() as u32,
            )
            .is_ok()
                && cloaked != 0
            {
                return BOOL(1);
            }
            let mut is_win11_core = false;
            if !is_direct_cls && cls == "Windows.UI.Core.CoreWindow" {
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if matches!(
                    query_process_exe_stem(pid).as_deref(),
                    Some("explorer" | "shellhost")
                ) {
                    let mut tbuf = [0u16; 128];
                    let tn = GetWindowTextW(hwnd, &mut tbuf);
                    let title = if tn > 0 {
                        String::from_utf16_lossy(&tbuf[..tn as usize])
                    } else {
                        String::new()
                    };
                    let tl = title.to_lowercase();
                    if tl.contains("desktopwindowxamlsource")
                        || tl.contains("task view")
                        || title.contains("任务视图")
                    {
                        is_win11_core = true;
                    }
                }
            }
            if is_direct_cls || is_win11_core {
                let ptr = lparam.0 as *mut isize;
                *ptr = hwnd.0 as isize;
                return BOOL(0);
            }
            BOOL(1)
        }
        let _ = EnumWindows(Some(probe_tv_cb), LPARAM(&mut found as *mut isize as isize));
        if found != 0 {
            Some(HWND(found as *mut _))
        } else {
            None
        }
    }
}

pub fn is_win_tab_physically_down() -> bool {
    unsafe {
        is_win_key_physically_down() && ((GetAsyncKeyState(VK_TAB_U16 as i32) as u16 & 0x8000) != 0)
    }
}

pub fn is_windows_task_view_open(ignore_hwnd: HWND) -> bool {
    find_open_windows_task_view_hwnd(ignore_hwnd).is_some()
}

/// Decodes a `data:image/...;base64,...` URL into `(extension, raw_bytes)`.
pub fn decode_base64_data_url(data_url: &str) -> Result<(String, Vec<u8>), String> {
    let comma = data_url.find(',').ok_or_else(|| "无效的图片数据格式".to_string())?;
    let header = &data_url[..comma];
    let b64 = data_url[comma + 1..].trim();
    let ext = if header.contains("image/png") {
        "png"
    } else if header.contains("image/webp") {
        "webp"
    } else {
        "jpg"
    };
    let mut out = Vec::with_capacity((b64.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for byte in b64.bytes() {
        let val = match byte {
            b'A'..=b'Z' => (byte - b'A') as u32,
            b'a'..=b'z' => (byte - b'a' + 26) as u32,
            b'0'..=b'9' => (byte - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return Err("Base64 图片内容包含非法字符".into()),
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    if out.is_empty() {
        return Err("图片内容为空".into());
    }
    Ok((ext.to_string(), out))
}

/// Sets the current user's Windows 11 Lock Screen (`Win + L`) wallpaper natively via WinRT
/// `Windows.System.UserProfile.LockScreen.SetImageFileAsync` — zero UAC / admin privileges required.
/// Supports BOTH image files (JPG/PNG/BMP) and live video wallpapers (MP4/WEBM/MOV, auto-extracting a crisp frame via WinRT).
pub fn set_windows_lockscreen_wallpaper(src_path: &Path, data_dir: &Path) -> Result<String, String> {
    if !src_path.is_file() {
        return Err("找不到所选壁纸文件".into());
    }
    let ext = src_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "jpg".into());
    let is_video = matches!(ext.as_str(), "mp4" | "webm" | "mov" | "mkv");
    if !is_video && !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "bmp") {
        return Err("Windows 系统锁屏仅支持 JPG / PNG / BMP 图片或 MP4 视频壁纸".into());
    }
    let assets = data_dir.join("assets");
    let _ = std::fs::create_dir_all(&assets);
    let dest = if is_video {
        assets.join("lockscreen_active.jpg")
    } else {
        assets.join(format!("lockscreen_active.{}", if ext == "jpeg" { "jpg" } else { &ext }))
    };
    if !is_video && src_path != dest {
        std::fs::copy(src_path, &dest).map_err(|e| format!("复制锁屏壁纸失败: {}", e))?;
    }
    let src_str = src_path.to_string_lossy().replace('\'', "''");
    let dest_str = dest.to_string_lossy().replace('\'', "''");
    let ps_script = if is_video {
        format!(
            concat!(
                "$ErrorActionPreference='Stop';",
                "Add-Type -AssemblyName System.Runtime.WindowsRuntime;",
                "[Windows.System.UserProfile.LockScreen, Windows.System.UserProfile, ContentType = WindowsRuntime] | Out-Null;",
                "[Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime] | Out-Null;",
                "[Windows.Storage.FileProperties.ThumbnailMode, Windows.Storage.FileProperties, ContentType = WindowsRuntime] | Out-Null;",
                "[Windows.Storage.FileProperties.ThumbnailOptions, Windows.Storage.FileProperties, ContentType = WindowsRuntime] | Out-Null;",
                "$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {{ $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' }})[0];",
                "$asTaskAction = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {{ $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncAction' }})[0];",
                "$opSrc = [Windows.Storage.StorageFile]::GetFileFromPathAsync('{}');",
                "$srcFile = $asTaskGeneric.MakeGenericMethod([Windows.Storage.StorageFile]).Invoke($null, @($opSrc)).GetAwaiter().GetResult();",
                "$opThumb = $srcFile.GetThumbnailAsync([Windows.Storage.FileProperties.ThumbnailMode]::SingleItem, 1600, [Windows.Storage.FileProperties.ThumbnailOptions]::ResizeThumbnail);",
                "$thumb = $asTaskGeneric.MakeGenericMethod([Windows.Storage.FileProperties.StorageItemThumbnail]).Invoke($null, @($opThumb)).GetAwaiter().GetResult();",
                "$ns = [System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($thumb);",
                "$fs = [System.IO.File]::Create('{}');",
                "$ns.CopyTo($fs); $fs.Close(); $ns.Close();",
                "$opImg = [Windows.Storage.StorageFile]::GetFileFromPathAsync('{}');",
                "$imgFile = $asTaskGeneric.MakeGenericMethod([Windows.Storage.StorageFile]).Invoke($null, @($opImg)).GetAwaiter().GetResult();",
                "$opSet = [Windows.System.UserProfile.LockScreen]::SetImageFileAsync($imgFile);",
                "$asTaskAction.Invoke($null, @($opSet)).GetAwaiter().GetResult();"
            ),
            src_str, dest_str, dest_str
        )
    } else {
        format!(
            concat!(
                "$ErrorActionPreference='Stop';",
                "Add-Type -AssemblyName System.Runtime.WindowsRuntime;",
                "[Windows.System.UserProfile.LockScreen, Windows.System.UserProfile, ContentType = WindowsRuntime] | Out-Null;",
                "[Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime] | Out-Null;",
                "$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {{ $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' }})[0];",
                "$asTaskAction = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {{ $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncAction' }})[0];",
                "$opFile = [Windows.Storage.StorageFile]::GetFileFromPathAsync('{}');",
                "$tFile = $asTaskGeneric.MakeGenericMethod([Windows.Storage.StorageFile]).Invoke($null, @($opFile));",
                "$file = $tFile.GetAwaiter().GetResult();",
                "$opSet = [Windows.System.UserProfile.LockScreen]::SetImageFileAsync($file);",
                "$tSet = $asTaskAction.Invoke($null, @($opSet));",
                "$tSet.GetAwaiter().GetResult();"
            ),
            dest_str
        )
    };
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps_script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("调用系统锁屏接口失败: {}", e))?;
    if out.status.success() {
        Ok(dest.to_string_lossy().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            "系统锁屏壁纸设置未生效".into()
        } else {
            format!("设置锁屏失败: {}", stderr.chars().take(120).collect::<String>())
        })
    }
}

pub fn describe_foreground_window() -> String {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return "none".into();
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        let stem = query_process_exe_stem(pid).unwrap_or_else(|| "?".into());
        let mut cbuf = [0u16; 128];
        let cn = GetClassNameW(fg, &mut cbuf);
        let cls = if cn > 0 {
            String::from_utf16_lossy(&cbuf[..cn as usize])
        } else {
            String::new()
        };
        let mut tbuf = [0u16; 128];
        let tn = GetWindowTextW(fg, &mut tbuf);
        let title = if tn > 0 {
            String::from_utf16_lossy(&tbuf[..tn as usize])
        } else {
            String::new()
        };
        format!("hwnd={} proc={}({}) cls='{}' title='{}'", fg.0 as isize, stem, pid, cls, title)
    }
}

pub fn is_win_key_physically_down() -> bool {
    unsafe {
        ((GetAsyncKeyState(VK_LWIN_U16 as i32) as u16 & 0x8000) != 0)
            || ((GetAsyncKeyState(VK_RWIN_U16 as i32) as u16 & 0x8000) != 0)
    }
}

/// Immediately dismisses Windows 10/11 native `Win + Tab` Task View cleanly when Task View holds focus:
/// - Releases logical `VK_LWIN`/`VK_RWIN`/`VK_TAB` BEFORE sending `VK_ESCAPE` so Windows receives pure `Escape`
///   instead of `Win+Esc` (Magnifier)!
/// - NEVER sends global `VK_ESCAPE` if `ignore_hwnd` (Main Deck) already holds focus!
pub fn dismiss_windows_task_view_if_open(ignore_hwnd: HWND) -> bool {
    let Some(tv_hwnd) = find_open_windows_task_view_hwnd(ignore_hwnd) else {
        return false;
    };
    unsafe {
        let fg = GetForegroundWindow();
        if fg == ignore_hwnd {
            return false;
        }
        if (GetAsyncKeyState(VK_LWIN_U16 as i32) as u16 & 0x8000) != 0 {
            keybd_event(VK_LWIN_U16 as u8, 0, KEYEVENTF_KEYUP, 0);
        }
        if (GetAsyncKeyState(VK_RWIN_U16 as i32) as u16 & 0x8000) != 0 {
            keybd_event(VK_RWIN_U16 as u8, 0, KEYEVENTF_KEYUP, 0);
        }
        if (GetAsyncKeyState(VK_TAB_U16 as i32) as u16 & 0x8000) != 0 {
            keybd_event(VK_TAB_U16 as u8, 0, KEYEVENTF_KEYUP, 0);
        }
        if fg != tv_hwnd {
            let _ = SetForegroundWindow(tv_hwnd);
        }
        keybd_event(0x1B, 0, KEYBD_EVENT_FLAGS(0), 0); // VK_ESCAPE
        keybd_event(0x1B, 0, KEYEVENTF_KEYUP, 0);
        true
    }
}

fn query_process_exe_stem(pid: u32) -> Option<String> {
    query_process_exe_cached(pid).and_then(|(_, stem)| {
        if stem.is_empty() {
            None
        } else {
            Some(stem)
        }
    })
}

/// Queries live Windows IME state (`is_chinese`, `"中"` or `"EN"`) + battery status for Main Deck's top status bar.
pub fn query_deck_system_status() -> DeckSystemStatus {
    let (is_chinese, ime_label) = unsafe {
        let fg = GetForegroundWindow();
        let tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let hkl = GetKeyboardLayout(tid);
        let lang_id = (hkl.0 as usize) & 0xFFFF;
        let is_zh_layout = lang_id == 0x0804 || lang_id == 0x0404 || lang_id == 0x0C04;
        if !is_zh_layout {
            (false, "EN")
        } else {
            let ime_wnd = imm_get_default_ime_wnd(fg);
            if !ime_wnd.0.is_null() {
                let mut mode: usize = 0;
                // WM_IME_CONTROL = 0x0283, IMC_GETCONVERSIONMODE = 0x0001
                let _ = SendMessageTimeoutW(
                    ime_wnd,
                    0x0283,
                    WPARAM(0x0001),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    60,
                    Some(&mut mode),
                );
                // IME_CMODE_NATIVE = 0x0001
                if (mode & 0x0001) != 0 {
                    (true, "中")
                } else {
                    (false, "EN")
                }
            } else {
                (true, "中")
            }
        }
    };

    let (battery_pct, charging) = unsafe {
        let mut st = SystemPowerStatusRaw {
            ac_line_status: 1,
            battery_flag: 0,
            battery_life_percent: 100,
            system_status_flag: 0,
            battery_life_time: 0,
            battery_full_life_time: 0,
        };
        if GetSystemPowerStatus(&mut st) != 0 && st.battery_life_percent <= 100 {
            (Some(st.battery_life_percent as i32), st.ac_line_status == 1)
        } else {
            (None, true)
        }
    };

    DeckSystemStatus {
        is_chinese,
        ime_label: ime_label.to_string(),
        battery_pct,
        charging,
        dpi_percent: get_system_dpi_percent(),
    }
}

/// Toggles Chinese / English IME mode natively (works for Microsoft Pinyin, Sogou, WeType, etc.).
pub fn toggle_ime_chinese_english(force_chinese: Option<bool>) -> DeckSystemStatus {
    unsafe {
        let fg = GetForegroundWindow();
        let ime_wnd = imm_get_default_ime_wnd(fg);
        let cur = query_deck_system_status();
        let target_zh = force_chinese.unwrap_or(!cur.is_chinese);
        if !ime_wnd.0.is_null() {
            let mut mode: usize = 0;
            let _ = SendMessageTimeoutW(
                ime_wnd,
                0x0283,
                WPARAM(0x0001),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                60,
                Some(&mut mode),
            );
            let next_mode = if target_zh { mode | 0x0001 } else { mode & !0x0001 };
            // IMC_SETCONVERSIONMODE = 0x0002
            let mut res: usize = 0;
            let _ = SendMessageTimeoutW(
                ime_wnd,
                0x0283,
                WPARAM(0x0002),
                LPARAM(next_mode as isize),
                SMTO_ABORTIFHUNG,
                60,
                Some(&mut res),
            );
        }
        let after = query_deck_system_status();
        if after.is_chinese != target_zh {
            keybd_event(0xA0, 0, KEYBD_EVENT_FLAGS(0), 0); // VK_LSHIFT
            keybd_event(0xA0, 0, KEYEVENTF_KEYUP, 0);
            std::thread::sleep(std::time::Duration::from_millis(35));
            let mut st = query_deck_system_status();
            st.is_chinese = target_zh;
            st.ime_label = if target_zh { "中".to_string() } else { "EN".to_string() };
            return st;
        }
        after
    }
}

static STYLED_OVERLAY_HWNDS: OnceLock<Mutex<std::collections::HashSet<isize>>> = OnceLock::new();

/// Strips ALL native borders, shadows, and DWM 1px hairlines from a transparent topmost overlay window.
pub fn apply_transparent_topmost_overlay_style(hwnd: HWND, no_activate: bool) {
    unsafe {
        let already_styled = STYLED_OVERLAY_HWNDS
            .get_or_init(|| Mutex::new(std::collections::HashSet::new()))
            .lock()
            .map(|mut s| !s.insert(hwnd.0 as isize))
            .unwrap_or(false);

        if !already_styled {
            let no_border: u32 = 0xFFFFFFFE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &no_border as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            let no_round: u32 = DWMWCP_DONOTROUND.0 as u32;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &no_round as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            let ncrp: u32 = DWMNCRP_DISABLED.0 as u32;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_NCRENDERING_POLICY,
                &ncrp as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );

            let _ = SetWindowTextW(hwnd, PCWSTR::from_raw([0u16].as_ptr()));
            let _ = SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, 0);
            dwm_extend_frame_full(hwnd);
        }

        let popup_style = (WS_POPUP.0 | WS_CLIPCHILDREN.0 | WS_CLIPSIBLINGS.0) as i32;
        if GetWindowLongW(hwnd, GWL_STYLE) != popup_style {
            let _ = SetWindowLongW(hwnd, GWL_STYLE, popup_style);
        }

        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let mut next_ex = (ex
            & !((WS_EX_APPWINDOW.0
                | WS_EX_WINDOWEDGE.0
                | WS_EX_CLIENTEDGE.0
                | WS_EX_DLGMODALFRAME.0) as i32))
            | ((WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0) as i32);
        if no_activate {
            next_ex |= WS_EX_NOACTIVATE.0 as i32;
        }
        if ex != next_ex {
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, next_ex);
        }
    }
}

/// Shows the frameless transparent system-topmost Voice Overlay centered on the active monitor
/// directly OVER games or videos without switching screens! Supports custom `offset_y` nudging.
pub fn show_voice_overlay_centered(hwnd: HWND, offset_y: i32) -> (i32, i32) {
    let (mx, my, mw, mh) = cursor_monitor_rect();
    let ow = ((mw as f32 * 0.44).round() as i32).clamp(620, 860);
    let oh = ((mh as f32 * 0.42).round() as i32).clamp(360, 480);
    let ox = mx + (mw - ow) / 2;
    let base_y = my + ((mh - oh) as f32 * 0.44).round() as i32;
    let oy = (base_y + offset_y).clamp(my + 24, my + (mh - oh - 24).max(24));
    unsafe {
        apply_transparent_topmost_overlay_style(hwnd, true);
        // 100% Mouse Click-Through & Zero-Focus-Steal: user can click/scroll straight through the floating voice HUD!
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let _ = SetWindowLongW(
            hwnd,
            GWL_EXSTYLE,
            ex | ((WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) as i32),
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            ox,
            oy,
            ow,
            oh,
            SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        );
        dwm_extend_frame_full(hwnd);
    }
    (ow, oh)
}

pub fn compute_top_hud_rect(mon: (i32, i32, i32, i32), offset_x: i32, offset_y: i32) -> (i32, i32, i32, i32) {
    let (mx, my, mw, mh) = mon;
    let scale = (mw as f32 / 1920.0).clamp(1.0, 1.55);
    let max_w = (440.0 * scale).round() as i32;
    let max_h = (260.0 * scale).round() as i32;
    let hw = ((mw as f32 * 0.24).round() as i32).clamp(330, max_w.max(440));
    let hh = ((mh as f32 * 0.24).round() as i32).clamp(180, max_h.max(260));
    let scaled_ox = if (mw - 1920).abs() <= 40 {
        offset_x
    } else {
        (offset_x as f32 * scale).round() as i32
    };
    let scaled_oy = if (mw - 1920).abs() <= 40 {
        offset_y
    } else {
        (offset_y as f32 * scale).round() as i32
    };
    let clamped_x = scaled_ox.clamp(8, (mw - hw - 16).max(8));
    let clamped_y = scaled_oy.clamp(12, (mh - hh - 40).max(12));
    let hx = mx + mw - hw - clamped_x;
    let hy = my + clamped_y;
    (hx, hy, hw, hh)
}

/// Anchors the frameless transparent Top-Right Cyber Task HUD at system topmost level (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`),
/// 100% mouse click-through so it NEVER blocks minimize/maximize/close buttons on Antigravity or any other window, and ZERO white DWM bar!
pub fn show_top_hud_overlay_top_right(hwnd: HWND, offset_x: i32, offset_y: i32) -> (i32, i32) {
    let (hx, hy, hw, hh) = compute_top_hud_rect(cursor_monitor_rect(), offset_x, offset_y);
    unsafe {
        apply_transparent_topmost_overlay_style(hwnd, true);
        // 100% Mouse Click-Through + Layered Per-Pixel Alpha -> NEVER blocks window buttons & ZERO white DWM top strip!
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let _ = SetWindowLongW(
            hwnd,
            GWL_EXSTYLE,
            ex | ((WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) as i32),
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            hx,
            hy,
            hw,
            hh,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
        dwm_extend_frame_full(hwnd);
    }
    (hw, hh)
}

pub fn compute_side_cards_rect(mon: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (mx, my, mw, mh) = mon;
    let scale = (mw as f32 / 1920.0).clamp(1.0, 1.35);
    // Tight yet shadow-safe transparent gutter around the 3D right-edge cards:
    // drop-shadows fade to 0% alpha inside HWND edges (zero grey frame!) without blocking clicks on underlying apps!
    let w = (274.0 * scale).round() as i32;
    let h = (452.0 * scale).round().min((mh - 96).max(340) as f32) as i32;
    let x = mx + mw - w - (4.0 * scale).round() as i32;
    let y = my + ((mh - h) / 2).max(28);
    (x, y, w, h)
}

/// Anchors the frameless transparent Right-Edge 3D Floating Cards overlay at system topmost level
/// (`WS_EX_LAYERED | WS_EX_NOACTIVATE | HWND_TOPMOST`) so it floats above normal desktop apps (and auto-hides in games!).
pub fn show_side_cards_overlay_right_edge(hwnd: HWND) -> (i32, i32) {
    let (sx, sy, sw, sh) = compute_side_cards_rect(cursor_monitor_rect());
    unsafe {
        apply_transparent_topmost_overlay_style(hwnd, true);
        // WS_EX_LAYERED switches to pure per-pixel DirectComposition alpha — permanently eliminates the
        // Windows 11 grey translucent DWM glass frame/border visible over dark Home wallpapers!
        // (Keep WITHOUT WS_EX_TRANSPARENT so cards stay clickable, hoverable, and wheel-scrollable!)
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let target_ex = (ex & !(WS_EX_TRANSPARENT.0 as i32))
            | ((WS_EX_LAYERED.0 | WS_EX_NOACTIVATE.0) as i32);
        if ex != target_ex {
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, target_ex);
        }
        // Explicitly disable Win11 DWM system backdrop (DWMSBT_NONE = 1) so DWM never paints a grey sheet.
        let no_backdrop: u32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(38),
            &no_backdrop as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            sx,
            sy,
            sw,
            sh,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
        dwm_extend_frame_full(hwnd);
    }
    (sw, sh)
}

pub fn hide_overlay_window(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

/// Shows the fullscreen topmost Screenshot Studio overlay aligned to exact physical monitor coordinates
/// and acquires keyboard focus so ESC / Enter / Ctrl+Z / tool hotkeys respond immediately.
/// CRITICAL: Never attach `GetShellWindow()` (Progman) as `GWLP_HWNDPARENT` here — Progman-owned
/// windows are trapped in the desktop Z-band behind normal apps!
pub fn show_screenshot_overlay_fullscreen(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        let cur_parent = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GWLP_HWNDPARENT,
        );
        if cur_parent != 0 {
            let _ = SetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_HWNDPARENT,
                0,
            );
        }
        let popup_style = (WS_POPUP.0 | WS_CLIPCHILDREN.0 | WS_CLIPSIBLINGS.0) as i32;
        if GetWindowLongW(hwnd, GWL_STYLE) != popup_style {
            let _ = SetWindowLongW(hwnd, GWL_STYLE, popup_style);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let top_ex = (ex
            & !((WS_EX_APPWINDOW.0
                | WS_EX_WINDOWEDGE.0
                | WS_EX_CLIENTEDGE.0
                | WS_EX_DLGMODALFRAME.0) as i32))
            | ((WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0) as i32);
        if ex != top_ex {
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, top_ex);
        }
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = BringWindowToTop(hwnd);
        force_foreground(hwnd);
    }
}

/// Shows a frameless transparent topmost Pin-to-Screen sticker at `(x, y, w, h)`.
pub fn show_pin_window_at(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        apply_transparent_topmost_overlay_style(hwnd, false);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
        dwm_extend_frame_full(hwnd);
    }
}

/// Resizes a floating Pin sticker around its visual center (mouse-wheel zoom).
pub fn resize_pin_window_centered(hwnd: HWND, new_w: i32, new_h: i32) -> (i32, i32) {
    let w = new_w.clamp(80, 2400);
    let h = new_h.clamp(60, 1600);
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_ok() {
            let cx = (r.left + r.right) / 2;
            let cy = (r.top + r.bottom) / 2;
            let nx = cx - w / 2;
            let ny = cy - h / 2;
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                nx,
                ny,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
    (w, h)
}

/// Applies Windows 11 native DWM dark immersive titlebar (`#0B0E12` obsidian caption + crisp light text)
/// to an external window (such as Edge `--app` WebHID driver / Gemini Ultra / 4K Cinema windows).
pub fn apply_dark_immersive_titlebar(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        if !IsWindow(hwnd).as_bool() {
            return;
        }
        let dark_mode: u32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(20), // DWMWA_USE_IMMERSIVE_DARK_MODE
            &dark_mode as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let caption_color: u32 = 0x0012_0E0B; // COLORREF 0x00BBGGRR -> #0B0E12 obsidian
        let _ = DwmSetWindowAttribute(
            hwnd,
            windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(35), // DWMWA_CAPTION_COLOR
            &caption_color as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let text_color: u32 = 0x00FC_FAF8; // #F8FAFC crisp off-white
        let _ = DwmSetWindowAttribute(
            hwnd,
            windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(36), // DWMWA_TEXT_COLOR
            &text_color as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let border_color: u32 = 0x0026_1C16; // #161C26 subtle dark border
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_color as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = SetWindowPos(
            hwnd,
            HWND::default(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

/// Lists all currently visible top-level Microsoft Edge (`msedge.exe`) window HWNDs.
pub fn snapshot_visible_edge_hwnds() -> Vec<isize> {
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != 0 {
            if let Some(exe) = query_process_exe(pid) {
                let stem = Path::new(&exe)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                if stem.eq_ignore_ascii_case("msedge") {
                    let list = &mut *(lparam.0 as *mut Vec<isize>);
                    list.push(hwnd.0 as isize);
                }
            }
        }
        BOOL(1)
    }
    let mut out = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut out as *mut Vec<isize> as isize));
    }
    out
}

/// Watches briefly for a newly spawned Edge `--app` window (not in `prev_hwnds`) and applies
/// Windows 11 dark immersive titlebar chrome so WebHID driver / Gemini Ultra / 4K Cinema windows
/// blend seamlessly without a harsh white top bar.
pub fn spawn_dark_titlebar_watcher_for_new_edge(prev_hwnds: Vec<isize>) {
    std::thread::spawn(move || {
        let started = Instant::now();
        let mut styled: Vec<isize> = Vec::new();
        while started.elapsed() < std::time::Duration::from_secs(4) {
            let cur = snapshot_visible_edge_hwnds();
            for h in cur {
                if !prev_hwnds.contains(&h) && !styled.contains(&h) {
                    apply_dark_immersive_titlebar(HWND(h as *mut _));
                    styled.push(h);
                }
            }
            if !styled.is_empty() {
                // Re-apply once after Edge finishes initial navigation/maximize so caption color sticks
                std::thread::sleep(std::time::Duration::from_millis(380));
                for &h in &styled {
                    apply_dark_immersive_titlebar(HWND(h as *mut _));
                }
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(65));
        }
    });
}

static OS_MOVESIZE_ACTIVE: AtomicBool = AtomicBool::new(false);
static WIN_EVENT_ON_CHANGED: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static WIN_EVENT_ON_DRAG: OnceLock<Box<dyn Fn(bool) + Send + Sync>> = OnceLock::new();
static WIN_EVENT_LAST_FIRE_MS: AtomicU64 = AtomicU64::new(0);
static WIN_EVENT_WAKE: OnceLock<(Mutex<u64>, std::sync::Condvar)> = OnceLock::new();

#[link(name = "user32")]
extern "system" {
    fn SetWinEventHook(
        event_min: u32,
        event_max: u32,
        hmod_win_event_proc: isize,
        pfn_win_event_proc: unsafe extern "system" fn(isize, u32, HWND, i32, i32, u32, u32),
        id_process: u32,
        id_thread: u32,
        dw_flags: u32,
    ) -> isize;
    fn UnhookWinEvent(h_win_event_hook: isize) -> i32;
}

/// Returns `true` when the OS pushed `EVENT_SYSTEM_MOVESIZESTART` (works across Admin/UIPI apps like WeGame!).
pub fn is_os_window_movesize_active() -> bool {
    OS_MOVESIZE_ACTIVE.load(Ordering::Relaxed)
}

#[inline]
fn notify_window_lifecycle_changed_fast() {
    let now = raw_monotonic_ms();
    let prev = WIN_EVENT_LAST_FIRE_MS.load(Ordering::Relaxed);
    // Leading-edge <0.1ms instant dispatch: first OS event fires immediately with ZERO sleep!
    if now.saturating_sub(prev) >= 16
        && WIN_EVENT_LAST_FIRE_MS
            .compare_exchange(prev, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    {
        if let Some(cb) = WIN_EVENT_ON_CHANGED.get() {
            cb();
        }
    }
    // Also wake the Condvar trailing-edge worker so multi-event bursts (e.g. Explorer HIDE + DESTROY)
    // emit one crisp settled refresh ~20ms later with 0% idle CPU.
    if let Some((lock, cvar)) = WIN_EVENT_WAKE.get() {
        if let Ok(mut seq) = lock.lock() {
            *seq = seq.wrapping_add(1);
            cvar.notify_one();
        }
    }
}

unsafe extern "system" fn win_event_callback(
    _hook: isize,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    const EVENT_SYSTEM_MOVESIZESTART: u32 = 0x000A;
    const EVENT_SYSTEM_MOVESIZEEND: u32 = 0x000B;
    const EVENT_SYSTEM_MINIMIZESTART: u32 = 0x0016;
    const EVENT_SYSTEM_MINIMIZEEND: u32 = 0x0017;
    const EVENT_OBJECT_CREATE: u32 = 0x8000;
    const EVENT_OBJECT_DESTROY: u32 = 0x8001;
    const EVENT_OBJECT_SHOW: u32 = 0x8002;
    const EVENT_OBJECT_HIDE: u32 = 0x8003;
    const EVENT_OBJECT_CLOAKED: u32 = 0x8017;
    const EVENT_OBJECT_UNCLOAKED: u32 = 0x8018;

    match event {
        EVENT_SYSTEM_MOVESIZESTART => {
            OS_MOVESIZE_ACTIVE.store(true, Ordering::Relaxed);
            if let Some(cb) = WIN_EVENT_ON_DRAG.get() {
                cb(true);
            }
        }
        EVENT_SYSTEM_MOVESIZEEND => {
            OS_MOVESIZE_ACTIVE.store(false, Ordering::Relaxed);
            if let Some(cb) = WIN_EVENT_ON_DRAG.get() {
                cb(false);
            }
        }
        EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND => {
            notify_window_lifecycle_changed_fast();
        }
        EVENT_OBJECT_CREATE
        | EVENT_OBJECT_DESTROY
        | EVENT_OBJECT_SHOW
        | EVENT_OBJECT_HIDE
        | EVENT_OBJECT_CLOAKED
        | EVENT_OBJECT_UNCLOAKED => {
            // Only care about real top-level windows (OBJID_WINDOW = 0, CHILDID_SELF = 0)
            if id_object == 0 && id_child == 0 && !hwnd.0.is_null() {
                // Use GA_ROOT (not GA_ROOTOWNER) so owned top-level dialogs & Explorer windows match too.
                if event == EVENT_OBJECT_DESTROY || GetAncestor(hwnd, GA_ROOT) == hwnd {
                    notify_window_lifecycle_changed_fast();
                }
            }
        }
        _ => {}
    }
}

/// Starts an out-of-context OS `SetWinEventHook` listener (`WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS`).
/// Zero DLL injection (anti-cheat safe) and zero polling: leading-edge <1ms dispatch on the first OS event
/// plus a Condvar-driven ~20ms trailing settle beat for multi-event bursts (0% idle CPU).
pub fn start_window_event_watcher<F1, F2>(on_windows_changed: F1, on_drag_state: F2)
where
    F1: Fn() + Send + Sync + 'static,
    F2: Fn(bool) + Send + Sync + 'static,
{
    let _ = WIN_EVENT_ON_CHANGED.set(Box::new(on_windows_changed));
    let _ = WIN_EVENT_ON_DRAG.set(Box::new(on_drag_state));
    let _ = WIN_EVENT_WAKE.set((Mutex::new(0u64), std::sync::Condvar::new()));

    // Zero-polling Condvar trailing-edge worker: sleeps completely blocked until an OS WinEvent wakes it,
    // then emits 1 final settled refresh ~20ms after the burst finishes (catches slow-teardown windows like Explorer).
    std::thread::spawn(|| {
        let Some((lock, cvar)) = WIN_EVENT_WAKE.get() else {
            return;
        };
        let mut last_seq = 0u64;
        loop {
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            while *guard == last_seq {
                guard = match cvar.wait(guard) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            let target_seq = *guard;
            drop(guard);
            // Short 22ms trailing settle window so teardown completes (e.g. CabinetWClass HIDE -> DESTROY)
            std::thread::sleep(std::time::Duration::from_millis(22));
            if let Ok(g) = lock.lock() {
                last_seq = *g;
            } else {
                last_seq = target_seq;
            }
            WIN_EVENT_LAST_FIRE_MS.store(raw_monotonic_ms(), Ordering::Relaxed);
            if let Some(cb) = WIN_EVENT_ON_CHANGED.get() {
                cb();
            }
        }
    });

    // Dedicated OS WinEvent message pump thread (0% idle CPU while blocked in GetMessageW!)
    std::thread::spawn(|| {
        use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, TranslateMessage, MSG};
        const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
        const WINEVENT_SKIPOWNPROCESS: u32 = 0x0002;
        const FLAGS: u32 = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        unsafe {
            let h1 = SetWinEventHook(0x000A, 0x000B, 0, win_event_callback, 0, 0, FLAGS);
            let h2 = SetWinEventHook(0x0016, 0x0017, 0, win_event_callback, 0, 0, FLAGS);
            let h3 = SetWinEventHook(0x8000, 0x8003, 0, win_event_callback, 0, 0, FLAGS);
            let h4 = SetWinEventHook(0x8017, 0x8018, 0, win_event_callback, 0, 0, FLAGS);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if h1 != 0 { let _ = UnhookWinEvent(h1); }
            if h2 != 0 { let _ = UnhookWinEvent(h2); }
            if h3 != 0 { let _ = UnhookWinEvent(h3); }
            if h4 != 0 { let _ = UnhookWinEvent(h4); }
        }
    });
}

/// Returns `(left, top, right, bottom)` screen rect of a window, or `None` if unavailable.
/// Works across all integrity levels (including elevated Admin apps like WeGame where UIPI hides `GetAsyncKeyState`).
pub fn get_window_rect_tuple(hwnd: HWND) -> Option<(i32, i32, i32, i32)> {
    if hwnd.0.is_null() {
        return None;
    }
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_ok() {
            Some((r.left, r.top, r.right, r.bottom))
        } else {
            None
        }
    }
}

/// Returns `true` when the active foreground thread is inside a Win32 move/resize modal loop (`GUI_INMOVESIZE`).
pub fn is_foreground_in_movesize() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetGUIThreadInfo, GUITHREADINFO, GUI_INMOVESIZE};
    unsafe {
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        if GetGUIThreadInfo(0, &mut info).is_ok() {
            (info.flags.0 & GUI_INMOVESIZE.0) != 0
        } else {
            false
        }
    }
}

/// Returns the current physical screen top-left coordinates `(x, y)` of a window.
pub fn get_window_top_left(hwnd: HWND) -> Option<(i32, i32)> {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_ok() {
            Some((r.left, r.top))
        } else {
            None
        }
    }
}

/// Shows the compact borderless VisionOS Alt+V Clipboard Studio at a saved pinned position (clamped safely on-screen)
/// or centered on the cursor monitor when `saved_pos` is `None`.
pub fn show_clipboard_overlay_at(hwnd: HWND, saved_pos: Option<(i32, i32)>) -> (i32, i32) {
    let (mx, my, mw, mh) = cursor_monitor_rect();
    let scale = (mw as f32 / 1920.0).clamp(1.0, 1.12);
    let w = ((392.0 * scale).round() as i32).min(mw - 48);
    let h = ((536.0 * scale).round() as i32).min(mh - 72);
    let (x, y) = if let Some((sx, sy)) = saved_pos {
        unsafe {
            let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(mw);
            let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(mh);
            let clamped_x = sx.clamp(vx + 8, (vx + vw - w - 8).max(vx + 8));
            let clamped_y = sy.clamp(vy + 8, (vy + vh - h - 8).max(vy + 8));
            (clamped_x, clamped_y)
        }
    } else {
        (mx + (mw - w) / 2, my + (mh - h) / 2)
    };
    unsafe {
        apply_transparent_topmost_overlay_style(hwnd, false);
        // Enable native Win11 rounded corners + disable outer DWM border line (zero grey square frame!)
        let corner_round: u32 = 2; // DWMWCP_ROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_round as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let no_border: u32 = 0xFFFFFFFE; // DWMWA_COLOR_NONE
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &no_border as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        );
        dwm_extend_frame_full(hwnd);
        force_foreground(hwnd);
    }
    (w, h)
}

/// Shows the compact borderless VisionOS Alt+V Clipboard Studio centered on the cursor monitor.
pub fn show_clipboard_overlay_centered(hwnd: HWND) -> (i32, i32) {
    show_clipboard_overlay_at(hwnd, None)
}

/// Shows the floating VisionOS Long-Screenshot control bar right below/above the capture region (NOACTIVATE so target window keeps scroll focus!).
pub fn show_longshot_hud_near_rect(hwnd: HWND, rx: i32, ry: i32, rw: i32, rh: i32) -> (i32, i32) {
    let (mx, my, mw, mh) = cursor_monitor_rect();
    let scale = (mw as f32 / 1920.0).clamp(1.0, 1.45);
    let w = (460.0 * scale).round() as i32;
    let h = (64.0 * scale).round() as i32;
    let mut x = rx + (rw - w) / 2;
    x = x.clamp(mx + 12, mx + mw - w - 12);
    let mut y = ry + rh + 12;
    if y + h > my + mh - 12 {
        y = (ry - h - 12).max(my + 12);
    }
    unsafe {
        apply_transparent_topmost_overlay_style(hwnd, false);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
        dwm_extend_frame_full(hwnd);
    }
    (w, h)
}

/// Periodically re-asserts `HWND_TOPMOST` without activating, moving, or stealing focus,
/// ensuring Cyberus Orb & Top-Right Task HUD stay reliably above borderless-fullscreen games.
pub fn reassert_overlay_topmost(hwnd: HWND) {
    unsafe {
        if IsWindowVisible(hwnd).as_bool() {
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

pub fn compute_cyberus_orb_rect(
    mon: (i32, i32, i32, i32),
    corner: &str,
    offset_x: i32,
    offset_y: i32,
) -> (i32, i32, i32) {
    let (mx, my, mw, mh) = mon;
    let is_1080p = (mw - 1920).abs() <= 40;
    let size_scale = (mw as f32 / 1920.0).clamp(1.0, 1.65);
    let pos_scale = (mw as f32 / 1920.0).clamp(1.0, 1.85);
    let sz = if is_1080p {
        68
    } else {
        ((68.0 * size_scale).round() as i32).clamp(68, 114)
    };
    let raw_ox = if is_1080p {
        offset_x
    } else {
        (offset_x as f32 * pos_scale).round() as i32
    };
    let raw_oy = if is_1080p {
        offset_y
    } else {
        (offset_y as f32 * pos_scale).round() as i32
    };
    let ex = raw_ox.clamp(8, (mw - sz - 8).max(24));
    let ey = raw_oy.clamp(12, (mh - sz - 12).max(24));
    let (ox, oy) = match corner {
        "top_left" => (mx + ex, my + ey),
        "top_right" => (mx + mw - sz - ex, my + ey),
        "bottom_left" => (mx + ex, my + mh - sz - ey),
        _ => (mx + mw - sz - ex, my + mh - sz - ey),
    };
    (ox, oy, sz)
}

/// Anchors the compact transparent Cyberus Floating Orb in any chosen corner with resolution-proportional sizing & offsets.
pub fn show_cyberus_orb_in_corner(hwnd: HWND, corner: &str, offset_x: i32, offset_y: i32) -> (i32, i32, i32, i32) {
    let (ox, oy, sz) = compute_cyberus_orb_rect(cursor_monitor_rect(), corner, offset_x, offset_y);
    unsafe {
        apply_transparent_topmost_overlay_style(hwnd, true);
        // WS_EX_LAYERED switches to per-pixel alpha compositing -> permanently eliminates the 32px white DWM semi-circle!
        // (Keep WITHOUT WS_EX_TRANSPARENT so the Orb remains clickable and hoverable!)
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let _ = SetWindowLongW(
            hwnd,
            GWL_EXSTYLE,
            (ex & !(WS_EX_TRANSPARENT.0 as i32)) | ((WS_EX_LAYERED.0 | WS_EX_NOACTIVATE.0) as i32),
        );
        // Hardware circular Win32 clip region — makes rectangular white DWM artifacts physically IMPOSSIBLE!
        let rgn = CreateEllipticRgn(2, 2, sz - 2, sz - 2);
        if !rgn.is_invalid() {
            let _ = SetWindowRgn(hwnd, rgn, true);
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            ox,
            oy,
            sz,
            sz,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
        dwm_extend_frame_full(hwnd);
    }
    (ox, oy, sz, sz)
}

/// Smoothly moves the floating Cyberus Orb window centered on the live Win32 cursor (`GetCursorPos`)
/// in native physical pixels (zero DPI drift on 1080p/2K/4K, zero focus steal).
pub fn drag_cyberus_orb_to_cursor(hwnd: HWND) -> (i32, i32) {
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return (0, 0);
        }
        let mut wr = RECT::default();
        let (w, h) = if GetWindowRect(hwnd, &mut wr).is_ok() {
            ((wr.right - wr.left).max(48), (wr.bottom - wr.top).max(48))
        } else {
            (68, 68)
        };
        let (mx, my, mw, mh) = cursor_monitor_rect();
        let nx = (pt.x - w / 2).clamp(mx + 6, (mx + mw - w - 6).max(mx + 6));
        let ny = (pt.y - h / 2).clamp(my + 6, (my + mh - h - 6).max(my + 6));
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            nx,
            ny,
            w,
            h,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
        );
        (nx, ny)
    }
}

/// Computes the nearest corner and 1080p-normalized `(corner, offset_x, offset_y)` from the
/// Cyberus Orb's current dragged screen rect so its custom position persists across restarts & 1080p/4K changes!
pub fn persist_cyberus_orb_position_from_hwnd(hwnd: HWND) -> (String, i32, i32) {
    unsafe {
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_err() {
            return ("bottom_right".to_string(), 24, 124);
        }
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mx, my, mw, mh) = if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            (
                mi.rcMonitor.left,
                mi.rcMonitor.top,
                (mi.rcMonitor.right - mi.rcMonitor.left).max(640),
                (mi.rcMonitor.bottom - mi.rcMonitor.top).max(480),
            )
        } else {
            cursor_monitor_rect()
        };
        let w = (wr.right - wr.left).max(48);
        let h = (wr.bottom - wr.top).max(48);
        let cx = wr.left + w / 2;
        let cy = wr.top + h / 2;
        let is_left = cx < mx + mw / 2;
        let is_top = cy < my + mh / 2;
        let corner = match (is_top, is_left) {
            (true, true) => "top_left",
            (true, false) => "top_right",
            (false, true) => "bottom_left",
            (false, false) => "bottom_right",
        };
        let dist_x = if is_left {
            (wr.left - mx).max(8)
        } else {
            (mx + mw - wr.right).max(8)
        };
        let dist_y = if is_top {
            (wr.top - my).max(12)
        } else {
            (my + mh - wr.bottom).max(12)
        };
        let is_1080p = (mw - 1920).abs() <= 40;
        let pos_scale = if is_1080p {
            1.0f32
        } else {
            (mw as f32 / 1920.0).clamp(1.0, 1.85)
        };
        let norm_x = ((dist_x as f32) / pos_scale).round().clamp(8.0, 960.0) as i32;
        let norm_y = ((dist_y as f32) / pos_scale).round().clamp(12.0, 560.0) as i32;
        (corner.to_string(), norm_x, norm_y)
    }
}

static SCREEN_SAMPLE_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static LAST_SCREEN_SAMPLE_MS: AtomicU64 = AtomicU64::new(0);
static CACHED_ORB_LIGHT_MASK: AtomicU64 = AtomicU64::new(0);
static CACHED_HUD_PALETTE: OnceLock<Mutex<AdaptiveHudPalette>> = OnceLock::new();

fn corner_bit_index(corner: &str) -> u64 {
    match corner {
        "top_left" => 1,
        "top_right" => 2,
        "bottom_left" => 4,
        _ => 8,
    }
}

/// Samples a small screen rectangle in a SINGLE `BitBlt` + `GetDIBits` pass (instead of 9 serial `GetPixel` DWM flushes!).
fn sample_screen_rect_avg_rgb(x: i32, y: i32, w: i32, h: i32) -> Option<(u8, u8, u8)> {
    if w <= 0 || h <= 0 || w > 512 || h > 512 {
        return None;
    }
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return None;
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        let hbm = CreateCompatibleBitmap(screen_dc, w, h);
        if mem_dc.is_invalid() || hbm.is_invalid() {
            if !hbm.is_invalid() {
                let _ = DeleteObject(hbm);
            }
            if !mem_dc.is_invalid() {
                let _ = DeleteDC(mem_dc);
            }
            let _ = ReleaseDC(None, screen_dc);
            return None;
        }
        let old = SelectObject(mem_dc, hbm);
        let blt_ok = BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY).is_ok();
        let _ = SelectObject(mem_dc, old);
        let _ = ReleaseDC(None, screen_dc);

        let mut res = None;
        if blt_ok {
            let mut bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bgra = vec![0u8; (w * h * 4) as usize];
            let lines = GetDIBits(
                mem_dc,
                hbm,
                0,
                h as u32,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bi,
                DIB_RGB_COLORS,
            );
            if lines > 0 {
                let mut sr = 0u64;
                let mut sg = 0u64;
                let mut sb = 0u64;
                let mut cnt = 0u64;
                // Stride-sample every 16th pixel across the captured patch
                for px in bgra.chunks_exact(4).step_by(16) {
                    sb += px[0] as u64;
                    sg += px[1] as u64;
                    sr += px[2] as u64;
                    cnt += 1;
                }
                if cnt > 0 {
                    res = Some(((sr / cnt) as u8, (sg / cnt) as u8, (sb / cnt) as u8));
                }
            }
        }
        let _ = DeleteObject(hbm);
        let _ = DeleteDC(mem_dc);
        res
    }
}

fn maybe_kick_async_screen_sampler(corner_hint: &str) {
    let now = monotonic_ms();
    let last = LAST_SCREEN_SAMPLE_MS.load(Ordering::Relaxed);
    if last != 0 && now.saturating_sub(last) < 1800 {
        return;
    }
    if SCREEN_SAMPLE_IN_FLIGHT.swap(true, Ordering::AcqRel) {
        return;
    }
    let corner = corner_hint.to_string();
    std::thread::spawn(move || {
        let mon = cursor_monitor_rect();
        // 1. Sample Cyberus Orb corner patch (single 56x56 BitBlt)
        let (ox, oy, sz) = compute_cyberus_orb_rect(mon, &corner, 24, 124);
        let cx = (ox + sz / 2 - 28).max(mon.0);
        let cy = (oy + sz / 2 - 28).max(mon.1);
        if let Some((r, g, b)) = sample_screen_rect_avg_rgb(cx, cy, 56, 56) {
            let lum = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32).round() as u32;
            let bit = corner_bit_index(&corner);
            if lum >= 162 {
                CACHED_ORB_LIGHT_MASK.fetch_or(bit, Ordering::Relaxed);
            } else {
                CACHED_ORB_LIGHT_MASK.fetch_and(!bit, Ordering::Relaxed);
            }
        }

        // 2. Sample Top-Right HUD patch (single 180x110 BitBlt)
        let hx = mon.0 + (mon.2 - 240).max(0);
        let hy = mon.1 + 24;
        let pal = if let Some((r, g, b)) = sample_screen_rect_avg_rgb(hx, hy, 180, 110) {
            compute_adaptive_hud_palette(r, g, b)
        } else {
            compute_adaptive_hud_palette(14, 18, 28)
        };
        let store = CACHED_HUD_PALETTE.get_or_init(|| Mutex::new(compute_adaptive_hud_palette(14, 18, 28)));
        if let Ok(mut g) = store.lock() {
            *g = pal;
        }
        LAST_SCREEN_SAMPLE_MS.store(monotonic_ms().max(1), Ordering::Relaxed);
        SCREEN_SAMPLE_IN_FLIGHT.store(false, Ordering::Release);
    });
}

/// Zero-blocking (<0.001ms) read of background-sampled corner brightness — never stalls UI thread on DWM!
pub fn sample_corner_is_light_bg(corner: &str) -> bool {
    maybe_kick_async_screen_sampler(corner);
    let bit = corner_bit_index(corner);
    (CACHED_ORB_LIGHT_MASK.load(Ordering::Relaxed) & bit) != 0
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdaptiveHudPalette {
    pub is_light_bg: bool,
    pub fg: String,
    pub accent: String,
    pub glow: String,
    pub lum: u8,
}

/// Pure contrast-aware palette selector for the frameless Top-Right Cyber HUD based on sampled screen RGB.
pub fn compute_adaptive_hud_palette(r: u8, g: u8, b: u8) -> AdaptiveHudPalette {
    let lum = ((0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32).round() as u32).min(255) as u8;
    if lum >= 165 {
        // Bright background (light webpage / snow map / white document): high-contrast deep cyber ink!
        AdaptiveHudPalette {
            is_light_bg: true,
            fg: "#0a1628".into(),
            accent: "#0369a1".into(),
            glow: "rgba(255,255,255,0.88)".into(),
            lum,
        }
    } else if r as i32 > b as i32 + 38 {
        // Warm/reddish scene (sunset / fire / crimson game UI): crisp cool electric cyan
        AdaptiveHudPalette {
            is_light_bg: false,
            fg: "#dffbff".into(),
            accent: "#38f5ff".into(),
            glow: "rgba(0,229,255,0.55)".into(),
            lum,
        }
    } else if b as i32 > r as i32 + 38 {
        // Deep blue scene: warm cyber-amber & emerald contrast
        AdaptiveHudPalette {
            is_light_bg: false,
            fg: "#fef9c3".into(),
            accent: "#facc15".into(),
            glow: "rgba(250,204,21,0.48)".into(),
            lum,
        }
    } else {
        // Dark gaming / video / cyber desktop: signature matrix cyan-violet
        AdaptiveHudPalette {
            is_light_bg: false,
            fg: "#e2f7ff".into(),
            accent: "#5ef2ff".into(),
            glow: "rgba(56,189,248,0.55)".into(),
            lum,
        }
    }
}

/// Zero-blocking (<0.001ms) read of background-sampled top-right adaptive palette — never stalls UI thread on DWM!
pub fn sample_top_right_bg_adaptive_palette() -> AdaptiveHudPalette {
    maybe_kick_async_screen_sampler("bottom_right");
    let store = CACHED_HUD_PALETTE.get_or_init(|| Mutex::new(compute_adaptive_hud_palette(14, 18, 28)));
    store
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| compute_adaptive_hud_palette(14, 18, 28))
}

pub fn build_global_hotkey(spec: &str) -> Result<HotKey, String> {
    let parsed: ParsedHotkey = validate_hotkey(spec)?;
    let mut mods = Modifiers::empty();
    if parsed.alt { mods |= Modifiers::ALT; }
    if parsed.ctrl { mods |= Modifiers::CONTROL; }
    if parsed.shift { mods |= Modifiers::SHIFT; }
    if parsed.super_key { mods |= Modifiers::SUPER; }

    let code = match parsed.key.as_str() {
        "`" => Code::Backquote,
        "Space" => Code::Space,
        "Backspace" => Code::Backspace,
        "Pause" => Code::Pause,
        "Insert" => Code::Insert,
        "Home" => Code::Home,
        "F1" => Code::F1,
        "F2" => Code::F2,
        "F3" => Code::F3,
        "F4" => Code::F4,
        "F5" => Code::F5,
        "F6" => Code::F6,
        "F7" => Code::F7,
        "F8" => Code::F8,
        "F9" => Code::F9,
        "F10" => Code::F10,
        "F11" => Code::F11,
        "F12" => Code::F12,
        "A" => Code::KeyA,
        "B" => Code::KeyB,
        "C" => Code::KeyC,
        "D" => Code::KeyD,
        "E" => Code::KeyE,
        "F" => Code::KeyF,
        "G" => Code::KeyG,
        "H" => Code::KeyH,
        "I" => Code::KeyI,
        "J" => Code::KeyJ,
        "K" => Code::KeyK,
        "L" => Code::KeyL,
        "M" => Code::KeyM,
        "N" => Code::KeyN,
        "O" => Code::KeyO,
        "P" => Code::KeyP,
        "Q" => Code::KeyQ,
        "R" => Code::KeyR,
        "S" => Code::KeyS,
        "T" => Code::KeyT,
        "U" => Code::KeyU,
        "V" => Code::KeyV,
        "W" => Code::KeyW,
        "X" => Code::KeyX,
        "Y" => Code::KeyY,
        "Z" => Code::KeyZ,
        "0" => Code::Digit0,
        "1" => Code::Digit1,
        "2" => Code::Digit2,
        "3" => Code::Digit3,
        "4" => Code::Digit4,
        "5" => Code::Digit5,
        "6" => Code::Digit6,
        "7" => Code::Digit7,
        "8" => Code::Digit8,
        "9" => Code::Digit9,
        other => return Err(format!("无法映射热键: {}", other)),
    };

    let m = if mods.is_empty() { None } else { Some(mods) };
    Ok(HotKey::new(m, code))
}

pub fn make_tray_rgba_icon() -> (Vec<u8>, u32, u32) {
    let size = 32u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            let fx = (x as f32 + 0.5) / size as f32 - 0.5;
            let fy = (y as f32 + 0.5) / size as f32 - 0.5;
            let r_box = fx.abs().max(fy.abs());
            if r_box <= 0.44 {
                // Sleek indigo-violet rounded square with white play triangle
                let t = (x as f32 + y as f32) / (2.0 * size as f32);
                let mut r = (66.0 + t * 110.0) as u8;
                let mut g = (94.0 + t * 40.0) as u8;
                let mut b = (245.0 - t * 20.0) as u8;
                // Play triangle in center
                let px = x as f32;
                let py = y as f32;
                if px >= 12.0 && px <= 23.0 {
                    let half_h = (23.0 - px) * 0.62;
                    if (py - 16.0).abs() <= half_h {
                        r = 255;
                        g = 255;
                        b = 255;
                    }
                }
                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = 255;
            }
        }
    }
    (rgba, size, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quns_busy_does_not_suppress_hotkey_only_d3d_fullscreen_does() {
        assert!(!should_suppress_for_quns(2)); // QUNS_BUSY
        assert!(should_suppress_for_quns(QUNS_RUNNING_D3D_FULL_SCREEN.0));
    }

    #[test]
    fn win_d_detector_triggers_once_on_win_plus_d_and_resets_cleanly() {
        let mut d = WinDDetector::new();
        assert!(!d.on_key(VK_D_U16, false)); // plain D does not trigger
        assert!(!d.on_key(VK_D_U16, true));
        assert!(!d.on_key(VK_LWIN_U16, false));
        assert!(d.on_key(VK_D_U16, false)); // Win + D triggers!
        assert!(!d.on_key(VK_D_U16, false)); // key repeat does not double-fire
        assert!(!d.on_key(VK_D_U16, true));
        assert!(d.on_key(VK_D_U16, false)); // pressing D again while holding Win triggers again
        assert!(!d.on_key(VK_LWIN_U16, true));
        assert!(!d.on_key(VK_D_U16, false)); // after releasing Win, plain D does not trigger
    }

    #[test]
    fn win_d_and_raw_hotkeys_self_heal_when_modifier_keyup_was_dropped() {
        // Simulate Win keydown seen, then Win keyup DROPPED by elevated window/UAC/PowerToys:
        let mut wd = WinDDetector::new();
        assert!(!wd.on_key_verified(VK_LWIN_U16, false, false, true, false));
        // Now user presses bare D while OS confirms Win is NOT down (os_lwin=false, os_rwin=false):
        assert!(!wd.on_key_verified(VK_D_U16, false, false, false, false));
        // Injected LWIN down must also be ignored completely:
        assert!(!wd.on_key_verified(VK_LWIN_U16, false, true, true, false));
        assert!(!wd.on_key_verified(VK_D_U16, false, false, true, false));

        // Same self-heal guarantee for RawHotkeyDetector (e.g. Alt+G):
        let mut gd = RawHotkeyDetector::default_alt_g();
        assert!(!gd.on_key_verified(VK_LMENU_U16, false, false, true, false, false, false));
        // Dropped Alt keyup -> bare G pressed while os_alt=false MUST NOT trigger:
        assert!(!gd.on_key_verified(VK_G_U16, false, false, false, false, false, false));
        // Real Alt+G with os_alt=true still triggers cleanly:
        assert!(!gd.on_key_verified(VK_LMENU_U16, false, false, true, false, false, false));
        assert!(gd.on_key_verified(VK_G_U16, false, false, true, false, false, false));
    }

    #[test]
    fn win_tab_detector_triggers_once_on_win_plus_tab_and_ignores_alt_tab() {
        let mut d = WinTabDetector::new();
        // Plain Tab / Alt+Tab never trigger
        assert!(!d.on_key(VK_TAB_U16, false));
        assert!(!d.on_key(VK_TAB_U16, true));
        assert!(!d.on_key(VK_LMENU_U16, false));
        assert!(!d.on_key(VK_TAB_U16, false));
        assert!(!d.on_key(VK_TAB_U16, true));
        assert!(!d.on_key(VK_LMENU_U16, true));
        // Win+Tab triggers once per press (auto-repeat ignored)
        assert!(!d.on_key(VK_LWIN_U16, false));
        assert!(d.on_key(VK_TAB_U16, false));
        assert!(!d.on_key(VK_TAB_U16, false));
        assert!(!d.on_key(VK_TAB_U16, true));
        assert!(!d.on_key(VK_LWIN_U16, true));
        // Second Win+Tab triggers cleanly again
        assert!(!d.on_key(VK_RWIN_U16, false));
        assert!(d.on_key(VK_TAB_U16, false));
    }

    #[test]
    fn double_alt_detector_fires_on_crisp_double_tap_and_ignores_alt_tab() {
        let mut d = DoubleAltDetector::new();
        // Clean double tap within 220ms
        assert!(!d.on_key(VK_LMENU_U16, false, 1000));
        assert!(!d.on_key(VK_LMENU_U16, true, 1060));
        assert!(!d.on_key(VK_LMENU_U16, false, 1200));
        assert!(d.on_key(VK_LMENU_U16, true, 1260));
        // Third tap alone does not immediately re-fire
        assert!(!d.on_key(VK_LMENU_U16, false, 1340));
        assert!(!d.on_key(VK_LMENU_U16, true, 1380));
        // Alt+Tab must NEVER trigger even right after a clean tap
        assert!(!d.on_key(VK_LMENU_U16, false, 1500));
        assert!(!d.on_key(0x09 /* VK_TAB */, false, 1520));
        assert!(!d.on_key(0x09 /* VK_TAB */, true, 1550));
        assert!(!d.on_key(VK_LMENU_U16, true, 1580));
        // Slow taps (>380ms apart) must NOT trigger
        assert!(!d.on_key(VK_LMENU_U16, false, 3000));
        assert!(!d.on_key(VK_LMENU_U16, true, 3050));
        assert!(!d.on_key(VK_LMENU_U16, false, 3550));
        assert!(!d.on_key(VK_LMENU_U16, true, 3600));
    }

    #[test]
    fn raw_hotkey_detector_triggers_once_for_alt_q_and_supports_rebind() {
        let mut d = RawHotkeyDetector::default_alt_q();
        assert!(!d.on_key(VK_Q_U16, false));
        assert!(!d.on_key(VK_Q_U16, true));
        assert!(!d.on_key(VK_LMENU_U16, false));
        assert!(d.on_key(VK_Q_U16, false)); // Alt+Q fires once!
        assert!(!d.on_key(VK_Q_U16, false)); // key repeat suppressed
        assert!(!d.on_key(VK_Q_U16, true));
        assert!(!d.on_key(VK_LMENU_U16, true));
        // Extra Ctrl held must not trigger Alt+Q
        assert!(!d.on_key(VK_LCONTROL_U16, false));
        assert!(!d.on_key(VK_LMENU_U16, false));
        assert!(!d.on_key(VK_Q_U16, false));
        assert!(!d.on_key(VK_Q_U16, true));
        assert!(!d.on_key(VK_LMENU_U16, true));
        assert!(!d.on_key(VK_LCONTROL_U16, true));
        // Rebind to Ctrl+Alt+K
        d.configure("Ctrl+Alt+K");
        assert!(!d.on_key(VK_LCONTROL_U16, false));
        assert!(!d.on_key(VK_LMENU_U16, false));
        assert!(d.on_key(b'K' as u16, false));
    }

    #[test]
    fn adaptive_hud_palette_switches_to_dark_ink_on_bright_bg_and_neon_on_dark_bg() {
        let bright = compute_adaptive_hud_palette(245, 245, 248);
        assert!(bright.is_light_bg);
        assert_eq!(bright.fg, "#0a1628");

        let dark = compute_adaptive_hud_palette(16, 20, 28);
        assert!(!dark.is_light_bg);
        assert_eq!(dark.accent, "#5ef2ff");

        let blue_scene = compute_adaptive_hud_palette(20, 45, 130);
        assert!(!blue_scene.is_light_bg);
        assert_eq!(blue_scene.accent, "#facc15");
    }

    #[test]
    fn win_search_detector_triggers_on_bare_win_tap_and_win_q_but_ignores_win_d() {
        // Verify x64 RAWKEYBOARD packet (40B) is smaller than full RAWINPUT union (48B with RAWMOUSE)
        let min_kb = std::mem::size_of::<RAWINPUTHEADER>() + std::mem::size_of::<RAWKEYBOARD>();
        assert!(min_kb <= std::mem::size_of::<RAWINPUT>());

        let mut s = WinSearchDetector::new();
        assert!(!s.on_key(VK_LWIN_U16, false, 100));
        // Our own 0xE8 Start-Menu mask key must NOT mark bare Win tap dirty
        assert!(!s.on_key(0xE8, false, 102));
        assert!(!s.on_key(0xE8, true, 104));
        assert!(s.on_key(VK_LWIN_U16, true, 220));
        // Win + D must NOT trigger search
        assert!(!s.on_key(VK_LWIN_U16, false, 400));
        assert!(!s.on_key(VK_D_U16, false, 440));
        assert!(!s.on_key(VK_D_U16, true, 480));
        assert!(!s.on_key(VK_LWIN_U16, true, 520));
        // Win + Q triggers search once
        assert!(!s.on_key(VK_LWIN_U16, false, 700));
        assert!(s.on_key(VK_Q_U16, false, 740));
        assert!(!s.on_key(VK_Q_U16, true, 780));
        assert!(!s.on_key(VK_LWIN_U16, true, 820));
    }

    #[test]
    fn win_search_detector_ignores_powertoys_injected_win_tab_remap() {
        let mut s = WinSearchDetector::new();
        // User physically presses LWin, our own 0xE8 mask fires (injected)
        assert!(!s.on_key_with_injected(VK_LWIN_U16, false, 1000, false));
        assert!(!s.on_key_with_injected(0xE8, false, 1002, true));
        assert!(!s.on_key_with_injected(0xE8, true, 1004, true));
        // User hits Tab, PowerToys LL-hook swallows Tab and injects LWin UP + 0xFF + Ctrl+Alt+F12
        assert!(!s.on_key_with_injected(VK_LWIN_U16, true, 1080, true));
        assert!(!s.on_key_with_injected(0xFF, false, 1081, true));
        assert!(!s.on_key_with_injected(VK_LCONTROL_U16, false, 1082, true));
        // Later user physically releases LWin -> must NOT false-trigger bare Win Spotlight!
        assert!(!s.on_key_with_injected(VK_LWIN_U16, true, 1200, false));
        // Subsequent genuine bare Win tap still works cleanly!
        assert!(!s.on_key_with_injected(VK_LWIN_U16, false, 2000, false));
        assert!(!s.on_key_with_injected(0xE8, false, 2002, true));
        assert!(!s.on_key_with_injected(0xE8, true, 2004, true));
        assert!(s.on_key_with_injected(VK_LWIN_U16, true, 2120, false));
        // Sloppy Win+D rollover (D pressed 10ms BEFORE Win, then D UP while Win held, then Win UP):
        // must NEVER false-trigger bare Win Spotlight!
        assert!(!s.on_key_with_injected(VK_D_U16, false, 3000, false));
        assert!(!s.on_key_with_injected(VK_LWIN_U16, false, 3010, false));
        assert!(!s.on_key_with_injected(VK_D_U16, true, 3060, false));
        assert!(!s.on_key_with_injected(VK_LWIN_U16, true, 3090, false));
    }

    #[test]
    fn non_game_desktop_stem_exempts_wallpaper_engines_and_launchers_from_game_pause() {
        for stem in [
            "explorer",
            "antigravity",
            "wallpaper64",
            "wallpaperservice64",
            "lively",
            "wegame",
            "steamwebhelper",
        ] {
            assert!(
                is_non_game_desktop_stem(stem),
                "Expected {stem} to be recognized as non-game desktop app"
            );
        }
        assert!(!is_non_game_desktop_stem("valorant-win64-shipping"));
        assert!(!is_non_game_desktop_stem("league of legends"));
    }

    #[test]
    fn borderless_2560x1439_valorant_is_detected_without_requiring_quns_d3d_fullscreen() {
        let popup_style = WS_POPUP.0 | WS_VISIBLE.0;
        let captioned_style = popup_style | 0x00C0_0000;
        // VALORANT Borderless Windowed uses 2560x1439 (mh - 1) and Windows QUNS often stays 5 (false)
        assert!(is_borderless_or_fullscreen_game_window(
            2560,
            1439,
            2560,
            1440,
            popup_style,
            "valorant-win64-shipping",
            false
        ));
        // Windowed VALORANT (1600x900) must NOT count as fullscreen game
        assert!(!is_borderless_or_fullscreen_game_window(
            1600,
            900,
            2560,
            1440,
            captioned_style,
            "valorant-win64-shipping",
            false
        ));
        // Maximized/borderless Antigravity or Edge must NEVER count as fullscreen game even if QUNS is stuck true
        assert!(!is_borderless_or_fullscreen_game_window(
            2560,
            1440,
            2560,
            1440,
            popup_style,
            "antigravity",
            true
        ));
        // Unlisted exclusive D3D fullscreen game still detected via QUNS
        assert!(is_borderless_or_fullscreen_game_window(
            2560,
            1440,
            2560,
            1440,
            popup_style,
            "custom_dx12_title",
            true
        ));
    }

    #[test]
    fn decode_base64_data_url_decodes_jpeg_and_png_payloads() {
        let (ext, bytes) = decode_base64_data_url("data:image/jpeg;base64,SGVsbG8h").unwrap();
        assert_eq!(ext, "jpg");
        assert_eq!(bytes, b"Hello!");
        let (ext2, bytes2) = decode_base64_data_url("data:image/png;base64,iVBORw==").unwrap();
        assert_eq!(ext2, "png");
        assert_eq!(bytes2, [0x89, 0x50, 0x4E, 0x47]);
        assert!(decode_base64_data_url("not-a-data-url").is_err());
    }

    #[test]
    fn process_tree_memory_telemetry_and_trim_work_safely() {
        let (mb, count) = measure_process_tree_memory_mb();
        assert!(count >= 1, "Process tree must include current process");
        assert!(mb > 0.0, "Working set telemetry must report positive MB");
        let (before, after, trimmed) = trim_immersivedeck_process_tree_memory();
        assert!(before > 0.0);
        assert!(after >= 0.0);
        assert!(trimmed >= 1);
    }

    #[test]
    fn cyberus_orb_and_top_hud_reanchor_cleanly_across_1080p_2k_and_4k_resolutions() {
        // 1080p (1920x1080) bottom-right
        let (ox_1080, oy_1080, sz_1080) = compute_cyberus_orb_rect((0, 0, 1920, 1080), "bottom_right", 24, 124);
        assert_eq!(sz_1080, 68);
        assert_eq!((ox_1080, oy_1080), (1828, 888));

        // 4K (3840x2160) bottom-right: must anchor to true 4K bottom-right (NOT stranded in center ~1828,888!)
        let (ox_4k, oy_4k, sz_4k) = compute_cyberus_orb_rect((0, 0, 3840, 2160), "bottom_right", 24, 124);
        assert!((96..=116).contains(&sz_4k), "4K orb size should scale cleanly: got {sz_4k}");
        assert!(ox_4k >= 3600 && ox_4k + sz_4k <= 3840, "4K orb X must be near right edge: ox={ox_4k}");
        assert!(oy_4k >= 1750 && oy_4k + sz_4k <= 2160, "4K orb Y must be near bottom edge: oy={oy_4k}");

        // 2K (2560x1440) bottom-right & top-left
        let (ox_2k, oy_2k, sz_2k) = compute_cyberus_orb_rect((0, 0, 2560, 1440), "bottom_right", 24, 124);
        assert!(ox_2k >= 2380 && ox_2k + sz_2k <= 2560);
        assert!(oy_2k >= 1150 && oy_2k + sz_2k <= 1440);
        let (tl_x, tl_y, _) = compute_cyberus_orb_rect((0, 0, 3840, 2160), "top_left", 24, 124);
        assert!(tl_x < 120 && tl_y < 320);

        // Top-right HUD across 4K -> 1080p switch must stay inside right edge on both
        let (hx_4k, hy_4k, hw_4k, _hh_4k) = compute_top_hud_rect((0, 0, 3840, 2160), 24, 68);
        assert!(hx_4k > 3100 && hx_4k + hw_4k <= 3840 && hy_4k >= 68);
        let (hx_1080, _hy_1080, hw_1080, _hh_1080) = compute_top_hud_rect((0, 0, 1920, 1080), 24, 68);
        assert!(hx_1080 + hw_1080 <= 1920);
    }

    #[test]
    fn shell_helper_filter_ignores_switcher_and_keeps_real_apps() {
        for helper in ["deck-alttab", "deck_alttab", "SearchHost"] {
            assert!(is_ignored_shell_helper_stem(helper));
        }
        let mut dbl = DoubleAltDetector::new();
        assert!(!dbl.on_key(VK_LMENU_U16, false, 100));
        dbl.mark_external_chord_dirty();
        assert!(!dbl.on_key(VK_LMENU_U16, true, 140));
        assert!(!dbl.on_key(VK_LMENU_U16, false, 200));
        assert!(!dbl.on_key(VK_LMENU_U16, true, 240));
        for app in ["Antigravity", "WeChat", "QQMusic", "VALORANT-Win64-Shipping"] {
            assert!(!is_ignored_shell_helper_stem(app));
        }
        assert!(is_actual_game_process_stem("VALORANT-Win64-Shipping"));
        assert!(is_actual_game_process_stem("League of Legends"));
        assert!(is_actual_game_process_stem("DeltaForceClient-Win64-Shipping"));
        assert!(!is_actual_game_process_stem("QQMusic"));
        assert!(!is_actual_game_process_stem("Weixin"));
        assert!(!is_actual_game_process_stem("wegame"));
        assert!(!is_actual_game_process_stem("Antigravity"));
    }

    #[test]
    fn stage_memory_preserves_builtin_browser_and_external_targets_across_desktop_switches() {
        let mut mem = StageMemory::default();
        // Watching 仙逆 in built-in browser (win_id = 7) on desktop-3, then switching via Alt+2 -> Alt+1 -> Win+D
        mem.record(StageTarget::BuiltinBrowser(7), "desktop-3");
        // Resolving while browser 7 is still open returns BuiltinBrowser(7) + original desktop-3
        assert_eq!(
            mem.resolve_live_target(|wid| wid == 7, |_| false),
            Some((StageTarget::BuiltinBrowser(7), Some("desktop-3".to_string())))
        );
        // Closing browser 7 prunes it cleanly so Win+D never tries to restore a dead window
        mem.prune_browser(7);
        assert_eq!(mem.resolve_live_target(|wid| wid == 7, |_| true), None);

        // External app recorded -> resolves while alive -> auto-clears if closed
        mem.record(StageTarget::ExternalWindow(0x1234), "desktop-1");
        assert_eq!(
            mem.resolve_live_target(|_| false, |h| h == 0x1234),
            Some((StageTarget::ExternalWindow(0x1234), Some("desktop-1".to_string())))
        );
        assert_eq!(mem.resolve_live_target(|_| false, |_| false), None);
        assert_eq!(mem.last_target, None);
    }

    #[test]
    fn win_tab_key_tracker_requires_both_win_and_tab_released_across_powertoys_and_native_flows() {
        // 1. PowerToys flow: Win↓ -> Tab↓ (swallowed; injected LWin↑ + F12↓) -> Tab↑ (swallowed; injected F12↑)
        // Releasing Tab while Win is still physically held MUST NOT fire confirm!
        let mut t = WinTabKeyTracker::new();
        assert!(!t.on_raw_key(VK_LWIN_U16, false, false, true)); // physical Win↓
        assert!(t.any_held());
        assert!(!t.on_raw_key(VK_LWIN_U16, true, true, false)); // PowerToys injected LWin↑
        assert!(!t.on_raw_key(VK_F12_U16, false, true, false)); // PowerToys injected F12↓
        assert!(t.any_held());
        assert!(!t.on_raw_key(VK_F12_U16, true, true, false)); // Tab↑ -> PowerToys injected F12↑ (Win still held!)
        assert!(t.any_held(), "Releasing Tab while holding Win must keep Overview open");

        // 2. Repeated Tab taps while holding Win (both F12-remapped AND unswallowed physical Tab taps)
        assert!(!t.on_raw_key(VK_F12_U16, false, true, false));
        assert!(!t.on_raw_key(VK_F12_U16, true, true, false));
        assert!(t.any_held());
        assert!(!t.on_raw_key(VK_TAB_U16, false, false, false)); // unswallowed 2nd Tab↓
        assert!(!t.on_raw_key(VK_TAB_U16, true, false, false)); // unswallowed 2nd Tab↑ while Win still held
        assert!(t.any_held(), "Unswallowed subsequent Tab↑ while Win is held must NOT prematurely open app");

        // 3. Finally releasing physical Win↑ -> BOTH keys are now up -> MUST fire confirm!
        assert!(t.on_raw_key(VK_LWIN_U16, true, false, false));
        assert!(!t.any_held());

        // 4. PowerToys simultaneous release where Win↑ happens BEFORE Tab↑:
        // Win↓ -> Tab↓ (swallowed; F12↓) -> Win↑ while Tab held (swallowed; F12↑) -> Tab↑ (unswallowed orphan Tab↑)
        let mut t2 = WinTabKeyTracker::new();
        assert!(!t2.on_raw_key(VK_LWIN_U16, false, false, true));
        assert!(!t2.on_raw_key(VK_LWIN_U16, true, true, false));
        assert!(!t2.on_raw_key(VK_F12_U16, false, true, false));
        // User releases Win first (PowerToys swallows Win↑ and injects F12↑; Tab is still physically down)
        assert!(!t2.on_raw_key(VK_F12_U16, true, true, false));
        assert!(t2.any_held());
        // Milliseconds later user releases Tab↑ (passes unswallowed with logical_win_down == false) -> fires confirm!
        assert!(t2.on_raw_key(VK_TAB_U16, true, false, false));
        assert!(!t2.any_held());

        // 5. Native non-PowerToys flow where Win↑ happens BEFORE Tab↑: must wait until Tab↑!
        let mut t3 = WinTabKeyTracker::new();
        assert!(!t3.on_raw_key(VK_LWIN_U16, false, false, true));
        assert!(!t3.on_raw_key(VK_TAB_U16, false, false, true));
        assert!(!t3.on_raw_key(VK_LWIN_U16, true, false, false)); // Win↑ first, Tab still held!
        assert!(t3.any_held(), "Must wait for Tab↑ when Win↑ is released first");
        assert!(t3.on_raw_key(VK_TAB_U16, true, false, false)); // Tab↑ second -> BOTH released -> confirm!
        assert!(!t3.any_held());

        // 6. Hold-to-fast-cycle tab_held() + Shift reverse full-release ("我要全松了才直接打开"):
        let mut t4 = WinTabKeyTracker::new();
        // Normal bare Shift typing must NEVER arm or trigger Win+Tab release!
        assert!(!t4.on_raw_key(VK_LSHIFT_U16, false, false, false));
        assert!(!t4.any_held());
        assert!(!t4.on_raw_key(VK_LSHIFT_U16, true, false, false));
        // Now Win↓ -> Tab↓ held (tab_held == true for fast repeat) -> Shift↓ added mid-cycle -> Tab↑ -> Win↑ -> Shift↑ last!
        assert!(!t4.on_raw_key(VK_LWIN_U16, false, false, true));
        assert!(!t4.on_raw_key(VK_F12_U16, false, true, false));
        assert!(t4.tab_held(), "Holding Tab/F12 must report tab_held() == true for fast cycling");
        assert!(!t4.on_raw_key(VK_LSHIFT_U16, false, false, false));
        assert!(!t4.on_raw_key(VK_F12_U16, true, true, false)); // Tab↑
        assert!(!t4.tab_held(), "Releasing Tab/F12 must immediately stop fast cycling");
        assert!(t4.any_held());
        assert!(!t4.on_raw_key(VK_LWIN_U16, true, false, false)); // Win↑ while Shift still held!
        assert!(t4.any_held(), "Must wait until Shift used in chord is also released");
        assert!(t4.on_raw_key(VK_LSHIFT_U16, true, false, false)); // Shift↑ -> ALL keys released -> confirm!
        assert!(!t4.any_held());

        // 7. Native 3D Alt+Tab Side Switcher tracker (Alt↓ -> F10↓ -> F10↑ -> Alt↑):
        let mut at = AltTabKeyTracker::new();
        assert!(!at.on_raw_key(VK_LMENU_U16, false, false, true));
        assert!(!at.on_raw_key(VK_F10_U16, false, true, true));
        assert!(at.tab_held());
        assert!(!at.on_raw_key(VK_F10_U16, true, true, true));
        assert!(!at.tab_held());
        assert!(at.any_held());
        assert!(at.on_raw_key(VK_LMENU_U16, true, false, false));
        assert!(!at.any_held());
    }

    #[test]
    fn top_edge_drag_snap_triggers_only_on_genuine_window_move_held_at_top_edge() {
        let mut st = TopEdgeDragState::default();
        // Initial press: records baseline rect, never triggers
        assert_eq!(st.step(true, 100, (200, 180, 900, 600), 190, 0, 1000), None);
        // Moving cursor to top edge WITHOUT moving window (e.g. selecting text) must NOT trigger
        assert_eq!(st.step(true, 100, (200, 180, 900, 600), 4, 0, 1300), None);
        // Resizing window (width changes) must NOT trigger
        assert_eq!(st.step(true, 100, (200, 10, 980, 600), 4, 0, 1600), None);
        // Genuine move (>=16px, same size) touching top edge starts dwell timer
        assert_eq!(st.step(true, 100, (240, 20, 900, 600), 5, 0, 2000), None);
        assert_eq!(st.step(true, 100, (245, 16, 900, 600), 4, 0, 2100), None);
        // Held >= 180ms at top edge -> fires once!
        assert_eq!(st.step(true, 100, (248, 12, 900, 600), 3, 0, 2200), Some(100));
        // Does not re-fire during the same drag
        assert_eq!(st.step(true, 100, (248, 12, 900, 600), 3, 0, 2500), None);
        // Release resets cleanly
        assert_eq!(st.step(false, 100, (248, 12, 900, 600), 3, 0, 2600), None);
        assert!(!st.confirmed_move);
    }

    #[test]
    fn pinned_bottom_zorder_guard_never_blocks_notopmost_demotion() {
        assert!(!should_force_bottom_zorder(false, HWND_TOP.0 as isize));
        assert!(should_force_bottom_zorder(true, HWND_TOP.0 as isize));
        assert!(should_force_bottom_zorder(true, HWND_TOPMOST.0 as isize));
        assert!(
            !should_force_bottom_zorder(true, HWND_NOTOPMOST.0 as isize),
            "HWND_NOTOPMOST must NEVER be rewritten to HWND_BOTTOM, or WS_EX_TOPMOST stays stuck above restored apps!"
        );
    }

    #[test]
    fn game_windows_are_exempt_from_invasive_win32_attach_and_minimize() {
        assert!(is_game_window_exempt_from_invasive_win32("VALORANT-Win64-Shipping", "VALORANTUnrealWindow"));
        assert!(is_game_window_exempt_from_invasive_win32("", "VALORANTUnrealWindow"));
        assert!(is_game_window_exempt_from_invasive_win32("League of Legends", "RiotWindowClass"));
        assert!(is_game_window_exempt_from_invasive_win32("DeltaForceClient-Win64-Shipping", "UnrealWindow"));
        assert!(!is_game_window_exempt_from_invasive_win32("msedge", "Chrome_WidgetWin_1"));
        assert!(!is_game_window_exempt_from_invasive_win32("WeChat", "WeChatMainWndForPC"));
    }
}
