use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use windows::core::{GUID, HRESULT, Interface, PCWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{
    eCommunications, eConsole, eMultimedia, eRender, AudioSessionStateActive, ERole,
    IAudioCaptureClient, IAudioClient, IAudioSessionControl2, IAudioSessionManager2,
    IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, DEVICE_STATE_ACTIVE, WAVEFORMATEX,
    WAVEFORMATEXTENSIBLE,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

pub const FFT_N: usize = 512;

#[derive(Debug, Clone, Copy, Default)]
pub struct AudioFrame {
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    pub pitch: f32,
    pub beat: f32,
}

#[derive(Default)]
struct EnvelopeTracker {
    gain_env: f32,
    bass_ema: f32,
    pitch_ema: f32,
}

impl EnvelopeTracker {
    fn new() -> Self {
        Self {
            gain_env: 0.08,
            bass_ema: 0.0,
            pitch_ema: 0.45,
        }
    }

    fn process(&mut self, raw_bass: f32, raw_mid: f32, raw_high: f32, raw_pitch: f32) -> AudioFrame {
        let peak_raw = raw_bass.max(raw_mid).max(raw_high);
        if peak_raw > self.gain_env {
            self.gain_env = self.gain_env * 0.72 + peak_raw * 0.28;
        } else {
            self.gain_env = (self.gain_env * 0.992).max(0.032);
        }
        let scale = 1.0 / self.gain_env.max(0.032);

        let bass = (raw_bass * scale * 0.92).powf(0.82).clamp(0.0, 1.0);
        let mid = (raw_mid * scale * 1.05).powf(0.85).clamp(0.0, 1.0);
        let high = (raw_high * scale * 1.25).powf(0.85).clamp(0.0, 1.0);

        let beat = ((bass - self.bass_ema) * 2.5).clamp(0.0, 1.0);
        self.bass_ema = self.bass_ema * 0.84 + bass * 0.16;

        // Only update pitch tracker when meaningful audio energy is present
        if peak_raw > 0.004 {
            self.pitch_ema = self.pitch_ema * 0.65 + raw_pitch.clamp(0.0, 1.0) * 0.35;
        }

        AudioFrame {
            bass,
            mid,
            high,
            pitch: self.pitch_ema.clamp(0.0, 1.0),
            beat,
        }
    }
}

/// In-place radix-2 Cooley-Tukey FFT on power-of-two real/imag slices.
fn fft_in_place(re: &mut [f32; FFT_N], im: &mut [f32; FFT_N]) {
    let mut j = 0usize;
    for i in 1..FFT_N {
        let mut bit = FFT_N >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= FFT_N {
        let half = len >> 1;
        let ang = -2.0 * PI / (len as f32);
        let wlen_re = ang.cos();
        let wlen_im = ang.sin();
        for i in (0..FFT_N).step_by(len) {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let next_w_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_w_re;
            }
        }
        len <<= 1;
    }
}

/// Computes raw (bass, mid, high, pitch_norm) from a 512-sample mono window.
pub fn analyze_spectrum_raw(samples: &[f32; FFT_N], sample_rate: f32) -> (f32, f32, f32, f32) {
    let mut re = [0.0f32; FFT_N];
    let mut im = [0.0f32; FFT_N];
    let denom = (FFT_N - 1) as f32;
    for i in 0..FFT_N {
        let w = 0.5 * (1.0 - (2.0 * PI * (i as f32) / denom).cos());
        re[i] = samples[i] * w;
    }
    fft_in_place(&mut re, &mut im);

    let bin_hz = sample_rate / (FFT_N as f32);
    let norm = 2.0 / (FFT_N as f32);

    let mut bass_sum = 0.0f32;
    let mut bass_cnt = 0.0f32;
    let mut mid_sum = 0.0f32;
    let mut mid_cnt = 0.0f32;
    let mut high_sum = 0.0f32;
    let mut high_cnt = 0.0f32;

    let mut pitch_w_sum = 0.0f32;
    let mut pitch_num = 0.0f32;
    let log_span = (3400.0f32 / 110.0f32).log2();

    for k in 1..(FFT_N / 2) {
        let f = (k as f32) * bin_hz;
        let mag = (re[k] * re[k] + im[k] * im[k]).sqrt() * norm;
        if (45.0..=260.0).contains(&f) {
            bass_sum += mag * mag;
            bass_cnt += 1.0;
        } else if (260.0..=1800.0).contains(&f) {
            mid_sum += mag * mag;
            mid_cnt += 1.0;
        } else if (1800.0..=7500.0).contains(&f) {
            high_sum += mag * mag;
            high_cnt += 1.0;
        }

        if (110.0..=3400.0).contains(&f) {
            let pwr = mag * mag;
            let log_pos = ((f / 110.0).log2() / log_span).clamp(0.0, 1.0);
            pitch_num += pwr * log_pos;
            pitch_w_sum += pwr;
        }
    }

    let raw_bass = if bass_cnt > 0.0 { (bass_sum / bass_cnt).sqrt() } else { 0.0 };
    let raw_mid = if mid_cnt > 0.0 { (mid_sum / mid_cnt).sqrt() } else { 0.0 };
    let raw_high = if high_cnt > 0.0 { (high_sum / high_cnt).sqrt() } else { 0.0 };
    let raw_pitch = if pitch_w_sum > 1e-9 {
        (pitch_num / pitch_w_sum).clamp(0.0, 1.0)
    } else {
        0.45
    };

    (raw_bass, raw_mid, raw_high, raw_pitch)
}

#[derive(Clone, Copy)]
enum SampleFmt {
    Float32,
    Int16,
}

/// Native Windows WASAPI Loopback real-time audio spectrum & pitch streamer.
/// Automatically pauses capture with 0% CPU when music is paused or Home is hidden.
#[derive(Clone)]
pub struct AudioReactiveController {
    active: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl Default for AudioReactiveController {
    fn default() -> Self {
        Self {
            active: Arc::new(AtomicBool::new(false)),
            stop: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl AudioReactiveController {
    pub fn set_active(&self, on: bool) {
        self.active.store(on, Ordering::Relaxed);
    }

    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.active.store(false, Ordering::Relaxed);
    }

    pub fn start<F>(&self, on_frame: F)
    where
        F: Fn(AudioFrame) + Send + Sync + 'static,
    {
        let active = Arc::clone(&self.active);
        let stop = Arc::clone(&self.stop);
        thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            while !stop.load(Ordering::Relaxed) {
                if !active.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(120));
                    continue;
                }
                if !run_wasapi_loopback_session(&active, &stop, &on_frame) {
                    run_peak_meter_fallback_session(&active, &stop, &on_frame);
                }
                thread::sleep(Duration::from_millis(250));
            }
            unsafe {
                CoUninitialize();
            }
        });
    }
}

fn run_wasapi_loopback_session<F>(
    active: &AtomicBool,
    stop: &AtomicBool,
    on_frame: &F,
) -> bool
where
    F: Fn(AudioFrame),
{
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            match CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                Ok(e) => e,
                Err(_) => return false,
            };
        let device = match enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) {
            Ok(d) => d,
            Err(_) => return false,
        };
        let audio_client: IAudioClient = match device.Activate(CLSCTX_ALL, None) {
            Ok(c) => c,
            Err(_) => return false,
        };
        let mix_ptr = match audio_client.GetMixFormat() {
            Ok(p) if !p.is_null() => p,
            _ => return false,
        };

        let wf: WAVEFORMATEX = *mix_ptr;
        let channels = (wf.nChannels as usize).max(1);
        let sample_rate = (wf.nSamplesPerSec as f32).max(8000.0);
        let fmt = if wf.wFormatTag == 3 && wf.wBitsPerSample == 32 {
            Some(SampleFmt::Float32)
        } else if wf.wFormatTag == 1 && wf.wBitsPerSample == 16 {
            Some(SampleFmt::Int16)
        } else if wf.wFormatTag == 0xFFFE {
            let ext = &*(mix_ptr as *const WAVEFORMATEXTENSIBLE);
            let sub_tag = ext.SubFormat.data1;
            if sub_tag == 3 && wf.wBitsPerSample == 32 {
                Some(SampleFmt::Float32)
            } else if sub_tag == 1 && wf.wBitsPerSample == 16 {
                Some(SampleFmt::Int16)
            } else {
                None
            }
        } else {
            None
        };

        let init_ok = fmt.is_some()
            && audio_client
                .Initialize(
                    AUDCLNT_SHAREMODE_SHARED,
                    AUDCLNT_STREAMFLAGS_LOOPBACK,
                    1_000_000, // 100ms buffer
                    0,
                    mix_ptr,
                    None,
                )
                .is_ok();

        CoTaskMemFree(Some(mix_ptr as *const _));

        let Some(sample_fmt) = fmt else {
            return false;
        };
        if !init_ok {
            return false;
        }

        let capture: IAudioCaptureClient = match audio_client.GetService() {
            Ok(c) => c,
            Err(_) => return false,
        };
        if audio_client.Start().is_err() {
            return false;
        }

        let mut ring = [0.0f32; FFT_N];
        let mut ring_pos = 0usize;
        let mut tracker = EnvelopeTracker::new();
        let mut last_emit = Instant::now();
        let mut idle_since: Option<Instant> = None;
        let mut settled_silent = false;

        while !stop.load(Ordering::Relaxed) {
            if !active.load(Ordering::Relaxed) {
                let since = idle_since.get_or_insert_with(Instant::now);
                if since.elapsed() > Duration::from_secs(2) {
                    break;
                }
                thread::sleep(Duration::from_millis(60));
                continue;
            }
            idle_since = None;

            let mut got_audio = false;
            loop {
                let next_len = match capture.GetNextPacketSize() {
                    Ok(n) => n,
                    Err(_) => {
                        let _ = audio_client.Stop();
                        return true;
                    }
                };
                if next_len == 0 {
                    break;
                }
                let mut data_ptr = std::ptr::null_mut();
                let mut num_frames = 0u32;
                let mut flags = 0u32;
                if capture
                    .GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
                    .is_err()
                {
                    let _ = audio_client.Stop();
                    return true;
                }
                let frames = num_frames as usize;
                let silent = (flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)) != 0 || data_ptr.is_null();
                if silent {
                    for _ in 0..frames {
                        ring[ring_pos] = 0.0;
                        ring_pos = (ring_pos + 1) % FFT_N;
                    }
                } else {
                    got_audio = true;
                    match sample_fmt {
                        SampleFmt::Float32 => {
                            let slice = std::slice::from_raw_parts(
                                data_ptr as *const f32,
                                frames * channels,
                            );
                            for f in 0..frames {
                                let mut acc = 0.0f32;
                                let base = f * channels;
                                for c in 0..channels {
                                    acc += slice[base + c];
                                }
                                ring[ring_pos] = acc / (channels as f32);
                                ring_pos = (ring_pos + 1) % FFT_N;
                            }
                        }
                        SampleFmt::Int16 => {
                            let slice = std::slice::from_raw_parts(
                                data_ptr as *const i16,
                                frames * channels,
                            );
                            for f in 0..frames {
                                let mut acc = 0.0f32;
                                let base = f * channels;
                                for c in 0..channels {
                                    acc += (slice[base + c] as f32) / 32768.0;
                                }
                                ring[ring_pos] = acc / (channels as f32);
                                ring_pos = (ring_pos + 1) % FFT_N;
                            }
                        }
                    }
                }
                let _ = capture.ReleaseBuffer(num_frames);
            }

            if last_emit.elapsed() >= Duration::from_millis(36) {
                last_emit = Instant::now();
                if got_audio {
                    settled_silent = false;
                    // Linearize ring buffer for FFT
                    let mut ordered = [0.0f32; FFT_N];
                    let tail = FFT_N - ring_pos;
                    ordered[..tail].copy_from_slice(&ring[ring_pos..]);
                    ordered[tail..].copy_from_slice(&ring[..ring_pos]);
                    let (rb, rm, rh, rp) = analyze_spectrum_raw(&ordered, sample_rate);
                    let frame = tracker.process(rb, rm, rh, rp);
                    on_frame(frame);
                } else if !settled_silent {
                    let frame = tracker.process(0.0, 0.0, 0.0, tracker.pitch_ema);
                    if frame.bass < 0.004 && frame.mid < 0.004 && frame.high < 0.004 && frame.beat < 0.004 {
                        settled_silent = true;
                        on_frame(AudioFrame::default());
                    } else {
                        on_frame(frame);
                    }
                }
            }

            thread::sleep(Duration::from_millis(if settled_silent { 32 } else { 12 }));
        }

        let _ = audio_client.Stop();
        true
    }
}

