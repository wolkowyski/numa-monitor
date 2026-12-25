//! Recent history of each node, for the charts, and the highest use since the app opened.

use std::collections::{BTreeMap, VecDeque};

use crate::model::Sample;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Seconds since sampling started.
    pub t: f64,
    pub mem_pct: Option<f32>,
    pub cpu_pct: Option<f32>,
}

/// The most memory a node had in use, and when.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peak {
    pub used: u64,
    pub at: chrono::DateTime<chrono::Local>,
}

#[derive(Clone)]
pub struct History {
    window_secs: f64,
    series: BTreeMap<u32, VecDeque<Point>>,
    peaks: BTreeMap<u32, Peak>,
}

impl History {
    pub fn new(window_secs: f64) -> Self {
        Self {
            window_secs,
            series: BTreeMap::new(),
            peaks: BTreeMap::new(),
        }
    }

    /// Adds a point and drops the ones that fell out of the window.
    pub fn push(&mut self, node: u32, p: Point) {
        let s = self.series.entry(node).or_default();
        s.push_back(p);
        while s.front().is_some_and(|f| p.t - f.t > self.window_secs) {
            s.pop_front();
        }
    }

    pub fn track_peaks(&mut self, sample: &Sample) {
        for n in &sample.nodes {
            let Some(used) = n.mem.used() else { continue };
            let peak = self.peaks.entry(n.node).or_insert(Peak {
                used,
                at: sample.at,
            });
            if used > peak.used {
                *peak = Peak {
                    used,
                    at: sample.at,
                };
            }
        }
    }

    pub fn peak(&self, node: u32) -> Option<Peak> {
        self.peaks.get(&node).copied()
    }

    pub fn series(&self, node: u32) -> &VecDeque<Point> {
        static EMPTY: VecDeque<Point> = VecDeque::new();
        self.series.get(&node).unwrap_or(&EMPTY)
    }

    /// Time of the newest point of any node.
    pub fn last_t(&self) -> f64 {
        self.series
            .values()
            .filter_map(|s| s.back().map(|p| p.t))
            .fold(0.0, f64::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{NodeMem, NodeSample};

    fn pt(t: f64) -> Point {
        Point {
            t,
            mem_pct: Some(50.0),
            cpu_pct: None,
        }
    }

    #[test]
    fn window_drops_old_points() {
        let mut h = History::new(600.0);
        for i in 0..700 {
            h.push(0, pt(i as f64));
        }
        let s = h.series(0);
        assert_eq!(s.len(), 601);
        assert_eq!(s.front().unwrap().t, 99.0);
        assert_eq!(h.last_t(), 699.0);
        assert!(h.series(5).is_empty(), "unknown node");
    }

    #[test]
    fn peak_keeps_the_highest_use_and_its_time() {
        let sample = |used: u64| Sample {
            at: chrono::Local::now(),
            nodes: vec![NodeSample {
                node: 1,
                mem: NodeMem {
                    total: Some(100),
                    available: 100 - used,
                    cached: None,
                    free: None,
                    modified: None,
                },
                numastat: None,
            }],
            cpus: vec![],
        };
        let mut h = History::new(60.0);
        assert_eq!(h.peak(1), None);
        let highest = sample(40);
        for s in [&sample(10), &highest, &sample(5)] {
            h.track_peaks(s);
        }
        assert_eq!(
            h.peak(1),
            Some(Peak {
                used: 40,
                at: highest.at
            })
        );
    }
}
