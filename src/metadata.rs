use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;
use url::Url;
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UrlMetadata {
    pub title: Option<String>,
    pub cover_path: Option<String>,
    pub icon_path: Option<String>,
    pub brand_key: Option<String>,
    pub accent_color: String,
}

pub fn detect_brand(raw_url: &str) -> (Option<String>, String) {
    let host = Url::parse(raw_url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
        .unwrap_or_default();

    if host.contains("bilibili.com") || host.contains("b23.tv") {
        (Some("bilibili".into()), "#fb7299".into())
    } else if host.contains("v.qq.com") || host.contains("film.qq.com") {
        (Some("tencent".into()), "#ff8f1f".into())
    } else if host.contains("iqiyi.com") {
        (Some("iqiyi".into()), "#00cc4c".into())
    } else if host.contains("douyin.com") {
        (Some("douyin".into()), "#fe2c55".into())
    } else if host.contains("youtube.com") || host.contains("youtu.be") {
        (Some("youtube".into()), "#ff2434".into())
    } else if host.contains("youku.com") {
        (Some("youku".into()), "#1ea0ff".into())
    } else if host.contains("mgtv.com") {
        (Some("mgtv".into()), "#ff6a2b".into())
    } else if host.contains("netflix.com") {
        (Some("netflix".into()), "#e50914".into())
    } else if host.contains("twitch.tv") || host.contains("huya.com") || host.contains("douyu.com") {
        (Some("stream".into()), "#9146ff".into())
    } else {
        let palette = ["#6366f1", "#3b82f6", "#ec4899", "#14b8a6", "#f59e0b", "#8b5cf6"];
        let mut h = DefaultHasher::new();
        host.hash(&mut h);
        let idx = (h.finish() as usize) % palette.len();
        (None, palette[idx].to_string())
    }
}

fn extract_attr(tag: &str, attr: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let lower = tag.to_ascii_lowercase();
    let attr_lower = attr.to_ascii_lowercase();
    let mut search_from = 0usize;

    while let Some(rel) = lower[search_from..].find(&attr_lower) {
        let pos = search_from + rel;
        search_from = pos + attr_lower.len();

        // Must be preceded by whitespace (prevents matching data-name / data-href)
        if pos == 0 || !bytes[pos - 1].is_ascii_whitespace() {
            continue;
        }
        let after_name = tag[pos + attr_lower.len()..].trim_start();
        let Some(after_eq) = after_name.strip_prefix('=') else {
            continue;
        };
        let rest = after_eq.trim_start();
        if let Some(stripped) = rest.strip_prefix('"') {
            let end = stripped.find('"')?;
            return Some(stripped[..end].trim().to_string());
        } else if let Some(stripped) = rest.strip_prefix('\'') {
            let end = stripped.find('\'')?;
            return Some(stripped[..end].trim().to_string());
        } else {
            let end = rest.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(rest.len());
            return Some(rest[..end].trim().to_string());
        }
    }
    None
}

fn decode_basic_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&#x2F;", "/")
        .replace("&#x2f;", "/")
        .replace("&#47;", "/")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_string()
}

fn resolve_url(base: &Url, candidate: &str) -> Option<String> {
    let clean = decode_basic_entities(candidate);
    if clean.is_empty() || clean.starts_with("data:") || clean.starts_with("javascript:") {
        return None;
    }
    base.join(&clean).ok().and_then(|u| {
        if u.scheme() == "http" || u.scheme() == "https" {
            Some(u.to_string())
        } else {
            None
        }
    })
}

fn tag_matches(tag_lower: &str, name: &str) -> bool {
    let prefix = format!("<{}", name);
    if !tag_lower.starts_with(&prefix) {
        return false;
    }
    match tag_lower.as_bytes().get(prefix.len()) {
        Some(b) => b.is_ascii_whitespace() || *b == b'/' || *b == b'>',
        None => false,
    }
}

