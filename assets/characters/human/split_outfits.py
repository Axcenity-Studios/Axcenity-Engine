"""Splits the wardrobe's matched outfits (MakeHuman's `*suit*` garments: a
shirt and jeans, a blouse and a skirt, ...) into pieces that are worn on
their own, and writes each outfit as an outfit preset that puts its pieces
on together.

Paul, 2026-12-23: the outfits were filed as tops though they change both
top and bottom, and wearing one took off whatever else was worn; pieces
couldn't be mixed. MakeHuman made each outfit as one garment, but its
shirt and its trousers are separate pieces of cloth in the file (or, in
`male_casualsuit01`, separate texture islands), so each comes out as an
item of its own:

- its **model** is the outfit's model with only that piece's corners and
  faces, the same skeleton, weights, texture and shapes (a shape that
  moves none of its corners is left out, and so left out of `follows`);
- its **cover map** (ADR-0045) is worked out again for the piece alone,
  as `build.cloth_cover` does in Blender (a line out of each skin corner
  meeting the piece's cloth within 10 cm, set back from its openings; for
  a bottom, everything round the hips): `cover_of` here, which gives the
  outfits' own maps back within 0.4 % of their lit texels. Red, the skin
  the outfit's file hid, is shared out: a piece hides what it is over or
  beside (the outfit's parts no piece keeps count as beside), the inner
  piece where two overlap, and skin within `INNER_EDGE` of a piece worn
  under another is neither's, so a piece worn alone leaves no hole and an
  outer piece's green doesn't cut the one under it;
- its **manifest** is the outfit's with the piece's slot, layer, label
  and ID, no `also_fills`, and `replaces`: the outfit's ID, so a
  character saved wearing the outfit wears its pieces
  (`avatar::Library::replace_items`).

Where several outfits have the same piece (MakeHuman's five casual suits
share one pair of jeans, its two feminine casual suits one T-shirt), one
is kept and replaces them all. The outfit folders are removed: the pieces
hold everything they had. Plain Python (numpy, Pillow), from the
repository's root:

    python -I assets/characters/human/split_outfits.py

then `cut.py --library assets/characters`, `presets.py` and
`../catalogue.py`. It reads the outfits from git's copy when their
folders are gone (`git show`), so it can be run again.
"""

import argparse
import glob
import io
import json
import os
import shutil
import subprocess
import sys

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import glb  # noqa: E402
import manifests  # noqa: E402

WARDROBE = os.path.join(HERE, "wardrobe")
PRESETS = os.path.join(HERE, "presets")
REPO = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
# The commit the outfits are read from when their folders are gone.
SOURCE_COMMIT = "828bc7c99"

# build.py's cover rules (`cloth_over`, `write_cover`).
CLOTH_REACH, CLOTH_BELOW = 0.10, 0.005
CLOTH_GAIN, CLOTH_LEAST, CLOTH_MOST = 1.0, 0.003, 0.040
COVER_GROW, COVER_PAST = 1, 12
# Skin this near the cloth of a piece worn under another is hidden by
# neither: on another frame the inner piece's edge may be what covers it.
INNER_EDGE = 0.01
# The order things are worn in, after the layer (`avatar`'s wearing order).
SLOT_RANK = {"underwear": 0, "shoes": 1, "bottom": 2, "top": 3, "outerwear": 4}

