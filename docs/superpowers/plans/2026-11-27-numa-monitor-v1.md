# Monitor NUMA v1 — Plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Construir Monitor NUMA, una app de escritorio en Rust (Windows + Linux) que muestra los nodos NUMA,
la RAM y el CPU de cada uno en vivo, da un veredicto de si NUMA está activo y se publica con releases automáticos.

**Architecture:** Un crate binario. Los datos salen de un `trait NumaProvider` con tres implementaciones
(Linux por archivos de `/sys` y `/proc`, Windows por kernel32/PDH/ntdll, Demo simulado). Un `Sampler` en su
propio hilo llena un estado compartido (última muestra, historial, CSV); la UI egui y el modo `--report` solo
leen ese estado. Todo lo que no toca hardware es lógica pura con tests.

**Tech Stack:** Rust estable (edición 2021), `eframe 0.37` / `egui 0.37`, `egui_plot 0.38`, `windows 0.62`
(solo Windows), `anyhow`, `serde` + `serde_json`, `chrono`, `csv`, `sys-locale`, `dirs`. GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-11-27-numa-monitor-design.md`

## Global Constraints

- Sin permisos de administrador/root para ninguna función.
- Windows 10/11 x64 y Linux x64; soportar > 64 hilos (grupos de procesadores) en Windows.
- Un solo ejecutable sin runtime; meta de consumo propio: < 40 MB de RAM y < 1 % de CPU a 1 s de intervalo.
- Campos que un sistema no expone son `Option` y la UI los oculta; nunca se inventan valores.
- Una PC sin NUMA, VM o contenedor muestra 1 nodo y una explicación; nunca se cae.
- Intervalos: 0,5 / 1 / 2 / 5 s, por defecto 1 s. Historial: 10 minutos.
- Interfaz en español o inglés según el sistema, con selector manual. Tema oscuro por defecto, con claro.
- CSV en Documentos/`NumaMonitor` por defecto, archivo `numa-AAAAMMDD-HHMMSS.csv`, columnas exactas:
  `timestamp,node,mem_total_mb,mem_used_mb,mem_available_mb,cached_mb,free_mb,modified_mb,cpu_avg_pct,numa_hit_s,numa_miss_s`.
- CLI: `--report`, `--report --json`, `--demo[=mixed|single|server]`, `--version`, `--help`.
- Artefactos: `numa-monitor-vX.Y.Z-windows-x64.zip`, `numa-monitor-vX.Y.Z-linux-x64.tar.gz`, `SHA256SUMS.txt`.
- Licencia MIT. Nombre de repo `numa-monitor`; nombre visible "Monitor NUMA" / "NUMA Monitor".

## Review Focus

1. **Windows en español:** los nombres de contadores PDH están traducidos en Windows no inglés; hay que usar
   `PdhAddEnglishCounterW`, nunca `PdhAddCounterW`. (Task 9: test de que todas las rutas de contador son las
   constantes en inglés + prueba manual en la PC del autor.)
2. **Nodo de solo memoria invisible para las APIs de procesadores:** la lista de nodos sale de
   `GetNumaHighestNodeNumber` unida al mapeo de CPUs; el nodo 1 sin CPUs tiene que aparecer igual. Y CPUs del
   grupo 1 (ids ≥ 64) se cuentan bien. (Task 9: `merge_topology` puro.)
3. **IDs de nodo no contiguos en Linux** (`online` = `0,2`) y CPUs offline que faltan en `/proc/stat`.
   (Task 3: fixture `sparse`.)
4. **Primera muestra y contadores que retroceden** (suspensión, reinicio de contadores): el uso de CPU es `None`,
   nunca 0, NaN ni negativo. (Task 2.)
5. **Falla de lectura en plena ejecución:** el sampler sigue, muestra el error en la barra de estado y se
   recupera solo en la siguiente muestra buena. (Task 7: provider que falla en llamadas alternas.)

---

## Estructura de archivos

```
Cargo.toml  build.rs  LICENSE  .gitignore  README.md  README.en.md  CHANGELOG.md
src/main.rs            argumentos → GUI o CLI; atributo windows_subsystem
src/cli.rs             parse_args, run_report
src/model.rs           Topology, Node, Sample, NodeMem, NumaStat, CpuSample
src/cpu.rs             CpuTimes y cálculo de uso por deltas
src/i18n.rs            Lang, Texts (ES/EN), detect_lang
src/verdict.rs         evaluate, VerdictReport
src/report.rs          to_text, to_markdown, to_json
src/history.rs         History (ring buffer)
src/csv_log.rs         CsvLogger
src/sampler.rs         Sampler, Shared, State
src/provider/mod.rs    trait NumaProvider, create_provider
src/provider/linux/{mod.rs, parse.rs}
src/provider/windows.rs
src/provider/demo.rs
src/ui/{mod.rs, theme.rs, cards.rs, history.rs, topology.rs, numastat.rs, settings.rs}
tests/fixtures/linux/{mixed, single, server, sparse, nonuma}/...
tests/linux_provider.rs
assets/icon.png  assets/icon.ico
docs/testing.md  docs/bios-guide.md  docs/screenshots/
.github/workflows/{ci.yml, release.yml}
```

---

### Task 1: Proyecto base, modelo de datos y CI

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `LICENSE` (MIT, "Braian Wolkowyski", 2026), `src/main.rs`, `src/model.rs`,
  `.github/workflows/ci.yml`

**Interfaces:**
- Produces (en `model.rs`, todos `#[derive(Debug, Clone, PartialEq, Serialize)]`):
  - `type CpuId = u32` (índice global: `grupo * 64 + bit` en Windows, número de CPU en Linux)
  - `struct Node { id: u32, cpus: Vec<CpuId>, has_memory: bool }`
  - `struct Topology { os: String, cpu_model: String, logical_cpus: u32, nodes: Vec<Node>, distances: Option<Vec<Vec<u32>>> }`
    con `fn node(&self, id: u32) -> Option<&Node>`
  - `struct NodeMem { total: Option<u64>, available: u64, cached: Option<u64>, free: Option<u64>, modified: Option<u64> }`
    (bytes) con `fn used(&self) -> Option<u64>` y `fn used_pct(&self) -> Option<f32>`
  - `struct NumaStat { hit: f64, miss: f64, foreign: f64, local: f64, other: f64 }` (por segundo)
  - `struct NodeSample { node: u32, mem: NodeMem, numastat: Option<NumaStat> }`
  - `struct CpuSample { cpu: CpuId, usage_pct: Option<f32> }`
  - `struct Sample { at: chrono::DateTime<chrono::Local>, nodes: Vec<NodeSample>, cpus: Vec<CpuSample> }`
    con `fn node_cpu_avg(&self, node: &Node) -> Option<f32>` (promedio de los `Some`; `None` si el nodo no tiene CPUs)

