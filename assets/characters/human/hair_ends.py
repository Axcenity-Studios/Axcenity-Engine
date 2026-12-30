"""Hair ends rest on a heavier body's shoulders (2026-12-30).

On a heavier body (more muscle and fat) the neck and the tops of the
shoulders come out and up by up to 6 cm. `hair_clear.py` gives the hair
corners near that skin its move, so the ends of a bob that lie close to
the neck went out with it while the strands beside them, a little further
off, stayed: the ends kinked outward and bunched into a ruffle where the
hair meets the shoulders (the avatar maker on axcenity.com, the blunt and
inverted bobs on the heavy body).

For each of the body's build shapes (`BUILD`: muscle and fat, both
frames) the hair's move below the jaw is spread smoothly over the hair
round each corner (a Gaussian `SPREAD` wide, over the rest hair), wholly
below `BELOW_FROM` and less and less up to `BELOW_TO`, so the head's fit is
kept and the ends move as one sheet. Spread, a few ends would sink into
the shoulders the shapes bring up: on the body that shape makes (the rest
body plus the shape), every corner nearer the skin than `hair_clear.CLEAR`
goes out to it along the skin's normal, and the corners round it go out
with it, less and less to `LIFT_REACH`, so the hair lifts as one and comes
to rest on the shoulders rather than creasing over them.

    python -I hair_ends.py [--folder hair] [--only bob_blunt]...

then `hair_strands.py --only <key>` (the strands follow the cards) and
`shipped_versions.py`. Writes the shapes in 16 bits (`pack_shapes.py`) and
marks each file (`extras.axcenity_hair_ends`), so a second run changes
nothing. Plain Python (NumPy).

Made by the Axcenity Engine contributors, and given away the same way
(CC0 1.0).
"""

import argparse
import os
import re
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from hair_clear import CLEAR, NEAREST, body_head, closest  # noqa: E402
from pack_shapes import EXTENSION, small_shape  # noqa: E402
from refine import Writer, read  # noqa: E402

FOLDER = "hair"
MARK, VERSION = "axcenity_hair_ends", 1
#: The cuts whose ends reach the shoulders' line (the bobs).
CUTS = ("bob01", "bob02", "bob_blunt", "bob_blunt_bangs", "bob_curled_under",
        "bob_curled_under_bangs", "bob_inverted", "bob_inverted_bangs")
#: The body's build shapes, whose move the ends take as one sheet.
BUILD = re.compile(r"^(Masculine|Feminine)_(Muscle|Fat)")
#: Metres (the rest hair's height): below the first a corner's move is the
#: spread one wholly, above the second its own.
BELOW_FROM, BELOW_TO = 1.58, 1.64
#: Metres: how wide the move is spread over the hair (twice the Gaussian's
#: deviation), and how far a corner pushed out takes the corners round it.
SPREAD, LIFT_REACH = 0.08, 0.04
#: Rounds of pushing out.
ROUNDS = 6


def neighbours(points, reach):
    """For each corner, the corners within `reach` and their distances."""
    order = np.argsort(points[:, 1])
    ys = points[order, 1]
    out = []
    for p in points:
        lo, hi = np.searchsorted(ys, p[1] - reach), np.searchsorted(ys, p[1] + reach)
        near = order[lo:hi]
        d = np.linalg.norm(points[near] - p, axis=1)
        keep = d < reach
        out.append((near[keep], d[keep]))
    return out


def spread(moves, around, below):
    """`moves` (one per corner) averaged over each corner's neighbours by a
    Gaussian, as much as `below` says."""
    out = moves.copy()
    sigma = SPREAD / 2
    for i in np.flatnonzero(below > 0):
        near, d = around[i]
        w = np.exp(-((d / sigma) ** 2))
        out[i] = moves[i] + below[i] * ((w[:, None] * moves[near]).sum(axis=0) / w.sum() - moves[i])
    return out


