use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserBookmark {
    pub source: String,
    pub folder: String,
    pub title: String,
    pub url: String,
}

fn walk_node(
    source: &str,
    node: &Value,
    folder_stack: &mut Vec<String>,
    seen: &mut HashSet<String>,
    out: &mut Vec<BrowserBookmark>,
) {
    let kind = node.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if kind == "url" {
        let Some(url) = node.get("url").and_then(|v| v.as_str()) else { return };
        let lower = url.to_ascii_lowercase();
        if !(lower.starts_with("http://") || lower.starts_with("https://")) {
            return;
        }
        if !seen.insert(url.to_string()) {
            return;
        }
        let title = node
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(url)
            .to_string();
        out.push(BrowserBookmark {
            source: source.to_string(),
            folder: folder_stack.join(" / "),
            title,
            url: url.to_string(),
        });
    } else if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
        let name = node.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
        let pushed = !name.is_empty();
        if pushed {
            folder_stack.push(name.to_string());
        }
        for child in children {
            walk_node(source, child, folder_stack, seen, out);
        }
        if pushed {
            folder_stack.pop();
        }
    }
}

pub fn parse_bookmarks_json(source: &str, raw: &str) -> Vec<BrowserBookmark> {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(roots) = val.get("roots").and_then(|v| v.as_object()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut stack = Vec::new();
    for (_key, root_node) in roots {
        if root_node.is_object() {
            walk_node(source, root_node, &mut stack, &mut seen, &mut out);
        }
    }
    out
}

pub fn scan_browser_bookmarks() -> Vec<BrowserBookmark> {
    let mut all = Vec::new();
    let mut seen = HashSet::new();
    let Ok(local) = std::env::var("LOCALAPPDATA") else { return all };
    let base = PathBuf::from(local);
    let sources = [
        ("Chrome", base.join(r"Google\Chrome\User Data\Default\Bookmarks")),
        ("Edge", base.join(r"Microsoft\Edge\User Data\Default\Bookmarks")),
    ];
    for (name, path) in sources {
        if let Ok(raw) = fs::read_to_string(&path) {
            for bm in parse_bookmarks_json(name, &raw) {
                if seen.insert(bm.url.clone()) {
                    all.push(bm);
                }
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_chrome_bookmarks_skips_non_http_and_handles_corrupt_json() {
        let sample = r#"{
          "roots": {
            "bookmark_bar": {
              "type": "folder",
              "name": "书签栏",
              "children": [
                { "type": "url", "name": "腾讯视频", "url": "https://v.qq.com" },
                { "type": "url", "name": "坏链", "url": "javascript:void(0)" },
                {
                  "type": "folder",
                  "name": "追剧",
                  "children": [
                    { "type": "url", "name": "雪中悍刀行", "url": "https://www.iqiyi.com/v_123.html" }
                  ]
                }
              ]
            }
          }
        }"#;
        let items = parse_bookmarks_json("Chrome", sample);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "腾讯视频");
        assert_eq!(items[1].folder, "书签栏 / 追剧");
        assert!(parse_bookmarks_json("Chrome", "{ bad json").is_empty());
    }
}