- [ ] **Step 1:** `cargo init --name numa-monitor`; dependencias con las versiones del Tech Stack;
  `[profile.release]` con `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.
- [ ] **Step 2: tests en `model.rs`:** `used_pct_basico` (total 32 GiB, available 8 GiB → used 24 GiB, 75 %),
  `used_none_sin_total`, `used_satura_si_available_mayor` (available > total → used 0, no pánico),
  `node_cpu_avg_ignora_none` ([Some(10), None, Some(30)] → 20), `node_cpu_avg_none_si_sin_cpus`.
- [ ] **Step 3:** `cargo test` → FAIL; implementar; `cargo test` → PASS.
- [ ] **Step 4:** `ci.yml`: en push y PR, matriz `ubuntu-22.04` y `windows-latest`: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test`. En Ubuntu instalar antes
  `libxkbcommon-dev libgl1-mesa-dev libwayland-dev libx11-dev`.
- [ ] **Step 5:** commit `feat: proyecto base y modelo de datos`.

### Task 2: Parsers de Linux y uso de CPU por deltas

**Files:**
- Create: `src/cpu.rs`, `src/provider/linux/parse.rs`

**Interfaces:**
- Produces:
  - `cpu.rs`: `struct CpuTimes { busy: u64, total: u64 }`;
    `fn usage_pct(prev: CpuTimes, now: CpuTimes) -> Option<f32>` → `None` si `now.total <= prev.total` o
    `now.busy < prev.busy`; si no, `100 * Δbusy / Δtotal` acotado a 0–100.
  - `parse.rs`:
    - `fn parse_list(s: &str) -> anyhow::Result<Vec<u32>>` (formato `0-5,12-17`; vacío → vec vacío)
    - `fn parse_node_meminfo(s: &str) -> anyhow::Result<std::collections::HashMap<String, u64>>`
      (líneas `Node 0 MemTotal:  32768000 kB` → clave `MemTotal`, valor en **bytes**)
    - `fn node_mem_from_meminfo(m: &HashMap<String,u64>) -> anyhow::Result<NodeMem>` con:
      `total = MemTotal`, `free = MemFree`, `cached = Active(file) + Inactive(file)`,
      `modified = Dirty + Writeback`, `available = MemFree + Active(file) + Inactive(file) + SReclaimable`
      (acotado a total). Fórmula documentada en un comentario.
    - `fn parse_distance(s: &str) -> anyhow::Result<Vec<u32>>`
    - `fn parse_numastat(s: &str) -> anyhow::Result<RawNumaStat>` con
      `struct RawNumaStat { hit: u64, miss: u64, foreign: u64, local: u64, other: u64 }` (claves `numa_hit`,
      `numa_miss`, `numa_foreign`, `local_node`, `other_node`)
    - `fn parse_proc_stat(s: &str) -> std::collections::BTreeMap<u32, CpuTimes>` (solo líneas `cpuN`;
      `idle_all = idle + iowait`; `total` = suma de los 8 primeros campos — user..steal; `busy = total - idle_all`)

