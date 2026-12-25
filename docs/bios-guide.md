# BIOS guide: where the NUMA options are

**English** | [Español](bios-guide.es.md)

Names and menus change with the maker of the board and the BIOS version. This guide says what to look for and
where it usually is. **Before touching anything, save your current settings to a BIOS profile**, so you can go
back in one click.

## AMD with mixed RAM (Ryzen AM5 and AM4)

The typical case: a 32 GB module and a 16 GB one. The part both modules share runs in dual channel and the rest in
single channel.

- **Option:** `Mixed DIMM config extended NUMA domain`
- **Where it usually is:** `Settings → AMD CBS → SOC Miscellaneous Control` (Gigabyte and MSI), or a similar `AMD CBS`
  menu on other brands.
- **Value:** `Enabled`.
- **Expected result:** two nodes. Node 0 has all the cores and the dual-channel memory; node 1 is **memory-only**,
  with the single-channel part.

NUMA Monitor should say: *"NUMA active: node 1 is memory-only"*.

## AMD Threadripper and EPYC

- **Option:** `NUMA nodes per socket` (NPS): `NPS0`, `NPS1`, `NPS2` or `NPS4`.
- **Where it usually is:** `AMD CBS → DF Common Options → Memory Addressing`.
- `NPS1` is one node per socket. `NPS2` and `NPS4` split the processor into 2 or 4 nodes, each one with its own
  cores and memory channels.
- Some boards also have `ACPI SRAT L3 Cache as NUMA Domain`, which makes a node of each L3 cache block.

## Intel Xeon (and some server Core)

- **Option:** `Sub-NUMA Clustering` (SNC), with values `SNC2` or `SNC4`.
- **Where it usually is:** `Socket Configuration → Uncore Configuration` or `Memory Configuration`.

## Servers with several sockets

- **Option:** `Node Interleaving` or `Memory Interleaving`.
- With **Disabled**, the system sees a node per socket. With **Enabled**, the memory is mixed and there is a single
  node.

## If there is still a single node

- Check that you left with **Save & Exit** (F10 on many boards).
- Some options only show up in the **advanced mode** of the BIOS (F2 on Gigabyte).
- With mixed RAM, the option only makes sense if the modules have different sizes.
- If your board has none of these options, the machine works with a single node and there is nothing to enable.
