"""Lengthens a top whose hem stops above the trousers, so it reaches down
into them.

MakeHuman's tucked T-shirt (`t-shirt_basic_tucked`) is cut off at the
belt line: in its file its hem is at 1.03 m, above the waistband of every
pair of men's trousers here (the dark jeans' at 1.01 m). Worn, it showed
a band of bare skin 3.5 to 5.7 cm deep right round the waist on the slim,
average and heavy men, standing and mid-stride (2026-12-29). A top worn
under a bottom is tucked into it (the bottom's cover map hides what it
covers, `avatar` `tucked_into`), so a longer hem goes into the trousers
and the shirt meets them.

The navy shirt (`male-casualsuit01-shirt`, "Navy shirt, tucked in")
meets its own dark jeans, but over the light jeans
(`male-casualsuit03-jeans`), which sit lower, it left a strip of skin
1 to 2 cm deep at the front, most mid-stride; 5 cm more closes it.

For each garment it lists (`ITEMS`), each corner of the torso (not the
sleeves: corners with any weight on an arm bone stay) slides down over
the body by `LONGER` at the hem, eased out to none `FADE` above it, and
keeps how far it stood off the skin, and `OUT` more at the hem. A moved corner takes its skinning
weights, its place on the skin (`_AXCENITY_SKIN_UV`) and its build
shapes from the skin under its new place, in the share it moved by
(its builds keep their own difference from the skin's in the rest), and
the body's slider shapes are carried again (`wardrobe_shapes.carry`).
Texture coordinates and normals stay, so the knit stretches down the
lowest `FADE`.

    python -I hem_length.py            (no Blender needed)
    python -I hem_length.py --check

It rewrites each garment's file in place and marks its mesh
(`extras.axcenity_hem_length`), so a second run changes nothing. Run it
after `wardrobe_shapes.py` and `hem_slide.py` and before
`garment_room.py`, then `../shipped_versions.py`.
"""

import argparse
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import wardrobe_shapes  # noqa: E402
from glb import Glb  # noqa: E402
from knuckles import File  # noqa: E402
from refine import read  # noqa: E402

#: Each garment and how far its hem comes down (metres) and over what
#: height above it the move eases out.
ITEMS = {"wardrobe/t-shirt_basic_tucked/TShirtBasicTucked.glb": (0.105, 0.24),
         "wardrobe/male-casualsuit01-shirt/MaleCasualsuit01Shirt.glb": (0.05, 0.20)}
#: Garments whose slid corners lie on the skin below a height (metres, on
#: the body as its file is made) instead of as far off it as they were,
#: and without `OUT`, eased back to that over a height above it: (the
#: height, the fade). `garment_room.py` then eases them out to its room.
#: The navy shirt's hem stood 10 to 20 mm off the skin where it slid to,
#: the light jeans' waistband 5 to 6 mm: the shirt lay outside the
#: waistband, and where the jeans hide it (their cover map, which stops a
#: little under their edge) it was cut off in ragged drips over it
#: (2026-12-29). Snug below 1.03 m (the dark jeans' waistband is at 1.00
#: to 1.03 m) it goes in. The tucked T-shirt as snug let the underwear's
#: waistband through it in the stride (the fit gate, 15 mm), so it keeps
#: its looser hem.
SNUG = {"MaleCasualsuit01Shirt.glb": (1.03, 0.04)}
#: How much farther off the skin (metres) the hem stands, eased out with
#: the move: over the hips the underwear's waistband lies under it, and
#: as far off as at the waist the briefs' came through it in the stride
#: (the fit gate, the sports briefs on one body, 18 mm).
OUT = 0.004
#: Corners with any of their weight on these bones (the sleeves) stay.
ARMS = ("Shoulder", "UpperArm", "LowerArm")
#: The shapes a moved corner takes from the skin as well: the frame and
#: the builds (the garment's own, from MakeHuman's clothes file).
BUILDS = ("Frame_", "Masculine_", "Feminine_")
#: How many steps the slide down is made in, each found on the skin again.
ROUNDS = 4
MARK, VERSION = "axcenity_hem_length", 1
SKIN_UV = "_AXCENITY_SKIN_UV"


def smooth(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3.0 - 2.0 * x)


