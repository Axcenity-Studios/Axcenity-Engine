"""Darkens the inside of the mouth in the human base's skins, deeper in
being darker.

MakeHuman's skins paint the whole inside of the mouth (the cheeks' inner
walls, the gums' sides and the palate: one piece of the body's texture of
its own) the bright pink of the lips, about 208, 103, 91 on the light
skins. A real mouth's inside is a hollow the light hardly reaches. The
engine doesn't shade such a small hollow by itself, so in a wide smile
the wall of the cheek beyond the side teeth (Laughing, Excited) and the
top of each corner (Happy) caught the studio's front light as a flat pink
patch where a photograph shows a dark gap.

`shaded` multiplies each texel of that piece by how far it lies from the
lips' inner edge, along the skin (`NEAR`, `FAR`, `DEEP`). The lips' wet
inner side, seen when the mouth opens, keeps its colour; from `FAR` on,
the paint keeps `DEEP` of it. `field` finds the piece and those distances
from the base model: the piece of the body's texture that holds the
skin deepest behind the teeth, and its edge where the lips join it.
Every MakeHuman skin shares those texture coordinates.

`skins.write` calls `shaded` on every skin it writes. Run as a script,
this shades the model file's own colour map in `HumanParts.glb` (the
default character's skin, drawn until a character's skin is read, and the
one the Blender previews draw) and marks the armature
(`extras.axcenity_mouth_inside`); it refuses a file it has changed:

    python mouth_inside.py            (no Blender needed)
    python mouth_inside.py --check
    python mouth_inside.py --skins    (the skins/ images, once: it
                                       refuses images already shaded)

Run it after `build.py` and before `default_model.py`.
"""

import argparse
import io
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

PARTS = "HumanParts.glb"
MARK, VERSION = "axcenity_mouth_inside", 1
#: Along the skin from the lips' inner edge (metres): the paint keeps its
#: colour to `NEAR`, and keeps `DEEP` of it (sRGB levels) from `FAR` on.
#: The wall beyond the side teeth that shows in a wide smile lies 8 to
#: 24 mm in.
NEAR, FAR, DEEP = 0.003, 0.012, 0.35
#: A skin whose deep inside is already this much darker than its paint
#: by the lips has been shaded.
SHADED_BELOW = 0.6


def body(model):
    """The Body mesh's (points, texture coordinates, triangles)."""
    from refine import read

    for index in model.mesh_nodes():
        node = model.json["nodes"][index]
        if node["name"] == "Body":
            primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
            attributes = primitive["attributes"]
            return (read(model, attributes["POSITION"]).astype(np.float64),
                    read(model, attributes["TEXCOORD_0"]).astype(np.float64),
                    read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64))
    raise SystemExit(f"{PARTS} has no Body")


def teeth_box(model):
    """The teeth's lowest and highest corners (metres)."""
    from refine import read

    for index in model.mesh_nodes():
        node = model.json["nodes"][index]
        if node["name"] == "Teeth":
            primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
            points = read(model, primitive["attributes"]["POSITION"])
            return points.min(0), points.max(0)
    raise SystemExit(f"{PARTS} has no Teeth")


def field(model, size):
    """Each texel's distance along the skin from the lips' inner edge
    (metres), at `size` texels a side, on the mouth's inside; -1
    elsewhere."""
    import scipy.sparse as sparse
    from scipy.sparse import csgraph
    from scipy.spatial import cKDTree

    points, uvs, triangles = body(model)
    count = len(points)
    edges = np.sort(np.concatenate([triangles[:, [0, 1]], triangles[:, [1, 2]], triangles[:, [2, 0]]]), 1)
    graph = sparse.coo_matrix((np.ones(len(edges)), (edges[:, 0], edges[:, 1])), shape=(count, count))
    # The texture's seams split the corners, so each piece of the texture
    # is a piece of the mesh. The mouth's inside is the one holding the
    # skin deepest behind the teeth, near the middle.
    _, piece = csgraph.connected_components(graph, directed=False)
    low, high = teeth_box(model)
    deep = ((np.abs(points[:, 0]) < 0.01) & (points[:, 2] < low[2] + 0.01)
            & (points[:, 1] > low[1]) & (points[:, 1] < high[1]))
    if not deep.any():
        raise SystemExit("no skin behind the teeth: is this the human base?")
    inside = piece == np.bincount(piece[deep]).argmax()
    faces = triangles[inside[triangles].all(1)]
    sides = np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1)
    sides, uses = np.unique(sides, axis=0, return_counts=True)
    # Its edge: the open one at the throat, and the lips' inner edge,
    # where each corner lies on one of the lips' own.
    rim = np.unique(sides[uses == 1].ravel())
    away, _ = cKDTree(points[~inside]).query(points[rim])
    lips = rim[away < 1e-4]
    lengths = np.linalg.norm(points[sides[:, 0]] - points[sides[:, 1]], axis=1)
    weights = sparse.coo_matrix((lengths, (sides[:, 0], sides[:, 1])), shape=(count, count))
    along = csgraph.dijkstra(weights, directed=False, indices=lips, min_only=True)
    out = np.full((size, size), -1.0)
    at = uvs * size
    for a, b, c in faces:
        pa, pb, pc = at[a], at[b], at[c]
        x0, y0 = np.floor(np.minimum(np.minimum(pa, pb), pc)).astype(int)
        x1, y1 = np.ceil(np.maximum(np.maximum(pa, pb), pc)).astype(int)
        x0, y0, x1, y1 = max(x0, 0), max(y0, 0), min(x1, size - 1), min(y1, size - 1)
        frame = np.array([pb - pa, pc - pa]).T
        if x1 < x0 or y1 < y0 or abs(np.linalg.det(frame)) < 1e-12:
            continue
        ys, xs = np.mgrid[y0:y1 + 1, x0:x1 + 1]
        texel = np.stack([xs.ravel() + 0.5, ys.ravel() + 0.5], 1)
        local = np.linalg.solve(frame, (texel - pa).T).T
        share = np.c_[1 - local.sum(1), local]
        # A texel just past a triangle's side still takes it, so the
        # piece's edge has no unshaded line.
        hit = (share >= -0.02).all(1)
        out[ys.ravel()[hit], xs.ravel()[hit]] = share[hit] @ along[[a, b, c]]
    return out


