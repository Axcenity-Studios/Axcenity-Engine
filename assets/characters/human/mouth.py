"""Gives the inside of the mouth its colour: ivory teeth, and the back of
the mouth in its own shadow.

MakeHuman's teeth are painted a cool light grey (the enamel's texels about
150 of 255) and its tongue a flat pink, and the engine lights both as it
lights the face: in Paul's pictures of the expressions (2026-12-23) an
open mouth showed blue-grey teeth and a bright tongue far back in it, lit
by the sky as if nothing were round them. A mouth is a hollow the light
hardly reaches: the front teeth catch some of it, the molars and the back
of the tongue almost none.

This step, in plain Python with NumPy and Pillow:

- **Enamel is ivory.** The teeth's texels that aren't gum (red) are made
  lighter and warmer (`ENAMEL`), keeping the painting's own shading.
- **The back of the mouth is dark.** Every texel of the teeth and the
  tongue is darkened by how far it lies behind the front teeth
  (`DEPTH`, `DARKEST`): its place on the model, found by drawing the
  mesh's triangles over its texture.

It rewrites the two colour maps in `HumanParts.glb` in place and marks the
file (`extras.axcenity_mouth` on the armature), so a second run changes
nothing (`default_model.py` takes the teeth and the tongue from it):

    python mouth.py            (no Blender needed)
    python mouth.py --check    (fails while the base still has the old mouth)
"""

import argparse
import io
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from correctives import smooth  # noqa: E402
from glb import Glb  # noqa: E402
from refine import Writer, armature, read  # noqa: E402

PARTS = "HumanParts.glb"
MARK = "axcenity_mouth"
VERSION = 2
#: The enamel's colour: what its lightest painted texels become (sRGB).
ENAMEL = np.array([236.0, 226.0, 206.0])
#: How far behind the front teeth a texel is darkest (metres), and how
#: dark it is there (its share of the light kept).
DEPTH, DARKEST = 0.05, 0.55
#: The size the depth is drawn at before it is laid over the map.
DRAWN = 512


def image_of(model, mesh_name):
    """(image record, RGB array) of the mesh's colour map."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == mesh_name)
    material = model.json["materials"][mesh["primitives"][0]["material"]]
    texture = material["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    image = model.json["images"][model.json["textures"][texture]["source"]]
    data = model.view(image["bufferView"])
    return image, np.asarray(Image.open(io.BytesIO(data)).convert("RGB"), dtype=np.float32)


def depth_map(model, mesh_name, front):
    """How far behind `front` (a Z, metres) each texel of the mesh's
    texture lies, at `DRAWN` texels a side (-1 where no triangle is)."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == mesh_name)
    primitive = mesh["primitives"][0]
    points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    uvs = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64) * DRAWN
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    out = np.full((DRAWN, DRAWN), -1.0)
    for a, b, c in triangles:
        ua, ub, uc = uvs[a], uvs[b], uvs[c]
        x0, y0 = np.floor(np.minimum(np.minimum(ua, ub), uc)).astype(int)
        x1, y1 = np.ceil(np.maximum(np.maximum(ua, ub), uc)).astype(int)
        x0, y0, x1, y1 = max(x0, 0), max(y0, 0), min(x1, DRAWN - 1), min(y1, DRAWN - 1)
        if x1 < x0 or y1 < y0:
            continue
        ys, xs = np.mgrid[y0:y1 + 1, x0:x1 + 1]
        p = np.stack([xs.ravel() + 0.5, ys.ravel() + 0.5], axis=1)
        d = (ub[1] - uc[1]) * (ua[0] - uc[0]) + (uc[0] - ub[0]) * (ua[1] - uc[1])
        if abs(d) < 1e-12:
            continue
        w0 = ((ub[1] - uc[1]) * (p[:, 0] - uc[0]) + (uc[0] - ub[0]) * (p[:, 1] - uc[1])) / d
        w1 = ((uc[1] - ua[1]) * (p[:, 0] - uc[0]) + (ua[0] - uc[0]) * (p[:, 1] - uc[1])) / d
        w2 = 1 - w0 - w1
        inside = (w0 >= -0.02) & (w1 >= -0.02) & (w2 >= -0.02)
        z = w0 * points[a, 2] + w1 * points[b, 2] + w2 * points[c, 2]
        out[ys.ravel()[inside], xs.ravel()[inside]] = np.maximum(front - z[inside], 0.0)
    return out


