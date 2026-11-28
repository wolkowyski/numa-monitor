//! Gráficos de historial de RAM y CPU por nodo.

use std::collections::VecDeque;

use eframe::egui::{RichText, Ui};
use egui_plot::{Legend, Line, Plot};

use super::settings::HISTORY_WINDOWS;
use super::theme::node_color;

use crate::history::{History, Point};
use crate::i18n::Texts;
use crate::model::Topology;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Mem,
    Cpu,
}

/// Puntos `[segundos relativos a ahora (≤ 0), %]` dentro de la ventana, sin los valores `None`.
pub fn plot_points(
    series: &VecDeque<Point>,
    now: f64,
    window: f64,
    metric: Metric,
) -> Vec<[f64; 2]> {
    series
        .iter()
        .filter(|p| now - p.t <= window)
        .filter_map(|p| {
            let v = match metric {
                Metric::Mem => p.mem_pct,
                Metric::Cpu => p.cpu_pct,
            }?;
            Some([p.t - now, v as f64])
        })
        .collect()
}

fn now_of(h: &History) -> f64 {
    h.nodes()
        .iter()
        .filter_map(|&n| h.series(n).back().map(|p| p.t))
        .fold(0.0, f64::max)
}

fn chart(
    ui: &mut Ui,
    id: &str,
    topo: &Topology,
    h: &History,
    window: f64,
    metric: Metric,
    height: f32,
) {
    let now = now_of(h);
    let plot = Plot::new(id)
        .height(height)
        .include_y(0.0)
        .include_y(100.0)
        .include_x(-window)
        .include_x(0.0)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .show_x(false)
        .legend(Legend::default());
    plot.show(ui, |p| {
        for node in &topo.nodes {
            let pts = plot_points(h.series(node.id), now, window, metric);
            if pts.is_empty() {
                continue;
            }
            p.line(
                Line::new(format!("{} {}", node_label(metric), node.id), pts)
                    .color(node_color(node.id))
                    .width(2.0),
            );
        }
    });
}

fn node_label(metric: Metric) -> &'static str {
    match metric {
        Metric::Mem => "RAM",
        Metric::Cpu => "CPU",
    }
}

/// Gráfico chico de RAM para la pestaña Resumen (últimos 2 minutos).
pub fn short_chart(ui: &mut Ui, t: &Texts, topo: &Topology, h: &History, height: f32) {
    ui.label(RichText::new(t.chart_mem).strong());
    if h.nodes().iter().all(|&n| h.series(n).len() < 2) {
        ui.label(RichText::new(t.collecting).weak());
        return;
    }
    chart(ui, "short_mem", topo, h, 120.0, Metric::Mem, height);
}

/// Pestaña Historial: RAM y CPU, con la ventana elegida.
pub fn full_chart(ui: &mut Ui, t: &Texts, topo: &Topology, h: &History, window_secs: &mut u32) {
    ui.horizontal(|ui| {
        ui.label(t.chart_show);
        for s in HISTORY_WINDOWS {
            ui.selectable_value(
                window_secs,
                s,
                t.minutes_n.replace("{n}", &(s / 60).to_string()),
            );
        }
    });
    let window = *window_secs as f64;
    let height = ((ui.available_height() - 80.0) / 2.0).max(140.0);
    ui.label(RichText::new(t.chart_mem).strong());
    chart(ui, "full_mem", topo, h, window, Metric::Mem, height);
    ui.add_space(8.0);
    ui.label(RichText::new(t.chart_cpu).strong());
    let with_cpus = Topology {
        nodes: topo
            .nodes
            .iter()
            .filter(|n| !n.cpus.is_empty())
            .cloned()
            .collect(),
        ..topo.clone()
    };
    chart(ui, "full_cpu", &with_cpus, h, window, Metric::Cpu, height);
    ui.label(RichText::new(t.chart_x).weak().small());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series() -> VecDeque<Point> {
        (0..10)
            .map(|i| Point {
                t: i as f64,
                mem_pct: Some(i as f32 * 10.0),
                cpu_pct: if i % 3 == 0 { None } else { Some(5.0) },
            })
            .collect()
    }

    #[test]
    fn puntos_relativos_y_en_ventana() {
        let p = plot_points(&series(), 9.0, 4.0, Metric::Mem);
        assert_eq!(
            p,
            vec![
                [-4.0, 50.0],
                [-3.0, 60.0],
                [-2.0, 70.0],
                [-1.0, 80.0],
                [0.0, 90.0]
            ]
        );
    }

    #[test]
    fn saltea_valores_none() {
        let p = plot_points(&series(), 9.0, 100.0, Metric::Cpu);
        assert_eq!(p.len(), 6);
        assert!(p.iter().all(|[_, y]| *y == 5.0));
    }

    #[test]
    fn serie_vacia() {
        assert!(plot_points(&VecDeque::new(), 0.0, 60.0, Metric::Mem).is_empty());
    }
}
