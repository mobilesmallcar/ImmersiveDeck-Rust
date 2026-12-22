//! Native Win32 DDC/CI (via dynamic `dxva2.dll`) + Display Mode (Hz/Resolution) controller
//! with automatic WMI fallback for laptop internal panels.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use windows::core::{s, w, PCWSTR};
use windows::Win32::Foundation::{BOOL, HANDLE, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    ChangeDisplaySettingsExW, EnumDisplayMonitors, EnumDisplaySettingsW, CDS_UPDATEREGISTRY,
    DEVMODEW, DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY, DM_PELSHEIGHT, DM_PELSWIDTH,
    ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE, HDC, HMONITOR,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const VCP_BRIGHTNESS: u8 = 0x10;
pub const VCP_CONTRAST: u8 = 0x12;
pub const VCP_COLOR_PRESET: u8 = 0x14;
pub const VCP_RED_GAIN: u8 = 0x16;
pub const VCP_GREEN_GAIN: u8 = 0x18;
pub const VCP_BLUE_GAIN: u8 = 0x1A;
pub const VCP_INPUT_SOURCE: u8 = 0x60;
pub const VCP_SHARPNESS: u8 = 0x87;
pub const VCP_SCENE_MODE: u8 = 0xDC;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DisplayBaseline {
    pub brightness: u32,
    pub contrast: u32,
    pub sharpness: u32,
    pub color_preset: u32,
    pub red: u32,
    pub green: u32,
    pub blue: u32,
    pub scene_mode: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResolutionOption {
    pub width: u32,
    pub height: u32,
    pub refresh_rates: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorSnapshot {
    pub model_name: String,
    pub current_width: u32,
    pub current_height: u32,
    pub current_hz: u32,
    pub modes: Vec<ResolutionOption>,
    pub ddc_supported: bool,
    pub brightness: u32,
    pub contrast: u32,
    pub sharpness: u32,
    pub color_preset: u32,
    pub red: u32,
    pub green: u32,
    pub blue: u32,
    pub input_source: u32,
    pub scene_mode: u32,
    pub has_baseline: bool,
}

#[repr(C)]
struct PhysicalMonitor {
    h_physical_monitor: HANDLE,
    sz_description: [u16; 128],
}

type FnGetNumPhys = unsafe extern "system" fn(HMONITOR, *mut u32) -> i32;
type FnGetPhys = unsafe extern "system" fn(HMONITOR, u32, *mut PhysicalMonitor) -> i32;
type FnDestroyPhys = unsafe extern "system" fn(u32, *mut PhysicalMonitor) -> i32;
type FnGetCapLen = unsafe extern "system" fn(HANDLE, *mut u32) -> i32;
type FnGetCapStr = unsafe extern "system" fn(HANDLE, *mut u8, u32) -> i32;
type FnGetVcp = unsafe extern "system" fn(HANDLE, u8, *mut u32, *mut u32, *mut u32) -> i32;
type FnSetVcp = unsafe extern "system" fn(HANDLE, u8, u32) -> i32;

struct Dxva2Api {
    get_num_phys: FnGetNumPhys,
    get_phys: FnGetPhys,
    destroy_phys: FnDestroyPhys,
    get_cap_len: FnGetCapLen,
    get_cap_str: FnGetCapStr,
    get_vcp: FnGetVcp,
    set_vcp: FnSetVcp,
}

static DXVA2_API: OnceLock<Option<Dxva2Api>> = OnceLock::new();
static DDC_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static INITIAL_BASELINE: OnceLock<Mutex<Option<DisplayBaseline>>> = OnceLock::new();
static CACHED_MODEL_NAME: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static LAST_AUTO_SNAP_320: OnceLock<Mutex<Option<std::time::Instant>>> = OnceLock::new();
static DDC_GENERATION: AtomicU64 = AtomicU64::new(0);

fn cached_model_mutex() -> &'static Mutex<Option<String>> {
    CACHED_MODEL_NAME.get_or_init(|| Mutex::new(None))
}

pub fn next_display_generation() -> u64 {
    DDC_GENERATION.fetch_add(1, Ordering::SeqCst) + 1
}

pub fn is_latest_display_generation(gen: u64) -> bool {
    DDC_GENERATION.load(Ordering::SeqCst) == gen
}

fn ddc_mutex() -> &'static Mutex<()> {
    DDC_LOCK.get_or_init(|| Mutex::new(()))
}

fn baseline_mutex() -> &'static Mutex<Option<DisplayBaseline>> {
    INITIAL_BASELINE.get_or_init(|| Mutex::new(None))
}

