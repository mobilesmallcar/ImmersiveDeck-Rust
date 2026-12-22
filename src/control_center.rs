use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use windows::core::{s, w, GUID};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eCapture, eCommunications, eConsole, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// Official Windows 11 Power Overlay Mode GUIDs (PowerSetActiveOverlayScheme)
const OVERLAY_ECO: GUID = GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a);
const OVERLAY_BALANCED: GUID = GUID::from_u128(0x00000000_0000_0000_0000_000000000000);
const OVERLAY_PERF: GUID = GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238);

type GetOverlayFn = unsafe extern "system" fn(*mut GUID) -> u32;
type SetOverlayFn = unsafe extern "system" fn(*const GUID) -> u32;

static POWRPROF_FNS: OnceLock<(Option<GetOverlayFn>, Option<SetOverlayFn>)> = OnceLock::new();
static LAST_CC_SNAPSHOT: Mutex<Option<ControlCenterSnapshot>> = Mutex::new(None);

fn powrprof_fns() -> &'static (Option<GetOverlayFn>, Option<SetOverlayFn>) {
    POWRPROF_FNS.get_or_init(|| unsafe {
        let Ok(hmod) = LoadLibraryW(w!("powrprof.dll")) else {
            return (None, None);
        };
        let get_fn = GetProcAddress(hmod, s!("PowerGetEffectiveOverlayScheme"))
            .map(|p| std::mem::transmute::<_, GetOverlayFn>(p));
        let set_fn = GetProcAddress(hmod, s!("PowerSetActiveOverlayScheme"))
            .map(|p| std::mem::transmute::<_, SetOverlayFn>(p));
        (get_fn, set_fn)
    })
}

unsafe fn power_get_effective_overlay_scheme(out: *mut GUID) -> u32 {
    match powrprof_fns().0 {
        Some(f) => f(out),
        None => 1,
    }
}

unsafe fn power_set_active_overlay_scheme(guid: *const GUID) -> u32 {
    match powrprof_fns().1 {
        Some(f) => f(guid),
        None => 1,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal_pct: u8,
    pub auth: String,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiState {
    pub interface_name: String,
    pub connected: bool,
    pub ssid: String,
    pub signal_pct: u8,
    pub networks: Vec<WifiNetwork>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BluetoothDevice {
    pub name: String,
    pub connected: bool,
    pub battery_pct: Option<u8>,
    pub instance_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlCenterSnapshot {
    /// "eco" | "balanced" | "performance"
    pub power_mode: String,
    pub mic_muted: bool,
    pub mic_available: bool,
    pub wifi: WifiState,
    pub bluetooth: Vec<BluetoothDevice>,
}

pub fn get_mic_mute_state() -> (bool, bool) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return (false, false);
        };
        let device = enumerator
            .GetDefaultAudioEndpoint(eCapture, eCommunications)
            .or_else(|_| enumerator.GetDefaultAudioEndpoint(eCapture, eConsole));
        let Ok(dev) = device else {
            return (false, false);
        };
        let Ok(vol): Result<IAudioEndpointVolume, _> = dev.Activate(CLSCTX_ALL, None) else {
            return (false, false);
        };
        let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
        (muted, true)
    }
}

pub fn set_mic_mute(muted: bool) -> Result<bool, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|_| "无法初始化麦克风音频接口".to_string())?;
        let dev = enumerator
            .GetDefaultAudioEndpoint(eCapture, eCommunications)
            .or_else(|_| enumerator.GetDefaultAudioEndpoint(eCapture, eConsole))
            .map_err(|_| "未检测到默认麦克风设备".to_string())?;
        let vol: IAudioEndpointVolume = dev
            .Activate(CLSCTX_ALL, None)
            .map_err(|_| "无法获取麦克风静音控制".to_string())?;
        vol.SetMute(muted, std::ptr::null())
            .map_err(|_| "设置麦克风静音失败".to_string())?;
        Ok(muted)
    }
}

pub fn get_windows_power_mode() -> String {
    let mut guid = OVERLAY_BALANCED;
    let rc = unsafe { power_get_effective_overlay_scheme(&mut guid) };
    if rc == 0 {
        if guid == OVERLAY_ECO {
            return "eco".into();
        }
        if guid == OVERLAY_PERF {
            return "performance".into();
        }
    }
    "balanced".into()
}

