"""Bakes the human base's face wrinkles: the fine folds an expression
makes in the skin (between the brows, across the forehead and the nose,
from the nose to past the mouth's corners, round the eyes), which the
blend shapes are too coarse to carry.

Each fold is drawn as a height along a line on the face at rest: a crease
with a soft roll of skin beside it (`FOLDS`, `MIDFOLDS`; at its rest
place, so a frown carries it down with the brows). The folds of each
region of the face (`REGIONS`, each side of it its own) are added up as a
height field over the Body's texture, at `WORK` texels a side, and baked
into one map at `SIZE` (`docs/rendering/skin.md`, wrinkles):

- red and green: the fold's slope at full strength in tangent space
  (0.5 flat, 0 and 1 the `slope` the material says, either way);
- blue: which region and side the texel belongs to, `15 × (index + 1)`
  for index `2 × region + side` (side 0 the model's +X, its left), 0 for
  none (read from the nearest texel alone);
- alpha: how much of the light its crease takes at full strength.

The engine shows each region by its strength in the pose (`TERMS`: sums
of the face's blend shape weights, times one another or raised to a
power, at most 1), so a frown shows the lines between the brows and a
smile the fold beside the nose, each side by its own shapes.

The folds, gains and terms were set by eye against photographs in the
Blender previews (facial expressions thread, 2026-12-26 to 2026-12-28).

Run after `build.py` and the other face steps (after `mouth_inside.py`,
before `default_model.py`). It adds the map to the Body's material in
`HumanParts.glb` with `extras.axcenity_wrinkles`; it refuses a file that
already has one:

    python wrinkles.py            (no Blender needed)
    python wrinkles.py --check
    python wrinkles.py --map out.png   (the map alone, to look at)
"""

import argparse
import io
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

PARTS = "HumanParts.glb"
MARK, VERSION = "axcenity_wrinkles", 2
#: The heights' texels a side, and the map's.
WORK, SIZE = 4096, 2048

# The folds: (region, polyline of (|x|, y) at rest in metres, crease
# depth mm, roll height mm, crease half-width mm, roll side (+1 or -1: one
# side and a little of the other; 0 both; 2 one, nothing past the crease),
# taper at its start and end (shares of its length), and for some a side
# of the face of its own (0 left only, 1 right only)).
CORNER_OUT = (0.0461, 1.6409)


def ray(origin, angle, near, far, bend=0.0):
    """Three points of a line out from `origin` at `angle` degrees, from
    `near` to `far` metres, its end turned by `bend` degrees."""
    a, b = np.radians(angle), np.radians(angle + bend)
    middle = (origin[0] + (near + far) / 2 * np.cos((a + b) / 2),
              origin[1] + (near + far) / 2 * np.sin((a + b) / 2))
    return [(origin[0] + near * np.cos(a), origin[1] + near * np.sin(a)), middle,
            (origin[0] + far * np.cos(b), origin[1] + far * np.sin(b))]