# Each outfit: (folder, preset label, preset order, pieces). A piece is
# (ID suffix, label, slot, layer, which cloth). Which cloth: the
# outfit's separate pieces of cloth by size, largest first (`("parts",
# [0, 2])`), or its texture islands by where they are in the texture
# (`("islands", (u from, u to))`, the islands whose middle is in that
# span). A piece of `None` label is the same as one kept from another
# outfit, given by its full ID: the outfit's preset wears that one.
OUTFITS = [
    ("male_casualsuit01", "Navy shirt and dark jeans", 10, [
        ("shirt", "Navy shirt, tucked in", "top", 0, ("islands_except", (0.35, 0.71))),
        ("jeans", "Dark jeans and belt", "bottom", 1, ("islands", (0.35, 0.71))),
    ]),
    ("male_casualsuit03", "Striped shirt and jeans", 30, [
        ("shirt", "Striped shirt", "top", 1, ("parts", [0])),
        ("jeans", "Blue jeans", "bottom", 1, ("parts", [1])),
    ]),
    ("male_casualsuit02", "Long-sleeved top and jeans", 20, [
        ("top", "Blue long-sleeved top", "top", 1, ("parts", [0])),
        ("makehuman/male-casualsuit03-jeans", None, "bottom", 1, ("parts", [1])),
    ]),
    ("male_casualsuit04", "Layered T-shirt and jeans", 40, [
        ("tshirt", "Layered T-shirt", "top", 1, ("parts", [1])),
        ("makehuman/male-casualsuit03-jeans", None, "bottom", 1, ("parts", [0])),
    ]),
    ("male_casualsuit05", "Jacket and jeans", 50, [
        ("jacket", "Jacket over a striped shirt", "top", 1, ("parts", [0, 2, 3])),
        ("makehuman/male-casualsuit03-jeans", None, "bottom", 1, ("parts", [1])),
    ]),
    ("male_casualsuit06", "Grey T-shirt and jeans", 60, [
        ("tshirt", "Grey T-shirt", "top", 1, ("parts", [0])),
        ("makehuman/male-casualsuit03-jeans", None, "bottom", 1, ("parts", [1])),
    ]),
    ("male_elegantsuit01", "Suit and tie", 70, [
        ("jacket", "Suit jacket and tie", "top", 1, ("parts", [0])),
        ("trousers", "Suit trousers", "bottom", 1, ("parts", [1])),
    ]),
    # The work suit's bib overalls are worn over a top (layer 2, a bottom
    # worn over the tops of layer 1), so its cover hides the top under
    # the bib. Its own shirt is only the part the bib leaves showing, so
    # it isn't kept: the preset wears MakeHuman's white T-shirt.
    ("male_worksuit01", "Overalls and T-shirt", 80, [
        ("overalls", "Bib overalls", "bottom", 2, ("parts", [0, 2, 3, 4, 5])),
        ("makehuman/crude-male-shirt", None, "top", 1, None),
    ]),
    ("female_casualsuit01", "T-shirt and jeans", 110, [
        ("tshirt", "Blue T-shirt", "top", 1, ("parts", [0])),
        ("jeans", "Blue jeans", "bottom", 1, ("parts", [1])),
    ]),
    ("female_casualsuit02", "T-shirt and jean shorts", 120, [
        ("makehuman/female-casualsuit01-tshirt", None, "top", 1, ("parts", [0])),
        ("shorts", "Faded jean shorts", "bottom", 1, ("parts", [1, 2])),
    ]),
    ("female_elegantsuit01", "Blouse and skirt", 130, [
        ("blouse", "Striped blouse", "top", 1, ("parts", [0])),
        ("skirt", "Grey pencil skirt", "bottom", 1, ("parts", [1])),
    ]),
    ("female_sportsuit01", "Crop top and leggings", 140, [
        ("top", "Blue crop top", "top", 1, ("parts", [0])),
        ("leggings", "Black leggings", "bottom", 1, ("parts", [1])),
    ]),
]
# What each outfit's preset wears besides its pieces: shoes, so a picked
# outfit is a whole look (the body type's underwear is always worn).
PRESET_SHOES = {"masculine": "makehuman/shoes01", "feminine": "makehuman/shoes04"}
ELEGANT_SHOES = "makehuman/shoes04"

