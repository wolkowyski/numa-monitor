//! The Nodes view: a board with the cores of each node, its memory and the traces that
//! join them. Memory is drawn to scale, one chip per so many GiB. When the channels are
//! known, each row of chips is one channel: the height of a node is its speed.

use eframe::egui::epaint::RectShape;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui};

use super::theme::{bold, mix, Palette, SMALL};
use super::widgets::{
    chip, chip_level, chip_size, describe_drawing, small, swatch, text_at, title,
};
use crate::channels::ChannelLayout;
use crate::history::History;
use crate::i18n::Texts;
use crate::model::{Node, NodeMem, Sample, Topology};
use crate::report::{fmt_gib, fmt_list, fmt_mib, fmt_round};

/// Chips of the largest node, at most.
const MAX_CHIPS: u64 = 32;
/// Rows of chips when the channels are not known. They fill up column by column, like a bar.
const ROWS: u64 = 2;
const GAP: f32 = 4.0;
/// Room for the traces between the cores and the memory.
const TRACES: f32 = 76.0;
/// Height of the texts of a node, over and under its chips.
const TEXTS: f32 = 68.0;
/// Extra line of a memory-only node.
const HELP: f32 = 18.0;
/// The smallest chips, for many nodes in a low window, and the widest ones for their height.
const MIN_CHIP: f32 = 16.0;
const MAX_RATIO: f32 = 1.6;

pub struct Board<'a> {
    pub t: &'a Texts,
    pub topo: &'a Topology,
    pub sample: &'a Sample,
    pub history: &'a History,
    pub channels: &'a ChannelLayout,
}

/// The channels behind the memory of a node, by their letter. Only when it is known for sure.
enum Lanes {
    Two([String; 2]),
    One(String),
}

/// Where the parts of a node ended up, to draw the traces between nodes.
struct Placed<'a> {
    node: &'a Node,
    panel: Rect,
    cpu: Rect,
    bank: Rect,
    lanes: Option<Lanes>,
}