fn run_peak_meter_fallback_session<F>(
    active: &AtomicBool,
    stop: &AtomicBool,
    on_frame: &F,
) where
    F: Fn(AudioFrame),
{
    unsafe {
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return;
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) else {
            return;
        };
        let Ok(meter) = device.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None) else {
            return;
        };
        let mut prev = 0.0f32;
        let mut phase = 0.0f32;
        let mut settled_silent = false;
        while !stop.load(Ordering::Relaxed) && active.load(Ordering::Relaxed) {
            let peak = meter.GetPeakValue().unwrap_or(0.0).clamp(0.0, 1.0);
            if peak < 0.003 && prev < 0.003 {
                if !settled_silent {
                    settled_silent = true;
                    prev = 0.0;
                    on_frame(AudioFrame::default());
                }
                thread::sleep(Duration::from_millis(60));
                continue;
            }
            settled_silent = false;
            let beat = ((peak - prev) * 2.8).clamp(0.0, 1.0);
            prev = prev * 0.8 + peak * 0.2;
            phase += 0.14;
            let pitch = (0.35 + peak * 0.45 + phase.sin() * 0.12).clamp(0.0, 1.0);
            on_frame(AudioFrame {
                bass: peak,
                mid: (peak * 0.9).clamp(0.0, 1.0),
                high: (peak * 0.7 + beat * 0.3).clamp(0.0, 1.0),
                pitch,
                beat,
            });
            thread::sleep(Duration::from_millis(40));
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppAudioState {
    pub process: String,
    pub active: bool,
    pub muted: bool,
    pub peak: f32,
}

fn process_stem_from_pid(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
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
        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&full)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
    }
}

