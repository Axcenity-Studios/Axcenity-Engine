#!/usr/bin/env python3
"""Checks the crate graph against the architecture's rules, from
`cargo metadata` alone (no build, a few seconds; engineering audit EA01-6):

1. The forbidden edges (wiki/Architecture/System-Dependencies.md, "Forbidden
   edges"), followed transitively through normal dependencies, so `render`
   reaching `core` through another crate fails too.
2. `docs/architecture/crates.md`'s "May depend on" column against each
   crate's manifest: an engine crate a manifest uses but the table doesn't
   name fails; one the table names that the manifest doesn't use is a
   warning. Names after "never", and in a parenthesis about tests, are
   left out.
3. The player against `scripts/player-forbidden-deps.txt`, the list the
   platform checks and ci.yml grep `cargo tree` for, followed transitively.

    python3 scripts/check-crates.py

Exit code 1 on any failure. `scripts/check-platform.*` run it.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CRATES_DOC = ROOT / "docs" / "architecture" / "crates.md"
PLAYER_FORBIDDEN = ROOT / "scripts" / "player-forbidden-deps.txt"

# (crate, rule, what): `rule` is ("never", {names}) or ("only", {names}).
# Names are engine crates as crates.md writes them (`mesh_edit`) or
# third-party packages (`wgpu`). "only" limits engine crates; third-party
# ones are free.
RULES = [
    ("render", ("never", {"core", "script", "ui", "scene", "winit"}),
     "ADR-0003: the renderer consumes only draw data"),
    ("script", ("never", {"render", "audio"}), "the server links script (M8)"),
    ("physics", ("never", {"character", "nav"}), "queries flow one way"),
    ("character", ("never", {"nav"}), "queries flow one way"),
    ("sim", ("never", {"render", "wgpu", "egui", "winit", "kira", "cpal"}),
     "the server links sim"),
    ("server", ("never", {"render", "wgpu", "egui", "winit", "kira", "cpal"}),
     "the server has no GPU, audio or window (M8)"),
    ("mesh_edit", ("never", {"render", "physics"}), "pure CPU geometry"),
    # `platform` is std-only files and clocks (web player groundwork), which
    # every crate the player links uses instead of `std::fs`.
    ("terrain", ("only", {"bench", "core", "platform"}), "algorithms only"),
    ("blocks-runtime", ("only", set()), "must stay safe for the player"),
    ("platform", ("only", set()), "render reads it and must not reach core"),
    ("save", ("only", {"bench", "core", "platform"}), "saves live in the data folder"),
    # `render-types` is plain data (no GPU) that `assets` builds models with.
    ("avatar", ("only", {"assets", "bench", "core", "platform", "render-types"}), "ADR-0033"),
]


def metadata() -> dict:
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return json.loads(out)


def short(name: str) -> str:
    """`axcenity-mesh-edit` as crates.md writes it: `mesh_edit`."""
    return name.removeprefix("axcenity-")


def normalize(name: str) -> str:
    return name.replace("_", "-")


def graph(meta: dict) -> tuple[dict[str, str], dict[str, set[str]], set[str]]:
    """Package id to name, normal dependencies by id, and the workspace's ids."""
    names = {p["id"]: p["name"] for p in meta["packages"]}
    edges: dict[str, set[str]] = {}
    for node in meta["resolve"]["nodes"]:
        edges[node["id"]] = {
            dep["pkg"]
            for dep in node["deps"]
            if any(kind["kind"] is None for kind in dep["dep_kinds"])
        }
    return names, edges, set(meta["workspace_members"])


def reachable(start: str, edges: dict[str, set[str]]) -> set[str]:
    seen: set[str] = set()
    todo = [start]
    while todo:
        for dep in edges.get(todo.pop(), ()):
            if dep not in seen:
                seen.add(dep)
                todo.append(dep)
    return seen


def may_use(cell: str) -> str:
    """The part of a "May depend on" cell that lists normal dependencies."""
    cell = re.split(r"\bnever\b", cell)[0]
    return re.sub(r"\([^)]*\btests?\b[^)]*\)", "", cell)


def doc_table() -> dict[str, tuple[int, set[str]]]:
    """crates.md's rows: crate to (line, the crates its last column names)."""
    rows = {}
    for number, line in enumerate(CRATES_DOC.read_text().splitlines(), 1):
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if len(cells) < 3 or not re.fullmatch(r"`[a-z_-]+`", cells[0]):
            continue
        rows[normalize(cells[0].strip("`"))] = (
            number,
            # Names after "never" are what the crate must not use, and a
            # parenthesis about tests names dev-dependencies.
            {normalize(n) for n in re.findall(r"`([a-z_-]+)`", may_use(cells[-1]))},
        )
    return rows


def main() -> int:
    meta = metadata()
    names, edges, members = graph(meta)
    by_short = {normalize(short(names[i])): i for i in members}
    engine = set(by_short)
    failures: list[str] = []
    warnings: list[str] = []

    for crate, (kind, listed), why in RULES:
        crate = normalize(crate)
        if crate not in by_short:
            failures.append(f"rule for `{crate}`, which isn't a workspace crate")
            continue
        reached = {normalize(short(names[i])) for i in reachable(by_short[crate], edges)}
        reached.discard("workspace-hack")
        if kind == "never":
            bad = reached & {normalize(n) for n in listed}
        else:
            bad = (reached & engine) - {normalize(n) for n in listed}
        for name in sorted(bad):
            failures.append(f"`{crate}` reaches `{name}` ({kind} rule: {why})")

    # The player: the same list the platform checks grep for.
    patterns = [
        line.strip()
        for line in PLAYER_FORBIDDEN.read_text().splitlines()
        if line.strip() and not line.startswith("#")
    ]
    forbidden = re.compile("^(" + "|".join(patterns) + ")$")
    for dep in sorted(reachable(by_short["player"], edges)):
        if forbidden.match(names[dep]):
            failures.append(f"`player` reaches `{names[dep]}` (scripts/player-forbidden-deps.txt)")

    rows = doc_table()
    for crate in sorted(engine - {"workspace-hack"}):
        uses = {
            normalize(short(names[d])) for d in edges.get(by_short[crate], ()) if d in members
        } - {"workspace-hack"}
        if crate not in rows:
            failures.append(f"crates.md has no row for `{crate}`")
            continue
        line, named = rows[crate]
        for dep in sorted(uses - named):
            failures.append(f"crates.md:{line}: `{crate}` uses `{dep}`, which its row doesn't name")
        for dep in sorted((named & engine) - uses - {crate}):
            warnings.append(f"crates.md:{line}: `{crate}`'s row names `{dep}`, which it doesn't use")

    for warning in warnings:
        print(f"warning: {warning}")
    for failure in failures:
        print(f"error: {failure}")
    print(f"{len(engine)} crates, {len(failures)} errors, {len(warnings)} warnings")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