- [ ] **Step 1: tests:** `parse_list` con `"0-5,12-17"` → 12 elementos, `"3"` → [3], `""` → [], `"0-"` → Err;
  `parse_node_meminfo` con texto real de 2 líneas → `MemTotal` = 32768000×1024;
  `node_mem_from_meminfo` con valores conocidos verifica las cinco fórmulas; `parse_distance("10 20")`;
  `parse_numastat` completo; `parse_proc_stat` ignora la línea `cpu ` agregada y respeta huecos
  (`cpu0`, `cpu2` sin `cpu1`); `usage_pct` normal (busy 50 de 200 → 25 %), `usage_pct` primera vez igual → None,
  `usage_pct` contador hacia atrás → None.
- [ ] **Step 2:** `cargo test` → FAIL; implementar; `cargo test` → PASS.
- [ ] **Step 3:** commit `feat: parsers de /sys y /proc y cálculo de uso de CPU`.

### Task 3: Proveedor de Linux con fixtures

**Files:**
- Create: `src/provider/mod.rs`, `src/provider/linux/mod.rs`, `tests/fixtures/linux/**`, `tests/linux_provider.rs`

**Interfaces:**
- Consumes: Task 1 (modelo), Task 2 (parsers, `CpuTimes`, `usage_pct`)
- Produces:
  - `trait NumaProvider: Send { fn topology(&self) -> anyhow::Result<Topology>; fn sample(&mut self) -> anyhow::Result<Sample>; }`
  - `struct LinuxProvider` con `fn new() -> Self` (raíz `/`) y `fn with_root(root: PathBuf) -> Self` (para tests;
    lee `<root>/sys/devices/system/node/...`, `<root>/proc/stat`, `<root>/proc/meminfo`, `<root>/proc/cpuinfo`).
  - Sin `sys/devices/system/node`: un nodo 0 con todas las CPUs de `/proc/stat` y memoria de `/proc/meminfo`
    (`MemTotal`, `MemAvailable`, `Cached`, `MemFree`, `Dirty`).
  - `numastat` por segundo = Δ contador / Δ segundos entre muestras; `None` en la primera muestra.
  - `cpu_model` = primera línea `model name` de `/proc/cpuinfo` o `"Desconocido"`.

- [ ] **Step 1: fixtures** (archivos de texto que imitan `/sys` y `/proc`):
  - `mixed`: nodo 0 con CPUs 0-11 y 32 GiB, nodo 1 con `cpulist` vacío, `has_cpu` = `0`, 16 GiB, distancias `10 12`/`12 10`
  - `single`: 1 nodo, CPUs 0-7, 16 GiB
  - `server`: 4 nodos, 8 CPUs cada uno, 64 GiB cada uno
  - `sparse`: `online` = `0,2`, nodos 0 y 2
  - `nonuma`: sin `sys/devices/system/node`, solo `proc/`