FOLDS = [
    # Between the brows: a thin uneven crease up from each inner brow,
    # curving in toward the middle as it rises and fading; the sides differ.
    ("glabella", [(0.0100, 1.6430), (0.0086, 1.6480), (0.0072, 1.6535), (0.0062, 1.6585)],
     0.24, 0.26, 1.3, -1, 0.05, 0.55, 0),
    ("glabella", [(0.0106, 1.6435), (0.0092, 1.6485), (0.0080, 1.6530)], 0.24, 0.24, 1.2, -1, 0.05, 0.5, 1),
    ("glabella", [(0.0122, 1.6445), (0.0112, 1.6490), (0.0104, 1.6525)], 0.10, 0.08, 1.0, 1, 0.1, 0.5, 1),
    ("glabella", [(0.0056, 1.6520), (0.0050, 1.6555)], 0.10, 0.05, 0.7, 1, 0.4, 0.5, 0),
    # The nose: fine slanted lines over the bridge, uneven in spacing,
    # length and depth, one bending down to meet the next.
    ("nose", [(0.0138, 1.6405), (0.0099, 1.638), (0.0051, 1.635)], 0.08, 0.064, 0.6, 1, 0.3, 0.35),
    ("nose", [(0.0141, 1.6381), (0.0087, 1.6347), (0.0022, 1.6307)], 0.13, 0.104, 0.6, 1, 0.3, 0.35),
    ("nose", [(0.0133, 1.6349), (0.0088, 1.6318), (0.0033, 1.6282)], 0.17, 0.136, 0.6, 1, 0.3, 0.35),
    ("nose", [(0.0118, 1.633), (0.0094, 1.6311), (0.0065, 1.6289)], 0.09, 0.072, 0.6, 1, 0.3, 0.35),
    ("nose", [(0.0136, 1.6302), (0.0092, 1.6273), (0.0039, 1.6225)], 0.15, 0.12, 0.6, 1, 0.3, 0.35),
    ("nose", [(0.0128, 1.6262), (0.0097, 1.624), (0.0059, 1.6214)], 0.1, 0.08, 0.6, 1, 0.3, 0.35),
    # Beside the nose: the fold along face_shapes' crease, from up the
    # nose's wing diagonally to 7 mm outside the corner, its lower end
    # fading long.
    ("fold", [(0.0209, 1.5936), (0.0259, 1.5871), (0.0316, 1.5795), (0.037, 1.5719), (0.0421, 1.5643),
              (0.0458, 1.5586)], 0.30, 0.10, 5.0, 2, 0.30, 0.78),
    # Crow's feet: a fan of four from a little off the eye's outer corner
    # onto the temple and cheek, uneven.
    ("crow", ray(CORNER_OUT, 16, 0.0050, 0.0120, -6), 0.14, 0.12, 0.8, 1, 0.3, 0.5),
    ("crow", ray(CORNER_OUT, -4, 0.0045, 0.0170, -8), 0.22, 0.18, 0.85, 1, 0.25, 0.5),
    ("crow", ray(CORNER_OUT, -25, 0.0048, 0.0155, -10), 0.20, 0.17, 0.85, 1, 0.25, 0.5),
    ("crow", ray(CORNER_OUT, -47, 0.0055, 0.0125, -8), 0.14, 0.12, 0.8, 1, 0.3, 0.5),
    # Under the eye.
    ("under", [(0.0210, 1.6290), (0.0300, 1.6255), (0.0390, 1.6265), (0.0450, 1.6300)],
     0.18, 0.30, 2.0, -1, 0.3, 0.4),
]
#: Across the forehead (x signed: across the middle, the left half's drawn
#: on both halves), following the brows'
#: arch, broken and uneven in depth along each line, fading at both ends.
MIDFOLDS = [
    ("forehead", [(-0.05, 1.6731), (-0.0403, 1.6761), (-0.0306, 1.6778), (-0.0209, 1.678), (-0.0112, 1.6773),
                  (-0.006, 1.6767)], 0.24, 0.204, 2.8, 0, 0.3, 0.45),
    ("forehead", [(0.006, 1.6767), (0.0082, 1.6771), (0.0179, 1.6779), (0.0276, 1.678), (0.0373, 1.6768),
                  (0.047, 1.6742)], 0.24, 0.204, 2.8, 0, 0.45, 0.3),
    ("forehead", [(-0.054, 1.683), (-0.0431, 1.6869), (-0.0322, 1.6892), (-0.0213, 1.6896), (-0.0104, 1.6888),
                  (0.0005, 1.6882), (0.0114, 1.6889), (0.0223, 1.6896), (0.0332, 1.6891), (0.0441, 1.6866),
                  (0.055, 1.6825)], 0.24, 0.204, 2.8, 0, 0.3, 0.3),
    ("forehead", [(-0.047, 1.6972), (-0.0372, 1.6999), (-0.0274, 1.701), (-0.0176, 1.7009), (-0.0078, 1.7001),
                  (0.002, 1.6997), (0.0118, 1.7004), (0.0216, 1.7011), (0.0314, 1.7008), (0.0412, 1.6989),
                  (0.051, 1.6957)], 0.2, 0.17, 2.8, 0, 0.3, 0.3),
    ("forehead", [(-0.04, 1.7107), (-0.0324, 1.7122), (-0.0248, 1.7126), (-0.0172, 1.7123), (-0.0096, 1.7117),
                  (-0.002, 1.7112), (0.0056, 1.7114), (0.0132, 1.712), (0.0208, 1.7125), (0.0284, 1.7125),
                  (0.036, 1.7116)], 0.15, 0.128, 2.8, 0, 0.3, 0.3),
    ("forehead", [(-0.026, 1.7238), (-0.0204, 1.7237), (-0.0148, 1.7233), (-0.0092, 1.7229), (-0.0036, 1.7225),
                  (0.002, 1.7224), (0.0076, 1.7228), (0.0132, 1.7232), (0.0188, 1.7236), (0.0244, 1.7238),
                  (0.03, 1.7236)], 0.1, 0.085, 2.8, 0, 0.3, 0.3),
]
#: The folds' kinds, as drawn.
KINDS = ["forehead", "glabella", "nose", "fold", "crow", "under"]
#: The map's regions, in its order: the forehead split by how far from
#: the middle (`MIDDLE`, `SIDE` metres), so a worried face's lines fade
#: out toward the temples and a surprised face's don't.
REGIONS = ["forehead", "forehead_between", "forehead_side", "glabella", "nose", "fold", "crow", "under"]
MIDDLE, SIDE = 0.012, 0.024
#: How far apart (metres across the face) a forehead line's deeper places
#: lie.
FOREHEAD_BEAT = 0.045
#: How much stronger each kind's slope is than its height says, and how
#: much of its depth darkens its crease.
GAIN = {"forehead": 9.0, "glabella": 5.5, "nose": 7.0, "fold": 3.0}
CREASE = {"glabella": 1.2, "fold": 0.12, "forehead": 0.45, "nose": 1.0}
#: Height (mm, below the skin) to the crease's darkness: full from
#: `CREASE_FULL` deep, blurred `CREASE_BLUR` texels at `WORK`.
CREASE_FULL, CREASE_BLUR = 2.4, 4

