#!/usr/bin/env python3
"""Lists every version of the built-in tree textures that git has ever held
(`assets/trees/textures/shipped.txt`: one `name hash` a line, the hash
FNV-1a 64 of the file's bytes as hex).

The editor writes these pictures into a project's `assets/trees/textures/`
when a tree is grown there. A file that matches one of these versions came
from an older editor and nobody has changed it, so the editor replaces it
with the current picture; any other file is the user's own and is kept.

Run it after re-baking a tree texture (`bake.py`) and commit the result:
the editor's test `every_built_in_tree_map_is_listed_as_shipped` fails
until the current pictures are listed.
"""
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FOLDER = "assets/trees/textures"
OUT = ROOT / FOLDER / "shipped.txt"


def fnv1a(data: bytes) -> int:
    h = 0xCBF29CE484222325
    for b in data:
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def git(*args) -> bytes:
    return subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True).stdout


def main():
    paths = {
        p for p in git("log", "--format=", "--name-only", "--", FOLDER).decode().split("\n")
        if p.endswith((".jpg", ".png"))
    }
    # The working tree's pictures too, so a fresh bake is listed before
    # its commit.
    paths |= {str(p.relative_to(ROOT)) for p in (ROOT / FOLDER).glob("*.jpg")}
    paths |= {str(p.relative_to(ROOT)) for p in (ROOT / FOLDER).glob("*.png")}
    seen = set()
    for path in sorted(paths):
        name = Path(path).name
        blobs = set()
        for rev in git("rev-list", "--all", "--", path).decode().split():
            line = git("ls-tree", rev, "--", path).decode().split()
            if len(line) >= 3:
                blobs.add(line[2])
        datas = [git("cat-file", "blob", b) for b in sorted(blobs)]
        if (ROOT / path).exists():
            datas.append((ROOT / path).read_bytes())
        for data in datas:
            seen.add((name, f"{fnv1a(data):016x}"))
    lines = [f"{name} {h}" for name, h in sorted(seen)]
    OUT.write_text(
        "# Every version of the built-in tree pictures the editor has shipped\n"
        "# (scripts/tree-texture-history.py): name, FNV-1a 64 of its bytes.\n"
        + "\n".join(lines) + "\n"
    )
    print(f"{OUT.relative_to(ROOT)}: {len(lines)} versions of {len({n for n, _ in seen})} pictures")


if __name__ == "__main__":
    main()
