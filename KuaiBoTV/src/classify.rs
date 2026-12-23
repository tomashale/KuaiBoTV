//! Channel classification helpers: overseas auto-grouping and protected
//! (adult) category detection, applied at import time.

use crate::model::Channel;

pub const GROUP_OVERSEAS: &str = "海外频道";
pub const GROUP_ADULT: &str = "成人频道";

const ADULT_KEYWORDS: &[&str] = &["成人", "情色", "色情", "限制级", "adult", "xxx", "18+"];
const OVERSEAS_CN_KEYWORDS: &[&str] = &["海外", "国际", "国外", "境外"];
/// Brands matched as standalone tokens, case-sensitive (short tokens).
const OVERSEAS_BRANDS_EXACT: &[&str] = &[
    "CNN", "BBC", "HBO", "ESPN", "FOX", "ABC", "CBS", "NBC", "NHK", "KBS", "TVB", "DW", "AXN",
    "MTV", "CNBC", "DAZN",
];
/// Brands matched as standalone tokens, case-insensitive.
const OVERSEAS_BRANDS_CI: &[&str] = &[
    "Discovery",
    "National Geographic",
    "Sky",
    "Astro",
    "Al Jazeera",
    "Euronews",
    "France 24",
    "Bloomberg",
    "Animal Planet",
    "Cartoon Network",
    "Nickelodeon",
    "Eurosport",
    "beIN",
    "Cinemax",
    "Star Movies",
    "Warner TV",
];
/// Domestic markers that veto overseas classification.
const DOMESTIC_MARKERS: &[&str] = &[
    "CCTV",
    "CGTN",
    "央视",
    "中央电视",
    "卫视",
    "地方台",
    "中国教育",
    "CETV",
];

fn contains_standalone(text: &str, brand: &str, case_insensitive: bool) -> bool {
    let hay = if case_insensitive {
        text.to_lowercase()
    } else {
        text.to_string()
    };
    let needle = if case_insensitive {
        brand.to_lowercase()
    } else {
        brand.to_string()
    };
    let bytes = hay.as_bytes();
    let mut start = 0;
    while let Some(pos) = hay[start..].find(&needle) {
        let i = start + pos;
        let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphabetic();
        let after = i + needle.len();
        let after_ok = after >= bytes.len() || !bytes[after].is_ascii_alphabetic();
        if before_ok && after_ok {
            return true;
        }
        start = i + 1;
    }
    false
}

pub fn is_adult_text(text: &str) -> bool {
    let lower = text.to_lowercase();
    ADULT_KEYWORDS
        .iter()
        .any(|kw| lower.contains(&kw.to_lowercase()))
}

pub fn is_overseas_text(text: &str) -> bool {
    if DOMESTIC_MARKERS.iter().any(|m| text.contains(m)) {
        return false;
    }
    if OVERSEAS_CN_KEYWORDS.iter().any(|kw| text.contains(kw)) {
        return true;
    }
    OVERSEAS_BRANDS_EXACT
        .iter()
        .any(|b| contains_standalone(text, b, false))
        || OVERSEAS_BRANDS_CI
            .iter()
            .any(|b| contains_standalone(text, b, true))
}

/// Re-group a channel at import: adult wins over overseas.
pub fn classify(channel: &mut Channel, overseas_enabled: bool) {
    let text = format!("{} {}", channel.group, channel.name);
    if is_adult_text(&text) {
        channel.group = GROUP_ADULT.to_string();
    } else if overseas_enabled && is_overseas_text(&text) {
        channel.group = GROUP_OVERSEAS.to_string();
    }
}

pub fn classify_all(channels: &mut [Channel], overseas_enabled: bool) {
    for ch in channels.iter_mut() {
        classify(ch, overseas_enabled);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overseas_detection() {
        assert!(is_overseas_text("CNN International"));
        assert!(is_overseas_text("BBC News"));
        assert!(is_overseas_text("discovery channel"));
        assert!(!is_overseas_text("CCTV-1 综合"));
        assert!(!is_overseas_text("湖南卫视"));
        assert!(!is_overseas_text("Skyline TV"));
    }

    #[test]
    fn adult_wins_over_overseas() {
        let mut ch = Channel::new("HBO 成人", "电影");
        classify(&mut ch, true);
        assert_eq!(ch.group, GROUP_ADULT);
    }
}
