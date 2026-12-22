use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, UNIX_EPOCH};
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{
    SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE,
    SHFILEOPSTRUCTW,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveInfo {
    pub letter: String,
    pub path: String,
    pub label: String,
    pub total_gb: f64,
    pub free_gb: f64,
    pub used_pct: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickPin {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub modified_ts: u64,
    pub ext: String,
    /// "dir" | "image" | "video" | "audio" | "text" | "pdf" | "archive" | "exe" | "other"
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilePreviewResult {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub size_bytes: u64,
    pub text_content: Option<String>,
    pub truncated: bool,
    pub stream_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskRadarEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub pct: f32,
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn classify_extension(ext_lower: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "dir";
    }
    match ext_lower {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "ico" | "avif" => "image",
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "flv" | "wmv" | "m4v" => "video",
        "mp3" | "flac" | "wav" | "ogg" | "m4a" | "aac" | "wma" => "audio",
        "pdf" => "pdf",
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "iso" => "archive",
        "exe" | "msi" | "bat" | "cmd" | "lnk" => "exe",
        "txt" | "md" | "markdown" | "json" | "toml" | "yaml" | "yml" | "xml" | "html" | "htm"
        | "css" | "js" | "mjs" | "ts" | "tsx" | "jsx" | "rs" | "py" | "go" | "c" | "cpp"
        | "h" | "hpp" | "java" | "cs" | "sh" | "ps1" | "ini" | "cfg" | "conf" | "log" | "csv"
        | "sql" | "env" => "text",
        _ => "other",
    }
}

fn probe_single_drive(ch: char, root: String) -> Option<DriveInfo> {
    let root_w = wide_z(&root);
    let mut avail = 0u64;
    let mut total = 0u64;
    let mut free = 0u64;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(root_w.as_ptr()),
            Some(&mut avail),
            Some(&mut total),
            Some(&mut free),
        )
        .is_ok()
    };
    if !ok || total == 0 {
        return None;
    }
    let mut vol_buf = [0u16; 128];
    let label = unsafe {
        if GetVolumeInformationW(
            PCWSTR(root_w.as_ptr()),
            Some(&mut vol_buf),
            None,
            None,
            None,
            None,
        )
        .is_ok()
        {
            let end = vol_buf.iter().position(|&c| c == 0).unwrap_or(vol_buf.len());
            String::from_utf16_lossy(&vol_buf[..end]).trim().to_string()
        } else {
            String::new()
        }
    };
    let total_gb = (total as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;
    let free_gb = (free as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;
    let used_pct = (((total.saturating_sub(free)) as f64 / total as f64) * 100.0) as f32;
    Some(DriveInfo {
        letter: format!("{}:", ch),
        path: root,
        label: if label.is_empty() {
            format!("本地磁盘 ({}:)", ch)
        } else {
            format!("{} ({}:)", label, ch)
        },
        total_gb,
        free_gb,
        used_pct: (used_pct * 10.0).round() / 10.0,
    })
}

pub fn list_drives() -> Vec<DriveInfo> {
    const DRIVE_UNKNOWN_U32: u32 = 0;
    const DRIVE_NO_ROOT_DIR_U32: u32 = 1;
    const DRIVE_REMOTE_U32: u32 = 4;

    let mut out = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if (mask & (1 << i)) == 0 {
            continue;
        }
        let ch = (b'A' + i as u8) as char;
        let root = format!("{}:\\", ch);
        let root_w = wide_z(&root);
        let dtype = unsafe { GetDriveTypeW(PCWSTR(root_w.as_ptr())) };
        if dtype == DRIVE_UNKNOWN_U32 || dtype == DRIVE_NO_ROOT_DIR_U32 {
            continue;
        }
        let info = if dtype == DRIVE_REMOTE_U32 {
            // Protect against disconnected SMB/NAS mapped drives stalling File Hub for 10+ seconds
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(probe_single_drive(ch, root));
            });
            rx.recv_timeout(Duration::from_millis(180)).ok().flatten()
        } else {
            probe_single_drive(ch, root)
        };
        if let Some(d) = info {
            out.push(d);
        }
    }
    out
}

