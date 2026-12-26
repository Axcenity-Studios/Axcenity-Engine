"""Stores new hair and eyewear at about half the size (2026-12-26): their
blend shapes in 16 bits and their strands in groom version 2.

Most of a hairstyle's or a pair of glasses' file is the copies of the
body's shapes it follows (`fit: shapes`): up to 150 of them, each a move
of every corner in three floats. Stored as normalized 16-bit numbers
(KHR_mesh_quantization, which the engine reads: `assets`, model.rs,
`shape_deltas`) each move is a step of 1/32767 m, about 0.03 mm, at half
the bytes. A shape is kept sparse where that is smaller, as `refine.Writer`
keeps it. With `--no-shape-normals`, the shapes' normal changes go too:
a pair of glasses keeps its shape as the face moves it, so its normals
barely turn (they were half of each file). A groom file still in version
1 is written in version 2 (`hair_strands.small_groom`).

    python -I pack_shapes.py <file.glb or file.groom>... [--no-shape-normals]

Run it last, on files made new (`hair_variants.py`, `beards.py`, a
community piece taken in): every tool here still reads a packed file
(`refine.read` gives metres back), but the shipped files made before it
are left as they are, so main's history doesn't hold them twice.
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from hair_strands import read_groom, small_groom  # noqa: E402
from refine import Writer, read  # noqa: E402

EXTENSION = "KHR_mesh_quantization"
STEPS = 32767


def small_shape(writer, rows):
    """A shape's moves as normalized 16-bit numbers, sparse where smaller."""
    steps = np.round(np.clip(rows, -1.0, 1.0) * STEPS).astype(np.int16)
    moved = np.nonzero(np.abs(steps).max(axis=1) > 0)[0]
    kind = np.uint16 if len(rows) < 65536 else np.uint32
    accessor = {"componentType": 5122, "normalized": True, "count": int(len(rows)), "type": "VEC3"}
    if len(moved) * (6 + np.dtype(kind).itemsize) < len(rows) * 6:
        if len(moved):
            accessor["sparse"] = {
                "count": int(len(moved)),
                "indices": {"bufferView": writer._view(moved.astype(kind).tobytes()),
                            "componentType": 5123 if kind == np.uint16 else 5125},
                "values": {"bufferView": writer._view(np.ascontiguousarray(steps[moved]).tobytes())}}
    else:
        accessor["bufferView"] = writer._view(np.ascontiguousarray(steps).tobytes())
    # glTF asks for a morph target's position bounds, in the stored numbers.
    accessor["min"] = [int(v) for v in steps.min(axis=0)] if len(rows) else [0, 0, 0]
    accessor["max"] = [int(v) for v in steps.max(axis=0)] if len(rows) else [0, 0, 0]
    writer.model.json["accessors"].append(accessor)
    return len(writer.model.json["accessors"]) - 1


def pack_model(path, normals):
    model = Glb(path)
    writer = Writer(model)
    before = os.path.getsize(path)
    changed = False
    for mesh in model.json["meshes"]:
        for primitive in mesh["primitives"]:
            for target in primitive.get("targets", []):
                for attribute in list(target):
                    accessor = model.json["accessors"][target[attribute]]
                    if attribute == "NORMAL" and not normals:
                        del target[attribute]
                        changed = True
                        continue
                    if attribute not in ("POSITION", "NORMAL") or accessor["componentType"] != 5126:
                        continue
                    target[attribute] = small_shape(writer, read(model, target[attribute]))
                    changed = True
    if not changed:
        return None
    writer.done()
    for key in ("extensionsUsed", "extensionsRequired"):
        names = model.json.setdefault(key, [])
        if EXTENSION not in names:
            names.append(EXTENSION)
    after = model.write(path)
    return before, after


def pack_groom(path):
    with open(path, "rb") as f:
        data = f.read()
    if int.from_bytes(data[8:12], "little") >= 2:
        return None
    first, points, widths, attributes = read_groom(data)
    out = small_groom(first, points.astype(np.float32), widths.astype(np.float32), attributes)
    with open(path, "wb") as f:
        f.write(out)
    return len(data), len(out)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("files", nargs="+")
    parser.add_argument("--no-shape-normals", action="store_true",
                        help="drop the shapes' normal changes (eyewear)")
    args = parser.parse_args()
    for path in args.files:
        report = pack_groom(path) if path.endswith(".groom") else pack_model(path, not args.no_shape_normals)
        name = os.path.relpath(path)
        if report is None:
            print(f"pack_shapes: {name}: already small")
        else:
            print(f"pack_shapes: {name}: {report[0] / 1e6:.1f} MB -> {report[1] / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
