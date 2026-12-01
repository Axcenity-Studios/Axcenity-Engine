"""Merges one Unreal ini file's keys into another, in place.

    merge_ini.py <target.ini> <overlay.ini>

A key the overlay sets replaces the target's in the same section (every line
of it, so `+Key`/`-Key` list lines are kept apart from plain keys), and a
section or key the target lacks is added. Comments in the overlay are left
out. Used by setup.sh rt to make the ray traced build's DefaultEngine.ini.
"""
import sys
from pathlib import Path


def sections(lines):
    """[(header or None, [lines])] in file order."""
    out = [(None, [])]
    for line in lines:
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            out.append((stripped, []))
        else:
            out[-1][1].append(line)
    return out


def key_of(line):
    stripped = line.strip()
    if not stripped or stripped.startswith(";") or "=" not in stripped:
        return None
    return stripped.split("=", 1)[0].strip()


def main():
    target, overlay = Path(sys.argv[1]), Path(sys.argv[2])
    base = sections(target.read_text().splitlines())
    extra = sections(overlay.read_text().splitlines())
    for header, lines in extra:
        if header is None:
            continue
        wanted = [line for line in lines if key_of(line)]
        keys = {key_of(line) for line in wanted}
        match = next((body for name, body in base if name == header), None)
        if match is None:
            base.append((header, wanted))
            continue
        kept = [line for line in match if key_of(line) not in keys]
        # New keys go after the section's last setting, before trailing blanks.
        end = len(kept)
        while end > 0 and not kept[end - 1].strip():
            end -= 1
        match[:] = kept[:end] + wanted + kept[end:]
    text = []
    for header, lines in base:
        if header is not None:
            text.append(header)
        text.extend(lines)
    target.write_text("\n".join(text) + "\n")


if __name__ == "__main__":
    main()
