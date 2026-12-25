<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/banner-dark.svg">
  <img src="docs/img/en/banner-light.svg" alt="NUMA Monitor. The memory of node 0 fills up and then node 1 starts to be used" width="100%">
</picture>

**A program for Windows and Linux that shows your NUMA nodes live, with the RAM, the cores and the programs of each one. It also answers whether the NUMA option of your BIOS is working.**

<a href="https://github.com/wolkowyski/numa-monitor/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/en/windows-dark.svg"><img src="docs/img/en/windows-light.svg" alt="Download for Windows" height="44"></picture></a>
<a href="https://github.com/wolkowyski/numa-monitor/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/en/linux-dark.svg"><img src="docs/img/en/linux-light.svg" alt="Download for Linux" height="44"></picture></a>

<a href="https://github.com/wolkowyski/numa-monitor/releases/latest"><img src="https://img.shields.io/github/v/release/wolkowyski/numa-monitor?style=flat-square&labelColor=0F2A21&color=C5930B&label=version" alt="version"></a>
<a href="https://github.com/wolkowyski/numa-monitor/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/wolkowyski/numa-monitor/ci.yml?branch=main&style=flat-square&labelColor=0F2A21&label=tests" alt="tests"></a>
<a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Rust-1.95%2B-345E4E?style=flat-square&labelColor=0F2A21&logo=rust&logoColor=ECF1E8" alt="Rust 1.95+"></a>
<a href="https://github.com/emilk/egui"><img src="https://img.shields.io/badge/egui-0.38-345E4E?style=flat-square&labelColor=0F2A21" alt="egui 0.38"></a>
<img src="https://img.shields.io/badge/Windows_%7C_Linux-x64-345E4E?style=flat-square&labelColor=0F2A21" alt="Windows | Linux, x64">
<a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-345E4E?style=flat-square&labelColor=0F2A21" alt="MIT"></a>

**English** | [Español](README.es.md)

