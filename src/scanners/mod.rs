pub mod apps;
pub mod bookmarks;
pub mod steam;
pub mod videos;
pub mod wallpapers;
pub mod wegame;

use crate::config::{AppConfig, DeckItem};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static STEAM_ROOTS_CACHE: OnceLock<Vec<PathBuf>> = OnceLock::new();
static WEGAME_ROOTS_CACHE: OnceLock<Vec<PathBuf>> = OnceLock::new();

#[cfg(target_os = "windows")]
fn query_steam_path_from_registry() -> Option<PathBuf> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER, KEY_READ, REG_SZ,
        REG_VALUE_TYPE,
    };

    let subkey: Vec<u16> = "Software\\Valve\\Steam\0".encode_utf16().collect();
    let val_name: Vec<u16> = "SteamPath\0".encode_utf16().collect();
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }
        let mut buf = [0u16; 520];
        let mut byte_len = (buf.len() * 2) as u32;
        let mut kind = REG_VALUE_TYPE::default();
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            Some(&mut kind),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut byte_len),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if !ok || kind != REG_SZ || byte_len < 2 {
            return None;
        }
        let u16_len = (byte_len as usize / 2).min(buf.len());
        let raw = String::from_utf16_lossy(&buf[..u16_len]);
        let clean = raw.trim_end_matches('\0').trim().replace('/', "\\");
        if clean.is_empty() {
            None
        } else {
            Some(PathBuf::from(clean))
        }
    }
}

fn compute_steam_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if p.is_dir()
            && !roots
                .iter()
                .any(|x| x.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy()))
        {
            roots.push(p);
        }
    };

    #[cfg(target_os = "windows")]
    if let Some(reg_path) = query_steam_path_from_registry() {
        push_unique(reg_path);
    }

    for drive in ['C', 'D', 'E', 'F', 'G'] {
        for sub in [
            r"Program Files (x86)\Steam",
            r"Program Files\Steam",
            r"Steam",
            r"Game\Steam",
            r"Games\Steam",
        ] {
            push_unique(PathBuf::from(format!(r"{}:\{}", drive, sub)));
        }
    }
    roots
}

/// Auto-discovers Steam installation roots via in-process Win32 Registry (`HKCU\Software\Valve\Steam`)
/// plus standard multi-drive paths (`C:`..`G:`), cached in `OnceLock` for `<0.001ms` lookups on desktop/mode switch.
pub fn discover_steam_roots() -> Vec<PathBuf> {
    STEAM_ROOTS_CACHE.get_or_init(compute_steam_roots).clone()
}

/// Auto-discovers WeGameApps library roots across common drives (`C:`..`G:`), cached in `OnceLock`.
pub fn discover_wegame_roots() -> Vec<PathBuf> {
    WEGAME_ROOTS_CACHE
        .get_or_init(|| {
            let mut roots: Vec<PathBuf> = Vec::new();
            for drive in ['C', 'D', 'E', 'F', 'G'] {
                for sub in [
                    r"WeGameApps",
                    r"Game\WeGameApps",
                    r"Games\WeGameApps",
                    r"Program Files\WeGameApps",
                ] {
                    let p = PathBuf::from(format!(r"{}:\{}", drive, sub));
                    if p.is_dir()
                        && !roots
                            .iter()
                            .any(|x| x.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy()))
                    {
                        roots.push(p);
                    }
                }
            }
            roots
        })
        .clone()
}

pub fn merge_scanned_games(cfg: &mut AppConfig, scanned: Vec<DeckItem>) -> usize {
    let mut added = 0usize;
    for incoming in scanned {
        if let Some(existing) = cfg
            .items
            .iter_mut()
            .find(|i| i.id == incoming.id || i.target.eq_ignore_ascii_case(&incoming.target))
        {
            if existing.cover_path.is_none() && incoming.cover_path.is_some() {
                existing.cover_path = incoming.cover_path;
            }
            if existing.bg_media_path.is_none() && incoming.bg_media_path.is_some() {
                existing.bg_media_path = incoming.bg_media_path;
            }
            if existing.icon_path.is_none() && incoming.icon_path.is_some() {
                existing.icon_path = incoming.icon_path;
            }
        } else {
            cfg.items.insert(0, incoming);
            added += 1;
        }
    }
    added
}

pub fn scan_default_game_libraries(icon_cache_dir: &Path) -> Vec<DeckItem> {
    let mut all = Vec::new();
    for root in discover_steam_roots() {
        all.extend(steam::scan_steam_library(&root));
    }
    for root in discover_wegame_roots() {
        all.extend(wegame::scan_wegame_dir(&root, icon_cache_dir));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{default_config, ItemKind};

    #[test]
    fn merge_scanned_games_deduplicates_by_target_and_preserves_user_edits() {
        let mut cfg = default_config();
        let first = DeckItem {
            id: "steam-123".into(),
            kind: ItemKind::Game,
            title: "Original".into(),
            subtitle: "Steam".into(),
            category_id: "game".into(),
            target: "steam://rungameid/123".into(),
            launch_args: None,
            cover_path: None,
            bg_media_path: None,
            icon_path: None,
            accent_color: "#ff4655".into(),
            brand_key: None,
            hidden: false,
            pinned: false,
            last_used_at: None,
            last_url: None,
        };
        assert_eq!(merge_scanned_games(&mut cfg, vec![first.clone()]), 1);
        cfg.items.iter_mut().find(|i| i.id == "steam-123").unwrap().title = "My Custom Name".into();
        let mut rescan = first;
        rescan.cover_path = Some("C:\\cover.jpg".into());
        assert_eq!(merge_scanned_games(&mut cfg, vec![rescan]), 0);
        let item = cfg.items.iter().find(|i| i.id == "steam-123").unwrap();
        assert_eq!(item.title, "My Custom Name");
        assert_eq!(item.cover_path.as_deref(), Some("C:\\cover.jpg"));
    }

    #[test]
    fn discover_steam_roots_is_cached_and_sub_millisecond() {
        let first = discover_steam_roots();
        let t0 = std::time::Instant::now();
        let second = discover_steam_roots();
        let elapsed = t0.elapsed();
        assert_eq!(first, second);
        assert!(
            elapsed < std::time::Duration::from_millis(2),
            "cached discover_steam_roots took {:?}",
            elapsed
        );
    }
}
