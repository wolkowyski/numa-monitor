# Design notes

Why NUMA Monitor is the way it is. The full design documents of versions 1.0 and 1.1 (in Spanish) are in the
history of the repository, under `docs/diseno` up to version 1.1.2.

## What it must never do

- **Give a wrong verdict.** Saying "NUMA active" when it is not, or the other way round, is worse than saying
  nothing. When the data does not support a conclusion, the app shows the data and stops there.
- **Ask for administrator or root rights.** Everything on screen comes from what a normal user can read. The one
  exception, the RAM modules on Linux, says so and gives the command.
- **Break on an ordinary PC.** A PC without NUMA, a virtual machine or a container shows one node and explains it.
- **Weigh on what it measures.** One reading per interval, on its own thread, and no animation that redraws the
  window by itself. What moves is the answer to a click, to the pointer or to the window opening. It takes less than
  a second, and after that nothing is drawn until the next reading.

## Where the data comes from

| | Windows | Linux |
|---|---|---|
| Nodes and threads | `GetLogicalProcessorInformationEx`, `GetNumaHighestNodeNumber` | `/sys/devices/system/node` |
| Memory of each node | PDH counters `NUMA Node Memory`, asked for by their English name; `GetNumaAvailableMemoryNodeEx` if they fail | `nodeN/meminfo` |
| CPU use | `NtQuerySystemInformationEx`, group by group | `/proc/stat` |
| Programs on each node | `QueryWorkingSetEx`, page by page | `/proc/<pid>/numa_maps` |
| RAM modules | SMBIOS table, `GetSystemFirmwareTable` | the same table, `/sys/firmware/dmi/tables/DMI` (root) |
| Distances and allocation statistics | not available | `nodeN/distance`, `nodeN/numastat` |

- A node without cores is missing from the Windows processor APIs. The app walks through every node id and keeps
  the ones with cores **or** memory. That is the reason it shows nodes other tools do not.
- Windows has no counter for the modified list by node, so that figure only exists on Linux.
- The meminfo of a node has no `MemAvailable`. It is approximated as free memory + file cache + reclaimable slab.
- The SMBIOS table is decoded here, in about a hundred lines, instead of going through WMI or `dmidecode`. Serial
  numbers and asset tags are never read.

## When it talks about channels

"This part runs in dual channel" is only said when all of this holds:

1. Every installed module names its channel in the format of AMD boards (`P0 CHANNEL A`), confirmed with a real
   table. Intel boards use others where the letter can be a sub-channel: guessing would end up as bad advice.
2. There are modules on exactly two channels of the same socket.
3. The sizes match the nodes the system sees, with a margin of 5 %: a memory-only node as large as what is left
   over from the bigger channel, and the rest adding up to twice the smaller one.

Without the third one the modules are drawn, but no node is named.

## The line under the verdict

It says what is going on now. With a memory-only node there are two questions, each one with two thresholds so the
line does not flicker around a limit:

| | Starts | Ends |
|---|---|---|
| The node with cores is almost full | 90 % | 85 % |
| The memory-only node is in use | 1 GiB | 0.75 GiB |

"In use" leaves the cache out, because the system frees it by itself.

## What is in sight

- Always: what changes and is worth a look. How busy the threads are, how full the memory is and the chart.
- With **More info**, or under the pointer: what explains it or is seldom needed. Nothing is only in one place that has
  to be guessed.
- The buttons are icons from [Fluent](https://github.com/microsoft/fluentui-system-icons), and each one has its name
  under the pointer and for screen readers. The tabs keep their text: they are names of places, not actions.
- The nodes come in the gold and blue of the logo, or in the colors of the Task Manager. In both, the order keeps
  neighbors apart for color-blind people, and the number of the node is always written.

## The programs

Finding out where the memory of a program is means asking about each of its pages. On the reference PC that takes
0.2 s for a hundred processes, so it is only done while the tab is open, every 10 s, on another thread. It counts
private memory: what several programs share belongs to none of them.

## Left out on purpose

- **Changing anything:** no BIOS options, no affinity, no "freeing" RAM. It only reads.
- **Speed tests.** It is a live monitor; a benchmark would disturb what it shows.
- **Telling whether EXPO or XMP is on.** The firmware does not say it reliably: the 5600 MT/s module of the
  reference PC reports 6400 as its top speed.
- **An installer, automatic updates, macOS and ARM.**
