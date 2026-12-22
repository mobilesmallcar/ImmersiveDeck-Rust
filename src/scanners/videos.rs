use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalVideoEntry {
    pub path: String,
    pub title: String,
    pub folder: String,
    pub size_bytes: u64,
    pub modified_ts: u64,
    pub thumb_path: Option<String>,
    pub supported_in_html5: bool,
}

fn find_sibling_thumb(video_path: &Path) -> Option<String> {
    let stem = video_path.file_stem()?.to_str()?;
    let parent = video_path.parent()?;
    for ext in ["jpeg", "jpg", "png", "webp"] {
        let cand = parent.join(format!("{}.{}", stem, ext));
        if cand.is_file() {
            return Some(cand.to_string_lossy().to_string());
        }
    }
    // Fallback for Valorant/WeGame folders where thumbnails are named cover-*.jpeg in the same folder
    if let Ok(entries) = fs::read_dir(parent) {
        let mut covers: Vec<std::path::PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| {
                            let l = n.to_ascii_lowercase();
                            l.starts_with("cover") && (l.ends_with(".jpeg") || l.ends_with(".jpg") || l.ends_with(".png"))
                        })
                        .unwrap_or(false)
            })
            .collect();
        covers.sort();
        if let Some(first) = covers.first() {
            return Some(first.to_string_lossy().to_string());
        }
    }
    None
}

fn walk_videos(root_label: &str, dir: &Path, depth: u8, out: &mut Vec<LocalVideoEntry>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_videos(root_label, &path, depth + 1, out);
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else { continue };
        let lower = ext.to_ascii_lowercase();
        let supported_in_html5 = match lower.as_str() {
            "mp4" | "webm" => true,
            "mkv" => false,
            _ => continue,
        };
        let Ok(meta) = entry.metadata() else { continue };
        let modified_ts = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("video")
            .to_string();

        out.push(LocalVideoEntry {
            path: path.to_string_lossy().to_string(),
            title,
            folder: root_label.to_string(),
            size_bytes: meta.len(),
            modified_ts,
            thumb_path: find_sibling_thumb(&path),
            supported_in_html5,
        });
    }
}

pub fn scan_video_folders(folders: &[String]) -> Vec<LocalVideoEntry> {
    let mut out = Vec::new();
    for raw in folders {
        let p = Path::new(raw);
        if !p.is_dir() {
            continue;
        }
        let label = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(raw)
            .to_string();
        walk_videos(&label, p, 0, &mut out);
    }
    out.sort_by(|a, b| b.modified_ts.cmp(&a.modified_ts));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn scans_mp4_and_mkv_matches_sibling_jpeg_thumbnail_and_marks_mkv_fallback() {
        let dir = std::env::temp_dir().join(format!("imdeck_vid_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("ace_clip.mp4"), b"123456").unwrap();
        fs::write(dir.join("ace_clip.jpeg"), b"jpg").unwrap();
        fs::write(dir.join("movie.mkv"), b"12345678").unwrap();
        fs::write(dir.join("readme.txt"), b"ignore").unwrap();

        let vids = scan_video_folders(&[dir.to_string_lossy().to_string()]);
        assert_eq!(vids.len(), 2);
        let mp4 = vids.iter().find(|v| v.title == "ace_clip").unwrap();
        assert!(mp4.supported_in_html5);
        assert!(mp4.thumb_path.as_deref().unwrap().ends_with("ace_clip.jpeg"));
        let mkv = vids.iter().find(|v| v.title == "movie").unwrap();
        assert!(!mkv.supported_in_html5);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn falls_back_to_cover_jpeg_in_same_directory() {
        let dir = std::env::temp_dir().join(format!("imdeck_vid_cov_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a92ad3b6.mp4"), b"123456").unwrap();
        fs::write(dir.join("cover-2-0474.jpeg"), b"jpg").unwrap();

        let vids = scan_video_folders(&[dir.to_string_lossy().to_string()]);
        assert_eq!(vids.len(), 1);
        assert!(vids[0].thumb_path.as_deref().unwrap().ends_with("cover-2-0474.jpeg"));
        let _ = fs::remove_dir_all(&dir);
    }
}