COMPONENT = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def accessor(g, index):
    """An accessor's values as an array (one row per element)."""
    a = g.json["accessors"][index]
    kind, width = np.dtype(COMPONENT[a["componentType"]]), WIDTH[a["type"]]
    if "bufferView" in a:
        out = read_view(g, a["bufferView"], a.get("byteOffset", 0), a["count"], kind, width)
    else:  # no data: all zeros, or only the sparse values below
        out = np.zeros((a["count"], width), dtype=kind)
    sparse = a.get("sparse")
    if sparse:
        at = read_view(g, sparse["indices"]["bufferView"], sparse["indices"].get("byteOffset", 0),
                       sparse["count"], np.dtype(COMPONENT[sparse["indices"]["componentType"]]), 1)[:, 0]
        out[at] = read_view(g, sparse["values"]["bufferView"], sparse["values"].get("byteOffset", 0),
                            sparse["count"], kind, width)
    return out if width > 1 else out[:, 0]


def read_view(g, view_index, offset, count, kind, width):
    view = g.json["bufferViews"][view_index]
    start = view.get("byteOffset", 0) + offset
    stride = view.get("byteStride", kind.itemsize * width)
    rows = np.frombuffer(g.bin, dtype=np.uint8, count=stride * (count - 1) + kind.itemsize * width, offset=start)
    rows = np.lib.stride_tricks.as_strided(rows, (count, kind.itemsize * width), (stride, 1))
    return rows.copy().view(kind).reshape(count, width)


def add_accessor(g, values, like):
    """Appends `values` as a new accessor shaped like accessor `like`;
    returns its index."""
    old = g.json["accessors"][like]
    values = np.ascontiguousarray(values.astype(COMPONENT[old["componentType"]]))
    g.bin += b"\0" * (-len(g.bin) % 4)
    view = {"buffer": 0, "byteOffset": len(g.bin), "byteLength": values.nbytes}
    target = g.json["bufferViews"][old["bufferView"]].get("target") if "bufferView" in old else None
    if target is not None:
        view["target"] = target
    g.bin += values.tobytes()
    g.json["bufferViews"].append(view)
    new = {"bufferView": len(g.json["bufferViews"]) - 1, "componentType": old["componentType"],
           "count": int(len(values)), "type": old["type"]}
    if old.get("normalized"):
        new["normalized"] = True
    if "min" in old:
        rows = values.reshape(len(values), -1)
        new["min"] = [float(x) for x in rows.min(0)]
        new["max"] = [float(x) for x in rows.max(0)]
    g.json["accessors"].append(new)
    return len(g.json["accessors"]) - 1


def add_sparse(g, values, like):
    """As `add_accessor`, for a shape: only the rows that move are stored
    (a sparse accessor over zeros), as Blender's exporter writes them."""
    moving = np.nonzero(np.abs(values).max(1) > 0)[0]
    old = g.json["accessors"][like]
    if not len(moving):  # moves nothing: no data at all (`assets::model::read_gltf`)
        g.json["accessors"].append({"componentType": old["componentType"], "count": int(len(values)),
                                    "type": old["type"]})
        return len(g.json["accessors"]) - 1
    if len(moving) > 0.6 * len(values):  # the indices would cost more than the zeros
        return add_accessor(g, values, like)
    rows = np.ascontiguousarray(values[moving].astype(COMPONENT[old["componentType"]]))
    at = np.ascontiguousarray(moving.astype(np.uint32))
    views = []
    for data in (at, rows):
        g.bin += b"\0" * (-len(g.bin) % 4)
        g.json["bufferViews"].append({"buffer": 0, "byteOffset": len(g.bin), "byteLength": data.nbytes})
        g.bin += data.tobytes()
        views.append(len(g.json["bufferViews"]) - 1)
    new = {"componentType": old["componentType"], "count": int(len(values)), "type": old["type"],
           "sparse": {"count": int(len(moving)),
                      "indices": {"bufferView": views[0], "componentType": 5125},
                      "values": {"bufferView": views[1]}}}
    if "min" in old:
        new["min"] = [float(x) for x in values.min(0)]
        new["max"] = [float(x) for x in values.max(0)]
    g.json["accessors"].append(new)
    return len(g.json["accessors"]) - 1


