#!/usr/bin/env python3
"""Changelog entries: one small file per change, so pull requests never edit
the same lines of the wiki's history pages (docs/development.md, "Changelog
entries").

A change adds `wiki/Changelog/Entries/<YYYY-MM-DD>-<slug>.md`:

    ---
    date: 2026-12-24
    history: One line for Documentation history (when the change edits the wiki)
    pages: Engine-Systems/Networking, Roadmap/Known-Limitations
    by: Claude
    ---
    - **What changed, as a title** (`crate` `file.rs` `name`): what it does now and why.

The body is the Engineering changelog bullet, written as it would be on the
day's page (links relative to the entry file); leave it out for a wiki-only
edit. `history`, with `pages` and `by`, is the Documentation history row;
leave them out when no wiki page changed. An entry needs one or the other.

    python scripts/changelog.py check   # every entry well formed (check-wiki.py runs this too)
    python scripts/changelog.py show    # the entries not folded in yet, newest day first
    python scripts/changelog.py fold    # move them into the day pages and delete them

`fold` writes the bullets under their day's heading in Engineering
changelog, the rows at the top of Documentation history, and the five
newest rows on Home. Run it only in a pull request of its own (the
organize skill does), never in a feature pull request: folding edits the
shared pages, which is what entries are there to avoid.
"""

from __future__ import annotations

import os
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WIKI = ROOT / "wiki"
ENTRIES = WIKI / "Changelog" / "Entries"
ENGINEERING = WIKI / "Changelog" / "Engineering-Changelog.md"
HISTORY = WIKI / "Changelog" / "Documentation-History.md"
HOME = WIKI / "Home.md"
NAME = re.compile(r"^(\d{4}-\d{2}-\d{2})-[a-z0-9]+(?:-[a-z0-9]+)*\.md$")
DATE = re.compile(r"^\d{4}-\d{2}-\d{2}$")
LINK = re.compile(r"(?<!!)(\[[^\]]*\]\()([^)\s]+)((?:\s+\"[^\"]*\")?\))")
DAY = re.compile(r"^## (\d{4}-\d{2}-\d{2})\s*$")
KEYS = {"date", "history", "pages", "by"}


@dataclass
class Entry:
    path: Path
    date: str = ""
    meta: dict[str, str] = field(default_factory=dict)
    body: str = ""
    problems: list[str] = field(default_factory=list)

    @property
    def history(self) -> str:
        return self.meta.get("history", "")


def read(path: Path) -> Entry:
    entry = Entry(path)
    name = NAME.match(path.name)
    if not name:
        entry.problems.append("name it <YYYY-MM-DD>-<words-with-dashes>.md, in lower case")
    text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
    if not text.startswith("---\n"):
        entry.problems.append("start with front matter (`---`, `date: YYYY-MM-DD`, `---`)")
        return entry
    end = text.find("\n---", 3)
    if end < 0:
        entry.problems.append("close the front matter with `---`")
        return entry
    for line in text[4:end].splitlines():
        if not line.strip():
            continue
        key, colon, value = line.partition(":")
        key = key.strip()
        if not colon or key not in KEYS:
            entry.problems.append(f"front matter line {line!r}: the keys are {', '.join(sorted(KEYS))}")
            continue
        entry.meta[key] = value.strip().strip("'\"")
    entry.body = text[end + 4 :].strip("\n").strip()
    entry.date = entry.meta.get("date", "")
    if not DATE.match(entry.date):
        entry.problems.append("`date:` must be YYYY-MM-DD")
    elif name and name.group(1) != entry.date:
        entry.problems.append(f"the file name's date isn't `date:` ({entry.date})")
    if entry.body and not entry.body.startswith("- **"):
        entry.problems.append("the body is one changelog bullet: `- **Title** (...): ...`")
    if entry.history:
        for key in ("pages", "by"):
            if not entry.meta.get(key):
                entry.problems.append(f"`history:` needs `{key}:` too")
        if "|" in entry.history or "|" in entry.meta.get("pages", ""):
            entry.problems.append("`history:` and `pages:` can't hold `|` (they become table cells)")
    if not entry.body and not entry.history:
        entry.problems.append("give a changelog bullet, a `history:` line, or both")
    return entry


def entries() -> list[Entry]:
    if not ENTRIES.is_dir():
        return []
    return [read(path) for path in sorted(ENTRIES.glob("*.md")) if path.name != "README.md"]


def check() -> list[str]:
    """Every problem, as `Entries/<file>: …` lines."""
    return [
        f"Changelog/Entries/{entry.path.name}: {problem}"
        for entry in entries()
        for problem in entry.problems
    ]


