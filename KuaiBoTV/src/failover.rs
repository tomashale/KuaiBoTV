//! Automatic failover: when a line stalls/errors, rotate to the next
//! line of the same channel, preferring lines that worked before.

use crate::model::Channel;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineHealth {
    Unknown,
    Good,
    Bad,
}

/// Tracks per-URL health and picks the next line to try.
#[derive(Debug, Default)]
pub struct Failover {
    health: HashMap<String, LineHealth>,
    failures: HashMap<String, u32>,
}

impl Failover {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark_good(&mut self, url: &str) {
        self.health.insert(url.to_string(), LineHealth::Good);
        self.failures.remove(url);
    }

    pub fn mark_bad(&mut self, url: &str) {
        self.health.insert(url.to_string(), LineHealth::Bad);
        *self.failures.entry(url.to_string()).or_insert(0) += 1;
    }

    pub fn health(&self, url: &str) -> LineHealth {
        self.health.get(url).copied().unwrap_or(LineHealth::Unknown)
    }

    /// Index of the best starting line: first Good, else first Unknown,
    /// else 0. Returns None for a channel with no lines.
    pub fn best_line(&self, channel: &Channel) -> Option<usize> {
        if channel.lines.is_empty() {
            return None;
        }
        for wanted in [LineHealth::Good, LineHealth::Unknown] {
            if let Some(i) = channel
                .lines
                .iter()
                .position(|l| self.health(&l.url) == wanted)
            {
                return Some(i);
            }
        }
        Some(0)
    }

    /// Next line index after `current` fails, skipping lines already known
    /// Bad when alternatives exist. None when every line has been tried
    /// in this rotation (caller should surface an error / retry later).
    pub fn next_line(&self, channel: &Channel, current: usize) -> Option<usize> {
        let n = channel.lines.len();
        if n <= 1 {
            return None;
        }
        for step in 1..n {
            let i = (current + step) % n;
            if self.health(&channel.lines[i].url) != LineHealth::Bad {
                return Some(i);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ChannelLine;

    fn channel_with(urls: &[&str]) -> Channel {
        let mut ch = Channel::new("CCTV-1", "央视");
        for url in urls {
            ch.lines.push(ChannelLine::new(*url, "s"));
        }
        ch
    }

    #[test]
    fn rotates_past_bad_lines() {
        let ch = channel_with(&["http://a/1", "http://b/1", "http://c/1"]);
        let mut fo = Failover::new();
        assert_eq!(fo.best_line(&ch), Some(0));
        fo.mark_bad("http://a/1");
        assert_eq!(fo.next_line(&ch, 0), Some(1));
        fo.mark_bad("http://b/1");
        assert_eq!(fo.next_line(&ch, 1), Some(2));
        fo.mark_bad("http://c/1");
        assert_eq!(fo.next_line(&ch, 2), None);
        fo.mark_good("http://b/1");
        assert_eq!(fo.best_line(&ch), Some(1));
    }
}
