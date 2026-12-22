use crate::config::{DeckItem, ItemKind};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const SKIP_APPIDS: &[&str] = &[
    "228980", // Steamworks Common Redistributables
    "431960", // Wallpaper Engine (utility, not game)
    "1070560", "1391110", "1493710", // Steam Linux Runtime / Proton
];

fn parse_quoted_token(s: &str) -> Option<(String, &str)> {
    let trimmed = s.trim_start();
    let rest = trimmed.strip_prefix('"')?;
    let mut val = String::new();
    let mut chars = rest.char_indices();
    while let Some((idx, ch)) = chars.next() {
        if ch == '\\' {
            if let Some((_, esc)) = chars.next() {
                val.push(esc);
            }
        } else if ch == '"' {
            return Some((val, &rest[idx + 1..]));
        } else {
            val.push(ch);
        }
    }
    None
}

fn extract_vdf_value(content: &str, key: &str) -> Option<String> {
    for line in content.lines() {
        let Some((k, rest)) = parse_quoted_token(line) else { continue };
        if k.eq_ignore_ascii_case(key) {
            if let Some((v, _)) = parse_quoted_token(rest) {
                return Some(v);
            }
        }
    }
    None
}

fn find_library_paths(steam_root: &Path) -> Vec<PathBuf> {
    let mut roots = vec![steam_root.to_path_buf()];
    let vdf = steam_root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(raw) = fs::read_to_string(&vdf) {
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.to_ascii_lowercase().starts_with("\"path\"") {
                if let Some(p) = extract_vdf_value(trimmed, "path") {
                    let pb = PathBuf::from(p);
                    if pb.exists() && !roots.iter().any(|r| r.eq_ignore_ascii_case(&pb)) {
                        roots.push(pb);
                    }
                }
            }
        }
    }
    roots
}

trait PathEqIgnoreCase {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool;
}
impl PathEqIgnoreCase for Path {
    fn eq_ignore_ascii_case(&self, other: &Path) -> bool {
        self.to_string_lossy().eq_ignore_ascii_case(&other.to_string_lossy())
    }
}

fn resolve_steam_art(steam_root: &Path, appid: &str) -> (Option<String>, Option<String>) {
    let cache = steam_root.join("appcache").join("librarycache");
    let nested = cache.join(appid);

    let pick = |candidates: &[PathBuf]| -> Option<String> {
        candidates
            .iter()
            .find(|p| p.is_file())
            .map(|p| p.to_string_lossy().to_string())
    };

    let hero = pick(&[
        nested.join("library_hero.jpg"),
        nested.join("library_hero.png"),
        cache.join(format!("{}_library_hero.jpg", appid)),
        nested.join("header.jpg"),
        cache.join(format!("{}_header.jpg", appid)),
    ]);

    let cover = pick(&[
        nested.join("library_600x900.jpg"),
        nested.join("library_600x900_2x.jpg"),
        cache.join(format!("{}_library_600x900.jpg", appid)),
        nested.join("header.jpg"),
        cache.join(format!("{}_header.jpg", appid)),
    ]);

    (cover, hero)
}

pub fn scan_steam_library(steam_root: &Path) -> Vec<DeckItem> {
    let mut results = Vec::new();
    let mut seen = HashSet::new();
    let libraries = find_library_paths(steam_root);
    let palette = ["#ff9a3c", "#4f8cff", "#2ec4b6", "#e76f51", "#9b5de5"];

    for lib in libraries {
        let steamapps = lib.join("steamapps");
        let Ok(entries) = fs::read_dir(&steamapps) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(fname) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else { continue };
            let Some(appid) = extract_vdf_value(&raw, "appid") else { continue };
            let Some(name) = extract_vdf_value(&raw, "name") else { continue };
            if appid.is_empty()
                || !appid.chars().all(|c| c.is_ascii_digit())
                || name.is_empty()
                || SKIP_APPIDS.contains(&appid.as_str())
            {
                continue;
            }
            if !seen.insert(appid.clone()) {
                continue;
            }
            let (cover_path, bg_media_path) = resolve_steam_art(steam_root, &appid);
            let color_idx = appid.bytes().fold(0usize, |acc, b| acc.wrapping_add(b as usize)) % palette.len();
            results.push(DeckItem {
                id: format!("steam-{}", appid),
                kind: ItemKind::Game,
                title: name,
                subtitle: "Steam 游戏库 · 一键启动".to_string(),
                category_id: "game".to_string(),
                target: format!("steam://rungameid/{}", appid),
                launch_args: None,
                cover_path,
                bg_media_path,
                icon_path: None,
                accent_color: palette[color_idx].to_string(),
                brand_key: Some("steam".to_string()),
                hidden: false,
                pinned: false,
                last_used_at: None,
                last_url: None,
            });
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
    fn parses_valid_acf_skips_redist_and_malformed_acf_and_resolves_librarycache() {
        let dir = std::env::temp_dir().join(format!("imdeck_steam_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("steamapps")).unwrap();
        fs::create_dir_all(dir.join("appcache/librarycache/2195120")).unwrap();

        fs::write(
            dir.join("steamapps/appmanifest_2195120.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"2195120\"\n\t\"name\"\t\t\"Go-Go Town!\"\n}\n",
        ).unwrap();
        fs::write(
            dir.join("steamapps/appmanifest_228980.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"228980\"\n\t\"name\"\t\t\"Steamworks Common Redistributables\"\n}\n",
        ).unwrap();
        fs::write(dir.join("steamapps/appmanifest_bad.acf"), "corrupted garbage {{{{").unwrap();
        fs::write(dir.join("appcache/librarycache/2195120/library_hero.jpg"), b"hero").unwrap();
        fs::write(dir.join("appcache/librarycache/2195120/library_600x900.jpg"), b"cover").unwrap();

        let games = scan_steam_library(&dir);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].title, "Go-Go Town!");
        assert_eq!(games[0].target, "steam://rungameid/2195120");
        assert!(games[0].bg_media_path.as_deref().unwrap().ends_with("library_hero.jpg"));
        assert!(games[0].cover_path.as_deref().unwrap().ends_with("library_600x900.jpg"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_non_numeric_appid_and_matches_anchored_key_only() {
        let dir = std::env::temp_dir().join(format!("imdeck_steam_sec_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("steamapps")).unwrap();
        fs::write(
            dir.join("steamapps/appmanifest_badid.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"../evil\"\n\t\"name\"\t\t\"Evil\"\n}\n",
        ).unwrap();
        fs::write(
            dir.join("steamapps/appmanifest_777.acf"),
            "\"AppState\"\n{\n\t\"comment\"\t\t\"contains \\\"name\\\" fake\"\n\t\"appid\"\t\t\"777\"\n\t\"name\"\t\t\"Real Game\"\n}\n",
        ).unwrap();

        let games = scan_steam_library(&dir);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].title, "Real Game");
        assert_eq!(games[0].target, "steam://rungameid/777");
        let _ = fs::remove_dir_all(&dir);
    }
}
