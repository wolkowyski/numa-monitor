<div align="center">

<img src="docs/img/logo.svg" alt="NUMA Monitor" width="140">

# NUMA Monitor

**See which memory your programs are using, and whether it is the fast one.**

With two memory sticks of different sizes, part of the RAM is slower than the rest.<br>NUMA Monitor shows both parts live, and tells you if the option of your BIOS is working.

<a href="https://github.com/wolkowyski/numa-monitor/releases/latest/download/numa-monitor-windows-x64.zip"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/en/download-windows-dark.svg"><img src="docs/img/en/download-windows-light.svg" alt="Download for Windows" height="46"></picture></a>
<a href="https://github.com/wolkowyski/numa-monitor/releases/latest/download/numa-monitor-linux-x64.tar.gz"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/en/download-linux-dark.svg"><img src="docs/img/en/download-linux-light.svg" alt="Download for Linux" height="46"></picture></a>

<a href="https://github.com/wolkowyski/numa-monitor/releases/latest"><img src="https://img.shields.io/github/v/release/wolkowyski/numa-monitor?style=flat-square&color=2f81f7&label=version" alt="version"></a>
<a href="https://github.com/wolkowyski/numa-monitor/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/wolkowyski/numa-monitor/ci.yml?branch=main&style=flat-square&label=tests" alt="tests"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-6e7681?style=flat-square" alt="license: MIT"></a>

<img src="https://img.shields.io/badge/Rust-CE422B?style=flat-square&logo=rust&logoColor=white" alt="Rust">
<img src="https://img.shields.io/badge/egui-4a5568?style=flat-square" alt="egui">
<img src="https://img.shields.io/badge/OpenGL-5586A4?style=flat-square&logo=opengl&logoColor=white" alt="OpenGL">
<img src="https://img.shields.io/badge/DirectX%2012-107C10?style=flat-square" alt="DirectX 12">
<img src="https://img.shields.io/badge/Windows%20API-0078D4?style=flat-square" alt="Windows API">
<img src="https://img.shields.io/badge/Linux-444444?style=flat-square&logo=linux&logoColor=white" alt="Linux">
<img src="https://img.shields.io/badge/GitHub%20Actions-2088FF?style=flat-square&logo=githubactions&logoColor=white" alt="GitHub Actions">

**English** · [Español](README.es.md)

