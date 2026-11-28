# Pruebas manuales

Los tests automáticos (`cargo test`) cubren los parsers, el veredicto, el CSV, el reporte y el muestreo, y en CI
corren en Linux y en Windows. Lo que depende del hardware real se prueba a mano con esta lista.

Marcá cada punto y anotá cualquier diferencia.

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

### Windows 10

- [ ] En Windows 10 (build 19045 o anterior) la app abre y muestra los nodos. Usa otra forma de leer la
      topología que Windows 11, así que conviene probarlo aparte, aunque sea en una máquina virtual.

### Con la opción NUMA desactivada (Disabled)

- [ ] El veredicto dice *"El sistema ve un solo nodo"* y explica qué buscar en la BIOS.
- [ ] Un solo nodo con todos los hilos y toda la RAM.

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

## Modo demo (cualquier sistema)

- [ ] `--demo`, `--demo=single` y `--demo=server` abren sin errores y muestran el veredicto que corresponde.