fn load_dxva2() -> Option<&'static Dxva2Api> {
    DXVA2_API
        .get_or_init(|| unsafe {
            let hmod = LoadLibraryW(w!("dxva2.dll")).ok()?;
            let p_num = GetProcAddress(hmod, s!("GetNumberOfPhysicalMonitorsFromHMONITOR"))?;
            let p_get = GetProcAddress(hmod, s!("GetPhysicalMonitorsFromHMONITOR"))?;
            let p_des = GetProcAddress(hmod, s!("DestroyPhysicalMonitors"))?;
            let p_clen = GetProcAddress(hmod, s!("GetCapabilitiesStringLength"))?;
            let p_cstr = GetProcAddress(hmod, s!("CapabilitiesRequestAndCapabilitiesReply"))?;
            let p_gvcp = GetProcAddress(hmod, s!("GetVCPFeatureAndVCPFeatureReply"))?;
            let p_svcp = GetProcAddress(hmod, s!("SetVCPFeature"))?;
            Some(Dxva2Api {
                get_num_phys: std::mem::transmute(p_num),
                get_phys: std::mem::transmute(p_get),
                destroy_phys: std::mem::transmute(p_des),
                get_cap_len: std::mem::transmute(p_clen),
                get_cap_str: std::mem::transmute(p_cstr),
                get_vcp: std::mem::transmute(p_gvcp),
                set_vcp: std::mem::transmute(p_svcp),
            })
        })
        .as_ref()
}

pub fn normalize_vcp_value(code: u8, value: u32) -> u32 {
    match code {
        VCP_BRIGHTNESS | VCP_CONTRAST | VCP_RED_GAIN | VCP_GREEN_GAIN | VCP_BLUE_GAIN
        | VCP_SHARPNESS => value.min(100),
        VCP_COLOR_PRESET => match value {
            0x01 | 0x04 | 0x05 | 0x06 | 0x08 | 0x0B => value,
            _ => 0x05,
        },
        VCP_INPUT_SOURCE => match value {
            0x0F | 0x10 | 0x11 | 0x12 => value,
            _ => value.min(0xFF),
        },
        _ => value.min(0xFF),
    }
}

pub fn select_best_refresh_rate(available: &[u32], requested_hz: u32) -> Option<u32> {
    if available.contains(&requested_hz) {
        return Some(requested_hz);
    }
    available
        .iter()
        .copied()
        .filter(|&hz| hz.abs_diff(requested_hz) <= 2)
        .min_by_key(|&hz| hz.abs_diff(requested_hz))
}

pub fn parse_mccs_model_name(caps: &str) -> Option<String> {
    let idx = caps.find("model(")?;
    let rest = &caps[idx + 6..];
    let end = rest.find(')')?;
    let name = rest[..end].trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

unsafe extern "system" fn collect_hmonitors_cb(
    hmon: HMONITOR,
    _hdc: HDC,
    _rc: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<HMONITOR>);
    list.push(hmon);
    BOOL(1)
}

fn enumerate_hmonitors() -> Vec<HMONITOR> {
    let mut list: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(collect_hmonitors_cb),
            LPARAM((&mut list as *mut Vec<HMONITOR>) as isize),
        );
    }
    list
}

fn with_primary_physical_monitor<F, R>(mut f: F) -> Result<R, String>
where
    F: FnMut(&Dxva2Api, HANDLE, &str) -> Result<R, String>,
{
    let _guard = ddc_mutex().lock().map_err(|_| "DDC 锁异常".to_string())?;
    let api = load_dxva2().ok_or_else(|| "无法加载系统 dxva2.dll".to_string())?;
    let hmons = enumerate_hmonitors();
    if hmons.is_empty() {
        return Err("未检测到活动显示器".to_string());
    }

    for hmon in hmons {
        let mut count: u32 = 0;
        let ok_num = unsafe { (api.get_num_phys)(hmon, &mut count) };
        if ok_num == 0 || count == 0 {
            continue;
        }
        let mut arr: Vec<PhysicalMonitor> = (0..count)
            .map(|_| PhysicalMonitor {
                h_physical_monitor: HANDLE::default(),
                sz_description: [0u16; 128],
            })
            .collect();
        let ok_get = unsafe { (api.get_phys)(hmon, count, arr.as_mut_ptr()) };
        if ok_get == 0 {
            continue;
        }
        let h = arr[0].h_physical_monitor;
        let desc_end = arr[0]
            .sz_description
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(arr[0].sz_description.len());
        let desc = String::from_utf16_lossy(&arr[0].sz_description[..desc_end]);
        let res = f(api, h, &desc);
        unsafe {
            let _ = (api.destroy_phys)(count, arr.as_mut_ptr());
        }
        if res.is_ok() {
            return res;
        }
    }
    Err("未找到支持 DDC/CI 的外接显示器".to_string())
}

