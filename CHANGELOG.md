# Cambios

El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el proyecto usa
[versionado semántico](https://semver.org/lang/es/).

## [1.1.2] - 2026-12-05

### Cambiado

- Interfaz sobre eframe/egui 0.38 y egui_plot 0.39 (se actualizan juntas porque egui_plot depende de esa
  versión de egui); en Windows, crate `windows` 0.101; `dirs` 7.

## [1.1.1] - 2026-12-05

### Cambiado

- Dependencias actualizadas dentro de sus versiones compatibles.
- CI y releases con las versiones actuales de las actions; Dependabot propone las actualizaciones de crates y
  de actions.
- README con diagrama de arquitectura y sección de límites; la versión en inglés suma la tabla del veredicto y
  cómo está hecho.
- Los documentos de diseño pasan a `docs/diseno`.

## [1.1.0] - 2026-11-28

### Agregado

- Módulos de RAM: la app lee la tabla SMBIOS del firmware (en Windows sin administrador; en Linux, la tabla
  DMI) y muestra cada slot con su canal, tamaño, tipo, velocidad, fabricante y modelo.
- Reparto de canales: con RAM mezclada, cuánta memoria corre en doble canal y cuánta en un solo canal, y qué
  nodo es cada parte. Solo se afirma cuando coincide con los nodos que ve el sistema.
- Línea "Ahora mismo" dentro del cartel del veredicto: explica en vivo si todo entra en la RAM rápida o si los
  programas ya usan el nodo de solo memoria, y con NUMA desactivado recomienda qué buscar en la BIOS.
- Pestaña **Memoria** con la explicación del reparto, un diagrama por canal y la tabla de módulos.
- Los módulos, el reparto y la línea "Ahora mismo" también salen en `--report`, en el reporte copiado y en
  `--report --json`.

## [1.0.0] - 2026-11-28

Primera versión estable. El código es el mismo de la 0.9.0, ahora probado en hardware real.

### Probado

- Windows 11 25H2 con un Ryzen 5 7600 y RAM mezclada de 32 + 16 GB, con la opción NUMA en Enabled y en Disabled.
- CachyOS.

### Cambiado

- Los enlaces del README y de la app apuntan a `wolkowyski/numa-monitor`.

## [0.9.0] - 2026-11-28

Primera versión pública, para pruebas.

### Agregado

- Ventana con veredicto NUMA, tarjetas de RAM y CPU por nodo, historial, topología y estadísticas NUMA (Linux).
- Detección de nodos de solo memoria en Windows y Linux.
- Grabación de sesiones en CSV.
- Botón para copiar un reporte en Markdown.
- Modo consola: `--report` y `--report --json`.
- Modo demo con tres perfiles: `mixed`, `single` y `server`.
- Interfaz en español e inglés, tema oscuro y claro, opción de siempre visible.
- Releases automáticos para Windows x64 y Linux x64.