def skin_normals(skin):
    p, f = skin.points, skin.faces
    faces = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
    out = np.zeros_like(p)
    for i in range(3):
        np.add.at(out, f[:, i], faces)
    return out / (np.linalg.norm(out, axis=1, keepdims=True) + 1e-12)


def at(values, corners, weights):
    return (values[corners] * weights[:, :, None]).sum(axis=1)


def slid_down(skin, normals, points, down, out, snug=None):
    """Each point `down` lower over the skin, as far off it as it was and
    `out` farther (on the skin below `snug`'s height, eased back over its
    fade, with no `out` there): its new place, and the skin's triangle and place in it under
    there."""
    corners, weights = skin.bind(points)
    n = at(normals, corners, weights)
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    on = at(skin.points, corners, weights)
    off = ((points - on) * n).sum(axis=1)
    # Down in steps, each back on the skin, so it follows the body's curve.
    for _ in range(ROUNDS):
        corners, weights = skin.bind(on - np.array([0.0, 1.0, 0.0]) * (down / ROUNDS)[:, None])
        on = at(skin.points, corners, weights)
    n = at(normals, corners, weights)
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    if snug is not None:
        line, fade = snug
        loose = smooth((on[:, 1] - line) / fade)
        off, out = off * loose, out * loose
    return on + n * (off + out)[:, None], corners, weights


def lengthen(skin, normals, body, path, longer, fade, check=False):
    """Does it to one garment file: (corners moved, the most, mm), or None
    if it was done."""
    model = File(path)
    if any((mesh.get("extras") or {}).get(MARK, 0) >= VERSION for mesh in model.json["meshes"]):
        return None
    if check:
        return -1
    report = None
    moved_of = {}
    for which, mesh in enumerate(model.json["meshes"]):
        node = next(n for n in model.json["nodes"] if n.get("mesh") == which and "skin" in n)
        bones = [model.json["nodes"][k]["name"] for k in model.json["skins"][node["skin"]]["joints"]]
        own_index = {name: k for k, name in enumerate(bones)}
        primitive = mesh["primitives"][0]
        attributes = primitive["attributes"]
        points = model.read(attributes["POSITION"]).astype(float)
        joints = model.read(attributes["JOINTS_0"]).astype(np.int64)
        weights = model.read(attributes["WEIGHTS_0"]).astype(float)
        scale = weights.sum(axis=1, keepdims=True)
        on_arm = np.zeros(len(points), dtype=bool)
        for k, name in enumerate(bones):
            if any(a in name for a in ARMS):
                on_arm |= ((joints == k) & (weights > 0)).any(axis=1)
        hem = points[~on_arm, 1].min()
        share = np.where(on_arm, 0.0, smooth(1.0 - (points[:, 1] - hem) / fade))
        moving = share > 1e-4
        was = skin.bind(points[moving])
        new, corners, places = slid_down(skin, normals, points[moving], longer * share[moving], OUT * share[moving],
                                         SNUG.get(os.path.basename(path)))
        points[moving] = new
        model.put(attributes["POSITION"], points.astype(np.float32))
        # Weights: the skin's under the new place, in the share moved.
        dense = np.zeros((moving.sum(), len(bones)))
        rows = np.arange(moving.sum())
        for slot in range(joints.shape[1]):
            np.add.at(dense, (rows, joints[moving, slot]), weights[moving, slot] / scale[moving, 0])
        theirs = np.zeros_like(dense)
        for corner in range(3):
            for slot in range(body["joints"].shape[1]):
                names = [body["names"][j] for j in body["joints"][corners[:, corner], slot]]
                cols = np.array([own_index.get(nm, -1) for nm in names])
                w = places[:, corner] * body["weights"][corners[:, corner], slot]
                ok = cols >= 0
                np.add.at(theirs, (rows[ok], cols[ok]), w[ok])
        theirs /= np.maximum(theirs.sum(axis=1, keepdims=True), 1e-12)
        s = share[moving][:, None]
        mixed = (1 - s) * dense + s * theirs
        width = joints.shape[1]
        top = np.argsort(-mixed, axis=1)[:, :width]
        kept = np.take_along_axis(mixed, top, axis=1)
        kept /= np.maximum(kept.sum(axis=1, keepdims=True), 1e-12)
        joints[moving] = top
        weights[moving] = kept * scale[moving]
        model.put(attributes["JOINTS_0"], joints)
        model.put(attributes["WEIGHTS_0"], weights)
        if SKIN_UV in attributes:
            uvs = model.read(attributes[SKIN_UV]).astype(float)
            uvs[moving] = at(body["uvs"], corners, places)
            model.put(attributes[SKIN_UV], uvs.astype(np.float32))
        moved_of[which] = (moving, share, was, (corners, places))
        report = (int(moving.sum()), float(longer * share.max() * 1000))
        mesh.setdefault("extras", {})[MARK] = VERSION
    model.write()
    builds_from_the_skin(skin, path, moved_of)
    follow(path, wardrobe_shapes.carry(skin.carried, path))
    return report