[The problem](#-the-problem) &nbsp;·&nbsp;
[What it does](#-what-it-does) &nbsp;·&nbsp;
[Installation](#-installation) &nbsp;·&nbsp;
[Features](#-features) &nbsp;·&nbsp;
[How it works](#-how-it-works) &nbsp;·&nbsp;
[Limits](#-limits) &nbsp;·&nbsp;
[Questions](#-questions)

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/en/run-phone-dark.webp">
  <source media="(max-width: 600px)" srcset="docs/img/en/run-phone-light.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/run-dark.webp">
  <img src="docs/img/en/run-light.webp" alt="A game opens, the fast memory fills up and part of the game goes to the slow one" width="100%">
</picture>

<sub>A game opens and does not fit in the fast memory.</sub>

</div>

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/problem-dark.svg"><img src="docs/img/icons/problem-light.svg" alt="" width="26" align="absmiddle"></picture> The problem

| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/bars-dark.svg"><img src="docs/img/icons/bars-light.svg" alt="" width="36" align="absmiddle"></picture><br>A third of the RAM is slower | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/questions-dark.svg"><img src="docs/img/icons/questions-light.svg" alt="" width="36" align="absmiddle"></picture><br>The system hides it | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/chip-dark.svg"><img src="docs/img/icons/chip-light.svg" alt="" width="36" align="absmiddle"></picture><br>The BIOS has an option, but does it work? |
|:---:|:---:|:---:|
| With 16 + 32 GB, 32 GB work in dual channel. The other 16 GB use a single channel. | The Task Manager and Coreinfo leave out the nodes that have no cores, and the slow part is one of them. | It is called <i>Mixed DIMM config extended NUMA domain</i>, and nothing tells you whether it did anything. |

I made it because of my own PC: a Ryzen 5 7600 with a 16 GB stick and a 32 GB one. The BIOS had an option for that, and I had no way of seeing whether it did anything.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/chip-dark.svg"><img src="docs/img/icons/chip-light.svg" alt="" width="26" align="absmiddle"></picture> What it does

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/en/sticks-phone-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/img/en/sticks-phone-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/sticks-dark.svg">
  <img src="docs/img/en/sticks-light.svg" alt="16 GB of each stick work together and are the fast part. The other 16 GB are the slow one" width="100%">
</picture>

A **NUMA node** is a group of memory with its own speed and, usually, its own cores. In a server, each processor is one. In a PC with two different sticks, the second node comes from what does not pair up:

- **Node 0** takes the 16 GB of the small stick and another 16 GB of the large one. Both channels work at the same time, and all the cores are here.
- **Node 1** is the other half of the large stick. The cores can use it just the same, but through one channel, so it suits whatever does not fit in node 0. A game is better off in the fast one.

NUMA Monitor says in one sentence whether that is what your system sees. Then it shows how much of each node is in use, by which programs, and how high it got while you were playing. It only reads: it changes nothing on your PC and does not need administrator rights.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/install-dark.svg"><img src="docs/img/icons/install-light.svg" alt="" width="26" align="absmiddle"></picture> Installation

<details open>
<summary><b>Windows 10 and 11</b></summary>

Download [numa-monitor-windows-x64.zip](https://github.com/wolkowyski/numa-monitor/releases/latest/download/numa-monitor-windows-x64.zip), unzip it and open `numa-monitor.exe`. There is no installer.

It is not signed, so the first time Windows may show a warning: choose *More info → Run anyway*. The SHA-256 sum of each file is in [Releases](https://github.com/wolkowyski/numa-monitor/releases/latest).

</details>

<details>
<summary><b>Linux</b></summary>

```bash
curl -LO https://github.com/wolkowyski/numa-monitor/releases/latest/download/numa-monitor-linux-x64.tar.gz
tar xzf numa-monitor-linux-x64.tar.gz
./numa-monitor-linux-x64/numa-monitor
```

It works on Wayland and X11, on distributions with glibc 2.35 or newer. It needs OpenGL and `libxkbcommon`, which every desktop has.

</details>

> [!TIP]
> No PC like this one? `numa-monitor --demo` simulates it.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/features-dark.svg"><img src="docs/img/icons/features-light.svg" alt="" width="26" align="absmiddle"></picture> Features

### Which program is in the slow memory?

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/en/programs-phone-dark.webp">
  <source media="(max-width: 600px)" srcset="docs/img/en/programs-phone-light.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/programs-dark.webp">
  <img src="docs/img/en/programs-light.webp" alt="The Programs tab: a game has 12.6 GiB on node 0 and 3.1 GiB on node 1" width="100%">
</picture>

Each program appears with what it has in each node. If your game ended up in the slow part, here you see how much of it, and which other programs are taking the fast one. It counts the memory that belongs only to each program, so the sum is lower than the total in use.

### Which part of each stick is the fast one?

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/en/modules-phone-dark.webp">
  <source media="(max-width: 600px)" srcset="docs/img/en/modules-phone-light.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/modules-dark.webp">
  <img src="docs/img/en/modules-light.webp" alt="The Modules tab: the two sticks in their slots, with the fast part in gold and the slow one in blue" width="100%">
</picture>

It reads what the firmware says about each slot: brand, type, speed and channel. The gold part works in dual channel and the blue one does not. If the split does not match what the system sees, it shows the sticks and claims nothing else.

### What happened while I was playing?

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/en/history-phone-dark.webp">
  <source media="(max-width: 600px)" srcset="docs/img/en/history-phone-light.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/history-dark.webp">
  <img src="docs/img/en/history-light.webp" alt="The History tab: RAM and CPU of each node over time" width="100%">
</picture>

RAM and CPU of each node over the last 2, 5 or 10 minutes, or the last hour. The highest value of each node is kept with its time, so you can close the game and look at it afterwards. **Record CSV** saves every reading, to compare the same game with the option on and off.

### And also

<table><tr><td><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/chip-dark.svg"><img src="docs/img/icons/chip-light.svg" alt="" width="22" align="absmiddle"></picture> &nbsp;<b>Load&nbsp;of&nbsp;each&nbsp;thread</b></td><td>Each square is a thread: gray when idle, then green, amber and red.</td></tr><tr><td><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/bars-dark.svg"><img src="docs/img/icons/bars-light.svg" alt="" width="22" align="absmiddle"></picture> &nbsp;<b>Board&nbsp;or&nbsp;cards</b></td><td>Two ways of seeing the nodes: as a board, with the chips of each channel, or as cards, with a bar for each one. <i>More info</i> adds the cache, the free memory and the peak.</td></tr><tr><td><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/features-dark.svg"><img src="docs/img/icons/features-light.svg" alt="" width="22" align="absmiddle"></picture> &nbsp;<b>Colors</b></td><td>Light, dark or the theme of the system, and the nodes in these colors or in the ones of the Task Manager.</td></tr><tr><td><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/window-dark.svg"><img src="docs/img/icons/window-light.svg" alt="" width="22" align="absmiddle"></picture> &nbsp;<b>Mini&nbsp;view</b></td><td>Only the nodes, in a small window that stays on top. For the second monitor while you play.</td></tr><tr><td><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/report-dark.svg"><img src="docs/img/icons/report-light.svg" alt="" width="22" align="absmiddle"></picture> &nbsp;<b>Copy&nbsp;report</b></td><td>A summary ready to paste in a forum.</td></tr><tr><td><picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/server-dark.svg"><img src="docs/img/icons/server-light.svg" alt="" width="22" align="absmiddle"></picture> &nbsp;<b>Servers</b></td><td>Several nodes with cores: multi-socket, Threadripper and EPYC with NPS, Intel with SNC.</td></tr></table>

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/how-dark.svg"><img src="docs/img/icons/how-light.svg" alt="" width="26" align="absmiddle"></picture> How it works

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/en/option-phone-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/img/en/option-phone-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/option-dark.svg">
  <img src="docs/img/en/option-light.svg" alt="Without the option the system may use the slow part first. With it, it fills the fast one first" width="100%">
</picture>

The option does not turn dual channel on, because the sticks already work that way. It tells the system where the fast part ends, so that it fills it first. The [BIOS guide](docs/bios-guide.md) says where to find it, and its equivalents on Threadripper, EPYC and Xeon.

<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/img/en/flow-phone-dark.svg">
  <source media="(max-width: 600px)" srcset="docs/img/en/flow-phone-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/en/flow-dark.svg">
  <img src="docs/img/en/flow-light.svg" alt="Windows, Linux or the demo feed one provider, and a thread samples it for the window" width="100%">
</picture>

One thread reads the system and leaves each sample for the window, which never waits for it. Finding out where the memory of each program is takes longer, about 0.2 seconds for a hundred processes, so that runs apart and only while you look at its tab.

The reasons behind each decision are in the [design notes](docs/design.md).

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/terminal-dark.svg"><img src="docs/img/icons/terminal-light.svg" alt="" width="26" align="absmiddle"></picture> Command line

For servers without a desktop, or to ask for help in a forum.

```bash
numa-monitor --report          # nodes, modules and verdict, as text
numa-monitor --programs        # memory of each program on each node
numa-monitor --report --json   # either of them, as JSON
numa-monitor --help            # every option
```

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/limits-dark.svg"><img src="docs/img/icons/limits-light.svg" alt="" width="26" align="absmiddle"></picture> Limits

- It was tested on one real PC: Ryzen 5 7600, 32 + 16 GB, Windows 11. On Linux, in a container with a virtual display, and with every change on Ubuntu 22.04. Servers, only with simulated data. The [list of what was tested](docs/testing.md) has the details.
- It splits the channels only on AMD boards. On the others you see the sticks, without the split.
- Without administrator rights it cannot read the programs of the system or of another user. The tab says how many were left out.
- On Linux, the sticks need root: `sudo ./numa-monitor --report`.
- It does not move programs from one node to another, and it does not measure the speed of the memory.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/questions-dark.svg"><img src="docs/img/icons/questions-light.svg" alt="" width="26" align="absmiddle"></picture> Questions

<details>
<summary><b>What does each verdict mean?</b></summary>

| Verdict | What is going on |
|---|---|
| NUMA active: node 1 is memory-only | Mixed RAM with the option of the BIOS enabled. It works. |
| NUMA active: 4 nodes with CPU and memory | Servers, Threadripper and EPYC with NPS, Intel with SNC. |
| The system sees a single node | NUMA is disabled or the PC does not have it. If the RAM is mixed, the line below says so. |
| Nodes with cores but no memory | It is unusual: a stick that was not detected, or an option of the BIOS that splits the cores. |

</details>

<details>
<summary><b>Is it normal that the slow part is full of cache?</b></summary>

Yes. Cache is files the system keeps at hand, and it frees them by itself when a program needs the memory.

</details>

<details>
<summary><b>Is node 1 farther from the cores?</b></summary>

No. The other half of the same stick is in node 0. It is slower because it uses one channel.

</details>

<details>
<summary><b>The window does not open</b></summary>

It draws with OpenGL. In a virtual machine or over remote desktop, on Windows it starts again by itself with DirectX 12. If it still does not open, `numa-monitor --report` works without a window.

</details>

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/dev-dark.svg"><img src="docs/img/icons/dev-light.svg" alt="" width="26" align="absmiddle"></picture> Contributing

```bash
git clone https://github.com/wolkowyski/numa-monitor
cd numa-monitor
cargo run -- --demo
cargo test
```

It needs a stable [Rust](https://rustup.rs) and, on Debian or Ubuntu, `libxkbcommon-dev libgl1-mesa-dev libwayland-dev libx11-dev libfontconfig1-dev`. The tests draw every tab without a window, and every change opens the real one on Windows and Linux.

What helps most is a report from another board. If yours reads wrong, [open an issue](https://github.com/wolkowyski/numa-monitor/issues) with the text of `--report`.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/icons/license-dark.svg"><img src="docs/img/icons/license-light.svg" alt="" width="26" align="absmiddle"></picture> License

[MIT](LICENSE) © Braian Leonel Wolkowyski

The typeface is [B612](https://github.com/polarsys/b612), under the [SIL Open Font License](assets/fonts/OFL.txt), and the icons of the buttons are [Fluent](https://github.com/microsoft/fluentui-system-icons), under the [MIT license](assets/fonts/MIT-fluent-icons.txt) of Microsoft. The licenses of the Rust libraries come in the download, in `THIRD-PARTY.txt`.

<sub>The pictures show the real program in its demo mode, which simulates a PC with 32 + 16 GB, at its real speed.</sub>