fn read_vcp_raw(api: &Dxva2Api, h: HANDLE, code: u8) -> Option<(u32, u32)> {
    let mut vtype: u32 = 0;
    let mut cur: u32 = 0;
    let mut max: u32 = 0;
    let ok = unsafe { (api.get_vcp)(h, code, &mut vtype, &mut cur, &mut max) };
    if ok != 0 {
        Some((cur, max))
    } else {
        None
    }
}

fn write_vcp_raw(api: &Dxva2Api, h: HANDLE, code: u8, val: u32) -> Result<(), String> {
    let ok = unsafe { (api.set_vcp)(h, code, val) };
    if ok != 0 {
        std::thread::sleep(Duration::from_millis(vcp_settle_delay_ms(code)));
        Ok(())
    } else {
        Err(format!("写入显示器寄存器 0x{:02X} 失败", code))
    }
}

pub fn vcp_settle_delay_ms(code: u8) -> u64 {
    match code {
        VCP_COLOR_PRESET => 220,
        VCP_INPUT_SOURCE => 200,
        _ => 40,
    }
}

fn write_vcp_verified(
    api: &Dxva2Api,
    h: HANDLE,
    code: u8,
    val: u32,
    gen: Option<u64>,
) -> Result<bool, String> {
    if let Some(g) = gen {
        if !is_latest_display_generation(g) {
            return Ok(false);
        }
    }
    if code != VCP_INPUT_SOURCE {
        if let Some((cur, _)) = read_vcp_raw(api, h, code) {
            if cur == val {
                return Ok(true);
            }
        }
    }
    let mut last_err = String::new();
    for attempt in 0..3u32 {
        if let Some(g) = gen {
            if !is_latest_display_generation(g) {
                return Ok(false);
            }
        }
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(160 * attempt as u64));
        }
        if let Err(e) = write_vcp_raw(api, h, code, val) {
            last_err = e;
            continue;
        }
        // Input source switches signal so readback isn't meaningful on same port
        if code == VCP_INPUT_SOURCE {
            return Ok(true);
        }
        if let Some((cur, _)) = read_vcp_raw(api, h, code) {
            if cur == val {
                return Ok(true);
            }
            last_err = format!(
                "显示器 0x{:02X} 写入 {} 后回读为 {}，已重试",
                code, val, cur
            );
        } else {
            last_err = format!("显示器 0x{:02X} 总线忙碌，重试中", code);
        }
    }
    Err(if last_err.is_empty() {
        format!("写入显示器寄存器 0x{:02X} 未生效", code)
    } else {
        last_err
    })
}

fn capture_baseline_if_needed(api: &Dxva2Api, h: HANDLE) {
    if let Ok(mut slot) = baseline_mutex().lock() {
        if slot.is_some() {
            return;
        }
        let b = DisplayBaseline {
            brightness: read_vcp_raw(api, h, VCP_BRIGHTNESS).map(|v| v.0).unwrap_or(0),
            contrast: read_vcp_raw(api, h, VCP_CONTRAST).map(|v| v.0).unwrap_or(50),
            sharpness: read_vcp_raw(api, h, VCP_SHARPNESS).map(|v| v.0).unwrap_or(5),
            color_preset: read_vcp_raw(api, h, VCP_COLOR_PRESET).map(|v| v.0).unwrap_or(5),
            red: read_vcp_raw(api, h, VCP_RED_GAIN).map(|v| v.0).unwrap_or(50),
            green: read_vcp_raw(api, h, VCP_GREEN_GAIN).map(|v| v.0).unwrap_or(50),
            blue: read_vcp_raw(api, h, VCP_BLUE_GAIN).map(|v| v.0).unwrap_or(50),
            scene_mode: read_vcp_raw(api, h, VCP_SCENE_MODE).map(|v| v.0).unwrap_or(0),
        };
        *slot = Some(b);
    }
}

pub fn current_display_mode_brief() -> (u32, u32, u32) {
    let mut cur = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    unsafe {
        if EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut cur).as_bool() {
            (cur.dmPelsWidth, cur.dmPelsHeight, cur.dmDisplayFrequency)
        } else {
            (1920, 1080, 60)
        }
    }
}