#: Each region's strength from the face's blend shapes, per side: terms of
#: (gain, [(shape, power), ...]) added up, at most 1. `{s}` is the side
#: (`Left` for the model's +X).
SIDE_TERMS = {
    "forehead": [(0.1, [("Brow_Raise_{s}", 1)]), (0.9, [("Brow_Inward_{s}", 1)]),
                 (0.1, [("Brow_Outer_Raise_{s}", 1)])],
    "forehead_side": [(0.3, [("Brow_Raise_{s}", 1)]), (0.6, [("Brow_Outer_Raise_{s}", 1)]),
                      (0.5, [("Brow_Inward_{s}", 1)])],
    "glabella": [(1.0, [("Brow_Lower_{s}", 1.6)]), (0.05, [("Brow_Inward_{s}", 1)])],
    "nose": [(1.5, [("Nose_Sneer_{s}", 2)])],
    "fold": [(0.7, [("Nose_Sneer_{s}", 1)]), (0.2, [("Upper_Lip_Raise", 1)]),
             (0.2, [("Upper_Lip_Raise_{s}", 1)]), (0.45, [("Mouth_Smile_{s}", 1)]),
             (0.2, [("Cheek_Raise_{s}", 1)]), (1.4, [("Jaw_Open", 1), ("Mouth_Smile_{s}", 1)])],
    "crow": [(0.8, [("Cheek_Raise_{s}", 1)]), (0.6, [("Eye_Squint_{s}", 1)]), (0.8, [("Eye_Closed_{s}", 1)])],
    "under": [(0.5, [("Cheek_Raise_{s}", 1)]), (0.5, [("Eye_Squint_{s}", 1)]),
              (0.4, [("Lower_Lid_Raise_{s}", 1)])],
}
# Between the forehead's middle and its sides: half of each.
SIDE_TERMS["forehead_between"] = [(gain * 0.5, shapes) for gain, shapes in
                                  SIDE_TERMS["forehead"] + SIDE_TERMS["forehead_side"]]


def terms():
    """`axcenity_wrinkles.regions`: each map index's terms, left then right
    for each region."""
    out = []
    for region in REGIONS:
        for side in ("Left", "Right"):
            out.append([{"gain": round(gain, 4), "of": [[shape.format(s=side), power] for shape, power in shapes]}
                        for gain, shapes in SIDE_TERMS[region]])
    return out


