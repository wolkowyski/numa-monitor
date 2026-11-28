# Monitor NUMA 1.1 — Diagnóstico en vivo y módulos de RAM: plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Sumar a Monitor NUMA la lectura de los módulos de RAM (SMBIOS), el reparto doble canal / un solo canal y una línea "Ahora mismo" en vivo, más una pestaña "Memoria".

**Architecture:** Igual que la 1.0: cada proveedor arma `Topology` (ahora con `memory: MemoryInfo`, leído una vez al arrancar); toda la lógica nueva es pura y testeable (`smbios`, `channels`, `diagnose`); la interfaz y el reporte solo la consumen.

**Tech Stack:** Rust estable, `eframe`/`egui` 0.37, `egui_plot` 0.38, `windows` 0.62 (ya tiene `Win32_System_SystemInformation`, donde está `GetSystemFirmwareTable`), `serde`/`serde_json`.

**Spec:** `docs/superpowers/specs/2026-11-28-diagnostico-y-modulos-design.md`

## Global Constraints

- Sin dependencias nuevas en `[dependencies]`.
- Windows 10/11 x64 sin admin; Linux x64 sin root. Nunca recomendar abrir la ventana con `sudo`.
- Todo texto visible va en `src/i18n.rs` con la macro `texts!`, en español (voseo, sin jerga) y en inglés.
- No se lee, guarda ni muestra ningún número de serie, asset tag ni UUID. Los fixtures tampoco los llevan.
- Canal reconocido **solo** con el formato `P<n> CHANNEL <letra>` (AMD); cualquier otro → sin canal.
- Umbrales: lleno entra ≥ 90 %, sale < 85 %; nodo de solo memoria en uso entra > 1 GiB, sale < 0,75 GiB; tolerancia del reparto 5 %.
- "En uso" = total − disponible (la caché no cuenta).
- El Resumen se ve igual que en la 1.0 salvo la línea "Ahora mismo" dentro del cartel.
- El texto del veredicto de la 1.0 (`verdict_*`) no cambia.
- Commits en español, Conventional Commits, sin líneas de atribución. Trabajar en la rama `feat/v1.1`.
- Comandos de verificación (PowerShell, desde la raíz del repo; `cargo` está en `%USERPROFILE%\.cargo\bin`):
  `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
  El código `#[cfg(target_os = "linux")]` solo se compila en la CI de GitHub: pushear la rama y revisar el job `ubuntu-22.04`.

## Review Focus

1. **Tabla SMBIOS con estructuras cortas o truncadas** (SMBIOS 2.x, firmware raro): el decodificador no puede leer fuera del largo declarado ni entrar en pánico; los campos que no entran quedan `None`. → test `estructura_corta_y_truncada` (Task 2).
2. **Módulos con tamaño desconocido (`0xFFFF`) junto a módulos conocidos:** no pueden contar como slot vacío ni romper el reparto; si un módulo instalado no tiene tamaño, no se calcula reparto. → test `tamano_desconocido_anula_reparto` (Task 5).
3. **Windows sin contadores de memoria por nodo (total `None`)**: el reparto no se afirma y la línea en vivo no aparece, sin pánicos. → tests `sin_totales_no_afirma` (Task 5) y `sin_totales_sin_linea` (Task 6).
4. **Valores justo en los umbrales (89 ↔ 91 %, 0,9 ↔ 1,1 GiB)**: la línea no alterna en muestras consecutivas. → test `histeresis_no_parpadea` (Task 6).
5. **Linux sin permisos para la tabla DMI**: la pestaña Memoria explica cómo verlos (`sudo numa-monitor --report`) y el reporte no falla. → test `dmi_sin_permiso_needs_root` (Task 4) y `reporte_memoria_no_disponible` (Task 7).

---

### Task 1: Modelo de módulos de memoria

**Files:**
- Modify: `src/model.rs` (tipos nuevos + campo `Topology::memory`)
- Modify: todo literal `Topology { … }` (`src/provider/win.rs`, `src/provider/linux/mod.rs`, `src/provider/demo.rs`, tests que la construyan: buscar con `rg "Topology \{"`)
- Modify: `src/verdict.rs` (`Level` deriva `Serialize`)