pub fn parse_html_metadata(base_url: &str, html: &str) -> (Option<String>, Option<String>, Option<String>) {
    let Ok(base) = Url::parse(base_url) else {
        return (None, None, None);
    };

    let lower = html.to_ascii_lowercase();
    let title = lower.find("<title").and_then(|start| {
        let open_end = html[start..].find('>')? + start + 1;
        let close = lower[open_end..].find("</title>")? + open_end;
        let raw = decode_basic_entities(&html[open_end..close]);
        if raw.is_empty() { None } else { Some(raw) }
    });

    let mut og_image = None;
    let mut twitter_image = None;
    let mut best_icon = None;
    let mut fallback_icon = None;

    let mut cursor = 0;
    while let Some(rel) = html[cursor..].find('<') {
        let tag_start = cursor + rel;
        let Some(end_rel) = html[tag_start..].find('>') else { break };
        let tag_end = tag_start + end_rel + 1;
        let tag = &html[tag_start..tag_end];
        let tag_lower = tag.to_ascii_lowercase();

        if tag_matches(&tag_lower, "meta") {
            let prop = extract_attr(tag, "property")
                .or_else(|| extract_attr(tag, "name"))
                .unwrap_or_default()
                .to_ascii_lowercase();
            if prop == "og:image" || prop == "og:image:secure_url" {
                if let Some(c) = extract_attr(tag, "content").and_then(|v| resolve_url(&base, &v)) {
                    og_image = Some(c);
                }
            } else if prop == "twitter:image" && twitter_image.is_none() {
                twitter_image = extract_attr(tag, "content").and_then(|v| resolve_url(&base, &v));
            }
        } else if tag_matches(&tag_lower, "link") {
            let rel_attr = extract_attr(tag, "rel").unwrap_or_default().to_ascii_lowercase();
            if rel_attr.contains("apple-touch-icon") {
                if let Some(h) = extract_attr(tag, "href").and_then(|v| resolve_url(&base, &v)) {
                    best_icon = Some(h);
                }
            } else if rel_attr.contains("icon") && fallback_icon.is_none() {
                fallback_icon = extract_attr(tag, "href").and_then(|v| resolve_url(&base, &v));
            }
        }
        cursor = tag_end;
    }

    (title, og_image.or(twitter_image), best_icon.or(fallback_icon))
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn winhttp_get(raw_url: &str, max_bytes: usize) -> Option<Vec<u8>> {
    let parsed = Url::parse(raw_url).ok()?;
    let is_https = match parsed.scheme() {
        "https" => true,
        "http" => false,
        _ => return None,
    };
    let host = parsed.host_str()?;
    let port = parsed.port_or_known_default()?;
    let mut path_q = parsed.path().to_string();
    if let Some(q) = parsed.query() {
        path_q.push('?');
        path_q.push_str(q);
    }

    unsafe {
        let ua = wide_z("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36");
        let h_session = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(h_session, 3000, 3000, 3000, 4000);

        let host_w = wide_z(host);
        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), port, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return None;
        }

        let verb_w = wide_z("GET");
        let path_w = wide_z(&path_q);
        let flags = if is_https { WINHTTP_FLAG_SECURE } else { Default::default() };
        let h_req = WinHttpOpenRequest(
            h_connect,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if h_req.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return None;
        }

        let sent = WinHttpSendRequest(h_req, None, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_ok();

        let mut status_ok = false;
        if sent {
            let mut status_code: u32 = 0;
            let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
            if WinHttpQueryHeaders(
                h_req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status_code as *mut u32 as *mut _),
                &mut status_len,
                std::ptr::null_mut(),
            )
            .is_ok()
            {
                status_ok = (200..300).contains(&status_code);
            }
        }

        let mut out = Vec::new();
        if sent && status_ok {
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(h_req, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let remaining = max_bytes.saturating_sub(out.len());
                if remaining == 0 {
                    break;
                }
                let to_read = (avail as usize).min(remaining).min(16384);
                let mut chunk = vec![0u8; to_read];
                let mut read: u32 = 0;
                if WinHttpReadData(h_req, chunk.as_mut_ptr() as *mut _, to_read as u32, &mut read).is_err() || read == 0 {
                    break;
                }
                out.extend_from_slice(&chunk[..read as usize]);
            }
        }

        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);

        if out.is_empty() { None } else { Some(out) }
    }
}

fn sniff_image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" {
        Some("png")
    } else if bytes.len() >= 3 && &bytes[..3] == b"\xff\xd8\xff" {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.len() >= 4 && &bytes[..4] == b"\x00\x00\x01\x00" {
        Some("ico")
    } else {
        None
    }
}

