//! Settings kept between sessions.

use std::path::PathBuf;

use eframe::egui::{self, ThemePreference};
use serde::{Deserialize, Deserializer, Serialize};

use crate::i18n::Lang;

/// Update intervals on offer, in ms.
pub const INTERVALS_MS: [u64; 4] = [500, 1000, 2000, 5000];
/// Windows of the history chart, in seconds.
pub const HISTORY_WINDOWS: [u32; 4] = [120, 300, 600, 3600];

/// How the first tab shows the nodes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodesView {
    /// Chips and traces, with the channels.
    #[default]
    Board,
    /// A card per node with bars, as in version 1.
    Cards,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeColors {
    /// Gold and blue, as in the logo.
    #[default]
    Original,
    /// The ones of the Task Manager.
    Windows,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `None` = language of the system.
    pub lang: Option<Lang>,
    pub theme: ThemePreference,
    /// The theme, as version 1 saved it. Only read, never written.
    #[serde(skip_serializing, deserialize_with = "present")]
    pub dark: Option<bool>,
    pub node_colors: NodeColors,
    pub nodes_view: NodesView,
    /// Everything there is to say about each node, always in sight.
    pub details: bool,
    /// Chosen with Ctrl and + or -. The size of the window has its own share on top of it.
    pub zoom: f32,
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
            dark: None,
            node_colors: NodeColors::default(),
            nodes_view: NodesView::default(),
            details: false,
            zoom: 1.0,
            interval_ms: 1000,
            always_on_top: false,
            csv_dir: crate::csv_log::default_dir(),
            history_secs: HISTORY_WINDOWS[0],
            mini: false,
            full_size: super::FULL_SIZE,
        }
    }
}

/// The settings file needs this to read a plain `true` into an `Option`.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
    bool::deserialize(d).map(Some)
}

impl Settings {
    /// Fixes values that are not on offer (from an older version, for example).
    pub fn sanitized(mut self) -> Self {
        let d = Self::default();
        match self.dark.take() {
            Some(true) => self.theme = ThemePreference::Dark,
            Some(false) => self.theme = ThemePreference::Light,
            None => {}
        }
        self.zoom = self.zoom.clamp(0.5, 3.0);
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

    /// The settings file, without the file.
    #[derive(Default)]
    struct Memory(std::collections::HashMap<String, String>);

    impl eframe::Storage for Memory {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    #[test]
    fn settings_of_version_1_are_still_read() {
        for (dark, theme) in [
            (true, ThemePreference::Dark),
            (false, ThemePreference::Light),
        ] {
            let mut file = Memory::default();
            let saved = format!(
                r#"(lang:Some(En),dark:{dark},interval_ms:2000,always_on_top:true,csv_dir:"logs",history_secs:300)"#
            );
            eframe::Storage::set_string(&mut file, "s", saved);
            let read: Settings = eframe::get_value(&file, "s").unwrap();
            let read = read.sanitized();
            let expected = Settings {
                lang: Some(Lang::En),
                theme,
                interval_ms: 2000,
                always_on_top: true,
                csv_dir: "logs".into(),
                history_secs: 300,
                ..Settings::default()
            };
            assert_eq!(read, expected);
            // From then on it is a theme like any other.
            eframe::set_value(&mut file, "s", &read);
            assert_eq!(eframe::get_value(&file, "s"), Some(expected));
        }
    }
}