def light_kept(depth, size):
    """The share of light each texel keeps, at the map's `size`: texels no
    triangle covers take their drawn neighbours' (they bleed into mips)."""
    covered = depth >= 0
    kept = np.where(covered, 1.0 - (1.0 - DARKEST) * smooth(depth / DEPTH), 1.0)
    # Grow the covered texels' values into the gaps (eight passes).
    value, have = kept.copy(), covered.copy()
    for _ in range(8):
        total = np.zeros_like(value)
        count = np.zeros_like(value)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                total += np.roll(np.roll(np.where(have, value, 0.0), dy, 0), dx, 1)
                count += np.roll(np.roll(have, dy, 0), dx, 1)
        grow = ~have & (count > 0)
        value[grow] = total[grow] / count[grow]
        have |= grow
    picture = Image.fromarray(np.clip(value * 255.0, 0, 255).astype(np.uint8)).resize(size, Image.BILINEAR)
    return np.asarray(picture, dtype=np.float32)[:, :, None] / 255.0


def teeth_colours(rgb):
    """The teeth's map with the enamel ivory: a texel's share of enamel by
    how little its red stands out of its lightness (gum is red, however
    light), lifted to `ENAMEL` by its own lightness."""
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    gum = smooth(((r - (g + b) / 2) / np.maximum(r, 1.0) - 0.07) / 0.06)
    light = rgb.mean(axis=2, keepdims=True) / 165.0
    enamel = np.clip(light, 0.0, 1.05) * ENAMEL
    return rgb * gum[..., None] + enamel * (1 - gum[..., None])


def put(model, writer, image, rgb):
    out = io.BytesIO()
    Image.fromarray(np.clip(rgb + 0.5, 0, 255).astype(np.uint8)).save(out, "JPEG", quality=92)
    image["bufferView"] = writer._view(out.getvalue())
    image["mimeType"] = "image/jpeg"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail while the base still has the old mouth")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    model = Glb(path)
    done = (armature(model).get("extras") or {}).get(MARK, 0)
    if args.check:
        if done != VERSION:
            print(f"{PARTS} has mouth version {done}, not {VERSION}")
        raise SystemExit(0 if done == VERSION else 1)
    if done == VERSION:
        print(f"{PARTS} already has mouth version {VERSION}")
        return
    if done:
        # Its maps are already painted: painting them again would darken
        # them twice. Version 2 (2026-12-24) left more light in the back of
        # the mouth (Paul: no dark hollow gaps).
        raise SystemExit(f"{PARTS} has mouth version {done}: build it again, then run this")
    teeth = next(m for m in model.json["meshes"] if m.get("name") == "Teeth")
    front = float(read(model, teeth["primitives"][0]["attributes"]["POSITION"])[:, 2].max())
    writer = Writer(model)
    for mesh_name in ("Teeth", "Tongue"):
        image, rgb = image_of(model, mesh_name)
        kept = light_kept(depth_map(model, mesh_name, front), (rgb.shape[1], rgb.shape[0]))
        if mesh_name == "Teeth":
            rgb = teeth_colours(rgb)
        put(model, writer, image, rgb * kept)
        print(f"{mesh_name}: {rgb.shape[1]}x{rgb.shape[0]}, light kept {kept.min():.2f} to {kept.max():.2f}")
    writer.done()
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(path)


if __name__ == "__main__":
    main()
