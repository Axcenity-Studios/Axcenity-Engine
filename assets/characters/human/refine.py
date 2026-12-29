"""Gives the hands and feet a finer surface.

MakeHuman's base mesh spends its corners on the face: a hand has about
3,200 triangles and a foot about 2,100, so close up a fingertip or a toe
showed its facets against the background and its end was a blunt dome
(Paul, 2026-12-18, on pictures of the character's hand and feet). This
divides every triangle of the hands and feet in four, by Loop's rules
(Loop 1987), which round the surface between the corners it had; the
triangles round the wrists and ankles that meet them are split to match,
without moving, so nothing opens at the join.

Loop's rules are fixed mixes of the corners round each one, so each of
the body's shapes is divided by the same mixes and keeps to the surface
as the body does: a shape that moves a finger moves its new corners with
it. A new corner takes the bones, the texture coordinates and the region
of the two corners it is made between. The body's other corners keep
their numbers (new ones are added after them), so nothing that names a
corner of the body changes meaning.

    python refine.py            (no Blender needed)
    python refine.py --check

Run it after `knuckles.py` (whose weights it carries onto the new
corners) and before `default_model.py`. It rewrites `HumanParts.glb` in
place and marks it (`extras.axcenity_refine` on the armature), so a
second run changes nothing. The garments, the hair and the face parts
are not touched: none of them lies on the hands or feet, and the shoes
and socks are fitted by the skin's texture coordinates, not its corners.
"""

import argparse
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402

PARTS = "HumanParts.glb"
BODY = "Body"
#: The mark a refined file carries (the armature node's `extras`), and its
#: version: raise it when what this does changes.
MARK, VERSION = "axcenity_refine", 2
#: The bones whose skin is divided: a triangle is divided when each of its
#: corners is held most by one of them. Of a foot only the toes (since
#: version 2, 2026-12-19): rounding the whole foot moved its top up to 4 mm,
#: and at a shoe's opening the skin the shoe hides came out from under its
#: cloth by up to 4 mm (the fit gate's "hidden skin showing").
PARTS_OF = ("Hand", "Thumb", "Index", "Middle", "Ring", "Little", "Toes")
SIDES = ("Left", "Right")
#: A shape's change of a corner's normal at most this large is left out.
#: Blender writes the float noise of every shape's normals (four fifths of
#: the body's normal changes were under 0.0001, a 0.006 degree turn), which
#: the new corners would have carried too.
NORMAL_NOISE = 1e-4

TYPES = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
COUNTS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


# ---------------------------------------------------------------- reading