impl Board<'_> {
    /// How much memory a chip stands for.
    fn chip_bytes(&self) -> u64 {
        let totals = self.sample.nodes.iter().filter_map(|n| n.mem.total);
        chip_size(totals.max().unwrap_or(0), MAX_CHIPS)
    }

    fn chips(&self, node: &Node) -> u64 {
        let total = self.sample.node(node.id).and_then(|n| n.mem.total);
        total.unwrap_or(0).div_ceil(self.chip_bytes())
    }

    /// Chips in the longest row.
    fn columns(&self) -> f32 {
        let columns = |n: &Node| self.chips(n).div_ceil(self.rows(n));
        self.topo
            .nodes
            .iter()
            .map(columns)
            .max()
            .unwrap_or(0)
            .max(1) as f32
    }

    /// Around what is inside the panel of a node, and between two panels.
    fn pad(&self) -> f32 {
        if self.topo.nodes.len() > 3 {
            6.0
        } else {
            8.0
        }
    }

    /// Height of a chip so that everything fits in that much.
    fn chip_height(&self, height: f32) -> f32 {
        let nodes = &self.topo.nodes;
        let rows: u64 = nodes.iter().map(|n| self.rows(n)).sum();
        let helps = nodes.iter().filter(|n| n.is_memory_only()).count() as f32;
        let around = (TEXTS + 3.0 * self.pad()) * nodes.len() as f32 + HELP * helps;
        (height - around) / rows as f32 - GAP
    }

    /// Width of the board next to the charts, if they are better there than under it: with
    /// many nodes, a wide window would leave long and flat chips.
    pub fn beside_charts(&self, space: egui::Vec2, below: f32) -> Option<f32> {
        let (cpu_w, bank_w) = widths(space.x);
        let flat = bank_w / self.columns() / self.chip_height(space.y - below).max(MIN_CHIP);
        let chip_w = self.chip_height(space.y).max(MIN_CHIP) * MAX_RATIO + GAP;
        let wanted = cpu_w + TRACES + 2.0 * self.pad() + self.columns() * chip_w;
        let charts = (space.x / 3.0).max(380.0);
        let width = wanted.max(860.0).min(space.x - charts);
        (flat > 2.0 * MAX_RATIO && width >= 800.0).then_some(width)
    }

    /// Draws the nodes in that much height, if the chips can shrink so much.
    pub fn show(&self, ui: &mut Ui, height: f32) {
        // Nothing here is a control: the lines of text do not need the height of one.
        ui.spacing_mut().interact_size.y = 20.0;
        ui.spacing_mut().item_spacing.y = 4.0;
        // What goes behind the texts is drawn last, when it is known where everything is.
        let behind = ui.painter().add(egui::Shape::Noop);
        let margin = egui::Margin::symmetric(self.pad() as i8, 0);
        let placed = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
            let (cpu_w, bank_w) = widths(ui.available_width());
            let pitch = bank_w / self.columns();
            let highest = pitch.clamp(20.0, 64.0);
            let chip = vec2(
                pitch - GAP,
                self.chip_height(height).clamp(MIN_CHIP, highest),
            );
            let nodes = self.topo.nodes.iter();
            nodes
                .map(|node| self.node(ui, node, cpu_w, chip))
                .collect::<Vec<_>>()
        });
        self.traces(ui, &placed.inner, behind);
    }

    fn node<'a>(&self, ui: &mut Ui, node: &'a Node, cpu_w: f32, chip: egui::Vec2) -> Placed<'a> {
        let mem = self.sample.node(node.id).map(|n| &n.mem);
        let (rows, bank_x) = (self.rows(node), cpu_w + TRACES);
        let top = ui.cursor().top();
        ui.add_space(self.pad());
        self.heading(ui, node, mem, bank_x);
        let height = rows as f32 * (chip.y + GAP) - GAP;
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let cpu = Rect::from_min_size(rect.min, vec2(cpu_w, height));
        let bank_w = self.chips(node).div_ceil(rows) as f32 * (chip.x + GAP) - GAP;
        let bank = Rect::from_min_size(rect.min + vec2(bank_x, 0.0), vec2(bank_w, height));
        let pointer = response.hover_pos();
        let mut hovered = self.cores(ui, node, cpu, pointer);
        if let Some(mem) = mem {
            self.bank(ui, node, mem, bank.min, chip);
        }
        if let Some(mem) = mem.filter(|_| pointer.is_some_and(|pos| bank.contains(pos))) {
            hovered = Some(self.memory_lines(node, mem).join("\n"));
        }
        describe_drawing(&response, &self.summary(node, mem));
        if let Some(text) = hovered {
            response.on_hover_text_at_pointer(text);
        }
        self.caption(ui, node, mem, bank_x);
        ui.add_space(self.pad() - 4.0);
        let y = top..=ui.cursor().top();
        ui.add_space(self.pad());
        Placed {
            node,
            panel: Rect::from_x_y_ranges(rect.x_range().expand(self.pad()), y),
            cpu,
            bank,
            lanes: self.lanes(node),
        }
    }

    pub fn legend(&self, ui: &mut Ui) {
        let p = Palette::of(ui);
        let size = fmt_round(self.chip_bytes());
        // Down to the next line whole, never cut in two.
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        small(ui, self.t.legend_chip.replace("{size}", &size));
        let color = p.node(self.topo.nodes.first().map_or(0, |n| n.id));
        for (label, used, cached) in [
            (self.t.legend_used, 1.0, 0.0),
            (self.t.legend_cache, 0.0, 1.0),
            (self.t.legend_free, 0.0, 0.0),
        ] {
            ui.add_space(6.0);
            let (rect, _) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
            chip(ui, rect, color, used, cached);
            small(ui, label);
        }
        ui.add_space(6.0);
        heat_legend(ui, self.t);
        if self.topo.nodes.iter().any(|n| self.lanes(n).is_some()) {
            ui.add_space(6.0);
            small(ui, self.t.legend_row);
        }
    }

    fn heading(&self, ui: &mut Ui, node: &Node, mem: Option<&NodeMem>, bank_x: f32) {
        ui.horizontal(|ui| {
            let left = ui.cursor().left();
            swatch(ui, Palette::of(ui).node(node.id));
            title(ui, format!("{} {}", self.t.label_node, node.id));
            let threads = if node.cpus.is_empty() {
                self.t.memory_only.to_string()
            } else {
                let list = fmt_list(&node.cpus);
                self.t.threads_list.replace("{list}", &list)
            };
            // A server can have a long list: all of it is under the pointer.
            ui.scope(|ui| {
                ui.set_max_width((left + bank_x - 12.0 - ui.cursor().left()).max(0.0));
                let p = Palette::of(ui);
                let label = egui::RichText::new(&threads).size(SMALL);
                let label = label.color(p.silk_dim).background_color(p.panel);
                ui.add(egui::Label::new(label).truncate())
                    .on_hover_text(&threads);
            });
            ui.add_space((left + bank_x - ui.cursor().left()).max(0.0));
            let size = match mem {
                _ if !node.has_memory => self.t.no_memory.to_string(),
                Some(m) => m.total.map(fmt_gib).unwrap_or_default(),
                None => String::new(),
            };
            let origin = self.lanes(node).map(|l| self.origin(&l));
            let known: Vec<String> = [Some(size), origin].into_iter().flatten().collect();
            small(ui, known.join(", "));
        });
    }

    /// `dual channel: 16 GiB of channel A and 16 GiB of channel B`.
    fn origin(&self, lanes: &Lanes) -> String {
        let ChannelLayout::TwoChannels(split) = self.channels else {
            return self.t.single_channel.into();
        };
        match lanes {
            Lanes::Two([a, b]) => {
                let from = self.t.from_both.replace("{a}", a).replace("{b}", b);
                let each = fmt_round(split.dual / 2);
                format!("{}: {}", self.t.dual_channel, from.replace("{each}", &each))
            }
            Lanes::One(a) => {
                let from = self.t.from_one.replace("{a}", a);
                format!("{}: {from}", self.t.single_channel)
            }
        }
    }

    fn lanes(&self, node: &Node) -> Option<Lanes> {
        let letter = |name: &str| name.rsplit(' ').next().unwrap_or_default().to_string();
        let one_node = self.topo.nodes.len() == 1;
        match self.channels {
            ChannelLayout::TwoChannels(s) if s.matches_nodes && node.is_memory_only() => {
                let largest = s.per_channel.iter().max_by_key(|(_, bytes)| *bytes)?;
                Some(Lanes::One(letter(&largest.0)))
            }
            ChannelLayout::TwoChannels(s) if s.matches_nodes || (s.single == 0 && one_node) => {
                let [a, b] = s.per_channel.as_slice() else {
                    return None;
                };
                Some(Lanes::Two([letter(&a.0), letter(&b.0)]))
            }
            ChannelLayout::OneChannel { .. } if one_node => Some(Lanes::One(String::new())),
            _ => None,
        }
    }

    fn rows(&self, node: &Node) -> u64 {
        match self.lanes(node) {
            Some(Lanes::One(_)) => 1,
            Some(Lanes::Two(_)) => 2,
            None => ROWS,
        }
    }

    /// Draws the threads of the node, each one as full and as warm as it is busy. Returns the
    /// text for the one under the pointer.
    fn cores(&self, ui: &Ui, node: &Node, rect: Rect, pointer: Option<Pos2>) -> Option<String> {
        let p = Palette::of(ui);
        let painter = ui.painter();
        if node.cpus.is_empty() {
            // An empty socket: dashed, with nothing inside.
            let corners = [
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
                rect.left_top(),
            ];
            let stroke = Stroke::new(1.0, p.line);
            painter.extend(egui::Shape::dashed_line(&corners, stroke, 5.0, 4.0));
            text_at(
                ui,
                rect.center(),
                Align2::CENTER_CENTER,
                self.t.no_cores,
                SMALL,
                p.silk_dim,
            );
            return None;
        }
        painter.rect(
            rect,
            6.0,
            p.board,
            Stroke::new(1.0, p.line),
            StrokeKind::Inside,
        );
        // The mark that says which corner is pin 1.
        let corner = rect.left_top() + vec2(4.0, 4.0);
        painter.add(egui::Shape::convex_polygon(
            vec![corner, corner + vec2(7.0, 0.0), corner + vec2(0.0, 7.0)],
            p.silk_dim,
            Stroke::NONE,
        ));

        let inner = rect.shrink2(vec2(16.0, 6.0));
        let (columns, cell) = grid(node.cpus.len(), inner.size());
        let origin = inner.min;
        cells(
            ui,
            self.t,
            self.sample,
            node,
            (origin, columns, cell),
            true,
            pointer,
        )
    }

    fn bank(&self, ui: &Ui, node: &Node, mem: &NodeMem, origin: Pos2, chip_rect: egui::Vec2) {
        let size = self.chip_bytes();
        let color = Palette::of(ui).node(node.id);
        let rows = self.rows(node);
        let used = mem.used().unwrap_or(0);
        let with_cache = used + mem.cached.unwrap_or(0);
        for i in 0..mem.total.unwrap_or(0).div_ceil(size) {
            let at = vec2(
                (i / rows) as f32 * (chip_rect.x + GAP),
                (i % rows) as f32 * (chip_rect.y + GAP),
            );
            let level = chip_level(i, size, used);
            let cached = chip_level(i, size, with_cache) - level;
            let rect = Rect::from_min_size(origin + at, chip_rect);
            chip(ui, rect, color, level, cached);
        }
    }

    fn caption(&self, ui: &mut Ui, node: &Node, mem: Option<&NodeMem>, bank_x: f32) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let left = ui.cursor().left();
            if !node.cpus.is_empty() {
                ui.label(self.threads(node));
            }
            ui.add_space((left + bank_x - ui.cursor().left()).max(8.0));
            let Some(mem) = mem.filter(|_| node.has_memory) else {
                return;
            };
            let lines = self.memory_lines(node, mem);
            let (first, rest) = lines.split_at(lines.len().min(2));
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    ui.label(&first[0]);
                    for text in &first[1..] {
                        small(ui, text);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    // Down to the next line whole, never cut in two.
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    for text in rest {
                        small(ui, text);
                    }
                });
                if node.is_memory_only() && self.home(node).is_some() {
                    small(ui, self.t.memory_only_help);
                }
            });
        });
    }

    /// What there is to say about the memory of a node, the most important first.
    fn memory_lines(&self, node: &Node, mem: &NodeMem) -> Vec<String> {
        let mut lines = vec![self.usage(mem)];
        lines.push(match mem.total {
            Some(_) => format!("{} {}", fmt_gib(mem.available), self.t.legend_available),
            None => self.t.total_unknown.into(),
        });
        for (bytes, label) in [
            (mem.cached, self.t.legend_cache),
            (mem.free, self.t.legend_free),
        ] {
            lines.extend(bytes.map(|b| format!("{} {label}", fmt_gib(b))));
        }
        lines.extend(peak_text(self.t, self.history, node));
        // Data still to be written to disk. Only Linux says how much.
        let modified = mem.modified.map(fmt_mib);
        lines.extend(modified.map(|m| format!("{m} {}", self.t.legend_modified)));
        lines
    }

    fn threads(&self, node: &Node) -> String {
        let pct = self
            .sample
            .node_cpu_avg(node)
            .map_or("—".into(), |p| format!("{p:.0} %"));
        self.t
            .threads_use
            .replace("{n}", &node.cpus.len().to_string())
            .replace("{pct}", &pct)
    }

    fn usage(&self, mem: &NodeMem) -> String {
        match (mem.used(), mem.total, mem.used_pct()) {
            (Some(used), Some(total), Some(pct)) => self
                .t
                .used_of
                .replace("{used}", &fmt_gib(used))
                .replace("{total}", &fmt_gib(total))
                .replace("{pct}", &format!("{pct:.0} %")),
            _ => format!("{} {}", fmt_gib(mem.available), self.t.legend_available),
        }
    }

    /// The whole drawing of a node in words.
    fn summary(&self, node: &Node, mem: Option<&NodeMem>) -> String {
        let cores = if node.cpus.is_empty() {
            self.t.no_cores.to_string()
        } else {
            self.threads(node)
        };
        let memory = match mem {
            Some(m) if node.has_memory => self.usage(m),
            _ => self.t.no_memory.to_string(),
        };
        format!("{} {}: {cores}; {memory}", self.t.label_node, node.id)
    }

    /// The node whose cores are closest to a memory-only one: the first one, unless the
    /// distances say otherwise.
    fn home(&self, node: &Node) -> Option<&Node> {
        let with_cpus = self.topo.nodes.iter().filter(|n| !n.cpus.is_empty());
        with_cpus.min_by_key(|n| self.distance(node, n))
    }

    fn distance(&self, from: &Node, to: &Node) -> Option<u32> {
        let index = |id: u32| self.topo.nodes.iter().position(|n| n.id == id);
        let row = self.topo.distances.as_ref()?.get(index(from.id)?)?;
        row.get(index(to.id)?).copied()
    }

    fn traces(&self, ui: &Ui, placed: &[Placed], behind: egui::layers::ShapeIdx) {
        let p = Palette::of(ui);
        let painter = ui.painter();
        let pads = |points: &[Pos2], color: Color32| {
            let line = egui::Shape::line(points.to_vec(), Stroke::new(2.0, color));
            let ends = [points.first(), points.last()].into_iter().flatten();
            let ends = ends.map(|end| egui::Shape::circle_filled(*end, 3.5, color));
            egui::Shape::Vec([line].into_iter().chain(ends).collect())
        };

        // The panels and what joins the sockets, behind the texts.
        let sockets: Vec<_> = placed.iter().filter(|n| !n.node.cpus.is_empty()).collect();
        let between = sockets.windows(2).map(|pair| {
            let x = pair[0].cpu.right() - 14.0;
            let line = [pos2(x, pair[0].cpu.bottom()), pos2(x, pair[1].cpu.top())];
            pads(&line, p.line)
        });
        let border = Stroke::new(1.0, p.line);
        let panels = placed
            .iter()
            .map(|n| RectShape::new(n.panel, 8.0, p.panel, border, StrokeKind::Inside).into());
        let shapes = panels.chain(between).collect();
        painter.set(behind, egui::Shape::Vec(shapes));

        // The letter of the channel, on top of the trace, next to the chips.
        let letter = |at: Pos2, text: &str| {
            if !text.is_empty() {
                let center = at - vec2(17.0, 0.0);
                let back = Rect::from_center_size(center, vec2(14.0, 14.0));
                painter.rect_filled(back, 0.0, p.panel);
                text_at(ui, center, Align2::CENTER_CENTER, text, SMALL, p.silk);
            }
        };
        let mut far = 0.0;
        for n in placed.iter().filter(|n| n.node.has_memory) {
            let color = p.node(n.node.id);
            let to = pos2(n.bank.left() - 4.0, n.bank.center().y);
            if !n.node.cpus.is_empty() {
                let row = n.bank.height() / 4.0 + GAP / 4.0;
                let lanes: &[(f32, &str)] = match &n.lanes {
                    Some(Lanes::Two([a, b])) => &[(-row, a), (row, b)],
                    Some(Lanes::One(a)) => &[(0.0, a)],
                    None => &[(0.0, "")],
                };
                for (dy, name) in lanes {
                    let end = to + vec2(0.0, *dy);
                    painter.add(pads(&[pos2(n.cpu.right(), end.y), end], color));
                    letter(end, name);
                }
                continue;
            }
            // Memory-only: the trace comes all the way from the cores of another node.
            let home = self.home(n.node).map(|h| h.id);
            let Some(home) = placed.iter().find(|h| Some(h.node.id) == home) else {
                continue;
            };
            let down = to.y > home.cpu.center().y;
            let from = if down {
                pos2(home.cpu.right(), home.cpu.bottom() - 6.0)
            } else {
                pos2(home.cpu.right(), home.cpu.top() + 6.0)
            };
            let x = home.cpu.right() + TRACES * 0.32 + far;
            let bend = if down { 9.0 } else { -9.0 };
            let route = [
                from,
                pos2(x - 9.0, from.y),
                pos2(x, from.y + bend),
                pos2(x, to.y - bend),
                pos2(x + 9.0, to.y),
                to,
            ];
            painter.add(pads(&route, color));
            if let Some(Lanes::One(name)) = &n.lanes {
                letter(to, name);
            }
            far += 7.0;
        }
    }
}

