use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    pub name: String,
    pub url: String,
    pub group: Option<String>,
    pub attributes: HashMap<String, String>,
}

#[derive(Debug, Default)]
pub struct M3uParser;

impl M3uParser {
    pub fn parse(input: &str) -> Result<Vec<Channel>, String> {
        let mut channels = Vec::new();
        let mut pending = None;

        for raw in input.lines() {
            let line = raw.trim();

            if line.is_empty() {
                continue;
            }

            if line.starts_with("#EXTINF:") {
                let (header, name) = line
                    .split_once(',')
                    .ok_or_else(|| "Invalid EXTINF line".to_string())?;

                let mut attributes = HashMap::new();

                for key in ["tvg-id", "tvg-name", "tvg-logo", "group-title"] {
                    if let Some(value) = Self::attribute(header, key) {
                        attributes.insert(key.to_string(), value);
                    }
                }

                let group = attributes.get("group-title").cloned();

                pending = Some((name.trim().to_string(), group, attributes));
            } else if !line.starts_with('#') {
                if let Some((name, group, attributes)) = pending.take() {
                    channels.push(Channel {
                        name,
                        url: line.to_string(),
                        group,
                        attributes,
                    });
                }
            }
        }

        Ok(channels)
    }

    fn attribute(input: &str, key: &str) -> Option<String> {
        let needle = format!("{key}=\"");
        let start = input.find(&needle)? + needle.len();
        let remaining = &input[start..];
        let end = remaining.find('"')?;

        Some(remaining[..end].to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_channel() {
        let input = "#EXTM3U\n#EXTINF:-1 tvg-id=\"news\" group-title=\"News\",News Channel\nhttps://example.com/news.m3u8";

        let channels = M3uParser::parse(input).unwrap();

        assert_eq!(channels.len(), 1);
        assert_eq!(channels[0].name, "News Channel");
        assert_eq!(channels[0].group.as_deref(), Some("News"));
    }

    #[test]
    fn parses_multiple_channels() {
        let input =
            "#EXTM3U\n#EXTINF:-1,A\nhttps://example.com/a\n#EXTINF:-1,B\nhttps://example.com/b";

        assert_eq!(M3uParser::parse(input).unwrap().len(), 2);
    }

    #[test]
    fn ignores_comments() {
        let input = "#EXTM3U\n# Comment\n#EXTINF:-1,A\nhttps://example.com/a";

        assert_eq!(M3uParser::parse(input).unwrap().len(), 1);
    }

    #[test]
    fn rejects_invalid_extinf() {
        assert!(M3uParser::parse("#EXTINF:-1").is_err());
    }
}
