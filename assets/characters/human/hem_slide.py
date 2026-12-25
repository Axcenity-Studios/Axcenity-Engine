"""Lets a garment's lower part slide over the body with the skin when the
body's build changes, as cloth does, keeping only its own rise off the
skin.

MakeHuman's clothes each carry their own copies of the build shapes
(`Masculine_Muscle_Up`, `Feminine_Fat_Down` and the rest), fitted by its
clothes files, not by our skin. For the halter turtleneck the muscular
man's copy lifts the back hem 14 mm while the skin under it moves 13 mm
down, so the hem rides 2 to 3 cm above where the cover map stops hiding
skin: a strip of the lower back was open under it, at rest and in the
stride (the fit gate's hidden skin 22.2 mm at rest, 27.7 mm in the
stride). The other bodies' hems sit where the cover expects them.

For each garment it lists (`ITEMS`), each corner rides the nearest point
of the body's skin at rest (as in `wardrobe_shapes.py`), and each build
shape's move of it is split into its part along the skin's normal there
and its part over the skin. The part over the skin becomes the skin's
own (so the hem goes where the skin under it goes), and the part along
the normal stays the garment's (how much farther off the skin it stands
on that build). Only corners below `TOP` (metres, the file at rest) are
changed, eased in over `FADE`: the halter's tall collar and armholes
keep MakeHuman's fit, which reaching them made worse (skin through the
back of the collar on the muscular man 2.5 to 6.3 mm at rest).

    python hem_slide.py            (no Blender needed)
    python hem_slide.py --check

It rewrites each garment's file in place and marks its mesh
(`extras.axcenity_hem_slide`), so a second run changes nothing. Run it
after `wardrobe.py` and `wardrobe_shapes.py`, then `../shipped_versions.py`.
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import wardrobe_shapes  # noqa: E402
from glb import Glb  # noqa: E402

ITEMS = ("wardrobe/turtleneck_halter/TurtleneckHalter.glb",)
# The build shapes changed: the ones the fit gate's bodies are made with
# (`assets/characters/benchmarks`: the heavy body is fat 1, the muscular
# one muscle 1). The shapes that mix the two, and the thin and old ones,
# keep MakeHuman's fit, since nothing measures them: on a belly that a
# thin, heavy build pushes out, the skin's slide differs from MakeHuman's
# by up to 9 cm.
BUILDS = ("Masculine_Muscle_Up", "Masculine_Fat_Up", "Feminine_Muscle_Up", "Feminine_Fat_Up")
# Corners below this height (metres, at rest) slide with the skin, eased
# in over FADE below it.
TOP, FADE = 1.22, 0.06
MARK, VERSION = "axcenity_hem_slide", 1


def smooth(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3.0 - 2.0 * x)


def skin_normals(skin):
    """The skin's corner normals at rest (its triangles' normals, weighted
    by their area, summed at each corner)."""
    p, f = skin.points, skin.faces
    faces = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
    out = np.zeros_like(p)
    for i in range(3):
        np.add.at(out, f[:, i], faces)
    return out / (np.linalg.norm(out, axis=1, keepdims=True) + 1e-12)


def slide(skin, normals, points, own, name):
    """A build shape's moves for a garment's corners: over the skin as the
    skin moves, out from it as the garment's own shape moves."""
    corners, weights = skin.bind(points)
    n = (normals[corners] * weights[:, :, None]).sum(axis=1)
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    carried = (skin.shapes[name][0][corners] * weights[:, :, None]).sum(axis=1)
    out_of_skin = (own * n).sum(axis=1, keepdims=True)
    slid = carried - (carried * n).sum(axis=1, keepdims=True) * n + out_of_skin * n
    share = smooth((TOP - points[:, 1]) / FADE)[:, None]
    return own + share * (slid - own)


def slide_file(skin, normals, path, check=False):
    """Does it to one garment file: the largest change (mm), or None if it
    was done."""
    glb = Glb(path)
    if any((mesh.get("extras") or {}).get(MARK, 0) >= VERSION for mesh in glb.json["meshes"]):
        return None
    if check:
        return -1.0
    most = 0.0
    for mesh in glb.json["meshes"]:
        names = (mesh.get("extras") or {}).get("targetNames") or []
        for primitive in mesh["primitives"]:
            points = wardrobe_shapes.read(glb, primitive["attributes"]["POSITION"]).astype(np.float64)
            for k, name in enumerate(names):
                if name not in BUILDS or name not in skin.shapes:
                    continue
                own = wardrobe_shapes.read(glb, primitive["targets"][k]["POSITION"]).astype(np.float64)
                moves = slide(skin, normals, points, own, name)
                most = max(most, float(np.linalg.norm(moves - own, axis=1).max()) * 1000)
                keep = np.linalg.norm(moves, axis=1) > wardrobe_shapes.KEEP
                primitive["targets"][k]["POSITION"] = wardrobe_shapes.add_sparse(glb, moves, keep)
        mesh.setdefault("extras", {})[MARK] = VERSION
    glb.write(path)
    return most


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE, help="the built human folder")
    parser.add_argument("--check", action="store_true", help="say what is still to do and change nothing")
    args = parser.parse_args()
    skin = wardrobe_shapes.Skin(os.path.join(args.folder, wardrobe_shapes.PARTS_FILE), prefixes=BUILDS)
    normals = skin_normals(skin)
    todo = False
    for item in ITEMS:
        done = slide_file(skin, normals, os.path.join(args.folder, item), check=args.check)
        if done is None:
            continue
        if done < 0:
            todo = True
            print(f"hem slide: {item} still has MakeHuman's build shapes below {TOP} m")
            continue
        print(f"hem slide: {item}: build shapes changed by up to {done:.0f} mm")
    if args.check and todo:
        sys.exit(1)


if __name__ == "__main__":
    main()