fn is_music_player_stem(stem: &str) -> bool {
    matches!(
        stem,
        "qqmusic" | "cloudmusic" | "spotify" | "kugou" | "kuwo" | "applemusic" | "foobar2000" | "musicbee"
    )
}

/// Enumerates all per-app WASAPI audio sessions on the default output device,
/// returning live peak loudness, audible activity, and individual mute state per process stem.
pub fn query_app_audio_states() -> Vec<AppAudioState> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut by_proc: HashMap<String, (bool, bool, bool, f32)> = HashMap::new(); // (any_active, any_unmuted, any_muted, max_peak)

        let res: Result<(), ()> = (|| {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|_| ())?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .map_err(|_| ())?;
            let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).map_err(|_| ())?;
            let list = mgr.GetSessionEnumerator().map_err(|_| ())?;
            let count = list.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctl) = list.GetSession(i) else { continue };
                let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                let pid = ctl2.GetProcessId().unwrap_or(0);
                let Some(stem) = process_stem_from_pid(pid) else { continue };
                if stem == "immersivedeck" || stem == "immersive-deck" {
                    continue;
                }
                let state_active = ctl.GetState().map(|s| s == AudioSessionStateActive).unwrap_or(false);
                let peak = ctl
                    .cast::<IAudioMeterInformation>()
                    .ok()
                    .and_then(|m| m.GetPeakValue().ok())
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);
                let muted = ctl
                    .cast::<ISimpleAudioVolume>()
                    .ok()
                    .and_then(|v| v.GetMute().ok())
                    .map(|b| b.as_bool())
                    .unwrap_or(false);

                let audible = state_active && peak > 0.004;
                let entry = by_proc.entry(stem).or_insert((false, false, false, 0.0));
                if audible {
                    entry.0 = true;
                }
                if muted {
                    entry.2 = true;
                } else {
                    entry.1 = true;
                }
                if peak > entry.3 {
                    entry.3 = peak;
                }
            }
            Ok(())
        })();
        let _ = res;

        by_proc
            .into_iter()
            .map(|(process, (any_active, any_unmuted, any_muted, max_peak))| AppAudioState {
                process,
                active: any_active,
                muted: any_muted && !any_unmuted,
                peak: max_peak,
            })
            .collect()
    }
}

