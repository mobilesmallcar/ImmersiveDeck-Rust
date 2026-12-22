use crate::config::{DeckItem, ItemKind};
use crate::scanners::apps::extract_file_icon_png;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const SKIP_DIRS: &[&str] = &[
    "common_apps",
    "downloading",
    "game",
    "rail_apps",
    "rail_user_data",
    "wegameapps",
];

fn clean_wegame_title(folder_name: &str) -> (String, Option<String>) {
    // Strip trailing "(2001715)" or "（含经典模式）"
    let mut name = folder_name.trim().to_string();
    let mut game_id = None;
    if let Some(open) = name.rfind('(') {
        if name.ends_with(')') {
            let inner = &name[open + 1..name.len() - 1];
            if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
                game_id = Some(inner.to_string());
            }
            name = name[..open].trim().to_string();
        }
    }
    if let Some(open) = name.find('（') {
        name = name[..open].trim().to_string();
    }
    (name, game_id)
}

fn find_wegame_launcher(game_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        game_dir.join("WeGameLauncher").join("launcher.exe"),
        game_dir.join("TCLS").join("Client.exe"),
        game_dir.join("LeagueClient").join("LeagueClient.exe"),
        game_dir.join("Launcher").join("launcher.exe"),
    ];
    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }
    if let Ok(entries) = fs::read_dir(game_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    let lower = name.to_ascii_lowercase();
                    if lower.ends_with(".exe")
                        && !lower.contains("uninst")
                        && !lower.contains("卸载")
                        && !lower.contains("bugreport")
                    {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

fn curated_wegame_style(title: &str) -> (Option<String>, String, String) {
    let lower = title.to_ascii_lowercase();
    if title.contains("无畏契约") || lower.contains("valorant") {
        (Some("valorant".into()), "#ff4655".into(), "WeGame · 战术射击".into())
    } else if title.contains("英雄联盟") || lower.contains("league") {
        (Some("lol".into()), "#1fa2ff".into(), "WeGame · MOBA 竞技".into())
    } else if lower.contains("deltaforce") || title.contains("三角洲") {
        (Some("deltaforce".into()), "#10b981".into(), "WeGame · 战术撤离射击".into())
    } else {
        (Some("wegame".into()), "#f59e0b".into(), "WeGame 游戏 · 一键启动".into())
    }
}

fn scan_folder_entry(
    dir: &Path,
    icon_cache_dir: &Path,
    seen: &mut HashSet<String>,
    out: &mut Vec<DeckItem>,
) {
    let Some(folder_name) = dir.file_name().and_then(|n| n.to_str()) else { return };
    if SKIP_DIRS.contains(&folder_name.to_ascii_lowercase().as_str()) {
        return;
    }
    let Some(exe) = find_wegame_launcher(dir) else { return };
    let (title, game_id) = clean_wegame_title(folder_name);
    if title.is_empty() {
        return;
    }
    let id = match game_id {
        Some(gid) => format!("wegame-{}", gid),
        None => format!("wegame-{}", title.to_ascii_lowercase().replace(' ', "-")),
    };
    if !seen.insert(id.clone()) {
        return;
    }

    let (brand_key, accent_color, subtitle) = curated_wegame_style(&title);
    let _ = fs::create_dir_all(icon_cache_dir);
    let icon_out = icon_cache_dir.join(format!("{}.png", id.replace(['/', '\\', ':'], "_")));
    let icon_path = extract_file_icon_png(&exe, &icon_out).map(|p| p.to_string_lossy().to_string());

    out.push(DeckItem {
        id,
        kind: ItemKind::Game,
        title,
        subtitle,
        category_id: "game".into(),
        target: exe.to_string_lossy().to_string(),
        launch_args: None,
        cover_path: None,
        bg_media_path: None,
        icon_path,
        accent_color,
        brand_key,
        hidden: false,
        pinned: true,
        last_used_at: None,
        last_url: None,
    });
}

pub fn scan_wegame_dir(wegame_root: &Path, icon_cache_dir: &Path) -> Vec<DeckItem> {
    let mut results = Vec::new();
    let mut seen = HashSet::new();

    let rail_apps = wegame_root.join("rail_apps");
    if let Ok(entries) = fs::read_dir(&rail_apps) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                scan_folder_entry(&entry.path(), icon_cache_dir, &mut seen, &mut results);
            }
        }
    }
    if let Ok(entries) = fs::read_dir(wegame_root) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                scan_folder_entry(&entry.path(), icon_cache_dir, &mut seen, &mut results);
            }
        }
    }
    results.sort_by(|a, b| a.title.cmp(&b.title));
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn discovers_rail_apps_and_lol_folders() {
        let dir = std::env::temp_dir().join(format!("imdeck_wegame_{}", std::process::id()));
        let icons = dir.join("icons");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("rail_apps/无畏契约(2001715)/WeGameLauncher")).unwrap();
        fs::write(dir.join("rail_apps/无畏契约(2001715)/WeGameLauncher/launcher.exe"), b"mz").unwrap();
        fs::create_dir_all(dir.join("rail_apps/DeltaForce(2001918)/WeGameLauncher")).unwrap();
        fs::write(dir.join("rail_apps/DeltaForce(2001918)/WeGameLauncher/launcher.exe"), b"mz").unwrap();
        fs::create_dir_all(dir.join("英雄联盟（含经典模式）/WeGameLauncher")).unwrap();
        fs::write(dir.join("英雄联盟（含经典模式）/WeGameLauncher/launcher.exe"), b"mz").unwrap();

        let games = scan_wegame_dir(&dir, &icons);
        assert_eq!(games.len(), 3);
        let titles: Vec<&str> = games.iter().map(|g| g.title.as_str()).collect();
        assert!(titles.contains(&"无畏契约"));
        assert!(titles.contains(&"DeltaForce"));
        assert!(titles.contains(&"英雄联盟"));
        let _ = fs::remove_dir_all(&dir);
    }
}
