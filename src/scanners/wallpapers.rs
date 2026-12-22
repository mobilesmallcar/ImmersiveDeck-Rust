use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WallpaperItem {
    pub id: String,
    pub title: String,
    /// "video" | "web" | "image" | "scene"
    pub kind: String,
    pub media_path: String,
    pub preview_path: Option<String>,
    pub project_json_path: String,
}

pub fn default_wallpaper_workshop_roots() -> Vec<PathBuf> {
    crate::scanners::discover_steam_roots()
        .into_iter()
        .map(|s| s.join("steamapps").join("workshop").join("content").join("431960"))
        .filter(|p| p.is_dir())
        .collect()
}

pub fn parse_wallpaper_project_dir(dir: &Path) -> Option<WallpaperItem> {
    let proj_path = dir.join("project.json");
    let raw = fs::read_to_string(&proj_path).ok()?;
    let v: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;

    let id = dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("wp")
        .to_string();
    let title = v
        .get("title")
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&id)
        .to_string();
    let raw_type = v
        .get("type")
        .and_then(|x| x.as_str())
        .unwrap_or("scene")
        .trim()
        .to_ascii_lowercase();
    let file_rel = v.get("file").and_then(|x| x.as_str()).unwrap_or("").trim();
    let preview_rel = v.get("preview").and_then(|x| x.as_str()).unwrap_or("").trim();

    let kind = if raw_type == "video" {
        "video"
    } else if raw_type == "web" {
        "web"
    } else if raw_type == "image" {
        "image"
    } else {
        let low_f = file_rel.to_ascii_lowercase();
        if low_f.ends_with(".mp4") || low_f.ends_with(".webm") || low_f.ends_with(".mov") {
            "video"
        } else if low_f.ends_with(".html") || low_f.ends_with(".htm") {
            "web"
        } else if low_f.ends_with(".jpg") || low_f.ends_with(".jpeg") || low_f.ends_with(".png") || low_f.ends_with(".webp") {
            "image"
        } else {
            "scene"
        }
    };

    let media_candidate = if !file_rel.is_empty() {
        dir.join(file_rel)
    } else {
        proj_path.clone()
    };
    let media_path = if media_candidate.is_file() {
        media_candidate
    } else if kind == "scene" {
        proj_path.clone()
    } else {
        return None;
    };

    let preview_path = if !preview_rel.is_empty() && dir.join(preview_rel).is_file() {
        Some(dir.join(preview_rel).to_string_lossy().to_string())
    } else {
        ["preview.jpg", "preview.gif", "preview.png", "preview.webp"]
            .iter()
            .map(|p| dir.join(p))
            .find(|p| p.is_file())
            .map(|p| p.to_string_lossy().to_string())
    };

    Some(WallpaperItem {
        id,
        title,
        kind: kind.to_string(),
        media_path: media_path.to_string_lossy().to_string(),
        preview_path,
        project_json_path: proj_path.to_string_lossy().to_string(),
    })
}

pub fn scan_wallpaper_engine_library() -> Vec<WallpaperItem> {
    let mut out = Vec::new();
    for root in default_wallpaper_workshop_roots() {
        if !root.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(&root) else { continue };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if let Some(item) = parse_wallpaper_project_dir(&p) {
                    out.push(item);
                }
            }
        }
    }
    // Sort native-playable video & web wallpapers first, then scene wallpapers by title
    out.sort_by(|a, b| {
        let rank = |k: &str| match k {
            "video" => 0,
            "web" => 1,
            "image" => 2,
            _ => 3,
        };
        rank(&a.kind)
            .cmp(&rank(&b.kind))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    out
}

pub fn find_wallpaper_engine_exe() -> Option<PathBuf> {
    static WE_EXE_CACHE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    WE_EXE_CACHE
        .get_or_init(|| {
            for steam in crate::scanners::discover_steam_roots() {
                for exe in ["wallpaper64.exe", "wallpaper32.exe"] {
                    let p = steam
                        .join("steamapps")
                        .join("common")
                        .join("wallpaper_engine")
                        .join(exe);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
            None
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn parses_video_web_and_scene_wallpaper_projects() {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let base = std::env::temp_dir().join(format!("imdeck_wp_test_{}", stamp));
        let vdir = base.join("12345");
        fs::create_dir_all(&vdir).unwrap();
        fs::write(vdir.join("bg.mp4"), b"fake").unwrap();
        fs::write(vdir.join("preview.jpg"), b"img").unwrap();
        fs::write(
            vdir.join("project.json"),
            r#"{"title":"Cyberpunk 4K","type":"Video","file":"bg.mp4","preview":"preview.jpg"}"#,
        )
        .unwrap();

        let item = parse_wallpaper_project_dir(&vdir).expect("should parse video wallpaper");
        assert_eq!(item.title, "Cyberpunk 4K");
        assert_eq!(item.kind, "video");
        assert!(item.media_path.ends_with("bg.mp4"));
        assert!(item.preview_path.unwrap().ends_with("preview.jpg"));

        let _ = fs::remove_dir_all(&base);
    }
}