- [ ] **Step 2: tests en `tests/linux_provider.rs`:** por fixture, `topology()` da nodos/CPUs/`has_memory`
  esperados; `mixed` → nodo 1 con `cpus` vacío y `has_memory` true, distancias presentes; `sparse` → ids [0, 2];
  `nonuma` → 1 nodo con CPUs de `/proc/stat`; `sample()` dos veces sobre el mismo fixture → uso de CPU `None`
  (sin cambios) y `numastat` `Some` con ceros en la segunda.
- [ ] **Step 3:** FAIL → implementar → PASS. Correr también contra la máquina real del entorno con
  `cargo test -- --ignored` (test `real_machine_smoke` marcado `#[ignore]`: no falla y suma de totales > 0).
- [ ] **Step 4:** commit `feat: proveedor de Linux`.

### Task 4: Proveedor demo

**Files:**
- Create: `src/provider/demo.rs`

**Interfaces:**
- Produces: `enum DemoProfile { Mixed, Single, Server }` con `fn parse(s: &str) -> Option<Self>`;
  `struct DemoProvider` con `fn new(profile: DemoProfile, seed: u64) -> Self`, implementa `NumaProvider`.
  - `Mixed`: "AMD Ryzen 5 7600 6-Core Processor", nodo 0 CPUs 0-11 + 32 GiB, nodo 1 sin CPUs + 16 GiB;
    el uso de RAM del nodo 0 oscila 55–75 %, el del nodo 1 2–10 %, CPU 5–60 % por hilo.
  - `Single`: 1 nodo, 12 CPUs, 48 GiB. `Server`: 4 nodos × 16 CPUs × 64 GiB con distancias `10/16/32`.
  - Valores suaves (random walk con PRNG propio xorshift sembrado; sin crate `rand`), `numastat` presente.

- [ ] **Step 1: tests:** misma semilla → mismas 5 muestras; `Mixed` respeta los rangos de arriba en 200
  muestras; `available <= total` siempre; `DemoProfile::parse("server")`.
- [ ] **Step 2:** FAIL → implementar → PASS. Commit `feat: proveedor demo`.

### Task 5: Idiomas y veredicto

**Files:**
- Create: `src/i18n.rs`, `src/verdict.rs`

**Interfaces:**
- Produces:
  - `enum Lang { Es, En }`; `fn detect_lang() -> Lang` (`sys_locale::get_locale()` empieza con `es` → Es, si no En);
    `struct Texts { ... }` con un campo `&'static str` por texto de la app; `const ES: Texts`, `const EN: Texts`;
    `fn texts(lang: Lang) -> &'static Texts`. Placeholders `{n}` y `{nodes}` reemplazados con `str::replace`.
  - `enum Level { Ok, Info, Warn }`;
    `enum Verdict { MemoryOnly { nodes: Vec<u32>, total: usize }, MultiNode { total: usize }, SingleNode }`;
    `enum Warning { CpusWithoutMemory { nodes: Vec<u32> } }`;
    `struct VerdictReport { verdict: Verdict, warnings: Vec<Warning> }`;
    `fn evaluate(t: &Topology) -> VerdictReport`;
    `fn describe(r: &VerdictReport, lang: Lang) -> Vec<(Level, String /*titular*/, String /*detalle*/)>`
    (primero el veredicto, después cada advertencia).
  - Textos ES exactos de los titulares: `"NUMA activo: el nodo {nodes} es de solo memoria"` (plural:
    `"los nodos {nodes} son de solo memoria"`), `"NUMA activo: {n} nodos con CPU y memoria"`,
    `"El sistema ve un solo nodo"`. Los detalles explican en una o dos frases lo de la tabla 5.4 del diseño;
    el de un solo nodo nombra las opciones a buscar: "Mixed DIMM config extended NUMA domain" (AMD con RAM
    mezclada), "NPS" (Threadripper/EPYC), "SNC" (Intel), "Node interleaving" desactivado (servidores).

- [ ] **Step 1: tests:** `evaluate` sobre las topologías de los fixtures `mixed` (MemoryOnly [1]), `server`
  (MultiNode 4), `single` (SingleNode), una con nodo de CPUs sin memoria (Warning); `describe` en ES y EN no
  devuelve textos vacíos ni con `{` sin reemplazar; test `textos_completos` que recorre todos los campos de
  `ES` y `EN` y verifica que ninguno es vacío.
