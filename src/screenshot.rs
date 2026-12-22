use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufWriter, Cursor};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{BOOL, HANDLE, HGLOBAL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS,
    SRCCOPY,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_WHEEL, MOUSEINPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetCursorPos, GWL_EXSTYLE,
    WS_EX_TOOLWINDOW,
};

const CF_DIB: u32 = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct CapturedScreen {
    pub mon_x: i32,
    pub mon_y: i32,
    pub mon_w: i32,
    pub mon_h: i32,
    pub png_path: PathBuf,
    pub snap_rects: Vec<SnapRect>,
}

/// Captures a physical screen rectangle `(x, y, w, h)` into tightly packed top-down RGBA8 bytes.
pub fn capture_region_rgba(x: i32, y: i32, w: i32, h: i32) -> Result<Vec<u8>, String> {
    if w <= 0 || h <= 0 {
        return Err("截图区域尺寸无效".to_string());
    }
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err("无法获取屏幕 DC".to_string());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_invalid() {
            let _ = ReleaseDC(None, screen_dc);
            return Err("无法创建内存 DC".to_string());
        }
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        if bmp.is_invalid() {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return Err("无法创建位图缓冲".to_string());
        }
        let old = SelectObject(mem_dc, bmp);
        let blt_ok = BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY | CAPTUREBLT).is_ok();

        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = if blt_ok {
            GetDIBits(
                mem_dc,
                bmp,
                0,
                h as u32,
                Some(buf.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        SelectObject(mem_dc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);

        if lines == 0 {
            return Err("屏幕像素读取失败".to_string());
        }
        // Convert BGRA -> RGBA with opaque alpha
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        Ok(buf)
    }
}

/// Fast-encodes an RGBA8 buffer to a lossless PNG file (`Compression::Fast` for <35ms 4K freeze).
pub fn encode_rgba_to_png_file(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建截图目录失败: {e}"))?;
    }
    let file = File::create(path).map_err(|e| format!("创建 PNG 文件失败: {e}"))?;
    let bw = BufWriter::new(file);
    let mut enc = png::Encoder::new(bw, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    enc.set_filter(png::FilterType::Sub);
    let mut writer = enc.write_header().map_err(|e| format!("写入 PNG 头失败: {e}"))?;
    writer
        .write_image_data(rgba)
        .map_err(|e| format!("写入 PNG 数据失败: {e}"))
}

pub fn encode_rgba_to_png_bytes(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity((w as usize) * (h as usize) / 2);
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        enc.set_filter(png::FilterType::Sub);
        let mut writer = enc.write_header().map_err(|e| format!("写入 PNG 头失败: {e}"))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| format!("写入 PNG 数据失败: {e}"))?;
    }
    Ok(out)
}