[What a node is](#from-two-sticks-to-two-nodes) &nbsp;|&nbsp; [What it shows](#what-it-shows) &nbsp;|&nbsp; [Install](#install) &nbsp;|&nbsp; [Terminal](#in-the-terminal) &nbsp;|&nbsp; [How it works](#how-it-works) &nbsp;|&nbsp; [Limits](#limits)

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/img/en/run-dark-still.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/img/en/run-light-still.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/run-dark.webp">
  <img src="docs/img/en/run-light.webp" alt="The window of NUMA Monitor. A game opens, the 32 chips of node 0 fill up and part of the memory goes to node 1. The message under the verdict turns orange" width="100%">
</picture>

<sub>The real program in its demo mode (<code>--demo</code>), which simulates a PC with 32 + 16 GB. A game opens and does not fit in node 0. It is not sped up.</sub>

</div>

| <img src="docs/img/icons/verdict.svg" width="40" alt=""><br>Is it working? | <img src="docs/img/icons/programs.svg" width="40" alt=""><br>Who is using it? | <img src="docs/img/icons/lock.svg" width="40" alt=""><br>Nothing to set up |
|---|---|---|
| It says whether NUMA is active and what kind of setup it is, in one sentence. It also shows the nodes without cores. | For each node: how much is in use, which programs are there and how high it got while you were playing. | One file, no installer and no administrator rights. It only reads: it changes nothing on your PC. |

I made it because of my own PC: a Ryzen 5 7600 with a 16 GB module and a 32 GB one. The BIOS has an option for that, "Mixed DIMM config extended NUMA domain", and I had no way of seeing whether it did anything: the Task Manager and Coreinfo leave out the nodes that have no cores, which is precisely the one it creates.

## From two sticks to two nodes

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/sticks-dark.svg">
  <img src="docs/img/en/sticks-light.svg" alt="A 16 GB module on channel A and a 32 GB one on channel B. The 16 GB of A and 16 GB of B form node 0, in dual channel and with all the cores. The other 16 GB of B form node 1, in single channel and without cores" width="100%">
</picture>

A **NUMA node** is a group of memory with its own speed and, usually, its own cores. In a server each processor is one. In a PC with two different modules, the second node comes from what does not pair up:

- **Node 0** takes the 16 GB of the small module and another 16 GB of the large one. Both channels work at the same time, and all the cores are here.
- **Node 1** is the other half of the large module. It has no cores because there is only one processor and it is already in node 0. The cores can use this memory just the same, but through one channel.

Node 1 is slower because it uses one channel. It is not farther away: the other half of the same module is in node 0. It suits whatever does not fit in node 0; a game is better off in the fast one.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/option-dark.svg">
  <img src="docs/img/en/option-light.svg" alt="Without the option the system sees 48 GB that all look the same and may use the slow part first. With it, it sees two nodes and fills the fast one first" width="100%">
</picture>

The option does not turn dual channel on: the modules already work that way. What it does is tell the system where the fast part ends. ASRock's manual [puts it like this](https://download.asrock.com/Manual/AM5D4ID2.pdf): a domain that contains "only non-interleaving memory region but no processor".

Where to find it, and its equivalents on Threadripper, EPYC and Xeon: [BIOS guide](docs/bios-guide.md).

## What it shows

| | |
|---|---|
| <picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/programs-dark.webp">
  <img src="docs/img/en/programs-light.webp" alt="The Programs tab: a game has 12.6 GiB on node 0 and 3.1 GiB on node 1" width="100%">
</picture><br><img src="docs/img/icons/programs.svg" width="24" alt=""> **Programs.** How much memory each one has on each node. If a game ends up on the slow one, here you see how much and what to close. | <picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/modules-dark.webp">
  <img src="docs/img/en/modules-light.webp" alt="The Modules tab: the two sticks in their slots, with the part in dual channel in gold and the part in single channel in blue" width="100%">
</picture><br><img src="docs/img/icons/modules.svg" width="24" alt=""> **Modules.** What is in each slot and which part of each stick runs in dual channel, with its brand, type and speed. |
| <picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/history-dark.webp">
  <img src="docs/img/en/history-light.webp" alt="The History tab: RAM and CPU of each node over time" width="100%">
</picture><br><img src="docs/img/icons/history.svg" width="24" alt=""> **History.** RAM and CPU of each node over the last 2 minutes, 10 minutes or hour. | <picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/server-dark.webp">
  <img src="docs/img/en/server-light.webp" alt="A server with four nodes, each one with 16 threads and 64 GiB" width="100%">
</picture><br><img src="docs/img/icons/nodes.svg" width="24" alt=""> **Servers.** Several nodes with cores and memory: multi-socket, Threadripper and EPYC with NPS, Intel with SNC. |

<div align="center">

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="docs/img/en/mini-dark-still.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/img/en/mini-light-still.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/mini-dark.webp">
  <img src="docs/img/en/mini-light.webp" alt="The mini view: the two nodes in a small window while a game fills the memory" width="380">
</picture>

</div>

<img src="docs/img/icons/mini.svg" width="24" alt=""> **Mini view.** Only the nodes, in a small window that stays on top of the rest. For the second monitor while you play.

<img src="docs/img/icons/record.svg" width="24" alt=""> **Record CSV** saves a row per node and reading, to compare the same game with the option on and off. <img src="docs/img/icons/report.svg" width="24" alt=""> **Copy report** leaves a summary ready to paste in a forum.

### The message changes with what is going on

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/story-dark.svg">
  <img src="docs/img/en/story-light.svg" alt="One minute of the demo mode. Node 0 goes from 52 to 94 % and 3.8 GiB end up in node 1. The message goes from everything fits to node 0 is almost full, and back" width="100%">
</picture>

The line under the verdict says what the figures mean at that moment. Each warning starts at one value and ends at another, lower one, so it does not come and go when the memory hovers around the limit. The chart is a recording of the demo made with the program's own CSV button.

<details>
<summary><b>What each verdict means</b></summary>

| Verdict | What is going on |
|---|---|
| NUMA active: node 1 is memory-only | Mixed RAM with the BIOS option enabled. It works. |
| NUMA active: 4 nodes with CPU and memory | Servers, Threadripper and EPYC with NPS, Intel with SNC. |
| The system sees a single node | NUMA is disabled or the machine does not have it. If the RAM is mixed, the line below says so. |
| Nodes with cores but no memory | Unusual: a module that was not detected, or a BIOS option that splits the cores. |

</details>

<details>
<summary><b>What each figure means</b></summary>

- **In use:** memory taken by programs and by the system.
- **Cache:** files the system keeps in RAM to open them faster. It frees them by itself, so it counts as available. On Windows it is the *standby* list. It is normal for node 1 to be full of cache: otherwise that memory would be doing nothing.
- **Peak:** the most a node had in use since you opened the program, and at what time.
- **Programs:** private memory. What several programs share is not counted, so it adds up to less than "in use".
- **Distances (Linux):** 10 is the memory of the node itself. The higher the number, the longer it takes.

</details>

## Install

Get the latest version from [Releases](https://github.com/wolkowyski/numa-monitor/releases/latest). Each file has its SHA-256 sum there.

**Windows 10 and 11 (x64).** Unzip `numa-monitor-vX.Y.Z-windows-x64.zip` and open `numa-monitor.exe`. It is not signed, so the first time SmartScreen may show a warning: *More info → Run anyway*.

**Linux (x64).**

```bash
tar xzf numa-monitor-v*-linux-x64.tar.gz
cd numa-monitor-v*-linux-x64
./numa-monitor
```

It needs OpenGL and `libxkbcommon`, which every desktop distribution has. It works on Wayland and X11.

To try it without a PC like mine, `numa-monitor --demo` simulates one.

<details>
<summary><b>The window does not open</b></summary>

It draws with OpenGL. In a virtual machine or over remote desktop there may be none: on Windows the program starts again by itself with DirectX 12 (`--renderer=wgpu`). If it still does not open, `numa-monitor --report` does not need a window.

</details>

## In the terminal

```bash
numa-monitor --report          # nodes, modules and verdict, as text
numa-monitor --programs        # memory of each program on each node
numa-monitor --report --json   # either of them, as JSON
numa-monitor --demo=server     # simulated data: mixed, single or server
numa-monitor --help
```

`--report` is for servers without a desktop and for asking for help in a forum. PowerShell does not wait for a program with a window, so the text comes out after the prompt; `numa-monitor --report | Out-Host` fixes that.

In the window, `Ctrl+1` to `Ctrl+5` change tabs.

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/flow-dark.svg">
  <img src="docs/img/en/flow-light.svg" alt="Windows, Linux or the demo feed one provider. A thread samples it and leaves the last sample and the history for the window. The verdict comes from pure functions. The program scan runs apart" width="100%">
</picture>

- **Nodes without cores.** The Windows processor APIs do not mention them. The program walks through every node id and keeps the ones with cores *or* memory.
- **Programs.** On Windows it asks where each page of memory is; on Linux it reads `/proc/<pid>/numa_maps`. A hundred processes take 0.2 s, so it only does it while you look at that tab.
- **Modules.** It decodes the SMBIOS table of the firmware itself. It never reads serial numbers.
- **It does not guess.** The split between dual and single channel is only claimed if it matches the nodes the system sees. If not, it shows the modules and says no more.

The reasons behind each decision are in the [design notes](docs/design.md).

<details>
<summary><b>What changed from 1.1 to 2.0, measured</b></summary>

| | 1.1.2 | 2.0.0 |
|---|---|---|
| From launch to the window | 289 ms | 172 ms |
| Size of the `.exe` | 8.7 MB | 7.6 MB |
| Memory with the window open | 70 MB | 77 MB |
| Processor with the window open | 14 million cycles/s | 14 million cycles/s |

Median of three runs with real data on the reference PC (Ryzen 5 7600, Windows 11, NVIDIA, one reading per second). Fourteen million cycles are about 0.3 % of one of its cores. Most of the memory belongs to the OpenGL driver.

</details>

## Limits

- **Tested on one real PC:** Ryzen 5 7600, 32 + 16 GB, Windows 11. On Linux, 2.0 was tested in a container with a virtual display. Servers with several nodes were only tested with the demo and with copies of their `/sys`. The list is in [`docs/testing.md`](docs/testing.md).
- **Channels only on AMD boards.** Others name them in ways I could not confirm: there you see the modules, but not the split.
- **Programs of the system or of another user** cannot be read without administrator rights. The tab says how many were left out.
- **On Linux** the modules need root (`sudo ./numa-monitor --report`). On Windows there are no distances between nodes.
- It does not move programs from one node to another, and it does not measure the speed of the memory.

## Development

You need stable [Rust](https://rustup.rs).

```bash
git clone https://github.com/wolkowyski/numa-monitor
cd numa-monitor
cargo run -- --demo
cargo test
```

On Debian and Ubuntu it also needs `libxkbcommon-dev libgl1-mesa-dev libwayland-dev libx11-dev libfontconfig1-dev`.

```
src/provider/    where the data comes from: Windows, Linux and the demo
src/             verdict, channels, diagnosis, history, CSV and reports, without a window
src/ui/          the window
tests/           both providers, with copies of /sys and with the real machine
```

The tests also draw every tab without a window, and CI opens the real one on both systems.

## License

[MIT](LICENSE) © 2026 Braian Leonel Wolkowyski. The typeface is [B612](https://github.com/polarsys/b612), under the [SIL Open Font License](assets/fonts/OFL.txt).
