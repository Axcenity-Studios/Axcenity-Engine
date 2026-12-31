"""The rest eyes opened at the bottom and the outer corner, the lid margins painted.

The eyes read square (the coordinator, 2026-12-31, from the engine's
close-up at noon beside two photographs): the lower lid cut the iris flat
1.1 mm above its bottom, the masculine upper lid covered 2.1 mm of its
top, the visible eye was 21.8 by 7.9 mm where a person's is about 28 by
10, and its edges were painted like the skin round them (`lid_rims.py`
evened the photographs' red-brown rim), so nothing told the lid from the
eye. Measured on the base's mesh seen straight on (0.1 mm raster), the
iris itself is the right size (11.8 mm).

This step changes the rest face:

* the lower lid's middle turns down round the eyeball (`DROP` at its
  edge, less on each side of the middle, `ACROSS`, and fading out down
  the cheek, `BELOW`), so it meets the iris's bottom on a curve: it
  covers 0.2 mm, and no white shows below the iris;
* the outer corner turns out round the eyeball (`CORNER`, at `CORNER_AT`
  from the eye's middle, out to `CORNER_REACH`), 1 mm wider;
* the masculine upper lid opens `UPPER` of `Eye_Wide` (1.5 mm of the
  iris covered); the feminine frame already showed that much, so
  `Frame_Feminine` takes it back off;
* the lashes follow the skin they sit on;
* the closing shapes (`Blink_*`, `Eye_Closed_*`) take every move back
  off, so a closed eye closes as before.

Then it paints the lids' edges, which MakeHuman's lower lid doesn't show
from the front: a pale, slightly pink band (`MARGIN`, `BAND` wide) on
the skin just under the visible eye, fading at its ends, and a soft pink
inner corner (`CARUNCLE`, within `CORNER_TISSUE` of the visible inner
tip, about a third of the photographs' redness there), on the body's map
and on every skin in `skins/` (not the bodysuit pair's, whose eyes are
part of the costume).

    python eye_open.py
    python eye_open.py --check

Run it after `lips_up.py` and before `face_handles.py`. It marks the
body (`extras.axcenity_eye_open` on the armature), so a second run
changes nothing; after a new `skins.py`, build the base again first.
"""

import argparse
import io
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from brows import write_positions  # noqa: E402
from face_shapes import eyeball  # noqa: E402
from glb import Glb  # noqa: E402
from lid_rims import LEFT_AS_PAINTED  # noqa: E402
from refine import BODY, Writer, armature, read  # noqa: E402
from thin_cheeks import mesh, smooth  # noqa: E402

PARTS = "HumanParts.glb"
MARK, VERSION = "axcenity_eye_open", 1
#: How far the lower lid's edge turns down at its middle, and the outer
#: corner out (metres, along the eyeball's surface).
DROP, CORNER = 0.0013, 0.0025
#: The share of `Eye_Wide` the masculine upper lid keeps open.
UPPER = 0.16
#: The lower lid's turn: all of it at the middle, none `ACROSS` either
#: side; down the face, none above 0.5 mm below the eye's middle, all
#: from 2 to 4.5 mm, none from 11 mm.
ACROSS = 0.011
BELOW = (0.0005, 0.002, 0.0045, 0.011)
#: The outer corner's turn: centred `CORNER_AT` (out, up) from the eye's
#: middle, all of it within `CORNER_REACH[0]`, none past `[1]`.
CORNER_AT = (0.012, 0.0004)
CORNER_REACH = (0.001, 0.008)
CLOSING = ("Blink_{side}", "Eye_Closed_{side}")
SIDES = ((1, "Left"), (-1, "Right"))
#: The lower margin's band under the visible eye, and how it's painted
#: (a lightness gain in linear light, per channel).
BAND = 0.0007
MARGIN = np.array([1.30, 1.18, 1.18])
#: The inner corner's tissue and its tint.
CORNER_TISSUE = 0.0045
CARUNCLE = np.array([1.0, 0.90, 0.91])
#: Seen from the front at this raster (metres a pixel).
RASTER = 0.0001