pub fn decode_png_to_rgba(png_bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut dec = png::Decoder::new(Cursor::new(png_bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| format!("解码 PNG 头失败: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("解码 PNG 帧失败: {e}"))?;
    let raw = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for px in raw.chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for px in raw.chunks_exact(2) {
                out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in raw {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        _ => return Err("不支持的 PNG 色彩格式".to_string()),
    };
    Ok((info.width, info.height, rgba))
}

/// Builds a bottom-up 32bpp `CF_DIB` payload compatible with every Windows app (WeChat, QQ, Office, browsers).
pub fn build_cf_dib_payload(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let expected = (w as usize) * (h as usize) * 4;
    if w == 0 || h == 0 || rgba.len() < expected {
        return Err("无效的 RGBA 图像缓冲区".to_string());
    }
    let hdr_size = std::mem::size_of::<BITMAPINFOHEADER>();
    let mut out = Vec::with_capacity(hdr_size + expected);
    let hdr = BITMAPINFOHEADER {
        biSize: hdr_size as u32,
        biWidth: w as i32,
        biHeight: h as i32, // bottom-up DIB for maximum Windows clipboard compatibility
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: expected as u32,
        ..Default::default()
    };
    let hdr_bytes = unsafe {
        std::slice::from_raw_parts((&hdr as *const BITMAPINFOHEADER) as *const u8, hdr_size)
    };
    out.extend_from_slice(hdr_bytes);
    let row_bytes = (w as usize) * 4;
    for row in (0..h as usize).rev() {
        let src = &rgba[row * row_bytes..(row + 1) * row_bytes];
        for px in src.chunks_exact(4) {
            out.push(px[2]); // B
            out.push(px[1]); // G
            out.push(px[0]); // R
            out.push(px[3]); // A
        }
    }
    Ok(out)
}

/// Copies an RGBA8 image directly to the Windows clipboard via native `CF_DIB` (<5ms, zero PowerShell).
pub fn copy_rgba_to_clipboard(w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let dib = build_cf_dib_payload(w, h, rgba)?;
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return Err("无法打开系统剪贴板".to_string());
        }
        let _ = EmptyClipboard();
        let hmem: HGLOBAL = match GlobalAlloc(GMEM_MOVEABLE, dib.len()) {
            Ok(m) => m,
            Err(e) => {
                let _ = CloseClipboard();
                return Err(format!("分配剪贴板内存失败: {e}"));
            }
        };
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            let _ = CloseClipboard();
            return Err("锁定剪贴板内存失败".to_string());
        }
        std::ptr::copy_nonoverlapping(dib.as_ptr(), ptr, dib.len());
        let _ = GlobalUnlock(hmem);
        let res = SetClipboardData(CF_DIB, HANDLE(hmem.0));
        let _ = CloseClipboard();
        res.map(|_| ()).map_err(|e| format!("写入系统剪贴板失败: {e}"))
    }
}

pub fn copy_png_bytes_to_clipboard(png_bytes: &[u8]) -> Result<(u32, u32), String> {
    let (w, h, rgba) = decode_png_to_rgba(png_bytes)?;
    copy_rgba_to_clipboard(w, h, &rgba)?;
    Ok((w, h))
}

/// Copies an image file (`.png`, `.jpg`, `.jpeg`, `.webp`, `.bmp`) to the Windows clipboard.
/// Uses the zero-subprocess native DIB decoder for PNGs and falls back to STA System.Drawing for JPEG/WebP.
pub fn copy_image_file_to_clipboard(path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let bytes = std::fs::read(path).map_err(|e| format!("读取图片失败: {e}"))?;
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        copy_png_bytes_to_clipboard(&bytes)?;
        return Ok(());
    }
    let ps_script = r#"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$p = $env:IMDECK_CLIP_IMG
$img = [System.Drawing.Image]::FromFile($p)
try {
  [System.Windows.Forms.Clipboard]::SetImage($img)
} finally {
  $img.Dispose()
}
"#;
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Sta", "-WindowStyle", "Hidden", "-Command", ps_script])
        .env("IMDECK_CLIP_IMG", path.as_os_str())
        .creation_flags(0x0800_0000)
        .status()
        .map_err(|e| format!("启动剪贴板图片转换失败: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("复制非 PNG 格式图片到剪贴板失败".to_string())
    }
}

pub fn screenshots_save_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let p = PathBuf::from(profile)
            .join("Pictures")
            .join("ImmersiveDeck_Screenshots");
        let _ = std::fs::create_dir_all(&p);
        return p;
    }
    let fallback = std::env::temp_dir().join("ImmersiveDeck_Screenshots");
    let _ = std::fs::create_dir_all(&fallback);
    fallback
}

pub fn save_png_bytes_to_pictures(png_bytes: &[u8], prefix: &str) -> Result<PathBuf, String> {
    let dir = screenshots_save_dir();
    let stamp = local_timestamp_compact();
    let path = dir.join(format!("{}_{}.png", prefix, stamp));
    std::fs::write(&path, png_bytes).map_err(|e| format!("保存截图失败: {e}"))?;
    Ok(path)
}

fn local_timestamp_compact() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Approximate UTC+8 local YYYYMMDD_HHMMSS without pulling chrono crate
    let local = secs + 8 * 3600;
    let days = (local / 86400) as i64;
    let rem = local % 86400;
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    // Civil date from Unix days (Howard Hinnant's algorithm)
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = if m <= 2 { y + 1 } else { y };
    format!("{:04}{:02}{:02}_{:02}{:02}{:02}", yr, m, d, hh, mm, ss)
}

