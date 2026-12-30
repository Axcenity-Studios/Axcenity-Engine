"""Makes a pair of thin round metal glasses of our own (2026-12-29: the
avatar maker on axcenity.com reads glasses off a photo, and the commonest
pair on its test photos, a thin round wire frame, was missing; no
community pack has one that is CC0 in every file, `wardrobe.vet`).

The pair is drawn here from wire: two round rims, a bridge arched over the
nose, end pieces out to the hinges and arms back over the ears with a
slightly thicker tip, each a tube round a smooth path. It sits where
MakeHuman's round pair (`roundglasses_leopard`, by Margaret Toigo, CC0)
sits on the head, and follows the body and face sliders as that pair does:
each corner takes the joints and weights of the nearest corner of that
pair (glasses are stiff, and that pair is the same shape), and its shapes
too, then averaged with the wire's corners round it (`EVEN`): neighbouring
corners of the thin wire take theirs from different corners of the thick
leopard frame, inside and outside its rims, and without the average the
shapes rippled by up to a millimetre from corner to corner, as thick as the
wire, so the rims and arms zigzagged on the feminine frame (the avatar
maker's sheets, 2026-12-29).

    python -I round_glasses.py [<wardrobe folder>]

Writes `wardrobe/wire_round/WireRound.glb`, its item, thumbnail and cover
map. Then `eyewear_fit.py` (seats it off the brow and lashes, arms over
the ears) and `pack_shapes.py` on the new file. Plain Python (NumPy,
Pillow). Made by the Axcenity Engine contributors, and given away the same
way (CC0 1.0).
"""

import argparse
import io
import json
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import Writer, read  # noqa: E402

TEMPLATE = "roundglasses_leopard"
NAME = "WireRound"
FOLDER = "wire_round"
#: The lenses: their centres (right side; the left mirrors it), radius and
#: the frame's wrap round the face and tilt toward the cheeks (degrees).
CENTRE = np.array([0.0335, 1.6325, 0.1515])
RADIUS = 0.0205
WRAP = 6.0
TILT = 8.0
#: The wire's radius for the rims and bridge, the arms, and the arms' tips
#: (metres); corners round each tube.
WIRE = 0.0006
ARM = 0.0007
TIP = 0.0011
SIDES = 8
#: The arm's path, hinge to the end behind the ear (right side, metres):
#: along MakeHuman's round pair's arm.
ARM_PATH = [
    (0.0690, 1.6370, 0.1400), (0.0695, 1.6375, 0.1200), (0.0707, 1.6392, 0.1000),
    (0.0720, 1.6415, 0.0820), (0.0734, 1.6440, 0.0650), (0.0746, 1.6462, 0.0520),
    (0.0753, 1.6450, 0.0430), (0.0757, 1.6390, 0.0350), (0.0756, 1.6310, 0.0300),
]
TIP_FROM = 6  # the arm's points from here on are its tip
#: The shapes' moves are averaged over the wire's corners round each, with
#: this falloff (metres, Gaussian), out to three times it: wide enough to
#: span the leopard rim's thickness, small beside the arm's bend over the ear.
EVEN = 0.002
#: Polished steel, a little warm, as sRGB.
COLOUR = (150, 146, 138)
ROUGHNESS = 0.3
SOURCE = {"author": "Axcenity Engine contributors (CC0), placed as MargaretToigo's round glasses",
          "licence": "CC0-1.0", "url": "http://www.makehumancommunity.org"}


def lens_point(angle, side=1.0, out=0.0):
    """A point on the rim, `angle` (radians) round from the outer side,
    `out` (metres) beyond the rim."""
    c = CENTRE * np.array([side, 1.0, 1.0])
    r = RADIUS + out
    x = c[0] + side * r * np.cos(angle)
    y = c[1] + r * np.sin(angle)
    z = c[2] - abs(x - c[0]) * np.sign(side * (x - c[0])) * np.tan(np.radians(WRAP)) \
        + (y - c[1]) * np.tan(np.radians(TILT))
    return np.array([x, y, z])


