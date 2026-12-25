//! Settings kept between sessions.

use std::path::PathBuf;

use eframe::egui::{self, ThemePreference};
use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

/// Update intervals on offer, in ms.
pub const INTERVALS_MS: [u64; 4] = [500, 1000, 2000, 5000];
/// Windows of the history chart, in seconds.
pub const HISTORY_WINDOWS: [u32; 3] = [120, 600, 3600];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `None` = language of the system.
    pub lang: Option<Lang>,
    pub theme: ThemePreference,
    pub interval_ms: u64,
    pub always_on_top: bool,
    pub csv_dir: PathBuf,
    pub history_secs: u32,
    /// The small window, with only the nodes.
    pub mini: bool,
    /// Size to go back to from the mini view.
    pub full_size: egui::Vec2,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: None,
            theme: ThemePreference::System,
            interval_ms: 1000,
            always_on_top: false,
            csv_dir: crate::csv_log::default_dir(),
            history_secs: HISTORY_WINDOWS[0],
            mini: false,
            full_size: super::FULL_SIZE,
        }
    }
}

impl Settings {
    /// Fixes values that are not on offer (from an older version, for example).
    pub fn sanitized(mut self) -> Self {
        let d = Self::default();
        if !INTERVALS_MS.contains(&self.interval_ms) {
            self.interval_ms = d.interval_ms;
        }
        if !HISTORY_WINDOWS.contains(&self.history_secs) {
            self.history_secs = d.history_secs;
        }
        if self.csv_dir.as_os_str().is_empty() {
            self.csv_dir = d.csv_dir;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odd_values_go_back_to_the_defaults() {
        let s = Settings {
            interval_ms: 7,
            history_secs: 99_999,
            csv_dir: PathBuf::new(),
            ..Settings::default()
        };
        assert_eq!(s.sanitized(), Settings::default());
        let ok = Settings {
            interval_ms: 500,
            history_secs: 600,
            ..Settings::default()
        };
        assert_eq!(ok.clone().sanitized(), ok);
    }

    #[test]
    fn settings_of_version_1_are_still_read() {
        let s: Settings =
            serde_json::from_str(r#"{"dark": false, "interval_ms": 2000, "history_secs": 300}"#)
                .unwrap();
        let s = s.sanitized();
        assert_eq!((s.interval_ms, s.history_secs), (2000, 120));
        assert_eq!(s.theme, ThemePreference::System);
    }
}