def parts_of(points, faces):
    """Each corner's separate piece of cloth (corners at one place welded),
    numbered by size, largest first."""
    _, welded = np.unique(np.round(points, 5), axis=0, return_inverse=True)
    welded = welded.ravel()
    parent = np.arange(welded.max() + 1)

    def root(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    for a, b, c in welded[faces]:
        ra = root(a)
        parent[root(b)] = ra
        parent[root(c)] = ra
    roots = np.array([root(x) for x in welded])
    names, counts = np.unique(roots, return_counts=True)
    order = {name: rank for rank, name in enumerate(names[np.argsort(-counts, kind="stable")])}
    return np.array([order[r] for r in roots])


def islands_of(faces, count):
    """Each corner's texture island (corners joined by faces, unwelded)."""
    parent = np.arange(count)

    def root(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    for a, b, c in faces:
        ra = root(a)
        parent[root(b)] = ra
        parent[root(c)] = ra
    return np.array([root(x) for x in range(count)])


def chosen(which, points, faces, uvs):
    """The corners of the piece `which` picks."""
    how, arg = which
    if how == "parts":
        return np.isin(parts_of(points, faces), arg)
    island = islands_of(faces, len(points))
    inside = np.zeros(len(points), dtype=bool)
    for root in np.unique(island):
        mine = island == root
        middle = uvs[mine, 0].mean()
        inside[mine] = arg[0] <= middle <= arg[1]
    return inside if how == "islands" else ~inside


class Body:
    """The human base's body at rest, from `HumanParts.glb`: its corners
    (welded where they share a place, for the lines out of the skin),
    faces and texture coordinates."""

    def __init__(self):
        g = glb.Glb(os.path.join(HERE, "HumanParts.glb"))
        node = g.json["nodes"][g.node_named("Body")]
        primitive = g.json["meshes"][node["mesh"]]["primitives"][0]
        self.corners = accessor(g, primitive["attributes"]["POSITION"]).astype(np.float64)
        self.uvs = accessor(g, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
        # The region map in the second texture coordinates: (index + 0.5) / 16.
        self.faces = accessor(g, primitive["indices"]).reshape(-1, 3).astype(np.int64)
        self.points, weld = np.unique(np.round(self.corners, 6), axis=0, return_inverse=True)
        self.weld = weld.ravel()
        welded = self.weld[self.faces]
        cross = np.cross(self.points[welded[:, 1]] - self.points[welded[:, 0]],
                         self.points[welded[:, 2]] - self.points[welded[:, 0]])
        normals = np.zeros_like(self.points)
        for k in range(3):
            np.add.at(normals, welded[:, k], cross)
        self.normals = normals / np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)


def first_hits(starts, direction, reach, triangles):
    """How far along each line (start, direction) it meets a triangle
    within `reach`; infinity where it meets none. The lines are taken in
    blocks of space, each against the triangles near it."""
    out = np.full(len(starts), np.inf)
    low, high = triangles.min(1), triangles.max(1)
    cell = 0.08
    keys = np.floor(starts / cell).astype(np.int64)
    blocks, block_of = np.unique(keys, axis=0, return_inverse=True)
    block_of = block_of.ravel()
    for b in range(len(blocks)):
        rays = np.nonzero(block_of == b)[0]
        near = np.nonzero(np.all(high >= blocks[b] * cell - reach, axis=1)
                          & np.all(low <= (blocks[b] + 1) * cell + reach, axis=1))[0]
        if not len(near):
            continue
        o, d = starts[rays][:, None, :], direction[rays][:, None, :]
        v0 = triangles[near, 0][None]
        e1, e2 = triangles[near, 1][None] - v0, triangles[near, 2][None] - v0
        p = np.cross(d, e2)
        det = (e1 * p).sum(-1)
        ok = np.abs(det) > 1e-12
        inverse = np.where(ok, 1 / np.where(ok, det, 1), 0)
        s = o - v0
        u = (s * p).sum(-1) * inverse
        q = np.cross(s, e1)
        v = (d * q).sum(-1) * inverse
        t = (e2 * q).sum(-1) * inverse
        hit = ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (t >= 0) & (t <= reach)
        out[rays] = np.where(hit, t, np.inf).min(1)
    return out


def nearest(a, b):
    """Each point of `a`'s distance to the nearest of `b`."""
    out = np.full(len(a), np.inf)
    if len(b):
        for s in range(0, len(a), 2048):
            out[s:s + 2048] = np.sqrt(((a[s:s + 2048, None, :] - b[None, :, :]) ** 2).sum(-1).min(1))
    return out


def cloth_over(body, points, faces):
    """`build.cloth_over` on the body's welded points: (covered, clear)."""
    hit = first_hits(body.points - body.normals * CLOTH_BELOW, body.normals, CLOTH_REACH + CLOTH_BELOW,
                     points[faces].astype(np.float64))
    covered = np.isfinite(hit)
    off = np.maximum(np.where(covered, hit, 0) - CLOTH_BELOW, 0)
    clear = covered.copy()
    under = np.nonzero(covered)[0]
    if len(under) and (~covered).any():
        setback = np.clip(CLOTH_GAIN * off[under], CLOTH_LEAST, CLOTH_MOST)
        clear[under] = nearest(body.points[under], body.points[~covered]) > setback
    return covered, clear


def red_faces_of(body, red):
    """The body faces an outfit's cover hides: red at each face's middle,
    as the engine reads it."""
    lit = np.asarray(red) > 127
    size = lit.shape[0]
    middle = body.uvs[body.faces].mean(1)
    x = np.clip((middle[:, 0] * size).astype(int), 0, size - 1)
    y = np.clip((middle[:, 1] * size).astype(int), 0, size - 1)
    return lit[y, x]


def write_cover(path, body, red_faces, under, whole=None, size=1024):
    """`build.write_cover` over the body's own texture coordinates (a
    glTF's run top to bottom, as the image does)."""
    red, green, blue, skin = (Image.new("L", (size, size), 0) for _ in range(4))
    draws = [ImageDraw.Draw(image) for image in (red, green, blue, skin)]
    for index, face in enumerate(body.faces):
        at = [(body.uvs[c, 0] * size, body.uvs[c, 1] * size) for c in face]
        draws[3].polygon(at, fill=255, outline=255)
        if red_faces[index]:
            draws[0].polygon(at, fill=255)
        beneath = under[face].all()
        if beneath:
            draws[1].polygon(at, fill=255, outline=255)
        if beneath if whole is None else whole[index]:
            draws[2].polygon(at, fill=255, outline=255)
    near = ImageFilter.MaxFilter(2 * COVER_GROW + 1)
    far = ImageFilter.MaxFilter(2 * COVER_PAST + 1)
    no_skin = ImageChops.invert(skin)

    def grown(channel):
        return ImageChops.lighter(channel.filter(near), ImageChops.multiply(channel.filter(far), no_skin))

    Image.merge("RGB", (red, grown(green), grown(blue))).save(path, optimize=True)


def cover_of(body, points, faces, hidden, bottom, keep=None):
    """(under, whole) for `write_cover`, as `build.cloth_cover` makes them
    with `hidden` (the corners of the faces the piece hides) as the
    clothes file's hidden corners, except that a bottom's blue (where a
    top tucked into it is left out whole) keeps the setback from its
    edges at the hips too: a piece's body shapes aren't the top's, and on
    a heavy body the top's cloth is what covers the skin just below the
    bottom's waistband. Cloth beneath is kept where `keep` is set."""
    _, clear = cloth_over(body, points, faces)
    clear = clear[body.weld]
    if keep is not None:
        clear &= ~keep
    clear |= hidden
    if not bottom:
        return clear, None
    return clear, clear[body.faces].all(1)


def corners_of(body, faces):
    """The corners of the body faces `faces` (a mask)."""
    hidden = np.zeros(len(body.corners), dtype=bool)
    for k in range(3):
        hidden[body.faces[faces, k]] = True
    return hidden


def object_name(item_id):
    return "".join(part.capitalize() for part in item_id.split("/")[-1].replace("_", "-").split("-"))


def source_files(folder):
    """{file name: bytes} of an outfit's folder: on disk, or from git."""
    path = os.path.join(WARDROBE, folder)
    if os.path.isdir(path):
        return {name: open(os.path.join(path, name), "rb").read() for name in os.listdir(path)}
    rel = os.path.relpath(path, REPO).replace(os.sep, "/")
    names = subprocess.run(["git", "-C", REPO, "ls-tree", "--name-only", f"{SOURCE_COMMIT}:{rel}"],
                           check=True, capture_output=True, text=True).stdout.split()
    return {name: subprocess.run(["git", "-C", REPO, "show", f"{SOURCE_COMMIT}:{rel}/{name}"],
                                 check=True, capture_output=True).stdout for name in names}


def write_piece(body, files, outfit, piece_id, label, slot, layer, which, replaces, beside):
    """Writes the piece's folder; returns its item ID."""
    glb_name = next(n for n in files if n.endswith(".glb"))
    item = json.loads(next(files[n] for n in files if n.endswith(".item.json")))
    cover = Image.open(io.BytesIO(next(files[n] for n in files if n.endswith(".cover.png")))).convert("RGB")
    scratch = os.path.join(WARDROBE, ".split.glb")
    with open(scratch, "wb") as f:
        f.write(files[glb_name])
    g = glb.Glb(scratch)
    os.remove(scratch)
    mesh = g.json["meshes"][0]
    primitive = mesh["primitives"][0]
    attributes = primitive["attributes"]
    points = accessor(g, attributes["POSITION"])
    faces = accessor(g, primitive["indices"]).reshape(-1, 3)
    uvs = accessor(g, attributes["TEXCOORD_0"])
    keep = chosen(which, points, faces, uvs)
    # The outfit's other pieces, and which of them are worn under this one.
    order = (layer, SLOT_RANK[slot])
    beside = [(chosen(w, points, faces, uvs), (l, SLOT_RANK[s]) < order) for s, l, w in beside]
    # A part of the outfit no piece keeps (the work suit's shirt, worn as
    # a garment of its own) is beside it too, though never under it.
    dropped = ~keep
    for mask, _ in beside:
        dropped &= ~mask
    if dropped.any():
        beside.append((dropped, False))
    kept_faces = faces[keep[faces].all(1)]
    new_index = np.full(len(points), -1)
    new_index[keep] = np.arange(keep.sum())
    name = object_name(piece_id)

    # The piece's own corners and faces, every attribute and shape.
    primitive["attributes"] = {k: add_accessor(g, accessor(g, v)[keep], v) for k, v in attributes.items()}
    primitive["indices"] = add_accessor(g, new_index[kept_faces].ravel(), primitive["indices"])
    names = mesh["extras"]["targetNames"]
    moving = []
    for k, target in enumerate(primitive["targets"]):
        if np.abs(accessor(g, target["POSITION"])[keep]).max() > 1e-6:
            moving.append(k)
    primitive["targets"] = [{a: add_sparse(g, accessor(g, v)[keep], v)
                             for a, v in primitive["targets"][k].items()} for k in moving]
    mesh["extras"]["targetNames"] = [names[k] for k in moving]
    mesh["weights"] = [0.0] * len(moving)
    mesh["name"] = name
    g.json["nodes"][g.mesh_nodes()[0]]["name"] = name

    folder_name = piece_id.split("/")[-1]
    folder = os.path.join(WARDROBE, folder_name)
    os.makedirs(folder, exist_ok=True)
    g.write(os.path.join(folder, name + ".glb"))

    # Its cover: the outfit's red where it is over that skin, and its
    # own green and blue.
    outfit_red = red_faces_of(body, cover.split()[0])
    piece_points = points[keep].astype(np.float64)
    red = outfit_red.copy()
    if red.any():
        # The outfit's hidden skin, shared out. A face is the piece's to
        # hide where its cloth is over the face's corners, or some of them
        # (at the line where two pieces meet, where no other is over all
        # of them), and no piece worn under it is over any; and, where no
        # piece is over any of the face's corners (skin deep in a fold),
        # where it is the nearest part of the outfit. So the
        # pieces together hide what the outfit did, each alone hides only
        # skin it is over or beside, and an outer piece's green (at least
        # its red) leaves the inner piece's edge where it was.
        # 2026-12-24, the fit gate: given by nearness alone, a T-shirt's
        # hidden faces cut the jeans' waistband under its hem (holes at the
        # hips, 8 mm, on the feminine frame, where the hem rides higher);
        # given to the piece over more corners, the navy jeans alone hid a
        # strip 25 mm deep above their waist.
        def corners_over(chosen):
            index = np.full(len(points), -1)
            index[chosen] = np.arange(chosen.sum())
            covered, clear = cloth_over(body, points[chosen].astype(np.float64),
                                        index[faces[chosen[faces].all(1)]])
            return (covered[body.weld][body.faces].sum(1),
                    clear[body.weld][body.faces].all(1))
        hid = np.nonzero(red)[0]
        none = np.zeros(len(hid), bool)
        mine, well = (part[hid] for part in corners_over(keep))
        theirs = [(corners_over(mask)[0][hid], inner) for mask, inner in beside]
        inner_touch = np.any([c > 0 for c, inner in theirs if inner] or [none], axis=0)
        middles = body.corners[body.faces[hid]].mean(1)
        # Nor where a piece worn under it comes this close: its edge.
        for mask, inner in beside:
            if inner and mask.any():
                inner_touch |= nearest(middles, points[mask].astype(np.float64)) < INNER_EDGE
        other_full = np.any([c == 3 for c, _ in theirs] or [none], axis=0)
        any_other = np.any([c > 0 for c, _ in theirs] or [none], axis=0)
        rest = points[~keep].astype(np.float64)
        nearer = (nearest(middles, piece_points) <= nearest(middles, rest)) if len(rest) else ~none
        over = (mine == 3) | ((mine > 0) & ~other_full)
        deep = (mine == 0) & ~any_other & nearer
        red[hid] = (well | over) & ~inner_touch | deep
    # Nor does its green cut the pieces worn under it where they are over
    # the skin: on the feminine frame a T-shirt's hem rides higher than on
    # the body the covers are worked out on, and the jeans' waistband it
    # had cut left the hip bare. A bottom still cuts the top tucked into
    # it, and what other garments put under a piece is cut as before.
    inner = np.zeros(len(body.corners), bool)
    for mask, under_it in beside:
        if under_it:
            index = np.full(len(points), -1)
            index[mask] = np.arange(mask.sum())
            covered, _ = cloth_over(body, points[mask].astype(np.float64), index[faces[mask[faces].all(1)]])
            inner |= covered[body.weld]
    under, whole = cover_of(body, piece_points, new_index[kept_faces], corners_of(body, red),
                            bottom=slot == "bottom", keep=None if slot == "bottom" else inner)
    write_cover(os.path.join(folder, name + ".cover.png"), body, red, under, whole)

    follows = set(mesh["extras"]["targetNames"])
    item.update({
        "id": piece_id,
        "label": label,
        "kind": "garment",
        "slot": slot,
        "layer": layer,
        "model": {"file": name + ".glb", "object": f"{manifests.ARMATURE}/{name}"},
        "cover_map": name + ".cover.png",
        "materials": [{"name": m["name"], "shading": m["shading"]} for m in item["materials"]],
        "fit": {"method": "shapes", "follows": sorted(set(item["fit"]["follows"]) & follows)},
    })
    item.pop("also_fills", None)
    item.pop("thumbnail", None)  # The pack's picture is of the whole outfit.
    item["about"] = f"From MakeHuman's outfit \"{outfit}\"; worn with anything."
    item["replaces"] = sorted(set(replaces) | set(manifests.STAND_INS.get(piece_id, ())))
    with open(os.path.join(folder, name + ".item.json"), "w", newline="\n") as f:
        json.dump(item, f, indent=2)
        f.write("\n")
    return item


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--only", help="an outfit folder")
    args = parser.parse_args()
    body = Body()
    # Which outfits each kept piece stands in for.
    replaces = {}
    for folder, _, _, pieces in OUTFITS:
        old = "makehuman/" + folder.replace("_", "-")
        for suffix, label, *_ in pieces:
            piece_id = suffix if label is None else f"{old}-{suffix}"
            replaces.setdefault(piece_id, set()).add(old)
    written = {}
    for folder, preset_label, order, pieces in OUTFITS:
        if args.only and folder != args.only:
            continue
        files = source_files(folder)
        outfit = json.loads(next(files[n] for n in files if n.endswith(".item.json")))
        worn = []
        for suffix, label, slot, layer, which in pieces:
            if label is None:
                worn.append(suffix)
                continue
            piece_id = f"{outfit['id']}-{suffix}"
            beside = [(s, l, w) for _, _, s, l, w in pieces if w is not None and w != which]
            written[piece_id] = write_piece(body, files, outfit["label"], piece_id, label, slot, layer, which,
                                            replaces[piece_id], beside)
            worn.append(piece_id)
            print(f"{folder}: {piece_id} ({label})")
        cut = "feminine" if "feminine" in outfit.get("tags", []) else "masculine"
        shoes = ELEGANT_SHOES if "elegant" in outfit.get("tags", []) else PRESET_SHOES[cut]
        preset = {
            "format_version": 2,
            "name": preset_label,
            "base": manifests.BASE_ID,
            "items": [{"id": i} for i in worn + [shoes]],
            "preset": {
                "id": "axcenity/human-outfit-" + folder.replace("_", "-"),
                "kind": "outfit",
                "about": f"MakeHuman's {preset_label.lower()}, as separate pieces you can mix with others.",
                "tags": [cut],
                "order": order,
            },
        }
        with open(os.path.join(PRESETS, "outfit-" + folder.replace("_", "-") + ".preset.json"), "w",
                  newline="\n") as f:
            json.dump(preset, f, indent=2)
            f.write("\n")
        shutil.rmtree(os.path.join(WARDROBE, folder), ignore_errors=True)
    if not args.only:
        records(written)


def records(written):
    """The wardrobe's `CREDITS.md` and `wardrobe.report.json` with each
    outfit's line in place of its pieces' (same author, licence and pack)."""
    by_outfit = {}
    for item in written.values():
        for old in item["replaces"]:
            by_outfit.setdefault(old, []).append(item)
    credits = os.path.join(WARDROBE, "CREDITS.md")
    lines, done = [], set()
    for line in open(credits, encoding="utf-8").read().splitlines():
        old = next((o for o in by_outfit if f"(`{o}`)" in line), None)
        if old is None:
            lines.append(line)
            continue
        _, _, author, licence, pack, _ = line.split("|")
        for item in sorted(by_outfit[old], key=lambda i: i["id"]):
            if item["id"] not in done:
                done.add(item["id"])
                lines.append(f"| {item['label']} (`{item['id']}`) |{author}|{licence}|{pack}|")
    table = [i for i, line in enumerate(lines) if line.startswith("| ") and "`" in line]
    rows = sorted(lines[table[0]:table[-1] + 1], key=lambda line: line.split("`")[1])
    lines[table[0]:table[-1] + 1] = rows
    with open(credits, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    path = os.path.join(WARDROBE, "wardrobe.report.json")
    with open(path, encoding="utf-8") as f:
        report = json.load(f)
    taken, done = [], set()
    for entry in report["taken"]:
        if entry["id"] not in by_outfit:
            taken.append(entry)
            continue
        for item in sorted(by_outfit[entry["id"]], key=lambda i: i["id"]):
            if item["id"] not in done:
                done.add(item["id"])
                taken.append(dict(entry, id=item["id"], label=item["label"], slot=item["slot"],
                                  split_from=entry["id"]))
    report["taken"] = taken
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(report, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
