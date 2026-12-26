<div align="center">

<img src="docs/img/logo.svg" alt="Monitor NUMA" width="140">

# Monitor NUMA

**Mirá qué memoria están usando tus programas, y si es la rápida.**

Con dos módulos de memoria de distinto tamaño, una parte de la RAM es más lenta que el resto.<br>Monitor NUMA muestra las dos partes en vivo, y te dice si la opción de tu BIOS está funcionando.

<a href="https://github.com/wolkowyski/numa-monitor/releases/latest/download/numa-monitor-windows-x64.zip"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/es/download-windows-dark.svg"><img src="docs/img/es/download-windows-light.svg" alt="Descargar para Windows" height="46"></picture></a>
<a href="https://github.com/wolkowyski/numa-monitor/releases/latest/download/numa-monitor-linux-x64.tar.gz"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/es/download-linux-dark.svg"><img src="docs/img/es/download-linux-light.svg" alt="Descargar para Linux" height="46"></picture></a>

<a href="https://github.com/wolkowyski/numa-monitor/releases/latest"><img src="https://img.shields.io/github/v/release/wolkowyski/numa-monitor?style=flat-square&color=2f81f7&label=versi%C3%B3n" alt="versión"></a>
<a href="https://github.com/wolkowyski/numa-monitor/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/wolkowyski/numa-monitor/ci.yml?branch=main&style=flat-square&label=tests" alt="tests"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-6e7681?style=flat-square" alt="licencia: MIT"></a>

<img src="https://img.shields.io/badge/Rust-CE422B?style=flat-square&logo=rust&logoColor=white" alt="Rust">
<img src="https://img.shields.io/badge/egui-4a5568?style=flat-square" alt="egui">
<img src="https://img.shields.io/badge/OpenGL-5586A4?style=flat-square&logo=opengl&logoColor=white" alt="OpenGL">
<img src="https://img.shields.io/badge/DirectX%2012-107C10?style=flat-square" alt="DirectX 12">
<img src="https://img.shields.io/badge/Windows%20API-0078D4?style=flat-square" alt="Windows API">
<img src="https://img.shields.io/badge/Linux-444444?style=flat-square&logo=linux&logoColor=white" alt="Linux">
<img src="https://img.shields.io/badge/GitHub%20Actions-2088FF?style=flat-square&logo=githubactions&logoColor=white" alt="GitHub Actions">

[English](README.md) · **Español**