def builds_from_the_skin(skin, path, moved_of):
    """A moved corner's frame and build shapes: the skin's under its new
    place, with the garment's own difference from the skin where it was in
    the share it didn't move."""
    glb = Glb(path)
    for which, (moving, share, was, now) in moved_of.items():
        mesh = glb.json["meshes"][which]
        names = (mesh.get("extras") or {}).get("targetNames") or []
        primitive = mesh["primitives"][0]
        for k, name in enumerate(names):
            if not name.startswith(BUILDS) or name not in skin.builds:
                continue
            target = primitive["targets"][k]
            own = wardrobe_shapes.read(glb, target["POSITION"]).astype(float)
            # The skin's move where the corner is now, and the garment's
            # own difference from the skin's move where it was, kept in
            # the share it didn't move.
            s = share[moving][:, None]
            own[moving] = at(skin.builds[name], *now) + (1 - s) * (own[moving] - at(skin.builds[name], *was))
            target["POSITION"] = wardrobe_shapes.add_sparse(glb, own, np.linalg.norm(own, axis=1) > wardrobe_shapes.KEEP)
    glb.write(path)


def follow(path, follows):
    """Its manifest names the body shapes it follows now."""
    folder = os.path.dirname(path)
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".item.json"):
            continue
        manifest = os.path.join(folder, name)
        with open(manifest, encoding="utf-8") as f:
            item = json.load(f)
        if (item.get("model") or {}).get("file") != os.path.basename(path):
            continue
        fit = item.get("fit") or {}
        if fit.get("method") == "shapes":
            fit["follows"] = sorted(set(follows))
        with open(manifest, "w", encoding="utf-8", newline="\n") as f:
            json.dump(item, f, indent=2)
            f.write("\n")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE, help="the built human folder")
    parser.add_argument("--check", action="store_true", help="say what is still to do and change nothing")
    args = parser.parse_args()
    parts = os.path.join(args.folder, wardrobe_shapes.PARTS_FILE)
    skin = wardrobe_shapes.Skin(parts, prefixes=BUILDS)
    skin.builds = {name: moves for name, (moves, _) in skin.shapes.items()}
    skin.carried = wardrobe_shapes.Skin(parts)
    normals = skin_normals(skin)
    model = Glb(parts)
    mesh = next(m for m in model.json["meshes"] if m.get("name") == wardrobe_shapes.BODY_MESH)
    attributes = mesh["primitives"][0]["attributes"]
    node = next(n for n in model.json["nodes"] if n.get("mesh") == model.json["meshes"].index(mesh) and "skin" in n)
    weights = read(model, attributes["WEIGHTS_0"]).astype(float)
    body = {
        "names": [model.json["nodes"][k]["name"] for k in model.json["skins"][node["skin"]]["joints"]],
        "joints": read(model, attributes["JOINTS_0"]).astype(np.int64),
        "weights": weights / np.maximum(weights.sum(axis=1, keepdims=True), 1e-12),
        "uvs": read(model, attributes["TEXCOORD_0"]).astype(float),
    }
    todo = False
    for item, (longer, fade) in ITEMS.items():
        done = lengthen(skin, normals, body, os.path.join(args.folder, item), longer, fade, check=args.check)
        if done is None:
            continue
        if done == -1:
            todo = True
            print(f"hem length: {item} is still short")
            continue
        moved, most = done
        print(f"hem length: {item}: {moved} corners slid down, at most {most:.0f} mm")
    if args.check and todo:
        sys.exit(1)


if __name__ == "__main__":
    main()