def mesh(model, name):
    """The mesh node `name`'s (points, texture coordinates, triangles)."""
    from refine import read

    for index in model.mesh_nodes():
        node = model.json["nodes"][index]
        if node["name"] == name:
            primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
            attributes = primitive["attributes"]
            uvs = read(model, attributes["TEXCOORD_0"]).astype(np.float64) if "TEXCOORD_0" in attributes else None
            return (read(model, attributes["POSITION"]).astype(np.float64), uvs,
                    read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64))
    raise SystemExit(f"{PARTS} has no {name}")


def texels(model):
    """The face's texels at `WORK`: (rows, columns, each one's place on the
    Body at rest, millimetres a texel there)."""
    from skin_detail import texel_size

    points, uvs, triangles = mesh(model, "Body")
    middle = points[triangles].mean(1)
    facing = np.cross(points[triangles[:, 1]] - points[triangles[:, 0]],
                      points[triangles[:, 2]] - points[triangles[:, 0]])
    facing /= np.linalg.norm(facing, axis=1, keepdims=True) + 1e-12
    uv_middle = uvs[triangles].mean(1)
    # The front of the head on the face's piece of the texture, not the
    # lids' insides by the eyeballs.
    face = np.nonzero((middle[:, 1] > 1.53) & (middle[:, 1] < 1.735) & (middle[:, 2] > 0.08)
                      & (uv_middle[:, 0] > 0.6) & (facing[:, 2] > 0.05))[0]
    eyes = mesh(model, "Eyes")[0]
    for side in (1, -1):
        centre = eyes[eyes[:, 0] * side > 0].mean(0)
        face = face[np.linalg.norm(middle[face] - centre, axis=1) > 0.0165]
    index = Image.new("I", (WORK, WORK), 0)
    draw = ImageDraw.Draw(index)
    for k in face:
        draw.polygon([tuple(uvs[c] * WORK) for c in triangles[k]], fill=int(k) + 1)
    under = np.asarray(index, dtype=np.int64) - 1
    rows, columns = np.nonzero(under >= 0)
    corners = triangles[under[rows, columns]]
    at_uv = np.c_[(columns + 0.5) / WORK, (rows + 0.5) / WORK]
    a, b, c = uvs[corners[:, 0]], uvs[corners[:, 1]], uvs[corners[:, 2]]
    det = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (c[:, 0] - a[:, 0]) * (b[:, 1] - a[:, 1])
    det = np.where(np.abs(det) < 1e-14, 1e-14, det)
    wb = ((at_uv[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (c[:, 0] - a[:, 0]) * (at_uv[:, 1] - a[:, 1])) / det
    wc = ((b[:, 0] - a[:, 0]) * (at_uv[:, 1] - a[:, 1]) - (at_uv[:, 0] - a[:, 0]) * (b[:, 1] - a[:, 1])) / det
    place = (points[corners[:, 0]] * (1 - wb - wc)[:, None] + points[corners[:, 1]] * wb[:, None]
             + points[corners[:, 2]] * wc[:, None])
    mm = np.ones((WORK, WORK))
    mm[rows, columns] = texel_size(points, uvs, triangles, WORK)[under[rows, columns]]
    return rows, columns, place, mm


def heights(rows, place):
    """Each texel's height (mm) from each kind of fold, and which texels
    are on the model's left (+X)."""
    left = place[:, 0] > 0
    y = place[:, 1]
    unsigned = np.c_[np.abs(place[:, 0]), y]
    found = {kind: np.zeros(len(place)) for kind in KINDS}
    # Not the mouth's inside (its own piece, lower on the texture).
    inside = rows < 3600
    # The forehead's lines are drawn on the left half and mirrored, so both
    # halves are as deep (the coordinator, 2026-12-30: one half read
    # stronger in even light).
    for side, mask, folds, at in ((0, left & inside, FOLDS, unsigned), (1, ~left & inside, FOLDS, unsigned),
                                  (2, inside, MIDFOLDS, unsigned)):
        rng = np.random.default_rng(7 + side)
        for entry in folds:
            kind, line, depth, roll, half, roll_side, start, end = entry[:8]
            if len(entry) > 8 and entry[8] != side:
                continue
            # Evenly spaced, wobbling a little.
            line = np.array(line)
            along = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
            n = max(int(along[-1] / 0.0015), 4)
            steps = np.linspace(0, along[-1], n)
            line = np.c_[np.interp(steps, along, line[:, 0]), np.interp(steps, along, line[:, 1])]
            wobble = np.convolve(rng.normal(0, 0.0007, n + 4), np.ones(5) / 5, "valid")[:n]
            way = np.gradient(line, axis=0)
            across = np.c_[-way[:, 1], way[:, 0]]
            across /= np.linalg.norm(across, axis=1, keepdims=True) + 1e-12
            line = line + across * wobble[:, None]
            # Uneven from fold to fold, but a forehead line is as deep on
            # both halves (the coordinator, 2026-12-30: one half read
            # stronger in even light).
            if side != 2:
                depth *= 1 + rng.normal(0, 0.12)
                roll *= 1 + rng.normal(0, 0.12)
            # Each texel's distance from the line (signed by its side) and
            # how far along it its nearest point is.
            q = at[mask]
            best = np.full(len(q), 9.0)
            sign = np.zeros(len(q))
            share = np.zeros(len(q))
            length = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
            for i in range(len(line) - 1):
                a, b = line[i], line[i + 1]
                ab = b - a
                t = np.clip(((q - a) @ ab) / (ab @ ab), 0, 1)
                off = q - (a + t[:, None] * ab)
                distance = np.linalg.norm(off, axis=1)
                cross = np.sign(ab[0] * off[:, 1] - ab[1] * off[:, 0])
                nearer = distance < best
                best[nearer] = distance[nearer]
                sign[nearer] = cross[nearer]
                share[nearer] = ((length[i] + t * np.linalg.norm(ab)) / length[-1])[nearer]
            e0 = np.clip(share / max(start, 1e-3), 0, 1) if start > 0 else np.ones_like(share)
            e1 = np.clip((1 - share) / end, 0, 1) if end > 0 else np.ones_like(share)
            ends = np.minimum(e0 * e0 * (3 - 2 * e0), e1 * e1 * (3 - 2 * e1))
            if kind == "forehead":
                # Deeper and shallower along the line, the same on both
                # halves of the face.
                ends = ends * (0.3 + 0.7 * np.cos(np.pi * (np.abs(q[:, 0]) / FOREHEAD_BEAT + rng.random())) ** 2)
            s = best * 1000 * sign
            w = half
            profile = -depth * np.exp(-(s / w) ** 2)
            if roll_side == 0:
                profile += roll * (np.exp(-((s - 1.9 * w) / (1.5 * w)) ** 2)
                                   + np.exp(-((s + 1.9 * w) / (1.5 * w)) ** 2))
            elif roll_side == 2:
                profile += roll * np.exp(-((s - 1.9 * w) / (1.6 * w)) ** 2)
            else:
                profile += (roll * np.exp(-((s - roll_side * 1.9 * w) / (1.6 * w)) ** 2)
                            + 0.35 * roll * np.exp(-((s + roll_side * 1.8 * w) / (1.3 * w)) ** 2))
            found[kind][mask] += profile * ends
    return found, left


def bake(rows, columns, place, mm, found, left):
    """The map at `SIZE` (RGBA, 8 bits) and the slope its red and green 0
    and 1 stand for."""
    scale = 1.0 / np.maximum(mm, 1e-6)
    away = np.full((WORK, WORK), np.nan)
    away[rows, columns] = np.abs(place[:, 0])
    zone = {"forehead": away < MIDDLE, "forehead_between": (away >= MIDDLE) & (away < SIDE),
            "forehead_side": away >= SIDE}
    slopes, raised = [], []
    for region in REGIONS:
        kind = region.split("_")[0]
        h = np.zeros((WORK, WORK))
        h[rows, columns] = found[kind] * GAIN.get(kind, 1.0)
        gx, gy = np.zeros_like(h), np.zeros_like(h)
        gx[:, 1:-1] = (h[:, 2:] - h[:, :-2]) * 0.5
        gy[1:-1, :] = (h[2:, :] - h[:-2, :]) * 0.5
        keep = zone.get(region, np.ones((WORK, WORK), bool))
        slopes.append(np.stack([-gx * scale, gy * scale], -1) * keep[..., None])
        raised.append(h * keep)
    slopes = np.array(slopes)
    strength = np.linalg.norm(slopes, axis=-1) + np.abs(np.array(raised)) * 1e-3
    region = strength.argmax(0)
    some = strength.max(0) > 1e-4
    slope = np.take_along_axis(slopes, region[None, ..., None], 0)[0]
    on_left = np.zeros((WORK, WORK), bool)
    on_left[rows, columns] = left
    index = np.where(some, 1 + region * 2 + (~on_left), 0).astype(np.uint8)
    # The crease's darkness at full strength.
    crease = np.zeros((WORK, WORK))
    for k, name in enumerate(REGIONS):
        crease += raised[k] * CREASE.get(name.split("_")[0], 1.0)
    dark = np.clip(-crease / CREASE_FULL, 0, 1)
    # Down to `SIZE`: slopes averaged, the region the commonest of each
    # block, the darkness blurred.
    f = WORK // SIZE
    slope = slope.reshape(SIZE, f, SIZE, f, 2).mean((1, 3))
    blocks = index.reshape(SIZE, f, SIZE, f).transpose(0, 2, 1, 3).reshape(-1, f * f)
    small = np.array([np.bincount(block).argmax() if block.any() else 0 for block in blocks],
                     np.uint8).reshape(SIZE, SIZE)
    dark = np.asarray(Image.fromarray((dark * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(CREASE_BLUR))
                      .resize((SIZE, SIZE), Image.BILINEAR)).astype(np.float32) / 255
    most = float(np.percentile(np.abs(slope[small > 0]), 99.9))
    rg = np.clip(0.5 + slope / (2 * most), 0, 1)
    rgba = np.dstack([rg[..., 0] * 255, rg[..., 1] * 255, small.astype(np.float32) * 15, np.clip(dark, 0, 1) * 255])
    return rgba.round().astype(np.uint8), most


def body_material(model):
    """The Body's material."""
    for index in model.mesh_nodes():
        node = model.json["nodes"][index]
        if node["name"] == "Body":
            primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
            return model.json["materials"][primitive["material"]]
    raise SystemExit(f"{PARTS} has no Body")


def main():
    from glb import Glb
    from refine import Writer

    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail if the Body has no wrinkle map yet")
    parser.add_argument("--map", help="write the map alone to this PNG, leaving the model as it is")
    parser.add_argument("--again", action="store_true", help="bake the map again over an earlier version's")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    model = Glb(path)
    material = body_material(model)
    done = (material.get("extras") or {}).get(MARK)
    if args.check:
        ok = bool(done) and done.get("version") == VERSION
        if not ok:
            print(f"{PARTS}'s Body has no wrinkle map of version {VERSION}")
        raise SystemExit(0 if ok else 1)
    if done and not args.map and not (args.again and done.get("version") != VERSION):
        raise SystemExit(f"{PARTS}'s Body already has a wrinkle map: build it again first")
    rows, columns, place, mm = texels(model)
    found, left = heights(rows, place)
    rgba, slope = bake(rows, columns, place, mm, found, left)
    print(f"wrinkles: {len(place)} face texels, slope {slope:.3f}")
    if args.map:
        Image.fromarray(rgba, "RGBA").save(args.map)
        return
    out = io.BytesIO()
    Image.fromarray(rgba, "RGBA").save(out, "PNG", optimize=True)
    writer = Writer(model)
    images = model.json.setdefault("images", [])
    textures = model.json.setdefault("textures", [])
    view = writer._view(out.getvalue())
    if done:
        # Baked again: the earlier map's image takes the new one.
        images[textures[done["index"]]["source"]]["bufferView"] = view
        index = done["index"]
    else:
        images.append({"name": "Body_wrinkles", "bufferView": view, "mimeType": "image/png"})
        colour = textures[material["pbrMetallicRoughness"]["baseColorTexture"]["index"]]
        texture = {"source": len(images) - 1}
        if "sampler" in colour:
            texture["sampler"] = colour["sampler"]
        textures.append(texture)
        index = len(textures) - 1
    writer.done()
    material.setdefault("extras", {})[MARK] = {
        "version": VERSION, "index": index, "slope": round(slope, 4), "regions": terms()}
    model.write(path)
    print(f"wrinkles: {len(REGIONS)} regions a side, map {SIZE} texels, {len(out.getvalue()) // 1024} KB")


if __name__ == "__main__":
    main()