def rebase_links(text: str, source: Path, target: Path) -> str:
    """`text`'s relative links, written in `source`'s folder, as `target`'s
    folder would write them."""

    def fix(m: re.Match[str]) -> str:
        link = m.group(2)
        if re.match(r"^[a-z][a-z0-9+.-]*:", link, re.I) or link.startswith("#"):
            return m.group(0)
        file_part, hash_, anchor = link.partition("#")
        absolute = (source.parent / file_part).resolve()
        moved = os.path.relpath(absolute, target.parent.resolve()).replace(os.sep, "/")
        return f"{m.group(1)}{moved}{hash_}{anchor}{m.group(3)}"

    return LINK.sub(fix, text)


def fold_engineering(text: str, folded: list[Entry]) -> str:
    """`text` (Engineering changelog) with each entry's bullet first under
    its day's heading, a heading made where the day has none."""
    lines = text.split("\n")
    by_day: dict[str, list[str]] = {}
    for entry in folded:
        if entry.body:
            by_day.setdefault(entry.date, []).append(rebase_links(entry.body, entry.path, ENGINEERING))
    for day in sorted(by_day, reverse=True):
        bullets = by_day[day]
        heading = next((i for i, line in enumerate(lines) if DAY.match(line) and DAY.match(line).group(1) == day), None)
        if heading is None:
            # Days run newest first: before the first older day, or at the end.
            older = next((i for i, line in enumerate(lines) if DAY.match(line) and DAY.match(line).group(1) < day), None)
            where = older if older is not None else len(lines)
            lines[where:where] = [f"## {day}", "", *bullets, ""]
        else:
            lines[heading + 2 : heading + 2] = bullets
    return "\n".join(lines)


def row(entry: Entry, by: bool) -> str:
    cells = [entry.date, entry.meta.get("pages", ""), entry.history]
    if by:
        cells.append(entry.meta.get("by", ""))
    return "| " + " | ".join(cells) + " |"


def table_start(lines: list[str], header: str) -> int:
    """The line after `header`'s separator row."""
    for i, line in enumerate(lines):
        if line.startswith(header) and i + 1 < len(lines) and lines[i + 1].startswith("|---"):
            return i + 2
    raise SystemExit(f"no table starting {header!r}")


def fold_history(text: str, folded: list[Entry]) -> str:
    lines = text.split("\n")
    start = table_start(lines, "| Date | Pages | Change | By |")
    rows = [row(entry, True) for entry in sorted(folded, key=lambda e: e.date, reverse=True) if entry.history]
    lines[start:start] = rows
    return "\n".join(lines)


def refresh_home(home: str, history: str) -> str:
    """Home's "Recently updated" table as Documentation history's five newest rows."""
    lines = home.split("\n")
    start = table_start(lines, "| Date | Page | Change |")
    end = start
    while end < len(lines) and lines[end].startswith("|"):
        end += 1
    newest = []
    history_lines = history.split("\n")
    for line in history_lines[table_start(history_lines, "| Date | Pages | Change | By |") :]:
        if not line.startswith("|") or len(newest) == 5:
            break
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        newest.append("| " + " | ".join(cells[:3]) + " |")
    lines[start:end] = newest
    return "\n".join(lines)


def show() -> int:
    pending = entries()
    if not pending:
        print("No changelog entries waiting to be folded in.")
        return 0
    for day in sorted({entry.date for entry in pending}, reverse=True):
        print(f"## {day}\n")
        for entry in pending:
            if entry.date == day:
                if entry.body:
                    print(entry.body)
                if entry.history:
                    print(f"  (wiki: {entry.meta.get('pages', '')}: {entry.history})")
        print()
    return 0


def fold() -> int:
    problems = check()
    if problems:
        print("\n".join(problems), file=sys.stderr)
        print("Fix these first.", file=sys.stderr)
        return 1
    pending = entries()
    if not pending:
        print("Nothing to fold.")
        return 0
    ENGINEERING.write_text(fold_engineering(ENGINEERING.read_text(encoding="utf-8"), pending), encoding="utf-8")
    history = fold_history(HISTORY.read_text(encoding="utf-8"), pending)
    HISTORY.write_text(history, encoding="utf-8")
    HOME.write_text(refresh_home(HOME.read_text(encoding="utf-8"), history), encoding="utf-8")
    for entry in pending:
        entry.path.unlink()
    print(f"Folded {len(pending)} entries into the Engineering changelog, Documentation history and Home.")
    return 0


def main(argv: list[str]) -> int:
    command = argv[1] if len(argv) > 1 else "show"
    if command == "check":
        problems = check()
        for problem in problems:
            print(f"error: {problem}")
        return 1 if problems else 0
    if command == "show":
        return show()
    if command == "fold":
        return fold()
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