pub fn set_windows_power_mode(mode: &str) -> Result<String, String> {
    let (guid, label) = match mode.trim().to_ascii_lowercase().as_str() {
        "eco" | "power_saver" | "quiet" => (&OVERLAY_ECO, "最佳能效"),
        "performance" | "perf" | "high" | "turbo" => (&OVERLAY_PERF, "最佳性能"),
        _ => (&OVERLAY_BALANCED, "平衡模式"),
    };
    let rc = unsafe { power_set_active_overlay_scheme(guid) };
    if rc != 0 {
        return Err(format!("切换 Windows 电源模式失败 (code {})", rc));
    }
    Ok(format!("⚡ 电源模式已切换至「{}」", label))
}

pub fn parse_netsh_wifi_interfaces(text: &str) -> (String, bool, String, u8) {
    let mut iface = String::from("WLAN");
    let mut connected = false;
    let mut ssid = String::new();
    let mut signal = 0u8;
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        if key == "name" || key == "名称" {
            if !val.is_empty() {
                iface = val.to_string();
            }
        } else if key == "state" || key == "状态" {
            let low = val.to_ascii_lowercase();
            connected = low == "connected" || low.contains("已连接");
        } else if key == "ssid" && !key.contains("bssid") {
            ssid = val.to_string();
        } else if key == "signal" || key == "信号" {
            if let Ok(n) = val.trim_end_matches('%').trim().parse::<u8>() {
                signal = n.min(100);
            }
        }
    }
    (iface, connected, ssid, signal)
}

pub fn parse_netsh_wifi_networks(text: &str, connected_ssid: &str) -> Vec<WifiNetwork> {
    let mut out: Vec<WifiNetwork> = Vec::new();
    let mut cur_ssid = String::new();
    let mut cur_auth = String::new();
    let mut cur_sig = 0u8;

    let flush = |out: &mut Vec<WifiNetwork>, ssid: &str, auth: &str, sig: u8| {
        let s = ssid.trim();
        if s.is_empty() {
            return;
        }
        if let Some(ex) = out.iter_mut().find(|n| n.ssid == s) {
            if sig > ex.signal_pct {
                ex.signal_pct = sig;
            }
            return;
        }
        out.push(WifiNetwork {
            ssid: s.to_string(),
            signal_pct: sig,
            auth: auth.trim().to_string(),
            connected: !connected_ssid.is_empty() && s == connected_ssid,
        });
    };

    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        if key.starts_with("ssid ") && !key.starts_with("bssid") {
            flush(&mut out, &cur_ssid, &cur_auth, cur_sig);
            cur_ssid = val.to_string();
            cur_auth.clear();
            cur_sig = 0;
        } else if key == "authentication" || key == "身份验证" {
            cur_auth = val.to_string();
        } else if key == "signal" || key == "信号" {
            if let Ok(n) = val.trim_end_matches('%').trim().parse::<u8>() {
                if n > cur_sig {
                    cur_sig = n.min(100);
                }
            }
        }
    }
    flush(&mut out, &cur_ssid, &cur_auth, cur_sig);
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then_with(|| b.signal_pct.cmp(&a.signal_pct)));
    out
}