pub fn list_quick_pins() -> Vec<QuickPin> {
    let mut pins = Vec::new();
    if let Ok(home) = std::env::var("USERPROFILE") {
        let base = PathBuf::from(&home);
        let candidates = [
            ("desktop", "桌面", "🖥", base.join("Desktop")),
            ("downloads", "下载", "⬇", base.join("Downloads")),
            ("documents", "文档", "📄", base.join("Documents")),
            ("pictures", "图片", "🖼", base.join("Pictures")),
            ("videos", "视频", "🎬", base.join("Videos")),
            ("share", "手机快传", "📱", base.join("Downloads").join("ImmersiveDeck_Share")),
            ("home", "用户目录", "🏠", base),
        ];
        for (id, name, icon, path) in candidates {
            if path.is_dir() || id == "share" {
                pins.push(QuickPin {
                    id: id.into(),
                    name: name.into(),
                    icon: icon.into(),
                    path: path.to_string_lossy().to_string(),
                });
            }
        }
    }
    pins
}

fn meta_modified_ts(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn list_directory(dir_path: &str) -> Result<(String, Vec<FileEntry>), String> {
    let trimmed = dir_path.trim();
    let target = if trimmed.is_empty() {
        std::env::var("USERPROFILE")
            .map(|h| PathBuf::from(h).join("Downloads"))
            .unwrap_or_else(|_| PathBuf::from(r"C:\"))
    } else {
        PathBuf::from(trimmed)
    };
    if !target.is_dir() {
        return Err(format!("目录不存在或无法访问：{}", target.display()));
    }
    let rd = fs::read_dir(&target).map_err(|e| format!("无法读取目录：{}", e))?;
    let mut entries = Vec::new();
    for item in rd.flatten() {
        let path = item.path();
        let name = item.file_name().to_string_lossy().to_string();
        if name.eq_ignore_ascii_case("desktop.ini")
            || name.eq_ignore_ascii_case("$recycle.bin")
            || name.eq_ignore_ascii_case("system volume information")
        {
            continue;
        }
        let meta = match item.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let is_dir = meta.is_dir();
        let ext = if is_dir {
            String::new()
        } else {
            path.extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
        };
        let kind = classify_extension(&ext, is_dir).to_string();
        entries.push(FileEntry {
            name,
            path: path.to_string_lossy().to_string(),
            is_dir,
            size_bytes: if is_dir { 0 } else { meta.len() },
            modified_ts: meta_modified_ts(&meta),
            ext,
            kind,
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    Ok((target.to_string_lossy().to_string(), entries))
}

pub fn read_file_preview(path_str: &str, stream_url: Option<String>) -> Result<FilePreviewResult, String> {
    let p = Path::new(path_str);
    if !p.is_file() {
        return Err("文件不存在或不是普通文件".into());
    }
    let meta = fs::metadata(p).map_err(|e| format!("读取文件信息失败：{}", e))?;
    let name = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let kind = classify_extension(&ext, false).to_string();
    let size_bytes = meta.len();

    let (text_content, truncated) = if kind == "text" {
        let max_len = 64 * 1024usize;
        let mut f = fs::File::open(p).map_err(|e| format!("打开文件失败：{}", e))?;
        use std::io::Read;
        let mut buf = vec![0u8; max_len.min(size_bytes as usize)];
        let n = f.read(&mut buf).unwrap_or(0);
        buf.truncate(n);
        (
            Some(String::from_utf8_lossy(&buf).to_string()),
            size_bytes as usize > max_len,
        )
    } else {
        (None, false)
    };

    Ok(FilePreviewResult {
        path: p.to_string_lossy().to_string(),
        name,
        kind,
        size_bytes,
        text_content,
        truncated,
        stream_url,
    })
}

fn should_skip_search_dir(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    matches!(
        low.as_str(),
        "node_modules"
            | ".git"
            | "target"
            | "$recycle.bin"
            | "system volume information"
            | "windows"
            | "winsxs"
            | "__pycache__"
            | ".venv"
            | "venv"
            | "cache"
            | "code cache"
            | "gpucache"
    )
}

/// Fast local file search with bounded traversal so Spotlight & File Hub respond in milliseconds.
pub fn search_files_fast(query: &str, root_opt: Option<&str>, limit: usize) -> Vec<FileEntry> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let max_hits = limit.clamp(1, 120);
    let mut queue: VecDeque<(PathBuf, usize)> = VecDeque::new();
    if let Some(root) = root_opt.filter(|s| !s.trim().is_empty()) {
        let p = PathBuf::from(root.trim());
        if p.is_dir() {
            queue.push_back((p, 0));
        }
    } else if let Ok(home) = std::env::var("USERPROFILE") {
        let base = PathBuf::from(home);
        for sub in ["Desktop", "Downloads", "Documents", "Pictures", "Videos"] {
            let p = base.join(sub);
            if p.is_dir() {
                queue.push_back((p, 0));
            }
        }
    }

    let started = Instant::now();
    let max_dur = Duration::from_millis(650);
    let max_visited = 24_000usize;
    let mut visited = 0usize;
    let mut hits = Vec::new();

    while let Some((dir, depth)) = queue.pop_front() {
        if hits.len() >= max_hits || visited >= max_visited || started.elapsed() >= max_dur {
            break;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for item in rd.flatten() {
            visited += 1;
            if visited >= max_visited || started.elapsed() >= max_dur {
                break;
            }
            let name = item.file_name().to_string_lossy().to_string();
            let path = item.path();
            let Ok(ft) = item.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let is_dir = ft.is_dir();
            if is_dir && should_skip_search_dir(&name) {
                continue;
            }
            if name.to_ascii_lowercase().contains(&q) {
                let meta = item.metadata().ok();
                let ext = if is_dir {
                    String::new()
                } else {
                    path.extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase()
                };
                hits.push(FileEntry {
                    name: name.clone(),
                    path: path.to_string_lossy().to_string(),
                    is_dir,
                    size_bytes: if is_dir { 0 } else { meta.as_ref().map(|m| m.len()).unwrap_or(0) },
                    modified_ts: meta.as_ref().map(meta_modified_ts).unwrap_or(0),
                    kind: classify_extension(&ext, is_dir).to_string(),
                    ext,
                });
                if hits.len() >= max_hits {
                    break;
                }
            }
            if is_dir && depth < 5 {
                queue.push_back((path, depth + 1));
            }
        }
    }

    hits.sort_by(|a, b| {
        b.modified_ts
            .cmp(&a.modified_ts)
            .then_with(|| a.name.len().cmp(&b.name.len()))
    });
    hits
}

fn dir_size_budgeted(dir: &Path, deadline: Instant, budget_nodes: &mut usize) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        if Instant::now() >= deadline || *budget_nodes == 0 {
            break;
        }
        let Ok(rd) = fs::read_dir(&cur) else { continue };
        for item in rd.flatten() {
            if *budget_nodes == 0 {
                break;
            }
            *budget_nodes -= 1;
            let Ok(ft) = item.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(item.path());
            } else if let Ok(m) = item.metadata() {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}

/// Scans top direct children of `dir_path` with fair per-directory time & node quotas (no starvation!).
pub fn scan_disk_radar(dir_path: &str) -> Result<Vec<DiskRadarEntry>, String> {
    let root = Path::new(dir_path.trim());
    if !root.is_dir() {
        return Err("无效的扫描目录".into());
    }
    let rd = fs::read_dir(root).map_err(|e| format!("无法扫描目录：{}", e))?;
    let mut children: Vec<(String, PathBuf, bool, u64)> = Vec::new();
    for item in rd.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        if name.eq_ignore_ascii_case("$recycle.bin")
            || name.eq_ignore_ascii_case("system volume information")
        {
            continue;
        }
        let Ok(ft) = item.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let is_dir = ft.is_dir();
        let file_len = if is_dir {
            0
        } else {
            item.metadata().map(|m| m.len()).unwrap_or(0)
        };
        children.push((name, item.path(), is_dir, file_len));
    }

    let dir_count = children.iter().filter(|c| c.2).count().max(1);
    let per_dir_ms = (1800 / dir_count as u64).clamp(45, 450);
    let per_dir_nodes = (96_000 / dir_count).clamp(4_000, 18_000);

    let mut raw_items: Vec<(String, String, bool, u64)> = Vec::with_capacity(children.len());
    let mut total_bytes = 0u64;

    for (name, path, is_dir, file_len) in children {
        let sz = if is_dir {
            let mut budget = per_dir_nodes;
            let slice_deadline = Instant::now() + Duration::from_millis(per_dir_ms);
            dir_size_budgeted(&path, slice_deadline, &mut budget)
        } else {
            file_len
        };
        total_bytes = total_bytes.saturating_add(sz);
        raw_items.push((name, path.to_string_lossy().to_string(), is_dir, sz));
    }

    raw_items.sort_by(|a, b| b.3.cmp(&a.3));
    let denom = total_bytes.max(1) as f64;
    Ok(raw_items
        .into_iter()
        .take(24)
        .map(|(name, path, is_dir, size_bytes)| DiskRadarEntry {
            name,
            path,
            is_dir,
            size_bytes,
            pct: (((size_bytes as f64 / denom) * 1000.0).round() / 10.0) as f32,
        })
        .collect())
}

pub fn validate_safe_child_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('\\')
        || trimmed.contains('/')
        || trimmed.contains(':')
        || trimmed.contains('*')
        || trimmed.contains('?')
        || trimmed.contains('"')
        || trimmed.contains('<')
        || trimmed.contains('>')
        || trimmed.contains('|')
    {
        return Err("名称包含非法路径字符".into());
    }
    Ok(trimmed.to_string())
}

pub fn create_directory(parent_dir: &str, name: &str) -> Result<String, String> {
    let safe_name = validate_safe_child_name(name)?;
    let target = Path::new(parent_dir).join(&safe_name);
    fs::create_dir(&target).map_err(|e| format!("创建文件夹失败：{}", e))?;
    Ok(target.to_string_lossy().to_string())
}

pub fn rename_entry(path_str: &str, new_name: &str) -> Result<String, String> {
    let safe_name = validate_safe_child_name(new_name)?;
    let src = Path::new(path_str);
    let parent = src.parent().ok_or_else(|| "无法重命名根目录".to_string())?;
    let dst = parent.join(&safe_name);
    fs::rename(src, &dst).map_err(|e| format!("重命名失败：{}", e))?;
    Ok(dst.to_string_lossy().to_string())
}

/// Safely moves a file or folder into the Windows Recycle Bin (STA COM initialized, fully reversible).
pub fn delete_to_recycle_bin(path_str: &str) -> Result<(), String> {
    let mut normalized = path_str.trim().replace('/', "\\");
    while normalized.len() > 3 && normalized.ends_with('\\') {
        normalized.pop();
    }
    let p = Path::new(&normalized);
    if !p.exists() {
        return Err("文件或文件夹不存在".into());
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let mut wide: Vec<u16> = normalized.encode_utf16().collect();
    wide.push(0);
    wide.push(0); // SHFileOperationW requires double-null terminated list
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        ..Default::default()
    };
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 || op.fAnyOperationsAborted.as_bool() {
        return Err(format!("移入回收站失败 (code {})", code));
    }
    Ok(())
}

pub fn reveal_in_explorer(path_str: &str) -> Result<(), String> {
    let p = Path::new(path_str.trim());
    if p.is_file() {
        Command::new("explorer.exe")
            .arg(format!("/select,{}", path_str.trim()))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("打开资源管理器失败：{}", e))?;
    } else {
        Command::new("explorer.exe")
            .arg(path_str.trim())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("打开资源管理器失败：{}", e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_extensions_and_validates_safe_names() {
        assert_eq!(classify_extension("png", false), "image");
        assert_eq!(classify_extension("mp4", false), "video");
        assert_eq!(classify_extension("rs", false), "text");
        assert_eq!(classify_extension("pdf", false), "pdf");
        assert_eq!(classify_extension("anything", true), "dir");

        assert!(validate_safe_child_name("我的截图").is_ok());
        assert!(validate_safe_child_name("../evil").is_err());
        assert!(validate_safe_child_name("a/b").is_err());
        assert!(validate_safe_child_name("a:b").is_err());
    }

    #[test]
    fn directory_listing_search_and_preview_work_in_temp_dir() {
        let tmp = std::env::temp_dir().join(format!("imdeck_fh_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("AlphaDir")).unwrap();
        fs::write(tmp.join("notes.md"), "# Hello VisionOS").unwrap();

        let (_, items) = list_directory(&tmp.to_string_lossy()).unwrap();
        assert_eq!(items.len(), 2);
        assert!(items[0].is_dir);
        assert_eq!(items[0].name, "AlphaDir");
        assert_eq!(items[1].kind, "text");

        let hits = search_files_fast("notes", Some(&tmp.to_string_lossy()), 10);
        assert_eq!(hits.len(), 1);

        let prev = read_file_preview(&tmp.join("notes.md").to_string_lossy(), None).unwrap();
        assert_eq!(prev.text_content.as_deref(), Some("# Hello VisionOS"));
        assert!(!prev.truncated);

        let _ = fs::remove_dir_all(&tmp);
    }
}