def smooth_path(points, count):
    """`count` points along a Catmull-Rom curve through `points`."""
    p = np.asarray(points, dtype=np.float64)
    p = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    out = []
    for i in range(1, len(p) - 2):
        for t in np.linspace(0.0, 1.0, max(2, count // (len(p) - 3)), endpoint=False):
            a, b, c, d = p[i - 1], p[i], p[i + 1], p[i + 2]
            out.append(0.5 * (2 * b + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t * t
                              + (-a + 3 * b - 3 * c + d) * t ** 3))
    out.append(p[-2])
    return np.array(out)


def tube(path, radius, closed=False):
    """Corners, normals and triangles of a tube round `path` (radius a
    number or one per point)."""
    path = np.asarray(path, dtype=np.float64)
    radius = np.broadcast_to(np.asarray(radius, dtype=np.float64), (len(path),))
    n = len(path)
    ahead = np.roll(path, -1, axis=0) - np.roll(path, 1, axis=0) if closed else np.gradient(path, axis=0)
    ahead /= np.linalg.norm(ahead, axis=1, keepdims=True)
    # A frame carried along the path (parallel transport) so the tube doesn't twist.
    side = np.cross(ahead[0], [0.0, 0.0, 1.0] if abs(ahead[0][2]) < 0.9 else [0.0, 1.0, 0.0])
    side /= np.linalg.norm(side)
    corners, normals = [], []
    for i in range(n):
        side = side - ahead[i] * (side @ ahead[i])
        side /= np.linalg.norm(side)
        up = np.cross(ahead[i], side)
        for k in range(SIDES):
            a = 2 * np.pi * k / SIDES
            d = np.cos(a) * side + np.sin(a) * up
            corners.append(path[i] + radius[i] * d)
            normals.append(d)
    rings = n if closed else n - 1
    triangles = []
    for i in range(rings):
        j = (i + 1) % n
        for k in range(SIDES):
            a, b = i * SIDES + k, i * SIDES + (k + 1) % SIDES
            c, d = j * SIDES + k, j * SIDES + (k + 1) % SIDES
            triangles += [(a, c, b), (b, c, d)]
    corners, normals, triangles = np.array(corners), np.array(normals), np.array(triangles)
    if not closed:
        # Round caps: a corner at each end.
        for end, ring, sign in ((path[0], 0, -1.0), (path[-1], n - 1, 1.0)):
            centre = len(corners)
            corners = np.vstack([corners, end + sign * ahead[ring] * radius[ring] * 0.6])
            normals = np.vstack([normals, sign * ahead[ring]])
            base = ring * SIDES
            cap = [(base + k, base + (k + 1) % SIDES, centre) if sign > 0 else
                   (base + (k + 1) % SIDES, base + k, centre) for k in range(SIDES)]
            triangles = np.vstack([triangles, cap])
    return corners, normals, triangles


def frame():
    """The whole pair: corners, normals and triangles."""
    parts = []
    for side in (1.0, -1.0):
        rim = np.array([lens_point(a, side) for a in np.linspace(0, 2 * np.pi, 96, endpoint=False)])
        parts.append(tube(rim, WIRE, closed=True))
        # The end piece: from the rim's outer side a little above its middle, out and back to
        # the hinge.
        start = lens_point(np.radians(12), side)
        hinge = np.array(ARM_PATH[0]) * [side, 1, 1]
        mid = (start + hinge) / 2 + [side * 0.002, 0.001, 0.003]
        parts.append(tube(smooth_path([start, mid, hinge], 16), WIRE * 1.2))
        arm = smooth_path(np.array(ARM_PATH) * [side, 1, 1], 64)
        reach = np.linalg.norm(arm - np.array(ARM_PATH[TIP_FROM]) * [side, 1, 1], axis=1)
        tip_at = np.argmin(reach)
        radius = np.where(np.arange(len(arm)) >= tip_at, TIP, ARM)
        # The tip thickens over a few millimetres, not in a step.
        radius = np.convolve(np.pad(radius, 3, mode="edge"), np.ones(7) / 7, mode="valid")
        parts.append(tube(arm, radius))
    # The bridge: from each rim's inner side a little above its middle, arched over the nose.
    left, right = lens_point(np.radians(160), 1.0), lens_point(np.radians(160), -1.0)
    top = np.array([0.0, max(left[1], right[1]) + 0.0035, max(left[2], right[2]) + 0.0015])
    parts.append(tube(smooth_path([left, (left + top) / 2 + [0, 0.0012, 0], top,
                                   (right + top) / 2 + [0, 0.0012, 0], right], 32), WIRE))
    corners, normals, triangles, start = [], [], [], 0
    for c, n, t in parts:
        corners.append(c)
        normals.append(n)
        triangles.append(t + start)
        start += len(c)
    return np.vstack(corners), np.vstack(normals), np.vstack(triangles)


def thumbnail(corners, triangles, size=256):
    """The pair from the front, a little from above: its faces filled in the metal's colour,
    lit from the upper left, nearer faces over further ones."""
    from PIL import ImageDraw

    turn = np.radians(-15.0)
    rot = np.array([[1, 0, 0], [0, np.cos(turn), -np.sin(turn)], [0, np.sin(turn), np.cos(turn)]])
    p = (corners - corners.mean(axis=0)) @ rot.T
    scale = size * 0.9 / (p[:, 0].max() - p[:, 0].min())
    xy = np.c_[size / 2 + p[:, 0] * scale, size / 2 - p[:, 1] * scale]
    picture = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(picture)
    light = np.array([-0.4, 0.6, 0.7]) / np.linalg.norm([-0.4, 0.6, 0.7])
    order = np.argsort(p[triangles].mean(axis=1)[:, 2])
    for t in triangles[order]:
        a, b, c = p[t]
        n = np.cross(b - a, c - a)
        n /= max(1e-12, np.linalg.norm(n))
        shade = 0.35 + 0.65 * abs(float(n @ light))
        draw.polygon([tuple(xy[i]) for i in t], fill=tuple(int(v * shade) for v in COLOUR) + (255,))
    return picture


def evening(corners, falloff=EVEN):
    """The weights that average a move over the corners round each (Gaussian
    `falloff`, out to three times it): `evening(c) @ delta`. A move the
    whole pair shares, or a slow bend along an arm, stays as it was."""
    gap = np.sqrt(((corners[:, None, :] - corners[None]) ** 2).sum(axis=2))
    weight = np.exp(-((gap / falloff) ** 2))
    weight[gap > 3 * falloff] = 0.0
    return weight / weight.sum(axis=1, keepdims=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", nargs="?", default=os.path.join(HERE, "wardrobe"))
    args = parser.parse_args()
    src = os.path.join(args.folder, TEMPLATE)
    template_file = next(f for f in os.listdir(src) if f.endswith(".glb"))
    model = Glb(os.path.join(src, template_file))
    primitive = model.json["meshes"][0]["primitives"][0]
    attrs = primitive["attributes"]
    places = read(model, attrs["POSITION"]).astype(np.float64)
    corners, normals, triangles = frame()
    near = np.argmin(((corners[:, None, :] - places[None]) ** 2).sum(axis=2), axis=1)

    writer = Writer(model)
    new = {"POSITION": writer.dense(corners, np.float32, bounds=True),
           "NORMAL": writer.dense(normals, np.float32),
           "TEXCOORD_0": writer.dense(np.full((len(corners), 2), 0.5), np.float32)}
    for key in ("_AXCENITY_SKIN_UV", "JOINTS_0", "WEIGHTS_0"):
        values = read(model, attrs[key])
        accessor = model.json["accessors"][attrs[key]]
        kind = values.dtype
        new[key] = writer.dense(values[near], kind, normalized=accessor.get("normalized", False))
    targets = []
    even = evening(corners)
    for target in primitive["targets"]:
        delta = even @ read(model, target["POSITION"]).astype(np.float64)[near]
        targets.append({"POSITION": writer.dense(delta, np.float32, bounds=True)})
    primitive["attributes"] = new
    primitive["targets"] = targets
    primitive["indices"] = writer.dense(triangles.reshape(-1, 1), np.uint32, target=34963)
    model.bin = bytes(writer.bin)

    # One small picture of the metal's colour: the frame has no painting.
    picture = Image.new("RGB", (4, 4), COLOUR)
    out = io.BytesIO()
    picture.save(out, format="PNG")
    binary = bytearray(model.bin)
    binary.extend(b"\0" * (-len(binary) % 4))
    model.json["bufferViews"].append({"buffer": 0, "byteOffset": len(binary), "byteLength": out.tell()})
    binary.extend(out.getvalue())
    model.bin = bytes(binary)
    material = model.json["materials"][0]
    image = model.json["images"][model.json["textures"][material["pbrMetallicRoughness"]["baseColorTexture"]["index"]]["source"]]
    image["bufferView"] = len(model.json["bufferViews"]) - 1
    image["mimeType"] = "image/png"
    material.pop("alphaMode", None)
    material.pop("alphaCutoff", None)
    material["name"] = NAME
    material["pbrMetallicRoughness"]["metallicFactor"] = 1.0
    material["pbrMetallicRoughness"]["roughnessFactor"] = ROUGHNESS
    material["extras"] = {"axcenity_head_width": 1, "axcenity_made_here": "round_glasses.py"}
    old = os.path.splitext(template_file)[0]
    for node in model.json["nodes"]:
        if node.get("name") == old:
            node["name"] = NAME
    model.json["meshes"][0]["name"] = NAME

    target = os.path.join(args.folder, FOLDER)
    os.makedirs(target, exist_ok=True)
    model.write(os.path.join(target, NAME + ".glb"))
    item_file = next(f for f in os.listdir(src) if f.endswith(".item.json"))
    with open(os.path.join(src, item_file), encoding="utf-8") as f:
        item = json.load(f)
    item.update(id="axcenity/glasses-wire-round", label="Thin round metal glasses",
                model={"file": NAME + ".glb", "object": item["model"]["object"].rsplit("/", 1)[0] + "/" + NAME},
                cover_map=NAME + ".cover.png", materials=[{"name": NAME, "shading": "standard"}],
                tags=["glasses", "metal", "round", "unisex"], thumbnail=NAME + ".png", source=SOURCE)
    # Glasses hide no skin: the cover map is empty.
    Image.new("RGB", (64, 64), (0, 0, 0)).save(os.path.join(target, NAME + ".cover.png"))
    thumbnail(corners, triangles).save(os.path.join(target, NAME + ".png"))
    with open(os.path.join(target, NAME + ".item.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(item, f, indent=2)
        f.write("\n")
    print(f"round_glasses: {len(corners)} corners, {len(triangles)} triangles, {len(targets)} shapes")


if __name__ == "__main__":
    main()