/// Individually mutes/unmutes a specific app (or `"__music__"` for active music players)
/// via Windows WASAPI `ISimpleAudioVolume` — zero impact on other apps' audio!
pub fn toggle_process_audio_mute(target_process: &str, force_mute: Option<bool>) -> Result<bool, String> {
    let norm = target_process
        .trim()
        .to_ascii_lowercase()
        .strip_suffix(".exe")
        .unwrap_or(target_process.trim())
        .to_ascii_lowercase();
    if norm.is_empty() {
        return Err("未指定应用进程名".into());
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|_| "无法初始化系统音频会话".to_string())?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .map_err(|_| "未找到默认音频输出设备".to_string())?;
        let mgr: IAudioSessionManager2 = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|_| "无法获取音频会话管理器".to_string())?;
        let list = mgr
            .GetSessionEnumerator()
            .map_err(|_| "无法枚举应用音频会话".to_string())?;
        let count = list.GetCount().unwrap_or(0);

        let mut matched: Vec<(ISimpleAudioVolume, bool)> = Vec::new();
        for i in 0..count {
            let Ok(ctl) = list.GetSession(i) else { continue };
            let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
            let pid = ctl2.GetProcessId().unwrap_or(0);
            let Some(stem) = process_stem_from_pid(pid) else { continue };
            let is_match = if norm == "__music__" {
                is_music_player_stem(&stem)
            } else {
                stem == norm || stem.contains(&norm) || norm.contains(&stem)
            };
            if is_match {
                if let Ok(vol) = ctl.cast::<ISimpleAudioVolume>() {
                    let cur = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                    matched.push((vol, cur));
                }
            }
        }

        if matched.is_empty() {
            return Err("该应用当前没有活跃的音频通道".into());
        }
        let all_muted = matched.iter().all(|(_, m)| *m);
        let next_mute = force_mute.unwrap_or(!all_muted);
        for (vol, _) in matched {
            let _ = vol.SetMute(next_mute, std::ptr::null());
        }
        Ok(next_mute)
    }
}

static DUCKED_APP_VOLUMES: OnceLock<Mutex<HashMap<u32, f32>>> = OnceLock::new();
static DUCK_STARTED_SECS: AtomicU64 = AtomicU64::new(0);

fn now_epoch_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Startup & crash-recovery guard: if a previous ImmersiveDeck run was killed while audio ducking
/// was active (leaving QQMusic / VALORANT stuck at 3%..24% in Volume Mixer), restore them to 100%!
pub fn recover_stuck_ducked_sessions() -> usize {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let my_pid = GetCurrentProcessId();
        let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return 0;
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) else {
            return 0;
        };
        let Ok(mgr): Result<IAudioSessionManager2, _> = device.Activate(CLSCTX_ALL, None) else {
            return 0;
        };
        let Ok(list) = mgr.GetSessionEnumerator() else {
            return 0;
        };
        let count = list.GetCount().unwrap_or(0);
        let mut fixed = 0usize;
        for i in 0..count {
            let Ok(ctl) = list.GetSession(i) else { continue };
            let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
            let pid = ctl2.GetProcessId().unwrap_or(0);
            if pid == 0 || pid == my_pid {
                continue;
            }
            let Ok(vol) = ctl.cast::<ISimpleAudioVolume>() else { continue };
            let cur = vol.GetMasterVolume().unwrap_or(1.0);
            if cur > 0.005 && cur <= 0.24 {
                if vol.SetMasterVolume(1.0, std::ptr::null()).is_ok() {
                    fixed += 1;
                }
            }
        }
        DUCK_STARTED_SECS.store(0, Ordering::Relaxed);
        fixed
    }
}

/// Watchdog called periodically: if audio ducking has been active longer than `max_secs`
/// (e.g. a TTS ended event was dropped), automatically restore all ducked apps to full volume!
pub fn unduck_if_stale(max_secs: u64) -> usize {
    let started = DUCK_STARTED_SECS.load(Ordering::Relaxed);
    if started > 0 && now_epoch_secs().saturating_sub(started) >= max_secs {
        return duck_other_app_audio(false, 1.0);
    }
    0
}