fn enumerate_display_modes() -> ((u32, u32, u32), Vec<ResolutionOption>) {
    let mut cur = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    let (cw, ch, chz) = unsafe {
        if EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut cur).as_bool() {
            (cur.dmPelsWidth, cur.dmPelsHeight, cur.dmDisplayFrequency)
        } else {
            (1920, 1080, 60)
        }
    };

    let mut map: BTreeMap<(u32, u32), BTreeSet<u32>> = BTreeMap::new();
    let mut idx: u32 = 0;
    loop {
        let mut dm = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let ok = unsafe {
            EnumDisplaySettingsW(PCWSTR::null(), ENUM_DISPLAY_SETTINGS_MODE(idx), &mut dm).as_bool()
        };
        if !ok {
            break;
        }
        idx += 1;
        if dm.dmBitsPerPel == 32 && dm.dmPelsWidth >= 1280 && dm.dmPelsHeight >= 720 {
            map.entry((dm.dmPelsWidth, dm.dmPelsHeight))
                .or_default()
                .insert(dm.dmDisplayFrequency);
        }
    }

    let (max_w, max_h) = map
        .keys()
        .copied()
        .max_by(|a, b| (a.0 as u64 * a.1 as u64).cmp(&(b.0 as u64 * b.1 as u64)))
        .unwrap_or((cw, ch));

    const MAINSTREAM_TIERS: &[(u32, u32)] = &[
        // 16:9 standard tiers
        (3840, 2160),
        (2560, 1440),
        (1920, 1080),
        (1600, 900),
        (1366, 768),
        // 16:10 gaming laptop & creator tiers
        (3840, 2400),
        (3072, 1920),
        (2880, 1800),
        (2560, 1600),
        (1920, 1200),
        // 21:9 & 32:9 ultrawide tiers
        (5120, 2160),
        (5120, 1440),
        (3840, 1600),
        (3440, 1440),
        (2560, 1080),
        // 3:2 Surface / MateBook tiers
        (3240, 2160),
        (3000, 2000),
        (2880, 1920),
        (2520, 1680),
        (2160, 1440),
    ];

    let mut options: Vec<ResolutionOption> = map
        .into_iter()
        .filter(|((w, h), _)| {
            (*w == cw && *h == ch)
                || (*w == max_w && *h == max_h)
                || MAINSTREAM_TIERS.contains(&(*w, *h))
        })
        .map(|((width, height), set)| ResolutionOption {
            width,
            height,
            refresh_rates: set.into_iter().collect(),
        })
        .collect();
    options.sort_by(|a, b| b.width.cmp(&a.width).then(b.height.cmp(&a.height)));
    ((cw, ch, chz), options)
}

pub fn probe_primary_monitor() -> MonitorSnapshot {
    let ((cw, ch, chz), modes) = enumerate_display_modes();
    let has_baseline = baseline_mutex()
        .lock()
        .map(|g| g.is_some())
        .unwrap_or(false);

    let ddc = with_primary_physical_monitor(|api, h, desc| {
        let mut model = cached_model_mutex()
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .unwrap_or_else(|| desc.to_string());
        if cached_model_mutex().lock().ok().and_then(|g| g.clone()).is_none() {
            let mut cap_len: u32 = 0;
            if unsafe { (api.get_cap_len)(h, &mut cap_len) } != 0 && cap_len > 0 && cap_len < 4096 {
                let mut buf = vec![0u8; cap_len as usize];
                if unsafe { (api.get_cap_str)(h, buf.as_mut_ptr(), cap_len) } != 0 {
                    let s = String::from_utf8_lossy(&buf);
                    if let Some(m) = parse_mccs_model_name(&s) {
                        model = m.clone();
                        if let Ok(mut g) = cached_model_mutex().lock() {
                            *g = Some(m);
                        }
                    }
                }
            }
        }
        let mut brightness_opt = None;
        for attempt in 0..3u32 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(220 * attempt as u64));
            }
            if let Some((b, _)) = read_vcp_raw(api, h, VCP_BRIGHTNESS) {
                brightness_opt = Some(b);
                break;
            }
        }
        let brightness = brightness_opt.ok_or_else(|| "DDC 亮度不可读".to_string())?;
        let contrast = read_vcp_raw(api, h, VCP_CONTRAST).map(|v| v.0).unwrap_or(50);
        let sharpness = read_vcp_raw(api, h, VCP_SHARPNESS).map(|v| v.0).unwrap_or(5);
        let color_preset = read_vcp_raw(api, h, VCP_COLOR_PRESET).map(|v| v.0).unwrap_or(5);
        let red = read_vcp_raw(api, h, VCP_RED_GAIN).map(|v| v.0).unwrap_or(50);
        let green = read_vcp_raw(api, h, VCP_GREEN_GAIN).map(|v| v.0).unwrap_or(50);
        let blue = read_vcp_raw(api, h, VCP_BLUE_GAIN).map(|v| v.0).unwrap_or(50);
        let input_source = read_vcp_raw(api, h, VCP_INPUT_SOURCE).map(|v| v.0).unwrap_or(0x11);
        let scene_mode = read_vcp_raw(api, h, VCP_SCENE_MODE).map(|v| v.0).unwrap_or(0);
        Ok((
            model,
            brightness,
            contrast,
            sharpness,
            color_preset,
            red,
            green,
            blue,
            input_source,
            scene_mode,
        ))
    });

    match ddc {
        Ok((
            model_name,
            brightness,
            contrast,
            sharpness,
            color_preset,
            red,
            green,
            blue,
            input_source,
            scene_mode,
        )) => MonitorSnapshot {
            model_name,
            current_width: cw,
            current_height: ch,
            current_hz: chz,
            modes,
            ddc_supported: true,
            brightness,
            contrast,
            sharpness,
            color_preset,
            red,
            green,
            blue,
            input_source,
            scene_mode,
            has_baseline,
        },
        Err(_) => {
            let wmi_b = read_wmi_brightness().unwrap_or(50);
            MonitorSnapshot {
                model_name: "内置显示器 / 通用屏幕".to_string(),
                current_width: cw,
                current_height: ch,
                current_hz: chz,
                modes,
                ddc_supported: false,
                brightness: wmi_b,
                contrast: 50,
                sharpness: 5,
                color_preset: 5,
                red: 50,
                green: 50,
                blue: 50,
                input_source: 0,
                scene_mode: 0,
                has_baseline,
            }
        }
    }
}