**Interfaces:**
- Produces (en `crate::model`):
  ```rust
  #[derive(Debug, Clone, PartialEq, Serialize)]
  pub struct MemoryModule {
      pub device_locator: String, pub bank_locator: String,
      pub size: Option<u64>,           // bytes; None = slot vacío
      pub size_unknown: bool,          // true si SMBIOS dijo 0xFFFF (instalado, tamaño desconocido)
      pub mem_type: Option<String>, pub speed_mts: Option<u32>, pub configured_mts: Option<u32>,
      pub manufacturer: Option<String>, pub part_number: Option<String>,
  }
  impl MemoryModule { pub fn is_installed(&self) -> bool } // size.is_some() || size_unknown
  #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)] pub enum MemorySource { Smbios, Udev, Demo }
  #[derive(Debug, Clone, PartialEq, Serialize)] pub enum MemoryUnavailable { NeedsRoot, NotSupported, Error(String) }
  #[derive(Debug, Clone, PartialEq, Serialize)] #[serde(tag = "status")]
  pub enum MemoryInfo {
      Known { modules: Vec<MemoryModule>, source: MemorySource },
      Unavailable { reason: MemoryUnavailable },
  }
  impl MemoryInfo { pub fn installed(&self) -> Vec<&MemoryModule> } // vacío si Unavailable
  // Topology suma: pub memory: MemoryInfo
  ```
- `crate::verdict::Level` pasa a derivar `Serialize`.

- [ ] **Step 1:** Crear la rama: `git switch -c feat/v1.1`.
- [ ] **Step 2: Test que falla** en `src/model.rs`: `modulos_instalados` — un `MemoryInfo::Known` con un módulo de 16 GiB, uno vacío (`size: None, size_unknown: false`) y uno desconocido (`size: None, size_unknown: true`) → `installed().len() == 2`; `MemoryInfo::Unavailable { reason: NeedsRoot }.installed().is_empty()`; `serde_json::to_value(&MemoryInfo::Known{..})["status"] == "Known"`.
- [ ] **Step 3:** `cargo test modulos_instalados` → falla (tipos no definidos).
- [ ] **Step 4:** Definir los tipos y el campo. Los proveedores ponen por ahora `MemoryInfo::Unavailable { reason: MemoryUnavailable::NotSupported }` (Tasks 3–5 lo reemplazan).
- [ ] **Step 5:** `cargo test` → todo pasa; `cargo clippy --all-targets -- -D warnings` limpio.
- [ ] **Step 6:** Commit `feat: modelo de módulos de memoria`.

### Task 2: Decodificador SMBIOS y fixture real

**Files:**
- Create: `src/smbios.rs` (+ `pub mod smbios;` en `src/lib.rs`)
- Create: `tests/fixtures/smbios/make_fixture.ps1`, `tests/fixtures/smbios/ryzen-mixed-type17.bin`

**Interfaces:**
- Consumes: `MemoryModule` (Task 1).
- Produces:
  ```rust
  /// Saca el encabezado de 8 bytes de RawSMBIOSData (u32 LE de largo en el offset 4).
  pub fn strip_windows_header(raw: &[u8]) -> Option<&[u8]>;
  /// Decodifica las estructuras tipo 17 de una tabla SMBIOS cruda (sin encabezado).
  pub fn parse_memory_devices(table: &[u8]) -> Vec<MemoryModule>;
  ```

Reglas del tipo 17 (offsets desde el inicio de la estructura; leer un campo solo si `offset + tamaño <= largo`):
`0x0C` Size (u16): `0` → vacío; `0xFFFF` → `size_unknown`; bit 15 = KB, si no MB; `0x7FFF` → `0x1C` Extended Size (u32, MB, bits 0–30).
`0x10` Device Locator, `0x11` Bank Locator, `0x17` Manufacturer, `0x1A` Part Number (índices de string, 1-based; 0 = ninguno).
`0x12` Memory Type: `0x18` DDR3, `0x1A` DDR4, `0x1B` LPDDR, `0x1C` LPDDR2, `0x1D` LPDDR3, `0x1E` LPDDR4, `0x22` DDR5, `0x23` LPDDR5; otro → `None`.
`0x15` Speed y `0x20` Configured Speed (u16): `0` → `None`; `0xFFFF` → `0x54` / `0x58` (u32).
Strings: recortar espacios; vacíos, `"Unknown"`, `"NO DIMM"`, `"Not Specified"` (sin distinguir mayúsculas) → `None` (para los locators, `""`). Un vacío nunca lleva fabricante ni modelo.
Recorrido: estructura = encabezado (tipo, largo, handle) + strings terminados en `\0` + `\0` final; cortar en el tipo 127 o al quedarse sin bytes. Nunca indexar fuera del buffer.