- [ ] **Step 2:** FAIL → implementar → PASS. Commit `feat: idiomas y veredicto NUMA`.
- Nota (decisión del plan): la regla "totales por nodo desparejos respecto de los módulos" del diseño se deja
  fuera de v1: sin leer SMBIOS no se sabe qué módulos hay, y el veredicto no debe adivinar.

### Task 6: Historial y CSV

**Files:**
- Create: `src/history.rs`, `src/csv_log.rs`

**Interfaces:**
- Produces:
  - `struct Point { t: f64 /*segundos desde el inicio*/, mem_pct: Option<f32>, cpu_pct: Option<f32> }`;
    `struct History` con `fn new(window_secs: f64) -> Self`, `fn push(&mut self, t: f64, node: u32, p: Point)`,
    `fn series(&self, node: u32) -> &std::collections::VecDeque<Point>`, `fn nodes(&self) -> Vec<u32>`.
    Descarta puntos más viejos que `window_secs` respecto del último `t`.
  - `struct CsvLogger` con `fn create(dir: &Path, now: chrono::DateTime<chrono::Local>) -> anyhow::Result<Self>`
    (crea la carpeta si falta; nombre `numa-%Y%m%d-%H%M%S.csv`), `fn write(&mut self, topo: &Topology, s: &Sample) -> anyhow::Result<()>`
    (una fila por nodo, MB con 1 decimal, vacío para `None`, `timestamp` RFC 3339, flush en cada muestra),
    `fn path(&self) -> &Path`. `fn default_dir() -> PathBuf` = `dirs::document_dir()/NumaMonitor`
    (o el directorio actual si no hay Documentos).

- [ ] **Step 1: tests:** `History` con ventana 600 s y 700 puntos a 1 s → conserva 601 y el primero es t=99;
  `series` de un nodo inexistente → vacía; `CsvLogger` en un `tempdir` escribe el encabezado exacto de Global
  Constraints y 2 filas por muestra en el fixture `mixed`, con celdas vacías donde va `None`.
- [ ] **Step 2:** FAIL → implementar (agregar `tempfile` como dev-dependency) → PASS. Commit
  `feat: historial y grabación CSV`.

### Task 7: Sampler en su hilo

**Files:**
- Create: `src/sampler.rs`

**Interfaces:**
- Consumes: `NumaProvider`, `History`, `CsvLogger`
- Produces:
  - `struct State { topology: Topology, latest: Option<Sample>, history: History, error: Option<String>, csv: Option<CsvLogger>, csv_error: Option<String> }`
  - `type Shared = Arc<Mutex<State>>`
  - `struct Sampler { shared: Shared, interval_ms: Arc<AtomicU64>, stop: Arc<AtomicBool>, handle: Option<JoinHandle<()>> }`
    con `fn start(provider: Box<dyn NumaProvider>, interval_ms: u64, on_update: Box<dyn Fn() + Send>) -> anyhow::Result<Self>`
    (lee la topología una vez; si falla, devuelve Err), `fn set_interval(&self, ms: u64)`, `fn shared(&self) -> Shared`,
    `fn start_csv(&self, dir: &Path) -> anyhow::Result<PathBuf>`, `fn stop_csv(&self)`; `Drop` detiene el hilo.
  - El hilo duerme en pasos de 50 ms para reaccionar rápido al cambio de intervalo y al stop. En error de
    `sample()`: `error = Some(msg)`, conserva `latest`; en la siguiente buena, `error = None`.

- [ ] **Step 1: tests:** con el demo y intervalo 20 ms, a los 300 ms hay `latest` y ≥ 5 puntos por nodo;
  con un `FlakyProvider` de test (falla en llamadas pares) se observa `error` Some y luego None, y el hilo
  sigue vivo; `on_update` se llama; `set_interval` toma efecto; drop no se cuelga.
- [ ] **Step 2:** FAIL → implementar → PASS. Commit `feat: sampler en segundo plano`.

### Task 8: Reporte y CLI

**Files:**
- Create: `src/report.rs`, `src/cli.rs`; Modify: `src/main.rs`

