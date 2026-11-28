//! Colores de la interfaz.

use eframe::egui::{self, Color32};

/// Color fijo de cada nodo (se repite cada 8), igual en todas las vistas.
pub fn node_color(id: u32) -> Color32 {
    const PALETTE: [Color32; 8] = [
        Color32::from_rgb(0x4C, 0x9A, 0xFF), // azul
        Color32::from_rgb(0xF2, 0x8C, 0x28), // naranja
        Color32::from_rgb(0x3D, 0xC4, 0x8B), // verde agua
        Color32::from_rgb(0xD9, 0x5D, 0xB0), // rosa
        Color32::from_rgb(0xB0, 0x8B, 0xF5), // violeta
        Color32::from_rgb(0xE5, 0xC0, 0x3B), // amarillo
        Color32::from_rgb(0x5B, 0xC8, 0xD9), // celeste
        Color32::from_rgb(0xE0, 0x5A, 0x4F), // coral
    ];
    PALETTE[(id % 8) as usize]
}

/// Uso 0–100 % → gris (sin carga) → verde → ámbar → rojo.
pub fn heat(pct: f32) -> Color32 {
    let p = if pct.is_nan() {
        0.0
    } else {
        pct.clamp(0.0, 100.0)
    } / 100.0;
    // Puntos de la escala: gris, verde, ámbar, rojo.
    const STOPS: [(f32, [f32; 3]); 4] = [
        (0.0, [110.0, 112.0, 118.0]),
        (0.3, [62.0, 180.0, 110.0]),
        (0.65, [232.0, 170.0, 40.0]),
        (1.0, [222.0, 60.0, 50.0]),
    ];
    let i = STOPS
        .iter()
        .rposition(|(t, _)| *t <= p)
        .unwrap_or(0)
        .min(STOPS.len() - 2);
    let (t0, a) = STOPS[i];
    let (t1, b) = STOPS[i + 1];
    let k = ((p - t0) / (t1 - t0)).clamp(0.0, 1.0);
    let mix = |j: usize| (a[j] + (b[j] - a[j]) * k).round() as u8;
    Color32::from_rgb(mix(0), mix(1), mix(2))
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    ctx.set_theme(if dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
}

/// Fondo y color de borde/texto de la franja del veredicto.
pub fn level_colors(level: crate::verdict::Level, dark: bool) -> (Color32, Color32) {
    use crate::verdict::Level;
    match (level, dark) {
        (Level::Ok, true) => (
            Color32::from_rgb(0x14, 0x33, 0x24),
            Color32::from_rgb(0x6F, 0xD9, 0x9C),
        ),
        (Level::Ok, false) => (
            Color32::from_rgb(0xE3, 0xF6, 0xEA),
            Color32::from_rgb(0x1B, 0x6E, 0x3E),
        ),
        (Level::Info, true) => (
            Color32::from_rgb(0x15, 0x2A, 0x45),
            Color32::from_rgb(0x8C, 0xBF, 0xFF),
        ),
        (Level::Info, false) => (
            Color32::from_rgb(0xE6, 0xF0, 0xFC),
            Color32::from_rgb(0x1D, 0x4F, 0x91),
        ),
        (Level::Warn, true) => (
            Color32::from_rgb(0x40, 0x2C, 0x0C),
            Color32::from_rgb(0xF5, 0xC2, 0x5B),
        ),
        (Level::Warn, false) => (
            Color32::from_rgb(0xFC, 0xF1, 0xDC),
            Color32::from_rgb(0x85, 0x55, 0x08),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colores_de_nodo_distintos_y_ciclicos() {
        let cols: Vec<Color32> = (0..8).map(node_color).collect();
        for i in 0..8 {
            for j in i + 1..8 {
                assert_ne!(cols[i], cols[j]);
            }
        }
        assert_eq!(node_color(8), node_color(0));
        assert_eq!(node_color(13), node_color(5));
    }

    #[test]
    fn calor_de_frio_a_caliente() {
        let (lo, hi) = (heat(0.0), heat(100.0));
        assert!(hi.r() > hi.g() && hi.r() > 180, "100 % es rojo: {hi:?}");
        assert!(
            (lo.r() as i32 - lo.g() as i32).abs() < 30,
            "0 % es gris: {lo:?}"
        );
        let mid = heat(40.0);
        assert!(mid.g() > mid.b(), "40 % es verdoso: {mid:?}");
        assert_eq!(heat(-5.0), heat(0.0));
        assert_eq!(heat(250.0), heat(100.0));
        assert_eq!(heat(f32::NAN), heat(0.0));
    }
}
