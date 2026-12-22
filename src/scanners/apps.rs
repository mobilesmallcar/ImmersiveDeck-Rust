use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::BufWriter;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredApp {
    pub title: String,
    pub target_path: String,
    pub icon_path: Option<String>,
}

fn to_wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

fn save_hbitmap_to_png(hbm: HBITMAP, out_png: &Path) -> bool {
    unsafe {
        let mut bm = BITMAP::default();
        if GetObjectW(hbm, std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) == 0 {
            return false;
        }
        let w = bm.bmWidth.unsigned_abs();
        let h = bm.bmHeight.unsigned_abs();
        if w == 0 || h == 0 || w > 1024 || h > 1024 {
            return false;
        }
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            return false;
        }
        let lines = GetDIBits(
            hdc,
            hbm,
            0,
            h,
            Some(bgra.as_mut_ptr() as *mut _),
            &mut bi,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(hdc);
        if lines == 0 {
            return false;
        }

        // Convert BGRA -> RGBA and verify non-zero alpha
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

        if let Some(parent) = out_png.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let Ok(file) = File::create(out_png) else { return false };
        let mut encoder = png::Encoder::new(BufWriter::new(file), w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let Ok(mut writer) = encoder.write_header() else { return false };
        writer.write_image_data(&bgra).is_ok()
    }
}

pub fn extract_file_icon_png(target_path: &Path, out_png: &Path) -> Option<PathBuf> {
    if out_png.is_file() {
        return Some(out_png.to_path_buf());
    }
    if !target_path.exists() {
        return None;
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let wide = to_wide(target_path);
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
        let hbm = factory
            .GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_ICONONLY | SIIGBF_RESIZETOFIT)
            .ok()?;
        let ok = save_hbitmap_to_png(hbm, out_png);
        let _ = DeleteObject(hbm);
        if ok {
            Some(out_png.to_path_buf())
        } else {
            None
        }
    }
}

fn should_skip_shortcut(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("uninstall")
        || lower.contains("卸载")
        || lower.contains("官网")
        || lower.contains("help")
        || lower.contains("readme")
        || lower.contains("website")
        || lower.contains("documentation")
        || lower.contains("命令行")
        || lower.contains("developer command")
}

fn walk_lnk_dir(
    dir: &Path,
    depth: u8,
    icon_cache_dir: &Path,
    seen: &mut HashSet<String>,
    out: &mut Vec<DiscoveredApp>,
) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_lnk_dir(&path, depth + 1, icon_cache_dir, seen, out);
        } else if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("lnk")).unwrap_or(false) {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
            let title = stem.trim().to_string();
            if title.is_empty() || should_skip_shortcut(&title) {
                continue;
            }
            if !seen.insert(title.to_ascii_lowercase()) {
                continue;
            }
            let safe_name: String = title
                .chars()
                .map(|c| if c.is_alphanumeric() { c } else { '_' })
                .collect();
            let icon_out = icon_cache_dir.join(format!("app_{}.png", safe_name));
            let icon_path = extract_file_icon_png(&path, &icon_out).map(|p| p.to_string_lossy().to_string());
            out.push(DiscoveredApp {
                title,
                target_path: path.to_string_lossy().to_string(),
                icon_path,
            });
        }
    }
}

pub fn scan_installed_apps(icon_cache_dir: &Path) -> Vec<DiscoveredApp> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut dirs = Vec::new();

    if let Ok(profile) = std::env::var("USERPROFILE") {
        dirs.push(PathBuf::from(&profile).join("Desktop"));
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        dirs.push(PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    dirs.push(PathBuf::from(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs"));
    dirs.push(PathBuf::from(r"C:\Users\Public\Desktop"));

    for d in dirs {
        if d.exists() {
            walk_lnk_dir(&d, 0, icon_cache_dir, &mut seen, &mut out);
        }
    }
    out.sort_by(|a, b| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()));
    out
}