- [ ] **Step 1: Fixture.** `make_fixture.ps1` lee `GetSystemFirmwareTable('RSMB')`, quita el encabezado, conserva solo las estructuras tipo 17 y la 127, pone en `0` los índices de string de Serial (`0x18`), Asset Tag (`0x19`) y Firmware Version (`0x2B`, si entra en el largo), y reescribe la sección de strings con solo los referenciados. Correrlo en la PC de Braian: `powershell -ExecutionPolicy Bypass -File tests/fixtures/smbios/make_fixture.ps1 tests/fixtures/smbios/ryzen-mixed-type17.bin`.
- [ ] **Step 2: Tests que fallan** (en `src/smbios.rs`, con un helper `fn s17(len: u8, fields: &[(usize, &[u8])], strings: &[&str]) -> Vec<u8>` para armar estructuras):
  - `fixture_real_de_braian`: `parse_memory_devices(include_bytes!(…ryzen-mixed-type17.bin))` → 4 módulos; los instalados son `("DIMM 1","P0 CHANNEL A", 16 GiB, "DDR5", 6400, 6400, "Kingston", "KF556C40-16")` y `("DIMM 1","P0 CHANNEL B", 32 GiB, …, "KF564C32-32")`; los otros dos con `size: None`, `size_unknown: false`, fabricante y modelo `None`.
  - `fixture_sin_datos_privados`: recorrer el fixture; solo tipos 17 y 127; en cada tipo 17 los bytes `0x18`, `0x19` (y `0x2B` si entra) valen `0`.
  - `tamano_extendido_y_kb`: `0x7FFF` + extendido `32768` → 32 GiB; `0x8000 | 512` → 512 KiB; `0xFFFF` → `size: None, size_unknown: true`.
  - `velocidades_extendidas`: `0xFFFF` en `0x15`/`0x20` con `8000` en `0x54`/`0x58` → `Some(8000)`.
  - `estructura_corta_y_truncada`: tipo 17 de largo `0x15` (SMBIOS 2.3) → size y locators presentes, velocidades configuradas `None`; buffer cortado a la mitad de una estructura → devuelve las anteriores, sin pánico.
  - `strings_de_relleno`: `"  NO DIMM "`, `"Not Specified"` → `None`.
  - `encabezado_windows`: `strip_windows_header` con largo 10 y 18 bytes totales → slice de 10; largo mayor que el buffer → `None`.
- [ ] **Step 3:** `cargo test smbios` → fallan.
- [ ] **Step 4:** Implementar las dos funciones en `src/smbios.rs`.
- [ ] **Step 5:** `cargo test smbios` → pasan; clippy limpio.
- [ ] **Step 6:** Commit `feat: decodificador SMBIOS de módulos de memoria`.

### Task 3: Fuente de Windows

**Files:**
- Modify: `src/provider/win.rs` (función `memory_info()` + `Topology.memory`)
- Modify: `tests/windows_provider.rs`

**Interfaces:**
- Consumes: `strip_windows_header`, `parse_memory_devices` (Task 2).
- Produces: `WindowsProvider::topology()` con `memory: MemoryInfo::Known { source: Smbios, .. }`, o `Unavailable { reason: Error(msg) }` si la llamada falla o la tabla no trae tipo 17.

