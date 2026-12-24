"""Gives the eyes a wet look.

MakeHuman's eye is a ball with the iris painted on it and, round it, a
second, slightly larger shell for the cornea, mapped onto a see-through
disc of the eye texture. The build drew the whole eye as one cut-out
material at roughness 0.6: the shell was cut away, and the eye was too
rough to catch a highlight (Paul, 2026-12-22, after comparing
Humanoit's eyes: a clear cornea, an iris with depth, a wet look).

This step, in plain Python:

- **The ball is the wet surface.** `Eyes` was a cut-out only for the
  shell's sake; it is opaque now, at roughness 0.08 (the tear film over
  the iris and the white; of 0.075 to 0.3 in the engine, the smoothest
  looked wettest), so the whole eye reflects the sky and the
  lamps alike and catches the sun's glint.
- **The shell is left out.** Versions 1 and 2 drew it as a clear
  `Cornea` over the iris (at opacity 0, which the renderer doesn't draw
  at all, then at 0.01). Drawn, it was a grey film with hard edges at the
  limbus, where it ended and the rougher white began, and a bright rim
  along its edge seen from the side: a cornea reflects about 4 % of the
  sky straight on, more toward its edge, and nothing round it reflected
  the same (in-engine captures, 2026-12-23). The shell's triangles are
  dropped, so the file has no `Cornea`.
- **The iris is brown** (version 4, 2026-12-24). MakeHuman's `brown_eye`
  is painted a saturated red-brown (its iris averages sRGB 69, 15, 3),
  which read as red eyes in every picture beside Paul's reference sheet,
  whose irises average 49, 33, 28 and 59, 39, 30. Each iris texel keeps
  its lightness (so the fibres, the dark rim and the pupil stay) times
  `IRIS_LIGHT`, in the reference's hue (`IRIS_HUE`), darker toward its rim
  (`RIM_DARK`), fading back to the painting just past the iris's edge; the
  pupil is drawn two thirds as wide (`PUPIL_SQUEEZE`; MakeHuman's read as
  a large black disc against his dark iris).
- **The lower lashes are softer** (version 4): MakeHuman's `eyelashes01`
  paints them as a few thick, separate hairs, which read as spikes under
  the eye beside Paul's reference. The lashes' map keeps `LOWER_LASHES` of
  its opacity where only the lower lids' cards sample it.
- **The iris keeps its depth.** MakeHuman's ball carries its iris as a
  disc set back about 1 mm from the front of the white, so it already
  shifts against the eye's reflections as the view turns.

It rewrites `HumanParts.glb` in place and marks it (`extras.axcenity_eyes`
on the armature), so a second run changes nothing (a file of version 1
or 2 loses its cornea primitive), and takes `Cornea` out of the
materials `Human.build.json` records (run `manifests.py` after it):

    python eyes.py            (no Blender needed)
    python eyes.py --check    (fails while the base still has the old eyes)

Run it after `skin_detail.py` and before `default_model.py`, which takes
the eyes from `HumanParts.glb`.
"""

import argparse
import io
import json
import os
import sys

import numpy as np
from PIL import Image, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import Writer, armature, read  # noqa: E402
from brows import write_positions  # noqa: E402

