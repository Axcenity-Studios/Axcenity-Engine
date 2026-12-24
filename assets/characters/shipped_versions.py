#!/usr/bin/env python3
"""Writes shipped-versions.txt: every version of every file of the
character library that the engine has shipped, so opening an older
project can tell a file the engine copied in (and may replace) from one a
person changed (kept). `crates/project/src/character_refresh.rs` reads it.

A line per version: its git blob ID (`git hash-object`), a space, and its
path inside assets/characters/. It covers the history of HEAD (it needs a
full clone: `git fetch --unshallow` in a shallow one) and the files as they
are in the working tree. Run it after changing any library file; the test
`the_shipped_versions_list_the_current_files` fails until it is.

    python assets/characters/shipped_versions.py
"""

import subprocess
import sys
from pathlib import Path

LIBRARY = Path(__file__).resolve().parent
OUT = LIBRARY / "shipped-versions.txt"
PREFIX = "assets/characters/"


def git(*args: str) -> str:
    return subprocess.run(
        ["git", *args], cwd=LIBRARY, check=True, capture_output=True, text=True
    ).stdout


def main() -> int:
    if git("rev-parse", "--is-shallow-repository").strip() == "true":
        print("a shallow clone lacks the history: git fetch --unshallow", file=sys.stderr)
        return 1
    versions: set[tuple[str, str]] = set()
    # Every blob each commit left at each path (`--raw`: old and new IDs).
    raw = git(
        "log", "--format=", "--raw", "--no-abbrev", "--no-renames", "HEAD", "--", ":(top)" + PREFIX
    )
    for line in raw.splitlines():
        if not line.startswith(":"):
            continue
        meta, path = line.split("\t", 1)
        blob = meta.split()[3]
        if set(blob) != {"0"} and path.startswith(PREFIX):
            versions.add((blob, path[len(PREFIX):]))
    # And the files as they are now, committed or not.
    files = [p for p in LIBRARY.rglob("*") if p.is_file() and p != OUT]
    for start in range(0, len(files), 500):
        chunk = files[start : start + 500]
        blobs = git("hash-object", "--", *map(str, chunk)).split()
        for blob, file in zip(blobs, chunk):
            versions.add((blob, file.relative_to(LIBRARY).as_posix()))
    lines = sorted(f"{blob} {path}" for blob, path in versions)
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{len(lines)} versions of {len({path for _, path in versions})} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