/// Native <1ms WASAPI Audio Ducking: smoothly lowers QQ Music / browser / media player sessions
/// while the user is speaking so ambient playback never interferes with voice capture,
/// then restores every session to its exact original volume once listening stops.
/// Never touches ImmersiveDeck's own process so our voice chimes & Neural TTS remain crisp!
pub fn duck_other_app_audio(duck: bool, ratio: f32) -> usize {
    let store = DUCKED_APP_VOLUMES.get_or_init(|| Mutex::new(HashMap::new()));
    let clamped_ratio = ratio.clamp(0.08, 0.75);

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let my_pid = GetCurrentProcessId();
        let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return 0;
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) else {
            return 0;
        };
        let Ok(mgr): Result<IAudioSessionManager2, _> = device.Activate(CLSCTX_ALL, None) else {
            return 0;
        };
        let Ok(list) = mgr.GetSessionEnumerator() else {
            return 0;
        };
        let count = list.GetCount().unwrap_or(0);

        if duck {
            let Ok(mut map) = store.lock() else { return 0 };
            let mut affected = 0usize;
            for i in 0..count {
                let Ok(ctl) = list.GetSession(i) else { continue };
                let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                let pid = ctl2.GetProcessId().unwrap_or(0);
                if pid == 0 || pid == my_pid {
                    continue;
                }
                let Some(stem) = process_stem_from_pid(pid) else {
                    // Never blindly duck an unresolvable process (e.g. sandboxed WebView2 audio renderer)
                    continue;
                };
                // Never duck ImmersiveDeck itself OR its WebView2 child renderer (where our Neural TTS plays!)
                if matches!(
                    stem.as_str(),
                    "immersivedeck" | "immersive-deck" | "msedgewebview2" | "python" | "pythonw"
                ) {
                    // Self-heal if our own WebView2 audio session somehow got stuck at a low volume
                    if let Ok(vol) = ctl.cast::<ISimpleAudioVolume>() {
                        let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        let cur = vol.GetMasterVolume().unwrap_or(1.0);
                        if !muted && cur > 0.005 && cur <= 0.35 {
                            let _ = vol.SetMasterVolume(1.0, std::ptr::null());
                        }
                    }
                    continue;
                }
                let Ok(vol) = ctl.cast::<ISimpleAudioVolume>() else { continue };
                let cur = vol.GetMasterVolume().unwrap_or(1.0);
                // Never double-duck an already-ducked session (prevents 16% -> 3% compounding!)
                if !map.contains_key(&pid) && cur <= 0.25 {
                    continue;
                }
                let orig = *map.entry(pid).or_insert(cur);
                let target = (orig * clamped_ratio).clamp(0.22, orig);
                if vol.SetMasterVolume(target, std::ptr::null()).is_ok() {
                    affected += 1;
                }
            }
            if affected > 0 {
                DUCK_STARTED_SECS.store(now_epoch_secs().max(1), Ordering::Relaxed);
            }
            affected
        } else {
            DUCK_STARTED_SECS.store(0, Ordering::Relaxed);
            let saved: HashMap<u32, f32> = {
                let Ok(mut map) = store.lock() else { return 0 };
                if map.is_empty() {
                    return 0;
                }
                std::mem::take(&mut *map)
            };
            let mut restored = 0usize;
            for i in 0..count {
                let Ok(ctl) = list.GetSession(i) else { continue };
                let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                let pid = ctl2.GetProcessId().unwrap_or(0);
                if let Some(&orig_vol) = saved.get(&pid) {
                    if let Ok(vol) = ctl.cast::<ISimpleAudioVolume>() {
                        if vol.SetMasterVolume(orig_vol.clamp(0.0, 1.0), std::ptr::null()).is_ok() {
                            restored += 1;
                        }
                    }
                }
            }
            restored
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioOutputDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub short_kind: String, // "headphone" | "speaker" | "laptop" | "monitor" | "other"
}

const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};
const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

#[repr(C)]
struct IPolicyConfigVtbl {
    query_interface: unsafe extern "system" fn(*mut std::ffi::c_void, *const GUID, *mut *mut std::ffi::c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32,
    release: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32,
    _pad: [*const std::ffi::c_void; 10], // slots 3..=12
    set_default_endpoint: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT,
}

#[repr(C)]
struct IPolicyConfigRaw {
    vtbl: *const IPolicyConfigVtbl,
}

fn classify_audio_device_kind(name: &str) -> &'static str {
    let low = name.to_ascii_lowercase();
    if low.contains("hands-free") {
        return "other";
    }
    if name.contains("耳机") || low.contains("headphone") || low.contains("headset") || low.contains("earbud") || low.contains("airpod") {
        return "headphone";
    }
    if low.contains("soundbar") || name.contains("花再") || name.contains("音响") || name.contains("音箱") || low.contains("edifier") || low.contains("jbl") || low.contains("bose") || low.contains("harman") {
        return "speaker";
    }
    if low.contains("nvidia") || low.contains("amd high definition") || low.contains("display audio") || low.contains("hdmi") || low.contains("u27") || low.contains("monitor") {
        return "monitor";
    }
    if name.contains("扬声器") || low.contains("speaker") || low.contains("realtek") || low.contains("high definition audio") {
        return "laptop";
    }
    "other"
}

/// Enumerates all active Windows audio output devices in ~2ms via native WASAPI.
pub fn list_audio_output_devices() -> Vec<AudioOutputDevice> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut out = Vec::new();
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return out;
        };
        let default_id = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .ok()
            .and_then(|d| d.GetId().ok())
            .map(|pw| {
                let s = pw.to_string().unwrap_or_default();
                CoTaskMemFree(Some(pw.0 as *const _));
                s
            })
            .unwrap_or_default();

        let Ok(col) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else {
            return out;
        };
        let count = col.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(dev) = col.Item(i) else { continue };
            let Ok(id_pw) = dev.GetId() else { continue };
            let id = id_pw.to_string().unwrap_or_default();
            CoTaskMemFree(Some(id_pw.0 as *const _));

            let mut name = String::new();
            if let Ok(store) = dev.OpenPropertyStore(STGM_READ) {
                if let Ok(mut pv) = store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME) {
                    name = pv.to_string();
                    let _ = PropVariantClear(&mut pv);
                }
            }
            if name.trim().is_empty() {
                continue;
            }
            let short_kind = classify_audio_device_kind(&name).to_string();
            out.push(AudioOutputDevice {
                is_default: !default_id.is_empty() && id == default_id,
                id,
                name,
                short_kind,
            });
        }
        // Hide low-bitrate Bluetooth Hands-Free AG duplicates unless no other devices exist
        if out.iter().any(|d| !d.name.to_ascii_lowercase().contains("hands-free")) {
            out.retain(|d| !d.name.to_ascii_lowercase().contains("hands-free"));
        }
        out
    }
}

