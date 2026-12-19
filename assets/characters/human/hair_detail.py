"""Gives each hairstyle the maps the Hair model reads besides its colour:
a normal map, a data map and finer strands.

`hair.py` converts MakeHuman's hairstyles with a colour map and a flow map
only. Without a normal map the engine works out no tangents for a mesh
(`assets`, `model.rs`: only for a material with one), so the Hair model lit
every strand along one fixed direction of the model, whatever its flow map
said (`docs/rendering/hair.md`, "mesh tangents"), and the highlights lay
across the hair as bands; with no data map every strand had the same
highlight shift, root and tip. And the painted strands are coarse: a
strand of the painting is 4 to 8 texels wide (Paul, 2026-12-18: some of
the hairstyles look fine, others not too good).

This reads each hairstyle's own files and adds, at the colour map's size:

- **Strands**: white noise drawn out along the flow map (line integral
  convolution, `LENGTH` texels each way), so each texel belongs to a thin
  strand running the way the painting runs. (Not drawn into the colour
  map: a PNG of it was three times as large, and the relief and each
  strand's own highlight shift already break the colour up.)
- **The normal map**: the strands as relief, across their direction (a
  strand is a rounded ridge), plus the painting's own light and dark.
- **The data map** (`docs/rendering/hair.md`): R root to tip, the surface
  distance from the hairstyle's crown (its highest corner) over the
  longest such distance; G a value per strand (a coarser convolution, so
  neighbouring strands differ); B a streak mask (a few wide strands); A
  the strands' occlusion, darker where the hair lies close to the head.

    python hair_detail.py [--folder hair]      (numpy and Pillow, no Blender)

It takes about two minutes a hairstyle and adds 2 to 3 MB to each file. It
rewrites each `hair/<name>/<Name>.glb` in place and marks it
(`extras.axcenity_hair_detail` on its material), so a second run changes
nothing. Run it after `hair.py` and `take_library.py`.
"""

import argparse
import heapq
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

FOLDER = "hair"
MARK, VERSION = "axcenity_hair_detail", 1
#: How far each strand's noise is drawn out along the flow, each way
#: (texels of a 2048 map).
LENGTH = 28
#: The relief: how high a strand stands over its neighbours, and how much
#: of the painting's light and dark is relief too (texel units).
STRAND_HEIGHT = 1.6
PAINT_HEIGHT = 3.0
#: Where the occlusion is darkest (the hair touching the head) and how far
#: off the head it has lifted fully (metres).
AO_LEAST, AO_REACH = 0.55, 0.025
SEED = 20261218
#: The normal map is stored as JPEG (a PNG of strand relief was four times
#: as large), the data map at half the colour map's size.
JPEG_QUALITY = 92
DATA_SHRINK = 2
#: How far the strands' direction is smoothed (texels of a 2048 map).
FLOW_SIGMA = 12.0


def blur(values, sigma):
    h, w = values.shape
    fy = np.fft.fftfreq(h)[:, None]
    fx = np.fft.rfftfreq(w)[None, :]
    return np.fft.irfft2(np.fft.rfft2(values) * np.exp(-2.0 * (np.pi * sigma) ** 2 * (fx * fx + fy * fy)),
                         s=values.shape)


