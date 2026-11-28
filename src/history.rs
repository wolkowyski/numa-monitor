//! Historial reciente por nodo para los gráficos.

use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Segundos desde que arrancó el muestreo.
    pub t: f64,
    pub mem_pct: Option<f32>,
    pub cpu_pct: Option<f32>,
}

#[derive(Clone)]
pub struct History {
    window_secs: f64,
    series: BTreeMap<u32, VecDeque<Point>>,
    empty: VecDeque<Point>,
}

impl History {
    pub fn new(window_secs: f64) -> Self {
        Self {
            window_secs,
            series: BTreeMap::new(),
            empty: VecDeque::new(),
        }
    }

    /// Agrega un punto y descarta los más viejos que la ventana respecto de `t`.
    pub fn push(&mut self, t: f64, node: u32, p: Point) {
        let s = self.series.entry(node).or_default();
        s.push_back(p);
        while s.front().is_some_and(|f| t - f.t > self.window_secs) {
            s.pop_front();
        }
    }

    pub fn series(&self, node: u32) -> &VecDeque<Point> {
        self.series.get(&node).unwrap_or(&self.empty)
    }

    pub fn nodes(&self) -> Vec<u32> {
        self.series.keys().copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(t: f64) -> Point {
        Point {
            t,
            mem_pct: Some(50.0),
            cpu_pct: None,
        }
    }

    #[test]
    fn ventana_descarta_lo_viejo() {
        let mut h = History::new(600.0);
        for i in 0..700 {
            h.push(i as f64, 0, pt(i as f64));
        }
        let s = h.series(0);
        assert_eq!(s.len(), 601);
        assert_eq!(s.front().unwrap().t, 99.0);
        assert_eq!(s.back().unwrap().t, 699.0);
    }

    #[test]
    fn nodo_inexistente_vacio() {
        let h = History::new(60.0);
        assert!(h.series(5).is_empty());
    }

    #[test]
    fn varios_nodos_ordenados() {
        let mut h = History::new(60.0);
        h.push(0.0, 2, pt(0.0));
        h.push(0.0, 0, pt(0.0));
        assert_eq!(h.nodes(), vec![0, 2]);
        assert_eq!(h.series(2).len(), 1);
    }
}