pub fn set_vcp_value(code: u8, value: u32) -> Result<u32, String> {
    let gen = next_display_generation();
    set_vcp_value_for_gen(gen, code, value).map(|_| normalize_vcp_value(code, value))
}

pub fn set_vcp_value_for_gen(gen: u64, code: u8, value: u32) -> Result<bool, String> {
    if !is_latest_display_generation(gen) {
        return Ok(false);
    }
    let clamped = normalize_vcp_value(code, value);
    with_primary_physical_monitor(|api, h, _| {
        if !is_latest_display_generation(gen) {
            return Ok(false);
        }
        capture_baseline_if_needed(api, h);
        // When tweaking R/G/B gain directly, ensure color preset is User (0x0B) first so monitor applies gains
        if matches!(code, VCP_RED_GAIN | VCP_GREEN_GAIN | VCP_BLUE_GAIN) {
            if let Some((cur_cp, _)) = read_vcp_raw(api, h, VCP_COLOR_PRESET) {
                if cur_cp != 0x0B {
                    if !write_vcp_verified(api, h, VCP_COLOR_PRESET, 0x0B, Some(gen))? {
                        return Ok(false);
                    }
                }
            }
        }
        write_vcp_verified(api, h, code, clamped, Some(gen))
    })
}

pub fn apply_style_values(
    brightness: u32,
    contrast: u32,
    sharpness: Option<u32>,
    color_preset: u32,
    r: u32,
    g: u32,
    b: u32,
    scene_mode: Option<u32>,
) -> Result<(), String> {
    let gen = next_display_generation();
    apply_style_values_for_gen(gen, brightness, contrast, sharpness, color_preset, r, g, b, scene_mode).map(|_| ())
}

pub fn apply_style_values_for_gen(
    gen: u64,
    brightness: u32,
    contrast: u32,
    sharpness: Option<u32>,
    color_preset: u32,
    r: u32,
    g: u32,
    b: u32,
    _scene_mode: Option<u32>,
) -> Result<bool, String> {
    if !is_latest_display_generation(gen) {
        return Ok(false);
    }
    let cp = normalize_vcp_value(VCP_COLOR_PRESET, color_preset);
    let br = normalize_vcp_value(VCP_BRIGHTNESS, brightness);
    let ct = normalize_vcp_value(VCP_CONTRAST, contrast);
    let rv = normalize_vcp_value(VCP_RED_GAIN, r);
    let gv = normalize_vcp_value(VCP_GREEN_GAIN, g);
    let bv = normalize_vcp_value(VCP_BLUE_GAIN, b);

    with_primary_physical_monitor(|api, h, _| {
        if !is_latest_display_generation(gen) {
            return Ok(false);
        }
        capture_baseline_if_needed(api, h);
        // Do NOT write 0xDC here: AOC U27G4 firmware stalls I2C when 0xDC is written.
        // Switch color preset first with readback verification & retry so sRGB/LUT transitions settle cleanly.
        if !write_vcp_verified(api, h, VCP_COLOR_PRESET, cp, Some(gen))? {
            return Ok(false);
        }
        if cp == 0x0B {
            if !write_vcp_verified(api, h, VCP_RED_GAIN, rv, Some(gen))? {
                return Ok(false);
            }
            if !write_vcp_verified(api, h, VCP_GREEN_GAIN, gv, Some(gen))? {
                return Ok(false);
            }
            if !write_vcp_verified(api, h, VCP_BLUE_GAIN, bv, Some(gen))? {
                return Ok(false);
            }
        }
        // Brightness & contrast (best-effort if hardware sRGB locks them, otherwise verified!)
        if cp == 0x01 {
            let _ = write_vcp_raw(api, h, VCP_BRIGHTNESS, br);
            let _ = write_vcp_raw(api, h, VCP_CONTRAST, ct);
        } else {
            if !write_vcp_verified(api, h, VCP_BRIGHTNESS, br, Some(gen))? {
                return Ok(false);
            }
            if !write_vcp_verified(api, h, VCP_CONTRAST, ct, Some(gen))? {
                return Ok(false);
            }
        }
        if let Some(sh) = sharpness {
            if is_latest_display_generation(gen) {
                let _ = write_vcp_raw(api, h, VCP_SHARPNESS, normalize_vcp_value(VCP_SHARPNESS, sh));
            }
        }
        Ok(is_latest_display_generation(gen))
    })
}

