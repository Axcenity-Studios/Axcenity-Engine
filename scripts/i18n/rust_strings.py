"""A small Rust tokenizer: finds calls and the string literals passed to them.

Only what the translation scripts need: comments, char literals and
lifetimes are skipped, string literals are decoded the way rustc does
(escapes, `\\` line continuations, raw strings).
"""

from __future__ import annotations

import re
from dataclasses import dataclass

IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


@dataclass
class Literal:
    start: int  # offset of the opening quote (or `r`)
    end: int  # offset just past the closing quote
    value: str  # the string as the program sees it
    line: int


def decode(body: str) -> str:
    """Decodes the inside of a normal (not raw) Rust string literal."""
    out = []
    i = 0
    while i < len(body):
        c = body[i]
        if c != "\\":
            out.append(c)
            i += 1
            continue
        n = body[i + 1]
        if n == "\n" or n == "\r":
            # A line continuation skips the newline and the whitespace after it.
            i += 2
            while i < len(body) and body[i] in " \t\n\r":
                i += 1
            continue
        simple = {"n": "\n", "t": "\t", "r": "\r", "0": "\0", "\\": "\\", '"': '"', "'": "'"}
        if n in simple:
            out.append(simple[n])
            i += 2
        elif n == "x":
            out.append(chr(int(body[i + 2 : i + 4], 16)))
            i += 4
        elif n == "u":
            close = body.index("}", i)
            out.append(chr(int(body[i + 3 : close], 16)))
            i = close + 1
        else:
            raise ValueError(f"unknown escape \\{n}")
    return "".join(out)


def tokens(src: str):
    """Yields (kind, start, end, value) for identifiers, strings and single
    punctuation characters, skipping whitespace, comments and char literals."""
    i = 0
    n = len(src)
    while i < n:
        c = src[i]
        if c in " \t\r\n":
            i += 1
        elif src.startswith("//", i):
            i = src.find("\n", i)
            if i < 0:
                return
        elif src.startswith("/*", i):
            depth = 1
            i += 2
            while depth and i < n:
                if src.startswith("/*", i):
                    depth += 1
                    i += 2
                elif src.startswith("*/", i):
                    depth -= 1
                    i += 2
                else:
                    i += 1
        elif c == '"' or (c in "rb" and re.match(r'(b?r#*"|b")', src[i:])):
            m = re.match(r'(b?)(r?)(#*)"', src[i:])
            prefix_len = len(m.group(0))
            raw = bool(m.group(2))
            hashes = m.group(3)
            j = i + prefix_len
            if raw:
                close = src.index('"' + hashes, j)
                value = src[j:close]
                end = close + 1 + len(hashes)
            else:
                k = j
                while src[k] != '"':
                    k += 2 if src[k] == "\\" else 1
                value = decode(src[j:k])
                end = k + 1
            kind = "bytes" if m.group(1) else "str"
            yield (kind, i, end, value)
            i = end
        elif c == "'":
            # A char literal ('a', '\n', '\u{1F600}') or a lifetime ('a).
            m = re.match(r"'(\\(u\{[0-9a-fA-F]+\}|x[0-9a-fA-F]{2}|.)|[^\\'])'", src[i:], re.S)
            if m:
                i += len(m.group(0))
            else:
                i += 1
                m = IDENT.match(src, i)
                if m:
                    i = m.end()
        elif IDENT.match(src, i):
            m = IDENT.match(src, i)
            yield ("ident", i, m.end(), m.group(0))
            i = m.end()
        elif c.isdigit():
            m = re.match(r"[0-9][0-9A-Za-z_.]*", src[i:])
            i += len(m.group(0))
        else:
            yield ("punct", i, i + 1, c)
            i += 1


def line_of(src: str, offset: int) -> int:
    return src.count("\n", 0, offset) + 1


def calls(src: str, names: set[str]):
    """Yields (name, [Literal...]) for each call `name(` or `name!(` whose
    name is in `names`, with the string literals that are whole top-level
    arguments of that call (not inside a nested call, macro or closure
    body). The call's own string arguments only, so `format!(..)` passed
    to it is not taken."""
    toks = list(tokens(src))
    for idx, (kind, start, end, value) in enumerate(toks):
        if kind != "ident" or value not in names:
            continue
        j = idx + 1
        if j < len(toks) and toks[j][3] == "!":
            j += 1
        if j >= len(toks) or toks[j][3] != "(":
            continue
        # Not a definition (`fn name(`).
        if idx > 0 and toks[idx - 1][3] == "fn":
            continue
        depth = 0
        arg_tokens: list[list] = [[]]
        k = j
        while k < len(toks):
            t = toks[k]
            if t[3] in "([{" and t[0] == "punct":
                depth += 1
                if depth > 1:
                    arg_tokens[-1].append(t)
            elif t[3] in ")]}" and t[0] == "punct":
                depth -= 1
                if depth == 0:
                    break
                arg_tokens[-1].append(t)
            elif t[3] == "," and t[0] == "punct" and depth == 1:
                arg_tokens.append([])
            else:
                arg_tokens[-1].append(t)
            k += 1
        found = []
        for arg in arg_tokens:
            # `&"text"` or `"text"` alone.
            body = [t for t in arg if not (t[0] == "punct" and t[3] == "&")]
            if len(body) == 1 and body[0][0] == "str":
                t = body[0]
                found.append(Literal(t[1], t[2], t[3], line_of(src, t[1])))
        yield value, found, (start, toks[k][2] if k < len(toks) else len(src))