[El problema](#-el-problema) &nbsp;·&nbsp;
[Qué hace](#-qué-hace) &nbsp;·&nbsp;
[Instalación](#-instalación) &nbsp;·&nbsp;
[Funciones](#-funciones) &nbsp;·&nbsp;
[Cómo funciona](#-cómo-funciona) &nbsp;·&nbsp;
[Límites](#-límites) &nbsp;·&nbsp;
[Preguntas](#-preguntas)

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/es/run-phone-dark.webp">
  <source media="(max-width: 600px)" srcset="docs/img/es/run-phone-light.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/run-dark.webp">
  <img src="docs/img/es/run-light.webp" alt="Se abre un juego, la memoria rápida se llena y parte del juego va a la lenta" width="100%">
</picture>

<sub>Se abre un juego y no entra en la memoria rápida.</sub>

</div>

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/problem-dark.svg"><img src="docs/img/icons/problem-light.svg" alt="" width="26" align="absmiddle"></picture> El problema

| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/bars-dark.svg"><img src="docs/img/icons/bars-light.svg" alt="" width="36" align="absmiddle"></picture><br>Un tercio de la RAM es más lento | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/questions-dark.svg"><img src="docs/img/icons/questions-light.svg" alt="" width="36" align="absmiddle"></picture><br>El sistema no lo muestra | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/chip-dark.svg"><img src="docs/img/icons/chip-light.svg" alt="" width="36" align="absmiddle"></picture><br>La BIOS tiene una opción, ¿pero funciona? |
|:---:|:---:|:---:|
| Con 16 + 32 GB, 32 GB trabajan en doble canal. Los otros 16 GB usan un solo canal. | El Administrador de tareas y Coreinfo no muestran los nodos sin núcleos, y la parte lenta es uno de esos. | Se llama <i>Mixed DIMM config extended NUMA domain</i>, y nada te dice si hizo algo. |

Lo hice por mi propia PC: un Ryzen 5 7600 con un módulo de 16 GB y otro de 32. La BIOS tenía una opción para eso, y yo no tenía forma de ver si hacía algo.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/chip-dark.svg"><img src="docs/img/icons/chip-light.svg" alt="" width="26" align="absmiddle"></picture> Qué hace

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/es/sticks-phone-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/img/es/sticks-phone-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/sticks-dark.svg">
  <img src="docs/img/es/sticks-light.svg" alt="16 GB de cada módulo trabajan juntos y son la parte rápida. Los otros 16 GB son la lenta" width="100%">
</picture>

Un **nodo NUMA** es un grupo de memoria con su propia velocidad y, por lo general, sus propios núcleos. En un servidor, cada procesador es uno. En una PC con dos módulos distintos, el segundo nodo sale de lo que no se puede emparejar:

- **El nodo 0** junta los 16 GB del módulo chico con otros 16 GB del grande. Los dos canales trabajan a la vez, y acá están todos los núcleos.
- **El nodo 1** es la otra mitad del módulo grande. Los núcleos lo pueden usar igual, pero por un solo canal, así que sirve para lo que no entra en el nodo 0. A un juego le conviene el rápido.

Monitor NUMA dice en una frase si eso es lo que ve tu sistema. Después muestra cuánto de cada nodo está en uso, qué programas lo usan y hasta dónde llegó mientras jugabas. Solo lee: no cambia nada en tu PC y no necesita permisos de administrador.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/install-dark.svg"><img src="docs/img/icons/install-light.svg" alt="" width="26" align="absmiddle"></picture> Instalación

<details open>
<summary><b>Windows 10 y 11</b></summary>

Bajá [numa-monitor-windows-x64.zip](https://github.com/wolkowyski/numa-monitor/releases/latest/download/numa-monitor-windows-x64.zip), descomprimilo y abrí `numa-monitor.exe`. No hay instalador.

No está firmado, así que la primera vez Windows puede mostrar un aviso: elegí *Más información → Ejecutar de todas formas*. La suma SHA-256 de cada archivo está en [Releases](https://github.com/wolkowyski/numa-monitor/releases/latest).

</details>

<details>
<summary><b>Linux</b></summary>

```bash
curl -LO https://github.com/wolkowyski/numa-monitor/releases/latest/download/numa-monitor-linux-x64.tar.gz
tar xzf numa-monitor-linux-x64.tar.gz
./numa-monitor-linux-x64/numa-monitor
```

Funciona en Wayland y en X11, en distribuciones con glibc 2.35 o más nueva. Necesita OpenGL y `libxkbcommon`, que están en cualquier escritorio.

</details>

> [!TIP]
> ¿No tenés una PC así? `numa-monitor --demo` la simula.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/features-dark.svg"><img src="docs/img/icons/features-light.svg" alt="" width="26" align="absmiddle"></picture> Funciones

### ¿Qué programa está en la memoria lenta?

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/es/programs-phone-dark.webp">
  <source media="(max-width: 600px)" srcset="docs/img/es/programs-phone-light.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/programs-dark.webp">
  <img src="docs/img/es/programs-light.webp" alt="La pestaña Programas: un juego tiene 12,6 GiB en el nodo 0 y 3,1 GiB en el nodo 1" width="100%">
</picture>

Cada programa aparece con lo que tiene en cada nodo. Si tu juego terminó en la parte lenta, acá ves cuánto, y qué otros programas están ocupando la rápida. Cuenta la memoria que es solo de cada programa, así que la suma da menos que el total en uso.

### ¿Qué parte de cada módulo es la rápida?

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/es/modules-phone-dark.webp">
  <source media="(max-width: 600px)" srcset="docs/img/es/modules-phone-light.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/modules-dark.webp">
  <img src="docs/img/es/modules-light.webp" alt="La pestaña Módulos: los dos módulos en sus slots, con la parte rápida en dorado y la lenta en azul" width="100%">
</picture>

Lee lo que el firmware dice de cada slot: marca, tipo, velocidad y canal. La parte dorada trabaja en doble canal y la azul no. Si el reparto no coincide con lo que ve el sistema, muestra los módulos y no afirma nada más.

### ¿Qué pasó mientras jugaba?

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/es/history-phone-dark.webp">
  <source media="(max-width: 600px)" srcset="docs/img/es/history-phone-light.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/history-dark.webp">
  <img src="docs/img/es/history-light.webp" alt="La pestaña Historial: RAM y CPU de cada nodo a lo largo del tiempo" width="100%">
</picture>

RAM y CPU de cada nodo en los últimos 2, 5 o 10 minutos, o en la última hora. El valor más alto de cada nodo queda guardado con su hora, así podés cerrar el juego y mirarlo después. **Grabar CSV** guarda cada lectura, para comparar el mismo juego con la opción activada y desactivada.

### Y además

<table><tr><td><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/chip-dark.svg"><img src="docs/img/icons/chip-light.svg" alt="" width="22" align="absmiddle"></picture> &nbsp;<b>Carga&nbsp;de&nbsp;cada&nbsp;hilo</b></td><td>Cada cuadrado es un hilo: gris sin carga, después verde, ámbar y rojo.</td></tr><tr><td><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/bars-dark.svg"><img src="docs/img/icons/bars-light.svg" alt="" width="22" align="absmiddle"></picture> &nbsp;<b>Placa&nbsp;o&nbsp;tarjetas</b></td><td>Dos formas de ver los nodos: como una placa, con los chips de cada canal, o como tarjetas, con una barra para cada uno. <i>Más info</i> agrega la caché, la memoria libre y el pico.</td></tr><tr><td><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/features-dark.svg"><img src="docs/img/icons/features-light.svg" alt="" width="22" align="absmiddle"></picture> &nbsp;<b>Colores</b></td><td>Tema claro, oscuro o el del sistema, y los nodos con estos colores o con los del Administrador de tareas.</td></tr><tr><td><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/window-dark.svg"><img src="docs/img/icons/window-light.svg" alt="" width="22" align="absmiddle"></picture> &nbsp;<b>Vista&nbsp;mini</b></td><td>Solo los nodos, en una ventana chica que queda encima. Para el segundo monitor mientras jugás.</td></tr><tr><td><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/report-dark.svg"><img src="docs/img/icons/report-light.svg" alt="" width="22" align="absmiddle"></picture> &nbsp;<b>Copiar&nbsp;reporte</b></td><td>Un resumen listo para pegar en un foro.</td></tr><tr><td><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/server-dark.svg"><img src="docs/img/icons/server-light.svg" alt="" width="22" align="absmiddle"></picture> &nbsp;<b>Servidores</b></td><td>Varios nodos con núcleos: varios sockets, Threadripper y EPYC con NPS, Intel con SNC.</td></tr></table>

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/how-dark.svg"><img src="docs/img/icons/how-light.svg" alt="" width="26" align="absmiddle"></picture> Cómo funciona

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/es/option-phone-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/img/es/option-phone-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/option-dark.svg">
  <img src="docs/img/es/option-light.svg" alt="Sin la opción el sistema puede usar primero la parte lenta. Con ella, llena primero la rápida" width="100%">
</picture>

La opción no activa el doble canal, porque los módulos ya trabajan así. Le dice al sistema dónde termina la parte rápida, para que la llene primero. La [guía de BIOS](docs/bios-guide.es.md) dice dónde encontrarla, y sus equivalentes en Threadripper, EPYC y Xeon.

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/es/flow-phone-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/img/es/flow-phone-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/es/flow-dark.svg">
  <img src="docs/img/es/flow-light.svg" alt="Windows, Linux o la demo alimentan un proveedor, y un hilo lo mide para la ventana" width="100%">
</picture>

Un hilo lee el sistema y le deja cada medición a la ventana, que nunca lo espera. Averiguar dónde está la memoria de cada programa tarda más, unos 0,2 segundos para cien procesos, así que eso va aparte y solo mientras mirás su pestaña.

Los motivos de cada decisión están en las [notas de diseño](docs/design.md), en inglés.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/terminal-dark.svg"><img src="docs/img/icons/terminal-light.svg" alt="" width="26" align="absmiddle"></picture> Línea de comandos

Para servidores sin escritorio, o para pedir ayuda en un foro.

```bash
numa-monitor --report          # nodos, módulos y veredicto, en texto
numa-monitor --programs        # memoria de cada programa en cada nodo
numa-monitor --report --json   # cualquiera de los dos, en JSON
numa-monitor --help            # todas las opciones
```

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/limits-dark.svg"><img src="docs/img/icons/limits-light.svg" alt="" width="26" align="absmiddle"></picture> Límites

- Se probó en una sola PC real: Ryzen 5 7600, 32 + 16 GB, Windows 11. En Linux, en un contenedor con una pantalla virtual, y con cada cambio en Ubuntu 22.04. Los servidores, solo con datos simulados. La [lista de lo que se probó](docs/testing.md) tiene el detalle, en inglés.
- Separa los canales solo en placas AMD. En las otras ves los módulos, sin el reparto.
- Sin permisos de administrador no puede leer los programas del sistema ni los de otro usuario. La pestaña dice cuántos quedaron afuera.
- En Linux, los módulos necesitan root: `sudo ./numa-monitor --report`.
- No mueve programas de un nodo a otro ni mide la velocidad de la memoria.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/questions-dark.svg"><img src="docs/img/icons/questions-light.svg" alt="" width="26" align="absmiddle"></picture> Preguntas

<details>
<summary><b>¿Qué significa cada veredicto?</b></summary>

| Veredicto | Qué pasa |
|---|---|
| NUMA activo: el nodo 1 es de solo memoria | RAM mezclada con la opción de la BIOS activada. Funciona. |
| NUMA activo: 4 nodos con CPU y memoria | Servidores, Threadripper y EPYC con NPS, Intel con SNC. |
| El sistema ve un solo nodo | NUMA está desactivado o el equipo no lo tiene. Si la RAM es mezclada, la línea de abajo lo dice. |
| Nodos con núcleos pero sin memoria | Es raro: un módulo que no se detectó, o una opción de la BIOS que separa los núcleos. |

</details>

<details>
<summary><b>¿Es normal que la parte lenta esté llena de caché?</b></summary>

Sí. La caché son archivos que el sistema deja a mano, y los libera solo cuando un programa necesita la memoria.

</details>

<details>
<summary><b>¿El nodo 1 está más lejos de los núcleos?</b></summary>

No. La otra mitad del mismo módulo está en el nodo 0. Es más lento porque usa un solo canal.

</details>

<details>
<summary><b>La ventana no abre</b></summary>

Dibuja con OpenGL. En una máquina virtual o por escritorio remoto, en Windows vuelve a abrirse solo con DirectX 12. Si igual no abre, `numa-monitor --report` funciona sin ventana.

</details>

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/dev-dark.svg"><img src="docs/img/icons/dev-light.svg" alt="" width="26" align="absmiddle"></picture> Contribuir

```bash
git clone https://github.com/wolkowyski/numa-monitor
cd numa-monitor
cargo run -- --demo
cargo test
```

Hace falta [Rust](https://rustup.rs) estable y, en Debian o Ubuntu, `libxkbcommon-dev libgl1-mesa-dev libwayland-dev libx11-dev libfontconfig1-dev`. Los tests dibujan cada pestaña sin ventana, y cada cambio abre la real en Windows y en Linux.

Lo que más ayuda es un reporte de otra placa. Si la tuya se lee mal, [abrí un issue](https://github.com/wolkowyski/numa-monitor/issues) con el texto de `--report`.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/license-dark.svg"><img src="docs/img/icons/license-light.svg" alt="" width="26" align="absmiddle"></picture> Licencia

[MIT](LICENSE) © Braian Leonel Wolkowyski

La tipografía es [B612](https://github.com/polarsys/b612), con la [SIL Open Font License](assets/fonts/OFL.txt), y los íconos de los botones son [Fluent](https://github.com/microsoft/fluentui-system-icons), con la [licencia MIT](assets/fonts/MIT-fluent-icons.txt) de Microsoft. Las licencias de las bibliotecas de Rust vienen en la descarga, en `THIRD-PARTY.txt`.

<sub>Las imágenes muestran el programa real en su modo demo, que simula una PC con 32 + 16 GB, a su velocidad real.</sub>
