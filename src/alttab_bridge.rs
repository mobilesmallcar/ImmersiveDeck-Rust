use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};

/// Custom Win32 message sent from standalone `deck-alttab.exe` to `ImmersiveDeck.exe` (`WM_APP + 0x41`).
pub const WM_DECK_ALTTAB_BRIDGE: u32 = 0x8041;
pub const ALTTAB_BRIDGE_STEP_FWD: usize = 1;
pub const ALTTAB_BRIDGE_STEP_REV: usize = 2;
pub const ALTTAB_BRIDGE_CONFIRM: usize = 3;
pub const ALTTAB_BRIDGE_CANCEL: usize = 4;

pub const VK_TAB_U32: u32 = 0x09;
pub const VK_SHIFT_U32: u32 = 0x10;
pub const VK_MENU_U32: u32 = 0x12;
pub const VK_ESCAPE_U32: u32 = 0x1B;
pub const VK_LSHIFT_U32: u32 = 0xA0;
pub const VK_RSHIFT_U32: u32 = 0xA1;
pub const VK_LMENU_U32: u32 = 0xA4;
pub const VK_RMENU_U32: u32 = 0xA5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookDisposition {
    PassThrough,
    Swallow { suppress_menu_tap: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeAction {
    StepFwd,
    StepRev,
    Confirm,
    Cancel,
}

impl BridgeAction {
    pub const fn to_wparam(self) -> usize {
        match self {
            Self::StepFwd => ALTTAB_BRIDGE_STEP_FWD,
            Self::StepRev => ALTTAB_BRIDGE_STEP_REV,
            Self::Confirm => ALTTAB_BRIDGE_CONFIRM,
            Self::Cancel => ALTTAB_BRIDGE_CANCEL,
        }
    }

    pub const fn from_wparam(wparam: usize) -> Option<Self> {
        match wparam {
            ALTTAB_BRIDGE_STEP_FWD => Some(Self::StepFwd),
            ALTTAB_BRIDGE_STEP_REV => Some(Self::StepRev),
            ALTTAB_BRIDGE_CONFIRM => Some(Self::Confirm),
            ALTTAB_BRIDGE_CANCEL => Some(Self::Cancel),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AltTabHookMachine {
    lalt_down: bool,
    ralt_down: bool,
    lshift_down: bool,
    rshift_down: bool,
    tab_phys_down: bool,
    session_active: bool,
    last_step_ms: u64,
}

impl AltTabHookMachine {
    pub const fn new() -> Self {
        Self {
            lalt_down: false,
            ralt_down: false,
            lshift_down: false,
            rshift_down: false,
            tab_phys_down: false,
            session_active: false,
            last_step_ms: 0,
        }
    }

    pub const fn is_session_active(&self) -> bool {
        self.session_active
    }

    pub fn on_key(
        &mut self,
        vkey: u32,
        is_keyup: bool,
        is_injected: bool,
        os_alt_down: bool,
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
                if is_keyup && self.session_active && !self.ralt_down {
                    self.session_active = false;
                    self.tab_phys_down = false;
                    return (HookDisposition::PassThrough, Some(BridgeAction::Confirm));
                }
                (HookDisposition::PassThrough, None)
            }
            VK_RMENU_U32 | VK_MENU_U32 => {
                self.ralt_down = !is_keyup;
                if vkey == VK_MENU_U32 && is_keyup {
                    self.lalt_down = false;
                }
                if is_keyup && self.session_active && !self.lalt_down && !self.ralt_down {
                    self.session_active = false;
                    self.tab_phys_down = false;
                    return (HookDisposition::PassThrough, Some(BridgeAction::Confirm));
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
                if !os_alt_down {
                    self.lalt_down = false;
                    self.ralt_down = false;
                }
                let alt_held = self.lalt_down || self.ralt_down || os_alt_down;
                if is_keyup {
                    self.tab_phys_down = false;
                    if self.session_active {
                        return (HookDisposition::Swallow { suppress_menu_tap: false }, None);
                    }
                    return (HookDisposition::PassThrough, None);
                }
                if !alt_held || !host_ready {
                    if !host_ready {
                        self.session_active = false;
                        self.tab_phys_down = false;
                    }
                    return (HookDisposition::PassThrough, None);
                }
                let was_active = self.session_active;
                let was_tab_down = self.tab_phys_down;
                self.session_active = true;
                self.tab_phys_down = true;
                if was_active && was_tab_down && now_ms.saturating_sub(self.last_step_ms) < 65 {
                    return (HookDisposition::Swallow { suppress_menu_tap: false }, None);
                }
                self.last_step_ms = now_ms;
                let shift_held = self.lshift_down || self.rshift_down || os_shift_down;
                let action = if shift_held {
                    BridgeAction::StepRev
                } else {
                    BridgeAction::StepFwd
                };
                (
                    HookDisposition::Swallow {
                        suppress_menu_tap: !was_active,
                    },
                    Some(action),
                )
            }
            VK_ESCAPE_U32 => {
                if self.session_active {
                    if !is_keyup {
                        self.session_active = false;
                        self.tab_phys_down = false;
                        return (
                            HookDisposition::Swallow { suppress_menu_tap: false },
                            Some(BridgeAction::Cancel),
                        );
                    }
                    return (HookDisposition::Swallow { suppress_menu_tap: false }, None);
                }
                (HookDisposition::PassThrough, None)
            }
            _ => (HookDisposition::PassThrough, None),
        }
    }

    pub fn poll_watchdog(&mut self, os_alt_down: bool) -> Option<BridgeAction> {
        if !os_alt_down {
            self.lalt_down = false;
            self.ralt_down = false;
            self.tab_phys_down = false;
            if self.session_active {
                self.session_active = false;
                return Some(BridgeAction::Confirm);
            }
        }
        None
    }
}

pub struct DeckAltTabSupervisor {
    child: Option<Child>,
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
        None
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
    fn forward_and_reverse_alt_tab_steps_and_confirms_without_swallowing_alt_keyup() {
        let mut m = AltTabHookMachine::new();
        // LAlt down passes through so OS modifier state stays honest
        assert_eq!(
            m.on_key(VK_LMENU_U32, false, false, true, false, true, 100),
            (HookDisposition::PassThrough, None)
        );
        // First Tab press swallows with suppress_menu_tap=true and emits StepFwd
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, false, true, 120),
            (
                HookDisposition::Swallow { suppress_menu_tap: true },
                Some(BridgeAction::StepFwd)
            )
        );
        // Tab keyup is swallowed while session is active
        assert_eq!(
            m.on_key(VK_TAB_U32, true, false, true, false, true, 160),
            (HookDisposition::Swallow { suppress_menu_tap: false }, None)
        );
        // Press LShift + tap Tab again -> StepRev (suppress_menu_tap=false since session already active)
        assert_eq!(
            m.on_key(VK_LSHIFT_U32, false, false, true, true, true, 220),
            (HookDisposition::PassThrough, None)
        );
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, true, true, 240),
            (
                HookDisposition::Swallow { suppress_menu_tap: false },
                Some(BridgeAction::StepRev)
            )
        );
        assert_eq!(
            m.on_key(VK_TAB_U32, true, false, true, true, true, 260),
            (HookDisposition::Swallow { suppress_menu_tap: false }, None)
        );
        // Release LAlt -> MUST pass through Alt keyup (never stuck Alt!) AND emit Confirm
        assert_eq!(
            m.on_key(VK_LMENU_U32, true, false, false, true, true, 300),
            (HookDisposition::PassThrough, Some(BridgeAction::Confirm))
        );
        assert!(!m.is_session_active());
    }

    #[test]
    fn hold_repeat_throttles_under_65ms_and_flips_direction_with_shift() {
        let mut m = AltTabHookMachine::new();
        let _ = m.on_key(VK_LMENU_U32, false, false, true, false, true, 1000);
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, false, true, 1010),
            (
                HookDisposition::Swallow { suppress_menu_tap: true },
                Some(BridgeAction::StepFwd)
            )
        );
        // Auto-repeat 25ms later (< 65ms): still swallowed, but throttled (no duplicate step spam)
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, false, true, 1035),
            (HookDisposition::Swallow { suppress_menu_tap: false }, None)
        );
        // Auto-repeat at +75ms (>= 65ms): emits next StepFwd
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, false, true, 1085),
            (
                HookDisposition::Swallow { suppress_menu_tap: false },
                Some(BridgeAction::StepFwd)
            )
        );
        // Hold Shift mid-cycle at +80ms -> flips to StepRev
        let _ = m.on_key(VK_LSHIFT_U32, false, false, true, true, true, 1150);
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, true, true, 1165),
            (
                HookDisposition::Swallow { suppress_menu_tap: false },
                Some(BridgeAction::StepRev)
            )
        );
    }

    #[test]
    fn escape_cancels_active_session_and_swallows_escape() {
        let mut m = AltTabHookMachine::new();
        let _ = m.on_key(VK_LMENU_U32, false, false, true, false, true, 100);
        let _ = m.on_key(VK_TAB_U32, false, false, true, false, true, 110);
        assert!(m.is_session_active());

        assert_eq!(
            m.on_key(VK_ESCAPE_U32, false, false, true, false, true, 150),
            (
                HookDisposition::Swallow { suppress_menu_tap: false },
                Some(BridgeAction::Cancel)
            )
        );
        assert!(!m.is_session_active());
        // Releasing Alt after Esc cancel must NOT emit Confirm!
        assert_eq!(
            m.on_key(VK_LMENU_U32, true, false, false, false, true, 200),
            (HookDisposition::PassThrough, None)
        );
    }

    #[test]
    fn passes_through_untouched_when_host_not_ready_or_injected() {
        let mut m = AltTabHookMachine::new();
        let _ = m.on_key(VK_LMENU_U32, false, false, true, false, false, 100);
        // Fullscreen game active or ImmersiveDeck closed (`host_ready == false`) -> PassThrough!
        assert_eq!(
            m.on_key(VK_TAB_U32, false, false, true, false, false, 110),
            (HookDisposition::PassThrough, None)
        );
        assert!(!m.is_session_active());

        // Injected synthetic key (`is_injected == true`) -> PassThrough!
        assert_eq!(
            m.on_key(VK_TAB_U32, false, true, true, false, true, 130),
            (HookDisposition::PassThrough, None)
        );
        assert!(!m.is_session_active());
    }

    #[test]
    fn watchdog_self_heals_missed_alt_keyup_and_emits_confirm() {
        let mut m = AltTabHookMachine::new();
        let _ = m.on_key(VK_LMENU_U32, false, false, true, false, true, 100);
        let _ = m.on_key(VK_TAB_U32, false, false, true, false, true, 120);
        assert!(m.is_session_active());

        // Alt still held -> watchdog does nothing
        assert_eq!(m.poll_watchdog(true), None);
        assert!(m.is_session_active());

        // Elevated window swallowed Alt UP so OS reports Alt released -> self-heals & emits Confirm!
        assert_eq!(m.poll_watchdog(false), Some(BridgeAction::Confirm));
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
}
