#!/usr/bin/env python3
"""The interface strings and their translations (docs/editor/translations.md).

    python scripts/i18n/strings.py check            # every tr() string translated?
    python scripts/i18n/strings.py missing [CODE]   # what each catalog lacks, as JSON
    python scripts/i18n/strings.py add FILE.json    # keep {code: {english: text}} as a change file
    python scripts/i18n/strings.py fold             # fold the change files into the catalogs
    python scripts/i18n/strings.py prune            # drop entries no code uses
    python scripts/i18n/strings.py wrap [--also=f,g] FILE...  # wrap UI literals in tr()

`check` scans the engine's Rust code for literal arguments of `tr`,
`tr_args` and `tr_key` (from the `locale` crate) and fails if a catalog in
assets/locales/ lacks one, has an empty one, or keeps entries nothing uses.

A pull request never edits the catalogs: `add` keeps its translations as
one file in assets/locales/changes/ (named after FILE), which the editor
reads as part of every catalog (crates/locale/build.rs), so two pull
requests never change the same lines. `fold` moves the change files into
the catalogs and deletes them; it runs in a pull request of its own, never
in a feature pull request.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rust_strings import calls, tokens  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
LOCALES = ROOT / "assets" / "locales"
CHANGES = LOCALES / "changes"
CRATES = ROOT / "crates"
TR_CALLS = {"tr", "tr_args", "tr_key", "tr_ctx"}


def source_files():
    for path in sorted(CRATES.rglob("*.rs")):
        if "target" in path.parts:
            continue
        yield path


def without_tests(src: str) -> str:
    """The file up to its test module, as tests' strings aren't shown."""
    # Only an inline `mod tests {`: a `mod tests;` line only names a file.
    match = re.search(r"#\[cfg\(test\)\]\s*mod tests\s*\{", src)
    return src if match is None else src[: match.start()]


def is_test_file(path: Path) -> bool:
    name = path.name
    return name == "tests.rs" or name.endswith("_tests.rs") or "tests" in path.parts


def used_strings() -> dict[str, str]:
    """Every string given to tr/tr_args/tr_key, with where it first is."""
    found: dict[str, str] = {}
    for path in source_files():
        if is_test_file(path):
            continue
        src = path.read_text(encoding="utf-8")
        if "tr" not in src:
            continue
        src = without_tests(src)
        for name, literals, _span in calls(src, TR_CALLS):
            if name == "tr_ctx":
                # `tr_ctx("theme", "Light")` is kept as `[theme] Light`.
                if len(literals) < 2:
                    continue
                key = f"[{literals[0].value}] {literals[1].value}"
                literals = [literals[1]]
            else:
                key = literals[0].value if literals else None
            for literal in literals[:1]:
                where = f"{path.relative_to(ROOT)}:{literal.line}"
                found.setdefault(key, where)
    return found


def base_catalogs() -> dict[str, dict[str, str]]:
    """The catalogs as their files hold them, without the change files."""
    return {
        path.stem: json.loads(path.read_text(encoding="utf-8"))
        for path in sorted(LOCALES.glob("*.json"))
    }


def change_files() -> list[Path]:
    return sorted(CHANGES.glob("*.json")) if CHANGES.is_dir() else []


def read_change(path: Path) -> dict[str, dict[str, str]]:
    return json.loads(path.read_text(encoding="utf-8"))


def catalogs() -> dict[str, dict[str, str]]:
    """Each catalog as the editor reads it: its file with every change file
    laid over it, in name order (`crates/locale/src/lib.rs` `entries`)."""
    merged = base_catalogs()
    for path in change_files():
        for code, entries in read_change(path).items():
            if code in merged:
                merged[code].update(entries)
    return merged


def write_json(path: Path, value: dict) -> None:
    text = json.dumps(value, ensure_ascii=False, indent=2)
    path.write_text(text + "\n", encoding="utf-8")


def write_catalog(code: str, entries: dict[str, str]) -> None:
    write_json(LOCALES / f"{code}.json", dict(sorted(entries.items())))


def change_problems() -> list[str]:
    """A change file that doesn't read, names a language with no catalog,
    or leaves a language out of what it translates."""
    codes = set(base_catalogs())
    problems = []
    for path in change_files():
        name = path.relative_to(ROOT).as_posix()
        try:
            change = read_change(path)
        except json.JSONDecodeError as error:
            problems.append(f"{name}: doesn't read: {error}")
            continue
        for code in sorted(set(change) - codes):
            problems.append(f"{name}: no catalog {code}.json")
        keys = set().union(*(entries.keys() for entries in change.values())) if change else set()
        for code in sorted(codes):
            lacking = sorted(keys - set(change.get(code, {})))
            if lacking:
                problems.append(f"{name}: {code} lacks {lacking}")
    return problems


def check() -> int:
    used = used_strings()
    problems = 0
    for line in change_problems():
        print(line)
        problems += 1
    merged = catalogs()
    for code, entries in merged.items():
        missing = [s for s in used if not entries.get(s, "").strip()]
        unused = [s for s in entries if s not in used]
        for s in missing:
            print(f"{code}: no translation for {s!r} ({used[s]})")
        for s in unused:
            print(f"{code}: {s!r} is no longer used (run `prune`)")
        problems += len(missing) + len(unused)
    print(f"{len(used)} strings, {len(merged)} catalogs, {len(change_files())} change files, {problems} problems")
    return 1 if problems else 0


def missing(code: str | None) -> int:
    used = used_strings()
    out = {}
    for lang, entries in catalogs().items():
        if code and lang != code:
            continue
        out[lang] = {s: "" for s in used if not entries.get(s, "").strip()}
    print(json.dumps(out, ensure_ascii=False, indent=2))
    return 0


def add(path: str) -> int:
    """Keeps `path` ({code: {english: text}}) as assets/locales/changes/<its
    name>, sorted and with empty texts left out."""
    new = json.loads(Path(path).read_text(encoding="utf-8"))
    codes = set(base_catalogs())
    for code in new:
        if code not in codes:
            print(f"no catalog {code}.json", file=sys.stderr)
            return 1
    CHANGES.mkdir(exist_ok=True)
    target = CHANGES / (re.sub(r"[^a-z0-9]+", "-", Path(path).stem.lower()).strip("-") + ".json")
    if target.exists() and target.resolve() != Path(path).resolve():
        # Another add under the same name: the two lay over each other.
        old = read_change(target)
        for code, entries in new.items():
            old.setdefault(code, {}).update(entries)
        new = old
    kept = {
        code: dict(sorted((k, v) for k, v in entries.items() if v.strip()))
        for code, entries in sorted(new.items())
    }
    write_json(target, kept)
    print(f"kept as {target.relative_to(ROOT).as_posix()}")
    return 0


def fold() -> int:
    """Moves every change file into the catalogs and deletes it."""
    problems = change_problems()
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    files = change_files()
    for code, entries in catalogs().items():
        write_catalog(code, entries)
    for path in files:
        path.unlink()
    print(f"folded {len(files)} change files into the catalogs")
    return 0


def prune() -> int:
    used = used_strings()
    for code, entries in base_catalogs().items():
        write_catalog(code, {k: v for k, v in entries.items() if k in used})
    for path in change_files():
        change = {
            code: {k: v for k, v in entries.items() if k in used}
            for code, entries in read_change(path).items()
        }
        if any(change.values()):
            write_json(path, change)
        else:
            path.unlink()
    return 0


# Calls whose string-literal arguments are interface text, for `wrap`.
# Methods need a `.` before them (`ui.button("…")`); constructors need their
# type (`egui::Button::new("…")`); functions are the editor kit's helpers.
METHODS = {
    "button", "label", "heading", "checkbox", "selectable_label", "selectable_value",
    "radio_value", "radio", "small", "weak", "strong", "menu_button", "on_hover_text",
    "on_disabled_hover_text", "on_hover_text_at_pointer", "hint_text", "text",
    "selected_text", "tip", "small_button", "colored_label", "toggle_value",
}
CONSTRUCTORS = {
    "Button", "RichText", "Label", "Window", "CollapsingHeader", "Checkbox",
    "SelectableLabel", "RibbonButton", "PinnedButton",
}
FUNCTIONS = {
    "item", "plain", "menu_item", "menu_entry", "menu_item_tinted", "section_label",
    "icon_button", "reset_button", "tool_window", "section", "empty_state", "chip",
    "micro", "with_icon", "menu_button",
}


def wrap_file(path: Path, also: set[str] = frozenset()) -> int:
    """Wraps the interface literals in `path` in `tr(…)`. `also` names more
    functions (the file's own helpers, such as a settings `row`) whose
    literal arguments are interface text."""
    src = path.read_text(encoding="utf-8")
    body = without_tests(src)
    toks = list(tokens(body))
    by_start = {t[1]: i for i, t in enumerate(toks)}
    functions = FUNCTIONS | set(also)
    names = METHODS | functions | {"new", "from_label"}
    edits = []
    for name, literals, span in calls(body, names):
        i = by_start[span[0]]
        prev = toks[i - 1][3] if i > 0 else ""
        if name in functions and prev != ".":
            if prev == "fn":
                continue
        elif name in METHODS:
            if prev != ".":
                continue
        elif name in ("new", "from_label"):
            if prev != ":" or i < 3 or toks[i - 3][3] not in CONSTRUCTORS | {"ComboBox"}:
                continue
        else:
            continue
        for literal in literals:
            value = literal.value
            if not any(c.isalpha() for c in value):
                continue
            # Already wrapped.
            before = body[: literal.start].rstrip()
            if before.endswith("tr(") or before.endswith("tr_key("):
                continue
            edits.append((literal.start, literal.end))
    if not edits:
        return 0
    edits = sorted(set(edits), reverse=True)
    out = src
    for start, end in edits:
        out = out[:start] + "tr(" + out[start:end] + ")" + out[end:]
    if "use axcenity_locale::tr;" not in out and "axcenity_locale::{" not in out:
        out = add_import(out)
    path.write_text(out, encoding="utf-8")
    return len(edits)


def add_import(src: str) -> str:
    lines = src.split("\n")
    for i, line in enumerate(lines):
        if line.startswith("use ") or line.startswith("pub use "):
            lines.insert(i, "use axcenity_locale::tr;")
            return "\n".join(lines)
    # No `use` yet: after the module's doc comment.
    i = 0
    while i < len(lines) and (lines[i].startswith("//!") or not lines[i].strip()):
        i += 1
    lines.insert(i, "use axcenity_locale::tr;\n")
    return "\n".join(lines)


def main(argv: list[str]) -> int:
    if not argv:
        print(__doc__)
        return 2
    command, rest = argv[0], argv[1:]
    if command == "check":
        return check()
    if command == "missing":
        return missing(rest[0] if rest else None)
    if command == "add":
        return add(rest[0])
    if command == "fold":
        return fold()
    if command == "prune":
        return prune()
    if command == "wrap":
        also: set[str] = set()
        if rest and rest[0].startswith("--also="):
            also = set(rest[0].split("=", 1)[1].split(","))
            rest = rest[1:]
        total = 0
        for name in rest:
            count = wrap_file(Path(name), also)
            if count:
                print(f"{name}: {count}")
            total += count
        print(f"{total} strings wrapped")
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
