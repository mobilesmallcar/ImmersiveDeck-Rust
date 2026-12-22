use url::Url;

pub const ISLAND_INIT_SCRIPT: &str = include_str!("../ui/island.js");

pub fn is_safe_http_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    match Url::parse(trimmed) {
        Ok(u) => (u.scheme() == "http" || u.scheme() == "https") && u.host_str().is_some(),
        Err(_) => false,
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct WebViewStateMachine {
    pub active_item_id: Option<String>,
    pub last_url: Option<String>,
    pub content_alive: bool,
    pub showing_content: bool,
}

impl WebViewStateMachine {
    pub fn on_open_web(&mut self, item_id: &str, url: &str) {
        if !is_safe_http_url(url) {
            return;
        }
        self.active_item_id = Some(item_id.to_string());
        self.last_url = Some(url.to_string());
        self.content_alive = true;
        self.showing_content = true;
    }

    pub fn on_url_updated(&mut self, url: &str) {
        if self.content_alive && is_safe_http_url(url) {
            self.last_url = Some(url.to_string());
        }
    }

    pub fn on_return_home(&mut self) {
        self.showing_content = false;
    }

    pub fn on_launch_game(&mut self) -> Option<(String, String)> {
        self.content_alive = false;
        self.showing_content = false;
        match (self.active_item_id.take(), self.last_url.take()) {
            (Some(id), Some(url)) => Some((id, url)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_home_keeps_resumable_state_while_game_launch_forces_hard_teardown() {
        let mut sm = WebViewStateMachine::default();
        sm.on_open_web("bili", "https://www.bilibili.com/video/BV1");
        assert!(sm.content_alive && sm.showing_content);

        sm.on_return_home();
        assert!(sm.content_alive && !sm.showing_content);
        assert_eq!(sm.last_url.as_deref(), Some("https://www.bilibili.com/video/BV1"));

        let saved = sm.on_launch_game();
        assert!(!sm.content_alive && !sm.showing_content);
        assert_eq!(saved, Some(("bili".into(), "https://www.bilibili.com/video/BV1".into())));
    }

    #[test]
    fn rejects_unsafe_schemes_for_content_ipc() {
        assert!(is_safe_http_url("https://www.youtube.com/watch?v=1"));
        assert!(is_safe_http_url("HTTP://example.com"));
        assert!(!is_safe_http_url("file:///C:/Windows/System32/cmd.exe"));
        assert!(!is_safe_http_url("ms-msdt:/id"));
        assert!(!is_safe_http_url("\\\\attacker\\share\\evil.exe"));
        assert!(!is_safe_http_url("javascript:alert(1)"));
    }
}
