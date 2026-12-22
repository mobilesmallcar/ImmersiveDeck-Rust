use serde::{Deserialize, Serialize};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static WPN_CACHE: Mutex<Option<(Instant, usize, Vec<SystemNotificationItem>)>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemNotificationItem {
    pub id: i64,
    pub app_id: String,
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub arrived_ts: u64,
}

pub fn filetime_100ns_to_unix_secs(ft: i64) -> u64 {
    if ft <= 0 {
        return 0;
    }
    let secs = (ft as u64) / 10_000_000;
    secs.saturating_sub(11_644_473_600)
}

pub fn friendly_notification_app(app_id: &str) -> String {
    let low = app_id.to_ascii_lowercase();
    if low.contains("antigravity") {
        return "Antigravity".into();
    }
    if low.contains("weixin") || low.contains("wechat") {
        return "微信".into();
    }
    if low.contains("tencent.qq") || low.ends_with("\\qq.exe") {
        return "QQ".into();
    }
    if low.contains("msedge") {
        return "Microsoft Edge".into();
    }
    if low.contains("chrome") {
        return "Google Chrome".into();
    }
    if low.contains("steam") {
        return "Steam".into();
    }
    if low.contains("clash") {
        return "Clash Verge".into();
    }
    if low.contains("securityhealth") || low.contains("windowsdefender") {
        return "Windows 安全中心".into();
    }
    if low.contains("explorer") || low.contains("windows.systemtoast") {
        return "Windows 系统".into();
    }
    app_id
        .rsplit(['\\', '.', '!'])
        .find(|s| !s.trim().is_empty())
        .unwrap_or("系统通知")
        .to_string()
}

fn unescape_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

/// Extracts `<text>...</text>` lines from Windows Toast XML payload cleanly without heavy XML crates.
pub fn parse_toast_xml_texts(xml: &str) -> (String, String) {
    let mut texts = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<text") {
        rest = &rest[start..];
        let Some(open_end) = rest.find('>') else { break };
        rest = &rest[open_end + 1..];
        let Some(close) = rest.find("</text>") else { break };
        let content = unescape_xml(rest[..close].trim());
        if !content.is_empty() {
            texts.push(content);
        }
        rest = &rest[close + 7..];
    }
    match texts.len() {
        0 => (String::new(), String::new()),
        1 => (texts[0].clone(), String::new()),
        _ => (texts[0].clone(), texts[1..].join(" · ")),
    }
}

fn find_python_bin() -> PathBuf {
    crate::ai_copilot::resolve_python_exe().unwrap_or_else(|| PathBuf::from("python.exe"))
}

#[derive(Deserialize)]
struct RawWpnRow {
    id: i64,
    app_id: String,
    arrival: i64,
    payload: String,
}

/// Reads recent Windows Toast notifications safely via a serialized, non-locking temp shadow copy of `wpndatabase.db`.
pub fn read_windows_notifications(limit: usize) -> Vec<SystemNotificationItem> {
    let clamped = limit.clamp(1, 60);
    let Ok(mut guard) = WPN_CACHE.lock() else {
        return Vec::new();
    };
    if let Some((ts, cached_limit, ref cached_items)) = *guard {
        if ts.elapsed() < Duration::from_millis(1500) && cached_limit >= clamped {
            return cached_items.iter().take(clamped).cloned().collect();
        }
    }

    let Ok(local) = std::env::var("LOCALAPPDATA") else {
        return Vec::new();
    };
    let src_base = PathBuf::from(local).join(r"Microsoft\Windows\Notifications\wpndatabase.db");
    if !src_base.is_file() {
        return Vec::new();
    }
    let tmp_dir = std::env::temp_dir().join("imdeck_wpn_snap");
    let _ = fs::create_dir_all(&tmp_dir);
    let tmp_db = tmp_dir.join("wpndatabase.db");
    if fs::copy(&src_base, &tmp_db).is_err() {
        return Vec::new();
    }
    for suf in ["-wal", "-shm"] {
        let s = PathBuf::from(format!("{}{}", src_base.to_string_lossy(), suf));
        let d = PathBuf::from(format!("{}{}", tmp_db.to_string_lossy(), suf));
        if s.is_file() {
            let _ = fs::copy(&s, &d);
        } else {
            let _ = fs::remove_file(&d);
        }
    }

    let script = format!(
        "import sqlite3, json, sys\ncon=sqlite3.connect(sys.argv[1])\ncur=con.cursor()\nrows=cur.execute(\"SELECT n.Id, COALESCE(h.PrimaryId,''), COALESCE(n.ArrivalTime,0), n.Payload FROM Notification n LEFT JOIN NotificationHandler h ON n.HandlerId=h.RecordId WHERE n.Type='toast' ORDER BY n.ArrivalTime DESC LIMIT {}\").fetchall()\nout=[]\nfor r in rows:\n p=r[3].decode('utf-8','ignore') if isinstance(r[3],bytes) else (str(r[3]) if r[3] is not None else '')\n out.append({{'id':int(r[0]),'app_id':str(r[1]),'arrival':int(r[2]),'payload':p}})\nprint(json.dumps(out,ensure_ascii=False))\ncon.close()\n",
        clamped
    );

    let Ok(out) = Command::new(find_python_bin())
        .args(["-c", &script, &tmp_db.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let raw_rows: Vec<RawWpnRow> = serde_json::from_slice(&out.stdout).unwrap_or_default();
    let parsed: Vec<SystemNotificationItem> = raw_rows
        .into_iter()
        .filter_map(|r| {
            let (title, body) = parse_toast_xml_texts(&r.payload);
            if title.is_empty() && body.is_empty() {
                return None;
            }
            Some(SystemNotificationItem {
                id: r.id,
                app_name: friendly_notification_app(&r.app_id),
                app_id: r.app_id,
                title,
                body,
                arrived_ts: filetime_100ns_to_unix_secs(r.arrival),
            })
        })
        .collect();
    *guard = Some((Instant::now(), clamped, parsed.clone()));
    parsed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_toast_xml_and_filetime() {
        let xml = r#"<toast><visual><binding template="ToastGeneric"><text>Antigravity</text><text>Agent finished &amp; deployed</text></binding></visual></toast>"#;
        let (title, body) = parse_toast_xml_texts(xml);
        assert_eq!(title, "Antigravity");
        assert_eq!(body, "Agent finished & deployed");
        assert_eq!(friendly_notification_app("electron.app.Antigravity"), "Antigravity");
        // 2026-12-22 around unix 1797914344 -> FILETIME > 134423880000000000
        assert!(filetime_100ns_to_unix_secs(134423882344332984) > 1_700_000_000);
    }
}