- [ ] **Step 1: Test que falla** — en `windows_real_smoke`: `let MemoryInfo::Known { modules, source } = &t.memory else { panic!(…) }; assert_eq!(*source, MemorySource::Smbios); assert!(!modules.is_empty());` y la suma de `size` de los instalados está dentro del 10 % de `ullTotalPhys` (Windows reserva un poco; en el runner de CI vale lo mismo).
- [ ] **Step 2:** `cargo test --test windows_provider` → falla.
- [ ] **Step 3:** `fn memory_info() -> MemoryInfo` con `GetSystemFirmwareTable(RSMB, 0, …)`: primera llamada con buffer vacío para el tamaño, segunda con el buffer; `RSMB` = `u32::from_be_bytes(*b"RSMB")`. Se llama una vez desde `topology()`.
- [ ] **Step 4:** `cargo test` → pasa. Correr también `cargo run --release -- --report` y comparar a ojo con `Get-CimInstance Win32_PhysicalMemory` (Task 7 lo imprime; acá alcanza con el `{t:#?}` del test: `cargo test --test windows_provider -- --nocapture`).
- [ ] **Step 5:** Commit `feat(windows): leer los módulos de RAM desde SMBIOS`.

### Task 4: Fuente de Linux (tabla DMI) y demo

**Files:**
- Modify: `src/provider/linux/mod.rs` (`memory_info()` con la raíz configurable)
- Modify: `src/provider/demo.rs` (módulos por perfil)
- Modify: `tests/linux_provider.rs`

**Interfaces:**
- Consumes: `parse_memory_devices` (Task 2).
- Produces: `LinuxProvider::topology()` lee `<root>/sys/firmware/dmi/tables/DMI`: OK → `Known { source: Smbios }`; `PermissionDenied` → `Unavailable { NeedsRoot }`; no existe → `Unavailable { NotSupported }`; otro error → `Error(msg)`.
  `DemoProvider` → `Known { source: Demo }`: `mixed` = `P0 CHANNEL A/DIMM 1` 16 GiB + `P0 CHANNEL B/DIMM 1` 32 GiB (DDR5, 6000/6000, `"Demo"`, `"DEMO-16"`/`"DEMO-32"`) + dos vacíos `DIMM 0`; `single` = 16 + 16 GiB en canales A y B; `server` = 8 × 32 GiB con bank locators `"P0 CHANNEL A"`… `"P0 CHANNEL H"` (8 canales: no da reparto).

- [ ] **Step 1: Tests que fallan:**
  - `tests/linux_provider.rs::dmi_desde_fixture` (`#[cfg(target_os = "linux")]`): copiar `fixtures/linux/mixed` a un `tempfile::tempdir()`, escribir ahí `sys/firmware/dmi/tables/DMI` con los bytes de `fixtures/smbios/ryzen-mixed-type17.bin` → `memory` es `Known` con 2 instalados.
  - `dmi_sin_permiso_needs_root` (`#[cfg(target_os = "linux")]`): archivo con permisos `0o000` → `Unavailable { NeedsRoot }`. Se saltea (return temprano) si el proceso corre como root, detectado con `MetadataExt::uid` de `/proc/self` == 0 (sin sumar `libc`).
  - `dmi_ausente_not_supported`: sin el archivo → `Unavailable { NotSupported }`.
  - `src/provider/demo.rs::demo_trae_modulos`: `mixed` → 2 instalados que suman 48 GiB; `server` → 8 instalados.
- [ ] **Step 2:** `cargo test demo_trae_modulos` → falla (los de Linux se ven en CI).
- [ ] **Step 3:** Implementar.
- [ ] **Step 4:** `cargo test` → pasa en Windows; pushear la rama (`git push -u origin feat/v1.1`) y confirmar que el job `ubuntu-22.04` de CI pasa.
- [ ] **Step 5:** Commit `feat: módulos de RAM en Linux (tabla DMI) y en el modo demo`.

### Task 5: Reparto de canales

**Files:**
- Create: `src/channels.rs` (+ `pub mod channels;`)