def read(model, index):
    """An accessor's numbers (sparse or not), a row an element."""
    accessor = model.json["accessors"][index]
    kind = np.dtype(TYPES[accessor["componentType"]])
    width = COUNTS[accessor["type"]]
    count = accessor["count"]
    if "bufferView" in accessor:
        view = model.json["bufferViews"][accessor["bufferView"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        stride = view.get("byteStride") or kind.itemsize * width
        rows = np.ndarray((count, width), dtype=kind, buffer=model.bin, offset=start,
                          strides=(stride, kind.itemsize)).copy()
    else:
        rows = np.zeros((count, width), dtype=kind)
    sparse = accessor.get("sparse")
    if sparse:
        n = sparse["count"]
        iview = model.json["bufferViews"][sparse["indices"]["bufferView"]]
        idx = np.frombuffer(model.bin, dtype=TYPES[sparse["indices"]["componentType"]], count=n,
                            offset=iview.get("byteOffset", 0) + sparse["indices"].get("byteOffset", 0))
        vview = model.json["bufferViews"][sparse["values"]["bufferView"]]
        values = np.frombuffer(model.bin, dtype=kind, count=n * width,
                               offset=vview.get("byteOffset", 0) + sparse["values"].get("byteOffset", 0))
        rows[idx.astype(np.int64)] = values.reshape(n, width)
    if accessor.get("normalized") and kind in (np.int16, np.int8):
        # A shape stored in 16 or 8 bits (`pack_shapes.py`,
        # KHR_mesh_quantization): back to metres.
        return np.maximum(rows.astype(np.float32) / np.float32(np.iinfo(kind).max), np.float32(-1.0))
    return rows


class Writer:
    """Adds accessors to a file: each gets a buffer view of its own at the
    end of the binary chunk (`Glb.write` drops what nothing uses)."""

    def __init__(self, model):
        self.model = model
        self.bin = bytearray(model.bin)

    def _view(self, data, target=None):
        self.bin.extend(b"\0" * (-len(self.bin) % 4))
        view = {"buffer": 0, "byteOffset": len(self.bin), "byteLength": len(data)}
        if target:
            view["target"] = target
        self.bin.extend(data)
        self.model.json["bufferViews"].append(view)
        return len(self.model.json["bufferViews"]) - 1

    def dense(self, rows, kind, normalized=False, target=34962, bounds=False):
        rows = np.ascontiguousarray(rows, dtype=kind)
        width = rows.shape[1] if rows.ndim > 1 else 1
        accessor = {"bufferView": self._view(rows.tobytes(), target),
                    "componentType": next(k for k, v in TYPES.items() if v == kind),
                    "count": int(rows.shape[0]),
                    "type": {1: "SCALAR", 2: "VEC2", 3: "VEC3", 4: "VEC4"}[width]}
        if normalized:
            accessor["normalized"] = True
        if bounds:
            accessor["min"] = [float(v) for v in rows.reshape(len(rows), -1).min(axis=0)]
            accessor["max"] = [float(v) for v in rows.reshape(len(rows), -1).max(axis=0)]
        self.model.json["accessors"].append(accessor)
        return len(self.model.json["accessors"]) - 1

    def delta(self, rows, least=0.0, bounds=False):
        """A shape's change of each corner, stored sparse where that is
        smaller (as Blender's exporter stores them). Changes no larger than
        `least` are left out."""
        rows = np.ascontiguousarray(rows, dtype=np.float32)
        rows[np.abs(rows).max(axis=1) <= least] = 0.0
        moved = np.nonzero(np.abs(rows).max(axis=1) > 0.0)[0]
        kind = np.uint16 if len(rows) < 65536 else np.uint32
        if len(moved) * (12 + np.dtype(kind).itemsize) > len(rows) * 12:
            return self.dense(rows, np.float32, bounds=bounds)
        accessor = {"componentType": 5126, "count": int(len(rows)), "type": "VEC3"}
        if len(moved):
            accessor["sparse"] = {
                "count": int(len(moved)),
                "indices": {"bufferView": self._view(moved.astype(kind).tobytes()),
                            "componentType": 5123 if kind == np.uint16 else 5125},
                "values": {"bufferView": self._view(rows[moved].tobytes())}}
        if bounds:
            accessor["min"] = [float(v) for v in rows.min(axis=0)]
            accessor["max"] = [float(v) for v in rows.max(axis=0)]
        self.model.json["accessors"].append(accessor)
        return len(self.model.json["accessors"]) - 1

    def done(self):
        self.model.bin = bytes(self.bin)


# ---------------------------------------------------------------- the mark


def armature(model):
    nodes = model.json["nodes"]
    parent = {c: i for i, node in enumerate(nodes) for c in node.get("children", [])}
    top = model.json["skins"][0]["joints"][0]
    while top in parent:
        top = parent[top]
    return nodes[top]


def marked(model):
    return (armature(model).get("extras") or {}).get(MARK, 0)


# ---------------------------------------------------------------- dividing


class Stencils:
    """The divided surface's places as fixed mixes of the old ones: the old
    places first (each itself, or Loop's mix where it moves), then one
    place for each split edge."""

    def __init__(self, places, even, odd):
        self.edges = sorted(odd)
        rows, cols, shares = [], [], []
        for p in range(places):
            for q, share in even.get(p, [(p, 1.0)]):
                rows.append(p)
                cols.append(q)
                shares.append(share)
        for i, edge in enumerate(self.edges):
            for q, share in odd[edge]:
                rows.append(places + i)
                cols.append(q)
                shares.append(share)
        self.count = places + len(self.edges)
        self.rows, self.cols = np.array(rows), np.array(cols)
        self.shares = np.array(shares)[:, None]

    def apply(self, values):
        """Values given per old place, for every new place."""
        out = np.zeros((self.count, values.shape[1]))
        np.add.at(out, self.rows, self.shares * values[self.cols])
        return out


def loop_beta(n):
    """Loop's weight on each neighbour of a corner with n of them."""
    return (5.0 / 8.0 - (3.0 / 8.0 + 0.25 * np.cos(2.0 * np.pi / n)) ** 2) / n


def divide(points, triangles, chosen):
    """Plans the division of the welded mesh `triangles` (rows of point
    numbers) where `chosen` is set. Returns (even, odd, faces):

    - `even`: {point: mix} for every old point the rules move;
    - `odd`: {(a, b): mix} for every edge that gets a new point, a < b;
    - `faces`: for each triangle, its new triangles as rows of
      ('p', point) or ('e', (a, b)) labels, or None if it stays.
    """
    edge_faces = {}
    for f, tri in enumerate(triangles):
        for k in range(3):
            a, b = int(tri[k]), int(tri[(k + 1) % 3])
            edge_faces.setdefault((min(a, b), max(a, b)), []).append(f)
    split = set()
    for f in np.nonzero(chosen)[0]:
        tri = triangles[f]
        for k in range(3):
            a, b = int(tri[k]), int(tri[(k + 1) % 3])
            split.add((min(a, b), max(a, b)))

    def opposite(f, a, b):
        return next(int(p) for p in triangles[f] if p != a and p != b)

    odd = {}
    for edge in split:
        a, b = edge
        faces = edge_faces[edge]
        if len(faces) == 2 and all(chosen[f] for f in faces):
            c, d = (opposite(f, a, b) for f in faces)
            odd[edge] = [(a, 3 / 8), (b, 3 / 8), (c, 1 / 8), (d, 1 / 8)]
        else:
            # On the edge of the divided skin (or of the mesh): the middle
            # of the edge, so the undivided triangle split there stays flat.
            odd[edge] = [(a, 0.5), (b, 0.5)]

    # An old point moves only when every triangle round it is divided and
    # it isn't on the mesh's own edge.
    around = {}
    for f, tri in enumerate(triangles):
        for p in tri:
            around.setdefault(int(p), []).append(f)
    even = {}
    for p, faces in around.items():
        if not all(chosen[f] for f in faces):
            continue
        ring = set()
        border = False
        for f in faces:
            for q in triangles[f]:
                q = int(q)
                if q != p:
                    ring.add(q)
        for q in ring:
            if len(edge_faces[(min(p, q), max(p, q))]) != 2:
                border = True
        if border:
            continue
        n = len(ring)
        beta = loop_beta(n)
        even[p] = [(p, 1.0 - n * beta)] + [(q, beta) for q in sorted(ring)]

    faces_out = []
    for f, tri in enumerate(triangles):
        a, b, c = (int(p) for p in tri)
        e = {(x, y): (min(x, y), max(x, y)) in split for x, y in ((a, b), (b, c), (c, a))}
        cut = [k for k, v in e.items() if v]
        if not cut:
            faces_out.append(None)
            continue
        P = lambda x: ("p", x)  # noqa: E731
        E = lambda x, y: ("e", (min(x, y), max(x, y)))  # noqa: E731
        if len(cut) == 3:
            faces_out.append([(P(a), E(a, b), E(c, a)), (E(a, b), P(b), E(b, c)),
                              (E(c, a), E(b, c), P(c)), (E(a, b), E(b, c), E(c, a))])
            continue
        # Turn the triangle so its first split edge starts at `a`.
        for _ in range(3):
            if e[(a, b)] and (len(cut) == 1 or e[(b, c)]):
                break
            a, b, c = b, c, a
            e = {(x, y): (min(x, y), max(x, y)) in split for x, y in ((a, b), (b, c), (c, a))}
        if len(cut) == 1:
            faces_out.append([(P(a), E(a, b), P(c)), (E(a, b), P(b), P(c))])
        else:
            # Edges ab and bc are split: a corner triangle at b and the
            # rest split along the shorter diagonal.
            one = np.linalg.norm(points[a] - (points[b] + points[c]) / 2)
            two = np.linalg.norm(points[c] - (points[a] + points[b]) / 2)
            if one < two:
                rest = [(P(a), E(a, b), E(b, c)), (P(a), E(b, c), P(c))]
            else:
                rest = [(P(a), E(a, b), P(c)), (E(a, b), E(b, c), P(c))]
            faces_out.append([(E(a, b), P(b), E(b, c))] + rest)
    return even, odd, faces_out


def weld(points):
    """Numbers the distinct places among `points` (corners split by the
    texture's seams share one): returns (place of each corner, places)."""
    keys = np.round(points.astype(np.float64) * 1e6).astype(np.int64)
    places, first, which = np.unique(keys, axis=0, return_index=True, return_inverse=True)
    return which.reshape(-1), points[first].astype(np.float64)


def normals_of(points, triangles, count):
    """Area-weighted corner normals."""
    a, b, c = (points[triangles[:, k]] for k in range(3))
    n = np.cross(b - a, c - a)
    out = np.zeros((count, 3))
    for k in range(3):
        np.add.at(out, triangles[:, k], n)
    length = np.linalg.norm(out, axis=1, keepdims=True)
    return out / np.maximum(length, 1e-20)


def refine(model, report):
    """Divides the hands' and the toes' skin (`PARTS_OF`)."""

    def choose(names, top, corners):
        wanted = np.array([any(name and name.startswith(side) and name[len(side):].startswith(PARTS_OF)
                               for side in SIDES) for name in names])
        return wanted[top][corners].all(axis=1)

    divide_mesh(model, BODY, choose, report)


def divide_mesh(model, node_name, choose, report, keep_corners=False):
    """Divides the triangles of the node `node_name`'s mesh that
    `choose(bone names, each corner's main bone, triangles)` picks, with
    its bones, texture coordinates and shapes (see the module's text).

    With `keep_corners` the old corners stay where they are, in the rest
    pose and in every shape: the surface is rounded by Loop's rules and
    then moved back onto them, each new corner by the mean of its two old
    corners' moves (`on_surface`), so the new corners lie on a rounded surface
    through the old ones. Their normals are kept too, and each new corner
    takes the mean of its two old corners' normals."""
    nodes = model.json["nodes"]
    node = next(n for n in nodes if n.get("name") == node_name and "mesh" in n)
    mesh = model.json["meshes"][node["mesh"]]
    if len(mesh["primitives"]) != 1:
        raise ValueError(f"{node_name} has more than one primitive")
    primitive = mesh["primitives"][0]
    attributes = primitive["attributes"]
    names = [nodes[j].get("name") for j in model.json["skins"][node.get("skin", 0)]["joints"]]

    position = read(model, attributes["POSITION"]).astype(np.float64)
    normal = read(model, attributes["NORMAL"]).astype(np.float64)
    uv0 = read(model, attributes["TEXCOORD_0"]).astype(np.float64)
    uv1 = read(model, attributes["TEXCOORD_1"]).astype(np.float64) if "TEXCOORD_1" in attributes else None
    joints = read(model, attributes["JOINTS_0"]).astype(np.int64)
    raw_weights = read(model, attributes["WEIGHTS_0"])
    weights = raw_weights.astype(np.float64)
    if raw_weights.dtype != np.float32:
        weights /= np.iinfo(raw_weights.dtype).max
    if "JOINTS_1" in attributes:
        raise ValueError(f"{node_name} has more than four bones a corner")
    corners = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    count = len(position)

    top = joints[np.arange(count), weights.argmax(axis=1)]
    chosen = choose(names, top, corners)

    place, places = weld(position)
    tris = place[corners]
    even, odd, plan = divide(places, tris, chosen)

    # The new corners: one for each split edge of each triangle, made
    # between that triangle's own two corners (so a seam keeps its two
    # sets of texture coordinates).
    new_corner = {}
    mixes_of = []  # each new corner's (corner a, corner b, edge)
    for f, faces in enumerate(plan):
        if faces is None:
            continue
        tri = corners[f]
        by_place = {int(place[c]): int(c) for c in tri}
        for face in faces:
            for kind, what in face:
                if kind == "e":
                    a, b = by_place[what[0]], by_place[what[1]]
                    key = (min(a, b), max(a, b))
                    if key not in new_corner:
                        new_corner[key] = count + len(mixes_of)
                        mixes_of.append((key[0], key[1], what))
    added = len(mixes_of)
    total = count + added

    stencil = Stencils(len(places), even, odd)
    edge_place = {edge: len(places) + i for i, edge in enumerate(stencil.edges)}
    # Each corner's place on the divided surface.
    new_place = np.concatenate([place, np.array([edge_place[m[2]] for m in mixes_of], dtype=np.int64)])

    edge_ends = np.array(stencil.edges, dtype=np.int64).reshape(-1, 2)

    def on_surface(values_by_place):
        """Values per new place: Loop's, or with `keep_corners` moved back
        onto the old places' own values."""
        out = stencil.apply(values_by_place)
        if keep_corners:
            back = values_by_place - out[: len(places)]
            out[: len(places)] = values_by_place
            out[len(places):] += 0.5 * (back[edge_ends[:, 0]] + back[edge_ends[:, 1]])
        return out

    def moved(values_by_place):
        """Every corner's value from values given per old place."""
        return on_surface(values_by_place)[new_place]

    new_position = moved(places)

    a_of = np.array([m[0] for m in mixes_of], dtype=np.int64)
    b_of = np.array([m[1] for m in mixes_of], dtype=np.int64)

    def between(values):
        return np.concatenate([values, 0.5 * (values[a_of] + values[b_of])])

    new_uv0 = between(uv0)
    new_uv1 = None
    if uv1 is not None:
        # A corner's region is one value (the bone that holds it most), not
        # a mix: a new corner takes the region of its bone, as the corners
        # its bone holds most have it.
        region_of_bone = {}
        for bone in np.unique(top):
            rows = uv1[top == bone]
            values, counts = np.unique(np.round(rows, 6), axis=0, return_counts=True)
            region_of_bone[int(bone)] = values[counts.argmax()]

    # Bones: the two corners' holds added, the four largest kept.
    new_joints = np.zeros((added, 4), dtype=np.int64)
    new_weights = np.zeros((added, 4))
    for n in range(added):
        hold = {}
        for c in (a_of[n], b_of[n]):
            for s in range(4):
                if weights[c, s] > 0:
                    hold[int(joints[c, s])] = hold.get(int(joints[c, s]), 0.0) + 0.5 * weights[c, s]
        kept = sorted(((w, j) for j, w in hold.items()), reverse=True)[:4]
        whole = sum(w for w, _ in kept)
        for s, (w, j) in enumerate(kept):
            new_joints[n, s], new_weights[n, s] = j, w / whole
    all_joints = np.concatenate([joints, new_joints])
    all_weights = np.concatenate([weights, new_weights])
    if uv1 is not None:
        new_top = new_joints[np.arange(added), new_weights.argmax(axis=1)]
        new_uv1 = np.concatenate([uv1, np.array([region_of_bone.get(int(t), uv1[a_of[i]])
                                                for i, t in enumerate(new_top)])])

    # The triangles.
    faces = []
    for f, out in enumerate(plan):
        if out is None:
            faces.append(corners[f])
            continue
        tri = corners[f]
        by_place = {int(place[c]): int(c) for c in tri}
        for face in out:
            row = []
            for kind, what in face:
                if kind == "p":
                    row.append(by_place[what])
                else:
                    a, b = by_place[what[0]], by_place[what[1]]
                    row.append(new_corner[(min(a, b), max(a, b))])
            faces.append(row)
    faces = np.array(faces, dtype=np.int64)

    # Normals: kept where nothing changed round a corner, worked out again
    # (over the welded surface, so seams don't show) where it did.
    welded_faces = new_place[faces]
    place_points = on_surface(places)
    place_normals = normals_of(place_points, welded_faces, len(place_points))
    touched = np.zeros(len(place_points), dtype=bool)
    for f, out in enumerate(plan):
        if out is not None:
            touched[place[corners[f]]] = True
    touched[len(places):] = True
    new_normal = np.concatenate([normal, np.zeros((added, 3))])
    if keep_corners:
        # The old corners keep their normals and each new corner takes the
        # mean of its two: normals worked out again over the divided
        # surface followed its small waves between the kept corners, and a
        # light from the side drew them as blotches on the cheek.
        mean = 0.5 * (normal[a_of] + normal[b_of])
        new_normal[count:] = mean / np.maximum(np.linalg.norm(mean, axis=1, keepdims=True), 1e-20)
    else:
        redo = touched[new_place]
        new_normal[redo] = place_normals[new_place[redo]]

    # The shapes: each divided by the same mixes.
    writer = Writer(model)
    targets = []
    for target in primitive.get("targets", []):
        out = {}
        for key, index in target.items():
            values = read(model, index).astype(np.float64)
            if key == "POSITION":
                # Mixed per place: corners split by seams move together.
                per_place = np.zeros((len(places), 3))
                per_place[place] = values
                result = moved(per_place)
            else:
                result = np.concatenate([values, 0.5 * (values[a_of] + values[b_of])])
            least = NORMAL_NOISE if key == "NORMAL" else 0.0
            out[key] = writer.delta(result, least=least, bounds=(key == "POSITION"))
        targets.append(out)

    new_attributes = {
        "POSITION": writer.dense(new_position, np.float32, bounds=True),
        "NORMAL": writer.dense(new_normal, np.float32),
        "TEXCOORD_0": writer.dense(new_uv0, np.float32),
    }
    if new_uv1 is not None:
        new_attributes["TEXCOORD_1"] = writer.dense(new_uv1, np.float32)
    new_attributes["JOINTS_0"] = writer.dense(all_joints, TYPES[model.json["accessors"][attributes["JOINTS_0"]]["componentType"]])
    if raw_weights.dtype == np.float32:
        new_attributes["WEIGHTS_0"] = writer.dense(all_weights, np.float32)
    else:
        whole = np.iinfo(raw_weights.dtype).max
        new_attributes["WEIGHTS_0"] = writer.dense(np.round(all_weights * whole), raw_weights.dtype, normalized=True)
    index_kind = np.uint16 if total < 65536 else np.uint32
    primitive["indices"] = writer.dense(faces.reshape(-1, 1), index_kind, target=34963)
    primitive["attributes"] = new_attributes
    if targets:
        primitive["targets"] = targets
    writer.done()

    report.update({"corners": [count, total], "triangles": [len(corners), len(faces)],
                   "divided": int(chosen.sum()), "moved_mm": round(float(
                       np.linalg.norm(new_position[:count] - position, axis=1).max() * 1000), 2)})
    if added:
        off = np.linalg.norm(new_position[count:] - 0.5 * (position[a_of] + position[b_of]), axis=1) * 1000
        report["rounded_mm"] = [round(float(np.percentile(off, 95)), 2), round(float(off.max()), 2)]


def change(path, check=False):
    model = Glb(path)
    if marked(model) >= VERSION:
        return None
    if marked(model):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    if check:
        return {"todo": True}
    report = {}
    refine(model, report)
    armature(model).setdefault("extras", {})[MARK] = VERSION
    report["bytes"] = model.write(path)
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    report = change(path, check=args.check)
    if report is None:
        print(f"refine: {PARTS} already has its finer hands and feet")
        return
    if args.check:
        print(f"refine: {PARTS} still has MakeHuman's hands and feet")
        sys.exit(1)
    print("refine:", json.dumps(report))


if __name__ == "__main__":
    main()
