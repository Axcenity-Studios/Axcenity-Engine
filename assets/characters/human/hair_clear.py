"""Keeps hair and glasses out of the head on every body (2026-12-29).

The player's check of the avatar maker's pieces on every benchmark body
(`the_buzz_the_combed_back_cut_and_the_round_glasses_fit_every_body`)
found hair corners up to 8 mm inside the head (in MakeHuman's own short
cuts too, on every body) and the round glasses' arms up to 3 mm inside
the heads of the old and the uneven faces (MakeHuman's round glasses on
more). An item follows the body by its own copies of the body's shapes
(`fit: shapes`); near the skin those copies don't move as the skin under
them does, so the item and the skin part or cross.

For each corner within `REACH` of the head's skin (the body's rest head,
`HumanParts.glb`): its closest point on the skin, found exactly on the
skin's triangles, and

- (hair) a rest corner nearer the skin than `CLEAR`, or inside it, goes
  out along the skin's normal there to `CLEAR` off it (one tucked deeper
  than `TUCK` is drawn back along its faces' edges to the skin instead);
- each of its shapes takes the skin's own move at that point (hair: all
  of it but a move into the skin past the hair's own, along the skin's
  normal; glasses: the whole move), wholly
  within `FOLLOW` of the skin and less and less out to `REACH`, so it
  keeps its place off the skin on every body the shapes make; and (hair)
  every corner near those takes their move too (`LAYERS_WHOLE`,
  `LAYERS_REACH`), so the outer cards move with the inner ones.

Version 2 (2026-12-30): hair follows the skin along it and out of it,
but is never drawn into it. Version 1 gave the hair the skin's whole
move, so where a face's sliders bring the skull in (a narrower head), the
hair came in with it, close over the skull, and the long cuts came to a
peak at the parting (the avatar maker on axcenity.com, a narrow tall
head). Along the skin's normal the hair now keeps its own move (MakeHuman's
shapes keep its volume there) unless the skin comes out further; along
the skin it still takes the skin's move, so it rises with a longer neck. The long cuts made
from `long01` are cleared with version 2; the buzz cut and the bun keep
version 1's (close to the skull there anyway). The combed-back cut was
cleared `--again` with version 2 after the thinner cheeks changed the body.

    python -I hair_clear.py <file.glb>... [--no-clear]

`--no-clear` (glasses) leaves the rest corners where they are, and only
the arms follow, where they lie within `GLASSES_REACH` of the skin: from
`ARMS_FROM` behind the front, wholly from twice that. The front (rims,
bridge, pads) keeps its own shapes, as one piece: following the cheeks
and nose under it corner by corner broke the rims up on faces the
sliders change. The arms' moves are then averaged over the corners round
each (`round_glasses.evening`), so a thin arm doesn't zigzag. Then
`hair_strands.py --only <key>` for hair (the strands follow the cards) and
`shipped_versions.py`. Writes the shapes in 16 bits (`pack_shapes.py`)
and marks each file (`extras.axcenity_hair_clear`), so a second run
changes nothing; `--again` clears a marked file once more after the body's
shapes have changed under it (its shapes take only the change). Plain Python (NumPy).

Made by the Axcenity Engine contributors, and given away the same way
(CC0 1.0).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from pack_shapes import EXTENSION, small_shape  # noqa: E402
from refine import Writer, read  # noqa: E402
from round_glasses import evening  # noqa: E402

PARTS_FILE = "HumanParts.glb"
#: Metres: the least a hair corner sits off the skin at rest (the check
#: allows 1 mm inside); a corner within FOLLOW of the skin moves wholly as
#: the skin under it does, out to REACH less and less.
CLEAR, FOLLOW, REACH = 0.0015, 0.006, 0.02
#: Glasses: only what lies near the skin, the arms by the head and the
#: pads on the nose (the frame's front stands off the face).
GLASSES_FOLLOW, GLASSES_REACH = 0.003, 0.008
#: Glasses: how far behind the frame's front the arms start following.
ARMS_FROM = 0.02
#: The head: the skin above this height (metres, the rest body's).
HEAD_FROM = 1.35
#: Skin corners whose triangles are tried for each item corner.
NEAREST = 8
#: Rounds of pushing out.
CLEAR_ROUNDS = 4
#: Metres: a corner further in than this is tucked under the skin (long01's
#: front edge goes in up to 12 mm): it isn't pushed out (which brought the
#: hidden cap out as lumps either side of the parting and pulled the edge
#: down the forehead) but drawn back along its faces' edges to where they
#: meet the skin, so what shows stays where it was.
TUCK = 0.002
#: Metres: hair lies in layers of cards, and only the inner ones are near
#: enough the skin to follow it; the skin's move each followed corner takes
#: is given to every hair corner within LAYERS_WHOLE of it, less and less out
#: to LAYERS_REACH (the mean of the NEAREST nearest), so the layers move
#: together. Without it the inner cards parted from the outer ones on the
#: feminine frame (up to 7 mm at the parting), and the gap showed as bumps
#: and a pale patch along the hairline.
LAYERS_WHOLE, LAYERS_REACH = 0.006, 0.03
MARK, VERSION = "axcenity_hair_clear", 2


def body_head():
    """The rest body's head: corners, triangles, corner normals and its
    shapes by name (each a move of every corner)."""
    body = Glb(os.path.join(HERE, PARTS_FILE))
    mesh = next(m for m in body.json["meshes"] if m.get("name") == "Body")
    primitive = mesh["primitives"][0]
    places = read(body, primitive["attributes"]["POSITION"]).astype(np.float64)
    normals = read(body, primitive["attributes"]["NORMAL"]).astype(np.float64)
    triangles = read(body, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    keep = (places[triangles][:, :, 1] > HEAD_FROM).all(axis=1)
    triangles = triangles[keep]
    names = (mesh.get("extras") or {}).get("targetNames") or []
    shapes = {name: primitive["targets"][k]["POSITION"] for k, name in enumerate(names)}
    return body, places, normals, triangles, shapes


def closest(points, places, normals, triangles):
    """For each point: its closest point on the triangles, as the triangle
    and the three corners' weights, and the signed distance off the skin
    (by the corners' normals there, positive outside)."""
    used = np.unique(triangles)
    by_corner = {}
    for k, t in enumerate(triangles):
        for v in t:
            by_corner.setdefault(int(v), []).append(k)
    tri_of = [np.array(by_corner[int(v)]) for v in used]
    found_tri = np.zeros(len(points), dtype=np.int64)
    found_w = np.zeros((len(points), 3))
    found_d = np.full(len(points), np.inf)
    sub = places[used]
    for start in range(0, len(points), 256):
        chunk = points[start:start + 256]
        d = ((chunk[:, None, :] - sub[None]) ** 2).sum(axis=2)
        near = np.argpartition(d, NEAREST, axis=1)[:, :NEAREST]
        for row, p in enumerate(chunk):
            cand = np.unique(np.concatenate([tri_of[j] for j in near[row]]))
            a, b, c = (places[triangles[cand, k]] for k in range(3))
            w = barycentric_closest(p, a, b, c)
            q = w[:, :1] * a + w[:, 1:2] * b + w[:, 2:] * c
            dist = np.linalg.norm(q - p, axis=1)
            best = int(np.argmin(dist))
            i = start + row
            found_tri[i], found_w[i] = cand[best], w[best]
    tri = triangles[found_tri]
    q = (found_w[:, :, None] * places[tri]).sum(axis=1)
    n = (found_w[:, :, None] * normals[tri]).sum(axis=1)
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
    found_d = ((points - q) * n).sum(axis=1)
    return tri, found_w, found_d, n, np.linalg.norm(points - q, axis=1)


def barycentric_closest(p, a, b, c):
    """The weights of the closest point to `p` on each triangle (a, b, c
    rows), after Ericson's Real-Time Collision Detection 5.1.5."""
    ab, ac, ap = b - a, c - a, p - a
    d1, d2 = (ab * ap).sum(1), (ac * ap).sum(1)
    bp = p - b
    d3, d4 = (ab * bp).sum(1), (ac * bp).sum(1)
    cp = p - c
    d5, d6 = (ab * cp).sum(1), (ac * cp).sum(1)
    va, vb, vc = d3 * d6 - d5 * d4, d5 * d2 - d1 * d6, d1 * d4 - d3 * d2
    out = np.zeros((len(a), 3))
    denom = np.where(np.abs(va + vb + vc) > 1e-18, va + vb + vc, 1e-18)
    v, w = vb / denom, vc / denom
    out[:] = np.stack([1 - v - w, v, w], axis=1)
    edge = lambda mask, i, j, t: (out.__setitem__(mask, 0.0), out.__setitem__((mask, i), 1 - t[mask]), out.__setitem__((mask, j), t[mask]))  # noqa: E731
    safe = lambda x, y: x / np.where(np.abs(y) > 1e-18, y, 1e-18)  # noqa: E731
    m = (vc <= 0) & (d1 >= 0) & (d3 <= 0)
    edge(m, 0, 1, safe(d1, d1 - d3))
    m = (vb <= 0) & (d2 >= 0) & (d6 <= 0)
    edge(m, 0, 2, safe(d2, d2 - d6))
    m = (va <= 0) & ((d4 - d3) >= 0) & ((d5 - d6) >= 0)
    edge(m, 1, 2, safe(d4 - d3, (d4 - d3) + (d5 - d6)))
    for mask, k in (((d1 <= 0) & (d2 <= 0), 0), ((d3 >= 0) & (d4 <= d3), 1), ((d6 >= 0) & (d5 <= d6), 2)):
        out[mask] = 0.0
        out[mask, k] = 1.0
    return out


def trimmed(points, signed, near, indices, clear):
    """`points` with each corner tucked under the skin (`TUCK` in, or more)
    moved back along an edge to a corner that shows, to where that edge
    comes `clear` off the skin (the farthest such point from the corner
    that shows: as much of the face kept as can be); a corner with no
    neighbour showing takes a trimmed neighbour's place, round by round."""
    tucked = near & (signed < -TUCK)
    if not tucked.any():
        return points
    edges = np.concatenate([indices[:, [0, 1]], indices[:, [1, 2]], indices[:, [2, 0]]])
    edges = np.concatenate([edges, edges[:, ::-1]])
    out = points.copy()
    done = ~tucked
    # From a corner that shows (b) to a tucked one (a).
    pairs = edges[tucked[edges[:, 0]] & ~tucked[edges[:, 1]]]
    a, b = pairs[:, 0], pairs[:, 1]
    t = np.clip((signed[b] - clear) / np.maximum(signed[b] - signed[a], 1e-9), 0.0, 1.0)
    best = np.full(len(points), -1.0)
    np.maximum.at(best, a, t)
    for k in np.flatnonzero(best >= 0):
        pick = (a == k) & (t == best[k])
        j = b[pick][0]
        out[k] = points[j] + (points[k] - points[j]) * best[k]
        done[k] = True
    for _ in range(64):
        left = ~done
        if not left.any():
            break
        step = edges[left[edges[:, 0]] & done[edges[:, 1]]]
        if not len(step):
            break
        out[step[:, 0]] = out[step[:, 1]]
        done[step[:, 0]] = True
    return out


def layered(points, share):
    """For each corner, the followed corners whose change it takes and how
    much of each (`LAYERS`): a followed corner keeps its own."""
    taken = np.flatnonzero(share > 0)
    count = len(points)
    sources = np.zeros((count, NEAREST), dtype=np.int64)
    weights = np.zeros((count, NEAREST))
    if not len(taken):
        return sources, weights
    k = min(NEAREST, len(taken))
    at = points[taken]
    for start in range(0, count, 1024):
        chunk = points[start:start + 1024]
        d = np.sqrt(((chunk[:, None, :] - at[None]) ** 2).sum(axis=2))
        order = np.argpartition(d, k - 1, axis=1)[:, :k]
        nearest = np.take_along_axis(d, order, axis=1)
        fade = np.clip((LAYERS_REACH - nearest.min(axis=1)) / (LAYERS_REACH - LAYERS_WHOLE), 0.0, 1.0)
        sources[start:start + 1024, :k] = taken[order]
        weights[start:start + 1024, :k] = fade[:, None] / k
    own = share > 0
    sources[own] = np.flatnonzero(own)[:, None]
    weights[own] = 0.0
    weights[own, 0] = 1.0
    return sources, weights


def cleared(path, head, clear=True, follow=FOLLOW, reach=REACH, arms_only=False, again=False):
    """The file's corners kept off the skin; a report, or None if it was
    done already."""
    body, places, normals, triangles, shapes = head
    model = Glb(path)
    materials = model.json.get("materials") or [{}]
    # Any version: a file cleared once has lost its own shapes near the skin, so
    # it is made again from its file before this (git) rather than cleared twice,
    # unless `again`: its shapes near the skin are then the skin's old move, and
    # take only what the body's shapes have changed since (and its corners go
    # out again where the skin now comes nearer).
    if not again and any(MARK in (m.get("extras") or {}) for m in materials):
        return None
    writer = Writer(model)
    pushed, most, followed = 0, 0.0, 0
    for mesh in model.json["meshes"]:
        names = (mesh.get("extras") or {}).get("targetNames") or []
        for primitive in mesh["primitives"]:
            accessor = primitive["attributes"]["POSITION"]
            points = read(model, accessor).astype(np.float64)
            tri, w, signed, n, dist = closest(points, places, normals, triangles)
            near = dist < reach
            if clear:
                # Pushed out, measured again from where each corner went (a
                # corner by a crease can land nearer another triangle).
                start = points.copy()
                indices = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
                points = trimmed(points, signed, near, indices, CLEAR)
                tri, w, signed, n, dist = closest(points, places, normals, triangles)
                for _ in range(CLEAR_ROUNDS):
                    push = np.where(near & (signed < CLEAR), CLEAR - signed + 1e-5, 0.0)
                    if not push.any():
                        break
                    points = points + n * push[:, None]
                    tri, w, signed, n, dist = closest(points, places, normals, triangles)
                moved = np.linalg.norm(points - start, axis=1)
                if moved.any():
                    primitive["attributes"]["POSITION"] = writer.dense(points, np.float32, bounds=True)
                    pushed += int((moved > 0).sum())
                    most = max(most, float(moved.max()) * 1000.0)
            share = np.clip((reach - np.maximum(signed, 0.0)) / (reach - follow), 0.0, 1.0) * near
            if arms_only:
                behind = points[:, 2].max() - points[:, 2]
                share = share * np.clip((behind - ARMS_FROM) / ARMS_FROM, 0.0, 1.0)
            followed = max(followed, int((share > 0).sum()))
            layers = None if arms_only else layered(points, share)
            # Glasses: the arm's corners round the wire sit nearer and further
            # from the skin and over different skin triangles, so the moves
            # they take ripple from corner to corner (by up to a millimetre on
            # the thin round pair, as thick as its wire): averaged over the
            # corners round each, the arm bends as one.
            even = evening(points) if arms_only else None
            for k, name in enumerate(names):
                if name not in shapes or k >= len(primitive.get("targets", [])):
                    continue
                target = primitive["targets"][k]
                own = read(model, target["POSITION"]).astype(np.float64)
                skin = (w[:, :, None] * read(body, shapes[name]).astype(np.float64)[tri]).sum(axis=1)
                if arms_only:
                    change = share[:, None] * (skin - own)
                else:
                    # Hair: the skin's move, but none of it into the skin past the hair's own.
                    gap = skin - own
                    inward = np.minimum((gap * n).sum(axis=1), 0.0)
                    change = share[:, None] * (gap - n * inward[:, None])
                if layers is not None:
                    sources, weights = layers
                    change = (weights[:, :, None] * change[sources]).sum(axis=1)
                move = own + change
                target["POSITION"] = small_shape(writer, even @ move if arms_only else move)
    writer.done()
    for key in ("extensionsUsed", "extensionsRequired"):
        used = model.json.setdefault(key, [])
        if EXTENSION not in used:
            used.append(EXTENSION)
    for material in model.json.get("materials") or []:
        material.setdefault("extras", {})[MARK] = VERSION
    model.write(path)
    return pushed, round(most, 2), followed


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("files", nargs="+")
    parser.add_argument("--no-clear", action="store_true", help="leave the rest corners (glasses)")
    parser.add_argument("--again", action="store_true", help="a file cleared before, after the body's shapes changed")
    args = parser.parse_args()
    head = body_head()
    for path in args.files:
        done = cleared(path, head, clear=False, follow=GLASSES_FOLLOW, reach=GLASSES_REACH, arms_only=True) if args.no_clear \
            else cleared(path, head, again=args.again)
        print(f"hair_clear: {path}:", "left alone" if done is None
              else f"{done[0]} corners out, most {done[1]} mm; {done[2]} corners follow the skin")


if __name__ == "__main__":
    main()
