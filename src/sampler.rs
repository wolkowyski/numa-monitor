//! Sampling on its own thread: the interface never waits for a reading.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::csv_log::CsvLogger;
use crate::history::{History, Point};
use crate::model::{Sample, Topology};
use crate::provider::NumaProvider;

/// History kept in memory (one hour).
pub const HISTORY_SECS: f64 = 3600.0;

#[derive(Clone)]
pub struct State {
    /// `None` until the provider opens. If it stays so, `error` says why.
    pub topology: Option<Arc<Topology>>,
    pub latest: Option<Arc<Sample>>,
    /// Shared with the frame being drawn; the sampler only copies it if one is using it.
    pub history: Arc<History>,
    /// Why the last reading failed, if it did. The next good one clears it.
    pub error: Option<String>,
    /// File being recorded, if there is one.
    pub csv_path: Option<PathBuf>,
    pub csv_error: Option<String>,
}

/// What the interface and the sampling thread have in common.
struct Shared {
    state: Mutex<State>,
    /// The CSV has its own lock: a slow disk does not hold the state the interface reads.
    csv: Mutex<Option<CsvLogger>>,
    interval_ms: AtomicU64,
    stop: AtomicBool,
}

pub struct Sampler {
    shared: Arc<Shared>,
    handle: Option<JoinHandle<()>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Sampler {
    /// `open` runs on the new thread, so a slow provider does not delay the window.
    pub fn start(
        open: impl FnOnce() -> anyhow::Result<Box<dyn NumaProvider>> + Send + 'static,
        interval_ms: u64,
        on_update: impl Fn() + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                topology: None,
                latest: None,
                history: Arc::new(History::new(HISTORY_SECS)),
                error: None,
                csv_path: None,
                csv_error: None,
            }),
            csv: Mutex::new(None),
            interval_ms: AtomicU64::new(interval_ms),
            stop: AtomicBool::new(false),
        });
        let thread_shared = shared.clone();
        let handle = std::thread::spawn(move || {
            if let Err(e) = run(&thread_shared, open, &on_update) {
                lock(&thread_shared.state).error = Some(format!("{e:#}"));
                on_update();
            }
        });
        Self {
            shared,
            handle: Some(handle),
        }
    }

    pub fn set_interval(&self, ms: u64) {
        self.shared.interval_ms.store(ms.max(1), Ordering::Relaxed);
        self.wake();
    }

    pub fn state(&self) -> State {
        lock(&self.shared.state).clone()
    }

    /// Starts recording to a new CSV inside `dir`. If it cannot, `csv_error` says why.
    pub fn start_csv(&self, dir: &Path) {
        let created = CsvLogger::create(dir, chrono::Local::now());
        // The state goes first: if the sampler fails to write right away, its error stays.
        let mut state = lock(&self.shared.state);
        match created {
            Ok(logger) => {
                state.csv_path = Some(logger.path().to_path_buf());
                state.csv_error = None;
                drop(state);
                *lock(&self.shared.csv) = Some(logger);
            }
            Err(e) => state.csv_error = Some(format!("{e:#}")),
        }
    }

    pub fn stop_csv(&self) {
        *lock(&self.shared.csv) = None;
        lock(&self.shared.state).csv_path = None;
    }

    fn wake(&self) {
        if let Some(h) = &self.handle {
            h.thread().unpark();
        }
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.wake();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// Samples until told to stop. Only a provider that cannot open ends it with an error.
fn run(
    shared: &Shared,
    open: impl FnOnce() -> anyhow::Result<Box<dyn NumaProvider>>,
    on_update: &impl Fn(),
) -> anyhow::Result<()> {
    let mut provider = open()?;
    let topology = Arc::new(provider.topology()?);
    lock(&shared.state).topology = Some(topology.clone());
    let start = Instant::now();
    while !shared.stop.load(Ordering::Relaxed) {
        let tick = Instant::now();
        match provider.sample() {
            Ok(sample) => {
                let sample = Arc::new(sample);
                record(
                    &mut lock(&shared.state),
                    &topology,
                    &sample,
                    start.elapsed().as_secs_f64(),
                );
                write_csv(shared, &topology, &sample);
            }
            Err(e) => lock(&shared.state).error = Some(format!("{e:#}")),
        }
        on_update();
        // Changing the interval or closing unparks the thread, so it can sleep all the way.
        while !shared.stop.load(Ordering::Relaxed) {
            let interval = Duration::from_millis(shared.interval_ms.load(Ordering::Relaxed));
            let Some(left) = interval.checked_sub(tick.elapsed()) else {
                break;
            };
            std::thread::park_timeout(left);
        }
    }
    Ok(())
}

fn record(state: &mut State, topology: &Topology, sample: &Arc<Sample>, t: f64) {
    let history = Arc::make_mut(&mut state.history);
    for n in &sample.nodes {
        let node = topology.node(n.node);
        history.push(
            n.node,
            Point {
                t,
                mem_pct: n.mem.used_pct(),
                cpu_pct: node.and_then(|node| sample.node_cpu_avg(node)),
            },
        );
    }
    history.track_peaks(sample);
    state.latest = Some(sample.clone());
    state.error = None;
}

/// Writes the sample to the CSV without holding the state. A failure ends the recording.
fn write_csv(shared: &Shared, topology: &Topology, sample: &Sample) {
    let mut csv = lock(&shared.csv);
    let Some(logger) = csv.as_mut() else { return };
    if let Err(e) = logger.write(topology, sample) {
        *csv = None;
        drop(csv);
        let mut state = lock(&shared.state);
        state.csv_error = Some(format!("{e:#}"));
        state.csv_path = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::demo::{DemoProfile, DemoProvider};
    use std::sync::atomic::AtomicUsize;

    fn demo() -> anyhow::Result<Box<dyn NumaProvider>> {
        Ok(Box::new(DemoProvider::new(DemoProfile::Mixed, 3)))
    }

    fn wait_until(timeout_ms: u64, mut f: impl FnMut() -> bool) -> bool {
        let end = Instant::now() + Duration::from_millis(timeout_ms);
        while Instant::now() < end {
            if f() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    fn samples(s: &Sampler) -> usize {
        s.state().history.series(0).len()
    }

    #[test]
    fn collects_samples_and_notifies() {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = calls.clone();
        let s = Sampler::start(demo, 20, move || {
            c.fetch_add(1, Ordering::SeqCst);
        });
        assert!(wait_until(2000, || samples(&s) >= 5));
        let st = s.state();
        assert!(st.latest.is_some());
        assert_eq!(st.topology.unwrap().nodes.len(), 2);
        assert!(st.history.series(1).len() >= 5);
        assert!(st.history.peak(1).is_some());
        assert!(wait_until(500, || calls.load(Ordering::SeqCst) >= 5));
    }

    /// Fails on every second call to `sample()`.
    struct Flaky {
        inner: DemoProvider,
        n: usize,
    }

    impl NumaProvider for Flaky {
        fn topology(&self) -> anyhow::Result<Topology> {
            self.inner.topology()
        }
        fn sample(&mut self) -> anyhow::Result<Sample> {
            self.n += 1;
            if self.n.is_multiple_of(2) {
                anyhow::bail!("test failure")
            }
            self.inner.sample()
        }
    }

    #[test]
    fn recovers_from_failed_readings() {
        let open = || -> anyhow::Result<Box<dyn NumaProvider>> {
            Ok(Box::new(Flaky {
                inner: DemoProvider::new(DemoProfile::Mixed, 1),
                n: 0,
            }))
        };
        let s = Sampler::start(open, 20, || {});
        assert!(wait_until(2000, || s.state().error.is_some()));
        assert!(s.state().latest.is_some(), "keeps the last good sample");
        assert!(wait_until(2000, || s.state().error.is_none()));
        let n = samples(&s);
        assert!(wait_until(2000, || samples(&s) > n + 2));
    }

    #[test]
    fn provider_that_does_not_open_leaves_the_reason() {
        let s = Sampler::start(|| anyhow::bail!("no provider"), 20, || {});
        assert!(wait_until(2000, || s.state().error.is_some()));
        assert_eq!(s.state().error.as_deref(), Some("no provider"));
        assert!(s.state().topology.is_none());
    }

    #[test]
    fn changes_interval_and_closes_at_once() {
        let s = Sampler::start(demo, 5_000, || {});
        // At 5 s there is only the first sample.
        assert!(wait_until(500, || samples(&s) == 1));
        s.set_interval(20);
        assert!(wait_until(2000, || samples(&s) >= 4));
        s.set_interval(5_000);
        let t = Instant::now();
        drop(s);
        assert!(
            t.elapsed() < Duration::from_millis(500),
            "drop took {:?}",
            t.elapsed()
        );
    }

    #[test]
    fn slow_csv_does_not_block_the_state() {
        let dir = tempfile::tempdir().unwrap();
        let s = Sampler::start(demo, 10, || {});
        s.start_csv(dir.path());
        // Pretends the disk is slow: the CSV stays busy for 300 ms.
        let guard = s.shared.csv.lock().unwrap();
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(300) {
            let asked = Instant::now();
            let _state = s.state();
            assert!(
                asked.elapsed() < Duration::from_millis(50),
                "the interface would freeze"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        drop(guard);
    }

    #[test]
    fn records_a_csv() {
        let dir = tempfile::tempdir().unwrap();
        let s = Sampler::start(demo, 20, || {});
        s.start_csv(dir.path());
        let path = s.state().csv_path.expect("recording");
        let n = samples(&s);
        assert!(wait_until(2000, || samples(&s) > n + 3));
        s.stop_csv();
        assert!(s.state().csv_path.is_none());
        let lines = std::fs::read_to_string(path).unwrap().lines().count();
        assert!(lines > 2 * 3, "{lines} lines");
    }

    #[test]
    fn folder_that_cannot_be_written_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("not-a-folder");
        std::fs::write(&file, "x").unwrap();
        let s = Sampler::start(demo, 20, || {});
        s.start_csv(&file.join("sessions"));
        let st = s.state();
        assert!(st.csv_path.is_none());
        assert!(st.csv_error.unwrap().contains("not-a-folder"));
        // Choosing a good folder clears the error.
        s.start_csv(dir.path());
        assert!(s.state().csv_error.is_none());
    }
}