/// Pure device-matching logic for natural Chinese & English queries ("耳机" / "音响" / "笔记本" / "显示器" / device name).
pub fn pick_best_audio_device<'a>(
    devices: &'a [AudioOutputDevice],
    raw_query: &str,
) -> Option<&'a AudioOutputDevice> {
    let q = raw_query.trim();
    if q.is_empty() || devices.is_empty() {
        return None;
    }
    let low = q.to_ascii_lowercase();

    // 1. Direct device ID match (from 1-click UI pill)
    if let Some(exact) = devices.iter().find(|d| d.id == q) {
        return Some(exact);
    }

    let want_headphone = q.contains("耳机") || q.contains("耳麦") || q.contains("头戴") || low.contains("headphone") || low.contains("headset");
    let want_speaker = q.contains("音响") || q.contains("音箱") || q.contains("外放") || q.contains("花再") || q.contains("漫步者") || low.contains("soundbar") || low.contains("halo");
    let want_laptop = q.contains("笔记本") || q.contains("本机") || q.contains("电脑") || q.contains("自带") || q.contains("内置");
    let want_monitor = q.contains("显示器") || q.contains("屏幕") || low.contains("hdmi") || low.contains("u27");

    let mut best: Option<(&AudioOutputDevice, i32)> = None;
    for d in devices {
        let dlow = d.name.to_ascii_lowercase();
        let mut score = 0i32;

        if dlow.contains("hands-free") {
            score -= 80;
        }
        if dlow.contains(&low) || d.name.contains(q) {
            score += 90;
        }
        if want_headphone {
            if d.short_kind == "headphone" {
                score += 120;
            }
            if d.name.contains("耳机") && !dlow.contains("hands-free") {
                score += 40;
            }
        }
        if want_speaker {
            if d.short_kind == "speaker" {
                score += 120;
            }
            if dlow.contains("soundbar") || d.name.contains("花再") {
                score += 50;
            }
            // Fallback to laptop/external speaker if no dedicated soundbar exists
            if d.short_kind == "laptop" {
                score += 20;
            }
        }
        if want_laptop {
            if d.short_kind == "laptop" {
                score += 120;
            }
            if d.name.contains("扬声器") && (dlow.contains("high definition audio") || dlow.contains("realtek")) && !dlow.contains("nvidia") && !dlow.contains("soundbar") {
                score += 50;
            }
        }
        if want_monitor {
            if d.short_kind == "monitor" {
                score += 120;
            }
        }

        if score > 0 && best.map(|(_, bs)| score > bs).unwrap_or(true) {
            best = Some((d, score));
        }
    }
    best.map(|(d, _)| d)
}

/// Sets the Windows default audio output device in ~8ms via native COM `IPolicyConfig::SetDefaultEndpoint`.
pub fn set_default_audio_endpoint_by_id(device_id: &str) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let unk: windows::core::IUnknown =
            CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)
                .map_err(|e| format!("无法初始化音频切换组件: {}", e))?;
        let mut raw_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let hr = (unk.vtable().QueryInterface)(unk.as_raw(), &IID_POLICY_CONFIG, &mut raw_ptr);
        if hr.is_err() || raw_ptr.is_null() {
            return Err("当前系统不支持 IPolicyConfig 快速切声道".into());
        }
        let pc = raw_ptr as *mut IPolicyConfigRaw;
        let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
        let mut ok_any = false;
        for role in [eConsole, eMultimedia, eCommunications] {
            let r = ((*(*pc).vtbl).set_default_endpoint)(raw_ptr, PCWSTR(wide.as_ptr()), role);
            if r.is_ok() {
                ok_any = true;
            }
        }
        ((*(*pc).vtbl).release)(raw_ptr);
        if ok_any {
            Ok(())
        } else {
            Err("切换系统默认输出设备失败".into())
        }
    }
}

/// Strict priority device picker for Alarms:
/// Soundbar/Speaker (音响) > Laptop/Host Speaker (主机扬声器) > Monitor > Headphone (last resort only!).
pub fn pick_alarm_priority_audio_device(devices: &[AudioOutputDevice]) -> Option<&AudioOutputDevice> {
    let valid: Vec<&AudioOutputDevice> = devices
        .iter()
        .filter(|d| !d.name.to_ascii_lowercase().contains("hands-free"))
        .collect();
    for kind in ["speaker", "laptop", "monitor", "headphone"] {
        if let Some(hit) = valid.iter().find(|d| d.short_kind == kind) {
            return Some(*hit);
        }
    }
    valid.into_iter().next().or_else(|| devices.first())
}

/// Enforces alarm playback priority (音响 > 主机扬声器 > 耳机), immediately switching away from headphones!
pub fn enforce_alarm_audio_priority() -> Result<AudioOutputDevice, String> {
    let devices = list_audio_output_devices();
    let Some(target) = pick_alarm_priority_audio_device(&devices) else {
        return Err("未找到可用的声音输出设备".into());
    };
    if !target.is_default {
        set_default_audio_endpoint_by_id(&target.id)?;
    }
    let mut chosen = target.clone();
    chosen.is_default = true;
    Ok(chosen)
}

