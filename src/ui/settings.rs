//! Ajustes que se guardan entre sesiones.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

/// Intervalos de actualización disponibles, en ms.
pub const INTERVALS_MS: [u64; 4] = [500, 1000, 2000, 5000];
/// Ventanas del gráfico de historial, en segundos.
pub const HISTORY_WINDOWS: [u32; 3] = [120, 300, 600];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `None` = idioma del sistema.
    pub lang: Option<Lang>,
    pub dark: bool,
    pub interval_ms: u64,
    pub always_on_top: bool,
    pub csv_dir: PathBuf,
    pub history_secs: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: None,
            dark: true,
            interval_ms: 1000,
            always_on_top: false,
            csv_dir: crate::csv_log::default_dir(),
            history_secs: HISTORY_WINDOWS[0],
        }
    }
}

impl Settings {
    /// Corrige valores fuera de las opciones (por ejemplo, de una versión vieja).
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
    fn valores_por_defecto() {
        let s = Settings::default();
        assert_eq!(s.lang, None);
        assert!(s.dark);
        assert_eq!(s.interval_ms, 1000);
        assert!(!s.always_on_top);
        assert_eq!(s.history_secs, 120);
        assert!(s.csv_dir.ends_with("NumaMonitor"));
    }

    #[test]
    fn corrige_valores_raros() {
        let s = Settings {
            interval_ms: 7,
            history_secs: 99_999,
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(s.interval_ms, 1000);
        assert_eq!(s.history_secs, 120);
        let ok = Settings {
            interval_ms: 500,
            history_secs: 600,
            ..Settings::default()
        };
        assert_eq!(ok.clone().sanitized(), ok);
    }

    #[test]
    fn json_parcial_usa_defaults() {
        let s: Settings = serde_json::from_str(r#"{"dark": false}"#).unwrap();
        assert!(!s.dark);
        assert_eq!(s.interval_ms, 1000);
    }
}