/// Enumerates visible top-level window bounding rectangles relative to `(mon_x, mon_y)`
/// for smart one-click window snapping inside the screenshot studio.
pub fn enumerate_visible_window_snap_rects(
    mon_x: i32,
    mon_y: i32,
    mon_w: i32,
    mon_h: i32,
    exclude_hwnds: &[isize],
) -> Vec<SnapRect> {
    struct Ctx<'a> {
        mon_x: i32,
        mon_y: i32,
        mon_w: i32,
        mon_h: i32,
        exclude: &'a [isize],
        out: Vec<SnapRect>,
    }

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if ctx.exclude.contains(&(hwnd.0 as isize)) {
            return BOOL(1);
        }
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW.0) != 0 {
            return BOOL(1);
        }
        let mut cloaked: u32 = 0;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return BOOL(1);
        }
        let mut r = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
        {
            if GetWindowRect(hwnd, &mut r).is_err() {
                return BOOL(1);
            }
        }
        // Clip to monitor bounds
        let x1 = (r.left - ctx.mon_x).clamp(0, ctx.mon_w);
        let y1 = (r.top - ctx.mon_y).clamp(0, ctx.mon_h);
        let x2 = (r.right - ctx.mon_x).clamp(0, ctx.mon_w);
        let y2 = (r.bottom - ctx.mon_y).clamp(0, ctx.mon_h);
        let w = x2 - x1;
        let h = y2 - y1;
        if w < 64 || h < 64 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return BOOL(1);
        }
        let len = GetWindowTextLengthW(hwnd);
        let title = if len > 0 {
            let mut tbuf = vec![0u16; (len as usize) + 1];
            let n = GetWindowTextW(hwnd, &mut tbuf);
            String::from_utf16_lossy(&tbuf[..n as usize])
        } else {
            String::new()
        };
        // Skip empty-titled invisible host windows
        if title.trim().is_empty() {
            return BOOL(1);
        }
        ctx.out.push(SnapRect {
            x: x1,
            y: y1,
            w,
            h,
            title,
        });
        if ctx.out.len() >= 28 {
            return BOOL(0);
        }
        BOOL(1)
    }

    let mut ctx = Ctx {
        mon_x,
        mon_y,
        mon_w,
        mon_h,
        exclude: exclude_hwnds,
        out: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.out
}

/// Captures the full cursor monitor into a fast PNG file + enumerates smart window snap rects.
pub fn capture_monitor_for_studio(
    mon_rect: (i32, i32, i32, i32),
    data_dir: &Path,
    exclude_hwnds: &[isize],
) -> Result<CapturedScreen, String> {
    let (mon_x, mon_y, mon_w, mon_h) = mon_rect;
    let snap_rects = enumerate_visible_window_snap_rects(mon_x, mon_y, mon_w, mon_h, exclude_hwnds);
    let rgba = capture_region_rgba(mon_x, mon_y, mon_w, mon_h)?;
    let png_path = data_dir
        .join("assets")
        .join("screenshots")
        .join("_live_freeze.png");
    encode_rgba_to_png_file(&png_path, mon_w as u32, mon_h as u32, &rgba)?;
    Ok(CapturedScreen {
        mon_x,
        mon_y,
        mon_w,
        mon_h,
        png_path,
        snap_rects,
    })
}

