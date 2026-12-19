"""The body's normal map: the skin's creases and folds, in relief.

MakeHuman's skins are photographs with no normal map, so the body was lit
as a smooth shell: a knuckle's wrinkles, the creases across a finger and
the lines of a palm were painted, never shaded, and the Skin model's own
pores (`docs/rendering/skin.md`, `skin_micro`), which it draws only on a
material with a normal map, never showed (Paul, 2026-12-18, on pictures of
the hands and feet).

The relief is read from the photographs themselves. A crease is darker
than the skin round it in every photograph of every person, where a
freckle, a mole or a vein is one person's: so each skin's lightness is
taken through a band-pass (finer than `COARSE_MM`, coarser than the JPEG's
grain), as a share of the skin's own lightness there, and the band-passes
of all the skins are averaged. What is left is what the bodies share: the
folds of the knuckles, the creases of the fingers, palms and soles, the
lines of the wrists and ankles. Its darker side is the lower one
(`DEPTH_MM` for an average crease).

The red channel is read: light under the skin is red, so a crease's shade
shows in red where a flush, the lips or a nipple hardly do. A band-pass
past `LIMIT` (a nostril's or an eye's edge, a dark mole) is held to it, the
scalp's painted hair is left smooth (`hair_mask`: on the head, where the
photographs are busy with strands), and the relief fades out at the edges
of the texture's islands, where the photographs' padding would read as a
step. The hands and feet, whose creases this is mostly for, take it whole;
the face and the rest of the body less (`REGION_SHARE`).

    python skin_detail.py            (no Blender needed: numpy and Pillow)

Run it after `refine.py` and before `default_model.py`. It writes the map
into `HumanParts.glb` as the `Skin` material's normal map, replacing the
one it wrote before (`--picture <path>` also saves it for a look).
"""

import argparse
import io
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import read  # noqa: E402

PARTS = "HumanParts.glb"
SKINS = "skins"
MATERIAL = "Skin"
BODY = "Body"
#: The map's size. The photographs are 2048; the map is drawn at twice
#: that so its slopes are smooth where they are magnified (a finger has
#: about one texel a millimetre at 2048).
SIZE = 4096
#: The band kept: relief finer than this (a fold, a crease) is kept, and
#: the body's broad shading (a photograph's lighting) is left out.
COARSE_MM = 6.0
#: The finest relief, in texels of the photographs: finer is their grain.
FINE_TEXELS = 0.6
#: How deep an average crease is: the depth for a band-pass of 1 (a crease
#: as dark again as the skin round it is about 0.25).
DEPTH_MM = 3.5
#: How much of the relief each region of the body takes (by the region
#: map's index, `manifests.REGIONS`: 9 hands, 14 feet, 1 head).
REGION_SHARE = {9: 1.0, 14: 1.0, 1: 0.45}
OTHER_SHARE = 0.6
#: Band-pass values past this are softly held to it (a dark mole, a
#: nostril's edge): no crease is deeper.
LIMIT = 0.3
#: Skins left out of the average: painted costumes.
LEFT_OUT = ("special_suit",)
#: How far (texels at `SIZE`) the relief fades out inside an island's edge.
EDGE = 6


def blur(values, sigma):
    """A Gaussian blur of `values` (sigma in texels), by Fourier transform."""
    h, w = values.shape
    fy = np.fft.fftfreq(h)[:, None]
    fx = np.fft.rfftfreq(w)[None, :]
    gain = np.exp(-2.0 * (np.pi * sigma) ** 2 * (fx * fx + fy * fy))
    return np.fft.irfft2(np.fft.rfft2(values) * gain, s=values.shape)


def masked_blur(values, mask, sigma):
    """A blur of `values` over `mask` only (the background isn't skin)."""
    return blur(values * mask, sigma) / np.maximum(blur(mask, sigma), 1e-6)


def cross2(a, b):
    return a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]


def raster(model, size):
    """The body's triangles drawn into the texture: (the triangle under each
    texel, -1 for none; the body's corners, texture coordinates, triangles
    and region of each corner)."""
    node = next(n for n in model.json["nodes"] if n.get("name") == BODY and "mesh" in n)
    primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
    attributes = primitive["attributes"]
    points = read(model, attributes["POSITION"]).astype(np.float64)
    uvs = read(model, attributes["TEXCOORD_0"]).astype(np.float64)
    regions = np.floor(read(model, attributes["TEXCOORD_1"])[:, 0] * 16.0).astype(int)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    image = Image.new("I", (size, size), 0)
    draw = ImageDraw.Draw(image)
    texels = uvs * size
    # Large triangles first, so a small one on the same texels wins.
    area = np.abs(cross2(texels[triangles[:, 1]] - texels[triangles[:, 0]],
                         texels[triangles[:, 2]] - texels[triangles[:, 0]]))
    for t in np.argsort(-area):
        draw.polygon([tuple(texels[c]) for c in triangles[t]], fill=int(t) + 1)
    return np.asarray(image, dtype=np.int64) - 1, points, uvs, triangles, regions


def texel_size(points, uvs, triangles, size):
    """Millimetres a texel on each triangle (at `size`)."""
    a = points[triangles]
    b = uvs[triangles] * size
    area3 = 0.5 * np.linalg.norm(np.cross(a[:, 1] - a[:, 0], a[:, 2] - a[:, 0]), axis=1)
    area2 = 0.5 * np.abs(cross2(b[:, 1] - b[:, 0], b[:, 2] - b[:, 0]))
    return np.sqrt(area3 * 1e6 / np.maximum(area2, 1e-12))


