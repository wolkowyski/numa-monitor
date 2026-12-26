# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[semantic versioning](https://semver.org/).

## [2.1.0] - 2026-12-26

Version 2.0 left behind some details of the old window. They are back, inside the new one.

### Added

- **Cards:** the view of version 1, with a bar and the threads of each node. It is a click away from the board, and
  the app remembers which one you use.
- **Each thread has the color of its load:** gray when idle, then green, amber and red. On the board it also fills up,
  so the color is not the only sign.
- The processor and the system are always in sight, next to the tabs.
- **More info:** what is available, the cache, the free memory, the peak and the threads of each node (`0-11`), a
  click away. Closed, only what changes is in sight, and pointing at the memory shows the same. On Linux there is also
  the modified memory. The app remembers how you leave it.
- **Node colors**, in Settings: the original ones, or the light blue, pink, green and purple of the Task Manager.
- A question mark next to a memory-only node explains when programs use it.
- A window of 5 minutes in the history, and with *More info*, how long ago the last reading was.

### Changed

- **The buttons are icons**, the ones of Windows. The name of each one is under the pointer, and screen readers say it.
- **The dark theme is gray with light blue**, like the apps of Windows, instead of green. The light one stays the same.
- The charts have a finer grid and an area under each line.
- How full each node is goes first and large, and what was written twice is written once.
- What you press answers: the choice slides between the board and the cards, the details open, and a tick draws itself
  when the report is copied. The nodes fill up as the window opens. Once it is done nothing moves, so it uses the same
  processor time as before, and on Windows it respects the setting that turns the animations off.
- Each node of the board has its own panel, so it is clear where one ends.
- Everything grows with the window, up to a third. On a full screen the chips and the charts keep their shape, and
  with many nodes the charts go next to the board.
- The NUMA distances go from green to red, and warnings are amber.
- The chart of the first tab is always there: in a low window it is under the nodes.

### Fixed

- The theme chosen in version 1 was forgotten when updating.
- In a narrow window the buttons covered the end of the verdict, and a long line pushed "What it means" out of sight.

## [2.0.1] - 2026-12-25

### Added

- The download includes `THIRD-PARTY.txt`, with the licenses of the Rust libraries that go inside the program.

### Changed

- The files to download no longer have the version in their name, so a link to the last one never changes:
  `numa-monitor-windows-x64.zip` and `numa-monitor-linux-x64.tar.gz`.
- Inside, the chart is drawn in steps instead of one long function, and the checks stop a function of more than 80
  lines.

## [2.0.0] - 2026-12-25

### Added

- **Programs:** how much memory each program has on each node, in its own tab and in the terminal with
  `--programs`. On Windows it asks where every page is; on Linux it reads `/proc/<pid>/numa_maps`. No administrator
  rights needed.
- **Mini view:** a small window with only the nodes, always on top, to keep an eye on them while gaming.
- The peak of each node since the app opened, and when it was.
- One hour of history. Moving over the chart shows the value of each node at that moment.
- A theme that follows the system, and `--lang=es|en`.

### Changed

- **New window.** The nodes are drawn as a board, with their memory to scale. When the channels are known, each row
  of chips is one channel: mixed RAM shows two rows in node 0 and one in node 1, and says which module each part
  comes from.
- The Modules tab draws the sticks in their slots, with the part of each one that runs in dual channel.
- The window shows up 0.1 s earlier, because the counters open on another thread, and the program no longer wakes up
  20 times per second between readings. The `.exe` went from 8.7 to 7.6 MB.
- The CSV writes the time with milliseconds: at half a second, two samples had the same one.
- The JSON tells apart a firmware that lists no modules (`NoModules`) from other errors.
- The interface says that node 1 is slower because it uses one channel instead of two. It used to suggest that it was
  farther away.

### Fixed

- A node with cores but no memory made the "right now" line disappear, and the verdict said that every node had
  memory.
- Linux: an online node with no cores and no memory counted as a second node. With an incomplete `/sys` the window
  stayed empty.
- Two recordings started within the same second: the second one erased the first.
- `numa-monitor --report | head` ended with an error.
- Errors came out in Spanish with the interface in English, and the title of the window ignored the language chosen
  in the settings.
- Windows does not report modified memory by node, but the app and its README said it did.
- The demo mode showed a node without cores with memory used by its own cores.

## [1.1.2] - 2026-12-05

### Changed

- Interface on eframe/egui 0.38 and egui_plot 0.39; on Windows, `windows` crate 0.101; `dirs` 7.

## [1.1.1] - 2026-12-05

### Changed

- Dependencies updated within their compatible versions.
- CI and releases with the current versions of the actions; Dependabot proposes the updates.
- README with an architecture diagram and a section about limits.

## [1.1.0] - 2026-11-28

### Added

- RAM modules: the app reads the SMBIOS table of the firmware (on Windows without administrator rights; on Linux,
  the DMI table) and shows each slot with its channel, size, type, speed, maker and model.
- Channel split: with mixed RAM, how much memory runs in dual channel and how much in single channel, and which node
  each part is. It is only claimed when it matches the nodes the system sees.
- A "right now" line in the verdict: whether everything fits in the fast RAM or programs already use the memory-only
  node. With NUMA disabled, it says what to look for in the BIOS.
- **Memory** tab with the explanation of the split, a diagram by channel and the table of modules.
- The modules, the split and the "right now" line also come in `--report`, in the copied report and in
  `--report --json`.

## [1.0.0] - 2026-11-28

First stable version. The code is the one of 0.9.0, now tested on real hardware.

### Tested

- Windows 11 25H2 with a Ryzen 5 7600 and mixed RAM of 32 + 16 GB, with the NUMA option enabled and disabled.
- CachyOS.

### Changed

- The links of the README and the app point to `wolkowyski/numa-monitor`.

## [0.9.0] - 2026-11-28

First public version, for testing.

### Added

- Window with the NUMA verdict, cards with the RAM and CPU of each node, history, topology and NUMA statistics
  (Linux).
- Detection of memory-only nodes on Windows and Linux.
- Session recording to CSV.
- A button to copy a report in Markdown.
- Terminal mode: `--report` and `--report --json`.
- Demo mode with three profiles: `mixed`, `single` and `server`.
- Interface in Spanish and English, dark and light themes, "always on top" option.
- Automatic releases for Windows x64 and Linux x64.
