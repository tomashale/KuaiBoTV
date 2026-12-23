//! Core data models shared by every KuaiBoTV platform shell.

/// How a stream URL should be played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    Hls,
    Dash,
    Progressive,
    Unknown,
}

impl StreamKind {
    pub fn from_url(url: &str) -> Self {
        let path = url.split(['?', '#']).next().unwrap_or(url).to_lowercase();
        if path.ends_with(".m3u8") {
            StreamKind::Hls
        } else if path.ends_with(".mpd") {
            StreamKind::Dash
        } else if [".mp4", ".mkv", ".ts", ".flv", ".mov", ".avi"]
            .iter()
            .any(|ext| path.ends_with(ext))
        {
            StreamKind::Progressive
        } else {
            StreamKind::Unknown
        }
    }
}

/// One playable line (URL) belonging to a channel. A channel merged from
/// several sources keeps every line so failover can rotate through them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelLine {
    pub url: String,
    pub source_id: String,
    pub kind: StreamKind,
}

impl ChannelLine {
    pub fn new(url: impl Into<String>, source_id: impl Into<String>) -> Self {
        let url = url.into();
        let kind = StreamKind::from_url(&url);
        ChannelLine {
            url,
            source_id: source_id.into(),
            kind,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    pub name: String,
    pub group: String,
    pub logo: Option<String>,
    pub tvg_id: Option<String>,
    pub lines: Vec<ChannelLine>,
}

impl Channel {
    pub fn new(name: impl Into<String>, group: impl Into<String>) -> Self {
        Channel {
            name: name.into(),
            group: group.into(),
            logo: None,
            tvg_id: None,
            lines: Vec::new(),
        }
    }

    /// Normalized key used to recognize the same channel across sources:
    /// lowercase, whitespace/punctuation removed, quality suffixes stripped.
    pub fn normalized_key(name: &str) -> String {
        let mut key: String = name
            .chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(|c| c.to_lowercase())
            .collect();
        for suffix in ["4k", "uhd", "fhd", "hd", "sd", "高清", "超清"] {
            if let Some(stripped) = key.strip_suffix(suffix) {
                key = stripped.to_string();
            }
        }
        key
    }
}

/// A user-configured playlist/subscription source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub url: String,
    pub enabled: bool,
}

/// One EPG programme entry (times are Unix seconds, UTC).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpgProgram {
    pub channel_id: String,
    pub title: String,
    pub description: Option<String>,
    pub start_unix: i64,
    pub stop_unix: i64,
}

impl EpgProgram {
    pub fn is_live_at(&self, unix: i64) -> bool {
        self.start_unix <= unix && unix < self.stop_unix
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_kind_detection() {
        assert_eq!(
            StreamKind::from_url("http://x/live.m3u8?t=1"),
            StreamKind::Hls
        );
        assert_eq!(
            StreamKind::from_url("http://x/manifest.mpd"),
            StreamKind::Dash
        );
        assert_eq!(
            StreamKind::from_url("http://x/movie.mp4"),
            StreamKind::Progressive
        );
        assert_eq!(StreamKind::from_url("http://x/stream"), StreamKind::Unknown);
    }

    #[test]
    fn normalized_key_merges_quality_variants() {
        assert_eq!(
            Channel::normalized_key("CCTV-1 HD"),
            Channel::normalized_key("cctv1")
        );
        assert_eq!(
            Channel::normalized_key("湖南卫视 高清"),
            Channel::normalized_key("湖南卫视")
        );
    }
}