/// Width of the cores and of the memory in a board that wide.
fn widths(width: f32) -> (f32, f32) {
    let cpu = (width * 0.22).clamp(130.0, 230.0);
    (cpu, width - cpu - TRACES)
}

/// The colors of the load of a thread.
pub fn heat_legend(ui: &mut Ui, t: &Texts) {
    let p = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(44.0, 13.0), Sense::hover());
    for i in 0..11 {
        let left = rect.left() + i as f32 * 4.0;
        let step = Rect::from_x_y_ranges(left..=left + 4.0, rect.y_range());
        ui.painter().rect_filled(step, 0.0, p.heat(i as f32 * 10.0));
    }
    small(ui, t.legend_threads);
}

/// `Peak: 24.4 GiB at 02:41`.
pub fn peak_text(t: &Texts, history: &History, node: &Node) -> Option<String> {
    let peak = history.peak(node.id)?;
    let time = peak.at.format("%H:%M").to_string();
    let used = fmt_mib(peak.used);
    Some(t.peak.replace("{used}", &used).replace("{time}", &time))
}

/// Draws a square per thread with the color of its load, from `(first corner, columns, size
/// with the gap)`. With `fill` it is also as full as it is busy. Returns the text for the one
/// under the pointer.
pub fn cells(
    ui: &Ui,
    t: &Texts,
    sample: &Sample,
    node: &Node,
    (origin, columns, cell): (Pos2, usize, egui::Vec2),
    fill: bool,
    pointer: Option<Pos2>,
) -> Option<String> {
    let p = Palette::of(ui);
    let mut hovered = None;
    for (i, &cpu) in node.cpus.iter().enumerate() {
        let at = vec2((i % columns) as f32 * cell.x, (i / columns) as f32 * cell.y);
        let body = Rect::from_min_size(origin + at, cell - vec2(3.0, 3.0));
        let usage = sample.cpu_usage(cpu);
        let heat = usage.map_or(p.chip, |pct| p.heat(pct));
        // The empty part has some of the color too, so a quiet thread also shows it.
        let back = if fill { mix(p.chip, heat, 0.5) } else { heat };
        ui.painter().rect_filled(body, 3.0, back);
        let level = usage.unwrap_or(0.0) / 100.0;
        if fill && level > 0.0 {
            let top = body.bottom() - body.height() * level;
            let full = Rect::from_x_y_ranges(body.x_range(), top..=body.bottom());
            ui.painter().rect_filled(full, 3.0, heat);
        }
        if pointer.is_some_and(|pos| body.expand(1.5).contains(pos)) {
            let pct = usage.map_or("—".into(), |u| format!("{u:.0} %"));
            let text = t.thread_tooltip.replace("{n}", &cpu.to_string());
            hovered = Some(text.replace("{pct}", &pct));
        }
    }
    hovered
}

