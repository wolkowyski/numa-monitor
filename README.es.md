<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/banner-dark.svg">
  <img src="docs/img/es/banner-light.svg" alt="Monitor NUMA. La memoria del nodo 0 se llena y después empieza a usarse el nodo 1" width="100%">
</picture>

**Un programa para Windows y Linux que muestra tus nodos NUMA en vivo, con la RAM, los núcleos y los programas de cada uno. También responde si la opción NUMA de tu BIOS está funcionando.**

<a href="https://github.com/wolkowyski/numa-monitor/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/es/windows-dark.svg"><img src="docs/img/es/windows-light.svg" alt="Descargar para Windows" height="44"></picture></a>
<a href="https://github.com/wolkowyski/numa-monitor/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/es/linux-dark.svg"><img src="docs/img/es/linux-light.svg" alt="Descargar para Linux" height="44"></picture></a>

<a href="https://github.com/wolkowyski/numa-monitor/releases/latest"><img src="https://img.shields.io/github/v/release/wolkowyski/numa-monitor?style=flat-square&labelColor=0F2A21&color=C5930B&label=versi%C3%B3n" alt="versión"></a>
<a href="https://github.com/wolkowyski/numa-monitor/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/wolkowyski/numa-monitor/ci.yml?branch=main&style=flat-square&labelColor=0F2A21&label=tests" alt="tests"></a>
<a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Rust-1.95%2B-345E4E?style=flat-square&labelColor=0F2A21&logo=rust&logoColor=ECF1E8" alt="Rust 1.95+"></a>
<a href="https://github.com/emilk/egui"><img src="https://img.shields.io/badge/egui-0.38-345E4E?style=flat-square&labelColor=0F2A21" alt="egui 0.38"></a>
<img src="https://img.shields.io/badge/Windows_%7C_Linux-x64-345E4E?style=flat-square&labelColor=0F2A21" alt="Windows | Linux, x64">
<a href="LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-345E4E?style=flat-square&labelColor=0F2A21" alt="MIT"></a>

[English](README.md) | **Español**