fn download_image_to_cache(url: &str, assets_dir: &Path, prefix: &str) -> Option<String> {
    let bytes = winhttp_get(url, 4 * 1024 * 1024)?;
    let ext = sniff_image_ext(&bytes)?;
    let _ = fs::create_dir_all(assets_dir);
    let mut h = DefaultHasher::new();
    url.hash(&mut h);
    let fname = format!("{}_{:016x}.{}", prefix, h.finish(), ext);
    let out = assets_dir.join(fname);
    fs::write(&out, &bytes).ok()?;
    Some(out.to_string_lossy().to_string())
}

pub fn fetch_and_cache_url_metadata(raw_url: &str, assets_dir: &Path) -> Result<UrlMetadata, String> {
    let parsed = Url::parse(raw_url.trim()).map_err(|e| format!("网址格式无效: {}", e))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err("仅支持 http:// 或 https:// 网址".into());
    }
    let normalized = parsed.to_string();
    let (brand_key, accent_color) = detect_brand(&normalized);

    let mut title = None;
    let mut cover_path = None;
    let mut icon_path = None;

    // Only attempt secondary favicon fetch if the primary host responded cleanly
    if let Some(body) = winhttp_get(&normalized, 512 * 1024) {
        let html = String::from_utf8_lossy(&body);
        let (t, og, icon) = parse_html_metadata(&normalized, &html);
        title = t;
        if let Some(og_url) = og {
            cover_path = download_image_to_cache(&og_url, assets_dir, "cover");
        }
        if let Some(icon_url) = icon {
            icon_path = download_image_to_cache(&icon_url, assets_dir, "icon");
        }
        if icon_path.is_none() {
            if let Ok(fav) = parsed.join("/favicon.ico") {
                icon_path = download_image_to_cache(fav.as_str(), assets_dir, "icon");
            }
        }
    }

    Ok(UrlMetadata {
        title,
        cover_path,
        icon_path,
        brand_key,
        accent_color,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_http_schemes() {
        let tmp = std::env::temp_dir();
        assert!(fetch_and_cache_url_metadata("javascript:alert(1)", &tmp).is_err());
        assert!(fetch_and_cache_url_metadata("file:///C:/Windows/win.ini", &tmp).is_err());
    }

    #[test]
    fn parses_og_image_and_resolves_relative_and_protocol_relative_urls() {
        let html = r#"<html><head><title>雪中悍刀行 - 腾讯视频</title>
            <meta property="og:image" content="//puui.qpic.cn/cover/hero.jpg">
            <link rel="apple-touch-icon" href="/apple-icon.png"></head></html>"#;
        let (title, og, icon) = parse_html_metadata("https://v.qq.com/x/cover/abc.html", html);
        assert_eq!(title.as_deref(), Some("雪中悍刀行 - 腾讯视频"));
        assert_eq!(og.as_deref(), Some("https://puui.qpic.cn/cover/hero.jpg"));
        assert_eq!(icon.as_deref(), Some("https://v.qq.com/apple-icon.png"));
    }

    #[test]
    fn detects_curated_video_brands() {
        assert_eq!(detect_brand("https://v.qq.com/x/page/123.html").0.as_deref(), Some("tencent"));
        assert_eq!(detect_brand("https://www.iqiyi.com/v_123.html").0.as_deref(), Some("iqiyi"));
        assert_eq!(detect_brand("https://www.bilibili.com/video/BV1xx").0.as_deref(), Some("bilibili"));
    }

    #[test]
    fn ignores_data_name_and_matches_exact_tag_and_attr_boundaries() {
        let html = r#"<html><head><title>A &apos;B&apos; &#x2F; C</title>
            <metadata property="og:image" content="https://bad.example/no.jpg">
            <meta data-name="og:image" property = "og:image" content = "https://good.example/ok.jpg">
            <link data-href="/wrong.png" rel="apple-touch-icon" href="/real.png"></head></html>"#;
        let (title, og, icon) = parse_html_metadata("https://good.example/page", html);
        assert_eq!(title.as_deref(), Some("A 'B' / C"));
        assert_eq!(og.as_deref(), Some("https://good.example/ok.jpg"));
        assert_eq!(icon.as_deref(), Some("https://good.example/real.png"));
    }
}