pub fn query_wifi_state() -> WifiState {
    let iface_txt = Command::new("netsh")
        .args(["wlan", "show", "interfaces"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let (interface_name, connected, ssid, signal_pct) = parse_netsh_wifi_interfaces(&iface_txt);

    let net_txt = Command::new("netsh")
        .args(["wlan", "show", "networks", "mode=bssid"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let networks = parse_netsh_wifi_networks(&net_txt, if connected { &ssid } else { "" });

    WifiState {
        interface_name,
        connected,
        ssid,
        signal_pct,
        networks,
    }
}

pub fn connect_wifi_ssid(ssid: &str) -> Result<String, String> {
    let clean = ssid.trim();
    if clean.is_empty() || clean.contains('"') {
        return Err("无效的 Wi-Fi 名称".into());
    }
    let out = Command::new("netsh")
        .args(["wlan", "connect", &format!("name={}", clean)])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("连接 Wi-Fi 失败：{}", e))?;
    if out.status.success() {
        Ok(format!("📶 正在连接 Wi-Fi「{}」...", clean))
    } else {
        Err(format!("未能直接连接「{}」（首次连接需在系统 Wi-Fi 输入密码）", clean))
    }
}

pub fn query_bluetooth_devices() -> Vec<BluetoothDevice> {
    let ps = r#"[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-PnpDevice -Class Bluetooth -ErrorAction SilentlyContinue | Where-Object { $_.InstanceId -match '^BTHENUM\\DEV_|^BTHLE\\DEV_' } | ForEach-Object { $id=$_.InstanceId; $c=(Get-PnpDeviceProperty -InstanceId $id -KeyName '{83DA6326-97A6-4088-9453-A1923F573B29} 15' -ErrorAction SilentlyContinue).Data; $b=(Get-PnpDeviceProperty -InstanceId $id -KeyName '{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2' -ErrorAction SilentlyContinue).Data; [PSCustomObject]@{ name=$_.FriendlyName; connected=[bool]$c; battery_pct=$(if($null -ne $b){[int]$b}else{$null}); instance_id=$id } } | ConvertTo-Json -Compress"#;
    let Ok(out) = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        return Vec::new();
    }
    let mut list: Vec<BluetoothDevice> = if text.starts_with('[') {
        serde_json::from_str(&text).unwrap_or_default()
    } else if text.starts_with('{') {
        serde_json::from_str::<BluetoothDevice>(&text)
            .map(|d| vec![d])
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    list.sort_by(|a, b| b.connected.cmp(&a.connected).then_with(|| a.name.cmp(&b.name)));
    list
}

/// Sub-millisecond Control Center state update for Mic Mute & Power Mode toggles (zero `netsh`/`powershell` spawns!).
pub fn capture_control_center_fast_state() -> ControlCenterSnapshot {
    let (mic_muted, mic_available) = get_mic_mute_state();
    let power_mode = get_windows_power_mode();
    if let Ok(mut guard) = LAST_CC_SNAPSHOT.lock() {
        if let Some(ref mut cached) = *guard {
            cached.mic_muted = mic_muted;
            cached.mic_available = mic_available;
            cached.power_mode = power_mode;
            return cached.clone();
        }
    }
    ControlCenterSnapshot {
        power_mode,
        mic_muted,
        mic_available,
        wifi: WifiState {
            interface_name: "WLAN".into(),
            connected: false,
            ssid: String::new(),
            signal_pct: 0,
            networks: Vec::new(),
        },
        bluetooth: Vec::new(),
    }
}

pub fn capture_control_center_snapshot() -> ControlCenterSnapshot {
    let (mic_muted, mic_available) = get_mic_mute_state();
    let power_mode = get_windows_power_mode();
    let (wifi, bluetooth) = std::thread::scope(|s| {
        let w_handle = s.spawn(query_wifi_state);
        let b_handle = s.spawn(query_bluetooth_devices);
        (
            w_handle.join().unwrap_or(WifiState {
                interface_name: "WLAN".into(),
                connected: false,
                ssid: String::new(),
                signal_pct: 0,
                networks: Vec::new(),
            }),
            b_handle.join().unwrap_or_default(),
        )
    });
    let snap = ControlCenterSnapshot {
        power_mode,
        mic_muted,
        mic_available,
        wifi,
        bluetooth,
    };
    if let Ok(mut guard) = LAST_CC_SNAPSHOT.lock() {
        *guard = Some(snap.clone());
    }
    snap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_netsh_wifi_interface_and_network_list() {
        let iface = "    Name : WLAN\n    State : connected\n    SSID : CyberHome_5G\n    Signal : 92%\n";
        let (name, conn, ssid, sig) = parse_netsh_wifi_interfaces(iface);
        assert_eq!(name, "WLAN");
        assert!(conn);
        assert_eq!(ssid, "CyberHome_5G");
        assert_eq!(sig, 92);

        let nets = "SSID 1 : GuestNet\n    Authentication : WPA2-Personal\n    Signal : 48%\nSSID 2 : CyberHome_5G\n    Authentication : WPA3-Personal\n    Signal : 92%\n";
        let list = parse_netsh_wifi_networks(nets, "CyberHome_5G");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].ssid, "CyberHome_5G");
        assert!(list[0].connected);
        assert_eq!(list[1].signal_pct, 48);
    }
}