**Interfaces:**
- Consumes: `evaluate`, `describe`, `texts`, `create_provider`
- Produces:
  - `fn to_text(t: &Topology, s: &Sample, lang: Lang) -> String`, `fn to_markdown(...) -> String`
    (mismo contenido: SO, CPU, hilos, veredicto, tabla por nodo con hilos/total/en uso/disponible/caché, distancias
    si hay, versión de la app), `fn to_json(t: &Topology, s: &Sample) -> String`
    (`{"version", "topology", "sample", "verdict"}`; `Verdict` deriva `Serialize` con tag `kind`).
  - `enum Command { Gui { demo: Option<DemoProfile> }, Report { json: bool, demo: Option<DemoProfile> }, Version, Help }`;
    `fn parse_args(args: &[String]) -> Result<Command, String>`; `fn run_report(json: bool, demo: Option<DemoProfile>) -> i32`
    (dos muestras separadas 500 ms para tener uso de CPU; código 0 bien, 1 error con mensaje en stderr).
  - `provider/mod.rs`: `fn create_provider(demo: Option<DemoProfile>) -> Box<dyn NumaProvider>`
    (demo si se pidió; si no, el del sistema operativo).
  - `main.rs`: `#![cfg_attr(windows, windows_subsystem = "windows")]`; en Windows, para `Report`/`Version`/`Help`
    llamar `AttachConsole(ATTACH_PARENT_PROCESS)` antes de imprimir. Argumento desconocido → mensaje + ayuda, código 2.

- [ ] **Step 1: tests:** `parse_args` para cada forma de Global Constraints, `--demo` sin valor = Mixed,
  `--demo=xx` → Err, combinación `--report --demo=server`; `to_text` del demo `Mixed` contiene
  "solo memoria", "Nodo 1" y "16.0 GiB"; `to_json` parsea con `serde_json` y tiene `verdict.kind == "MemoryOnly"`.
- [ ] **Step 2:** FAIL → implementar → PASS.
- [ ] **Step 3: verificación:** `cargo run -- --report --demo` imprime el reporte; `cargo run -- --report`
  corre sobre la máquina real del entorno y sale con código 0.
- [ ] **Step 4:** commit `feat: reporte y modo consola`.

### Task 9: Proveedor de Windows

**Files:**
- Create: `src/provider/windows.rs` (todo bajo `#[cfg(windows)]` salvo las funciones puras)

**Interfaces:**
- Produces: `struct WindowsProvider` con `fn new() -> anyhow::Result<Self>`, implementa `NumaProvider`.
  - Función pura y testeable en cualquier SO: `fn merge_topology(highest_node: u32, cpu_masks: &[(u32 /*node*/, u16 /*group*/, u64 /*mask*/)], available: &[(u32, Option<u64>)]) -> Vec<Node>`
    → un `Node` por cada id 0..=highest que tenga CPUs **o** memoria disponible `Some`; CPUs = `group*64 + bit`.
  - Topología: `GetNumaHighestNodeNumber`; `GetLogicalProcessorInformationEx(RelationNumaNodeEx)` para las
    máscaras (recorrer `GroupCount`/`GroupMasks`; si `GroupCount == 0` usar `GroupMask`);
    `GetNumaAvailableMemoryNodeEx` por nodo para `has_memory`. CPU: registro
    `HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0\ProcessorNameString`. `distances: None`.
  - Memoria: PDH con **`PdhAddEnglishCounterW`**, constantes en `const COUNTERS: [&str; 5]`:
    `\NUMA Node Memory(*)\Total MBytes`, `Available MBytes`, `Free & Zero Page List MBytes`,
    `Standby List MBytes`, `Modified List MBytes`; leer con `PdhGetFormattedCounterArrayW` (instancias = id de nodo,
    ignorar `_Total`). `cached` = Standby, `free` = Free & Zero, `modified` = Modified. Si PDH no abre:
    `total: None`, `available` de `GetNumaAvailableMemoryNodeEx`, y el resto `None`.
  - CPU por hilo: `NtQuerySystemInformationEx(SystemProcessorPerformanceInformation = 8, &group)` por grupo
    (declarado con `#[link(name = "ntdll")] extern "system"`); `busy = kernel + user - idle`, `total = kernel + user`
    → `CpuTimes` → `usage_pct` de la Task 2.
  - `numastat: None` (Windows no lo expone).

