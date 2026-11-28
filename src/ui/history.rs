//! Gráficos de historial (se completa en la Task 11).

use eframe::egui::Ui;

use crate::history::History;
use crate::i18n::Texts;
use crate::model::Topology;

pub fn short_chart(ui: &mut Ui, t: &Texts, topo: &Topology, h: &History, height: f32) {
    let _ = (ui, t, topo, h, height);
}

pub fn full_chart(ui: &mut Ui, t: &Texts, topo: &Topology, h: &History, window_secs: &mut u32) {
    let _ = (ui, t, topo, h, window_secs);
}
