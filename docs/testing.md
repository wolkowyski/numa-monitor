# Pruebas manuales

Los tests automáticos (`cargo test`) cubren los parsers, el veredicto, el CSV, el reporte y el muestreo, y en CI
corren en Linux y en Windows. Lo que depende del hardware real se prueba a mano con esta lista.

Marcá cada punto y anotá cualquier diferencia.

## Probado hasta ahora

| Versión | Equipo | Resultado |
|---|---|---|
| 0.9.0 | Windows 11 25H2 (build 26200), Ryzen 5 7600, RAM 32 + 16 GB, NUMA en Enabled | Veredicto "nodo 1 de solo memoria", ventana y `--report` correctos. La app usa unos 130 MB de RAM (la mayor parte es el driver de OpenGL). |
| 0.9.0 | El mismo equipo con NUMA en Disabled | Veredicto "un solo nodo", correcto. |
| 0.9.0 | CachyOS, el mismo equipo | Funciona. |
| 1.1.0 | Windows 11 25H2, el mismo equipo | Línea "Ahora" y pestaña Memoria correctas: 4 slots (2 vacíos), reparto de 32 GB en doble canal y 16 GB en un solo canal. |
| 1.1.1 | Windows 11 25H2, el mismo equipo, NUMA en Enabled | `--report` coincide con `Get-Counter` (32 405 y 16 351 MB por nodo) y con `Win32_PhysicalMemory` (16 + 32 GB a 6400 MT/s). La ventana abre en modo demo. |
| 1.1.2 | Windows 11 25H2, el mismo equipo, NUMA en Enabled | Con egui 0.38: `--report` sin cambios (nodo 0 con 31,6 GiB y nodo 1 de solo memoria), la ventana abre con datos reales y en modo demo (Linux con Xvfb). |

Falta probar: Windows 10 (build 19045 o anterior), equipos con varios nodos con CPU (servidores, Threadripper/EPYC),
la pestaña Memoria en Linux y placas Intel (su formato de canal todavía no se interpreta).

## Windows

### Con la opción NUMA activada (Enabled)

- [ ] El `.exe` abre con doble clic, sin pedir permisos de administrador.
- [ ] El veredicto dice lo que corresponde. Con RAM mezclada: *"NUMA activo: el nodo 1 es de solo memoria"*.
- [ ] El total de cada nodo coincide con lo que da PowerShell:
      ```powershell
      Get-Counter '\NUMA Node Memory(*)\Total MBytes'
      ```
      (en Windows en español el contador puede llamarse distinto, pero los números tienen que ser los mismos).
- [ ] El nodo 0 muestra todos los hilos del procesador y el nodo 1 dice "solo memoria".
- [ ] Las casillas de los hilos cambian de color al abrir un programa pesado.
- [ ] El historial dibuja líneas después de unos segundos.
- [ ] **Copiar reporte** y pegar en el Bloc de notas: se ve el reporte completo.
- [ ] **Siempre visible:** la ventana queda encima de otras aplicaciones.
- [ ] **Grabar CSV:** se crea un archivo en `Documentos\NumaMonitor` con una fila por nodo por segundo.
- [ ] **Abrir carpeta** abre el Explorador en esa carpeta.
- [ ] Desde una terminal: `numa-monitor.exe --report` imprime el reporte en la misma terminal.
- [ ] Cerrar y volver a abrir: se mantienen el idioma, el tema, el intervalo y la carpeta.
- [ ] Consumo de la propia app en el Administrador de tareas: anotar MB de memoria y % de CPU con intervalo de 1 s.

### Memoria y "Ahora mismo" (1.1)

- [ ] La pestaña **Memoria** muestra los mismos módulos que
      `Get-CimInstance Win32_PhysicalMemory | Select BankLabel, DeviceLocator, Capacity, ConfiguredClockSpeed, PartNumber`,
      incluidos los slots vacíos.
- [ ] Con RAM mezclada y NUMA en Enabled: el diagrama muestra la parte en doble canal y la de un solo canal,
      y la explicación nombra el nodo de cada una.
- [ ] La línea "Ahora" del cartel cambia al abrir programas pesados (por ejemplo, un juego) y no parpadea.
- [ ] **Copiar reporte** y `--report` incluyen los módulos y la línea "Ahora".

### Windows 10

- [ ] En Windows 10 (build 19045 o anterior) la app abre y muestra los nodos. Usa otra forma de leer la
      topología que Windows 11, así que conviene probarlo aparte, aunque sea en una máquina virtual.

### Con la opción NUMA desactivada (Disabled)

- [ ] El veredicto dice *"El sistema ve un solo nodo"* y explica qué buscar en la BIOS.
- [ ] Un solo nodo con todos los hilos y toda la RAM.
- [ ] Con RAM mezclada, la línea "Ahora" dice *"Tenés RAM mezclada… y NUMA desactivado"* y la pestaña
      **Memoria** explica que el sistema no sabe cuál parte es la rápida.

## Linux (CachyOS, Ubuntu, etc.)

- [ ] `./numa-monitor` abre la ventana en Wayland y en X11.
- [ ] Los números coinciden con:
      ```bash
      numactl -H
      numastat -m
      ```
- [ ] La pestaña **Estadísticas NUMA** aparece y los valores cambian con el tiempo.
- [ ] La pestaña **Topología** muestra la matriz de distancias igual a la de `numactl -H`.
- [ ] `./numa-monitor --report` y `./numa-monitor --report --json` funcionan sin ventana.
- [ ] Sin sudo, la pestaña **Memoria** explica que hacen falta permisos y no falla.
- [ ] `sudo ./numa-monitor --report` muestra los módulos y el reparto de canales.

## Modo demo (cualquier sistema)

- [ ] `--demo`, `--demo=single` y `--demo=server` abren sin errores y muestran el veredicto que corresponde.
