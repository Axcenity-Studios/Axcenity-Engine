"""Softens the edges of a garment that catch the light, and lays a collar's
flap on the shirt under it.

Paul, 2026-12-23, on the polo shirt from behind: its hem's colour was
wrong, a bright line along it, and a dark gap under the collar. The
polo's hem is a band of its own over the shirt's lower edge: its top is a
ledge facing up and its bottom a rim turned under, each a ring of faces a
few millimetres wide whose normals face up or down where the cloth round
them faces out. The engine lights a normal as it is, so the ledge caught
the sky as a white line and the rim the ground as a pale one, as if the
hem were a stiff lip. A sewn hem is rounded and its fold is in shade.
And the collar's flap, turned down over the stand, hung out from the
back by 2 cm at its lower edge, so the dark between the flap and the
shirt showed under it.

Two changes, made where each garment in `GARMENTS` lists them:

- **Edges**: a corner on a separate band (`BAND`, a piece of the garment
  no taller than that) or within `EDGE` of an open edge, facing out of the
  body but turned more than `TURNED` degrees from the skin's normal under
  it, has its normal leaned toward the skin's by `LEAN` (more the more it
  is turned). Corners facing the body (a hem's inside) are left as they
  are. The garment's shape doesn't change, only how it is lit.
- **Flaps**: the corners of the collar (the garment's highest welded
  part) that face out of the body are its flap. Each looks in along the
  skin's normal for the shirt under it (within `FLAP_REACH`), and one that
  finds it is moved in until it is at most `FLAP_GAP` off it, eased so a
  flap nearly on it doesn't move. The flap's other corners take the mean
  of their neighbours' moves (`EASE_ROUNDS`), and the collar's stand and
  fold stay where they are, so the flap bends where it leaves the shirt
  and lies on it as a collar does.

The skin is `HumanParts.glb`'s body at rest, which the garments were
fitted to. Body shapes and the pose correctives move the corners as
before (their shapes are changes, kept as they were).

    python garment_edges.py           (plain Python and NumPy; a second)
    python garment_edges.py --check   (fails if a garment listed lacks it)

Run it after `take_library.py` and `wardrobe_shapes.py`. It marks each
file (`extras.axcenity_edges` on the mesh), so a second run changes
nothing.
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402

MARK = "axcenity_edges"
VERSION = 1
BODY = "Body"
PARTS = "HumanParts.glb"
#: The garments this is made for, by folder, and what it does to each.
GARMENTS = {
    "polo-t-shirt": {"edges": True, "flap": True},
}
#: A separate piece no taller than this is a band (a hem, a cuff).
BAND = 0.06
#: Corners this near an open edge are an edge's.
EDGE = 0.025
#: A corner turned more than this (degrees) from the skin's normal is
#: softened; at `TURNED + RAMP` it is leaned all of `LEAN`.
TURNED = 25.0
RAMP = 25.0
LEAN = 0.9
#: How far round a garment corner's skin point the skin's normal is
#: averaged.
SKIN_RADIUS = 0.04
#: How far a corner may face into the body and still count as facing out
#: (the cosine of its angle to the skin's normal).
OUTWARD = -0.3
#: The most a collar's flap is off the cloth under it once laid (metres).
FLAP_GAP = 0.008
#: The farthest the shirt under a flap is looked for (beyond, the ray has
#: gone through the body to the shirt's other side).
FLAP_REACH = 0.04
#: How many rounds the flap's move is eased over the rest of the flap.
EASE_ROUNDS = 30


def nearest_index(a, b):
    """Each of `a`'s nearest point of `b` (index, distance)."""
    index = np.empty(len(a), dtype=np.int64)
    distance = np.empty(len(a))
    for s in range(0, len(a), 512):
        d = ((a[s:s + 512, None, :] - b[None, :, :]) ** 2).sum(-1)
        index[s:s + 512] = d.argmin(1)
        distance[s:s + 512] = np.sqrt(d.min(1))
    return index, distance


