//! KuaiBoTV shared core: data models, playlist/EPG parsing, multi-source
//! aggregation, automatic failover and category PIN protection.
//! Pure `std`, no external dependencies, so every platform shell
//! (Android, Apple, Windows) can embed it without version conflicts.

pub mod aggregate;
pub mod classify;
pub mod failover;
pub mod json;
pub mod m3u;
pub mod model;
pub mod pin;
pub mod xmltv;
pub mod xtream;

pub use model::{Channel, ChannelLine, EpgProgram, Source, StreamKind};

/// Compatibility API kept from the original skeleton (`core_smoke.rs`).
pub struct M3uParser;

impl M3uParser {
    pub fn parse(playlist: &str) -> Result<Vec<Channel>, String> {
        let channels = m3u::parse_playlist(playlist, "default");
        if channels.is_empty() {
            Err("no channels parsed".to_string())
        } else {
            Ok(channels)
        }
    }
}