def kept(distances):
    """The share of the paint kept at each distance (1 off the inside)."""
    t = np.clip((distances - NEAR) / (FAR - NEAR), 0.0, 1.0)
    t = t * t * (3 - 2 * t)
    return np.where(distances < 0, 1.0, 1.0 - t * (1.0 - DEEP))


def shaded(image, distances):
    """`image` (a skin, RGB) with the inside of its mouth darkened by
    `distances` (from `field`, at the image's size)."""
    pixels = np.asarray(image.convert("RGB")).astype(np.float32)
    if distances.shape != pixels.shape[:2]:
        raise ValueError(f"the field is {distances.shape}, the skin {pixels.shape[:2]}")
    pixels *= kept(distances)[..., None].astype(np.float32)
    return Image.fromarray(np.clip(pixels + 0.5, 0, 255).astype(np.uint8))


def is_shaded(image, distances):
    """Whether `image`'s deep inside is already much darker than its
    paint by the lips."""
    light = np.asarray(image.convert("L")).astype(np.float32)
    near = light[(distances >= 0) & (distances < NEAR)]
    deep = light[distances >= FAR]
    return bool(near.size and deep.size and np.median(deep) < SHADED_BELOW * np.median(near))


def body_image(model):
    """The image record of the Body's colour map."""
    for index in model.mesh_nodes():
        node = model.json["nodes"][index]
        if node["name"] == "Body":
            primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
            material = model.json["materials"][primitive["material"]]
            texture = material["pbrMetallicRoughness"]["baseColorTexture"]["index"]
            return model.json["images"][model.json["textures"][texture]["source"]]
    raise SystemExit(f"{PARTS} has no Body")


def main():
    from glb import Glb
    from refine import Writer, armature

    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail if the mouth's inside isn't darkened yet")
    parser.add_argument("--skins", action="store_true", help="darken the skins/ images instead, once")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    model = Glb(path)
    done = (armature(model).get("extras") or {}).get(MARK, 0)
    if args.check:
        if done != VERSION:
            print(f"{PARTS} has mouth inside version {done}, not {VERSION}")
        raise SystemExit(0 if done == VERSION else 1)
    if args.skins:
        folder = os.path.join(args.folder, "skins")
        fields = {}
        for name in sorted(os.listdir(folder)):
            if not name.endswith(".jpg"):
                continue
            skin = Image.open(os.path.join(folder, name)).convert("RGB")
            if skin.size[0] not in fields:
                fields[skin.size[0]] = field(model, skin.size[0])
            if is_shaded(skin, fields[skin.size[0]]):
                print(f"mouth inside: {name} is already shaded, left")
                continue
            shaded(skin, fields[skin.size[0]]).save(os.path.join(folder, name), quality=90, optimize=True)
            print(f"mouth inside: {name}")
        return
    if done:
        raise SystemExit(f"{PARTS} already has the mouth's inside darkened (version {done}): build it again first")
    image = body_image(model)
    skin = Image.open(io.BytesIO(model.view(image["bufferView"]))).convert("RGB")
    out = io.BytesIO()
    shaded(skin, field(model, skin.size[0])).save(out, "JPEG", quality=92)
    writer = Writer(model)
    image["bufferView"] = writer._view(out.getvalue())
    image["mimeType"] = "image/jpeg"
    writer.done()
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(path)
    print(f"mouth inside: darkened to {DEEP} of its paint from {FAR * 1000:.0f} mm in")


if __name__ == "__main__":
    main()