/// 10ms instant voice/UI audio output switcher ("耳机" / "音响" / "笔记本" / exact device ID).
pub fn switch_audio_output_device(query: &str) -> Result<AudioOutputDevice, String> {
    let devices = list_audio_output_devices();
    let Some(target) = pick_best_audio_device(&devices, query) else {
        let avail: Vec<&str> = devices.iter().map(|d| d.name.as_str()).collect();
        return Err(format!("没找到匹配「{}」的声音设备（当前可用：{}）", query, avail.join("、")));
    };
    set_default_audio_endpoint_by_id(&target.id)?;
    let mut chosen = target.clone();
    chosen.is_default = true;
    Ok(chosen)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioMixerSession {
    pub process: String,
    pub display_name: String,
    pub pid: u32,
    pub volume: u8,
    pub muted: bool,
    pub active: bool,
    pub peak: f32,
    pub icon_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioMixerSnapshot {
    pub master_volume: u8,
    pub master_muted: bool,
    pub devices: Vec<AudioOutputDevice>,
    pub sessions: Vec<AudioMixerSession>,
}

fn process_exe_path_from_pid(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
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
        if !ok || len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Captures full VisionOS per-app WASAPI audio mixer state (master volume/mute + output devices + all app sessions).
pub fn get_audio_mixer_snapshot(icon_cache_dir: &Path) -> AudioMixerSnapshot {
    let devices = list_audio_output_devices();
    let mut master_volume = 50u8;
    let mut master_muted = false;
    let mut by_proc: HashMap<String, AudioMixerSession> = HashMap::new();

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let my_pid = GetCurrentProcessId();
        let res: Result<(), ()> = (|| {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|_| ())?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .map_err(|_| ())?;

            if let Ok(ep_vol) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                if let Ok(scalar) = ep_vol.GetMasterVolumeLevelScalar() {
                    master_volume = (scalar.clamp(0.0, 1.0) * 100.0).round() as u8;
                }
                if let Ok(m) = ep_vol.GetMute() {
                    master_muted = m.as_bool();
                }
            }

            let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).map_err(|_| ())?;
            let list = mgr.GetSessionEnumerator().map_err(|_| ())?;
            let count = list.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctl) = list.GetSession(i) else { continue };
                let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                let pid = ctl2.GetProcessId().unwrap_or(0);
                if pid == 0 || pid == my_pid {
                    continue;
                }
                let Some(full_path) = process_exe_path_from_pid(pid) else { continue };
                let stem = Path::new(&full_path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if stem.is_empty() || stem == "audiodg" || stem == "immersivedeck" {
                    continue;
                }
                let active = ctl.GetState().ok() == Some(AudioSessionStateActive);
                let (vol_pct, muted) = ctl
                    .cast::<ISimpleAudioVolume>()
                    .map(|v| {
                        let lv = (v.GetMasterVolume().unwrap_or(1.0).clamp(0.0, 1.0) * 100.0).round() as u8;
                        let mu = v.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        (lv, mu)
                    })
                    .unwrap_or((100, false));
                let peak = ctl
                    .cast::<IAudioMeterInformation>()
                    .and_then(|m| m.GetPeakValue())
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);

                let display_name = crate::sys_monitor::friendly_app_name(&stem)
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        Path::new(&full_path)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&stem)
                            .to_string()
                    });

                let icon_path = {
                    let safe: String = stem
                        .chars()
                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                        .collect();
                    let out_png = icon_cache_dir.join(format!("proc_{}.png", safe));
                    if out_png.is_file() {
                        Some(out_png.to_string_lossy().to_string())
                    } else {
                        crate::scanners::apps::extract_file_icon_png(Path::new(&full_path), &out_png)
                            .map(|p| p.to_string_lossy().to_string())
                    }
                };

                let entry = by_proc.entry(stem.clone()).or_insert(AudioMixerSession {
                    process: stem,
                    display_name,
                    pid,
                    volume: vol_pct,
                    muted,
                    active,
                    peak,
                    icon_path,
                });
                entry.active |= active;
                if peak > entry.peak {
                    entry.peak = peak;
                }
                if !muted {
                    entry.muted = false;
                    entry.volume = vol_pct;
                }
            }
            Ok(())
        })();
        let _ = res;
    }

    let mut sessions: Vec<AudioMixerSession> = by_proc.into_values().collect();
    sessions.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| b.peak.partial_cmp(&a.peak).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.display_name.cmp(&b.display_name))
    });

    AudioMixerSnapshot {
        master_volume,
        master_muted,
        devices,
        sessions,
    }
}

