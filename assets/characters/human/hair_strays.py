"""Takes out the pieces of a hairstyle that hang apart from the rest (2026-12-30).

MakeHuman's long hair (`long01`) is a shell cut into blades, and one blade
starts at the left temple and hangs down in front of the jaw and the neck,
away from the rest: drawn three-quarter on, it reads as one stray dark
strand across the cheek (the avatar maker on axcenity.com showed it on
every long cut made from it). Nothing in its place or shape tells it from
the blades beside it (tried: in front of the face, how far off the skin,
how far it wraps; each picked dozens of others too), so it is named here,
by a place in the hairstyle's texture only it has (`STRAYS`: the blade's
root corner, the same in every cut made from `long01`, since the cuts
change the corners' places and not the texture coordinates). Its faces are
dropped, as `hair_variants.thin` drops faces it clears; the corners stay.

    python -I hair_strays.py [--folder hair] [--only long01]...

then `hair_strands.py --only <key>` (the strands grown over the blade go
with it) and `shipped_versions.py`. Marks each file it changes
(`extras.axcenity_hair_strays` on its material), so a second run changes
nothing. Plain Python (NumPy).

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
from refine import Writer, read  # noqa: E402

FOLDER = "hair"
MARK, VERSION = "axcenity_hair_strays", 1
#: Hairstyle folder: the texture coordinates of a corner of each stray piece.
LONG01_TEMPLE_BLADE = (0.3466, 0.07145)
STRAYS = {
    "long01": [LONG01_TEMPLE_BLADE],
    "long01_soft_hairline": [LONG01_TEMPLE_BLADE],
    "long01_wavy": [LONG01_TEMPLE_BLADE],
    "long01_wavy_shoulder": [LONG01_TEMPLE_BLADE],
}
#: How near a corner's texture coordinates are to count as the named one.
UV_NEAR = 2e-5


def pieces(triangles, count):
    """Each corner's piece: the corners joined to it through faces."""
    parent = np.arange(count)

    def root(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    for a, b, c in triangles:
        ra, rb, rc = root(a), root(b), root(c)
        parent[rb] = ra
        parent[rc] = ra
    return np.array([root(i) for i in range(count)])


def without_strays(path, anchors):
    """Drops the faces of each piece named by `anchors`; a report, or None
    if the file was done already."""
    model = Glb(path)
    materials = model.json.get("materials") or [{}]
    if any((m.get("extras") or {}).get(MARK, 0) >= VERSION for m in materials):
        return None
    primitive = model.json["meshes"][0]["primitives"][0]
    uvs = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    piece = pieces(triangles, len(uvs))
    gone = set()
    for anchor in anchors:
        found = np.flatnonzero(np.abs(uvs - np.array(anchor)).max(axis=1) < UV_NEAR)
        if len(found) != 1:
            raise SystemExit(f"hair_strays: {path}: {len(found)} corners at {anchor}, not one")
        gone.add(int(piece[found[0]]))
    kept = triangles[~np.isin(piece[triangles[:, 0]], list(gone))]
    writer = Writer(model)
    primitive["indices"] = writer.dense(kept.reshape(-1, 1), np.uint32, target=34963)
    writer.done()
    for material in materials:
        material.setdefault("extras", {})[MARK] = VERSION
    model.write(path)
    return {"faces_dropped": int(len(triangles) - len(kept)), "pieces": len(gone)}


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--folder", default=os.path.join(HERE, FOLDER))
    parser.add_argument("--only", action="append", help="only hairstyles whose folder has this in its name")
    args = parser.parse_args()
    for name, anchors in STRAYS.items():
        if args.only and not any(o in name for o in args.only):
            continue
        folder = os.path.join(args.folder, name)
        if not os.path.isdir(folder):
            continue
        for file in sorted(os.listdir(folder)):
            if file.endswith(".glb"):
                report = without_strays(os.path.join(folder, file), anchors)
                print(f"hair_strays: {name}/{file}:", "done already" if report is None else report)


if __name__ == "__main__":
    main()
