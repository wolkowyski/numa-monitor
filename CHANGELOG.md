# Cambios

El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el proyecto usa
[versionado semántico](https://semver.org/lang/es/).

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