def welded(points):
    """Each corner's place (corners at one place share it)."""
    _, place = np.unique(np.round(points / 1e-5).astype(np.int64), axis=0, return_inverse=True)
    return place.ravel()


def parts(place, triangles):
    """Each place's welded part: a label per place."""
    count = place.max() + 1
    parent = np.arange(count)

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    for a, b, c in place[triangles]:
        ra, rb, rc = find(a), find(b), find(c)
        parent[rb] = ra
        parent[find(rc)] = ra
    return np.array([find(x) for x in range(count)])


def open_edges(place, triangles):
    """The places on an edge only one triangle has."""
    sides = np.sort(place[triangles][:, [0, 1, 1, 2, 2, 0]].reshape(-1, 2), axis=1)
    unique, count = np.unique(sides, axis=0, return_counts=True)
    return np.unique(unique[count == 1])


def soften_edges(points, normals, place, label, triangles, skin_normal):
    """`normals` with the ledges and rims that face out leaned toward the
    skin's normal; how many corners changed."""
    band = np.zeros(len(points), dtype=bool)
    for part in np.unique(label):
        corners = label[place] == part
        height = np.ptp(points[corners, 1])
        if height <= BAND:
            band |= corners
    edge_places = open_edges(place, triangles)
    edge_points = points[np.isin(place, edge_places)]
    _, to_edge = nearest_index(points, edge_points)
    near = band | (to_edge <= EDGE)
    facing = (normals * skin_normal).sum(1)
    turned = np.degrees(np.arccos(np.clip(facing, -1.0, 1.0)))
    share = LEAN * np.clip((turned - TURNED) / RAMP, 0.0, 1.0)
    share[~near | (facing < OUTWARD)] = 0.0
    leaned = normals * (1.0 - share[:, None]) + skin_normal * share[:, None]
    leaned /= np.linalg.norm(leaned, axis=1, keepdims=True)
    return leaned, int((share > 0).sum())


def ray_hits(origins, ways, corners):
    """How far along each ray from `origins` along `ways` the first of the
    triangles `corners` (n by 3 by 3) is, inf for none (Moller and
    Trumbore)."""
    a, b, c = corners[:, 0], corners[:, 1], corners[:, 2]
    e1, e2 = b - a, c - a
    out = np.full(len(origins), np.inf)
    for i, (o, d) in enumerate(zip(origins, ways)):
        p = np.cross(d, e2)
        det = (e1 * p).sum(1)
        ok = np.abs(det) > 1e-12
        inv = np.where(ok, 1.0 / np.where(ok, det, 1.0), 0.0)
        t0 = o - a
        u = (t0 * p).sum(1) * inv
        q = np.cross(t0, e1)
        v = (q * d).sum(1) * inv
        t = (q * e2).sum(1) * inv
        hit = ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 1e-5)
        if hit.any():
            out[i] = t[hit].min()
    return out


def lay_flap(points, normals, place, label, triangles, skin_normal):
    """`points` with the highest part's (the collar's) outward corners laid
    within `FLAP_GAP` of the cloth under them; how many moved and the
    largest move."""
    labels = np.unique(label)
    highest = max(labels, key=lambda part: points[label[place] == part, 1].max())
    collar = label[place] == highest
    flap = collar & ((normals * skin_normal).sum(1) > 0.3)
    # Each flap corner looks in along the skin's normal for the shirt under
    # it: only where the flap lies over the shirt (not above its neckline)
    # is there a gap to close.
    shirt = triangles[~collar[triangles].any(1)]
    ways = -skin_normal[flap]
    gap = ray_hits(points[flap], ways, points[shirt])
    gap = np.where(gap <= FLAP_REACH, gap, 0.0)
    # Soft limit: a gap well under FLAP_GAP is kept, a large one comes
    # down to FLAP_GAP.
    laid = FLAP_GAP * np.tanh(gap / FLAP_GAP)
    move = np.zeros_like(points)
    move[flap] = ways * (gap - laid)[:, None]
    # The move eased over the flap, so it bends where it leaves the shirt:
    # the corners laid keep their moves and the rest of the collar (its
    # stand and the fold over it) stays where it is, and every other flap
    # corner takes the mean of its neighbours' moves, a few times.
    moved = np.zeros(len(points), dtype=bool)
    moved[flap] = gap > 0
    moved |= collar & ~flap
    side = place[triangles][:, [0, 1, 1, 2, 2, 0]].reshape(-1, 2)
    by_place = np.zeros((place.max() + 1, 3))
    np.add.at(by_place, place, move)
    by_place /= np.bincount(place, minlength=len(by_place))[:, None]
    collar_places = np.unique(place[collar])
    fixed = np.unique(place[moved])
    for _ in range(EASE_ROUNDS):
        total = np.zeros_like(by_place)
        count = np.zeros(len(by_place))
        for x, y in ((side[:, 0], side[:, 1]), (side[:, 1], side[:, 0])):
            np.add.at(total, x, by_place[y])
            np.add.at(count, x, 1.0)
        mean = total / np.maximum(count, 1.0)[:, None]
        free = np.setdiff1d(collar_places, fixed)
        by_place[free] = mean[free]
    out = points + by_place[place] * collar[:, None]
    lengths = np.linalg.norm(by_place[place] * collar[:, None], axis=1)
    return out, int((lengths > 1e-4).sum()), float(lengths.max(initial=0.0))