**Interfaces:**
- Consumes: `MemoryInfo`, `Topology`, `Sample` (modelo).
- Produces:
  ```rust
  pub const SPLIT_TOLERANCE: f64 = 0.05;
  /// "P0 CHANNEL A" (con espacios/mayúsculas variables) → Some("P0 CHANNEL A"); otro formato → None.
  pub fn channel_of(bank_locator: &str) -> Option<String>;
  #[derive(Debug, Clone, PartialEq, Serialize)]
  pub struct ChannelSplit { pub per_channel: Vec<(String, u64)>, pub dual: u64, pub single: u64, pub matches_nodes: bool }
  #[derive(Debug, Clone, PartialEq, Serialize)] #[serde(tag = "kind")]
  pub enum ChannelLayout { Unrecognized, OneChannel { total: u64 }, TwoChannels(ChannelSplit), ManyChannels }
  pub fn layout(memory: &MemoryInfo, topo: &Topology, sample: Option<&Sample>) -> ChannelLayout;
  ```

Reglas: `Unrecognized` si `memory` no es `Known`, si no hay instalados, si algún instalado tiene `size_unknown` o un canal no reconocido. `per_channel` ordenado por nombre, sumando módulos del mismo canal. Con dos canales `a ≤ b`: `dual = 2a`, `single = b − a`. `matches_nodes` = `single > 0` y existe en la topología un nodo sin CPUs con memoria cuyo total (de `sample`) está a ≤ 5 % de `single`, y la suma de los totales de los demás nodos está a ≤ 5 % de `dual`; sin muestra o con algún total `None` → `false`.

- [ ] **Step 1: Tests que fallan:**
  - `canal_amd`: `channel_of(" p0 channel a ")` → `Some("P0 CHANNEL A")`; `channel_of("Controller0-ChannelA-DIMM1")`, `channel_of("BANK 0")`, `channel_of("ChannelA")` → `None`.
  - `caso_braian`: módulos 16 GiB en A y 32 GiB en B; topología de 2 nodos (nodo 1 sin CPUs); muestra con totales 31,6 GiB y 16,0 GiB → `TwoChannels { per_channel: [("P0 CHANNEL A",16 GiB),("P0 CHANNEL B",32 GiB)], dual: 32 GiB, single: 16 GiB, matches_nodes: true }`.
  - `numa_desactivado`: mismos módulos, un nodo de 47,6 GiB → `matches_nodes: false`, `single: 16 GiB`.
  - `ram_pareja`: 16 + 16 → `single: 0`, `matches_nodes: false`.
  - `un_canal`: dos módulos en `P0 CHANNEL A` → `OneChannel { total }`.
  - `muchos_canales`: perfil server → `ManyChannels`.
  - `formato_intel_no_reconocido`: un módulo con `"Controller1-ChannelA-DIMM1"` → `Unrecognized`.
  - `tamano_desconocido_anula_reparto` (Review Focus 2): uno con `size_unknown` → `Unrecognized`.
  - `sin_totales_no_afirma` (Review Focus 3): caso Braian con totales `None` → `matches_nodes: false`.
  - `nodos_no_coinciden`: nodo 1 de 8 GiB → `matches_nodes: false`.
- [ ] **Step 2:** `cargo test channels` → fallan.
- [ ] **Step 3:** Implementar.
- [ ] **Step 4:** `cargo test channels` → pasan.
- [ ] **Step 5:** Commit `feat: reparto de la RAM entre doble canal y un solo canal`.

### Task 6: Diagnóstico en vivo

**Files:**
- Create: `src/diagnose.rs` (+ `pub mod diagnose;`)
- Modify: `src/i18n.rs` (textos `live_*`)

