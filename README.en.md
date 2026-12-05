# NUMA Monitor

[![CI](https://github.com/wolkowyski/numa-monitor/actions/workflows/ci.yml/badge.svg)](https://github.com/wolkowyski/numa-monitor/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/wolkowyski/numa-monitor)](https://github.com/wolkowyski/numa-monitor/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-egui-B7410E?logo=rust&logoColor=white)](https://github.com/emilk/egui)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

**Live NUMA nodes, RAM and CPU per node, for Windows and Linux.**
And a clear answer to *"is the NUMA option in my BIOS actually working?"*.

[Versión en español](README.md)

![Summary](docs/screenshots/summary-en.png)

> Screenshots use demo mode (`--demo`), which simulates a PC with mixed 32 + 16 GB RAM.

## Why it exists

I had a PC with a Ryzen 5 7600 and mixed RAM: one 32 GB module and one 16 GB module. AMD boards have a BIOS
option, **"Mixed DIMM config extended NUMA domain"**, that splits memory into two zones:

- **Node 0:** the fast, dual-channel zone, with all the cores.
- **Node 1:** the single-channel zone, **memory only, no cores**.

The problem: Task Manager and the Coreinfo GUI **do not show nodes without cores**, so there was no visual way
to check whether the option worked. NUMA Monitor reads the data straight from the operating system, so it shows
every node, including memory-only ones.

It also works for any NUMA machine: multi-socket servers, Threadripper/EPYC with NPS, Intel with SNC, etc.

## What it shows

- **Verdict:** whether NUMA is active and what kind of setup it is, in plain language.
- **Right now:** a live line that says whether everything fits in the fast RAM or programs already use the
  memory-only node. With NUMA disabled and mixed RAM, it tells you which BIOS option to look for.
- **Memory:** the RAM module in each slot (size, type, speed, brand and model) and how much memory runs in
  dual channel and how much in single channel.
- **RAM per node:** total, in use, cache, free and modified.
- **CPU per node:** which threads belong to each node and how busy each one is.
- **History:** RAM and CPU per node over the last 2, 5 or 10 minutes.
- **Topology:** a diagram of the nodes and, on Linux, the NUMA distance matrix.
- **NUMA statistics (Linux only):** how much memory is served from the local node and how much from another.
- **Copy report:** a Markdown summary ready to paste in a forum or issue.
- **Record CSV:** saves everything every second, to compare setups.
- **Always on top**, to keep it on a second monitor while gaming or working.
- **Spanish and English** interface, dark and light themes.

No administrator or root rights needed, nothing to install.

![Topology](docs/screenshots/topology-en.png)

![Memory](docs/screenshots/memory-en.png)

## Download

Get the latest version from [Releases](../../releases/latest):

- **Windows 10/11 (x64):** `numa-monitor-vX.Y.Z-windows-x64.zip`
- **Linux (x64):** `numa-monitor-vX.Y.Z-linux-x64.tar.gz`

`SHA256SUMS.txt` has the checksums of every file.

### Windows

1. Unzip and open `numa-monitor.exe`.
2. The executable is not code-signed, so the first time Windows SmartScreen may warn you.
   Click **More info → Run anyway**.

The window uses OpenGL. On virtual machines or over remote desktop, where OpenGL is sometimes missing, the app
relaunches itself with DirectX 12 (`--renderer=wgpu`). If it still does not open, `numa-monitor --report` always works.

### Linux

```bash
tar xzf numa-monitor-v*-linux-x64.tar.gz
cd numa-monitor-v*-linux-x64
chmod +x numa-monitor
./numa-monitor
```

It needs the usual desktop graphics libraries: `libxkbcommon` and OpenGL (Wayland or X11), present on any
desktop distro.

## Reading the data

- **In use:** memory taken by programs and the system.
- **Cache:** files the system keeps in RAM to open them faster. It is freed automatically when a program needs
  it, so it counts as available. On Windows this is the *standby* list.
- **Free:** unused memory.
- **Modified:** data that still has to be written to disk.
- **Available:** free + cache, what a program can use right away.
- **Threads:** each square is a CPU thread, colored by usage (gray = idle, red = maxed out).
- **NUMA distances (Linux):** 10 is access to the node's own memory; the higher, the slower.
- **Dual channel / single channel:** with one module in each channel, memory is read from both at once (dual
  channel). If one channel has more than the other, the extra is read from a single channel, which is
  slower. With 16 + 32 GB, for example, 32 GB run in dual channel and 16 GB in single channel.
- **Right now:** "in use" does not count the cache, since the system frees it on its own.
- **Modules on Linux:** the system only lets root read the module table. If the Memory tab asks for it,
  `sudo numa-monitor --report` shows them in the terminal (no need to open the window with sudo).

### What the verdict means

| Verdict | Meaning |
|---|---|
| NUMA active: node X is memory-only | Typical of mixed RAM with the BIOS option enabled. It works. |
| NUMA active: N nodes with CPU and memory | Servers, Threadripper/EPYC with NPS, Intel with SNC. |
| The system sees a single node | NUMA is disabled or not supported. See the [BIOS guide](docs/bios-guide.md). |

## Comparing NUMA on and off

1. With the option **Enabled**, open NUMA Monitor, press **Record CSV** and game or work for a while.
2. Set the option to **Disabled** in the BIOS and do the same.
3. CSV files are saved in `Documents/NumaMonitor`, one per session. Open them with LibreOffice, Python or Excel.

The CSV files use a comma separator and a decimal point.

## Command line

```bash
numa-monitor --report          # text report
numa-monitor --report --json   # same, as JSON
numa-monitor --demo            # simulated data: mixed (default), single, server
numa-monitor --renderer=wgpu   # Windows: draw with DirectX 12 instead of OpenGL
numa-monitor --help
```

## Building from source

You need stable [Rust](https://rustup.rs).

```bash
git clone https://github.com/wolkowyski/numa-monitor
cd numa-monitor
cargo run --release            # or: cargo run --release -- --demo
cargo test
```

On Debian/Ubuntu you also need `libxkbcommon-dev libgl1-mesa-dev libwayland-dev libx11-dev libfontconfig1-dev`.

### How it is built

```mermaid
flowchart LR
    subgraph OS["Operating system"]
        W["Windows<br/>topology API, NUMA Node Memory<br/>counters, SMBIOS"]
        L["Linux<br/>/sys/devices/system/node<br/>/proc, DMI table"]
    end
    W --> P["NumaProvider<br/>(Windows · Linux · demo)"]
    L --> P
    P --> S["Sampler thread<br/>one read per interval"]
    S --> ST["Shared state<br/>sample + history"]
    S --> CSV["CSV recording"]
    ST --> V["Verdict, live diagnosis<br/>and channel split"]
    V --> UI["egui window"]
    V --> R["--report / --json"]
```

The UI never waits for the system: the sampler thread reads the data and the window only draws the latest state. Each operating system is an implementation of `NumaProvider`, and demo mode is another one, so the UI and the verdict are tested without NUMA hardware.

- **Rust + [egui](https://github.com/emilk/egui):** one codebase for both systems and a small executable.
- **Windows:** topology with `GetLogicalProcessorInformationEx` and `GetNumaHighestNodeNumber`, memory per node
  with the `NUMA Node Memory` performance counters (requested by their English name, so they work on Windows in
  any language) and per-thread usage with `NtQuerySystemInformationEx`.
- **Linux:** it only reads files from `/sys/devices/system/node` and `/proc`.
- **Demo:** simulated data to test the UI without NUMA hardware.

The design documents (in Spanish) are in [`docs/diseno`](docs/diseno) and the manual test checklist in
[`docs/testing.md`](docs/testing.md).

## Limitations

- **Tested on real hardware:** one machine (Ryzen 5 7600, 32 + 16 GB RAM) with Windows 11 25H2 and CachyOS. Servers with several CPU nodes are tested with demo mode and with copies of `/sys` in the tests, not on a real machine. The full list is in [`docs/testing.md`](docs/testing.md) (in Spanish).
- **Channel split on AMD only:** it reads the `P0 CHANNEL A` format of AMD boards, confirmed with a real table. On other boards you see the modules but not the split, to avoid a false recommendation.
- **Linux:** the module table needs root, and NUMA statistics only exist on Linux.
- **No macOS or ARM:** there are executables for Windows x64 and Linux x64.
- **Not code-signed:** that is why Windows SmartScreen warns the first time.

## License

[MIT](LICENSE) © 2026 Braian Wolkowyski
