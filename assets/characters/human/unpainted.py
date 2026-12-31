"""Fills the unpainted texels of a garment's colour map: places its
triangles' UVs use where the painting left the map black.

Paul, 2026-12-29: the jacket over the striped shirt
(`male-casualsuit05-jacket`) showed black patches like holes down the
edges of its lapels, at the back of its neck and under its arms. Its
colour map was painted with a soft edge that stops short of the UVs there,
and the black beyond it is drawn as it is. The black texels the UVs use
(and the soft dark fringe round them, grown through what is darker than
nine tenths of the cloth's median brightness) are filled with the cloth
beside them, reflected across the edge of the painting so the weave
carries on, and kept within 12 % of the cloth's local colour so its seams
and stitches aren't copied. The rest of the map is left as it is.

    python unpainted.py wardrobe/male-casualsuit05-jacket/MaleCasualsuit05Jacket.glb

`--check` reports how many used texels are black in every garment of the
wardrobe and writes nothing. A file already filled is marked
(`extras.axcenity_unpainted` on its material) and left alone.
"""

import argparse
import glob
import io
import os
import sys

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from glb import Glb  # noqa: E402
from refine import Writer, read  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
# The garments whose maps are filled.
GARMENTS = [
    "wardrobe/male-casualsuit05-jacket/MaleCasualsuit05Jacket.glb",
    # The polo's two buttons are mapped to a black patch (2026-12-31).
    "wardrobe/polo-t-shirt/PoloTShirt.glb",
]
MARK = "axcenity_unpainted"
VERSION = 1
# A texel this dark (of 255, its brightest channel) is unpainted.
BLACK = 12
# The soft fringe round it: darker than this share of the cloth's median.
FRINGE = 0.9
# How many texels (of 2048) the fringe may reach.
REACH = 14
# How far a filled texel may stray from the cloth's local colour.
SOFT = 0.12
# Over how many texels (of 2048) the local colour is taken.
LOCAL = 31


def colour_maps(model):
    """(material, image) for each material with a colour map."""
    for material in model.json.get("materials", []):
        texture = (material.get("pbrMetallicRoughness") or {}).get("baseColorTexture")
        if texture is not None:
            yield material, model.json["images"][model.json["textures"][texture["index"]]["source"]]


def used(model, material_index, size):
    """The texels the triangles of `material_index` cover, at `size`."""
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)
    for mesh in model.json["meshes"]:
        for primitive in mesh["primitives"]:
            if primitive.get("material") != material_index or "TEXCOORD_0" not in primitive["attributes"]:
                continue
            uv = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64) * size
            for triangle in read(model, primitive["indices"]).reshape(-1, 3):
                draw.polygon([tuple(uv[k]) for k in triangle], fill=255)
    return np.asarray(mask) > 0


def fill(rgb, cover):
    """`rgb` with its unpainted texels within `cover` filled: (filled, which)."""
    scale = rgb.shape[0] / 2048.0
    light = rgb.max(axis=2)
    hole = cover & (light < BLACK)
    cloth = light[cover & ~hole]
    level = np.median(cloth) if cloth.size else 0.0
    dim = cover & (light < FRINGE * level)
    for _ in range(max(1, round(REACH * scale))):
        grown = ndimage.binary_dilation(hole) & dim | hole
        if (grown == hole).all():
            break
        hole = grown
    known = cover & ~hole
    weight = known.astype(np.float64)
    size = max(3, round(LOCAL * scale) | 1)
    local = ndimage.uniform_filter(rgb * weight[..., None], size=(size, size, 1))
    local /= np.maximum(ndimage.uniform_filter(weight, size), 1e-6)[..., None]
    _, (near_y, near_x) = ndimage.distance_transform_edt(~known, return_indices=True)
    ys, xs = np.nonzero(hole)
    ny, nx = near_y[ys, xs], near_x[ys, xs]
    ry = np.clip(2 * ny - ys, 0, rgb.shape[0] - 1)
    rx = np.clip(2 * nx - xs, 0, rgb.shape[1] - 1)
    around = local[ny, nx]
    sample = np.where(known[ry, rx][:, None], rgb[ry, rx], around)
    out = rgb.copy()
    out[ys, xs] = np.clip(sample, around * (1 - SOFT), around * (1 + SOFT))
    # Soften the seam where the fill meets the painting.
    edge = ndimage.binary_dilation(hole) & ~ndimage.binary_erosion(hole)
    out[edge] = ndimage.uniform_filter(out, size=(3, 3, 1))[edge]
    return out, hole


def pixels(model, image):
    return np.asarray(Image.open(io.BytesIO(model.view(image["bufferView"]))).convert("RGB")).astype(np.float64)


def check():
    for path in sorted(glob.glob(os.path.join(HERE, "wardrobe", "*", "*.glb"))):
        model = Glb(path)
        for index, (material, image) in enumerate(colour_maps(model)):
            rgb = pixels(model, image)
            cover = ndimage.binary_erosion(used(model, model.json["materials"].index(material), rgb.shape[0]), iterations=2)
            black = cover & (rgb.max(axis=2) < BLACK)
            print(f"{os.path.relpath(path, HERE)} {material.get('name', index)}: "
                  f"{100.0 * black.sum() / max(cover.sum(), 1):.2f}% of the used texels black")


def write(path):
    model = Glb(path)
    writer = Writer(model)
    changed = False
    for material, image in colour_maps(model):
        if (material.get("extras") or {}).get(MARK) == VERSION:
            continue
        rgb = pixels(model, image)
        filled, hole = fill(rgb, used(model, model.json["materials"].index(material), rgb.shape[0]))
        out = io.BytesIO()
        Image.fromarray(np.clip(filled, 0, 255).round().astype(np.uint8)).save(out, "JPEG", quality=92)
        image["bufferView"] = writer._view(out.getvalue())
        image["mimeType"] = "image/jpeg"
        material.setdefault("extras", {})[MARK] = VERSION
        print(f"{os.path.relpath(path, HERE)} {material.get('name')}: {int(hole.sum())} texels filled")
        changed = True
    writer.done()
    if changed:
        model.write(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("paths", nargs="*", help="garment files (default: the listed ones)")
    parser.add_argument("--check", action="store_true", help="report every garment, write nothing")
    args = parser.parse_args()
    if args.check:
        check()
        return
    for path in args.paths or [os.path.join(HERE, p) for p in GARMENTS]:
        write(path)


if __name__ == "__main__":
    main()
