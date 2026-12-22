#!/usr/bin/env python3
"""Cut-down copies of a WGSL shader, for finding which part a GPU's driver
fails on: each named function's body becomes a zero return (`return T();`,
WGSL's zero value of any type), so everything it calls drops out.

    stub.py in.wgsl out.wgsl function [function ...]

Used by scripts/android/probe-scene-shader.sh.
"""
import re
import sys


def matching(text, start, opening, closing):
    """The index of the bracket that closes the one at `start`."""
    depth = 0
    for index in range(start, len(text)):
        if text[index] == opening:
            depth += 1
        elif text[index] == closing:
            depth -= 1
            if depth == 0:
                return index
    sys.exit("unbalanced brackets")


def stub(source, name):
    found = re.search(r"(?m)^fn " + re.escape(name) + r"\(", source)
    if not found:
        sys.exit(f"stub.py: no function {name}")
    parameters_end = matching(source, found.end() - 1, "(", ")")
    body = source.index("{", parameters_end)
    header = source[parameters_end + 1 : body]
    returned = None
    if "->" in header:
        # Without the return value's attributes (`@location(0)`, `@builtin(...)`).
        returned = re.sub(r"@\w+(\([^)]*\))?\s*", "", header.split("->", 1)[1]).strip()
    end = matching(source, body, "{", "}")
    replacement = f"{{\n    return {returned}();\n}}" if returned else "{\n}"
    return source[:body] + replacement + source[end + 1 :]


def main():
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    source = open(sys.argv[1], encoding="utf-8").read()
    for name in sys.argv[3:]:
        source = stub(source, name)
    open(sys.argv[2], "w", encoding="utf-8").write(source)


if __name__ == "__main__":
    main()