def strand_flow(light, alpha, radius):
    """The way the painted strands run at each texel, as a flow map's two
    channels (`docs/rendering/hair.md`, each `0.5 + 0.5 * d`): the
    structure tensor's quiet axis (across a strand the brightness changes,
    along it it doesn't), smoothed over `radius` texels, pointing down the
    texture where it can (nothing in a painting says which end is the
    root), and straight down where the painting says nothing.

    Worked in floating point: `hair.py` first smoothed the tensor through
    8-bit pictures, where the squared gradients rounded to the same grey
    everywhere, so every hairstyle's flow map came out one direction
    across the whole texture (found 2026-12-19 tracing cards along it)."""
    gy, gx = np.gradient(light * alpha)
    xx, yy, xy = blur(gx * gx, radius), blur(gy * gy, radius), blur(gx * gy, radius)
    across = 0.5 * np.arctan2(2.0 * xy, xx - yy)
    dx, dy = -np.sin(across), np.cos(across)
    flip = (dy < 0) | ((dy == 0) & (dx < 0))
    dx, dy = np.where(flip, -dx, dx), np.where(flip, -dy, dy)
    strength = np.sqrt((xx - yy) ** 2 + 4.0 * xy ** 2)
    quiet = (strength < strength.max() * 1e-3) | (blur(alpha, radius) < 0.05)
    dx, dy = np.where(quiet, 0.0, dx), np.where(quiet, 1.0, dy)
    return np.stack([0.5 + 0.5 * dx, 0.5 + 0.5 * dy], axis=-1)


def sample(field, x, y):
    """Bilinear samples of `field` (h, w[, c]) at float texel places,
    wrapping round."""
    h, w = field.shape[:2]
    x0 = np.floor(x).astype(np.int64)
    y0 = np.floor(y).astype(np.int64)
    fx, fy = x - x0, y - y0
    x0 %= w
    y0 %= h
    x1, y1 = (x0 + 1) % w, (y0 + 1) % h
    if field.ndim == 3:
        fx, fy = fx[..., None], fy[..., None]
    return ((field[y0, x0] * (1 - fx) + field[y0, x1] * fx) * (1 - fy)
            + (field[y1, x0] * (1 - fx) + field[y1, x1] * fx) * fy)


def convolve(noise, flow, length):
    """Line integral convolution: each texel the average of `noise` along
    the flow through it, `length` steps each way (a tent, so strands fade
    at their ends rather than stop)."""
    h, w = noise.shape
    total = noise.copy()
    weight = np.ones_like(noise)
    for direction in (1.0, -1.0):
        y, x = np.mgrid[0:h, 0:w].astype(np.float64)
        for step in range(1, length + 1):
            d = sample(flow, x, y)
            x = x + direction * d[..., 0]
            y = y + direction * d[..., 1]
            k = 1.0 - step / (length + 1.0)
            total += k * sample(noise, x, y)
            weight += k
    return total / weight


def raster(uvs, triangles, size):
    """For each texel: the triangle under it (-1 for none) and its
    barycentric weights."""
    image = Image.new("I", (size, size), 0)
    draw = ImageDraw.Draw(image)
    texels = uvs * size
    for t, tri in enumerate(triangles):
        draw.polygon([tuple(texels[c]) for c in tri], fill=t + 1)
    under = np.asarray(image, dtype=np.int64) - 1
    ys, xs = np.nonzero(under >= 0)
    tri = triangles[under[ys, xs]]
    a, b, c = (texels[tri[:, k]] for k in range(3))
    p = np.stack([xs + 0.5, ys + 0.5], axis=1)
    v0, v1, v2 = b - a, c - a, p - a
    d = v0[:, 0] * v1[:, 1] - v0[:, 1] * v1[:, 0]
    d = np.where(np.abs(d) < 1e-12, 1e-12, d)
    wb = (v2[:, 0] * v1[:, 1] - v2[:, 1] * v1[:, 0]) / d
    wc = (v0[:, 0] * v2[:, 1] - v0[:, 1] * v2[:, 0]) / d
    bary = np.clip(np.stack([1 - wb - wc, wb, wc], axis=1), 0.0, 1.0)
    bary /= np.maximum(bary.sum(axis=1, keepdims=True), 1e-9)
    return under, ys, xs, tri, bary