def band_pass(paths, mask, mm, size):
    """The average band-pass of the skins' red channel, as a share of the
    skin's own lightness, at `size`."""
    total = np.zeros((size, size))
    for path in paths:
        image = Image.open(path).convert("RGB")
        source = image.size[0]
        red = (np.asarray(image, dtype=np.float64)[:, :, 0] / 255.0) ** 2.2
        if source != size:
            red = np.asarray(Image.fromarray(red.astype(np.float32), "F").resize((size, size), Image.BICUBIC),
                             dtype=np.float64)
        fine = masked_blur(red, mask, FINE_TEXELS * size / source)
        # The coarse band in millimetres: the median texel's size stands
        # for all (the islands' scales are within a factor of three).
        coarse = masked_blur(red, mask, COARSE_MM / np.median(mm[mask > 0]))
        total += (fine - coarse) / np.maximum(coarse, 1e-3)
    return total / len(paths)


def hair_mask(relief, head, size):
    """Where the photographs' scalp has hair painted on it: on the head,
    where the band-pass is busy (painted strands) rather than smooth."""
    busy = np.sqrt(np.maximum(blur(relief * relief, size / 256.0), 0.0))
    face = busy[head > 0]
    edge = np.percentile(face, 40) * 1.8
    mask = np.clip((busy - edge) / edge, 0.0, 1.0) * head
    return np.clip(blur(mask, size / 512.0) * 1.5, 0.0, 1.0)


def normals(height, mm):
    """A tangent-space normal map from heights in millimetres: +X along
    the texture's U, +Y up the picture (glTF's convention)."""
    gx = np.zeros_like(height)
    gy = np.zeros_like(height)
    gx[:, 1:-1] = (height[:, 2:] - height[:, :-2]) * 0.5
    gy[1:-1, :] = (height[2:, :] - height[:-2, :]) * 0.5
    scale = 1.0 / np.maximum(mm, 1e-6)
    n = np.stack([-gx * scale, gy * scale, np.ones_like(height)], axis=-1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True)


def make(folder, size=SIZE):
    model = Glb(os.path.join(folder, PARTS))
    under, points, uvs, triangles, regions = raster(model, size)
    covered = under >= 0
    mask = covered.astype(np.float64)
    mm = np.where(covered, texel_size(points, uvs, triangles, size)[np.maximum(under, 0)], 0.0)
    region = np.where(covered, regions[triangles[np.maximum(under, 0), 0]], 0)

    paths = sorted(os.path.join(folder, SKINS, f) for f in os.listdir(os.path.join(folder, SKINS))
                   if f.endswith(".jpg") and not any(word in f for word in LEFT_OUT))
    relief = band_pass(paths, mask, mm, size) * mask
    relief = LIMIT * np.tanh(relief / LIMIT)

    share = np.full(region.shape, OTHER_SHARE)
    for index, amount in REGION_SHARE.items():
        share[region == index] = amount
    share *= 1.0 - hair_mask(relief, (region == 1).astype(np.float64), size)
    # Fade out within `EDGE` texels of an island's edge.
    inside = blur(mask, EDGE / 2.0)
    share *= np.clip((inside - 0.5) * 2.0, 0.0, 1.0) * mask

    height = DEPTH_MM * relief * share
    n = normals(height, np.where(covered, mm, 1.0))
    n[~covered] = (0.0, 0.0, 1.0)
    picture = np.round((n * 0.5 + 0.5) * 255.0).astype(np.uint8)
    report = {"skins": len(paths), "size": size,
              "slope_deg_p99": round(float(np.degrees(np.arccos(np.percentile(n[covered][:, 2], 1)))), 1)}
    return Image.fromarray(picture, "RGB"), report


def embed(model, picture, material_name=MATERIAL):
    """Puts `picture` (PNG) into `model` as the material's normal map,
    replacing one it had."""
    j = model.json
    data = io.BytesIO()
    picture.save(data, format="PNG", optimize=True)
    data = data.getvalue()
    bin_ = bytearray(model.bin)
    bin_.extend(b"\0" * (-len(bin_) % 4))
    j["bufferViews"].append({"buffer": 0, "byteOffset": len(bin_), "byteLength": len(data)})
    bin_.extend(data)
    model.bin = bytes(bin_)
    j.setdefault("images", []).append({"name": "skin_normal", "mimeType": "image/png",
                                       "bufferView": len(j["bufferViews"]) - 1})
    material = next(m for m in j["materials"] if m.get("name") == material_name)
    colour = material["pbrMetallicRoughness"].get("baseColorTexture", {})
    texture = {"source": len(j["images"]) - 1}
    sampler = j["textures"][colour["index"]].get("sampler") if "index" in colour else None
    if sampler is not None:
        texture["sampler"] = sampler
    j.setdefault("textures", []).append(texture)
    material["normalTexture"] = {"index": len(j["textures"]) - 1}
    return len(data)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--size", type=int, default=SIZE)
    parser.add_argument("--picture", help="also save the map here")
    args = parser.parse_args()
    picture, report = make(args.folder, args.size)
    if args.picture:
        picture.save(args.picture)
    path = os.path.join(args.folder, PARTS)
    model = Glb(path)
    report["png_bytes"] = embed(model, picture)
    report["file_bytes"] = model.write(path)
    print("skin_detail:", json.dumps(report))


if __name__ == "__main__":
    main()
