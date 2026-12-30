#!/usr/bin/env python3
"""Trims the built-in leaf pictures' cards to their leaves.

    python3 assets/trees/textures/card_outlines.py

Reads each spray picture's alpha here and writes
crates/procedural/src/tree/outlines.rs: for each of its eight cells
(`textures::spray_cells`), the four corners of a card that holds every leaf
in that cell, smaller than the cell. A ray through a tree's crown, and every
pixel the depth prepass and the shadow maps draw of it, then tests far fewer
clear texels (`docs/editor/building.md`, Tree Studio). Run it again after
bake.py makes a picture again.

Each card is the leaves' outline (their convex hull, every opaque texel
grown by PAD texels for filtering) cut to four corners: the corner whose
removal adds least area goes first, its two edges carried on to meet, and
never past the cell. Where that can't reach four corners the cell's box
round the leaves is the card. Corners are written as (along, across): along
0 at the stem's end (the cell's bottom) to 1, across -0.5 (the cell's left)
to 0.5, clockwise in (along, across), which is the order leaves.rs gives a
whole cell's card.
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[2] / "crates" / "procedural" / "src" / "tree" / "outlines.rs"
PICTURES = [
    "leaves_broad_sprays.png",
    "leaves_broad_sprays_paint.png",
    "leaves_oak_shoots.png",
    "leaves_oak_shoots_paint.png",
    "leaves_birch_shoots.png",
    "leaves_birch_shoots_paint.png",
    "leaves_maple_sprays.png",
    "leaves_maple_sprays_paint.png",
    "leaves_shrub_shoots.png",
    "leaves_shrub_shoots_paint.png",
    "leaves_small_sprays.png",
    "leaves_small_sprays_paint.png",
    "leaves_willow_sprays.png",
    "leaves_willow_sprays_paint.png",
    "leaves_autumn_sprays.png",
    "needles_pine.png",
    "needles_pine_paint.png",
    "needles_pine_long.png",
    "needles_pine_long_paint.png",
    "needles_spruce.png",
    "needles_spruce_paint.png",
]
COLUMNS, ROWS = 4, 2
# The cutoff the tree's material uses (mod.rs, AlphaMode::Mask).
CUTOFF = 0.5
# Texels each opaque texel is grown by, so filtering at its edge (and the
# first few mips) stays inside the card.
PAD = 4


def hull(points):
    """The convex hull, counter-clockwise in (x, y) as given."""
    pts = sorted(set(points))
    if len(pts) < 3:
        return pts

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    lower, upper = [], []
    for p in pts:
        while len(lower) >= 2 and cross(lower[-2], lower[-1], p) <= 0:
            lower.pop()
        lower.append(p)
    for p in reversed(pts):
        while len(upper) >= 2 and cross(upper[-2], upper[-1], p) <= 0:
            upper.pop()
        upper.append(p)
    return lower[:-1] + upper[:-1]


def signed_area(poly):
    total = 0.0
    for i in range(len(poly)):
        x0, y0 = poly[i]
        x1, y1 = poly[(i + 1) % len(poly)]
        total += x0 * y1 - x1 * y0
    return total / 2


def meet(a, b, c, d):
    """Where the line through a and b meets the line through c and d."""
    den = (a[0] - b[0]) * (c[1] - d[1]) - (a[1] - b[1]) * (c[0] - d[0])
    if abs(den) < 1e-12:
        return None
    p = a[0] * b[1] - a[1] * b[0]
    q = c[0] * d[1] - c[1] * d[0]
    return ((p * (c[0] - d[0]) - (a[0] - b[0]) * q) / den, (p * (c[1] - d[1]) - (a[1] - b[1]) * q) / den)


def reduce(poly, corners, box):
    """`poly` (convex, counter-clockwise) cut to `corners` corners, staying
    inside `box` (x0, y0, x1, y1), or None where it can't."""
    poly = list(poly)
    while len(poly) > corners:
        best = None
        n = len(poly)
        for i in range(n):
            # Drop the edge b-c: carry a-b and d-c on to meet.
            a, b, c, d = poly[i - 2], poly[i - 1], poly[i], poly[(i + 1) % n]
            x = meet(a, b, c, d)
            if x is None:
                continue
            # The meeting point must be outside the edge (a cap, not a cut).
            if (c[0] - b[0]) * (x[1] - b[1]) - (c[1] - b[1]) * (x[0] - b[0]) > 0:
                continue
            if not (box[0] - 1e-6 <= x[0] <= box[2] + 1e-6 and box[1] - 1e-6 <= x[1] <= box[3] + 1e-6):
                continue
            added = abs(signed_area([b, x, c]))
            if best is None or added < best[0]:
                best = (added, i, x)
        if best is None:
            return None
        _, i, x = best
        n = len(poly)
        poly[(i - 1) % n] = x
        del poly[i]
    return poly


