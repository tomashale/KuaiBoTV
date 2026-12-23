//! M3U / M3U8 playlist and plain-text (`name,url` + `#genre#`) parsing.

use crate::model::{Channel, ChannelLine};

fn attr<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key}=\"");
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

/// Parse an M3U playlist. Handles `#EXTINF` attributes (`tvg-id`,
/// `tvg-logo`, `group-title`), `#EXTGRP`, and bare URL lines.
pub fn parse_m3u(text: &str, source_id: &str) -> Vec<Channel> {
    let mut channels = Vec::new();
    let mut pending: Option<Channel> = None;
    let mut current_group = String::from("未分类");

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(extinf) = line.strip_prefix("#EXTINF") {
            let name = extinf
                .rsplit(',')
                .next()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("未知频道");
            let group = attr(extinf, "group-title")
                .filter(|g| !g.is_empty())
                .unwrap_or(&current_group);
            let mut ch = Channel::new(name, group);
            ch.logo = attr(extinf, "tvg-logo").map(|s| s.to_string());
            ch.tvg_id = attr(extinf, "tvg-id").map(|s| s.to_string());
            pending = Some(ch);
        } else if let Some(group) = line.strip_prefix("#EXTGRP:") {
            current_group = group.trim().to_string();
        } else if line.starts_with('#') {
            continue;
        } else {
            // URL line
            let mut ch = pending
                .take()
                .unwrap_or_else(|| Channel::new("未知频道", current_group.clone()));
            ch.lines.push(ChannelLine::new(line, source_id));
            channels.push(ch);
        }
    }
    channels
}

/// Parse the common Chinese TXT playlist format:
/// `分组名,#genre#` starts a group, `频道名,http://...` adds a channel.
/// Lines whose URL part contains `$` annotations keep only the URL part.
pub fn parse_txt(text: &str, source_id: &str) -> Vec<Channel> {
    let mut channels = Vec::new();
    let mut current_group = String::from("未分类");
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let Some((name, rest)) = line.split_once(',') else {
            continue;
        };
        let name = name.trim();
        let rest = rest.trim();
        if rest == "#genre#" {
            current_group = name.to_string();
            continue;
        }
        let url = rest.split('$').next().unwrap_or(rest).trim();
        if url.starts_with("http://") || url.starts_with("https://") {
            let mut ch = Channel::new(name, current_group.clone());
            ch.lines.push(ChannelLine::new(url, source_id));
            channels.push(ch);
        }
    }
    channels
}

/// Auto-detect M3U vs TXT by content.
pub fn parse_playlist(text: &str, source_id: &str) -> Vec<Channel> {
    if text.contains("#EXTM3U") || text.contains("#EXTINF") {
        parse_m3u(text, source_id)
    } else {
        parse_txt(text, source_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_extinf_attributes() {
        let text = "#EXTM3U\n#EXTINF:-1 tvg-id=\"cctv1\" tvg-logo=\"http://x/1.png\" group-title=\"央视\",CCTV-1\nhttp://x/cctv1.m3u8\n";
        let chs = parse_m3u(text, "s1");
        assert_eq!(chs.len(), 1);
        assert_eq!(chs[0].name, "CCTV-1");
        assert_eq!(chs[0].group, "央视");
        assert_eq!(chs[0].tvg_id.as_deref(), Some("cctv1"));
        assert_eq!(chs[0].lines[0].source_id, "s1");
    }

    #[test]
    fn parses_txt_genre_format() {
        let text =
            "央视,#genre#\nCCTV-1,http://x/1.m3u8$线路1\n卫视,#genre#\n湖南卫视,http://x/hn.m3u8\n";
        let chs = parse_txt(text, "s2");
        assert_eq!(chs.len(), 2);
        assert_eq!(chs[0].group, "央视");
        assert_eq!(chs[0].lines[0].url, "http://x/1.m3u8");
        assert_eq!(chs[1].group, "卫视");
    }

    #[test]
    fn auto_detects_format() {
        assert_eq!(
            parse_playlist("#EXTM3U\n#EXTINF:-1,A\nhttp://x/a.m3u8", "s").len(),
            1
        );
        assert_eq!(parse_playlist("A,http://x/a.m3u8", "s").len(), 1);
    }
}