def skin_normals(points, skin_points, skin_normal):
    """The skin's way out under each of `points`: the mean normal of the
    skin within `SKIN_RADIUS` of its nearest skin point (one corner's
    normal is noisy in a crease)."""
    index, _ = nearest_index(points, skin_points)
    out = np.empty_like(points)
    for s in range(0, len(points), 256):
        at = skin_points[index[s:s + 256]]
        d = ((at[:, None, :] - skin_points[None, :, :]) ** 2).sum(-1)
        weight = np.clip(1.0 - d / SKIN_RADIUS ** 2, 0.0, None)
        out[s:s + 256] = weight @ skin_normal
    return out / np.linalg.norm(out, axis=1, keepdims=True)


def skin(folder):
    body = File(os.path.join(folder, PARTS))
    node = body.json["nodes"][body.names[BODY]]
    attributes = body.json["meshes"][node["mesh"]]["primitives"][0]["attributes"]
    return body.read(attributes["POSITION"]).astype(np.float64), body.read(attributes["NORMAL"]).astype(np.float64)


def change(path, steps, body, check=False):
    model = File(path)
    mesh = next(m for m in model.json["meshes"])
    if (mesh.get("extras") or {}).get(MARK) == VERSION:
        return {"changed": False}
    if check:
        raise SystemExit(f"{path}: no {MARK} {VERSION}; run garment_edges.py")
    primitive = mesh["primitives"][0]
    attributes = primitive["attributes"]
    points = model.read(attributes["POSITION"]).astype(np.float64)
    normals = model.read(attributes["NORMAL"]).astype(np.float64)
    triangles = model.read(primitive["indices"]).reshape(-1, 3).astype(np.int64)
    place = welded(points)
    label = parts(place, triangles)
    skin_normal = skin_normals(points, *body)
    report = {"changed": True}
    if steps.get("flap"):
        points, report["flap_corners"], report["flap_largest_mm"] = lay_flap(points, normals, place, label, triangles,
                                                                             skin_normal)
        report["flap_largest_mm"] = round(report["flap_largest_mm"] * 1000.0, 1)
    if steps.get("edges"):
        normals, report["edge_corners"] = soften_edges(points, normals, place, label, triangles, skin_normal)
    model.put(attributes["POSITION"], points.astype(np.float32))
    model.put(attributes["NORMAL"], normals.astype(np.float32))
    mesh.setdefault("extras", {})[MARK] = VERSION
    model.write()
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    body = skin(args.folder)
    for name, steps in GARMENTS.items():
        folder = os.path.join(args.folder, "wardrobe", name)
        path = next(os.path.join(folder, f) for f in sorted(os.listdir(folder)) if f.endswith(".glb"))
        print("garment_edges:", name, change(path, steps, body, args.check))


if __name__ == "__main__":
    main()
