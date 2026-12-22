#!/usr/bin/env python3
"""Turns the engine's dump into what the Godot importer reads, in the
dump's `godot` folder:

    prepare.py <dump folder> [output folder, the dump's `godot` by default]

- `models.json`: each model (one item id's pieces, as the Unity and
  Unreal ports group them): a surface a piece, each with its material and
  the mesh it is drawn with at each level of detail (a piece with fewer
  levels keeps its last), and whether it is painted foliage.
- `meshes.bin` and `meshes.json`: every mesh the models use, as Godot's
  arrays want them (positions, normals, UVs, tangents, then 32-bit
  indices), and where each starts in the file.
- `instances.f32`: 16 floats an instance: model, place (3), the turn and
  size as a basis's three columns (9), cull distance, whether it casts a
  shadow, and the radius of the engine's sphere (half the diagonal of the
  unit box under its transform, `Bounds::UNIT.sphere`).
- `terrain.bin` and `terrain.json`: each terrain cut into chunks of
  CHUNK quads: a chunk's positions and normals (from the heights' slopes)
  and its indices; and its weights as two RGBA8 images a sample (layers 1
  to 4, then 5 to 8), the first layer given what the paint leaves.

Godot is right-handed with Y up like the engine, in the same units (a
stud is one unit), so nothing is turned over. Godot's front faces are
clockwise and the engine's counter-clockwise, so each triangle's second
and third corners change places. Needs numpy.
"""
import json
import struct
import sys
from pathlib import Path

import numpy as np

# Quads along a terrain chunk's side.
CHUNK = 64


def read_items(path):
    data = path.read_bytes()
    (count,) = struct.unpack_from("<I", data, 0)
    record = np.dtype([("id", "<u8"), ("mesh", "<u8"), ("material", "<u4"), ("group", "<u4"),
                       ("transform", "<f4", 16), ("cull", "<f4"), ("casts", "<u4"), ("sway", "<f4", 4)])
    return np.frombuffer(data, record, count, 4)


def read_meshes(path):
    """Every mesh of the dump by key: its levels' keys and its arrays."""
    data = path.read_bytes()
    (count,) = struct.unpack_from("<I", data, 0)
    at = 4
    meshes = {}
    for _ in range(count):
        key, levels = struct.unpack_from("<QI", data, at)
        at += 12
        lods = list(struct.unpack_from(f"<{levels}Q", data, at))
        at += 8 * levels
        corners, indices, flags = struct.unpack_from("<III", data, at)
        at += 12

        def take(n, width):
            nonlocal at
            values = np.frombuffer(data, "<f4", n * width, at).reshape(n, width)
            at += 4 * n * width
            return values

        mesh = {"lods": lods, "positions": take(corners, 3), "normals": take(corners, 3)}
        mesh["uvs"] = take(corners, 2) if flags & 1 else None
        mesh["tangents"] = take(corners, 4) if flags & 2 else None
        mesh["indices"] = np.frombuffer(data, "<u4", indices, at)
        at += 4 * indices
        meshes[key] = mesh
    return meshes


def models_and_instances(dump, out, meshes):
    items = read_items(dump / "items.bin")
    order, pieces, first = [], {}, {}
    for item in items:
        key = (int(item["id"]), bool(item["group"] > 0))
        if key not in pieces:
            pieces[key] = []
            first[key] = item
            order.append(key)
        pieces[key].append((int(item["mesh"]), int(item["material"])))

    models, ids, rows, used = [], {}, [], set()
    for key in order:
        listed = pieces[key]
        model_key = ("f" if key[1] else "p") + ";".join(f"{m}:{n}" for m, n in listed)
        if model_key not in ids:
            levels = 1 + max(len(meshes[m]["lods"]) for m, _ in listed)
            surfaces = []
            for mesh, material in listed:
                lods = meshes[mesh]["lods"]
                by_level = [mesh] + [lods[min(level, len(lods)) - 1] if lods else mesh for level in range(1, levels)]
                used.update(by_level)
                surfaces.append({"material": material, "meshes": [f"{m:016x}" for m in by_level]})
            if len(surfaces) > 256:
                raise SystemExit(f"model {len(models)} has {len(surfaces)} pieces; Godot's meshes hold 256 surfaces")
            ids[model_key] = len(models)
            models.append({"name": f"model{len(models):03d}", "foliage": key[1], "levels": levels, "surfaces": surfaces})
        item = first[key]
        t = item["transform"].reshape(4, 4).astype(np.float64)  # columns
        radius = 0.5 * np.linalg.norm([np.linalg.norm(t[i, :3]) for i in range(3)])
        rows.append([ids[model_key], *t[3, :3], *t[0, :3], *t[1, :3], *t[2, :3],
                     float(item["cull"]), float(item["casts"] != 0), radius])
    np.asarray(rows, "<f4").tofile(out / "instances.f32")
    (out / "models.json").write_text(json.dumps({"models": models}, indent=1))
    foliage = sum(1 for key in order if key[1])
    print(f"{len(rows)} instances ({foliage} foliage) of {len(models)} models, "
          f"{max(m['levels'] for m in models)} levels at most")
    return used


