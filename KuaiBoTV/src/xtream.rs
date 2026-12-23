//! Xtream Codes API: URL building and reply parsing.
//! Only for accounts the user themselves owns.

use crate::json::{self, Json};
use crate::model::{Channel, ChannelLine};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XtreamAccount {
    /// Server base, e.g. `http://host:8080` (no trailing slash).
    pub server: String,
    pub username: String,
    pub password: String,
}

impl XtreamAccount {
    pub fn new(
        server: impl Into<String>,
        username: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        XtreamAccount {
            server: server.into().trim_end_matches('/').to_string(),
            username: username.into(),
            password: password.into(),
        }
    }

    fn api_url(&self, action: Option<&str>) -> String {
        let mut url = format!(
            "{}/player_api.php?username={}&password={}",
            self.server,
            url_encode(&self.username),
            url_encode(&self.password)
        );
        if let Some(action) = action {
            url.push_str("&action=");
            url.push_str(action);
        }
        url
    }

    pub fn account_info_url(&self) -> String {
        self.api_url(None)
    }

    pub fn live_categories_url(&self) -> String {
        self.api_url(Some("get_live_categories"))
    }

    pub fn live_streams_url(&self) -> String {
        self.api_url(Some("get_live_streams"))
    }

    pub fn xmltv_url(&self) -> String {
        format!(
            "{}/xmltv.php?username={}&password={}",
            self.server,
            url_encode(&self.username),
            url_encode(&self.password)
        )
    }

    pub fn live_stream_url(&self, stream_id: &str, extension: &str) -> String {
        format!(
            "{}/live/{}/{}/{}.{}",
            self.server,
            url_encode(&self.username),
            url_encode(&self.password),
            stream_id,
            extension
        )
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Parse `get_live_categories` reply into id -> name.
pub fn parse_categories(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(Json::Arr(items)) = json::parse(text) {
        for item in items {
            if let (Some(id), Some(name)) = (
                item.get("category_id").and_then(|v| v.as_string_lossy()),
                item.get("category_name").and_then(|v| v.as_str()),
            ) {
                map.insert(id, name.to_string());
            }
        }
    }
    map
}

/// Parse `get_live_streams` reply into channels with playable URLs.
pub fn parse_live_streams(
    text: &str,
    account: &XtreamAccount,
    categories: &HashMap<String, String>,
    source_id: &str,
) -> Vec<Channel> {
    let mut channels = Vec::new();
    let Some(Json::Arr(items)) = json::parse(text) else {
        return channels;
    };
    for item in items {
        let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(stream_id) = item.get("stream_id").and_then(|v| v.as_string_lossy()) else {
            continue;
        };
        let group = item
            .get("category_id")
            .and_then(|v| v.as_string_lossy())
            .and_then(|id| categories.get(&id).cloned())
            .unwrap_or_else(|| "未分类".to_string());
        let extension = item
            .get("container_extension")
            .and_then(|v| v.as_str())
            .filter(|e| !e.is_empty())
            .unwrap_or("m3u8");
        let mut ch = Channel::new(name, group);
        ch.logo = item
            .get("stream_icon")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        ch.tvg_id = item
            .get("epg_channel_id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        ch.lines.push(ChannelLine::new(
            account.live_stream_url(&stream_id, extension),
            source_id,
        ));
        channels.push(ch);
    }
    channels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_urls_with_encoding() {
        let acc = XtreamAccount::new("http://host:8080/", "user name", "p@ss");
        assert_eq!(
            acc.live_categories_url(),
            "http://host:8080/player_api.php?username=user%20name&password=p%40ss&action=get_live_categories"
        );
        assert_eq!(
            acc.live_stream_url("123", "m3u8"),
            "http://host:8080/live/user%20name/p%40ss/123.m3u8"
        );
    }

    #[test]
    fn parses_categories_and_streams() {
        let cats = parse_categories(r#"[{"category_id":"1","category_name":"央视"}]"#);
        let acc = XtreamAccount::new("http://h", "u", "p");
        let chs = parse_live_streams(
            r#"[{"name":"CCTV-1","stream_id":10,"category_id":"1","stream_icon":"http://x/l.png","epg_channel_id":"cctv1","container_extension":"m3u8"}]"#,
            &acc,
            &cats,
            "xt1",
        );
        assert_eq!(chs.len(), 1);
        assert_eq!(chs[0].group, "央视");
        assert_eq!(chs[0].lines[0].url, "http://h/live/u/p/10.m3u8");
    }
}
