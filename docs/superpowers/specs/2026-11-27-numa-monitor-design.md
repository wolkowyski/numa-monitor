# Monitor NUMA — Documento de diseño

Fecha: 2026-11-27 · Autor: Braian Wolkowyski · Estado: borrador para aprobar

## 1. Qué es y por qué

Una app de escritorio para **Windows y Linux** que muestra, en vivo, los **nodos NUMA** de la PC y
**la RAM de cada nodo**, y que responde con claridad a la pregunta *"¿la opción NUMA de mi BIOS está
funcionando?"*.

Nació de un caso real: una PC con un Ryzen 5 7600 y RAM mezclada (32 GB + 16 GB). La opción de BIOS
*"Mixed DIMM config extended NUMA domain"* separa la zona de doble canal (nodo 0, con todos los
núcleos) de la zona de un solo canal (nodo 1, **solo memoria, sin núcleos**). El Administrador de
tareas y la interfaz de Coreinfo **no muestran nodos sin núcleos**, así que el usuario no tiene forma
gráfica de comprobar que la opción hizo efecto. La primera versión (PowerShell + C# embebido, solo
Windows) resolvió eso y funcionó bien; esta versión la convierte en un proyecto público, completo y
multiplataforma.

**Para quién:** primero, cualquiera que activó una opción NUMA (RAM mezclada, Threadripper/EPYC con
NPS, Intel SNC, servidores de varios sockets) y quiere verificarla; segundo, quien quiera **monitorear**
cómo se reparte la RAM y el CPU entre nodos (por ejemplo, comparar un juego con la opción activada y
desactivada).

**Éxito se ve así:** alguien descarga un solo archivo, lo abre sin instalar nada ni ser administrador,
y en 5 segundos ve sus nodos, cuánta RAM tiene y usa cada uno, y un veredicto claro.

## 2. Objetivos, no-objetivos y anti-objetivos

**Objetivos**
- Detectar todos los nodos NUMA, **incluidos los de solo memoria**.
- RAM por nodo en vivo: total, en uso, disponible y desglose (caché/standby, libre, modificada) según
  lo que exponga cada sistema.
- CPU por nodo: qué hilos pertenecen a cada nodo y el uso de cada hilo.
- Historial (gráfico de los últimos minutos) de RAM y CPU por nodo.
- **Veredicto de verificación** con explicación en lenguaje simple.
- Grabar sesiones en CSV para comparar configuraciones.
- Modo consola (`--report`) en texto o JSON, para servidores sin interfaz y para compartir en foros.
- Releases descargables para Windows x64 y Linux x64, generados automáticamente.

**No-objetivos (por ahora)**
- Cambiar opciones de BIOS o del sistema.
- Fijar afinidad de procesos o "optimizar" la RAM (liberar caché, etc.).
- macOS (no tiene NUMA expuesto) y ARM64 (se puede sumar después).
- Instalador: es un ejecutable portable.

**Anti-objetivos (aunque funcione, sería un fracaso si…)**
- Pide permisos de administrador/root para lo básico.
- Consume mucha RAM o CPU (un monitor no debería alterar lo que mide; meta: < 40 MB de RAM, < 1 % de CPU
  a 1 s de intervalo).
- Da un veredicto falso ("NUMA activo" cuando no lo está, o al revés) o confunde con jerga.
- Se cae en una PC sin NUMA, en una VM o en un contenedor: ahí tiene que mostrar "1 nodo" y explicar.

## 3. Restricciones

- **Lenguaje y UI:** Rust estable + `eframe`/`egui` (+ `egui_plot` para gráficos). Un solo código
  para ambos sistemas.
- **Sin dependencias en tiempo de ejecución:** un `.exe` en Windows; un binario en Linux (enlazado a
  las librerías gráficas estándar del sistema: X11/Wayland + OpenGL).
- **Windows 10/11 x64.** Sin admin. Debe soportar más de 64 hilos (grupos de procesadores).
- **Linux x64** con kernel que exponga `/sys/devices/system/node` (todos los modernos). Sin root.
- **Entorno de desarrollo:** desde la nube se compila y testea la versión Linux; la de Windows se
  compila en GitHub Actions (runner `windows-latest`) y se prueba en la PC real del autor.
- **Licencia:** MIT.