def crown_distance(points, triangles):
    """Each corner's distance over the surface from the highest corner (the
    crown: where a hairstyle's strands come from, near enough), corners at
    one place welded first."""
    keys = np.round(points * 1e5).astype(np.int64)
    _, place, = np.unique(keys, axis=0, return_inverse=True)[:2]
    place = place.reshape(-1)
    count = place.max() + 1
    where = np.zeros((count, 3))
    where[place] = points
    near = [[] for _ in range(count)]
    for tri in place[triangles]:
        for k in range(3):
            a, b = int(tri[k]), int(tri[(k + 1) % 3])
            length = float(np.linalg.norm(where[a] - where[b]))
            near[a].append((b, length))
            near[b].append((a, length))
    distance = np.full(count, np.inf)
    start = int(np.argmax(where[:, 1]))
    distance[start] = 0.0
    queue = [(0.0, start)]
    while queue:
        d, a = heapq.heappop(queue)
        if d > distance[a]:
            continue
        for b, length in near[a]:
            if d + length < distance[b]:
                distance[b] = d + length
                heapq.heappush(queue, (d + length, b))
    # Pieces not joined to the crown (a loose strand) take their height.
    loose = ~np.isfinite(distance)
    if loose.any():
        top = where[:, 1].max()
        distance[loose] = top - where[loose, 1]
    return distance[place]


def head_distance(points):
    """How far each corner is off the head, roughly: its distance from the
    head's middle less the head's radius there (an ellipsoid about the
    default head)."""
    middle = np.array([0.0, 1.655, 0.015])
    radii = np.array([0.078, 0.112, 0.098])
    scaled = (points - middle) / radii
    r = np.linalg.norm(scaled, axis=1)
    return np.clip((r - 1.0) * radii.mean(), 0.0, None)


def image_of(model, index):
    texture = model.json["textures"][index]
    data = model.view(model.json["images"][texture["source"]]["bufferView"])
    return Image.open(io.BytesIO(data))


def add_image(model, picture, name, data, jpeg=False):
    """Appends `picture` to the file as a texture (PNG, or JPEG where its
    noise would make a PNG several times larger) and returns its index."""
    j = model.json
    out = io.BytesIO()
    if jpeg:
        picture.save(out, format="JPEG", quality=JPEG_QUALITY)
    else:
        picture.save(out, format="PNG", optimize=True)
    data.extend(b"\0" * (-len(data) % 4))
    j["bufferViews"].append({"buffer": 0, "byteOffset": len(data), "byteLength": out.tell()})
    data.extend(out.getvalue())
    j["images"].append({"name": name, "mimeType": "image/jpeg" if jpeg else "image/png",
                        "bufferView": len(j["bufferViews"]) - 1})
    texture = {"source": len(j["images"]) - 1}
    if j.get("samplers"):
        texture["sampler"] = 0
    j["textures"].append(texture)
    return len(j["textures"]) - 1


