//! Muestreo en un hilo propio: la interfaz nunca espera a que se lean los datos.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::csv_log::CsvLogger;
use crate::history::{History, Point};
use crate::model::{Sample, Topology};
use crate::provider::NumaProvider;

/// Historial que se guarda en memoria (10 minutos).
pub const HISTORY_SECS: f64 = 600.0;

pub struct State {
    pub topology: Topology,
    pub latest: Option<Sample>,
    pub history: History,
    /// Error de la última lectura, si falló. Se limpia con la siguiente buena.
    pub error: Option<String>,
    /// Archivo que se está grabando, si hay una grabación activa.
    pub csv_path: Option<PathBuf>,
    pub csv_error: Option<String>,
}

pub type Shared = Arc<Mutex<State>>;

type CsvSlot = Arc<Mutex<Option<CsvLogger>>>;

pub struct Sampler {
    shared: Shared,
    /// El CSV va en su propio lock: un disco lento no traba el estado que lee la interfaz.
    csv: CsvSlot,
    interval_ms: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Sampler {
    pub fn start(
        provider: Box<dyn NumaProvider>,
        interval_ms: u64,
        on_update: Box<dyn Fn() + Send>,
    ) -> anyhow::Result<Self> {
        let mut provider = provider;
        let topology = provider.topology()?;
        let shared: Shared = Arc::new(Mutex::new(State {
            topology: topology.clone(),
            latest: None,
            history: History::new(HISTORY_SECS),
            error: None,
            csv_path: None,
            csv_error: None,
        }));
        let csv: CsvSlot = Arc::new(Mutex::new(None));
        let interval = Arc::new(AtomicU64::new(interval_ms));
        let stop = Arc::new(AtomicBool::new(false));
        let handle = {
            let (shared, csv, interval, stop) =
                (shared.clone(), csv.clone(), interval.clone(), stop.clone());
            std::thread::Builder::new()
                .name("numa-sampler".into())
                .spawn(move || {
                    let start = Instant::now();
                    while !stop.load(Ordering::Relaxed) {
                        let tick = Instant::now();
                        match provider.sample() {
                            Ok(sample) => {
                                let t = start.elapsed().as_secs_f64();
                                record(&mut lock(&shared), sample.clone(), t);
                                write_csv(&csv, &shared, &topology, &sample);
                            }
                            Err(e) => lock(&shared).error = Some(format!("{e:#}")),
                        }
                        on_update();
                        // Dormir de a poco para reaccionar rápido a cambios de intervalo y al cierre.
                        loop {
                            let wait = Duration::from_millis(interval.load(Ordering::Relaxed));
                            let elapsed = tick.elapsed();
                            if stop.load(Ordering::Relaxed) || elapsed >= wait {
                                break;
                            }
                            std::thread::sleep((wait - elapsed).min(Duration::from_millis(50)));
                        }
                    }
                })?
        };
        Ok(Self {
            shared,
            csv,
            interval_ms: interval,
            stop,
            handle: Some(handle),
        })
    }

    pub fn set_interval(&self, ms: u64) {
        self.interval_ms.store(ms.max(1), Ordering::Relaxed);
    }

    pub fn shared(&self) -> Shared {
        self.shared.clone()
    }

    /// Empieza a grabar en un CSV nuevo dentro de `dir` y devuelve su ruta.
    pub fn start_csv(&self, dir: &Path) -> anyhow::Result<PathBuf> {
        let logger = CsvLogger::create(dir, chrono::Local::now())?;
        let path = logger.path().to_path_buf();
        *lock(&self.csv) = Some(logger);
        let mut st = lock(&self.shared);
        st.csv_path = Some(path.clone());
        st.csv_error = None;
        Ok(path)
    }

    pub fn stop_csv(&self) {
        *lock(&self.csv) = None;
        lock(&self.shared).csv_path = None;
    }
}

fn record(st: &mut State, sample: Sample, t: f64) {
    for n in &sample.nodes {
        let cpu_pct = st
            .topology
            .node(n.node)
            .and_then(|node| sample.node_cpu_avg(node));
        st.history.push(
            t,
            n.node,
            Point {
                t,
                mem_pct: n.mem.used_pct(),
                cpu_pct,
            },
        );
    }
    st.latest = Some(sample);
    st.error = None;
}

/// Escribe la muestra en el CSV fuera del lock del estado. Si falla, corta la grabación.
fn write_csv(
    csv: &Mutex<Option<CsvLogger>>,
    shared: &Shared,
    topology: &Topology,
    sample: &Sample,
) {
    let mut guard = lock(csv);
    let Some(logger) = guard.as_mut() else { return };
    if let Err(e) = logger.write(topology, sample) {
        *guard = None;
        drop(guard);
        let mut st = lock(shared);
        st.csv_error = Some(format!("{e:#}"));
        st.csv_path = None;
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::demo::{DemoProfile, DemoProvider};
    use std::sync::atomic::AtomicUsize;

    fn demo() -> Box<dyn NumaProvider> {
        Box::new(DemoProvider::new(DemoProfile::Mixed, 3))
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

    #[test]
    fn junta_muestras_y_avisa() {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = calls.clone();
        let s = Sampler::start(
            demo(),
            20,
            Box::new(move || {
                c.fetch_add(1, Ordering::SeqCst);
            }),
        )
        .unwrap();
        let sh = s.shared();
        assert!(wait_until(2000, || sh
            .lock()
            .unwrap()
            .history
            .series(1)
            .len()
            >= 5));
        let st = sh.lock().unwrap();
        assert!(st.latest.is_some());
        assert_eq!(st.topology.nodes.len(), 2);
        assert!(st.history.series(0).len() >= 5);
        assert!(calls.load(Ordering::SeqCst) >= 5);
    }

    /// Falla en las llamadas pares a `sample()`.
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
                anyhow::bail!("lectura fallida de prueba")
            }
            self.inner.sample()
        }
    }

