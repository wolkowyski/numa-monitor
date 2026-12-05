# Monitor NUMA

[![CI](https://github.com/wolkowyski/numa-monitor/actions/workflows/ci.yml/badge.svg)](https://github.com/wolkowyski/numa-monitor/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/wolkowyski/numa-monitor)](https://github.com/wolkowyski/numa-monitor/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-egui-B7410E?logo=rust&logoColor=white)](https://github.com/emilk/egui)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

**Nodos NUMA, la RAM y el CPU de cada nodo en vivo, para Windows y Linux.**
Y una respuesta clara a la pregunta *"¿la opción NUMA de mi BIOS está funcionando?"*.

[English version](README.en.md)

![Resumen](docs/screenshots/resumen.png)

> Las capturas usan el modo demo (`--demo`), que simula una PC con RAM mezclada de 32 + 16 GB.

## Por qué existe

Tenía una PC con un Ryzen 5 7600 y RAM mezclada: un módulo de 32 GB y otro de 16 GB. En las placas AMD
existe la opción de BIOS **"Mixed DIMM config extended NUMA domain"**, que separa la memoria en dos zonas:

- **Nodo 0:** la zona rápida, en doble canal, con todos los núcleos.
- **Nodo 1:** la zona de un solo canal, **solo memoria, sin núcleos**.

El problema es que el Administrador de tareas y la interfaz de Coreinfo **no muestran los nodos sin núcleos**.
No había forma gráfica de comprobar si la opción hacía efecto. Monitor NUMA lee los datos directo del sistema
operativo, así que muestra todos los nodos, incluidos los de solo memoria.

También sirve para cualquier equipo con NUMA: servidores de varios sockets, Threadripper/EPYC con NPS,
Intel con SNC, etc.

## Qué muestra

- **Veredicto:** si NUMA está activo y qué tipo de configuración es, explicado en lenguaje simple.
- **Ahora mismo:** una línea en vivo que dice si todo entra en la RAM rápida o si los programas ya usan el
  nodo de solo memoria. Con NUMA desactivado y RAM mezclada, te dice qué opción buscar en la BIOS.
- **Memoria:** los módulos de RAM de cada slot (tamaño, tipo, velocidad, marca y modelo) y cuánta memoria
  corre en doble canal y cuánta en un solo canal.
- **RAM por nodo:** total, en uso, caché, libre y modificada.
- **CPU por nodo:** qué hilos pertenecen a cada nodo y cuánto se usa cada uno.
- **Historial:** gráfico de RAM y CPU por nodo de los últimos 2, 5 o 10 minutos.
- **Topología:** un diagrama de los nodos y, en Linux, la matriz de distancias NUMA.
- **Estadísticas NUMA (solo Linux):** cuánta memoria se sirve desde el nodo local y cuánta desde otro nodo.
- **Copiar reporte:** un resumen en Markdown listo para pegar en un foro o en un issue.
- **Grabar CSV:** guarda todo segundo a segundo, para comparar configuraciones.
- **Siempre visible**, para dejarlo en un segundo monitor mientras jugás o trabajás.
- Interfaz en **español e inglés**, tema oscuro y claro.

No necesita permisos de administrador ni root, y no instala nada.

![Memoria](docs/screenshots/memoria.png)

| Historial | Topología | Estadísticas NUMA |
|---|---|---|
| ![Historial](docs/screenshots/historial.png) | ![Topología](docs/screenshots/topologia.png) | ![Estadísticas](docs/screenshots/estadisticas.png) |

## Descarga

Bajá la última versión desde [Releases](../../releases/latest):

- **Windows 10/11 (x64):** `numa-monitor-vX.Y.Z-windows-x64.zip`
- **Linux (x64):** `numa-monitor-vX.Y.Z-linux-x64.tar.gz`

`SHA256SUMS.txt` tiene las sumas de verificación de cada archivo.

### Windows

1. Descomprimí el `.zip` y abrí `numa-monitor.exe`.
2. El ejecutable no está firmado digitalmente, así que la primera vez Windows SmartScreen puede mostrar un aviso.
   Hacé clic en **Más información → Ejecutar de todas formas**.

La ventana usa OpenGL. En máquinas virtuales o por escritorio remoto, donde a veces no hay OpenGL, la app se
relanza sola con DirectX 12 (`--renderer=wgpu`). Si igual no abre, `numa-monitor --report` funciona siempre.

### Linux

```bash
tar xzf numa-monitor-v*-linux-x64.tar.gz
cd numa-monitor-v*-linux-x64
chmod +x numa-monitor
./numa-monitor
```

Necesita las librerías gráficas habituales de un escritorio: `libxkbcommon` y OpenGL (en Wayland o X11).
Están instaladas en cualquier distro con escritorio.

## Cómo leer los datos

- **En uso:** memoria ocupada por programas y por el sistema.
- **Caché:** archivos que el sistema guardó en RAM para abrirlos más rápido. Se libera sola cuando un programa
  la necesita, así que cuenta como disponible. En Windows es la lista *standby*.
- **Libre:** memoria sin usar.
- **Modificada:** datos que todavía se tienen que escribir al disco.
- **Disponible:** libre + caché, lo que un programa puede usar ya mismo.
- **Hilos:** cada casilla es un hilo de CPU, coloreado según su uso (gris = sin carga, rojo = al máximo).
- **Distancias NUMA (Linux):** 10 es el acceso a la memoria del propio nodo. Cuanto más alto el número,
  más lento es llegar a esa memoria.
- **Doble canal / un solo canal:** con un módulo en cada canal, la memoria se lee de los dos a la vez (doble
  canal). Si un canal tiene más que el otro, lo que sobra se lee de un solo canal, que es más lento. Con
  16 + 32 GB, por ejemplo, 32 GB van en doble canal y 16 GB en un solo canal.
- **Ahora mismo:** "en uso" no cuenta la caché, porque el sistema la libera sola.
- **Módulos en Linux:** el sistema solo deja leer la tabla de módulos a root. Si la pestaña Memoria lo pide,
  `sudo numa-monitor --report` los muestra en la terminal (no hace falta abrir la ventana con sudo).

### ¿Qué significa el veredicto?

| Veredicto | Qué pasa |
|---|---|
| NUMA activo: el nodo X es de solo memoria | Típico de RAM mezclada con la opción de BIOS activada. Funciona. |
| NUMA activo: N nodos con CPU y memoria | Servidores, Threadripper/EPYC con NPS, Intel con SNC. |
| El sistema ve un solo nodo | NUMA está desactivado o el equipo no lo tiene. Ver la [guía de BIOS](docs/bios-guide.md). |

## Comparar NUMA activado y desactivado

1. Con la opción en **Enabled**, abrí Monitor NUMA, apretá **Grabar CSV** y jugá o trabajá un rato.
2. Cambiá la opción a **Disabled** en la BIOS y repetí lo mismo.
3. Los CSV quedan en `Documentos/NumaMonitor`, uno por sesión. Abrilos con LibreOffice, Python o Excel.

Los CSV usan coma como separador y punto decimal. En Excel configurado en español, importalos con
**Datos → Desde texto/CSV** para que cada dato quede en su columna.

## Modo consola

```bash
numa-monitor --report          # reporte en texto
numa-monitor --report --json   # lo mismo, en JSON
numa-monitor --demo            # datos simulados: mixed (por defecto), single, server
numa-monitor --demo=server
numa-monitor --renderer=wgpu   # Windows: dibujar con DirectX 12 en vez de OpenGL
numa-monitor --help
```

`--report` sirve para servidores sin escritorio y para pegar en un foro.

## Compilar desde el código

Hace falta [Rust](https://rustup.rs) estable.

```bash
git clone https://github.com/wolkowyski/numa-monitor
cd numa-monitor
cargo run --release            # o: cargo run --release -- --demo
cargo test
```

En Linux, para compilar también hacen falta los paquetes de desarrollo de la parte gráfica. En Debian y Ubuntu:
`libxkbcommon-dev libgl1-mesa-dev libwayland-dev libx11-dev libfontconfig1-dev`.

### Cómo está hecho

```mermaid
flowchart LR
    subgraph OS["Sistema operativo"]
        W["Windows<br/>API de topología, contadores<br/>NUMA Node Memory, SMBIOS"]
        L["Linux<br/>/sys/devices/system/node<br/>/proc, tabla DMI"]
    end
    W --> P["NumaProvider<br/>(Windows · Linux · demo)"]
    L --> P
    P --> S["Hilo de muestreo<br/>una lectura por intervalo"]
    S --> ST["Estado compartido<br/>muestra + historial"]
    S --> CSV["Grabación CSV"]
    ST --> V["Veredicto, diagnóstico en vivo<br/>y reparto de canales"]
    V --> UI["Ventana egui"]
    V --> R["--report / --json"]
```

La interfaz nunca espera al sistema: el hilo de muestreo lee los datos y la ventana solo dibuja el último estado. Cada sistema operativo es una implementación de `NumaProvider`, y el modo demo es otra, así que la interfaz y el veredicto se prueban sin hardware NUMA.

- **Rust + [egui](https://github.com/emilk/egui):** un solo código para los dos sistemas y un ejecutable chico.
- **Windows:** topología con `GetLogicalProcessorInformationEx` y `GetNumaHighestNodeNumber`, memoria por nodo
  con los contadores de rendimiento `NUMA Node Memory` (pedidos por su nombre en inglés, así que funcionan en
  Windows en cualquier idioma) y uso por hilo con `NtQuerySystemInformationEx`.
- **Linux:** solo lee archivos de `/sys/devices/system/node` y `/proc`.
- **Demo:** datos simulados para probar la interfaz sin hardware NUMA.

El diseño completo está en [`docs/diseno`](docs/diseno) y la lista de pruebas manuales en
[`docs/testing.md`](docs/testing.md).

## Límites

- **Probado en hardware real:** un solo equipo (Ryzen 5 7600, RAM de 32 + 16 GB) con Windows 11 25H2 y CachyOS. Los servidores con varios nodos con CPU se prueban con el modo demo y con copias de `/sys` en los tests, no con un equipo real. La lista completa está en [`docs/testing.md`](docs/testing.md).
- **Reparto de canales solo en AMD:** se interpreta el formato `P0 CHANNEL A` de las placas AMD, confirmado con una tabla real. En otras placas se ven los módulos, pero no el reparto, para no recomendar algo falso.
- **Linux:** la tabla de módulos necesita root, y las estadísticas NUMA solo existen en Linux.
- **Sin macOS ni ARM:** hay ejecutables para Windows x64 y Linux x64.
- **Sin firma digital:** por eso Windows SmartScreen avisa la primera vez.

## Licencia

[MIT](LICENSE) © 2026 Braian Wolkowyski