def detail(path):
    model = Glb(path)
    material = model.json["materials"][0]
    extras = material.setdefault("extras", {})
    if extras.get(MARK, 0) >= VERSION:
        return None
    primitive = model.json["meshes"][0]["primitives"][0]
    points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    uvs = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)

    colour_texture = material["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    colour = np.asarray(image_of(model, colour_texture).convert("RGBA"), dtype=np.float64) / 255.0
    size = colour.shape[0]
    scale = size / 2048.0
    alpha = colour[..., 3]
    light = colour[..., :3] @ np.array([0.2126, 0.7152, 0.0722])
    # The flow map, worked out again from the painting (`strand_flow`).
    flow_map = strand_flow(light, alpha, FLOW_SIGMA * scale)
    flow = flow_map * 2.0 - 1.0
    flow /= np.maximum(np.linalg.norm(flow, axis=-1, keepdims=True), 1e-6)
    rng = np.random.default_rng(SEED)

    # Strands: fine noise along the flow; clumps: coarser noise along it.
    length = max(4, int(round(LENGTH * scale)))
    fine = convolve(rng.random((size, size)), flow, length)
    fine = (fine - fine.mean()) / max(fine.std(), 1e-6)
    # (At the data map's size: it is only stored there.)
    small = size // DATA_SHRINK
    small_flow = flow[::DATA_SHRINK, ::DATA_SHRINK]
    coarse = convolve(blur(rng.random((small, small)), 3.0 * scale / DATA_SHRINK), small_flow, length)
    coarse = (coarse - coarse.min()) / max(np.ptp(coarse), 1e-6)
    coarse = np.asarray(Image.fromarray(coarse.astype(np.float32), "F").resize((size, size), Image.BILINEAR),
                        dtype=np.float64)

    hair = alpha > 0.02

    # The relief: strands as ridges plus the painting's light and dark.
    painted = light - blur(light * alpha, 6.0 * scale) / np.maximum(blur(alpha, 6.0 * scale), 1e-3)
    height = STRAND_HEIGHT * fine + PAINT_HEIGHT * painted * 10.0
    height *= hair
    gx = np.zeros_like(height)
    gy = np.zeros_like(height)
    gx[:, 1:-1] = (height[:, 2:] - height[:, :-2]) * 0.5
    gy[1:-1, :] = (height[2:, :] - height[:-2, :]) * 0.5
    n = np.stack([-gx * 0.25, gy * 0.25, np.ones_like(height)], axis=-1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    normal = Image.fromarray(np.round((n * 0.5 + 0.5) * 255).astype(np.uint8), "RGB")

    # The data map.
    under, ys, xs, tri, bary = raster(uvs, triangles, size)
    from_crown = crown_distance(points, triangles)
    from_crown /= max(from_crown.max(), 1e-6)
    off_head = head_distance(points)
    root_tip = np.full((size, size), 0.5)
    lift = np.full((size, size), AO_REACH)
    root_tip[ys, xs] = (from_crown[tri] * bary).sum(axis=1)
    lift[ys, xs] = (off_head[tri] * bary).sum(axis=1)
    # Spread past the islands' edges so filtering doesn't pull in 0.5.
    for values in (root_tip, lift):
        inside = (under >= 0).astype(np.float64)
        spread = blur(values * inside, 4.0 * scale) / np.maximum(blur(inside, 4.0 * scale), 1e-6)
        values[under < 0] = spread[under < 0]
    occlusion = AO_LEAST + (1.0 - AO_LEAST) * np.clip(lift / AO_REACH, 0.0, 1.0)
    occlusion *= np.clip(0.85 + 0.15 * np.tanh(fine), 0.0, 1.0)
    streaks = np.clip((coarse - 0.72) / 0.1, 0.0, 1.0)
    data = np.stack([root_tip, coarse, streaks, occlusion], axis=-1)
    data_image = Image.fromarray(np.round(np.clip(data, 0, 1) * 255).astype(np.uint8), "RGBA")
    data_image = data_image.resize((size // DATA_SHRINK, size // DATA_SHRINK), Image.LANCZOS)

    binary = bytearray(model.bin)
    normal_index = add_image(model, normal, "Hair_Normal", binary, jpeg=True)
    data_index = add_image(model, data_image, "Hair_Data", binary)
    flow_picture = np.dstack([flow_map, np.zeros((size, size))])
    flow_index = add_image(model, Image.fromarray(np.round(flow_picture * 255).astype(np.uint8), "RGB"),
                           "Hair_Flow", binary)
    model.bin = bytes(binary)
    material["normalTexture"] = {"index": normal_index}
    extras["axcenity_hair_data"] = {"index": data_index}
    extras["axcenity_hair_flow"] = {"index": flow_index}
    extras[MARK] = VERSION
    return {"bytes": model.write(path), "size": size}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=os.path.join(HERE, FOLDER))
    parser.add_argument("--only", action="append", help="only hairstyles whose folder has this in its name")
    args = parser.parse_args()
    for name in sorted(os.listdir(args.folder)):
        folder = os.path.join(args.folder, name)
        if not os.path.isdir(folder) or (args.only and not any(o in name for o in args.only)):
            continue
        for file in sorted(os.listdir(folder)):
            if file.endswith(".glb"):
                report = detail(os.path.join(folder, file))
                print(f"hair_detail: {name}/{file}:", "already done" if report is None else json.dumps(report))


if __name__ == "__main__":
    main()
