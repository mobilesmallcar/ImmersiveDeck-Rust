use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};

/// Custom Win32 message sent from standalone `deck-alttab.exe` to `ImmersiveDeck.exe` (`WM_APP + 0x41`).
pub const WM_DECK_ALTTAB_BRIDGE: u32 = 0x8041;
pub const ALTTAB_BRIDGE_STEP_FWD: usize = 1;
pub const ALTTAB_BRIDGE_STEP_REV: usize = 2;
pub const ALTTAB_BRIDGE_CONFIRM: usize = 3;
pub const ALTTAB_BRIDGE_CANCEL: usize = 4;
pub const WINTAB_BRIDGE_STEP_FWD: usize = 5;
pub const WINTAB_BRIDGE_STEP_REV: usize = 6;
pub const WINTAB_BRIDGE_CONFIRM: usize = 7;
pub const WINTAB_BRIDGE_CANCEL: usize = 8;
pub const WIND_BRIDGE_TOGGLE: usize = 9;

pub const VK_TAB_U32: u32 = 0x09;
pub const VK_SHIFT_U32: u32 = 0x10;
pub const VK_CONTROL_U32: u32 = 0x11;
pub const VK_MENU_U32: u32 = 0x12;
pub const VK_ESCAPE_U32: u32 = 0x1B;
pub const VK_D_U32: u32 = 0x44;
pub const VK_LWIN_U32: u32 = 0x5B;
pub const VK_RWIN_U32: u32 = 0x5C;
pub const VK_LSHIFT_U32: u32 = 0xA0;
pub const VK_RSHIFT_U32: u32 = 0xA1;
pub const VK_LCONTROL_U32: u32 = 0xA2;
pub const VK_RCONTROL_U32: u32 = 0xA3;
pub const VK_LMENU_U32: u32 = 0xA4;
pub const VK_RMENU_U32: u32 = 0xA5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookDisposition {
    PassThrough,
    PassThroughWithMenuSuppress,
    Swallow { suppress_menu_tap: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeAction {
    StepFwd,
    StepRev,
    Confirm,
    Cancel,
    WinTabStepFwd,
    WinTabStepRev,
    WinTabConfirm,
    WinTabCancel,
    WinDToggle,
}

impl BridgeAction {
    pub const fn to_wparam(self) -> usize {
        match self {
            Self::StepFwd => ALTTAB_BRIDGE_STEP_FWD,
            Self::StepRev => ALTTAB_BRIDGE_STEP_REV,
            Self::Confirm => ALTTAB_BRIDGE_CONFIRM,
            Self::Cancel => ALTTAB_BRIDGE_CANCEL,
            Self::WinTabStepFwd => WINTAB_BRIDGE_STEP_FWD,
            Self::WinTabStepRev => WINTAB_BRIDGE_STEP_REV,
            Self::WinTabConfirm => WINTAB_BRIDGE_CONFIRM,
            Self::WinTabCancel => WINTAB_BRIDGE_CANCEL,
            Self::WinDToggle => WIND_BRIDGE_TOGGLE,
        }
    }

    pub const fn from_wparam(wparam: usize) -> Option<Self> {
        match wparam {
            ALTTAB_BRIDGE_STEP_FWD => Some(Self::StepFwd),
            ALTTAB_BRIDGE_STEP_REV => Some(Self::StepRev),
            ALTTAB_BRIDGE_CONFIRM => Some(Self::Confirm),
            ALTTAB_BRIDGE_CANCEL => Some(Self::Cancel),
            WINTAB_BRIDGE_STEP_FWD => Some(Self::WinTabStepFwd),
            WINTAB_BRIDGE_STEP_REV => Some(Self::WinTabStepRev),
            WINTAB_BRIDGE_CONFIRM => Some(Self::WinTabConfirm),
            WINTAB_BRIDGE_CANCEL => Some(Self::WinTabCancel),
            WIND_BRIDGE_TOGGLE => Some(Self::WinDToggle),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ActiveChord {
    #[default]
    None,
    AltTab,
    WinTab,
}

#[derive(Debug, Clone, Default)]
pub struct AltTabHookMachine {
    lalt_down: bool,
    ralt_down: bool,
    lwin_down: bool,
    rwin_down: bool,
    lshift_down: bool,
    rshift_down: bool,
    tab_phys_down: bool,
    win_d_active: bool,
    win_d_held: bool,
    active: ActiveChord,
    last_step_ms: u64,
    watchdog_idle_ticks: u8,
}

impl AltTabHookMachine {
    pub const fn new() -> Self {
        Self {
            lalt_down: false,
            ralt_down: false,
            lwin_down: false,
            rwin_down: false,
            lshift_down: false,
            rshift_down: false,
            tab_phys_down: false,
            win_d_active: false,
            win_d_held: false,
            active: ActiveChord::None,
            last_step_ms: 0,
            watchdog_idle_ticks: 0,
        }
    }

    pub const fn is_session_active(&self) -> bool {
        !matches!(self.active, ActiveChord::None)
    }

    pub const fn is_win_d_active(&self) -> bool {
        self.win_d_active || self.win_d_held
    }

    /// Handles `Win + D` directly at the micro-bridge level (works for BOTH local physical keyboards
    /// and remote desktop `SendInput` like ToDesk/RDP, swallows `D` so Windows Explorer's ShowDesktop
    /// never fights ImmersiveDeck's two-way toggle, and passes through untouched in fullscreen games or Ctrl+Win+D!).
    pub fn on_win_d_key(
        &mut self,
        vkey: u32,
        is_keyup: bool,
        os_win_down: bool,
        os_alt_down: bool,
        os_ctrl_down: bool,
        host_ready: bool,
    ) -> Option<(HookDisposition, Option<BridgeAction>)> {
        match vkey {
            VK_LWIN_U32 | VK_RWIN_U32 => {
                if is_keyup && (self.win_d_active || self.win_d_held) {
                    if vkey == VK_LWIN_U32 {
                        self.lwin_down = false;
                    } else {
                        self.rwin_down = false;
                    }
                    self.win_d_active = false;
                    self.win_d_held = false;
                    return Some((HookDisposition::PassThroughWithMenuSuppress, None));
                }
                None
            }
            VK_D_U32 => {
                if is_keyup {
                    if self.win_d_held {
                        self.win_d_held = false;
                        return Some((HookDisposition::Swallow { suppress_menu_tap: false }, None));
                    }
                    return None;
                }
                let win_held = self.lwin_down || self.rwin_down || os_win_down;
                if !win_held || os_alt_down || os_ctrl_down || !host_ready {
                    return None;
                }
                if self.win_d_held {
                    return Some((HookDisposition::Swallow { suppress_menu_tap: false }, None));
                }
                self.win_d_held = true;
                self.win_d_active = true;
                Some((
                    HookDisposition::Swallow { suppress_menu_tap: true },
                    Some(BridgeAction::WinDToggle),
                ))
            }
            _ => None,
        }
    }

    pub fn on_key(
        &mut self,
        vkey: u32,
        is_keyup: bool,
        is_injected: bool,
        os_alt_down: bool,
        os_win_down: bool,
        os_shift_down: bool,
        host_ready: bool,
        now_ms: u64,
    ) -> (HookDisposition, Option<BridgeAction>) {
        if is_injected {
            return (HookDisposition::PassThrough, None);
        }
        match vkey {
            VK_LMENU_U32 => {
                self.lalt_down = !is_keyup;
                if is_keyup && self.active == ActiveChord::AltTab && !self.ralt_down {
                    self.active = ActiveChord::None;
                    self.tab_phys_down = false;
                    self.watchdog_idle_ticks = 0;
                    return (HookDisposition::PassThrough, Some(BridgeAction::Confirm));
                }
                (HookDisposition::PassThrough, None)
            }
            VK_RMENU_U32 | VK_MENU_U32 => {
                self.ralt_down = !is_keyup;
                if vkey == VK_MENU_U32 && is_keyup {
                    self.lalt_down = false;
                }
                if is_keyup
                    && self.active == ActiveChord::AltTab
                    && !self.lalt_down
                    && !self.ralt_down
                {
                    self.active = ActiveChord::None;
                    self.tab_phys_down = false;
                    self.watchdog_idle_ticks = 0;
                    return (HookDisposition::PassThrough, Some(BridgeAction::Confirm));
                }
                (HookDisposition::PassThrough, None)
            }
            VK_LWIN_U32 => {
                self.lwin_down = !is_keyup;
                if is_keyup && self.active == ActiveChord::WinTab && !self.rwin_down {
                    if !self.tab_phys_down {
                        self.active = ActiveChord::None;
                        self.watchdog_idle_ticks = 0;
                        return (
                            HookDisposition::PassThroughWithMenuSuppress,
                            Some(BridgeAction::WinTabConfirm),
                        );
                    }
                    return (HookDisposition::PassThroughWithMenuSuppress, None);
                }
                (HookDisposition::PassThrough, None)
            }
            VK_RWIN_U32 => {
                self.rwin_down = !is_keyup;
                if is_keyup && self.active == ActiveChord::WinTab && !self.lwin_down {
                    if !self.tab_phys_down {
                        self.active = ActiveChord::None;
                        self.watchdog_idle_ticks = 0;
                        return (
                            HookDisposition::PassThroughWithMenuSuppress,
                            Some(BridgeAction::WinTabConfirm),
                        );
                    }
                    return (HookDisposition::PassThroughWithMenuSuppress, None);
                }
                (HookDisposition::PassThrough, None)
            }
            VK_LSHIFT_U32 => {
                self.lshift_down = !is_keyup;
                (HookDisposition::PassThrough, None)
            }
            VK_RSHIFT_U32 | VK_SHIFT_U32 => {
                self.rshift_down = !is_keyup;
                if vkey == VK_SHIFT_U32 && is_keyup {
                    self.lshift_down = false;
                }
                (HookDisposition::PassThrough, None)
            }
            VK_TAB_U32 => {
                // Trust tracked physical modifier down state OR OS live modifier flags
                // (never wipe tracked lalt_down/lwin_down here because GetAsyncKeyState can lag inside WH_KEYBOARD_LL!)
                let alt_held = self.lalt_down || self.ralt_down || os_alt_down;
                let win_held = self.lwin_down || self.rwin_down || os_win_down;

                if is_keyup {
                    self.tab_phys_down = false;
                    match self.active {
                        ActiveChord::AltTab => {
                            if !self.lalt_down && !self.ralt_down && !os_alt_down {
                                self.active = ActiveChord::None;
                                self.watchdog_idle_ticks = 0;
                                return (
                                    HookDisposition::Swallow { suppress_menu_tap: false },
                                    Some(BridgeAction::Confirm),
                                );
                            }
                            return (HookDisposition::Swallow { suppress_menu_tap: false }, None);
                        }
                        ActiveChord::WinTab => {
                            if !self.lwin_down && !self.rwin_down && !os_win_down {
                                self.active = ActiveChord::None;
                                self.watchdog_idle_ticks = 0;
                                return (
                                    HookDisposition::Swallow { suppress_menu_tap: false },
                                    Some(BridgeAction::WinTabConfirm),
                                );
                            }
                            return (HookDisposition::Swallow { suppress_menu_tap: false }, None);
                        }
                        ActiveChord::None => return (HookDisposition::PassThrough, None),
                    }
                }

                // Keydown
                if !host_ready {
                    self.active = ActiveChord::None;
                    self.tab_phys_down = false;
                    self.watchdog_idle_ticks = 0;
                    return (HookDisposition::PassThrough, None);
                }

                let target_chord = match self.active {
                    ActiveChord::AltTab => ActiveChord::AltTab,
                    ActiveChord::WinTab => ActiveChord::WinTab,
                    ActiveChord::None => {
                        if win_held && !alt_held {
                            ActiveChord::WinTab
                        } else if alt_held {
                            ActiveChord::AltTab
                        } else {
                            return (HookDisposition::PassThrough, None);
                        }
                    }
                };

                let was_active = self.active == target_chord;
                let was_tab_down = self.tab_phys_down;
                self.active = target_chord;
                self.tab_phys_down = true;
                self.watchdog_idle_ticks = 0;

                let throttle_ms = if target_chord == ActiveChord::WinTab { 75 } else { 65 };
                if was_active && was_tab_down && now_ms.saturating_sub(self.last_step_ms) < throttle_ms {
                    return (HookDisposition::Swallow { suppress_menu_tap: false }, None);
                }
                self.last_step_ms = now_ms;
                let shift_held = self.lshift_down || self.rshift_down || os_shift_down;
                let action = match (target_chord, shift_held) {
                    (ActiveChord::AltTab, false) => BridgeAction::StepFwd,
                    (ActiveChord::AltTab, true) => BridgeAction::StepRev,
                    (ActiveChord::WinTab, false) => BridgeAction::WinTabStepFwd,
                    (ActiveChord::WinTab, true) => BridgeAction::WinTabStepRev,
                    (ActiveChord::None, _) => return (HookDisposition::PassThrough, None),
                };
                (
                    HookDisposition::Swallow {
                        suppress_menu_tap: !was_active,
                    },
                    Some(action),
                )
            }
            VK_ESCAPE_U32 => match self.active {
                ActiveChord::AltTab => {
                    if !is_keyup {
                        self.active = ActiveChord::None;
                        self.tab_phys_down = false;
                        self.watchdog_idle_ticks = 0;
                        return (
                            HookDisposition::Swallow { suppress_menu_tap: false },
                            Some(BridgeAction::Cancel),
                        );
                    }
                    (HookDisposition::Swallow { suppress_menu_tap: false }, None)
                }
                ActiveChord::WinTab => {
                    if !is_keyup {
                        self.active = ActiveChord::None;
                        self.tab_phys_down = false;
                        self.watchdog_idle_ticks = 0;
                        return (
                            HookDisposition::Swallow { suppress_menu_tap: false },
                            Some(BridgeAction::WinTabCancel),
                        );
                    }
                    (HookDisposition::Swallow { suppress_menu_tap: false }, None)
                }
                ActiveChord::None => (HookDisposition::PassThrough, None),
            },
            _ => (HookDisposition::PassThrough, None),
        }
    }

    pub fn poll_watchdog(
        &mut self,
        os_alt_down: bool,
        os_win_down: bool,
        os_tab_down: bool,
    ) -> Option<BridgeAction> {
        match self.active {
            ActiveChord::None => {
                self.watchdog_idle_ticks = 0;
                if !os_alt_down {
                    self.lalt_down = false;
                    self.ralt_down = false;
                }
                if !os_win_down {
                    self.lwin_down = false;
                    self.rwin_down = false;
                    self.win_d_active = false;
                    self.win_d_held = false;
                }
                if !os_tab_down {
                    self.tab_phys_down = false;
                }
                None
            }
            ActiveChord::AltTab => {
                if !os_alt_down {
                    self.watchdog_idle_ticks = self.watchdog_idle_ticks.saturating_add(1);
                    if self.watchdog_idle_ticks >= 2 {
                        self.watchdog_idle_ticks = 0;
                        self.lalt_down = false;
                        self.ralt_down = false;
                        self.tab_phys_down = false;
                        self.active = ActiveChord::None;
                        return Some(BridgeAction::Confirm);
                    }
                } else {
                    self.watchdog_idle_ticks = 0;
                }
                None
            }
            ActiveChord::WinTab => {
                if !os_win_down && !os_tab_down {
                    self.watchdog_idle_ticks = self.watchdog_idle_ticks.saturating_add(1);
                    if self.watchdog_idle_ticks >= 2 {
                        self.watchdog_idle_ticks = 0;
                        self.lwin_down = false;
                        self.rwin_down = false;
                        self.tab_phys_down = false;
                        self.active = ActiveChord::None;
                        return Some(BridgeAction::WinTabConfirm);
                    }
                } else {
                    self.watchdog_idle_ticks = 0;
                }
                None
            }
        }
    }
}

pub struct DeckAltTabSupervisor {
    child: Option<Child>,
}

#[cfg(imdeck_embedded_bridge)]
static EMBEDDED_BRIDGE_EXE: &[u8] = include_bytes!(env!("IMDECK_EMBED_BRIDGE_PATH"));

fn ensure_embedded_bridge_extracted() -> Option<PathBuf> {
    #[cfg(imdeck_embedded_bridge)]
    {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())))?;
        let dir = base.join("ImmersiveDeck").join("runtime");
        let _ = std::fs::create_dir_all(&dir);
        let target = dir.join("deck-alttab.exe");
        let needs_write = match std::fs::metadata(&target) {
            Ok(m) => m.len() != EMBEDDED_BRIDGE_EXE.len() as u64,
            Err(_) => true,
        };
        if needs_write {
            if let Err(_) = std::fs::write(&target, EMBEDDED_BRIDGE_EXE) {
                // If an older bridge binary is currently running and locked, reuse it if non-empty
                if target.is_file() {
                    return Some(target);
                }
                return None;
            }
        }
        if target.is_file() {
            return Some(target);
        }
        None
    }
    #[cfg(not(imdeck_embedded_bridge))]
    {
        None
    }
}

impl DeckAltTabSupervisor {
    pub const fn new() -> Self {
        Self { child: None }
    }

    pub fn resolve_bridge_exe() -> Option<PathBuf> {
        let cur = std::env::current_exe().ok()?;
        let dir = cur.parent()?;
        for base in [dir.to_path_buf(), dir.join("runtime")] {
            for name in ["deck-alttab.exe", "deck_alttab.exe"] {
                let cand = base.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
        ensure_embedded_bridge_extracted()
    }

    pub fn sync(&mut self, enabled: bool, host_hwnd: isize) {
        if let Some(ref mut c) = self.child {
            if let Ok(Some(_)) = c.try_wait() {
                self.child = None;
            }
        }
        if !enabled || host_hwnd == 0 {
            self.stop();
            return;
        }
        if self.child.is_some() {
            return;
        }
        if let Some(exe) = Self::resolve_bridge_exe() {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let my_pid = std::process::id();
            if let Ok(child) = Command::new(exe)
                .args([
                    "--host-hwnd",
                    &host_hwnd.to_string(),
                    "--host-pid",
                    &my_pid.to_string(),
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
            {
                self.child = Some(child);
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for DeckAltTabSupervisor {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Reorders card indices so the currently active foreground card (`fg_key`, e.g. `"win-12345"` or `"web-2"`)
/// sits at index `0`, preserving relative Z-order (MRU) of all other cards so a single `Alt+Tab` tap (`idx = 1`)
/// always switches to the immediately previous window!
pub fn promote_foreground_card_order(keys: &[String], fg_key: &str) -> Vec<usize> {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    if !fg_key.is_empty() {
        if let Some(pos) = keys.iter().position(|k| k == fg_key) {
            if pos > 0 {
                let idx = order.remove(pos);
                order.insert(0, idx);
            }
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_and_reverse_alt_tab_steps_and_confirms_even_when_os_alt_lags() {
        let mut m = AltTabHookMachine::new();
        assert_eq!(
            m.on_key(VK_LMENU_U32, false, false, false, false, false, true, 100),
            (HookDisposition::PassThrough, None)
        );
        // Even if GetAsyncKeyState(VK_MENU) lags (os_alt_down == false), tracked lalt_down MUST hold!
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, false, false, false, true, 115),
            (
                HookDisposition::Swallow { suppress_menu_tap: true },
                Some(BridgeAction::StepFwd)
            )
        );
        assert_eq!(
            m.on_key(VK_TAB_U32, true, false, true, false, false, true, 150),
            (HookDisposition::Swallow { suppress_menu_tap: false }, None)
        );
        // Hold Shift + tap Tab -> StepRev
        let _ = m.on_key(VK_LSHIFT_U32, false, false, true, false, true, true, 200);
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, false, true, true, 220),
            (
                HookDisposition::Swallow { suppress_menu_tap: false },
                Some(BridgeAction::StepRev)
            )
        );
        let _ = m.on_key(VK_TAB_U32, true, false, true, false, true, true, 240);
        assert_eq!(
            m.on_key(VK_LMENU_U32, true, false, false, false, true, true, 280),
            (HookDisposition::PassThrough, Some(BridgeAction::Confirm))
        );
        assert!(!m.is_session_active());
    }

    #[test]
    fn wintab_supports_tap_step_hold_repeat_shift_reverse_and_either_order_release() {
        let mut m = AltTabHookMachine::new();
        // Hold Win + tap Tab -> WinTabStepFwd
        assert_eq!(
            m.on_key(VK_LWIN_U32, false, false, false, false, false, true, 100),
            (HookDisposition::PassThrough, None)
        );
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, false, true, false, true, 120),
            (
                HookDisposition::Swallow { suppress_menu_tap: true },
                Some(BridgeAction::WinTabStepFwd)
            )
        );
        // Release Tab ONLY while still holding Win -> stays open (no premature confirm!)
        assert_eq!(
            m.on_key(VK_TAB_U32, true, false, false, true, false, true, 160),
            (HookDisposition::Swallow { suppress_menu_tap: false }, None)
        );
        assert!(m.is_session_active());

        // Tap Tab again -> steps forward again
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, false, true, false, true, 220),
            (
                HookDisposition::Swallow { suppress_menu_tap: false },
                Some(BridgeAction::WinTabStepFwd)
            )
        );
        // Hold Tab auto-repeat (< 75ms throttled, >= 75ms repeats, +Shift reverses)
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, false, true, false, true, 260),
            (HookDisposition::Swallow { suppress_menu_tap: false }, None)
        );
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, false, true, true, true, 305),
            (
                HookDisposition::Swallow { suppress_menu_tap: false },
                Some(BridgeAction::WinTabStepRev)
            )
        );
        // Case A: Release Win BEFORE releasing Tab -> waits until Tab also releases, then emits WinTabConfirm!
        assert_eq!(
            m.on_key(VK_LWIN_U32, true, false, false, false, false, true, 340),
            (HookDisposition::PassThroughWithMenuSuppress, None)
        );
        assert!(m.is_session_active());
        assert_eq!(
            m.on_key(VK_TAB_U32, true, false, false, false, false, true, 355),
            (
                HookDisposition::Swallow { suppress_menu_tap: false },
                Some(BridgeAction::WinTabConfirm)
            )
        );
        assert!(!m.is_session_active());

        // Case B: Release Tab first, then release Win -> emits WinTabConfirm on Win release!
        let _ = m.on_key(VK_LWIN_U32, false, false, false, true, false, true, 500);
        let _ = m.on_key(VK_TAB_U32, false, false, false, true, false, true, 520);
        let _ = m.on_key(VK_TAB_U32, true, false, false, true, false, true, 550);
        assert!(m.is_session_active());
        assert_eq!(
            m.on_key(VK_LWIN_U32, true, false, false, false, false, true, 600),
            (
                HookDisposition::PassThroughWithMenuSuppress,
                Some(BridgeAction::WinTabConfirm)
            )
        );
        assert!(!m.is_session_active());
    }

    #[test]
    fn hold_repeat_throttles_under_65ms_and_flips_direction_with_shift() {
        let mut m = AltTabHookMachine::new();
        let _ = m.on_key(VK_LMENU_U32, false, false, true, false, false, true, 1000);
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, false, false, true, 1010),
            (
                HookDisposition::Swallow { suppress_menu_tap: true },
                Some(BridgeAction::StepFwd)
            )
        );
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, false, false, true, 1035),
            (HookDisposition::Swallow { suppress_menu_tap: false }, None)
        );
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, false, false, true, 1085),
            (
                HookDisposition::Swallow { suppress_menu_tap: false },
                Some(BridgeAction::StepFwd)
            )
        );
        let _ = m.on_key(VK_LSHIFT_U32, false, false, true, false, true, true, 1150);
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, false, true, true, 1165),
            (
                HookDisposition::Swallow { suppress_menu_tap: false },
                Some(BridgeAction::StepRev)
            )
        );
    }

    #[test]
    fn escape_cancels_active_session_and_swallows_escape() {
        let mut m = AltTabHookMachine::new();
        let _ = m.on_key(VK_LMENU_U32, false, false, true, false, false, true, 100);
        let _ = m.on_key(VK_TAB_U32, false, false, true, false, false, true, 110);
        assert!(m.is_session_active());

        assert_eq!(
            m.on_key(VK_ESCAPE_U32, false, false, true, false, false, true, 150),
            (
                HookDisposition::Swallow { suppress_menu_tap: false },
                Some(BridgeAction::Cancel)
            )
        );
        assert!(!m.is_session_active());
        assert_eq!(
            m.on_key(VK_LMENU_U32, true, false, false, false, false, true, 200),
            (HookDisposition::PassThrough, None)
        );
    }

    #[test]
    fn passes_through_untouched_when_host_not_ready_or_injected() {
        let mut m = AltTabHookMachine::new();
        let _ = m.on_key(VK_LMENU_U32, false, false, true, false, false, false, 100);
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, false, false, false, 110),
            (HookDisposition::PassThrough, None)
        );
        assert!(!m.is_session_active());

        assert_eq!(
            m.on_key(VK_TAB_U32, false, true, true, false, false, true, 130),
            (HookDisposition::PassThrough, None)
        );
        assert!(!m.is_session_active());
    }

    #[test]
    fn watchdog_self_heals_missed_keyup_after_two_ticks() {
        let mut m = AltTabHookMachine::new();
        let _ = m.on_key(VK_LMENU_U32, false, false, true, false, false, true, 100);
        let _ = m.on_key(VK_TAB_U32, false, false, true, false, false, true, 120);
        assert!(m.is_session_active());

        assert_eq!(m.poll_watchdog(true, false, false), None);
        // First released tick waits 1 tick to guard transient glitches
        assert_eq!(m.poll_watchdog(false, false, false), None);
        // Second consecutive tick confirms cleanly
        assert_eq!(m.poll_watchdog(false, false, false), Some(BridgeAction::Confirm));
        assert!(!m.is_session_active());
    }

    #[test]
    fn promote_foreground_card_order_puts_live_foreground_at_slot_zero_preserving_mru() {
        let keys = vec![
            "web-1".to_string(),
            "win-100".to_string(),
            "win-200".to_string(),
            "win-300".to_string(),
        ];
        assert_eq!(
            promote_foreground_card_order(&keys, "win-200"),
            vec![2, 0, 1, 3]
        );
        assert_eq!(
            promote_foreground_card_order(&keys, "unknown"),
            vec![0, 1, 2, 3]
        );
    }

    #[test]
    fn win_d_bridge_swallows_local_and_remote_and_skips_ctrl_or_bare_d() {
        let mut m = AltTabHookMachine::new();
        // Bare D -> pass through
        assert_eq!(m.on_win_d_key(VK_D_U32, false, false, false, false, true), None);
        // Ctrl+Win+D (Windows virtual desktop) -> pass through
        assert_eq!(m.on_win_d_key(VK_D_U32, false, true, false, true, true), None);
        // Fullscreen game (host_ready == false) -> pass through
        assert_eq!(m.on_win_d_key(VK_D_U32, false, true, false, false, false), None);
        // Win+D (works identically for local or ToDesk SendInput when os_win == true!)
        assert_eq!(
            m.on_win_d_key(VK_D_U32, false, true, false, false, true),
            Some((
                HookDisposition::Swallow { suppress_menu_tap: true },
                Some(BridgeAction::WinDToggle)
            ))
        );
        // Key repeat while D held -> swallow, do not re-emit
        assert_eq!(
            m.on_win_d_key(VK_D_U32, false, true, false, false, true),
            Some((HookDisposition::Swallow { suppress_menu_tap: false }, None))
        );
        // D keyup -> swallow
        assert_eq!(
            m.on_win_d_key(VK_D_U32, true, true, false, false, true),
            Some((HookDisposition::Swallow { suppress_menu_tap: false }, None))
        );
        // Tapping D a second time while still holding Win -> emits 2nd toggle!
        assert_eq!(
            m.on_win_d_key(VK_D_U32, false, true, false, false, true),
            Some((
                HookDisposition::Swallow { suppress_menu_tap: true },
                Some(BridgeAction::WinDToggle)
            ))
        );
        assert_eq!(
            m.on_win_d_key(VK_D_U32, true, true, false, false, true),
            Some((HookDisposition::Swallow { suppress_menu_tap: false }, None))
        );
        // Releasing Win suppresses Start Menu pop and clears active state
        assert_eq!(
            m.on_win_d_key(VK_LWIN_U32, true, false, false, false, true),
            Some((HookDisposition::PassThroughWithMenuSuppress, None))
        );
        assert!(!m.is_win_d_active());
    }
}
