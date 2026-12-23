//! XMLTV EPG parsing (std-only scanner; handles the common subset:
//! `<channel id><display-name>` and `<programme start stop channel>`).

use crate::model::EpgProgram;
use std::collections::HashMap;

fn unescape_xml(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    for quote in ['"', '\''] {
        let needle = format!("{key}={quote}");
        if let Some(start) = tag.find(&needle) {
            let rest = &tag[start + needle.len()..];
            if let Some(end) = rest.find(quote) {
                return Some(&rest[..end]);
            }
        }
    }
    None
}

fn inner_text(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = block.find(&open)?;
    let after_open = block[start..].find('>')? + start + 1;
    let close = format!("</{tag}>");
    let end = block[after_open..].find(&close)? + after_open;
    let text = block[after_open..end].trim();
    // Strip CDATA wrapper if present.
    let text = text
        .strip_prefix("<![CDATA[")
        .and_then(|t| t.strip_suffix("]]>"))
        .unwrap_or(text);
    Some(unescape_xml(text.trim()))
}

/// Parse an XMLTV timestamp `YYYYMMDDHHMMSS +0800` into Unix seconds.
pub fn parse_xmltv_time(s: &str) -> Option<i64> {
    let s = s.trim();
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() < 14 {
        return None;
    }
    let year: i64 = digits[0..4].parse().ok()?;
    let month: i64 = digits[4..6].parse().ok()?;
    let day: i64 = digits[6..8].parse().ok()?;
    let hour: i64 = digits[8..10].parse().ok()?;
    let min: i64 = digits[10..12].parse().ok()?;
    let sec: i64 = digits[12..14].parse().ok()?;

    // Timezone offset, e.g. " +0800" / " -0530"; absent means UTC.
    let mut offset_secs: i64 = 0;
    if let Some(tz) = s[14..].trim().strip_prefix(['+', '-']) {
        let sign = if s[14..].trim().starts_with('-') {
            -1
        } else {
            1
        };
        if tz.len() >= 4 {
            let th: i64 = tz[0..2].parse().unwrap_or(0);
            let tm: i64 = tz[2..4].parse().unwrap_or(0);
            offset_secs = sign * (th * 3600 + tm * 60);
        }
    }

    // Days since Unix epoch via civil calendar algorithm (Howard Hinnant).
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + hour * 3600 + min * 60 + sec - offset_secs)
}

/// Channel id -> display name.
pub fn parse_channel_names(xml: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<channel ") {
        let block_start = start;
        let Some(end) = rest[block_start..].find("</channel>") else {
            break;
        };
        let block = &rest[block_start..block_start + end];
        if let Some(id) = attr(block, "id") {
            if let Some(name) = inner_text(block, "display-name") {
                map.insert(id.to_string(), name);
            }
        }
        rest = &rest[block_start + end + 10..];
    }
    map
}

pub fn parse_programmes(xml: &str) -> Vec<EpgProgram> {
    let mut programmes = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<programme ") {
        let Some(end) = rest[start..].find("</programme>") else {
            break;
        };
        let block = &rest[start..start + end];
        let tag_end = block.find('>').unwrap_or(block.len());
        let tag = &block[..tag_end];
        if let (Some(channel), Some(start_s), Some(stop_s)) =
            (attr(tag, "channel"), attr(tag, "start"), attr(tag, "stop"))
        {
            if let (Some(start_unix), Some(stop_unix)) =
                (parse_xmltv_time(start_s), parse_xmltv_time(stop_s))
            {
                programmes.push(EpgProgram {
                    channel_id: channel.to_string(),
                    title: inner_text(block, "title").unwrap_or_default(),
                    description: inner_text(block, "desc"),
                    start_unix,
                    stop_unix,
                });
            }
        }
        rest = &rest[start + end + 12..];
    }
    programmes
}

/// Programmes for one channel, sorted by start time.
pub fn programmes_for<'a>(all: &'a [EpgProgram], channel_id: &str) -> Vec<&'a EpgProgram> {
    let mut list: Vec<&EpgProgram> = all.iter().filter(|p| p.channel_id == channel_id).collect();
    list.sort_by_key(|p| p.start_unix);
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_time_with_timezone() {
        // 2026-12-23 20:00:00 +0800 == 2026-12-23 12:00:00 UTC
        assert_eq!(
            parse_xmltv_time("20261223200000 +0800"),
            parse_xmltv_time("20261223120000 +0000")
        );
        assert_eq!(parse_xmltv_time("19700101080000 +0800"), Some(0));
    }

    #[test]
    fn parses_channels_and_programmes() {
        let xml = r#"<tv>
          <channel id="cctv1"><display-name>CCTV-1</display-name></channel>
          <programme start="20261223200000 +0800" stop="20261223210000 +0800" channel="cctv1">
            <title>新闻联播</title><desc>晚间新闻</desc>
          </programme>
        </tv>"#;
        let names = parse_channel_names(xml);
        assert_eq!(names.get("cctv1").map(|s| s.as_str()), Some("CCTV-1"));
        let progs = parse_programmes(xml);
        assert_eq!(progs.len(), 1);
        assert_eq!(progs[0].title, "新闻联播");
        assert!(progs[0].is_live_at(progs[0].start_unix + 60));
    }
}