/// Columns and cell size to fit `n` threads in that space, as square as they can be and with
/// every row full but the last.
fn grid(n: usize, space: egui::Vec2) -> (usize, egui::Vec2) {
    let cell = |rows: usize| {
        vec2(
            space.x / n.div_ceil(rows).max(1) as f32,
            space.y / rows as f32,
        )
    };
    let rows = (1..=n.max(1))
        .max_by(|&a, &b| cell(a).min_elem().total_cmp(&cell(b).min_elem()))
        .unwrap_or(1);
    (n.div_ceil(rows).max(1), cell(rows).min(vec2(44.0, 44.0)))
}

/// The same nodes in one line each, for the mini view.
pub fn strip(ui: &mut Ui, t: &Texts, topo: &Topology, sample: &Sample) {
    let p = Palette::of(ui);
    let totals = topo
        .nodes
        .iter()
        .filter_map(|n| sample.node(n.id)?.mem.total);
    let largest = totals.max().unwrap_or(0);
    let size = chip_size(largest, MAX_CHIPS);
    let columns = largest.div_ceil(size).max(1) as f32;
    for node in topo.nodes.iter().filter(|n| n.has_memory) {
        let Some(mem) = sample.node(node.id).map(|n| &n.mem) else {
            continue;
        };
        let used = mem.used().unwrap_or(0);
        let pct = mem.used_pct().map_or("—".into(), |v| format!("{v:.0} %"));
        ui.horizontal(|ui| {
            swatch(ui, p.node(node.id));
            ui.label(format!("{} {}", t.label_node, node.id));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                small(ui, fmt_gib(used));
                ui.label(egui::RichText::new(pct).font(bold(super::theme::BODY)));
            });
        });
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
        let pitch = (rect.width() + 2.0) / columns;
        for i in 0..mem.total.unwrap_or(0).div_ceil(size) {
            let left = rect.left() + i as f32 * pitch;
            let body = Rect::from_min_size(pos2(left, rect.top()), vec2(pitch - 2.0, 16.0));
            let level = chip_level(i, size, used);
            let end = chip_level(i, size, used + mem.cached.unwrap_or(0));
            chip(ui, body, p.node(node.id), level, end - level);
        }
        describe_drawing(&response, &format!("{} {}", t.label_node, node.id));
        ui.add_space(4.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threads_always_fit_in_the_socket() {
        let space = vec2(190.0, 66.0);
        assert_eq!(grid(12, space).0, 6);
        // Two full rows, not thirteen threads and three more.
        assert_eq!(grid(16, vec2(190.0, 24.0)).0, 8);
        for n in [1, 2, 12, 16, 64, 128, 256] {
            let (columns, cell) = grid(n, space);
            let rows = n.div_ceil(columns);
            assert!(columns as f32 * cell.x <= space.x + 0.01, "{n}");
            assert!(rows as f32 * cell.y <= space.y + 0.01, "{n}");
            assert!(cell.min_elem() > 3.0, "{n} threads: {cell:?}");
        }
    }
}