- [ ] **Step 1: tests puros** (corren en Linux y Windows): `merge_topology` con el caso del autor (highest 1,
  máscara nodo 0 `0xFFF`, nodo 1 sin máscara pero available Some) → nodo 1 presente con CPUs vacías; caso de
  grupo 1 (`(0,1,0b11)` → CPUs 64 y 65); nodo sin CPUs ni memoria → omitido; `COUNTERS` no contiene caracteres
  no ASCII.
- [ ] **Step 2:** FAIL → implementar → PASS en Linux (`cargo test`).
- [ ] **Step 3:** test `#[cfg(windows)] windows_real_smoke` (no `#[ignore]`): `topology()` da ≥ 1 nodo y CPUs
  que suman `logical_cpus`; dos `sample()` con 300 ms de diferencia → algún `usage_pct` Some; suma de `total`
  dentro de ±10 % de `GlobalMemoryStatusEx().ullTotalPhys`. Verificación en CI (`windows-latest`).
- [ ] **Step 4:** commit `feat: proveedor de Windows`; push y ver CI en verde (requiere el repo en GitHub;
  si todavía no existe, se valida en la Task 13).

### Task 10: Interfaz — ventana, veredicto, tarjetas y controles

**Files:**
- Create: `src/ui/mod.rs`, `src/ui/theme.rs`, `src/ui/cards.rs`, `src/ui/settings.rs`; Modify: `src/main.rs`

**Interfaces:**
- Consumes: `Sampler`, `Shared`, `describe`, `to_markdown`, `texts`, `CsvLogger::default_dir`
- Produces:
  - `fn run_gui(demo: Option<DemoProfile>) -> anyhow::Result<()>` (eframe, ventana 1000×680, mínimo 720×480,
    título "Monitor NUMA"/"NUMA Monitor", persistencia de eframe activada).
  - `#[derive(Serialize, Deserialize)] struct Settings { lang: Option<Lang> /*None = automático*/, dark: bool, interval_ms: u64, always_on_top: bool, csv_dir: PathBuf, history_secs: u32 }`
    guardado con `eframe::set_value`/`get_value`.
  - `theme.rs`: `fn node_color(id: u32) -> egui::Color32` (paleta fija de 8 colores, se repite) y
    `fn heat(pct: f32) -> egui::Color32` (gris → verde → ámbar → rojo).
  - Pantalla: franja de veredicto con color por `Level` y botón "Copiar reporte" (`ctx.copy_text(to_markdown(..))`);
    pestañas Resumen / Historial / Topología / Estadísticas NUMA (esta última solo si algún nodo tiene `numastat`);
    Resumen = una tarjeta por nodo (barra de RAM apilada en uso/caché/libre, cifras en GiB con 1 decimal,
    grilla de hilos con `heat`, tooltip "CPU n: x %", promedio; nodo sin CPUs → texto "solo memoria");
    barra inferior: intervalo (0,5/1/2/5 s), "Siempre visible" (`ViewportCommand::WindowLevel`), Grabar CSV
    (muestra la ruta; campo de texto para la carpeta + botón "Abrir carpeta" con `explorer`/`xdg-open`),
    estado (error del sampler o "Actualizado hace x s"). Engranaje → `settings.rs` (idioma, tema, ventana del historial).
  - La UI nunca mantiene el lock del `Shared` mientras dibuja: clona lo necesario al inicio de cada frame.
- [ ] **Step 1:** implementar; `cargo clippy -- -D warnings` limpio.
- [ ] **Step 2: verificación visual:** instalar `xvfb mesa-utils imagemagick`; correr
  `xvfb-run -s "-screen 0 1280x800x24" target/release/numa-monitor --demo` y capturar con `import -window root`;
  revisar la captura con los tres perfiles demo, en ES y EN, tema oscuro y claro. Medir RSS desde
  `/proc/<pid>/status` (registrar el número; la meta es < 40 MB sin contar el render por software).
- [ ] **Step 3:** commit `feat: interfaz principal`.

### Task 11: Interfaz — historial, topología y estadísticas NUMA