def lifted(pushes, around):
    """Each corner's push out of the skin, given to the corners round it,
    less and less to `LIFT_REACH`: each corner takes the largest of them."""
    out = pushes.copy()
    size = np.linalg.norm(pushes, axis=1)
    for i in np.flatnonzero(size > 0):
        near, d = around[i]
        fade = np.clip(1.0 - d / LIFT_REACH, 0.0, 1.0) ** 2
        give = size[i] * fade
        better = give > np.linalg.norm(out[near], axis=1)
        out[near[better]] = pushes[i] * fade[better, None]
    return out


def rested(path, head):
    """The file's ends spread and lifted onto every build shape's body; a
    report, or None if it was done already."""
    body, places, normals, triangles, shapes = head
    model = Glb(path)
    materials = model.json.get("materials") or [{}]
    if any(MARK in (m.get("extras") or {}) for m in materials):
        return None
    writer = Writer(model)
    report = {}
    for mesh in model.json["meshes"]:
        names = (mesh.get("extras") or {}).get("targetNames") or []
        for primitive in mesh["primitives"]:
            points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
            below = np.clip((BELOW_TO - points[:, 1]) / (BELOW_TO - BELOW_FROM), 0.0, 1.0)
            if not below.any():
                continue
            around = neighbours(points, max(SPREAD, LIFT_REACH))
            # Only the hair below the jaw, and none that the rest body already has under
            # its skin (`hair_clear` leaves a tucked edge there).
            _, _, at_rest, _, _ = closest(points, places, normals, triangles)
            free = (below > 0) & (at_rest >= CLEAR - 1e-4)
            for k, name in enumerate(names):
                if not BUILD.match(name) or name not in shapes or k >= len(primitive.get("targets", [])):
                    continue
                target = primitive["targets"][k]
                own = read(model, target["POSITION"]).astype(np.float64)
                move = spread(own, around, below)
                skin = places + read(body, shapes[name]).astype(np.float64)
                skin_normals = shaped_normals(skin, triangles, normals)
                deepest = 0.0
                for _ in range(ROUNDS):
                    tri, w, signed, n, dist = closest(points + move, skin, skin_normals, triangles)
                    under = free & (signed < CLEAR) & (dist < 0.02)
                    if not under.any():
                        break
                    deepest = max(deepest, float((CLEAR - signed[under]).max()))
                    push = np.where(under[:, None], n * (CLEAR - signed + 1e-5)[:, None], 0.0)
                    move = move + lifted(push, around)
                change = np.linalg.norm(move - own, axis=1)
                report[name] = {"changed": round(float(change.max()) * 1000, 1), "lifted": round(deepest * 1000, 1)}
                target["POSITION"] = small_shape(writer, move)
    writer.done()
    for key in ("extensionsUsed", "extensionsRequired"):
        used = model.json.setdefault(key, [])
        if EXTENSION not in used:
            used.append(EXTENSION)
    for material in model.json.get("materials") or []:
        material.setdefault("extras", {})[MARK] = VERSION
    model.write(path)
    return report


def shaped_normals(places, triangles, rest):
    """Corner normals of the skin at `places` (its triangles' areas summed),
    the rest normals where a corner has no triangle here."""
    out = np.zeros_like(places)
    a, b, c = (places[triangles[:, k]] for k in range(3))
    face = np.cross(b - a, c - a)
    for k in range(3):
        np.add.at(out, triangles[:, k], face)
    size = np.linalg.norm(out, axis=1, keepdims=True)
    return np.where(size > 1e-12, out / np.maximum(size, 1e-12), rest)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=os.path.join(HERE, FOLDER))
    parser.add_argument("--only", action="append", help="a hairstyle folder (default: CUTS)")
    args = parser.parse_args()
    head = body_head()
    for key in args.only or CUTS:
        folder = os.path.join(args.folder, key)
        files = [f for f in sorted(os.listdir(folder)) if f.endswith(".glb")]
        for name in files:
            report = rested(os.path.join(folder, name), head)
            print(key, name, "done already" if report is None else report)


if __name__ == "__main__":
    assert NEAREST > 0
    main()