    #[test]
    fn sigue_vivo_y_se_recupera_de_errores() {
        let p = Flaky {
            inner: DemoProvider::new(DemoProfile::Mixed, 1),
            n: 0,
        };
        let s = Sampler::start(Box::new(p), 20, Box::new(|| {})).unwrap();
        let sh = s.shared();
        assert!(wait_until(2000, || sh.lock().unwrap().error.is_some()));
        assert!(
            sh.lock().unwrap().latest.is_some(),
            "conserva la última muestra buena"
        );
        assert!(wait_until(2000, || sh.lock().unwrap().error.is_none()));
        let n = sh.lock().unwrap().history.series(0).len();
        assert!(wait_until(2000, || sh
            .lock()
            .unwrap()
            .history
            .series(0)
            .len()
            > n + 2));
    }

    struct BadTopology;

    impl NumaProvider for BadTopology {
        fn topology(&self) -> anyhow::Result<Topology> {
            anyhow::bail!("sin topología")
        }
        fn sample(&mut self) -> anyhow::Result<Sample> {
            anyhow::bail!("nunca")
        }
    }

    #[test]
    fn topologia_fallida_es_error() {
        assert!(Sampler::start(Box::new(BadTopology), 20, Box::new(|| {})).is_err());
    }

    #[test]
    fn cambiar_intervalo_y_cerrar_rapido() {
        let s = Sampler::start(demo(), 5_000, Box::new(|| {})).unwrap();
        let sh = s.shared();
        // Con 5 s solo hubo la primera muestra.
        assert!(wait_until(500, || sh
            .lock()
            .unwrap()
            .history
            .series(0)
            .len()
            == 1));
        s.set_interval(20);
        assert!(wait_until(2000, || sh
            .lock()
            .unwrap()
            .history
            .series(0)
            .len()
            >= 4));
        let t = Instant::now();
        drop(s);
        assert!(
            t.elapsed() < Duration::from_millis(500),
            "drop tardó {:?}",
            t.elapsed()
        );
    }

    #[test]
    fn csv_lento_no_bloquea_el_estado() {
        let dir = tempfile::tempdir().unwrap();
        let s = Sampler::start(demo(), 10, Box::new(|| {})).unwrap();
        s.start_csv(dir.path()).unwrap();
        let sh = s.shared();
        // Simula un disco lento: el CSV queda ocupado 300 ms.
        let guard = s.csv.lock().unwrap();
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(300) {
            let lock_wait = Instant::now();
            let _st = sh.lock().unwrap();
            assert!(
                lock_wait.elapsed() < Duration::from_millis(50),
                "la interfaz quedaría trabada"
            );
            drop(_st);
            std::thread::sleep(Duration::from_millis(10));
        }
        drop(guard);
    }

    #[test]
    fn graba_csv() {
        let dir = tempfile::tempdir().unwrap();
        let s = Sampler::start(demo(), 20, Box::new(|| {})).unwrap();
        let path = s.start_csv(dir.path()).unwrap();
        let sh = s.shared();
        let n = sh.lock().unwrap().history.series(0).len();
        assert!(wait_until(2000, || sh
            .lock()
            .unwrap()
            .history
            .series(0)
            .len()
            > n + 3));
        assert_eq!(sh.lock().unwrap().csv_path.as_deref(), Some(path.as_path()));
        s.stop_csv();
        assert!(sh.lock().unwrap().csv_path.is_none());
        let lines = std::fs::read_to_string(path).unwrap().lines().count();
        assert!(lines > 2 * 3, "{lines} líneas");
    }
}