**Interfaces:**
- Consumes: `ChannelLayout` (Task 5), `Level` (verdict), `Topology`, `Sample`.
- Produces:
  ```rust
  pub const FULL_ENTER_PCT: f32 = 90.0;  pub const FULL_EXIT_PCT: f32 = 85.0;
  pub const IN_USE_ENTER: u64 = 1 << 30; pub const IN_USE_EXIT: u64 = 768 << 20;
  #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
  pub struct LiveState { pub cpu_node_full: bool, pub mem_only_in_use: bool }
  #[derive(Debug, Clone, PartialEq, Serialize)] #[serde(tag = "kind")]
  pub enum LiveKind {
      AllFast { cpu_node: u32, cpu_pct: f32, mem_node: u32, mem_used: u64 },
      MemOnlyInUse { cpu_node: u32, cpu_pct: f32, mem_node: u32, mem_used: u64 },
      CpuNodeFull { cpu_node: u32, cpu_pct: f32, mem_node: u32 },
      Spilling { cpu_node: u32, cpu_pct: f32, mem_node: u32, mem_used: u64 },
      MixedNumaOff { small: u64, large: u64, dual: u64, single: u64 },
      EvenChannels, OneChannel,
      BusiestNode { node: u32, pct: f32 },
  }
  #[derive(Debug, Clone, PartialEq, Serialize)]
  pub struct LiveLine { pub level: Level, pub kind: LiveKind }
  pub fn live(topo: &Topology, sample: &Sample, layout: &ChannelLayout, prev: LiveState) -> (Option<LiveLine>, LiveState);
  /// Titular y detalle opcional, en el idioma pedido.
  pub fn describe_live(line: &LiveLine, lang: Lang) -> (String, Option<String>);
  ```

Reglas (spec §5.5): con nodos sin CPUs, `cpu_node` = nodo con CPUs de mayor `used_pct`, `mem_node` = nodo sin CPUs con más bytes en uso; las dos banderas se actualizan con histéresis desde `prev` y eligen una de las 4 variantes (niveles: `AllFast` Ok, `MemOnlyInUse` Info, `CpuNodeFull` Info, `Spilling` Warn). Un solo nodo: `TwoChannels` con `single > 0` → `MixedNumaOff` (Info); `single == 0` → `EvenChannels` (Ok); `OneChannel` → `OneChannel` (Info); otro → `None`. Varios nodos todos con CPU → `BusiestNode` (Ok). Si falta algún `used_pct`/`used` necesario → `None` y el estado no cambia.

Textos nuevos (claves; redacción final según spec §5.5, con `{cpu_node}`, `{pct}`, `{mem_node}`, `{used}`, `{small}`, `{large}`, `{dual}`, `{single}`, `{node}`): `live_all_fast`, `live_mem_only_in_use`, `live_cpu_full`, `live_spilling`, `live_spilling_detail`, `live_mixed_numa_off`, `live_mixed_numa_off_detail` (nombra "Mixed DIMM config extended NUMA domain" como opción "en placas AMD AM5", sin repetir la lista de `verdict_single_detail`), `live_even`, `live_one_channel`, `live_busiest`. GB con un decimal y coma en español (`0,4 GB`), punto en inglés.

- [ ] **Step 1: Tests que fallan** (topologías y muestras armadas a mano, helper `fn mixed(node0_pct: f32, node1_used_gib: f64) -> (Topology, Sample)`):
  - `todo_rapido`: 49 % / 0,4 GiB, `prev` default → `AllFast`, Ok; `describe_live(…, Es).0` contiene `"49 %"` y `"0,4 GB"`.
  - `nodo1_en_uso_sin_lleno`: 49 % / 3,2 GiB → `MemOnlyInUse`, Info.
  - `lleno_sin_derrame`: 93 % / 0,4 GiB → `CpuNodeFull`, Info.
  - `derrame`: 93 % / 3,2 GiB → `Spilling`, Warn, con detalle `Some(_)`.
  - `histeresis_no_parpadea` (Review Focus 4): secuencia 91, 89, 91, 89 % con 3,2 GiB → `Spilling` las cuatro veces; luego 84 % → `MemOnlyInUse`. Secuencia 1,1 / 0,9 / 1,1 GiB a 49 % → `MemOnlyInUse` las tres; 0,7 GiB → `AllFast`.
  - `numa_apagado_mezclada`: un nodo, layout `TwoChannels{dual: 32, single: 16}` → `MixedNumaOff`, Info; el detalle en español contiene `"AM5"` y `"Mixed DIMM config extended NUMA domain"`.
  - `pareja` → `EvenChannels`; `un_canal` → `OneChannel`; `layout Unrecognized` con un nodo → `None`.
  - `servidor`: 4 nodos con CPU, el 2 al 78 % → `BusiestNode { node: 2, .. }`.
  - `sin_totales_sin_linea` (Review Focus 3): totales `None` → `(None, prev)`.
