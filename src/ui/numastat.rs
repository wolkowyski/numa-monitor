//! Estadísticas NUMA de Linux (se completa en la Task 11).

use eframe::egui::Ui;

use crate::i18n::Texts;
use crate::model::{Sample, Topology};

pub fn show(ui: &mut Ui, t: &Texts, topo: &Topology, s: &Sample) {
    let _ = (ui, t, topo, s);
}
