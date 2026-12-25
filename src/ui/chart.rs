//! Line chart of the nodes over time.

use std::collections::VecDeque;

use eframe::egui::{self, pos2, vec2, Align2, Pos2, Rect, Sense, Stroke, Ui};

use super::theme::{Palette, SMALL};
use super::widgets::{describe_drawing, small, text_at, title};
use crate::history::{History, Point};
use crate::i18n::Texts;
use crate::model::Topology;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Mem,
    Cpu,
}

impl Metric {
    fn of(self, p: &Point) -> Option<f32> {
        match self {
            Metric::Mem => p.mem_pct,
            Metric::Cpu => p.cpu_pct,
        }
    }
}

/// Lines of `(seconds ago, %)`, at most `steps` points in the window, with the highest value
/// of each step so that no peak is lost. A missing value cuts the line in two.
fn lines(
    series: &VecDeque<Point>,
    now: f64,
    window: f64,
    steps: usize,
    metric: Metric,
) -> Vec<Vec<(f32, f32)>> {
    let step = window / steps as f64;
    let mut out = vec![Vec::new()];
    let mut last_step = None;
    for p in series.iter().filter(|p| now - p.t <= window) {
        let line: &mut Vec<(f32, f32)> = out.last_mut().expect("starts with a line");
        let Some(value) = metric.of(p) else {
            if !line.is_empty() {
                out.push(Vec::new());
            }
            continue;
        };
        let ago = (now - p.t) as f32;
        // Steps count from the start of the app, so they do not slide with every sample.
        let this_step = Some((p.t / step) as u64);
        match line.last_mut() {
            Some(last) if this_step == last_step => *last = (ago, last.1.max(value)),
            _ => line.push((ago, value)),
        }
        last_step = this_step;
    }
    out.retain(|l| !l.is_empty());
    out
}

/// `90` → `1:30`.
fn clock(secs: f32) -> String {
    let secs = secs.round() as u32;
    format!("{}:{:02}", secs / 60, secs % 60)
}