def grown(mask, pad):
    out = mask.copy()
    h, w = mask.shape
    for dy in range(-pad, pad + 1):
        for dx in range(-pad, pad + 1):
            shifted = np.zeros_like(mask)
            ys = slice(max(dy, 0), h + min(dy, 0))
            yd = slice(max(-dy, 0), h + min(-dy, 0))
            xs = slice(max(dx, 0), w + min(dx, 0))
            xd = slice(max(-dx, 0), w + min(-dx, 0))
            shifted[yd, xd] = mask[ys, xs]
            out |= shifted
    return out


def card(cell):
    """The four corners of the card round `cell`'s opaque texels, in texels
    (x right, y down), and its share of the cell's area."""
    h, w = cell.shape
    mask = grown(cell, PAD)
    ys, xs = np.nonzero(mask)
    if len(xs) == 0:
        return [(0, h), (w, h), (w, 0), (0, 0)], 1.0
    points = list(zip(xs.tolist(), ys.tolist())) + list(zip((xs + 1).tolist(), ys.tolist()))
    points += list(zip(xs.tolist(), (ys + 1).tolist())) + list(zip((xs + 1).tolist(), (ys + 1).tolist()))
    outline = hull(points)
    box = (min(p[0] for p in outline), min(p[1] for p in outline), max(p[0] for p in outline), max(p[1] for p in outline))
    square = [(box[0], box[1]), (box[2], box[1]), (box[2], box[3]), (box[0], box[3])]
    cut = reduce(outline, 4, (0, 0, w, h))
    if cut is None or abs(signed_area(cut)) >= abs(signed_area(square)):
        cut = square
    return cut, abs(signed_area(cut)) / (w * h)


def along_across(corners, w, h):
    """Texel corners as (along, across), clockwise in those."""
    points = [(1.0 - y / h, x / w - 0.5) for x, y in corners]
    points = [(min(max(t, 0.0), 1.0), min(max(s, -0.5), 0.5)) for t, s in points]
    if signed_area(points) > 0:
        points.reverse()
    # Start at the corner nearest the stem's end, for a steady order.
    first = min(range(4), key=lambda i: (round(points[i][0], 4), -points[i][1]))
    return points[first:] + points[:first]


def main():
    lines = [
        "// Written by assets/trees/textures/card_outlines.py from each picture's",
        "// alpha: don't edit by hand, run that again after a picture changes.",
        "",
        "/// One built-in leaf picture's cards trimmed to its leaves: for each of",
        "/// its cells (`textures::spray_cells`, in order), four corners as",
        "/// (along, across) shares of the cell, along 0 at the stem's end to 1 and",
        "/// across -0.5 (its left) to 0.5, clockwise in those as a whole cell's",
        "/// card is (`leaves::leaf`).",
        "pub(super) struct Outlines {",
        "    pub picture: &'static str,",
        "    pub cells: [[[f32; 2]; 4]; 8],",
        "}",
        "",
        "#[rustfmt::skip]",
        "// Measured shares, not constants: one can land near 1/π.",
        "#[allow(clippy::approx_constant)]",
        "pub(super) const OUTLINES: &[Outlines] = &[",
    ]
    for name in PICTURES:
        path = HERE / name
        alpha = np.asarray(Image.open(path).convert("RGBA"))[:, :, 3] >= CUTOFF * 255
        height, width = alpha.shape
        cell_w, cell_h = width // COLUMNS, height // ROWS
        lines.append("    Outlines {")
        lines.append(f'        picture: "{name}",')
        lines.append("        cells: [")
        shares = []
        for row in range(ROWS):
            for column in range(COLUMNS):
                cell = alpha[row * cell_h:(row + 1) * cell_h, column * cell_w:(column + 1) * cell_w]
                corners, share = card(cell)
                shares.append(share)
                points = along_across(corners, cell_w, cell_h)
                text = ", ".join(f"[{t:.4f}, {s:.4f}]" for t, s in points)
                lines.append(f"            [{text}],")
        lines.append("        ],")
        lines.append("    },")
        print(f"{name}: cards {' '.join(f'{s:.2f}' for s in shares)} of their cells", file=sys.stderr)
    lines.append("];")
    OUT.write_text("\n".join(lines) + "\n")
    print("wrote", OUT, file=sys.stderr)


if __name__ == "__main__":
    main()