## 4. Enfoques considerados

| Enfoque | A favor | En contra | Decisión |
|---|---|---|---|
| **Rust + egui** | Un solo código, ejecutable chico (~5–10 MB), muy poca RAM, sin runtime, buena imagen en portfolio | Reescritura total; Windows solo se compila en CI | **Elegido** |
| Python + Qt (PySide6) | Rápido de escribir, fácil de modificar | ~50 MB, 80–150 MB de RAM, antivirus suelen marcar los .exe de PyInstaller | Descartado |
| Dos apps (PowerShell/C# + Linux aparte) | Reusa la versión que ya anda | Doble mantenimiento, funciones desparejas | Descartado |
| C#/.NET + Avalonia | Reusa la lógica C# | No se pueden bajar paquetes NuGet desde el entorno de desarrollo → no testeable | Descartado |

Braian eligió Rust + egui por recomendación: es un monitor de RAM que no debería pesar, y un archivo
chico que se abre sin instalar genera confianza en usuarios desconocidos.

## 5. Arquitectura

```
                 ┌──────────────────────────────┐
                 │  UI (egui)    /  CLI --report │
                 └──────────────┬───────────────┘
                                │ lee Snapshot + Historial
                 ┌──────────────┴───────────────┐
                 │  Núcleo: Sampler (hilo propio)│── CSV logger
                 │  Historial (ring buffer)      │
                 │  Verificador (veredicto)      │
                 └──────────────┬───────────────┘
                                │ trait NumaProvider
       ┌────────────────────────┼────────────────────────┐
┌──────┴──────┐          ┌──────┴──────┐          ┌──────┴──────┐
│  Windows    │          │   Linux     │          │   Demo      │
│ kernel32 +  │          │ /sys/.../   │          │ datos       │
│ PDH + ntdll │          │ node, /proc │          │ simulados   │
└─────────────┘          └─────────────┘          └─────────────┘
```

### 5.1 Modelo de datos (independiente del sistema)

- `Topology`: lista de `Node { id, cpus: Vec<CpuId>, has_memory, total_bytes }`, `distances:
  Option<Matrix>`, `os`, `cpu_model`, `logical_cpus`.
- `Sample` (cada tick): por nodo `NodeMem { total, available, used, cached/standby: Option,
  free: Option, modified: Option }`; por CPU `usage_pct`; en Linux además `NumaStat { hit, miss,
  foreign, local, other }` por nodo (contadores acumulados → se muestran como tasa por segundo).
- Los campos que un sistema no expone son `Option` y la UI los oculta, nunca inventa valores.

### 5.2 `trait NumaProvider`

```rust
trait NumaProvider {
    fn topology(&self) -> Result<Topology>;
    fn sample(&mut self) -> Result<Sample>;   // el uso de CPU sale del delta con la muestra anterior
}
```

**Windows** (crate `windows`):
- Topología: `GetNumaHighestNodeNumber`, `GetLogicalProcessorInformationEx(RelationNumaNode)` para
  el mapeo nodo→CPU con grupos de procesadores (>64 hilos). Un nodo sin CPUs igual existe si
  `GetNumaAvailableMemoryNodeEx` responde.
- Memoria por nodo: contadores PDH `\NUMA Node Memory(*)\Total MBytes`, `Available MBytes`,
  `Free & Zero Page List MBytes`, `Standby List MBytes`, `Modified List MBytes`. Respaldo si PDH
  falla: `GetNumaAvailableMemoryNodeEx` (solo disponible).
- Uso por CPU: `NtQuerySystemInformation(SystemProcessorPerformanceInformation)` (como la v1), o PDH
  `\Processor Information(*)\% Processor Utility`; el **mapeo nodo↔CPU sale siempre de la API de
  topología**, no del nombre de la instancia del contador.
- Distancias: Windows no las expone de forma práctica → `None`.

**Linux** (solo lectura de archivos, sin crates de sistema):
- Nodos: `/sys/devices/system/node/online` y `has_memory`, `has_cpu`.
- CPUs: `/sys/devices/system/node/nodeN/cpulist` (formato `0-5,12-17`).
- Memoria: `/sys/devices/system/node/nodeN/meminfo` (`MemTotal`, `MemFree`, `MemUsed`, `FilePages`,
  `Active(file)`, `Inactive(file)`, `Dirty`…). Disponible ≈ `MemFree + FilePages` reclamable; se
  documenta la fórmula en el código.
- Distancias: `/sys/devices/system/node/nodeN/distance`.
- `numastat`: `/sys/devices/system/node/nodeN/numastat`.
- Uso por CPU: `/proc/stat` (deltas).
- Si no existe `/sys/devices/system/node` (kernel sin NUMA): un solo nodo armado desde
  `/proc/meminfo` y `/proc/stat`.

**Demo** (`--demo`): simula una PC como la del autor (nodo 0: 12 hilos + 32 GB; nodo 1: 0 hilos +
16 GB) con carga variable. Sirve para capturas, para probar la UI sin hardware NUMA y para tests.
También `--demo=single` (1 nodo) y `--demo=server` (4 nodos con CPUs).

### 5.3 Sampler e historial

- Hilo propio que llama a `sample()` cada intervalo (0,5 / 1 / 2 / 5 s; por defecto 1 s) y publica
  la última muestra en un `Arc<Mutex<…>>`; la UI solo lee (nunca bloquea la ventana).
- Historial: ring buffer de 10 minutos por nodo (RAM usada %, CPU promedio %).
- Si una lectura falla, se muestra un aviso en la barra de estado y se sigue con la siguiente.

### 5.4 Verificador (el veredicto)

Reglas, en orden, con texto claro para cada caso:

| Situación | Veredicto |
|---|---|
| ≥ 2 nodos y alguno **sin CPUs** con memoria | ✅ "NUMA activo: el nodo X es de solo memoria (típico de RAM mezclada con la opción de BIOS activada)" |
| ≥ 2 nodos, todos con CPUs | ✅ "NUMA activo: N nodos con CPU y memoria (típico de servidores, Threadripper/EPYC con NPS, Intel SNC)" |
| 1 nodo | ℹ️ "Windows/Linux ve un solo nodo: la opción NUMA está desactivada o tu equipo no la tiene" + qué opciones buscar en la BIOS |
| Nodo con CPUs pero sin memoria | ⚠️ aviso explicativo (configuración rara, posible módulo mal detectado) |
| Totales por nodo muy desparejos respecto de los módulos | ℹ️ solo informativo, nunca error |

Además: botón **"Copiar reporte"** (Markdown) con sistema, CPU, nodos, RAM por nodo y veredicto,
para pegar en un foro o issue.

## 6. Interfaz

Ventana única, tema oscuro por defecto (con claro), idioma **español o inglés según el sistema**
(selector manual en ajustes). Colores consistentes por nodo en toda la app.

```
┌ Monitor NUMA ───────────────────────────────────────── [⚙] ┐
│ ✅ NUMA activo — 2 nodos. El nodo 1 es de solo memoria.  [Copiar reporte] │
├──────────────────────────────┬─────────────────────────────┤
│ Nodo 0  ● 12 hilos           │ Nodo 1  ● solo memoria       │
│ RAM ████████░░ 21.4/32 GB    │ RAM █░░░░░░░░ 0.8/16 GB       │
│  en uso · caché · libre      │  en uso · caché · libre       │
│ CPU ▦▦▦▦▦▦▦▦▦▦▦▦  avg 18 %    │ CPU —  (sin núcleos)          │
├──────────────────────────────┴─────────────────────────────┤
│ [Resumen] [Historial] [Topología] [Estadísticas NUMA*]      │
│  gráfico RAM % y CPU % por nodo (últimos 2/5/10 min)        │
├─────────────────────────────────────────────────────────────┤
│ Intervalo [1 s ▾]  ☐ Siempre visible  ⏺ Grabar CSV   Estado │
└─────────────────────────────────────────────────────────────┘
 * solo Linux
```

Pestañas:
- **Resumen:** las tarjetas de arriba + gráfico corto.
- **Historial:** gráfico grande, ventana de 2/5/10 min, ver RAM o CPU, por nodo.
- **Topología:** diagrama nodo → hilos → memoria; en Linux, matriz de distancias con colores.
- **Estadísticas NUMA (Linux):** tasas de `numa_hit`/`numa_miss`/`other_node` por nodo, con una línea
  de explicación de qué significa cada una.

Hilos en las tarjetas: grilla de casillas con color según uso (heatmap), tooltip con número y %.

## 7. CSV y CLI

- **CSV:** se elige carpeta (por defecto Documentos/`NumaMonitor`), un archivo por sesión
  `numa-AAAAMMDD-HHMMSS.csv`, una fila por nodo por muestra:
  `timestamp, node, mem_total_mb, mem_used_mb, mem_available_mb, cached_mb, free_mb, modified_mb,
  cpu_avg_pct, numa_hit_s, numa_miss_s` (vacío donde no aplica).
- **CLI:** `numa-monitor --report [--json]` imprime topología + muestra + veredicto y sale (código 0).
  `--demo[=perfil]`, `--version`, `--help`. En Windows el `.exe` es de subsistema gráfico; con
  `--report` se engancha a la consola padre (`AttachConsole`) para que el texto se vea.

## 8. Repositorio

```
numa-monitor/
├─ src/
│  ├─ main.rs          (args → GUI o CLI)
│  ├─ model.rs         (Topology, Sample, …)
│  ├─ provider/{mod.rs, linux.rs, windows.rs, demo.rs}
│  ├─ sampler.rs  history.rs  verdict.rs  report.rs  csv_log.rs  i18n.rs
│  └─ ui/{mod.rs, cards.rs, history.rs, topology.rs, numastat.rs, settings.rs}
├─ tests/fixtures/linux/   (árboles /sys falsos: 1 nodo, RAM mezclada, 4 nodos, sin NUMA)
├─ assets/                 (ícono, capturas)
├─ docs/                   (guía de la BIOS, cómo leer cada dato, este diseño)
├─ .github/workflows/ci.yml       (fmt, clippy, tests en Linux y Windows en cada push/PR)
├─ .github/workflows/release.yml  (tag v* → .zip Windows + .tar.gz Linux + checksums → Release)
├─ README.md (español) · README.en.md · LICENSE (MIT) · CHANGELOG.md
└─ Cargo.toml
```

## 9. Testeo

- **Unit tests** de todo lo que no depende del hardware: parsers de Linux (`cpulist`, `meminfo`,
  `distance`, `numastat`, `/proc/stat`), cálculo de uso de CPU por deltas, historial, reglas del
  veredicto, formato del reporte y del CSV.
- **Tests con fixtures:** el proveedor Linux apuntado a árboles `/sys` falsos (incluido uno idéntico
  al caso 32+16 del autor) para verificar topología y veredicto de punta a punta.
- **CI en Windows:** compila y corre los tests; un test de humo llama al proveedor real de Windows en
  el runner (1 nodo) y verifica que no falla y que la suma de memoria ≈ RAM total.
- **Pruebas manuales del autor** (checklist en `docs/testing.md`): Windows con la opción activada y
  desactivada, y CachyOS; verificar veredicto, números contra `Get-Counter` / `numactl -H`, CSV,
  `--report`, siempre visible, consumo de la propia app.
- Medir el propio consumo (RAM/CPU) antes del release.

## 10. Release

- Versionado semántico; primer release público `v1.0.0` (antes, `v0.x` para pruebas).
- Artefactos: `numa-monitor-vX.Y.Z-windows-x64.zip` (exe con ícono y metadatos de versión),
  `numa-monitor-vX.Y.Z-linux-x64.tar.gz`, `SHA256SUMS.txt`.
- El exe no va firmado: el README explica el aviso de SmartScreen ("Más información → Ejecutar de
  todas formas").
- Publicación en el GitHub del autor. **Pendiente:** acceso al repo (conectar GitHub en esta sesión o
  que el autor suba el código él mismo).

## 11. Decisiones de diseño revisables

- Nombre: repo `numa-monitor`, app "Monitor NUMA" / "NUMA Monitor".
- Interfaz bilingüe ES/EN automática; README principal en español con versión en inglés.
- Licencia MIT.
- Intervalo por defecto 1 s; historial de 10 min.
- Sin instalador; sin auto-actualización en v1.
- Solo x64.

## 12. Lo que queda a criterio del que construye

- Versiones exactas de crates, estructura interna de módulos de UI, paleta exacta de colores por
  nodo, ícono, textos finales de ayuda (respetando el tono: claro, sin jerga, con la explicación al
  lado del dato).
