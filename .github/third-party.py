"""Writes the licenses of the Rust libraries that go inside the program, which ask to travel with it.

    python .github/third-party.py x86_64-pc-windows-msvc THIRD-PARTY.txt"""

import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

target, output = sys.argv[1], Path(sys.argv[2])
found = subprocess.run(
    ["cargo", "metadata", "--locked", "--format-version=1", f"--filter-platform={target}"], capture_output=True, check=True
)
data = json.loads(found.stdout)
packages = {p["id"]: p for p in data["packages"]}
nodes = {n["id"]: n for n in data["resolve"]["nodes"]}

# Only what is linked: not what builds the program or tests it.
inside, pending = set(), [data["resolve"]["root"]]
while pending:
    for dependency in nodes[pending.pop()]["deps"]:
        linked = any(kind["kind"] is None for kind in dependency["dep_kinds"])
        macro = any("proc-macro" in t["kind"] for t in packages[dependency["pkg"]]["targets"])
        if linked and not macro and dependency["pkg"] not in inside:
            inside.add(dependency["pkg"])
            pending.append(dependency["pkg"])

texts, without = defaultdict(list), []
for package in sorted((packages[i] for i in inside), key=lambda p: (p["name"], p["version"])):
    name = f"{package['name']} {package['version']} ({package['license'] or 'see its page'})"
    folder = Path(package["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and re.match(r"(?i)(licen[sc]e|copying|notice|unlicense)", f.name))
    for file in files:
        texts[file.read_text(encoding="utf-8", errors="replace").strip()].append(name)
    if not files:
        without.append(f"{name}  {package['repository'] or 'https://crates.io/crates/' + package['name']}")

line = "=" * 78
parts = ["NUMA Monitor includes these libraries, each one under its own license."]
if without:
    parts.append("These do not carry the text of their license in their package:\n\n" + "\n".join(without))
parts += [f"{line}\n" + "\n".join(dict.fromkeys(names)) + f"\n{line}\n\n{text}" for text, names in sorted(texts.items(), key=lambda t: t[1])]
output.write_text("\n\n\n".join(parts) + "\n", encoding="utf-8", newline="\n")
print(f"{output}: {len(inside)} libraries, {len(texts)} different texts, {len(without)} without one")