/// Sets exact WASAPI master volume (0..=100) and optional mute state for a specific process stem.
pub fn set_process_audio_volume(
    target_process: &str,
    volume_pct: Option<u8>,
    force_mute: Option<bool>,
) -> Result<(), String> {
    let norm = target_process
        .trim()
        .to_ascii_lowercase()
        .strip_suffix(".exe")
        .unwrap_or(target_process.trim())
        .to_ascii_lowercase();
    if norm.is_empty() {
        return Err("未指定应用进程名".into());
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|_| "无法初始化系统音频会话".to_string())?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .map_err(|_| "未找到默认音频输出设备".to_string())?;
        let mgr: IAudioSessionManager2 = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|_| "无法获取音频会话管理器".to_string())?;
        let list = mgr
            .GetSessionEnumerator()
            .map_err(|_| "无法枚举应用音频会话".to_string())?;
        let count = list.GetCount().unwrap_or(0);
        let mut touched = 0usize;
        for i in 0..count {
            let Ok(ctl) = list.GetSession(i) else { continue };
            let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
            let pid = ctl2.GetProcessId().unwrap_or(0);
            let Some(stem) = process_stem_from_pid(pid) else { continue };
            if stem == norm {
                if let Ok(vol) = ctl.cast::<ISimpleAudioVolume>() {
                    if let Some(pct) = volume_pct {
                        let scalar = (pct.min(100) as f32) / 100.0;
                        let _ = vol.SetMasterVolume(scalar, std::ptr::null());
                    }
                    if let Some(m) = force_mute {
                        let _ = vol.SetMute(m, std::ptr::null());
                    }
                    touched += 1;
                }
            }
        }
        if touched == 0 {
            return Err("该应用当前没有活跃音频通道".into());
        }
        Ok(())
    }
}

/// Sets system master output volume (0..=100) and optional mute state via WASAPI `IAudioEndpointVolume`.
pub fn set_master_audio_volume(volume_pct: Option<u8>, force_mute: Option<bool>) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|_| "无法初始化系统主音量接口".to_string())?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .map_err(|_| "未找到默认音频输出设备".to_string())?;
        let ep_vol: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|_| "无法获取系统主音量控制".to_string())?;
        if let Some(pct) = volume_pct {
            let scalar = (pct.min(100) as f32) / 100.0;
            ep_vol
                .SetMasterVolumeLevelScalar(scalar, std::ptr::null())
                .map_err(|_| "调节主音量失败".to_string())?;
        }
        if let Some(m) = force_mute {
            ep_vol
                .SetMute(m, std::ptr::null())
                .map_err(|_| "切换静音失败".to_string())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_distinguishes_low_bass_from_high_pitch_sine_wave() {
        let sr = 48000.0f32;
        let mut low = [0.0f32; FFT_N];
        let mut high = [0.0f32; FFT_N];
        for i in 0..FFT_N {
            let t = (i as f32) / sr;
            low[i] = (2.0 * PI * 140.0 * t).sin();
            high[i] = (2.0 * PI * 2400.0 * t).sin();
        }
        let (lb, lm, lh, lp) = analyze_spectrum_raw(&low, sr);
        let (hb, hm, hh, hp) = analyze_spectrum_raw(&high, sr);

        assert!(lb > lh * 5.0, "140Hz tone should dominate bass: lb={lb}, lh={lh}");
        assert!(hh > hb * 5.0, "2400Hz tone should dominate high: hh={hh}, hb={hb}");
        assert!(hp > lp + 0.45, "high pitch ({hp}) should exceed low pitch ({lp}); mid={lm}/{hm}");
    }

    #[test]
    fn picks_exact_audio_output_device_for_headphone_soundbar_laptop_and_monitor() {
        let devs = vec![
            AudioOutputDevice { id: "1".into(), name: "扬声器 (花再 Halo Soundbar)".into(), is_default: false, short_kind: "speaker".into() },
            AudioOutputDevice { id: "2".into(), name: "耳机 (High Definition Audio Device)".into(), is_default: true, short_kind: "headphone".into() },
            AudioOutputDevice { id: "3".into(), name: "U27G4 (NVIDIA High Definition Audio)".into(), is_default: false, short_kind: "monitor".into() },
            AudioOutputDevice { id: "4".into(), name: "扬声器 (High Definition Audio Device)".into(), is_default: false, short_kind: "laptop".into() },
            AudioOutputDevice { id: "5".into(), name: "头戴式耳机 (花再 Halo Soundbar Hands-Free)".into(), is_default: false, short_kind: "other".into() },
        ];
        assert_eq!(pick_best_audio_device(&devs, "耳机").unwrap().id, "2");
        assert_eq!(pick_best_audio_device(&devs, "音响").unwrap().id, "1");
        assert_eq!(pick_best_audio_device(&devs, "笔记本").unwrap().id, "4");
        assert_eq!(pick_best_audio_device(&devs, "显示器").unwrap().id, "3");
    }

    #[test]
    fn alarm_audio_priority_always_prefers_speaker_then_laptop_over_headphone() {
        let all_devs = vec![
            AudioOutputDevice { id: "hp".into(), name: "耳机 (High Definition Audio Device)".into(), is_default: true, short_kind: "headphone".into() },
            AudioOutputDevice { id: "lap".into(), name: "扬声器 (High Definition Audio Device)".into(), is_default: false, short_kind: "laptop".into() },
            AudioOutputDevice { id: "spk".into(), name: "扬声器 (花再 Halo Soundbar)".into(), is_default: false, short_kind: "speaker".into() },
        ];
        // Even though headphone is default, alarm MUST choose speaker!
        assert_eq!(pick_alarm_priority_audio_device(&all_devs).unwrap().id, "spk");

        // Without external soundbar, alarm MUST choose laptop speaker over headphone!
        let no_spk = vec![all_devs[0].clone(), all_devs[1].clone()];
        assert_eq!(pick_alarm_priority_audio_device(&no_spk).unwrap().id, "lap");

        // Only headphone exists -> falls back to headphone
        let only_hp = vec![all_devs[0].clone()];
        assert_eq!(pick_alarm_priority_audio_device(&only_hp).unwrap().id, "hp");
    }
}