def turned(points, centre, axis, angle):
    """`points` turned by `angle` (radians, per point) round `axis` ("x"
    or "y") through `centre`."""
    q = points - centre
    c, s = np.cos(angle), np.sin(angle)
    if axis == "x":
        return centre + np.stack([q[:, 0], q[:, 1] * c - q[:, 2] * s, q[:, 1] * s + q[:, 2] * c], 1)
    return centre + np.stack([q[:, 0] * c + q[:, 2] * s, q[:, 1], -q[:, 0] * s + q[:, 2] * c], 1)


def moves(model, points, normals):
    """Each body point's move on each side (only in front of the eyeball's
    middle and within 10 mm of its surface), and its normal after the turns."""
    per, turned_normals = {}, normals.copy()
    for side, name in SIDES:
        centre, radius = eyeball(model, side)
        front = (smooth(-0.002, 0.001, points[:, 2] - centre[2])
                 * (1.0 - smooth(0.006, 0.010, np.linalg.norm(points - centre, axis=1) - radius)))
        here = (points[:, 0] * side > 0) * front
        across = np.cos(np.clip(np.abs(points[:, 0] - centre[0]) / ACROSS, 0, 1) * np.pi / 2) ** 2
        down = centre[1] - points[:, 1]
        below = smooth(BELOW[0], BELOW[1], down) * (1.0 - smooth(BELOW[2], BELOW[3], down))
        lower = (DROP / radius) * here * across * below
        corner_at = np.array([centre[0] + side * CORNER_AT[0], centre[1] + CORNER_AT[1]])
        reach = np.hypot(points[:, 0] - corner_at[0], points[:, 1] - corner_at[1])
        outer = side * (CORNER / radius) * here * (1.0 - smooth(*CORNER_REACH, reach))
        moved = turned(turned(points, centre, "x", lower), centre, "y", outer)
        per[name] = (moved - points) * (here > 0)[:, None]
        zero = np.zeros(3)
        turned_normals = np.where((here > 0)[:, None], turned(turned(turned_normals, zero, "x", lower), zero, "y", outer),
                                  turned_normals)
    return per, turned_normals


def change(path, check=False):
    """Opens the rest eyes and paints their margins; a report, or None when done."""
    from scipy.spatial import cKDTree

    model = Glb(path)
    if (armature(model).get("extras") or {}).get(MARK, 0) >= VERSION:
        return None
    if check:
        return {}
    body = mesh(model, BODY)
    primitive = body["primitives"][0]
    rest = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    normals = read(model, primitive["attributes"]["NORMAL"]).astype(np.float64)
    per, new_normals = moves(model, rest, normals)
    tree = cKDTree(rest)
    report, jobs = {}, []
    for name in (BODY, "Lashes"):
        part = mesh(model, name)
        shape = part["primitives"][0]
        names = (part.get("extras") or {}).get("targetNames") or []
        points = read(model, shape["attributes"]["POSITION"]).astype(np.float64)
        if name == BODY:
            own = per
        else:
            # The lashes follow the body's nearest corners.
            distance, nearest = tree.query(points, k=4)
            weight = 1.0 / np.maximum(distance, 1e-5)
            weight /= weight.sum(axis=1, keepdims=True)
            own = {side: (per[side][nearest] * weight[..., None]).sum(axis=1) for side in per}
        wide = {side: UPPER * read(model, shape["targets"][names.index(f"Eye_Wide_{side}")]["POSITION"]).astype(np.float64)
                for _, side in SIDES if f"Eye_Wide_{side}" in names}
        total = sum(own.values()) + sum(wide.values(), np.zeros_like(points))
        write_positions(model, shape["attributes"]["POSITION"], points + total)
        if name == BODY:
            # The normals turn with the skin (written over their own bytes too).
            write_positions(model, shape["attributes"]["NORMAL"], new_normals)
        report[f"{name.lower()}_mm"] = round(float(np.linalg.norm(total, axis=1).max() * 1000), 2)
        jobs.append((shape, names, own, wide))
    # A Writer copies the buffer as it is now: after the positions above.
    writer = Writer(model)
    for shape, names, own, wide in jobs:
        for _, side in SIDES:
            for pattern in CLOSING:
                name = pattern.format(side=side)
                if name in names:
                    target = shape["targets"][names.index(name)]
                    taken = read(model, target["POSITION"]).astype(np.float64) - own[side] - wide.get(side, 0.0)
                    target["POSITION"] = writer.delta(taken, bounds=True)
        if "Frame_Feminine" in names and wide:
            target = shape["targets"][names.index("Frame_Feminine")]
            taken = read(model, target["POSITION"]).astype(np.float64) - sum(wide.values())
            target["POSITION"] = writer.delta(taken, bounds=True)
    writer.done()
    band, corner = margins(model)
    image = body_image(model)
    skin = painted(Image.open(io.BytesIO(model.view(image["bufferView"]))), band, corner)
    out = io.BytesIO()
    skin.save(out, "JPEG", quality=92)
    writer = Writer(model)
    image["bufferView"] = writer._view(out.getvalue())
    image["mimeType"] = "image/jpeg"
    writer.done()
    armature(model).setdefault("extras", {})[MARK] = VERSION
    folder = os.path.join(os.path.dirname(path), "skins")
    skins = 0
    for name in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        if name.endswith(".jpg") and not any(mark in name for mark in LEFT_AS_PAINTED):
            file = os.path.join(folder, name)
            painted(Image.open(file), band, corner).save(file, quality=90, optimize=True)
            skins += 1
    report["skins"] = skins
    report["margin_texels"] = int((band > 0.1).sum())
    report["corner_texels"] = int((corner > 0.1).sum())
    report["bytes"] = model.write(path)
    return report