- [ ] **Step 2:** `cargo test diagnose` → fallan.
- [ ] **Step 3:** Implementar `live`, `describe_live` y los textos en `ES` y `EN`.
- [ ] **Step 4:** `cargo test` → pasan, incluido `i18n::tests::textos_completos`.
- [ ] **Step 5:** Commit `feat: diagnóstico en vivo con histéresis`.

### Task 7: Reporte con módulos y estado actual

**Files:**
- Modify: `src/report.rs`, `src/i18n.rs` (textos `mem_*` del reporte)

**Interfaces:**
- Consumes: `layout` (Task 5), `live`/`describe_live` (Task 6), `MemoryInfo`.
- Produces: `to_text`, `to_markdown`, `to_json` con las mismas firmas. El estado en vivo se calcula con `LiveState::default()`.
  `pub fn fmt_module(m: &MemoryModule, lang: Lang) -> String` (también lo usa la Task 8).

Contenido: debajo del veredicto, la línea "Ahora mismo" (`[✓]`/`[i]`/`[!]` en texto, igual que el veredicto). Al final, sección de módulos: una línea por slot `"<bank> / <device>: <tamaño> <tipo> <velocidad> MT/s <fabricante> <modelo>"` o `"…: vacío"`; si `TwoChannels` con `matches_nodes` o un solo nodo con `single > 0`: `"Doble canal: 32.0 GiB · Un solo canal: 16.0 GiB"`. `Unavailable(NeedsRoot)` → texto que indica `sudo numa-monitor --report`. JSON: suma `"live": { "level", "kind"…, "text" }` y `"channels": <ChannelLayout>`; `topology.memory` sale solo del modelo.

- [ ] **Step 1: Tests que fallan:**
  - `texto_con_modulos`: demo mixed, Es → contiene `"P0 CHANNEL B / DIMM 1: 32.0 GiB DDR5"`, `"vacío"` y `"Doble canal: 32.0 GiB"`.
  - `markdown_con_tabla_de_modulos`: contiene una fila por slot.
  - `json_con_memoria_y_live`: `v["topology"]["memory"]["status"] == "Known"`, `v["channels"]["kind"] == "TwoChannels"`, `v["live"]["kind"]` presente.
  - `reporte_memoria_no_disponible` (Review Focus 5): topología con `Unavailable{NeedsRoot}` → el texto contiene `"sudo numa-monitor --report"` y no hay sección de canales.
- [ ] **Step 2:** `cargo test report` → fallan.
- [ ] **Step 3:** Implementar.
- [ ] **Step 4:** `cargo test` → pasa; `cargo run --release -- --report` en la PC de Braian muestra sus dos módulos, los dos slots vacíos y `Doble canal: 32.0 GiB · Un solo canal: 16.0 GiB`.
- [ ] **Step 5:** Commit `feat: módulos y estado actual en el reporte`.

### Task 8: Interfaz — línea "Ahora mismo" y pestaña Memoria

**Files:**
- Modify: `src/ui/mod.rs` (estado `live_state`, línea en el cartel, `Tab::Memory`)
- Create: `src/ui/memory.rs`
- Modify: `src/i18n.rs` (`tab_memory`, `mem_*` de la pestaña)

**Interfaces:**
- Consumes: `layout`, `live`, `describe_live`, `fmt_module`, `theme::level_colors`, `theme::node_color`.
- Produces: `pub fn ui::memory::show(ui: &mut Ui, t: &Texts, lang: Lang, topo: &Topology, s: &Sample)`.

Comportamiento (spec §6): `App` guarda `live_state: LiveState` y lo actualiza en cada cuadro con la última muestra. La línea va debajo del titular del primer cartel, con un punto de `level_colors(line.level, dark).1`; su detalle aparece con **Mostrar explicación**. Pestaña "Memoria" entre Topología y Estadísticas NUMA, siempre visible. Contenido: explicación (2–4 oraciones según `ChannelLayout` y `matches_nodes`), diagrama de canales solo con `TwoChannels` (barra por canal proporcional, parte doble con `node_color` del nodo con CPUs, parte simple con el del nodo sin CPUs si `matches_nodes`, si no un gris), tabla de módulos (`egui::Grid`: Slot, Canal, Tamaño, Tipo, Velocidad, Fabricante, Modelo; vacíos con `RichText::weak()`), fuente en letra chica. `Unavailable` → solo el mensaje (`NeedsRoot`: explica `sudo numa-monitor --report`, nunca abrir la ventana con sudo).

