"""Closes the small holes left in a garment's mesh where its pieces weren't
joined.

2026-12-30: a pale diamond showed on the fisherman sweater's chest on every
body, at the breastbone, standing and moving. It was the skin through a
hole: the sweater's left and right halves meet down its middle, and four
corners there were never joined, so the sweater has a slit 34 mm long and
under a millimetre wide at rest that the chest opens into a diamond. The
polo has one at the top of its placket under the collar (13 mm, nearly
shut in every pose; the sliver of skin between its buttons is the
placket's open edge, part of the neck opening, and stays), and the
overalls one on the bib
(13 mm by 9 mm) the skin showed through standing, and one at each hip. A
hole is an open edge that runs round in a short closed loop away from the
garment's openings (its neck, cuffs, hem, waist).

Each garment in `GARMENTS` gets triangles across each such loop of at most
`LONGEST` corners whose middle lies within `NEAR` of a place listed for it:
a fan from the loop's corners in the order its own triangles run (the
other way round, so the new ones face out as theirs do). Only the list of
triangles changes: no corner moves, so the shapes, weights and texture
stay as they are. A loop elsewhere is left alone, so a garment's openings
by design (a keyhole neck, a button's hole) stay open.

A slit cut into an opening can be sewn shut too (`SEAMS`): from the
corner of the opening nearest the slit's bottom, the opening's corners up
each side to a height are joined across in a strip, wound as the cloth
beside them is. The polo's placket was cut 9.5 mm wide from its collar
8 cm down, and the skin showed between its buttons in every pose; it is
sewn up to just under its top button, which stays undone.

    python -I garment_holes.py           (plain Python and NumPy)
    python -I garment_holes.py --check   (fails if a listed hole is open)
    python -I garment_holes.py --survey  (lists every garment's small loops)

Run it after `take_library.py`; a second run changes nothing, as the holes
are closed.
"""

import argparse
import os
import sys
from collections import defaultdict

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import read  # noqa: E402

#: Slits in a garment's openings sewn shut: by garment folder, the place
#: of the slit's bottom (metres, at rest) and how high (metres) to sew.
SEAMS = {
    # The polo's placket was cut open 9.5 mm wide from its collar 8 cm
    # down, and the skin showed between its buttons: shut up to just under
    # the top button (1.416 m), which stays undone.
    "polo-t-shirt": (((-0.005, 1.352, 0.13), 1.408),),
}
#: The most corners round a hole that is closed.
LONGEST = 8
#: How far a hole's middle may lie from the place listed for it (metres).
NEAR = 0.01
#: The holes to close, by garment folder: the middle of each (metres, at
#: rest), or `None` for every loop of at most `LONGEST` corners.
GARMENTS = {
    # Down the middle of the chest, at the breastbone.
    "sweater_fisherman": ((0.0, 1.348, 0.125),),
    # Down the placket under the collar, between the buttons.
    "polo-t-shirt": ((0.011, 1.415, 0.105),),
    # On the bib, beside the pocket, where the skin showed standing, and
    # one at each hip, 10 mm long. The eight round the straps' buckles (3
    # to 6 mm) stay: closed, the sports bra came through them.
    "male-worksuit01-overalls": ((0.075, 1.241, 0.155), (-0.157, 1.008, 0.039), (0.143, 1.051, 0.071)),
}


def welded(points):
    """Each corner's place: corners at the same point share one."""
    _, place = np.unique(points, axis=0, return_inverse=True)
    return place.ravel()


def loops(place, triangles):
    """The garment's open edges as closed loops: each a list of (from, to)
    places, in the order its own triangles run them."""
    count = defaultdict(int)
    run = {}
    for a, b, c in place[triangles]:
        for u, v in ((a, b), (b, c), (c, a)):
            count[(min(u, v), max(u, v))] += 1
            run[(min(u, v), max(u, v))] = (u, v)
    beside = defaultdict(list)
    for key, n in count.items():
        if n == 1:
            beside[key[0]].append(key[1])
            beside[key[1]].append(key[0])
    found, seen = [], set()
    for start in beside:
        if start in seen or len(beside[start]) != 2:
            continue
        # Walk round by neighbours (a garment's triangles don't all run
        # the same way round, so the edges' own runs can't be followed).
        loop, before, at = [start], None, start
        seen.add(start)
        while True:
            ahead = [p for p in beside[at] if p != before]
            if len(beside[at]) != 2 or not ahead:
                loop = None
                break
            before, at = at, ahead[0]
            if at == start:
                break
            if at in seen:
                loop = None
                break
            seen.add(at)
            loop.append(at)
        if not loop:
            continue
        # Run it as most of the triangles beside it do.
        steps = list(zip(loop, loop[1:] + loop[:1]))
        agree = sum(run[(min(u, v), max(u, v))] == (u, v) for u, v in steps)
        found.append(loop if 2 * agree >= len(steps) else loop[::-1])
    return found