PARTS = "HumanParts.glb"
DATA = "Human.build.json"
MARK = "axcenity_eyes"
#: 1 and 2 drew the shell as a clear cornea; 3 leaves it out; 4 makes the
#: iris brown.
VERSION = 4
#: The ball's material: opaque, and wet.
BALL_ROUGHNESS = 0.08
#: The material versions 1 and 2 gave the shell.
CORNEA = "Cornea"
#: A texel of the iris: far from the white's grey (saturated) or dark.
IRIS_SATURATION, IRIS_DARK = 0.35, 0.35
#: The iris's new hue (linear-light shares that sum to one: the reference's
#: average iris), how much lighter than the painting's lightness it is, and
#: over what share of its radius past its edge it fades back.
IRIS_HUE = np.array([0.57, 0.27, 0.16])
IRIS_LIGHT = 0.55
IRIS_EDGE = (1.05, 1.3)
#: The pupil drawn smaller: each iris texel at radius r takes the
#: painting's at R (r / R) ** PUPIL_SQUEEZE (R the iris's radius), so
#: MakeHuman's wide pupil is two thirds as wide and the iris round it
#: stays whole. And the iris's rim darker toward its edge (a limbal ring),
#: from `RIM_FROM` of its radius, by `RIM_DARK` at the edge.
PUPIL_SQUEEZE = 0.72
#: How far behind the white's sphere the iris lies (metres). MakeHuman's
#: iris is a bowl down to 3 mm deep at the pupil, made to sit behind a
#: cornea; with none drawn, its rim showed as a hard-edged hole with a
#: bright wall, and through a smile's narrowed lids the iris read as a box.
IRIS_BACK = 0.0003
RIM_FROM, RIM_DARK = 0.8, 0.45
#: The iris's edge softened: over this band of its radius each texel is
#: mixed with the map blurred by `EDGE_BLUR` of the radius (the painting's
#: edge is a hard line where a real limbus fades into the white).
EDGE_BAND, EDGE_BLUR = (0.95, 1.2), 0.05
#: The white's tint (linear) next to the iris and toward the eye's corners
#: (from `WHITE_FROM` to `WHITE_TO` iris radii out): MakeHuman's white is a
#: cool grey with a painted orange ring round the iris; Paul's reference is
#: warmer, pinker toward the corners.
WHITE_NEAR, WHITE_FAR = np.array([0.95, 0.9, 0.86]), np.array([0.92, 0.76, 0.72])
WHITE_FROM, WHITE_TO = 1.3, 3.0
#: The share of their opacity the lower lashes keep.
LOWER_LASHES = 0.55
#: The lashes' alpha cut-off (glTF's 0.5 by default): lower, the upper
#: lashes read as one soft dark line instead of separate spikes.
LASH_CUTOFF = 0.35


def marked(model):
    return (armature(model).get("extras") or {}).get(MARK, 0)