- [ ] **Step 1:** Implementar la línea en el cartel y verificar: `cargo run --release` → la línea dice "Ahora: todo entra en la RAM rápida (nodo 0 al …)". `cargo run --release -- --demo=single` → "Tu RAM es pareja…".
- [ ] **Step 2:** Implementar la pestaña. Verificar con `cargo run --release` (datos reales: 2 módulos + 2 vacíos, diagrama A = 16 doble, B = 16 doble + 16 simple), `-- --demo=server` (tabla de 8, sin diagrama) y con tema claro y oscuro, en español e inglés (Ajustes).
- [ ] **Step 3:** Capturas para el README: pestaña Memoria en `--demo` en español e inglés → `docs/screenshots/memoria.png`, `docs/screenshots/memory-en.png` (ventana 1000×680, sin rutas personales visibles).
- [ ] **Step 4:** `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` → limpios.
- [ ] **Step 5:** Commit `feat(ui): línea "Ahora mismo" y pestaña Memoria`.

### Task 9: Documentación y versión 1.1.0

**Files:**
- Modify: `Cargo.toml` y `Cargo.lock` (versión `1.1.0`), `CHANGELOG.md`, `README.md`, `README.en.md`, `docs/testing.md`

- [ ] **Step 1:** `CHANGELOG.md`: sección `## [1.1.0] - <fecha>` con Agregado (módulos de RAM, reparto de canales, "Ahora mismo", pestaña Memoria, módulos en el reporte).
- [ ] **Step 2:** README (es/en): en "Qué muestra", los ítems nuevos; en "Cómo leer los datos", qué significa doble canal / un solo canal y la línea "Ahora mismo"; nota de Linux (módulos solo con permisos: `sudo numa-monitor --report`); la captura nueva.
- [ ] **Step 3:** `docs/testing.md`: puntos para la pestaña Memoria y la línea en vivo (Enabled, Disabled, CachyOS con y sin sudo).
- [ ] **Step 4:** `cargo test` → pasa (la versión no rompe nada). Commit `docs: versión 1.1.0`.
- [ ] **Step 5:** Pushear `feat/v1.1`, CI verde en los dos sistemas, merge a `main` y tag `v1.1.0` **solo con el OK de Braian** después de su prueba en Enabled, Disabled y CachyOS.

### Task 10 (condicional): Fuente udev en Linux

Solo si la salida de `udevadm info -q property -p /sys/devices/virtual/dmi/id | grep MEMORY_DEVICE` en CachyOS, **sin sudo**, muestra los módulos. Si no, esta tarea se descarta y Linux queda con DMI o `NeedsRoot`.

**Files:** Modify `src/provider/linux/mod.rs` y `src/provider/linux/parse.rs`; fixture `tests/fixtures/linux/udev/dmi-id` con la salida real de Braian (sin `MEMORY_DEVICE_*_SERIAL_NUMBER` ni `*_ASSET_TAG`).

**Interfaces:** `pub fn parse::parse_udev_memory(text: &str) -> Vec<MemoryModule>` (líneas `KEY=VALUE` del archivo de udev; prefijo `E:` si viene de `/run/udev/data`). Se usa cuando la tabla DMI da `PermissionDenied`, con `source: Udev`.

- [ ] **Step 1:** Confirmar con Braian el archivo exacto (`ls /run/udev/data | grep dmi`) y guardar el fixture.
- [ ] **Step 2: Test que falla:** `udev_desde_fixture` → los mismos 2 módulos instalados que el fixture SMBIOS (tamaños, tipo, velocidad configurada, fabricante, modelo, locators).
- [ ] **Step 3:** Implementar; en CI pasa el job de Linux.
- [ ] **Step 4:** Commit `feat(linux): módulos de RAM sin root desde la base de datos de udev`.