pub fn restore_captured_baseline() -> Result<String, String> {
    let base = baseline_mutex()
        .lock()
        .map_err(|_| "状态锁异常".to_string())?
        .clone()
        .ok_or_else(|| "本次会话尚未修改过显示器硬件参数，当前已是初始状态".to_string())?;
    apply_style_values(
        base.brightness,
        base.contrast,
        Some(base.sharpness),
        base.color_preset,
        base.red,
        base.green,
        base.blue,
        Some(base.scene_mode),
    )?;
    Ok(format!(
        "已恢复显示器初始硬件参数（亮度 {} / 对比度 {}）",
        base.brightness, base.contrast
    ))
}

fn read_wmi_brightness() -> Option<u32> {
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightness).CurrentBrightness",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse::<u32>().ok()
}

fn write_wmi_brightness(level: u32) -> Result<u32, String> {
    let lvl = level.min(100);
    let ps = format!(
        "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1,{})",
        lvl
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("WMI 亮度执行失败: {}", e))?;
    if out.status.success() {
        Ok(lvl)
    } else {
        Err("当前屏幕不支持 WMI 亮度控制".to_string())
    }
}

pub fn set_brightness_auto(level: u32) -> Result<String, String> {
    let lvl = level.min(100);
    if set_vcp_value(VCP_BRIGHTNESS, lvl).is_ok() {
        return Ok(format!("已将外接显示器硬件亮度调到 {}%", lvl));
    }
    write_wmi_brightness(lvl).map(|v| format!("已将屏幕亮度调到 {}%", v))
}

pub fn adjust_brightness_auto(delta: i32) -> Result<String, String> {
    let ddc_try = with_primary_physical_monitor(|api, h, _| {
        capture_baseline_if_needed(api, h);
        let cur = read_vcp_raw(api, h, VCP_BRIGHTNESS)
            .ok_or_else(|| "无法读取 DDC 亮度".to_string())?
            .0 as i32;
        let next = (cur + delta).clamp(0, 100) as u32;
        write_vcp_raw(api, h, VCP_BRIGHTNESS, next)?;
        Ok(next)
    });
    if let Ok(next) = ddc_try {
        return Ok(format!("外接显示器硬件亮度已调至 {}%", next));
    }
    let cur = read_wmi_brightness().unwrap_or(50) as i32;
    let next = (cur + delta).clamp(0, 100) as u32;
    write_wmi_brightness(next).map(|v| format!("屏幕亮度已调至 {}%", v))
}