def body_image(model):
    """The image record of the Body's colour map."""
    primitive = mesh(model, BODY)["primitives"][0]
    material = model.json["materials"][primitive["material"]]
    texture = material["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    return model.json["images"][model.json["textures"][texture]["source"]]


def seen(points, triangles, box, uv=None):
    """The nearest surface's depth (and texture place) in each pixel of
    `box` (x0, x1, y0, y1 metres), seen from the front at `RASTER`."""
    x0, x1, y0, y1 = box
    width, height = int((x1 - x0) / RASTER), int((y1 - y0) / RASTER)
    depth = np.full((height, width), -1e9)
    place = np.zeros((height, width, 2))
    for triangle in triangles:
        p = points[triangle]
        if p[:, 0].max() < x0 or p[:, 0].min() > x1 or p[:, 1].max() < y0 or p[:, 1].min() > y1 or p[:, 2].max() < 0.10:
            continue
        xs, ys = (p[:, 0] - x0) / RASTER, (y1 - p[:, 1]) / RASTER
        xa, xb = int(max(0, np.floor(xs.min()))), int(min(width - 1, np.ceil(xs.max())))
        ya, yb = int(max(0, np.floor(ys.min()))), int(min(height - 1, np.ceil(ys.max())))
        if xb < xa or yb < ya:
            continue
        gy, gx = np.mgrid[ya:yb + 1, xa:xb + 1] + 0.5
        area = (ys[1] - ys[2]) * (xs[0] - xs[2]) + (xs[2] - xs[1]) * (ys[0] - ys[2])
        if abs(area) < 1e-12:
            continue
        l0 = ((ys[1] - ys[2]) * (gx - xs[2]) + (xs[2] - xs[1]) * (gy - ys[2])) / area
        l1 = ((ys[2] - ys[0]) * (gx - xs[2]) + (xs[0] - xs[2]) * (gy - ys[2])) / area
        l2 = 1.0 - l0 - l1
        inside = (l0 >= 0) & (l1 >= 0) & (l2 >= 0)
        if not inside.any():
            continue
        z = (l0 * p[0, 2] + l1 * p[1, 2] + l2 * p[2, 2])[inside]
        yy, xx = gy[inside].astype(int), gx[inside].astype(int)
        nearer = z > depth[yy, xx]
        depth[yy[nearer], xx[nearer]] = z[nearer]
        if uv is not None:
            for k in (0, 1):
                value = (l0 * uv[triangle[0], k] + l1 * uv[triangle[1], k] + l2 * uv[triangle[2], k])[inside]
                place[yy[nearer], xx[nearer], k] = value[nearer]
    return depth, place


def margins(model, size=4096):
    """Two masks over the body's texture (`size` a side, 0 to 1): the
    lower margin's band just under each visible eye, and the inner
    corner's tissue."""
    from scipy import ndimage

    def posed(name):
        primitive = mesh(model, name)["primitives"][0]
        points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
        triangles = read(model, primitive["indices"]).astype(np.int64).reshape(-1, 3)
        uv = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
        return points, triangles, uv

    body, body_triangles, body_uv = posed(BODY)
    eyes, eye_triangles, _ = posed("Eyes")
    band = np.zeros((size, size), np.float32)
    corner = np.zeros((size, size), np.float32)

    def mark(mask, u, v, value):
        x, y = int(u * size) % size, int(v * size) % size
        mask[y, x] = max(mask[y, x], value)

    steps = int(BAND / RASTER)
    for side, _ in SIDES:
        centre, _ = eyeball(model, side)
        box = (centre[0] - 0.019, centre[0] + 0.019, centre[1] - 0.015, centre[1] + 0.015)
        skin_depth, place = seen(body, body_triangles, box, body_uv)
        eye_depth, _ = seen(eyes, eye_triangles, box)
        visible = (eye_depth > skin_depth) & (eye_depth > -1e8)
        columns = np.where(visible.any(axis=0))[0]
        left, right = columns.min(), columns.max()
        height = visible.shape[0]
        for x in range(left, right + 1):
            rows = np.where(visible[:, x])[0]
            if not len(rows):
                continue
            # Faded over the eye's last 15 % at each end.
            fade = min(1.0, min(x - left, right - x) / max(1.0, (right - left) * 0.15))
            for k in range(1, steps + 1):
                y = rows.max() + k
                if y < height:
                    mark(band, *place[y, x], fade * (1.0 - 0.5 * (k - 1) / steps))
        # The inner corner: skin beside the visible inner tip, narrowing away from it.
        tip = left if side > 0 else right
        middle = int(np.where(visible[:, tip])[0].mean())
        toward = -1 if side > 0 else 1
        for dx in range(1, int(CORNER_TISSUE / RASTER)):
            x = tip + toward * dx
            if not 0 <= x < visible.shape[1]:
                break
            away = dx * RASTER / CORNER_TISSUE
            half = int((0.0012 * (1.0 - away) + 0.0003) / RASTER)
            for y in range(middle - half, middle + half + 1):
                if 0 <= y < height and not visible[y, x]:
                    mark(corner, *place[y, x], (1.0 - away) ** 0.5)
    band = ndimage.gaussian_filter(ndimage.grey_dilation(band, size=5), 1.5)
    corner = ndimage.gaussian_filter(ndimage.grey_dilation(corner, size=5), 2.0)
    return band / max(band.max(), 1e-6), corner / max(corner.max(), 1e-6)


def painted(image, band, corner):
    """`image` (a skin) with the lower margin and inner corner painted by
    the masks from `margins` (resized to the image)."""
    pixels = np.asarray(image.convert("RGB")).astype(np.float32) / 255.0
    size = pixels.shape[0]

    def at_size(mask):
        return np.asarray(Image.fromarray((mask * 255).astype(np.uint8)).resize((size, size), Image.BILINEAR)) / 255.0

    linear = np.where(pixels <= 0.04045, pixels / 12.92, ((pixels + 0.055) / 1.055) ** 2.4)
    linear *= 1.0 + at_size(band)[..., None] * (MARGIN - 1.0)
    linear *= 1.0 + at_size(corner)[..., None] * (CARUNCLE - 1.0)
    linear = np.clip(linear, 0.0, 1.0)
    srgb = np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)
    return Image.fromarray((srgb * 255 + 0.5).astype(np.uint8))


from PIL import Image  # noqa: E402


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail if the eyes aren't opened yet")
    args = parser.parse_args()
    report = change(os.path.join(args.folder, PARTS), check=args.check)
    if args.check:
        raise SystemExit(0 if report is None else 1)
    print(json.dumps(report) if report is not None else f"{PARTS}: already done")


if __name__ == "__main__":
    main()
