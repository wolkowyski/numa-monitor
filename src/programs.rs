//! How much memory each program has on each node. Reading it means walking through every
//! process, so it runs on its own thread and only when somebody is looking.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;

/// The processes with the same name, added up.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Program {
    pub name: String,
    pub processes: u32,
    /// Node → bytes of private memory in RAM.
    pub by_node: BTreeMap<u32, u64>,
}

impl Program {
    pub fn total(&self) -> u64 {
        self.by_node.values().sum()
    }

    pub fn on(&self, node: u32) -> u64 {
        self.by_node.get(&node).copied().unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProgramScan {
    /// The largest one first.
    pub programs: Vec<Program>,
    /// Processes the system does not let this user look into.
    pub unreadable: u32,
}

impl ProgramScan {
    /// Adds up the processes by name and drops the ones without memory of their own.
    pub fn new(
        processes: impl IntoIterator<Item = (String, BTreeMap<u32, u64>)>,
        unreadable: u32,
    ) -> Self {
        let mut grouped: BTreeMap<String, Program> = BTreeMap::new();
        for (name, by_node) in processes {
            let program = grouped.entry(name.clone()).or_insert(Program {
                name,
                processes: 0,
                by_node: BTreeMap::new(),
            });
            program.processes += 1;
            for (node, bytes) in by_node {
                *program.by_node.entry(node).or_default() += bytes;
            }
        }
        let mut programs: Vec<Program> = grouped.into_values().filter(|p| p.total() > 0).collect();
        programs.sort_by_key(|p| std::cmp::Reverse(p.total()));
        Self {
            programs,
            unreadable,
        }
    }
}

type ScanFn = dyn Fn() -> anyhow::Result<ProgramScan> + Send + Sync;

#[derive(Default)]
struct ScannerState {
    running: bool,
    finished: Option<Instant>,
    last: Option<Result<Arc<ProgramScan>, String>>,
}

/// Runs the scans in the background and keeps the last result.
pub struct Scanner {
    scan: Arc<ScanFn>,
    state: Arc<Mutex<ScannerState>>,
}

fn lock(m: &Mutex<ScannerState>) -> MutexGuard<'_, ScannerState> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Scanner {
    pub fn new(scan: impl Fn() -> anyhow::Result<ProgramScan> + Send + Sync + 'static) -> Self {
        Self {
            scan: Arc::new(scan),
            state: Arc::default(),
        }
    }

    pub fn last(&self) -> Option<Result<Arc<ProgramScan>, String>> {
        lock(&self.state).last.clone()
    }

    /// Starts a scan if the last one is older than `max_age` and none is running.
    pub fn refresh(&self, max_age: Duration, on_done: impl FnOnce() + Send + 'static) {
        let mut state = lock(&self.state);
        if state.running || state.finished.is_some_and(|t| t.elapsed() < max_age) {
            return;
        }
        state.running = true;
        let (scan, state) = (self.scan.clone(), self.state.clone());
        std::thread::spawn(move || {
            let result = scan().map(Arc::new).map_err(|e| format!("{e:#}"));
            *lock(&state) = ScannerState {
                running: false,
                finished: Some(Instant::now()),
                last: Some(result),
            };
            on_done();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;

    #[test]
    fn adds_up_processes_by_name_and_sorts_by_size() {
        let scan = ProgramScan::new(
            [
                ("small".to_string(), BTreeMap::from([(0, 10)])),
                ("browser".to_string(), BTreeMap::from([(0, 100), (1, 5)])),
                ("browser".to_string(), BTreeMap::from([(1, 20)])),
                ("idle".to_string(), BTreeMap::new()),
            ],
            3,
        );
        let names: Vec<&str> = scan.programs.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["browser", "small"]);
        let browser = &scan.programs[0];
        assert_eq!(
            (browser.processes, browser.on(0), browser.on(1)),
            (2, 100, 25)
        );
        assert_eq!((browser.total(), browser.on(7)), (125, 0));
        assert_eq!(scan.unreadable, 3);
    }

    #[test]
    fn scans_once_until_the_result_gets_old() {
        let count = Arc::new(AtomicUsize::new(0));
        let c = count.clone();
        let scanner = Scanner::new(move || {
            c.fetch_add(1, Ordering::SeqCst);
            Ok(ProgramScan::new([], 0))
        });
        assert!(scanner.last().is_none());
        let (tx, rx) = mpsc::channel();
        let refresh = |age| {
            let tx = tx.clone();
            scanner.refresh(age, move || tx.send(()).unwrap());
        };
        refresh(Duration::from_secs(60));
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(scanner.last(), Some(Ok(_))));
        refresh(Duration::from_secs(60));
        assert_eq!(count.load(Ordering::SeqCst), 1);
        refresh(Duration::ZERO);
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }
}