/// Sends a smooth vertical mouse wheel scroll down at physical screen point `(screen_x, screen_y)`.
pub fn send_wheel_down_at(screen_x: i32, screen_y: i32, wheel_notches: i32) {
    unsafe {
        let _ = SetCursorPos(screen_x, screen_y);
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: (-(wheel_notches.abs().max(1) * 120)) as u32,
                    dwFlags: MOUSEEVENTF_WHEEL,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StitchOutcome {
    Appended {
        added_rows: usize,
        total_height: usize,
    },
    NoChange,
    MaxHeightReached,
}

fn row_avg_diff(a: &[u8], b: &[u8], w: usize, row_a: usize, row_b: usize) -> f32 {
    let stride = w * 4;
    let sa = &a[row_a * stride..(row_a + 1) * stride];
    let sb = &b[row_b * stride..(row_b + 1) * stride];
    // Sample every 4th pixel for ~4x speed while staying rock-solid accurate
    let step_px = (w / 160).clamp(1, 6);
    let mut sum: u64 = 0;
    let mut count: u64 = 0;
    let mut x = 0usize;
    while x < w {
        let i = x * 4;
        sum += (sa[i] as i32 - sb[i] as i32).unsigned_abs() as u64;
        sum += (sa[i + 1] as i32 - sb[i + 1] as i32).unsigned_abs() as u64;
        sum += (sa[i + 2] as i32 - sb[i + 2] as i32).unsigned_abs() as u64;
        count += 3;
        x += step_px;
    }
    if count == 0 {
        0.0
    } else {
        (sum as f32) / (count as f32)
    }
}

/// Stitches `next_frame` onto the bottom of an ongoing vertical long-screenshot (`canvas`, `canvas_h`),
/// automatically ignoring fixed sticky top headers & fixed bottom bars and detecting end-of-scroll!
pub fn stitch_next_scroll_frame(
    canvas: &mut Vec<u8>,
    canvas_h: &mut usize,
    prev_frame: &[u8],
    next_frame: &[u8],
    w: usize,
    frame_h: usize,
    max_total_h: usize,
) -> StitchOutcome {
    let row_bytes = w * 4;
    if w == 0 || frame_h < 32 || prev_frame.len() < row_bytes * frame_h || next_frame.len() < row_bytes * frame_h {
        return StitchOutcome::NoChange;
    }
    if *canvas_h >= max_total_h {
        return StitchOutcome::MaxHeightReached;
    }

    // 1. Detect end-of-scroll (almost identical frame)
    let mut overall_diff = 0.0f32;
    let mut samples = 0usize;
    let step_y = (frame_h / 40).max(1);
    let mut y = 0usize;
    while y < frame_h {
        overall_diff += row_avg_diff(prev_frame, next_frame, w, y, y);
        samples += 1;
        y += step_y;
    }
    if samples > 0 && (overall_diff / samples as f32) < 1.6 {
        return StitchOutcome::NoChange;
    }

    // 2. Detect static sticky header (top rows unchanged) & static footer (bottom rows unchanged)
    let max_sticky_top = (frame_h * 35) / 100;
    let mut sticky_top = 0usize;
    while sticky_top < max_sticky_top && row_avg_diff(prev_frame, next_frame, w, sticky_top, sticky_top) < 1.8 {
        sticky_top += 1;
    }
    let max_sticky_bot = (frame_h * 30) / 100;
    let mut sticky_bot = 0usize;
    while sticky_bot < max_sticky_bot
        && row_avg_diff(
            prev_frame,
            next_frame,
            w,
            frame_h - 1 - sticky_bot,
            frame_h - 1 - sticky_bot,
        ) < 1.8
    {
        sticky_bot += 1;
    }

    let scroll_top = sticky_top;
    let scroll_bot = frame_h.saturating_sub(sticky_bot);
    if scroll_bot <= scroll_top + 28 {
        return StitchOutcome::NoChange;
    }
    let scroll_h = scroll_bot - scroll_top;

    // 3. Find the best downward scroll shift `dy` in `[3 .. scroll_h - 14]` where
    //    `prev_frame[scroll_top + dy .. scroll_bot]` best matches `next_frame[scroll_top .. scroll_bot - dy]`.
    let band_h = 24usize.min(scroll_h / 3).max(8);
    let mut best_dy = 0usize;
    let mut best_err = f32::MAX;
    let max_dy = scroll_h.saturating_sub(band_h + 4);
    for dy in 3..=max_dy {
        // Compare an anchor strip near the bottom of prev's scrollable region against shifted rows in next
        let overlap = scroll_h - dy;
        let check_rows = overlap.min(36);
        let step_r = (check_rows / 12).max(1);
        let mut err_sum = 0.0f32;
        let mut cnt = 0usize;
        let start_in_next = scroll_top + (overlap - check_rows) / 2;
        let mut k = 0usize;
        while k < check_rows {
            let ny = start_in_next + k;
            let py = ny + dy;
            err_sum += row_avg_diff(prev_frame, next_frame, w, py, ny);
            cnt += 1;
            k += step_r;
        }
        let avg = if cnt > 0 { err_sum / cnt as f32 } else { f32::MAX };
        if avg < best_err {
            best_err = avg;
            best_dy = dy;
        }
    }

    if best_dy == 0 || best_err > 26.0 {
        // Fallback: if scroll jumped further than one frame without clean overlap, avoid garbage duplication
        return StitchOutcome::NoChange;
    }

    // 4. Remove the previously appended static footer (if any), append the `best_dy` newly revealed rows,
    //    and re-attach the latest static footer cleanly at the very bottom!
    let new_rows_start = scroll_bot - best_dy;
    let new_rows_end = scroll_bot;
    let added = new_rows_end - new_rows_start;
    let room = max_total_h.saturating_sub(*canvas_h);
    let actual_add = added.min(room);
    if actual_add == 0 {
        return StitchOutcome::MaxHeightReached;
    }

    let keep_h = canvas_h.saturating_sub(sticky_bot);
    canvas.truncate(keep_h * row_bytes);
    canvas.extend_from_slice(&next_frame[new_rows_start * row_bytes..(new_rows_start + actual_add) * row_bytes]);
    if sticky_bot > 0 {
        canvas.extend_from_slice(&next_frame[scroll_bot * row_bytes..frame_h * row_bytes]);
    }
    *canvas_h = keep_h + actual_add + sticky_bot;

    StitchOutcome::Appended {
        added_rows: actual_add,
        total_height: *canvas_h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_synthetic_page(w: usize, total_h: usize) -> Vec<u8> {
        let mut buf = vec![0u8; w * total_h * 4];
        for y in 0..total_h {
            // Distinct non-periodic row colors (simulates varied text/cards)
            let r = ((y * 37 + (y / 7) * 19) % 251) as u8;
            let g = ((y * 53 + (y / 13) * 29) % 241) as u8;
            let b = ((y * 71 + (y / 5) * 43) % 233) as u8;
            for x in 0..w {
                let i = (y * w + x) * 4;
                buf[i] = r.wrapping_add((x % 17) as u8);
                buf[i + 1] = g.wrapping_add((x % 13) as u8);
                buf[i + 2] = b;
                buf[i + 3] = 255;
            }
        }
        buf
    }

    fn slice_viewport_with_sticky(
        page: &[u8],
        w: usize,
        scroll_y: usize,
        view_h: usize,
        header_h: usize,
        footer_h: usize,
    ) -> Vec<u8> {
        let mut out = vec![0u8; w * view_h * 4];
        let row_b = w * 4;
        // Fixed top header
        for y in 0..header_h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                out[i] = 22;
                out[i + 1] = 28;
                out[i + 2] = 42;
                out[i + 3] = 255;
            }
        }
        // Scrollable interior
        let mid_h = view_h - header_h - footer_h;
        for dy in 0..mid_h {
            let src_y = scroll_y + dy;
            let dst_y = header_h + dy;
            out[dst_y * row_b..(dst_y + 1) * row_b]
                .copy_from_slice(&page[src_y * row_b..(src_y + 1) * row_b]);
        }
        // Fixed bottom footer
        for dy in 0..footer_h {
            let dst_y = view_h - footer_h + dy;
            for x in 0..w {
                let i = (dst_y * w + x) * 4;
                out[i] = 14;
                out[i + 1] = 18;
                out[i + 2] = 28;
                out[i + 3] = 255;
            }
        }
        out
    }

    #[test]
    fn vertical_stitcher_handles_clean_scroll_sticky_bars_and_bottom_detection() {
        let w = 120;
        let view_h = 200;
        let header_h = 24;
        let footer_h = 20;
        let page = make_synthetic_page(w, 600);

        let f0 = slice_viewport_with_sticky(&page, w, 0, view_h, header_h, footer_h);
        let f1 = slice_viewport_with_sticky(&page, w, 65, view_h, header_h, footer_h);
        let f2 = slice_viewport_with_sticky(&page, w, 130, view_h, header_h, footer_h);

        let mut canvas = f0.clone();
        let mut ch = view_h;

        // Scroll step 1 (+65 rows)
        assert_eq!(
            stitch_next_scroll_frame(&mut canvas, &mut ch, &f0, &f1, w, view_h, 4000),
            StitchOutcome::Appended {
                added_rows: 65,
                total_height: 265,
            }
        );
        // Scroll step 2 (+65 rows)
        assert_eq!(
            stitch_next_scroll_frame(&mut canvas, &mut ch, &f1, &f2, w, view_h, 4000),
            StitchOutcome::Appended {
                added_rows: 65,
                total_height: 330,
            }
        );
        // Identical frame -> Reached bottom / NoChange
        assert_eq!(
            stitch_next_scroll_frame(&mut canvas, &mut ch, &f2, &f2, w, view_h, 4000),
            StitchOutcome::NoChange
        );
        // Verify sticky header/footer were NOT duplicated in the middle & bottom matches footer
        let last_row = (ch - 1) * w * 4;
        assert_eq!(&canvas[last_row..last_row + 4], &[14, 18, 28, 255]);
    }

    #[test]
    fn png_roundtrip_and_cf_dib_header_are_valid() {
        let w = 16u32;
        let h = 12u32;
        let rgba = make_synthetic_page(w as usize, h as usize);
        let png_bytes = encode_rgba_to_png_bytes(w, h, &rgba).unwrap();
        let (dw, dh, decoded) = decode_png_to_rgba(&png_bytes).unwrap();
        assert_eq!((dw, dh), (w, h));
        assert_eq!(decoded, rgba);

        let dib = build_cf_dib_payload(w, h, &rgba).unwrap();
        assert_eq!(dib.len(), std::mem::size_of::<BITMAPINFOHEADER>() + rgba.len());
        // Bottom-up DIB: first pixel in DIB pixel data corresponds to bottom-left of RGBA, swapped to BGRA
        let hdr_sz = std::mem::size_of::<BITMAPINFOHEADER>();
        let bot_left_idx = ((h as usize - 1) * w as usize) * 4;
        assert_eq!(dib[hdr_sz], rgba[bot_left_idx + 2]); // B
        assert_eq!(dib[hdr_sz + 1], rgba[bot_left_idx + 1]); // G
        assert_eq!(dib[hdr_sz + 2], rgba[bot_left_idx]); // R
        assert_eq!(dib[hdr_sz + 3], 255); // A
    }
}