pub fn resolve_display_mode_target(
    cur: (u32, u32, u32),
    modes: &[ResolutionOption],
    width: Option<u32>,
    height: Option<u32>,
    hz: Option<u32>,
) -> Result<(u32, u32, u32), String> {
    let (cw, ch, chz) = cur;
    match (width, height, hz) {
        // Explicit resolution (with optional Hz): default to the MAX supported refresh rate for that resolution!
        (Some(tw), Some(th), req_hz) => {
            let matching_opt = modes.iter().find(|m| m.width == tw && m.height == th);
            let target_hz = match (req_hz, matching_opt) {
                (Some(r), Some(opt)) => select_best_refresh_rate(&opt.refresh_rates, r)
                    .ok_or_else(|| {
                        format!(
                            "当前 {}×{} 模式下不支持 {}Hz（可用：{:?}）",
                            tw, th, r, opt.refresh_rates
                        )
                    })?,
                (Some(r), None) => r,
                (None, Some(opt)) => opt.refresh_rates.iter().copied().max().unwrap_or(chz),
                (None, None) => chz,
            };
            Ok((tw, th, target_hz))
        }
        // Refresh-rate-only switch (e.g. clicking "320Hz" or voice "切320Hz"):
        // Prefer current resolution if it supports target Hz; otherwise auto-pick the highest resolution that supports it!
        (None, None, Some(req_hz)) => {
            if let Some(cur_opt) = modes.iter().find(|m| m.width == cw && m.height == ch) {
                if let Some(best) = select_best_refresh_rate(&cur_opt.refresh_rates, req_hz) {
                    return Ok((cw, ch, best));
                }
            }
            if let Some((opt, best)) = modes.iter().find_map(|m| {
                select_best_refresh_rate(&m.refresh_rates, req_hz).map(|b| (m, b))
            }) {
                return Ok((opt.width, opt.height, best));
            }
            Err(format!("当前硬件双模下暂无支持 {}Hz 的分辨率", req_hz))
        }
        _ => Ok((width.unwrap_or(cw), height.unwrap_or(ch), hz.unwrap_or(chz))),
    }
}

pub fn detect_dual_mode_320_snap_target(
    cur: (u32, u32, u32),
    modes: &[ResolutionOption],
) -> Option<(u32, u32, u32)> {
    // Only engage in hardware 320Hz Dual-Mode EDID (4K absent, 1080p >= 300Hz present,
    // AND higher resolutions do NOT natively support >= 240Hz — protecting native 2K 240Hz/360Hz OLED monitors!).
    let has_4k = modes.iter().any(|m| m.width >= 3840 && m.height >= 2160);
    if has_4k {
        return None;
    }
    let higher_res_has_high_hz = modes.iter().any(|m| {
        (m.width > 1920 || m.height > 1080) && m.refresh_rates.iter().any(|&hz| hz >= 240)
    });
    if higher_res_has_high_hz || cur.2 >= 240 {
        return None;
    }
    let fhd = modes.iter().find(|m| m.width == 1920 && m.height == 1080)?;
    let max_hz = fhd.refresh_rates.iter().copied().max()?;
    if max_hz < 300 {
        return None;
    }
    if cur == (1920, 1080, max_hz) {
        return None;
    }
    Some((1920, 1080, max_hz))
}

pub fn auto_snap_dual_mode_320_if_needed() -> Option<String> {
    let lock = LAST_AUTO_SNAP_320.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some(prev) = *guard {
            if prev.elapsed() < Duration::from_millis(2500) {
                return None;
            }
        }
    }
    let (cur, modes) = enumerate_display_modes();
    let (tw, th, thz) = detect_dual_mode_320_snap_target(cur, &modes)?;
    if let Ok(mut guard) = lock.lock() {
        *guard = Some(std::time::Instant::now());
    }
    match set_display_mode(Some(tw), Some(th), Some(thz)) {
        Ok(_) => Some(format!("🎯 检测到 320Hz 电竞双模，已自动锁满 {}×{} @ {}Hz", tw, th, thz)),
        Err(_) => None,
    }
}

