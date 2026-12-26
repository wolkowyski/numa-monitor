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

    let (outer, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let chart = Chart {
        // Left: the scale. Right: the name and value of each line. Below: the time.
        plot: Rect::from_min_max(outer.min + vec2(44.0, 8.0), outer.max - vec2(118.0, 22.0)),
        p: Palette::of(ui),
        window: window as f32,
        t,
        history,
        metric,
        nodes,
    };
    chart.grid(ui);
    chart.lines(ui);
    let values = chart.values(ui);
    describe_drawing(&response, &format!("{name}. {}", values.join(", ")));
    if let Some(pointer) = response.hover_pos().filter(|pos| chart.plot.contains(*pos)) {
        let tip = chart.under_pointer(ui, pointer.x);
        if tip.len() > 1 {
            response.on_hover_text_at_pointer(tip.join("\n"));
        }
    }
}

struct Chart<'a> {
    plot: Rect,
    p: &'a Palette,
    /// Seconds the chart covers.
    window: f32,
    t: &'a Texts,
    history: &'a History,
    metric: Metric,
    nodes: Vec<u32>,
}

impl Chart<'_> {
    /// Where a value goes: `ago` seconds before the last sample, at `pct` %.
    fn at(&self, ago: f32, pct: f32) -> Pos2 {
        pos2(
            self.plot.right() - ago / self.window * self.plot.width(),
            self.plot.bottom() - pct / 100.0 * self.plot.height(),
        )
    }

    fn label(&self, id: u32, value: f32) -> String {
        format!("{} {id}: {value:.0} %", self.t.label_node)
    }

    /// The background, the scale and the time.
    fn grid(&self, ui: &Ui) {
        let (plot, p) = (self.plot, self.p);
        ui.painter().rect_filled(plot, 2.0, p.panel);
        let write =
            |at: Pos2, align: Align2, label: &str| text_at(ui, at, align, label, SMALL, p.silk_dim);
        for pct in [0.0, 50.0, 100.0] {
            let y = self.at(0.0, pct).y;
            ui.painter()
                .hline(plot.x_range(), y, Stroke::new(1.0, p.line));
            write(
                pos2(plot.left() - 8.0, y),
                Align2::RIGHT_CENTER,
                &format!("{pct:.0} %"),
            );
        }
        for quarter in 0..=4 {
            let ago = self.window * quarter as f32 / 4.0;
            let label = if quarter == 0 {
                self.t.chart_now.to_string()
            } else {
                format!("-{}", clock(ago))
            };
            let x = self.at(ago, 0.0).x;
            ui.painter()
                .vline(x, plot.y_range(), Stroke::new(1.0, p.line));
            let below = pos2(x, plot.bottom() + 6.0);
            write(below, Align2::CENTER_TOP, &label);
        }
    }

    fn lines(&self, ui: &Ui) {
        let clip = ui.painter().with_clip_rect(self.plot.expand(2.0));
        let steps = self.plot.width().max(1.0) as usize;
        let (now, window) = (self.history.last_t(), f64::from(self.window));
        for &id in &self.nodes {
            let color = self.p.node(id);
            for line in lines(self.history.series(id), now, window, steps, self.metric) {
                let points: Vec<Pos2> = line.iter().map(|&(ago, v)| self.at(ago, v)).collect();
                if let [one] = points[..] {
                    clip.circle_filled(one, 2.0, color);
                } else {
                    clip.add(egui::Shape::line(points, Stroke::new(2.0, color)));
                }
            }
        }
    }

    /// The name and last value of each line, at its end. They are pushed apart when they would
    /// overlap. Returns what they say.
    fn values(&self, ui: &Ui) -> Vec<String> {
        let last = |id: u32| self.metric.of(self.history.series(id).back()?);
        let mut ends: Vec<(u32, f32)> = self
            .nodes
            .iter()
            .filter_map(|&id| Some((id, last(id)?)))
            .collect();
        ends.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut free = self.plot.top() - 8.0;
        let mut words = Vec::new();
        for (id, value) in ends {
            let y = self.at(0.0, value).y.max(free + 16.0);
            free = y;
            let square = Rect::from_center_size(pos2(self.plot.right() + 14.0, y), vec2(9.0, 9.0));
            ui.painter().rect_filled(square, 2.0, self.p.node(id));
            let (label, at) = (self.label(id, value), pos2(self.plot.right() + 24.0, y));
            text_at(ui, at, Align2::LEFT_CENTER, &label, SMALL, self.p.silk);
            words.push(label);
        }
        words
    }

    /// A vertical line under the pointer, and the time and the value of each node there.
    fn under_pointer(&self, ui: &Ui, x: f32) -> Vec<String> {
        let ago = (self.plot.right() - x) / self.plot.width() * self.window;
        ui.painter()
            .vline(x, self.plot.y_range(), Stroke::new(1.0, self.p.silk_dim));
        let mut tip = vec![self.t.chart_ago.replace("{t}", &clock(ago))];
        let target = self.history.last_t() - f64::from(ago);
        // Before the first sample there is nothing to show.
        let slack = f64::from(self.window) / 40.0;
        for &id in &self.nodes {
            let nearest = self
                .history
                .series(id)
                .iter()
                .min_by(|a, b| (a.t - target).abs().total_cmp(&(b.t - target).abs()))
                .filter(|n| (n.t - target).abs() <= slack);
            if let Some(value) = nearest.and_then(|point| self.metric.of(point)) {
                ui.painter()
                    .circle_filled(self.at(ago, value), 4.0, self.p.node(id));
                tip.push(self.label(id, value));
            }
        }
        tip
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
