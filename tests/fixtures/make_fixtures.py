"""Genera árboles /sys y /proc falsos para los tests del proveedor de Linux.
Uso: python3 tests/fixtures/make_fixtures.py  (reescribe tests/fixtures/linux/)"""
import os, shutil

BASE = os.path.join(os.path.dirname(__file__), "linux")
GIB_KB = 1024 * 1024


def w(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", newline="\n") as f:
        f.write(text)


def rng(cpus):
    return f"{cpus[0]}-{cpus[-1]}" if cpus else ""


def proc(root, ncpu, total_kb, model):
    stat = "cpu  0 0 0 0 0 0 0 0 0 0\n"
    for c in range(ncpu):
        stat += f"cpu{c} {100+c} 0 {50+c} {1000+c} 10 0 0 0 0 0\n"
    stat += "intr 1\nctxt 2\n"
    w(f"{root}/proc/stat", stat)
    w(f"{root}/proc/meminfo",
      f"MemTotal: {total_kb} kB\nMemFree: {total_kb//2} kB\nMemAvailable: {total_kb*3//4} kB\n"
      f"Buffers: 0 kB\nCached: {total_kb//8} kB\nDirty: 100 kB\n")
    w(f"{root}/proc/cpuinfo", "".join(
        f"processor\t: {c}\nmodel name\t: {model}\n\n" for c in range(ncpu)))


def tree(name, nodes, distances, model):
    """nodes: lista de (id, cpus, mem_gib)."""
    root = os.path.join(BASE, name)
    sysn = f"{root}/sys/devices/system/node"
    ids = [n[0] for n in nodes]
    w(f"{sysn}/online", ",".join(map(str, ids)) + "\n")
    w(f"{sysn}/possible", ",".join(map(str, ids)) + "\n")
    w(f"{sysn}/has_cpu", ",".join(str(i) for i, c, _ in nodes if c) + "\n")
    w(f"{sysn}/has_memory", ",".join(str(i) for i, _, m in nodes if m) + "\n")
    for k, (i, cpus, gib) in enumerate(nodes):
        d = f"{sysn}/node{i}"
        w(f"{d}/cpulist", rng(cpus) + "\n")
        t = gib * GIB_KB
        free, af, inf = t // 2, t // 8, t // 16
        w(f"{d}/meminfo",
          f"Node {i} MemTotal:       {t} kB\nNode {i} MemFree:        {free} kB\n"
          f"Node {i} MemUsed:        {t-free} kB\nNode {i} Active(file):   {af} kB\n"
          f"Node {i} Inactive(file): {inf} kB\nNode {i} Dirty:          100 kB\n"
          f"Node {i} Writeback:      0 kB\nNode {i} FilePages:      {af+inf} kB\n"
          f"Node {i} SReclaimable:   1024 kB\nNode {i} HugePages_Total:     0\n")
        w(f"{d}/distance", " ".join(map(str, distances[k])) + "\n")
        w(f"{d}/numastat",
          f"numa_hit {1000*(i+1)}\nnuma_miss {10*i}\nnuma_foreign 0\ninterleave_hit 5\n"
          f"local_node {990*(i+1)}\nother_node {20*i}\n")
    ncpu = sum(len(c) for _, c, _ in nodes)
    proc(root, ncpu, sum(m for *_, m in nodes) * GIB_KB, model)


if __name__ == "__main__":
    shutil.rmtree(BASE, ignore_errors=True)
    tree("mixed", [(0, list(range(12)), 32), (1, [], 16)], [[10, 12], [12, 10]],
         "AMD Ryzen 5 7600 6-Core Processor")
    tree("single", [(0, list(range(8)), 16)], [[10]], "Intel(R) Core(TM) i5-8400 CPU @ 2.80GHz")
    srv = [[10 if a == b else 21 for b in range(4)] for a in range(4)]
    tree("server", [(i, list(range(i*8, i*8+8)), 64) for i in range(4)], srv,
         "AMD EPYC 7543 32-Core Processor")
    tree("sparse", [(0, [0, 1, 2, 3], 8), (2, [4, 5, 6, 7], 8)], [[10, 20], [20, 10]],
         "Generic CPU")
    proc(os.path.join(BASE, "nonuma"), 4, 8 * GIB_KB, "Virtual CPU")
    # cpulist dice 0-3 pero la CPU 2 no está en /proc/stat (offline), y no hay cpuinfo.
    tree("offline", [(0, [0, 1, 2, 3], 8)], [[10]], "x")
    root = os.path.join(BASE, "offline")
    os.remove(f"{root}/proc/cpuinfo")
    stat = open(f"{root}/proc/stat").read().splitlines(keepends=True)
    open(f"{root}/proc/stat", "w", newline="\n").write("".join(l for l in stat if not l.startswith("cpu2 ")))
    print("fixtures listas en", BASE)