**Files:**
- Create: `src/ui/history.rs`, `src/ui/topology.rs`, `src/ui/numastat.rs`

**Interfaces:**
- Consumes: `History::series`, `Topology`, `NodeSample::numastat`, `node_color`
- Produces:
  - Historial: `egui_plot::Plot` con una línea por nodo (color de nodo), selector RAM % / CPU %, ventana 2/5/10 min,
    eje X en segundos relativos ("-120 s … 0"), eje Y 0–100.
  - Topología: un recuadro por nodo con sus hilos como casillas y su memoria total; nodos de solo memoria con
    borde punteado y la etiqueta "solo memoria"; si hay `distances`, matriz con colores (10 = verde, mayor = más cálido)
    y una línea que explica que 10 es local.
  - Estadísticas NUMA: tabla por nodo con hit/s, miss/s, other_node/s y "% local" = `local / (local + other)`;
    una línea de explicación por métrica.
- [ ] **Step 1:** implementar; clippy limpio.
- [ ] **Step 2: verificación visual** con `--demo=mixed` y `--demo=server` (capturas de cada pestaña).
- [ ] **Step 3:** commit `feat: historial, topología y estadísticas NUMA`.

### Task 12: Ícono, metadatos y documentación

**Files:**
- Create: `assets/icon.png` (256×256), `assets/icon.ico`, `build.rs`, `README.md`, `README.en.md`, `CHANGELOG.md`,
  `docs/testing.md`, `docs/bios-guide.md`, `docs/screenshots/*.png`

**Interfaces:**
- Ícono: dibujo simple (dos bloques de memoria de distinto tamaño unidos a un chip) generado con un script de
  Pillow guardado en `assets/make_icon.py`. `build.rs`: en Windows embebe `icon.ico` y versión con
  `winresource` (build-dependency solo para `cfg(windows)`); ventana: `IconData` cargado desde `icon.png`.
- README (ES): qué es y por qué (el caso 32+16 GB), captura, descarga, cómo abrirla en Windows (aviso de
  SmartScreen: "Más información → Ejecutar de todas formas") y en Linux (`tar xzf`, `chmod +x`, dependencias
  `libxkbcommon`/OpenGL), cómo leer cada dato, `--report`, CSV para comparar Enabled vs Disabled, compilar desde
  el código, licencia. README.en.md: lo mismo en inglés.
- `docs/testing.md`: checklist manual de la sección 9 del diseño, con los comandos de comparación
  (`Get-Counter '\NUMA Node Memory(*)\Total MBytes'`, `numactl -H`, `numastat -m`).
- `docs/bios-guide.md`: dónde están las opciones NUMA en AMD (Mixed DIMM / NPS), Intel (SNC) y servidores.
- [ ] **Step 1:** generar ícono y capturas (desde el demo), escribir los documentos; `cargo build --release` pasa.
- [ ] **Step 2:** commit `docs: README, guía de BIOS, checklist de pruebas e ícono`.

### Task 13: Release automático y publicación

**Files:**
- Create: `.github/workflows/release.yml`

**Interfaces:**
- En push de tag `v*`: job `windows-latest` (`cargo build --release`, zip con `numa-monitor.exe`, `README.md`,
  `LICENSE`) y job `ubuntu-22.04` (glibc vieja para máxima compatibilidad; tar.gz con `numa-monitor`, `README.md`,
  `LICENSE`); job final que genera `SHA256SUMS.txt` y crea el Release con `softprops/action-gh-release`
  (borrador = no, prerelease si el tag contiene `-`). Notas del release = sección correspondiente de `CHANGELOG.md`.
- [ ] **Step 1:** crear el repo `numa-monitor` en el GitHub del autor y subir `main` (según cómo elija hacerlo).
- [ ] **Step 2:** CI en verde en Linux y Windows (incluye `windows_real_smoke`).
- [ ] **Step 3:** tag `v0.9.0` → verificar que el Release tiene los 3 archivos y que el `.exe` y el binario abren.
- [ ] **Step 4:** el autor corre `docs/testing.md` en su PC (Windows con la opción Enabled y Disabled, y CachyOS);
  corregir lo que aparezca, actualizar capturas con datos reales.
- [ ] **Step 5:** `CHANGELOG.md` → `1.0.0`, tag `v1.0.0`, Release público.
