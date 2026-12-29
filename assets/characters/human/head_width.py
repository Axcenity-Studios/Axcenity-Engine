"""Fits hair, eyewear and hats to the narrower rest head (2026-12-29).

`awake.py` version 3 narrows the rest head with MakeHuman's own head
controls (`WIDTH`: Paul chose face width B on 2026-12-28). A hairstyle
or a pair of glasses (or a hat) made over the old head carries its own copy of
those two shapes (`fit: shapes`, as the face sliders move it), so it
takes the same narrowing by them: its rest corners move as the skin
under them did. Facial hair is grown from the body itself (`beards.py`):
grow it again instead, and this leaves it alone.

    python -I head_width.py <file.glb>... | --folder <hair or wardrobe folder>

Marks each file it changes (`extras.axcenity_head_width` on its material),
so a second run changes nothing. Run `eyewear_fit.py` on the glasses
afterwards. Plain Python (NumPy).

Made by the Axcenity Engine contributors, and given away the same way
(CC0 1.0).
"""

import argparse
import os
import struct
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import read  # noqa: E402

#: As `awake.WIDTH` (version 3), which narrows the body's rest head.
WIDTH = (("Face_Head_Fat_Decr", 0.35), ("Face_Head_Scale_Horiz_Decr", 0.07))
MARK, VERSION = "axcenity_head_width", 1
#: Left alone: grown from the body (`beards.MARK`).
GROWN = "axcenity_beard"


def write_positions(model, accessor_index, positions):
    """Writes `positions` over the accessor's own bytes, with its bounds."""
    accessor = model.json["accessors"][accessor_index]
    view = model.json["bufferViews"][accessor["bufferView"]]
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    stride = view.get("byteStride", 12)
    data = bytearray(model.bin)
    for i, p in enumerate(positions.astype(np.float32)):
        struct.pack_into("<3f", data, start + i * stride, *p)
    model.bin = bytes(data)
    accessor["min"] = [float(v) for v in positions.min(axis=0)]
    accessor["max"] = [float(v) for v in positions.max(axis=0)]


def narrowed(path):
    """The file's rest corners moved by `WIDTH`; the most any corner moved
    (millimetres), or None if there was nothing to do."""
    model = Glb(path)
    materials = model.json.get("materials") or [{}]
    extras = [m.get("extras") or {} for m in materials]
    if any(e.get(MARK, 0) >= VERSION or GROWN in e for e in extras):
        return None
    most = 0.0
    for mesh in model.json["meshes"]:
        names = (mesh.get("extras") or {}).get("targetNames") or []
        for primitive in mesh["primitives"]:
            moves = [(share, primitive["targets"][names.index(name)]["POSITION"])
                     for name, share in WIDTH if name in names]
            if not moves:
                continue
            rest = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
            moved = sum((share * read(model, target).astype(np.float64) for share, target in moves),
                        np.zeros_like(rest))
            write_positions(model, primitive["attributes"]["POSITION"], rest + moved)
            most = max(most, float(np.linalg.norm(moved, axis=1).max()) * 1000)
    for material in model.json.get("materials") or []:
        material.setdefault("extras", {})[MARK] = VERSION
    model.write(path)
    return round(most, 2)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("files", nargs="*")
    parser.add_argument("--folder", action="append", default=[], help="every model one folder down")
    args = parser.parse_args()
    files = list(args.files)
    for folder in args.folder:
        for name in sorted(os.listdir(folder)):
            inner = os.path.join(folder, name)
            if os.path.isdir(inner):
                files += [os.path.join(inner, f) for f in sorted(os.listdir(inner)) if f.endswith(".glb")]
    for path in files:
        most = narrowed(path)
        print(f"head_width: {path}:", "left alone" if most is None else f"most {most} mm")


if __name__ == "__main__":
    main()
