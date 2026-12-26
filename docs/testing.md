# Manual tests

`cargo test` covers the parsers, the verdict, the channels, the CSV, the reports and the sampling, and draws every
view in both languages without a window. CI runs it on Linux and Windows and then opens the real window on both.
What depends on the hardware is checked by hand with this list.

## Tested so far

| Version | Machine | Result |
|---|---|---|
| 0.9.0 | Windows 11 25H2, Ryzen 5 7600, 32 + 16 GB, NUMA enabled and disabled | Right verdict in both cases |
| 0.9.0 | The same machine with CachyOS | It works |
| 1.1.1 | Windows 11 25H2, the same machine, NUMA enabled | `--report` matches `Get-Counter` (32,405 and 16,351 MB) and `Win32_PhysicalMemory` (16 + 32 GB at 6400 MT/s) |
| 2.0.0 | Windows 11 25H2, the same machine, NUMA enabled | 64 MB placed by hand on node 1 show up on node 1 in the program scan. Per program it comes out 3 to 8 % below the "private working set" of Windows. The window opens with OpenGL and with DirectX 12 |
| 2.0.0 | Debian 13 in a container (WSL2 kernel, one node) | Tests, `--report`, `--programs` and the window on a virtual display |
| 2.1.0 | Windows 11 25H2, the same machine, NUMA enabled | The window next to 1.1.2 and 2.0.1, with real data and with 1, 2 and 4 simulated nodes, from 760 × 480 to 1920 × 1040, in both themes, languages and sets of colors. Settings saved by 1.1.2 keep their theme |

Still to be tested: Windows 10, machines with cores on several nodes (servers, Threadripper, EPYC), the Modules tab
on Linux with root, Intel boards, and 2.0.0 on a real Linux desktop and with NUMA disabled.

## On Windows

- [ ] The `.exe` opens with a double click and asks for no rights.
- [ ] The total of each node matches `Get-Counter '\NUMA Node Memory(*)\Total MBytes'`.
- [ ] Node 0 has every thread of the processor and node 1 says "no cores".
- [ ] **Modules** shows the same as `Get-CimInstance Win32_PhysicalMemory`, empty slots included.
- [ ] Opening a heavy program moves the threads, the chips and the line under the verdict, without flickering, and
      takes the threads from green to amber and red.
- [ ] **Programs** lists what the Task Manager lists, with similar figures.
- [ ] Every icon says its name under the pointer, and the Narrator reads it.
- [ ] With *Settings → Accessibility → Visual effects → Animation effects* off, nothing moves.
- [ ] **Copy report** pastes the whole report. **Record CSV** writes a row per node and reading.
- [ ] **Mini view** stays on top of the other windows and goes back to the previous size.
- [ ] Closing and opening again keeps language, theme, interval, folder, view and *More info*.
- [ ] With NUMA disabled: *"The system sees a single node"*, and the line below names the mixed RAM.

## On Linux

- [ ] The window opens on Wayland and on X11.
- [ ] The figures match `numactl -H` and `numastat -m`.
- [ ] **Accesses** changes over time and its distances are the ones of `numactl -H`.
- [ ] **Programs** matches `numastat -p <pid>` for a program of the same user.
- [ ] Without root, **Modules** says which rights are missing; `sudo ./numa-monitor --report` lists them.