pub fn set_display_mode(
    width: Option<u32>,
    height: Option<u32>,
    hz: Option<u32>,
) -> Result<String, String> {
    let ((cw, ch, chz), modes) = enumerate_display_modes();
    let (target_w, target_h, target_hz) =
        resolve_display_mode_target((cw, ch, chz), &modes, width, height, hz)?;

    let mut dm = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    unsafe {
        if !EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut dm).as_bool() {
            return Err("无法读取当前显示模式".to_string());
        }
        dm.dmPelsWidth = target_w;
        dm.dmPelsHeight = target_h;
        dm.dmDisplayFrequency = target_hz;
        dm.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
        let rc = ChangeDisplaySettingsExW(
            PCWSTR::null(),
            Some(&dm as *const DEVMODEW),
            None,
            CDS_UPDATEREGISTRY,
            None::<*const c_void>,
        );
        if rc == DISP_CHANGE_SUCCESSFUL {
            Ok(format!("显示器已切换为 {}×{} @ {}Hz", target_w, target_h, target_hz))
        } else {
            Err(format!(
                "切换 {}×{} @ {}Hz 未被显卡接受（错误码 {}）",
                target_w, target_h, target_hz, rc.0
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_vcp_value_preserves_zero_brightness_and_clamps_ranges() {
        assert_eq!(normalize_vcp_value(VCP_BRIGHTNESS, 0), 0);
        assert_eq!(normalize_vcp_value(VCP_BRIGHTNESS, 120), 100);
        assert_eq!(normalize_vcp_value(VCP_CONTRAST, 54), 54);
        assert_eq!(normalize_vcp_value(VCP_RED_GAIN, 150), 100);
        assert_eq!(normalize_vcp_value(VCP_SHARPNESS, 5), 5);
    }

    #[test]
    fn select_best_refresh_rate_matches_exact_or_nearest_valid_hz() {
        let hzs = [60, 120, 144, 160];
        assert_eq!(select_best_refresh_rate(&hzs, 120), Some(120));
        assert_eq!(select_best_refresh_rate(&hzs, 159), Some(160));
        assert_eq!(select_best_refresh_rate(&hzs, 59), Some(60));
        assert_eq!(select_best_refresh_rate(&hzs, 320), None);
    }

    #[test]
    fn parse_mccs_model_name_extracts_model_token() {
        let caps = "(prot(monitor)type(LCD)model(U27G4)cmds(01 02)vcp(10 12))";
        assert_eq!(parse_mccs_model_name(caps), Some("U27G4".to_string()));
        assert_eq!(parse_mccs_model_name("(prot(monitor))"), None);
    }

    #[test]
    fn color_preset_uses_longer_lut_settle_delay_than_brightness() {
        assert!(vcp_settle_delay_ms(VCP_COLOR_PRESET) >= 200);
        assert!(vcp_settle_delay_ms(VCP_BRIGHTNESS) >= 35);
    }

    #[test]
    fn newer_display_generation_invalidates_stale_pending_writes() {
        let g1 = next_display_generation();
        assert!(is_latest_display_generation(g1));
        let g2 = next_display_generation();
        assert!(!is_latest_display_generation(g1));
        assert!(is_latest_display_generation(g2));
    }

    #[test]
    fn resolution_switch_defaults_to_max_hz_and_320hz_auto_selects_1080p() {
        let modes = vec![
            ResolutionOption {
                width: 2560,
                height: 1440,
                refresh_rates: vec![60, 120],
            },
            ResolutionOption {
                width: 1920,
                height: 1080,
                refresh_rates: vec![60, 120, 240, 320],
            },
        ];
        // From 2K@120Hz, clicking 1080P must jump straight to 320Hz in 1 click!
        assert_eq!(
            resolve_display_mode_target((2560, 1440, 120), &modes, Some(1920), Some(1080), None).unwrap(),
            (1920, 1080, 320)
        );
        // From 2K@120Hz, clicking 320Hz directly must auto-switch to 1920x1080@320Hz in 1 click!
        assert_eq!(
            resolve_display_mode_target((2560, 1440, 120), &modes, None, None, Some(320)).unwrap(),
            (1920, 1080, 320)
        );
    }

    #[test]
    fn dual_mode_320_auto_snap_fixes_2k_120hz_and_ignores_4k_mode() {
        let dual_320_modes = vec![
            ResolutionOption {
                width: 2560,
                height: 1440,
                refresh_rates: vec![60, 120],
            },
            ResolutionOption {
                width: 1920,
                height: 1080,
                refresh_rates: vec![60, 120, 240, 320],
            },
        ];
        // Windows dumbly lands on 2K@120Hz -> auto-snap to 1080P@320Hz!
        assert_eq!(
            detect_dual_mode_320_snap_target((2560, 1440, 120), &dual_320_modes),
            Some((1920, 1080, 320))
        );
        // Already at 1080P@320Hz -> no-op
        assert_eq!(
            detect_dual_mode_320_snap_target((1920, 1080, 320), &dual_320_modes),
            None
        );
        // In 4K@160Hz EDID -> never snap!
        let mode_4k = vec![
            ResolutionOption {
                width: 3840,
                height: 2160,
                refresh_rates: vec![60, 120, 160],
            },
            ResolutionOption {
                width: 1920,
                height: 1080,
                refresh_rates: vec![60, 120, 160],
            },
        ];
        assert_eq!(
            detect_dual_mode_320_snap_target((2560, 1440, 160), &mode_4k),
            None
        );
        // Native 2K 360Hz OLED esports monitor (other users' machines) -> NEVER downgrade to 1080P!
        let native_2k_360 = vec![
            ResolutionOption {
                width: 2560,
                height: 1440,
                refresh_rates: vec![60, 120, 240, 360],
            },
            ResolutionOption {
                width: 1920,
                height: 1080,
                refresh_rates: vec![60, 120, 240, 360],
            },
        ];
        assert_eq!(
            detect_dual_mode_320_snap_target((2560, 1440, 360), &native_2k_360),
            None
        );
        assert_eq!(
            detect_dual_mode_320_snap_target((2560, 1440, 144), &native_2k_360),
            None
        );
    }
}