pub fn show(
    ui: &mut Ui,
    t: &Texts,
    topo: &Topology,
    history: &History,
    metric: Metric,
    window: u32,
    height: f32,
) {
    let name = match metric {
        Metric::Mem => t.chart_mem,
        Metric::Cpu => t.chart_cpu,
    };
    title(ui, name);
    let nodes: Vec<u32> = topo
        .nodes
        .iter()
        .filter(|n| match metric {
            Metric::Mem => n.has_memory,
            Metric::Cpu => !n.cpus.is_empty(),
        })
        .map(|n| n.id)
        .collect();
    if nodes.iter().all(|&n| history.series(n).len() < 2) {
        small(ui, t.collecting);
        return;
    }

    let p = Palette::of(ui);
    let (outer, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    // Left: the scale. Right: the name and value of each line. Below: the time.
    let plot = Rect::from_min_max(outer.min + vec2(44.0, 8.0), outer.max - vec2(118.0, 22.0));
    painter.rect_filled(plot, 2.0, p.board);
    let (window, now) = (window as f32, history.last_t());
    let at = |ago: f32, pct: f32| {
        pos2(
            plot.right() - ago / window * plot.width(),
            plot.bottom() - pct / 100.0 * plot.height(),
        )
    };
    let grid = Stroke::new(1.0, p.line);
    for pct in [0.0, 50.0, 100.0] {
        let y = at(0.0, pct).y;
        painter.hline(plot.x_range(), y, grid);
        let label = format!("{pct:.0} %");
        text_at(
            ui,
            pos2(plot.left() - 8.0, y),
            Align2::RIGHT_CENTER,
            &label,
            SMALL,
            p.silk_dim,
        );
    }
    for quarter in 0..=4 {
        let ago = window * quarter as f32 / 4.0;
        let x = at(ago, 0.0).x;
        let label = if quarter == 0 {
            t.chart_now.to_string()
        } else {
            format!("-{}", clock(ago))
        };
        text_at(
            ui,
            pos2(x, plot.bottom() + 6.0),
            Align2::CENTER_TOP,
            &label,
            SMALL,
            p.silk_dim,
        );
    }

    let clip = painter.with_clip_rect(plot.expand(2.0));
    let steps = plot.width().max(1.0) as usize;
    let mut ends: Vec<(u32, f32, f32)> = Vec::new();
    for &id in &nodes {
        for line in lines(history.series(id), now, f64::from(window), steps, metric) {
            let points: Vec<Pos2> = line.iter().map(|&(ago, v)| at(ago, v)).collect();
            if let [one] = points[..] {
                clip.circle_filled(one, 2.0, p.node(id));
            } else {
                clip.add(egui::Shape::line(points, Stroke::new(2.0, p.node(id))));
            }
        }
        if let Some(v) = history.series(id).back().and_then(|p| metric.of(p)) {
            ends.push((id, v, at(0.0, v).y));
        }
    }

    // The labels of the lines, pushed apart when they would overlap.
    ends.sort_by(|a, b| a.2.total_cmp(&b.2));
    let mut free = plot.top() - 8.0;
    let mut words = Vec::new();
    for (id, value, y) in ends {
        let y = y.max(free + 16.0);
        free = y;
        let square = Rect::from_center_size(pos2(plot.right() + 14.0, y), vec2(9.0, 9.0));
        painter.rect_filled(square, 2.0, p.node(id));
        let label = format!("{} {id}: {value:.0} %", t.label_node);
        text_at(
            ui,
            pos2(plot.right() + 24.0, y),
            Align2::LEFT_CENTER,
            &label,
            SMALL,
            p.silk,
        );
        words.push(label);
    }
    describe_drawing(&response, &format!("{name}. {}", words.join(", ")));

    // Under the pointer: a vertical line and the value of each node at that time.
    let Some(pointer) = response.hover_pos().filter(|pos| plot.contains(*pos)) else {
        return;
    };
    let ago = (plot.right() - pointer.x) / plot.width() * window;
    painter.vline(pointer.x, plot.y_range(), Stroke::new(1.0, p.silk_dim));
    let mut tip = vec![t.chart_ago.replace("{t}", &clock(ago))];
    for &id in &nodes {
        let target = now - f64::from(ago);
        let nearest = history
            .series(id)
            .iter()
            .min_by(|a, b| (a.t - target).abs().total_cmp(&(b.t - target).abs()));
        // Before the first sample there is nothing to show.
        let slack = f64::from(window) / 40.0;
        if let Some(point) = nearest.filter(|n| (n.t - target).abs() <= slack) {
            if let Some(value) = metric.of(point) {
                painter.circle_filled(at(ago, value), 4.0, p.node(id));
                tip.push(format!("{} {id}: {value:.0} %", t.label_node));
            }
        }
    }
    if tip.len() > 1 {
        response.on_hover_text_at_pointer(tip.join("\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(values: &[Option<f32>]) -> VecDeque<Point> {
        (0..)
            .zip(values)
            .map(|(t, &cpu_pct)| Point {
                t: f64::from(t),
                mem_pct: Some(t as f32 * 10.0),
                cpu_pct,
            })
            .collect()
    }

    #[test]
    fn keeps_what_is_inside_the_window() {
        let s = series(&[None; 10]);
        assert_eq!(
            lines(&s, 9.0, 3.0, 1000, Metric::Mem),
            [vec![(3.0, 60.0), (2.0, 70.0), (1.0, 80.0), (0.0, 90.0)]]
        );
        assert!(lines(&VecDeque::new(), 0.0, 60.0, 100, Metric::Mem).is_empty());
    }

    #[test]
    fn missing_values_cut_the_line() {
        let s = series(&[None, Some(1.0), Some(2.0), None, None, Some(3.0)]);
        assert_eq!(
            lines(&s, 5.0, 60.0, 1000, Metric::Cpu),
            [vec![(4.0, 1.0), (3.0, 2.0)], vec![(0.0, 3.0)]]
        );
    }

    #[test]
    fn fewer_points_never_lose_a_peak() {
        let mut values = vec![Some(5.0); 1000];
        values[503] = Some(99.0);
        let l = lines(&series(&values), 999.0, 1000.0, 50, Metric::Cpu);
        assert_eq!(l.len(), 1);
        assert!(l[0].len() <= 51, "{}", l[0].len());
        assert!(l[0].iter().any(|&(_, v)| v == 99.0));
    }

    #[test]
    fn clock_format() {
        assert_eq!(clock(90.0), "1:30");
        assert_eq!(clock(3600.0), "60:00");
    }
}