def write_meshes(out, meshes, used):
    index = {}
    with open(out / "meshes.bin", "wb") as file:
        for key in sorted(used):
            mesh = meshes[key]
            n = len(mesh["positions"])
            entry = {"offset": file.tell(), "corners": n, "indices": len(mesh["indices"]),
                     "uvs": mesh["uvs"] is not None, "tangents": mesh["tangents"] is not None}
            file.write(np.ascontiguousarray(mesh["positions"]).tobytes())
            file.write(np.ascontiguousarray(mesh["normals"]).tobytes())
            if mesh["uvs"] is not None:
                file.write(np.ascontiguousarray(mesh["uvs"]).tobytes())
            if mesh["tangents"] is not None:
                file.write(np.ascontiguousarray(mesh["tangents"]).tobytes())
            # Counter-clockwise to clockwise.
            file.write(mesh["indices"].reshape(-1, 3)[:, [0, 2, 1]].astype("<u4").tobytes())
            index[f"{key:016x}"] = entry
    (out / "meshes.json").write_text(json.dumps(index))
    print(f"{len(index)} meshes written")


def terrains(dump, out):
    file = json.loads((dump / "terrain/terrain.json").read_text())
    blob = open(out / "terrain.bin", "wb")
    described = []
    for terrain in file["terrains"]:
        name, n = terrain["name"], terrain["samples"]
        sx, sy, sz = terrain["size"]
        px, py, pz = terrain["position"]
        raw = np.fromfile(dump / f"terrain/{name}-heights.r16", "<u2").reshape(n, n).astype(np.float64)
        heights = py + raw / 65535.0 * sy  # rows along +Z, columns along +X
        step_x, step_z = sx / (n - 1), sz / (n - 1)
        xs = px - sx / 2 + np.arange(n) * step_x
        zs = pz - sz / 2 + np.arange(n) * step_z
        # Normals from the slopes between neighbouring samples.
        dz, dx = np.gradient(heights, step_z, step_x)
        normals = np.stack([-dx, np.ones_like(heights), -dz], axis=-1)
        normals /= np.linalg.norm(normals, axis=-1, keepdims=True)
        chunks = []
        for z0 in range(0, n - 1, CHUNK):
            for x0 in range(0, n - 1, CHUNK):
                x1, z1 = min(x0 + CHUNK, n - 1), min(z0 + CHUNK, n - 1)
                w, h = x1 - x0 + 1, z1 - z0 + 1
                gx, gz = np.meshgrid(xs[x0:x1 + 1], zs[z0:z1 + 1])
                positions = np.stack([gx, heights[z0:z1 + 1, x0:x1 + 1], gz], axis=-1).reshape(-1, 3)
                chunk_normals = normals[z0:z1 + 1, x0:x1 + 1].reshape(-1, 3)
                a = (np.arange(h - 1)[:, None] * w + np.arange(w - 1)[None, :]).ravel()
                b, c, d = a + 1, a + w, a + w + 1
                # (a, b, c) and (b, d, c) are clockwise seen from above.
                indices = np.stack([a, b, c, b, d, c], axis=-1).ravel()
                chunks.append({"offset": blob.tell(), "corners": len(positions), "indices": len(indices)})
                blob.write(positions.astype("<f4").tobytes())
                blob.write(chunk_normals.astype("<f4").tobytes())
                blob.write(indices.astype("<u4").tobytes())
        paint = np.fromfile(dump / f"terrain/{name}-paint.rgba8", np.uint8).reshape(n, n, 8).astype(np.float64)
        layers = len(terrain["layers"])
        paint[..., layers:] = 0
        total = paint.sum(axis=-1)
        # Paint claims up to 255 a sample; the first layer has the rest
        # (terrain/src/materials.rs).
        paint[..., 0] += np.maximum(0.0, 255.0 - total)
        weights = paint / paint.sum(axis=-1, keepdims=True)
        packed = np.clip(weights * 255.0 + 0.5, 0, 255).astype(np.uint8)
        weight_offset = blob.tell()
        blob.write(np.ascontiguousarray(packed[..., :4]).tobytes())
        blob.write(np.ascontiguousarray(packed[..., 4:]).tobytes())
        described.append({**terrain, "chunks": chunks, "weights": weight_offset})
        print(f"{name}: {len(chunks)} chunks of {CHUNK} quads, {n}x{n} samples, {layers} layers")
    blob.close()
    (out / "terrain.json").write_text(json.dumps({"terrains": described}, indent=1))


def main():
    dump = Path(sys.argv[1])
    out = Path(sys.argv[2]) if len(sys.argv) > 2 else dump / "godot"
    out.mkdir(parents=True, exist_ok=True)
    meshes = read_meshes(dump / "meshes.bin")
    used = models_and_instances(dump, out, meshes)
    write_meshes(out, meshes, used)
    terrains(dump, out)


if __name__ == "__main__":
    main()
