#!/usr/bin/env python3
"""Turns the engine's dump into what the Unreal importer reads, in the
dump's `unreal` folder:

    prepare.py <dump folder>

- `models.json`: each model (one item id's pieces, as the Unity port
  groups them): its pieces' meshes and materials, whether it is painted
  foliage, and its cull distance over its sphere's radius (the same for
  every copy of a model, so the engine's distance rules are sizes on
  screen, as Unreal picks levels of detail).
- `instances.bin`: every instance in Unreal's space: model, place, the
  turn's three axes, size, cull distance and whether it casts a shadow.
- `terrain/<name>.json`, `<name>-heights.f32` and `<name>-<layer>.f32`:
  each terrain resampled to a size Unreal's landscape has (components of
  255 quads here), its heights in centimetres and a weight a layer (0 to
  1), a value a sample, rows along Unreal's Y.

The engine is right-handed with Y up, in studs; Unreal is left-handed with
Z up, in centimetres. A stud is 35 cm (README.md, "Units"), and the
engine's (x, y, z) is Unreal's (-z, x, y): ahead (-Z) is Unreal's ahead
(+X), right is right and up is up, so the picture is the engine's and not
its mirror image. Needs numpy.
"""
import json
import struct
import sys
from pathlib import Path

import numpy as np

STUD = 35.0
# Engine to Unreal: (x, y, z) -> (-z, x, y).
M = np.array([[0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]])
# Landscape components here: 255 quads, one section each.
QUADS = 255


def read_items(path):
    data = path.read_bytes()
    (count,) = struct.unpack_from("<I", data, 0)
    record = np.dtype([("id", "<u8"), ("mesh", "<u8"), ("material", "<u4"), ("group", "<u4"),
                       ("transform", "<f4", 16), ("cull", "<f4"), ("casts", "<u4"), ("sway", "<f4", 4)])
    return np.frombuffer(data, record, count, 4)


def models_and_instances(dump, out):
    items = read_items(dump / "items.bin")
    order, pieces, first = [], {}, {}
    for item in items:
        key = (int(item["id"]), bool(item["group"] > 0))
        if key not in pieces:
            pieces[key] = []
            first[key] = item
            order.append(key)
        pieces[key].append((int(item["mesh"]), int(item["material"])))

    models, ids, rows = [], {}, []
    for key in order:
        listed = pieces[key]
        model_key = ("f" if key[1] else "p") + ";".join(f"{m}:{n}" for m, n in listed)
        item = first[key]
        t = item["transform"].reshape(4, 4).astype(np.float64)  # columns
        axes = [t[i, :3] for i in range(3)]
        scale = np.array([np.linalg.norm(a) for a in axes])
        radius = 0.5 * np.linalg.norm(scale)
        if model_key not in ids:
            ids[model_key] = len(models)
            models.append({
                "name": f"model{len(models):03d}",
                "pieces": [{"mesh": f"{m:x}", "material": n} for m, n in listed],
                "foliage": key[1],
                "cull_over_radius": float(item["cull"] / radius) if item["cull"] > 0 else 0.0,
            })
        # The turn, as Unreal's axes: R' = M R M^T, the size's axes swapped likewise.
        rotation = np.stack([a / s for a, s in zip(axes, scale)], axis=1)
        turned = M @ rotation @ M.T
        size = M @ scale
        place = M @ t[3, :3] * STUD
        rows.append(struct.pack("<I3f9f3ffI", ids[model_key], *place, *turned[:, 0], *turned[:, 1], *turned[:, 2],
                                *(np.abs(size) * STUD), float(item["cull"]) * STUD, int(item["casts"])))
    with open(out / "instances.bin", "wb") as file:
        file.write(struct.pack("<I", len(rows)))
        file.writelines(rows)
    (out / "models.json").write_text(json.dumps({"stud": STUD, "models": models}, indent=1))
    print(f"{len(rows)} instances of {len(models)} models")


def resample(grid, size):
    """Bilinear resampling of a square grid to size x size samples."""
    n = grid.shape[0]
    at = np.linspace(0.0, n - 1.0, size)
    low = np.floor(at).astype(int)
    high = np.minimum(low + 1, n - 1)
    f = at - low
    rows = grid[low] * (1 - f)[:, None, None] + grid[high] * f[:, None, None] if grid.ndim == 3 else \
        grid[low] * (1 - f)[:, None] + grid[high] * f[:, None]
    if grid.ndim == 3:
        return rows[:, low] * (1 - f)[None, :, None] + rows[:, high] * f[None, :, None]
    return rows[:, low] * (1 - f)[None, :] + rows[:, high] * f[None, :]


def terrains(dump, out):
    folder = out / "terrain"
    folder.mkdir(exist_ok=True)
    spec = json.loads((dump / "terrain/terrain.json").read_text())
    for terrain in spec["terrains"]:
        name, n = terrain["name"], terrain["samples"]
        size = terrain["size"]
        heights = np.fromfile(dump / f"terrain/{name}-heights.r16", "<u2").reshape(n, n).astype(np.float64)
        paint = np.fromfile(dump / f"terrain/{name}-paint.rgba8", np.uint8).reshape(n, n, 8).astype(np.float64)
        layers = terrain["layers"]
        # Paint claims up to 255 a sample; what it leaves is the first
        # layer's (terrain/src/materials.rs).
        weights = paint[..., : len(layers)]
        weights[..., 0] += np.maximum(0.0, 255.0 - weights.sum(axis=2))
        weights /= np.maximum(weights.sum(axis=2, keepdims=True), 1e-6)
        # Components of 255 quads: as many as fit the engine's samples.
        components = max(1, round((n - 1) / QUADS))
        samples = components * QUADS + 1
        heights = resample(heights, samples)
        weights = resample(weights, samples)
        # The engine's grid: row r is z, column c is x, from -size/2. In
        # Unreal, X is the engine's -z and Y its x: Unreal's row (Y) is
        # the engine's column, Unreal's column (X) its row turned back.
        heights = heights[::-1, :].T
        weights = weights[::-1, :, :].transpose(1, 0, 2)
        # Heights in Unreal's centimetres: the engine's world y is
        # position.y + h / 65535 * size.y.
        low, span = terrain["position"][1] * STUD, size[1] * STUD
        (low + heights / 65535.0 * span).astype("<f4").tofile(folder / f"{name}-heights.f32")
        for index, layer in enumerate(layers):
            weights[..., index].astype("<f4").tofile(folder / f"{name}-{index}.f32")
        quad = size[0] * STUD / (samples - 1)
        centre = M @ np.array(terrain["position"], np.float64) * STUD
        (folder / f"{name}.json").write_text(json.dumps({
            "name": name,
            "samples": samples,
            "component_quads": QUADS,
            "components": components,
            # A quad's size; Z sets the range a landscape can hold, its
            # middle +- 256 * Z.
            "scale": [quad, quad, span / 512.0 * 1.02],
            # Its middle, with the middle of its heights.
            "centre": [centre[0], centre[1], low + span / 2.0],
            "layers": layers,
        }, indent=1))
        print(f"{name}: {n} samples to {samples} ({components} x {components} components of {QUADS} quads), {quad:.2f} cm a quad")
    (folder / "terrains.json").write_text(json.dumps([t["name"] for t in spec["terrains"]]))


def main():
    dump = Path(sys.argv[1])
    out = dump / "unreal"
    out.mkdir(exist_ok=True)
    models_and_instances(dump, out)
    terrains(dump, out)


if __name__ == "__main__":
    main()
