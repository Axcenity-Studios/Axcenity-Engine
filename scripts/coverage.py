#!/usr/bin/env python3
"""Measures each crate's line coverage from its own tests (engineering audit
EA08-9, R22.8) and compares it with the floor in FLOORS.

    python3 scripts/coverage.py                 # every crate in FLOORS
    python3 scripts/coverage.py net gameplay    # just these

Needs `cargo install cargo-llvm-cov --locked` and `rustup component add
llvm-tools-preview`. Each crate builds and runs on its own, so a run stays
within memory; the whole list takes a while. Run it by hand about once a
month and copy the table into wiki/Development/Testing-Strategy.md
("Coverage"). No gate: a crate under its floor gets a QA ID, not a failed
check.
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# crate: (floor %, extra packages whose tests count). The floors are the
# audit's: 60% for the crates every game or host relies on, 40% for the
# thinly tested ones.
FLOORS: dict[str, tuple[int, list[str]]] = {
    "core": (60, []),
    "net": (60, []),
    "script": (60, []),
    "physics": (60, []),
    "project": (60, []),
    "save": (60, []),
    "updater": (60, []),
    "relay": (60, []),
    "collab-server": (60, []),
    "gameplay": (40, []),
    # Its translator is tested from `blocks`.
    "blocks-runtime": (40, ["blocks"]),
    "editor-ui-designer": (40, []),
    "editor-model-studio": (40, []),
    "editor-node-graph": (40, []),
}


def folder(crate: str) -> str:
    """The crate's folder under crates/ (`mesh-edit` lives in `mesh_edit`)."""
    for name in (crate, crate.replace("-", "_")):
        if (ROOT / "crates" / name).is_dir():
            return name
    raise SystemExit(f"no crates/{crate}")


def measure(crate: str, extra: list[str]) -> tuple[int, int]:
    """(lines covered, lines) of crates/<crate>/src from these packages' tests."""
    packages = [arg for name in [crate, *extra] for arg in ("-p", f"axcenity-{name}")]
    out = subprocess.run(
        ["cargo", "llvm-cov", "nextest", *packages, "--json", "--summary-only", "--locked", "--ignore-run-fail"],
        cwd=ROOT,
        check=True,
        stdout=subprocess.PIPE,
        text=True,
    ).stdout
    prefix = str(ROOT / "crates" / folder(crate) / "src") + "/"
    covered = total = 0
    for data in json.loads(out)["data"]:
        for file in data["files"]:
            name = file["filename"].replace("\\", "/")
            if name.startswith(prefix.replace("\\", "/")) and "test" not in Path(name).name:
                lines = file["summary"]["lines"]
                covered += lines["covered"]
                total += lines["count"]
    return covered, total


def main() -> int:
    crates = sys.argv[1:] or list(FLOORS)
    rows = []
    for crate in crates:
        floor, extra = FLOORS.get(crate, (0, []))
        covered, total = measure(crate, extra)
        percent = 100.0 * covered / total if total else 0.0
        rows.append((crate, extra, total, percent, floor))
        print(f"{crate}: {percent:.1f}% of {total} lines", file=sys.stderr)
    print("| Crate | Tests counted | Lines (no test files) | Line coverage | Floor |")
    print("|---|---|---|---|---|")
    under = 0
    for crate, extra, total, percent, floor in rows:
        tests = ", ".join(f"`{name}`" for name in [crate, *extra])
        mark = " **under**" if percent < floor else ""
        under += percent < floor
        print(f"| `{crate}` | {tests} | {total:,} | {percent:.1f}%{mark} | {floor}% |")
    print(f"\n{len(rows)} crates, {under} under their floor", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
