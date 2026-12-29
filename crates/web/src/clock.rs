//! Mission time as people write it.

use hotwash_plugin_api::view_core::MissionTime;

/// `h:mm:ss`.
#[must_use]
pub fn clock(t: MissionTime) -> String {
    let seconds = t.ms() / 1000;
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours}:{minutes:02}:{:02}", seconds % 60)
}