def eye_texture(model, material):
    """The eye material's colour map, as floats 0 to 1 (RGBA)."""
    texture = model.json["materials"][material]["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    image = model.json["images"][model.json["textures"][texture]["source"]]
    data = model.view(image["bufferView"])
    return np.asarray(Image.open(io.BytesIO(data)).convert("RGBA"), dtype=np.float32) / 255.0


def texel(image, uvs):
    """The texels at texture coordinates `uvs` (nearest)."""
    height, width = image.shape[:2]
    x = np.clip((uvs[:, 0] * width).astype(int), 0, width - 1)
    y = np.clip((uvs[:, 1] * height).astype(int), 0, height - 1)
    return image[y, x]


def sphere(points):
    """The sphere nearest `points`: its middle and radius (least squares)."""
    a = np.c_[2.0 * points, np.ones(len(points))]
    b = (points ** 2).sum(axis=1)
    x = np.linalg.lstsq(a, b, rcond=None)[0]
    middle = x[:3]
    return middle, float(np.sqrt(x[3] + middle @ middle))


def iris_of(image, uvs):
    """The painted iris of the eye whose ball has texture coordinates
    `uvs`: its middle and radius in texture space, from the iris texels
    inside the ball's island."""
    height, width = image.shape[:2]
    low, high = uvs.min(axis=0), uvs.max(axis=0)
    x0, x1 = int(low[0] * width), int(np.ceil(high[0] * width))
    y0, y1 = int(low[1] * height), int(np.ceil(high[1] * height))
    rgb = image[y0:y1, x0:x1, :3]
    brightest, darkest = rgb.max(axis=2), rgb.min(axis=2)
    saturation = (brightest - darkest) / np.maximum(brightest, 1e-3)
    iris = (saturation > IRIS_SATURATION) | (brightest < IRIS_DARK)
    ys, xs = np.nonzero(iris)
    if len(xs) == 0:
        raise ValueError("no painted iris found on an eye")
    middle = np.array([(xs.mean() + x0 + 0.5) / width, (ys.mean() + y0 + 0.5) / height])
    radius = float(np.sqrt(len(xs) / np.pi)) / width
    return middle, radius


def change_eyes(model, report):
    mesh = next(m for m in model.json["meshes"] if m.get("name") == "Eyes")
    if len(mesh["primitives"]) != 1:
        raise ValueError("the Eyes mesh should have one primitive before this step")
    primitive = mesh["primitives"][0]
    attributes = primitive["attributes"]
    position = read(model, attributes["POSITION"]).astype(np.float64)
    uv = read(model, attributes["TEXCOORD_0"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    image = eye_texture(model, primitive["material"])

    # The cornea is the shell mapped onto the see-through disc.
    cornea = texel(image, uv)[:, 3] < 0.5
    in_cornea = cornea[triangles]
    if (in_cornea.any(axis=1) & ~in_cornea.all(axis=1)).any():
        raise ValueError("a triangle joins the ball and the cornea")
    shell = in_cornea.all(axis=1)

    # MakeHuman's ball already has its iris as a disc set back from the
    # white, and the shell's dome stands in front of it: measured here.
    sides = []
    for side in (1.0, -1.0):
        ball = (np.sign(position[:, 0]) == side) & ~cornea
        middle, radius = sphere(position[ball])
        iris_uv, iris_radius = iris_of(image, uv[ball])
        iris = ball & (np.linalg.norm(uv - iris_uv, axis=1) < 0.5 * iris_radius)
        axis = position[iris].mean(axis=0) - middle
        axis /= np.linalg.norm(axis)
        along = (position - middle) @ axis
        front = float(along[(np.sign(position[:, 0]) == side) & cornea].max())
        sides.append({"ball_radius_mm": round(radius * 1000, 2),
                      "white_front_mm": round((float(along[ball].max()) - float(along[iris].mean())) * 1000, 2),
                      "cornea_front_to_iris_mm": round((front - float(along[iris].mean())) * 1000, 2)})

    writer = Writer(model)
    index_kind = np.uint16 if len(position) < 65536 else np.uint32
    primitive["indices"] = writer.dense(triangles[~shell].reshape(-1, 1), index_kind, target=34963)
    writer.done()

    ball = model.json["materials"][primitive["material"]]
    ball.pop("alphaMode", None)
    ball.pop("alphaCutoff", None)
    ball.setdefault("pbrMetallicRoughness", {})["roughnessFactor"] = BALL_ROUGHNESS

    report.update({"eyes": sides, "ball_triangles": int((~shell).sum()),
                   "shell_triangles_left_out": int(shell.sum())})


def to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(c):
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 0) ** (1 / 2.4) - 0.055)


def brown_iris(model, report):
    """Version 4: each iris painted in `IRIS_HUE` at its own lightness."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == "Eyes")
    primitive = mesh["primitives"][0]
    position = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    uv = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
    image = eye_texture(model, primitive["material"])
    height, width = image.shape[:2]
    ys, xs = np.mgrid[0:height, 0:width]
    keep = np.ones((height, width), np.float32)
    for side in (1.0, -1.0):
        middle, radius = iris_of(image, uv[np.sign(position[:, 0]) == side])
        out = np.hypot((xs + 0.5) / width - middle[0], (ys + 0.5) / height - middle[1]) / radius
        edge = np.clip((out - IRIS_EDGE[0]) / (IRIS_EDGE[1] - IRIS_EDGE[0]), 0.0, 1.0)
        keep = np.minimum(keep, edge * edge * (3 - 2 * edge))
    source = image.copy()
    rim = np.ones((height, width), np.float32)
    for side in (1.0, -1.0):
        middle, radius = iris_of(source, uv[np.sign(position[:, 0]) == side])
        dx, dy = (xs + 0.5) / width - middle[0], (ys + 0.5) / height - middle[1]
        r = np.hypot(dx, dy) / radius
        inside = r < 1.0
        scale = np.where(inside, np.power(np.maximum(r, 1e-6), PUPIL_SQUEEZE) / np.maximum(r, 1e-6), 1.0)
        sx = np.clip(((middle[0] + dx * scale) * width - 0.5).astype(int), 0, width - 1)
        sy = np.clip(((middle[1] + dy * scale) * height - 0.5).astype(int), 0, height - 1)
        image[inside] = source[sy[inside], sx[inside]]
        t = np.clip((r - RIM_FROM) / (1.0 - RIM_FROM), 0.0, 1.0)
        rim = np.where(r < IRIS_EDGE[1], np.minimum(rim, 1.0 - RIM_DARK * t * t), rim)
    # The iris brought up to just behind the white, facing out of it.
    normals = read(model, primitive["attributes"]["NORMAL"]).astype(np.float64)
    for side in (1.0, -1.0):
        ball = np.sign(position[:, 0]) == side
        middle, radius = iris_of(source, uv[ball])
        out = np.linalg.norm(uv - middle, axis=1) / radius
        centre, size = sphere(position[ball & (out > 1.4)])
        bowl = ball & (out < 1.4)
        away = position[bowl] - centre
        reach = np.linalg.norm(away, axis=1)
        target = size - IRIS_BACK * np.clip((1.4 - out[bowl]) / 0.4, 0.0, 1.0)
        position[bowl] = centre + away / reach[:, None] * np.maximum(reach, target)[:, None]
        normals[bowl] = away / reach[:, None]
    write_positions(model, primitive["attributes"]["POSITION"], position)
    write_positions(model, primitive["attributes"]["NORMAL"], normals)
    linear = to_linear(image[..., :3])
    blurred = linear.copy()
    for side in (1.0, -1.0):
        middle, radius = iris_of(source, uv[np.sign(position[:, 0]) == side])
        sigma = EDGE_BLUR * radius * width
        soft = np.asarray(Image.fromarray(np.clip(linear * 255, 0, 255).astype(np.uint8)).filter(
            ImageFilter.GaussianBlur(sigma)), dtype=np.float32) / 255.0
        r = np.hypot((xs + 0.5) / width - middle[0], (ys + 0.5) / height - middle[1]) / radius
        band = np.clip(1.0 - np.abs(r - (EDGE_BAND[0] + EDGE_BAND[1]) / 2) / ((EDGE_BAND[1] - EDGE_BAND[0]) / 2), 0, 1)
        blurred = blurred * (1 - band[..., None]) + soft * band[..., None]
    linear = blurred
    light = linear @ np.array([0.2126, 0.7152, 0.0722])
    brown = (light * rim)[..., None] * IRIS_LIGHT * IRIS_HUE / (IRIS_HUE @ np.array([0.2126, 0.7152, 0.0722]))
    # The white: its grey (the painting's lightness, no hue) in the warm tint.
    out_r = np.full((height, width), 9.0, np.float32)
    for side in (1.0, -1.0):
        middle, radius = iris_of(source, uv[np.sign(position[:, 0]) == side])
        out_r = np.minimum(out_r, np.hypot((xs + 0.5) / width - middle[0], (ys + 0.5) / height - middle[1]) / radius)
    toward = np.clip((out_r - WHITE_FROM) / (WHITE_TO - WHITE_FROM), 0.0, 1.0)[..., None]
    white = light[..., None] / (WHITE_NEAR @ np.array([0.2126, 0.7152, 0.0722])) * (WHITE_NEAR * (1 - toward) + WHITE_FAR * toward)
    white = white * (WHITE_NEAR @ np.array([0.2126, 0.7152, 0.0722]))
    sclera = (out_r < 9.0)[..., None]
    base = np.where(sclera, np.clip(white, 0, 1), linear)
    rgb = base * keep[..., None] + np.clip(brown, 0, 1) * (1 - keep[..., None])
    out = np.clip(to_srgb(rgb) * 255 + 0.5, 0, 255).astype(np.uint8)
    texture = model.json["materials"][primitive["material"]]["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    record = model.json["images"][model.json["textures"][texture]["source"]]
    alpha = np.clip(image[..., 3] * 255 + 0.5, 0, 255).astype(np.uint8)
    data = io.BytesIO()
    Image.fromarray(np.dstack([out, alpha]), "RGBA").save(data, "PNG")
    writer = Writer(model)
    record["bufferView"] = writer._view(data.getvalue())
    record["mimeType"] = "image/png"
    writer.done()
    iris = keep < 0.5
    report["iris_srgb"] = [int(v) for v in out[iris].mean(axis=0)]


def triangle_mask(uv, triangles, size):
    """The texels of a `size` map that `triangles` (by `uv`) cover."""
    height, width = size
    mask = np.zeros((height, width), bool)
    for tri in uv[triangles]:
        lo = np.floor(tri.min(axis=0) * [width, height]).astype(int)
        hi = np.ceil(tri.max(axis=0) * [width, height]).astype(int) + 1
        x0, x1 = max(lo[0], 0), min(hi[0], width)
        y0, y1 = max(lo[1], 0), min(hi[1], height)
        if x1 <= x0 or y1 <= y0:
            continue
        ys, xs = np.mgrid[y0:y1, x0:x1]
        p = np.stack([(xs + 0.5) / width, (ys + 0.5) / height], axis=-1)
        a, b, c = tri
        m = np.array([b - a, c - a]).T
        if abs(np.linalg.det(m)) < 1e-12:
            continue
        l1, l2 = np.tensordot(p - a, np.linalg.inv(m).T, axes=1).transpose(2, 0, 1)
        mask[y0:y1, x0:x1] |= (l1 >= -0.02) & (l2 >= -0.02) & (l1 + l2 <= 1.02)
    return mask


def softer_lower_lashes(model, report):
    """Version 4: the lashes' map faded where only the lower lids' cards
    sample it (the cards below the eyes' middle)."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == "Lashes")
    primitive = mesh["primitives"][0]
    position = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    uv = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    eyes = next(m for m in model.json["meshes"] if m.get("name") == "Eyes")
    middle = float(read(model, eyes["primitives"][0]["attributes"]["POSITION"])[:, 1].mean())
    lower = (position[triangles][:, :, 1] < middle).all(axis=1)
    image = eye_texture(model, primitive["material"])
    size = image.shape[:2]
    only_lower = triangle_mask(uv, triangles[lower], size) & ~triangle_mask(uv, triangles[~lower], size)
    image[..., 3] = np.where(only_lower, image[..., 3] * LOWER_LASHES, image[..., 3])
    texture = model.json["materials"][primitive["material"]]["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    record = model.json["images"][model.json["textures"][texture]["source"]]
    data = io.BytesIO()
    Image.fromarray(np.clip(image * 255 + 0.5, 0, 255).astype(np.uint8), "RGBA").save(data, "PNG")
    writer = Writer(model)
    record["bufferView"] = writer._view(data.getvalue())
    record["mimeType"] = "image/png"
    writer.done()
    model.json["materials"][primitive["material"]]["alphaCutoff"] = LASH_CUTOFF
    report["lower_lash_texels"] = int(only_lower.sum())


def drop_cornea(model, report):
    """Versions 1 and 2 to 3: the shell's primitive and its material left
    out (`Glb.write` drops what nothing refers to), the ball as wet as
    `change_eyes` makes it."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == "Eyes")
    names = [model.json["materials"][p["material"]]["name"] for p in mesh["primitives"]]
    if sorted(names) != sorted(["Eyes", CORNEA]):
        raise ValueError(f"a file of version 1 or 2 should have the eyes and a cornea, not {names}")
    mesh["primitives"] = [p for p, name in zip(mesh["primitives"], names) if name != CORNEA]
    ball = model.json["materials"][mesh["primitives"][0]["material"]]
    ball.setdefault("pbrMetallicRoughness", {})["roughnessFactor"] = BALL_ROUGHNESS
    report["cornea"] = "left out"


def change(path, check=False):
    model = Glb(path)
    done = marked(model)
    if done >= VERSION:
        return None
    if check:
        return {"todo": True}
    report = {}
    if done in (1, 2):
        drop_cornea(model, report)
    elif done not in (0, 3):
        raise ValueError(f"{path} carries an unknown version of this change: build it again first")
    elif not done:
        change_eyes(model, report)
    brown_iris(model, report)
    softer_lower_lashes(model, report)
    armature(model).setdefault("extras", {})[MARK] = VERSION
    report["bytes"] = model.write(path)
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    report = change(path, check=args.check)
    if report is None:
        print(f"eyes: {PARTS} already has its wet eyes")
        return
    if args.check:
        print(f"eyes: {PARTS} still has the cut-out eyes or a drawn cornea")
        sys.exit(1)
    print("eyes:", json.dumps(report))
    # The base's manifest lists every material of the parts file.
    data_path = os.path.join(args.folder, DATA)
    with open(data_path) as file:
        data = json.load(file)
    if CORNEA in data["materials"]:
        data["materials"].remove(CORNEA)
        with open(data_path, "w") as file:
            json.dump(data, file, indent=1)
        print(f"eyes: {DATA} no longer lists {CORNEA}: run manifests.py")


if __name__ == "__main__":
    main()