def corner_of(place, triangles):
    """One corner (vertex index) standing for each place on the edge."""
    first = {}
    for k in triangles.ravel():
        first.setdefault(place[k], int(k))
    return first


def holes(points, place, triangles, wanted):
    """The loops to close: those of at most `LONGEST` corners whose middle
    is within `NEAR` of a listed place."""
    where = np.zeros((place.max() + 1, 3))
    where[place] = points
    chosen = []
    for loop in loops(place, triangles):
        if len(loop) > LONGEST:
            continue
        middle = where[loop].mean(axis=0)
        if wanted is None or any(np.linalg.norm(middle - np.asarray(w)) < NEAR for w in wanted):
            chosen.append(loop)
    return chosen, where


def fill(loop, corner):
    """Triangles across a loop, run the other way from the garment's own
    (`loop` runs as the triangles beside it do)."""
    ring = [corner[p] for p in reversed(loop)]
    return [(ring[0], ring[i], ring[i + 1]) for i in range(1, len(ring) - 1)]


def sewn(loop, where, bottom, top):
    """Triangles sewing the two edges of a slit in an opening shut, from
    its bottom up to `top` (metres, at rest): `loop` is the opening (run
    as its triangles do), `bottom` the place nearest its slit's bottom."""
    at = int(np.argmin(np.linalg.norm(where[loop] - np.asarray(bottom), axis=1)))
    n = len(loop)
    base = loop[at]
    behind, ahead = [], []
    for step in range(1, n // 2):
        p = loop[(at - step) % n]
        if where[p][1] > top:
            break
        behind.append(p)
    for step in range(1, n // 2):
        p = loop[(at + step) % n]
        if where[p][1] > top:
            break
        ahead.append(p)
    rows = min(len(behind), len(ahead))
    if rows == 0:
        return []
    made = [(base, behind[0], ahead[0])]
    for i in range(rows - 1):
        made.append((behind[i], behind[i + 1], ahead[i + 1]))
        made.append((behind[i], ahead[i + 1], ahead[i]))
    return made


def close(path, wanted, check=False):
    model = Glb(path)
    mesh = model.json["meshes"][0]
    primitive = mesh["primitives"][0]
    points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    place = welded(points)
    found, where = holes(points, place, triangles, wanted)
    seams = []
    for bottom, top in SEAMS.get(os.path.basename(os.path.dirname(path)), ()):
        for loop in loops(place, triangles):
            if np.linalg.norm(where[loop] - np.asarray(bottom), axis=1).min() < NEAR:
                seams.append(sewn(loop, where, bottom, top))
    seams = [s for s in seams if s]
    if not found and not seams:
        return 0
    if check:
        raise SystemExit(f"{path}: {len(found) + len(seams)} hole(s) or slit(s) open; run garment_holes.py")
    corner = corner_of(place, triangles)
    added = [t for loop in found for t in fill(loop, corner)]
    added += [tuple(corner[p] for p in t) for seam in seams for t in seam]
    made = np.vstack([triangles, np.array(added, dtype=np.int64)])
    kind, code = (np.uint16, 5123) if made.max() < 65536 else (np.uint32, 5125)
    data = made.astype(kind).tobytes()
    start = len(model.bin) + (-len(model.bin) % 4)
    model.bin = model.bin + b"\0" * (start - len(model.bin)) + data
    model.json["bufferViews"].append({"buffer": 0, "byteOffset": start, "byteLength": len(data),
                                      "target": 34963})
    model.json["accessors"].append({"bufferView": len(model.json["bufferViews"]) - 1, "componentType": code,
                                    "count": int(made.size), "type": "SCALAR"})
    primitive["indices"] = len(model.json["accessors"]) - 1
    model.write(path)
    return len(found) + len(seams)


def survey(folder):
    for name in sorted(os.listdir(folder)):
        if not os.path.isdir(os.path.join(folder, name)):
            continue
        for f in sorted(os.listdir(os.path.join(folder, name))):
            if not f.endswith(".glb"):
                continue
            model = Glb(os.path.join(folder, name, f))
            for mesh in model.json["meshes"]:
                primitive = mesh["primitives"][0]
                points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
                triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
                place = welded(points)
                where = np.zeros((place.max() + 1, 3))
                where[place] = points
                for loop in loops(place, triangles):
                    if len(loop) <= LONGEST:
                        q = where[loop]
                        span = np.round((q.max(axis=0) - q.min(axis=0)) * 1000, 1)
                        print(f"{name}: {len(loop)} corners at {np.round(q.mean(axis=0), 3)}, {span} mm across")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--survey", action="store_true")
    args = parser.parse_args()
    wardrobe = os.path.join(args.folder, "wardrobe")
    if args.survey:
        survey(wardrobe)
        return
    for name, wanted in GARMENTS.items():
        folder = os.path.join(wardrobe, name)
        path = next(os.path.join(folder, f) for f in sorted(os.listdir(folder)) if f.endswith(".glb"))
        print("garment_holes:", name, close(path, wanted, args.check), "closed")


if __name__ == "__main__":
    main()
