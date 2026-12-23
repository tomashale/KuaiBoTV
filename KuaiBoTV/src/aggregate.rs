//! Multi-source aggregation: merge channel lists from several sources,
//! recognizing the same channel across sources and keeping every line.

use crate::model::Channel;
use std::collections::HashMap;

/// Merge `incoming` into `base`. Channels with the same normalized name
/// merge into one entry (lines appended, duplicates by URL dropped);
/// group/logo/tvg_id from the first occurrence win, filling gaps later.
pub fn merge_channels(base: Vec<Channel>, incoming: Vec<Channel>) -> Vec<Channel> {
    let mut merged: Vec<Channel> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();

    for ch in base.into_iter().chain(incoming) {
        let key = Channel::normalized_key(&ch.name);
        if let Some(&i) = index.get(&key) {
            let existing = &mut merged[i];
            if existing.logo.is_none() {
                existing.logo = ch.logo.clone();
            }
            if existing.tvg_id.is_none() {
                existing.tvg_id = ch.tvg_id.clone();
            }
            for line in ch.lines {
                if !existing.lines.iter().any(|l| l.url == line.url) {
                    existing.lines.push(line);
                }
            }
        } else {
            index.insert(key, merged.len());
            merged.push(ch);
        }
    }
    merged
}

/// Distinct group names in first-appearance order.
pub fn group_names(channels: &[Channel]) -> Vec<String> {
    let mut groups: Vec<String> = Vec::new();
    for ch in channels {
        if !groups.contains(&ch.group) {
            groups.push(ch.group.clone());
        }
    }
    groups
}

/// Channels in one group; `None` returns all.
pub fn filter_group<'a>(channels: &'a [Channel], group: Option<&str>) -> Vec<&'a Channel> {
    channels
        .iter()
        .filter(|ch| group.is_none_or(|g| ch.group == g))
        .collect()
}

/// Case-insensitive substring search over channel names.
pub fn search<'a>(channels: &'a [Channel], query: &str) -> Vec<&'a Channel> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return channels.iter().collect();
    }
    channels
        .iter()
        .filter(|ch| ch.name.to_lowercase().contains(&q))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ChannelLine;

    fn ch(name: &str, group: &str, url: &str, src: &str) -> Channel {
        let mut c = Channel::new(name, group);
        c.lines.push(ChannelLine::new(url, src));
        c
    }

    #[test]
    fn merges_same_channel_across_sources() {
        let a = vec![ch("CCTV-1 HD", "央视", "http://a/1.m3u8", "s1")];
        let b = vec![
            ch("cctv1", "央视", "http://b/1.m3u8", "s2"),
            ch("湖南卫视", "卫视", "http://b/hn.m3u8", "s2"),
        ];
        let merged = merge_channels(a, b);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].lines.len(), 2);
        assert_eq!(group_names(&merged), vec!["央视", "卫视"]);
    }

    #[test]
    fn drops_duplicate_urls() {
        let a = vec![ch("A", "G", "http://x/1.m3u8", "s1")];
        let b = vec![ch("A", "G", "http://x/1.m3u8", "s2")];
        assert_eq!(merge_channels(a, b)[0].lines.len(), 1);
    }
}