[Qué es un nodo](#de-dos-módulos-a-dos-nodos) &nbsp;|&nbsp; [Qué muestra](#qué-muestra) &nbsp;|&nbsp; [Instalar](#instalar) &nbsp;|&nbsp; [Terminal](#en-la-terminal) &nbsp;|&nbsp; [Cómo funciona](#cómo-funciona) &nbsp;|&nbsp; [Límites](#límites)

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/img/es/run-dark-still.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/img/es/run-light-still.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/run-dark.webp">
  <img src="docs/img/es/run-light.webp" alt="La ventana de Monitor NUMA. Se abre un juego, los 32 chips del nodo 0 se llenan y parte de la memoria pasa al nodo 1. El mensaje debajo del veredicto se pone naranja" width="100%">
</picture>

<sub>El programa real en su modo demo (<code>--demo</code>), que simula una PC con 32 + 16 GB. Se abre un juego y no entra en el nodo 0. No está acelerado.</sub>

</div>

| <img src="docs/img/icons/verdict.svg" width="40" alt=""><br>¿Funciona? | <img src="docs/img/icons/programs.svg" width="40" alt=""><br>¿Quién la usa? | <img src="docs/img/icons/lock.svg" width="40" alt=""><br>Nada que configurar |
|---|---|---|
| Dice si NUMA está activo y qué tipo de configuración es, en una frase. También muestra los nodos sin núcleos. | De cada nodo: cuánto está en uso, qué programas hay y hasta dónde llegó mientras jugabas. | Un archivo, sin instalador y sin permisos de administrador. Solo lee: no cambia nada en tu PC. |

Lo hice por mi propia PC: un Ryzen 5 7600 con un módulo de 16 GB y otro de 32. La BIOS tiene una opción para eso, "Mixed DIMM config extended NUMA domain", y no tenía forma de ver si hacía algo: el Administrador de tareas y Coreinfo no muestran los nodos sin núcleos, que es justo el que crea.

## De dos módulos a dos nodos

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/sticks-dark.svg">
  <img src="docs/img/es/sticks-light.svg" alt="Un módulo de 16 GB en el canal A y otro de 32 en el canal B. Los 16 GB de A y 16 GB de B forman el nodo 0, en doble canal y con todos los núcleos. Los otros 16 GB de B forman el nodo 1, en un solo canal y sin núcleos" width="100%">
</picture>

Un **nodo NUMA** es un grupo de memoria con su propia velocidad y, por lo general, sus propios núcleos. En un servidor, cada procesador es uno. En una PC con dos módulos distintos, el segundo nodo sale de lo que no se puede emparejar:

- **El nodo 0** junta los 16 GB del módulo chico con otros 16 GB del grande. Los dos canales trabajan a la vez, y acá están todos los núcleos.
- **El nodo 1** es la otra mitad del módulo grande. No tiene núcleos porque hay un solo procesador y ya está en el nodo 0. Los núcleos pueden usar esta memoria igual, pero por un solo canal.

El nodo 1 es más lento porque usa un solo canal. No está más lejos: la otra mitad del mismo módulo está en el nodo 0. Sirve para lo que no entra en el nodo 0; a un juego le conviene el rápido.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/option-dark.svg">
  <img src="docs/img/es/option-light.svg" alt="Sin la opción, el sistema ve 48 GB que parecen iguales y puede usar primero la parte lenta. Con ella, ve dos nodos y llena primero el rápido" width="100%">
</picture>

La opción no activa el doble canal: los módulos ya trabajan así. Lo que hace es avisarle al sistema dónde termina la parte rápida. El manual de ASRock [lo dice así](https://download.asrock.com/Manual/AM5D4ID2.pdf): un dominio que contiene "only non-interleaving memory region but no processor" (solo la región de memoria sin intercalar, sin procesador).

Dónde encontrarla, y sus equivalentes en Threadripper, EPYC y Xeon: [guía de BIOS](docs/bios-guide.es.md).

## Qué muestra

| | |
|---|---|
| <picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/programs-dark.webp">
  <img src="docs/img/es/programs-light.webp" alt="La pestaña Programas: un juego tiene 12,6 GiB en el nodo 0 y 3,1 GiB en el nodo 1" width="100%">
</picture><br><img src="docs/img/icons/programs.svg" width="24" alt=""> **Programas.** Cuánta memoria tiene cada uno en cada nodo. Si un juego termina en el lento, acá ves cuánto y qué cerrar. | <picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/modules-dark.webp">
  <img src="docs/img/es/modules-light.webp" alt="La pestaña Módulos: los dos módulos en sus slots, con la parte en doble canal en dorado y la parte en un solo canal en azul" width="100%">
</picture><br><img src="docs/img/icons/modules.svg" width="24" alt=""> **Módulos.** Qué hay en cada slot y qué parte de cada módulo corre en doble canal, con su marca, tipo y velocidad. |
| <picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/history-dark.webp">
  <img src="docs/img/es/history-light.webp" alt="La pestaña Historial: RAM y CPU de cada nodo a lo largo del tiempo" width="100%">
</picture><br><img src="docs/img/icons/history.svg" width="24" alt=""> **Historial.** RAM y CPU de cada nodo en los últimos 2 minutos, 10 minutos o la última hora. | <picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/server-dark.webp">
  <img src="docs/img/es/server-light.webp" alt="Un servidor con cuatro nodos, cada uno con 16 hilos y 64 GiB" width="100%">
</picture><br><img src="docs/img/icons/nodes.svg" width="24" alt=""> **Servidores.** Varios nodos con núcleos y memoria: varios sockets, Threadripper y EPYC con NPS, Intel con SNC. |

<div align="center">

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/img/es/mini-dark-still.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/img/es/mini-light-still.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/mini-dark.webp">
  <img src="docs/img/es/mini-light.webp" alt="La vista mini: los dos nodos en una ventana chica mientras un juego llena la memoria" width="380">
</picture>

</div>

<img src="docs/img/icons/mini.svg" width="24" alt=""> **Vista mini.** Solo los nodos, en una ventana chica que queda encima de las demás. Para el segundo monitor mientras jugás.

<img src="docs/img/icons/record.svg" width="24" alt=""> **Grabar CSV** guarda una fila por nodo y por medición, para comparar el mismo juego con la opción activada y desactivada. <img src="docs/img/icons/report.svg" width="24" alt=""> **Copiar reporte** deja un resumen listo para pegar en un foro.

### El mensaje cambia con lo que está pasando

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/story-dark.svg">
  <img src="docs/img/es/story-light.svg" alt="Un minuto del modo demo. El nodo 0 pasa de 52 a 94 % y 3,8 GiB terminan en el nodo 1. El mensaje pasa de todo entra a el nodo 0 está casi lleno, y vuelve" width="100%">
</picture>

La línea debajo del veredicto dice qué significan los números en ese momento. Cada aviso empieza en un valor y termina en otro más bajo, así no aparece y desaparece cuando la memoria ronda el límite. El gráfico es una grabación de la demo hecha con el botón de CSV del programa.

<details>
<summary><b>Qué significa cada veredicto</b></summary>

| Veredicto | Qué pasa |
|---|---|
| NUMA activo: el nodo 1 es de solo memoria | RAM mezclada con la opción de la BIOS activada. Funciona. |
| NUMA activo: 4 nodos con CPU y memoria | Servidores, Threadripper y EPYC con NPS, Intel con SNC. |
| El sistema ve un solo nodo | NUMA está desactivado o el equipo no lo tiene. Si la RAM es mezclada, la línea de abajo lo dice. |
| Nodos con núcleos pero sin memoria | Es raro: un módulo que no se detectó, o una opción de la BIOS que separa los núcleos. |

</details>

<details>
<summary><b>Qué significa cada número</b></summary>

- **En uso:** memoria ocupada por los programas y por el sistema.
- **Caché:** archivos que el sistema guarda en la RAM para abrirlos más rápido. La libera solo, así que cuenta como disponible. En Windows es la lista *standby*. Es normal que el nodo 1 esté lleno de caché: si no, esa memoria no estaría haciendo nada.
- **Pico:** lo máximo que un nodo tuvo en uso desde que abriste el programa, y a qué hora.
- **Programas:** memoria privada. Lo que comparten varios programas no se cuenta, así que suma menos que "en uso".
- **Distancias (Linux):** 10 es la memoria del propio nodo. Cuanto más alto el número, más se tarda.

</details>

## Instalar

Bajá la última versión desde [Releases](https://github.com/wolkowyski/numa-monitor/releases/latest). Ahí está la suma SHA-256 de cada archivo.

**Windows 10 y 11 (x64).** Descomprimí `numa-monitor-vX.Y.Z-windows-x64.zip` y abrí `numa-monitor.exe`. No está firmado, así que la primera vez SmartScreen puede mostrar un aviso: *Más información → Ejecutar de todas formas*.

**Linux (x64).**

```bash
tar xzf numa-monitor-v*-linux-x64.tar.gz
cd numa-monitor-v*-linux-x64
./numa-monitor
```

Necesita OpenGL y `libxkbcommon`, que están en cualquier distribución de escritorio. Funciona en Wayland y en X11.

Para probarlo sin tener una PC como la mía, `numa-monitor --demo` simula una.

<details>
<summary><b>La ventana no abre</b></summary>

Dibuja con OpenGL. En una máquina virtual o por escritorio remoto puede no haber: en Windows el programa vuelve a abrirse solo con DirectX 12 (`--renderer=wgpu`). Si igual no abre, `numa-monitor --report` no necesita ventana.

</details>

## En la terminal

```bash
numa-monitor --report          # nodos, módulos y veredicto, en texto
numa-monitor --programs        # memoria de cada programa en cada nodo
numa-monitor --report --json   # cualquiera de los dos, en JSON
numa-monitor --demo=server     # datos simulados: mixed, single o server
numa-monitor --help
```

`--report` sirve para servidores sin escritorio y para pedir ayuda en un foro. PowerShell no espera a un programa con ventana, así que el texto sale después del prompt; `numa-monitor --report | Out-Host` lo arregla.

En la ventana, `Ctrl+1` a `Ctrl+5` cambian de pestaña.

## Cómo funciona

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/flow-dark.svg">
  <img src="docs/img/es/flow-light.svg" alt="Windows, Linux o la demo alimentan un proveedor. Un hilo lo mide y deja la última medición y el historial para la ventana. El veredicto sale de funciones puras. La lectura de programas va aparte" width="100%">
</picture>

- **Nodos sin núcleos.** Las funciones de Windows sobre procesadores no los mencionan. El programa recorre todos los números de nodo y se queda con los que tienen núcleos *o* memoria.
- **Programas.** En Windows pregunta dónde está cada página de memoria; en Linux lee `/proc/<pid>/numa_maps`. Cien procesos tardan 0,2 s, así que solo lo hace mientras mirás esa pestaña.
- **Módulos.** Decodifica por su cuenta la tabla SMBIOS del firmware. Nunca lee números de serie.
- **No adivina.** El reparto entre doble canal y un solo canal solo se afirma si coincide con los nodos que ve el sistema. Si no, muestra los módulos y no dice más.

Los motivos de cada decisión están en las [notas de diseño](docs/design.md) (en inglés).

<details>
<summary><b>Qué cambió de la 1.1 a la 2.0, medido</b></summary>

| | 1.1.2 | 2.0.0 |
|---|---|---|
| Desde que se abre hasta que aparece la ventana | 289 ms | 172 ms |
| Tamaño del `.exe` | 8,7 MB | 7,6 MB |
| Memoria con la ventana abierta | 70 MB | 77 MB |
| Procesador con la ventana abierta | 14 millones de ciclos/s | 14 millones de ciclos/s |

Mediana de tres corridas con datos reales en la PC de referencia (Ryzen 5 7600, Windows 11, NVIDIA, una medición por segundo). Catorce millones de ciclos son cerca del 0,3 % de uno de sus núcleos. La mayor parte de la memoria es del driver de OpenGL.

</details>

## Límites

- **Probado en una sola PC real:** Ryzen 5 7600, 32 + 16 GB, Windows 11. En Linux, la 2.0 se probó en un contenedor con una pantalla virtual. Los servidores con varios nodos solo se probaron con la demo y con copias de su `/sys`. La lista está en [`docs/testing.md`](docs/testing.md) (en inglés).
- **Canales solo en placas AMD.** Las otras los nombran de formas que no pude confirmar: ahí se ven los módulos, pero no el reparto.
- **Los programas del sistema o de otro usuario** no se pueden leer sin permisos de administrador. La pestaña dice cuántos quedaron afuera.
- **En Linux** los módulos necesitan root (`sudo ./numa-monitor --report`). En Windows no hay distancias entre nodos.
- No mueve programas de un nodo a otro ni mide la velocidad de la memoria.

## Desarrollo

Hace falta [Rust](https://rustup.rs) estable.

```bash
git clone https://github.com/wolkowyski/numa-monitor
cd numa-monitor
cargo run -- --demo
cargo test
```

En Debian y Ubuntu también hacen falta `libxkbcommon-dev libgl1-mesa-dev libwayland-dev libx11-dev libfontconfig1-dev`.

```
src/provider/    de dónde salen los datos: Windows, Linux y la demo
src/             veredicto, canales, diagnóstico, historial, CSV y reportes, sin ventana
src/ui/          la ventana
tests/           los dos proveedores, con copias de /sys y con la máquina real
```

Los tests también dibujan cada pestaña sin ventana, y la CI abre la real en los dos sistemas.

## Licencia

[MIT](LICENSE) © 2026 Braian Leonel Wolkowyski. La tipografía es [B612](https://github.com/polarsys/b612), con la [SIL Open Font License](assets/fonts/OFL.txt).
