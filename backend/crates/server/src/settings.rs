//! The general settings an admin keeps for skali: its one timezone (ADR 0030).

use serde::Serialize;

/// The zone that applies until an admin sets one.
pub const DEFAULT_TIMEZONE: &str = "Europe/Stockholm";

#[derive(Debug, Serialize)]
pub struct Settings {
    pub timezone: String,
}

pub fn load() -> Settings {
    Settings {
        timezone: DEFAULT_TIMEZONE.to_string(),
    }
}
