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
- **Lighter iris, fuller lashes** (version 5): the iris at `IRIS_LIGHT`
  0.9 with its fibres and a darker pupil, for the engine's light (the iris
  and pupil read as one grey-black disc there); whites at 0.5; the lashes'
  painting MakeHuman's `eyelashes03` (`LASH_PAINTING`) drawn into the
  base's `eyelashes01` cards (needs `--assets`).
- **The iris keeps its depth.** MakeHuman's ball carries its iris as a
  disc set back about 1 mm from the front of the white, so it already
  shifts against the eye's reflections as the view turns.
- **The iris reflects like a cornea** (version 6, 2026-12-25): its normals
  are a dome's, more sharply curved than the white, turning back to the
  ball's at the limbus. With the ball's flatter normals a light in front
  and above reflected under the upper lid, so the eye had no catchlight
  (Paul, 2026-12-24, asked for a small reflection near the top of the
  iris in place of Character Studio's big square).

It rewrites `HumanParts.glb` in place and marks it (`extras.axcenity_eyes`
on the armature), so a second run changes nothing (a file of version 1
or 2 loses its cornea primitive), and takes `Cornea` out of the
materials `Human.build.json` records (run `manifests.py` after it):

    python eyes.py --assets <MakeHuman system assets>   (no Blender needed)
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
from brows import redrawn, write_positions  # noqa: E402
from correctives import smooth  # noqa: E402

PARTS = "HumanParts.glb"
DATA = "Human.build.json"
MARK = "axcenity_eyes"
#: 1 and 2 drew the shell as a clear cornea; 3 leaves it out; 4 makes the
#: iris brown; 5 lighter, for the engine, with MakeHuman's fuller lashes;
#: 6 gives the iris a cornea's normals.
VERSION = 6
#: The ball's material: opaque, and wet.
BALL_ROUGHNESS = 0.08
#: The material versions 1 and 2 gave the shell.
CORNEA = "Cornea"
#: A texel of the iris: far from the white's grey (saturated) or dark.
IRIS_SATURATION, IRIS_DARK = 0.35, 0.35
#: The iris's new hue (linear-light shares that sum to one: the reference's
#: average iris), how much lighter than the painting's lightness it is, and
#: over what share of its radius past its edge it fades back. Version 5:
#: 0.9 (0.4). In the engine's studio light (the sun from above, so the eye
#: under the brow takes the ambient light alone) the 0.4 iris was darker
#: than its reflection of the grey backdrop, and the iris and pupil read
#: as one grey-black disc (Paul, 2026-12-24: "iris and pupil visibility").
#: 1.6 since 2026-12-25 (Paul: "it looks like he is staring me down"; in
#: Character Studio the iris was sRGB 35 beside a pupil of 17). 1.5
#: (1.25) since the 2026-12-25 engine capture, where under the brow's
#: shadow the iris still merged with the pupil.
IRIS_HUE = np.array([0.57, 0.27, 0.16])
IRIS_LIGHT = 1.5
IRIS_EDGE = (0.98, 1.3)
#: The pupil drawn smaller: each iris texel at radius r takes the
#: painting's at R (r / R) ** PUPIL_SQUEEZE (R the iris's radius), so
#: MakeHuman's wide pupil is two thirds as wide and the iris round it
#: stays whole. And the iris's rim darker toward its edge (a limbal ring),
#: from `RIM_FROM` of its radius, by `RIM_DARK` at the edge.
#: 1.3 since 2026-12-25: the pupil a third of the iris's width, as indoors.
#: 0.8 since the evening of 2026-12-25 (Paul: "a bit too dilated"): the
#: drawn pupil measured 0.38 to 0.43 of the iris's width beside his
#: photographs' 0.23 to 0.33; now 0.23 to 0.30. Below 1 the pupil narrows.
PUPIL_SQUEEZE = 0.8
#: The iris drawn this share of its painted size (ours was 48.5 % of the
#: eye's width beside Paul's 47 to 48, in a narrower opening).
IRIS_SIZE = 0.91
#: How far behind the white's sphere the iris lies (metres). MakeHuman's
#: iris is a bowl down to 3 mm deep at the pupil, made to sit behind a
#: cornea; with none drawn, its rim showed as a hard-edged hole with a
#: bright wall, and through a smile's narrowed lids the iris read as a box.
IRIS_BACK = 0.0003
RIM_FROM, RIM_DARK = 0.8, 0.3
#: The cornea's radius as a share of the ball's (7.8 mm on a 12 mm eye),
#: and over what share of the drawn iris's radius its normals turn back to
#: the ball's (see `cornea_normals`).
CORNEA_SHARE = 0.65
CORNEA_BLEND = (0.85, 1.25)
#: The iris's edge softened: over this band of its radius each texel is
#: mixed with the map blurred by `EDGE_BLUR` of the radius (the painting's
#: edge is a hard line where a real limbus fades into the white).
EDGE_BAND, EDGE_BLUR = (0.95, 1.2), 0.05
#: The iris's lightness drawn toward its mean (a power of its share of the
#: mean: 1 keeps the painting), the pupil's least share of that mean, and
#: from what share of its radius the rim goes to a dark neutral limbus in
#: `LIMBUS_HUE`. Measured on Paul's Happy against the cheek's lightness:
#: iris 0.27, pupil 0.15; ours were 0.33 and 0.11, with a tan ring where the
#: brown blended into the white. Version 5: 0.8 and 0.1 (0.6 and 0.18), so
#: the fibres show and the pupil stands apart from the lighter iris.
#: Pupil 0.15 (0.22) with the lighter iris, so the two stay apart.
IRIS_CONTRAST, PUPIL_LIGHT, NEUTRAL_FROM = 0.8, 0.15, 0.9
LIMBUS_HUE = np.array([0.5, 0.3, 0.2])
#: The white: its painting's lightness times `WHITE_LIGHT` (Paul's whites
#: read 0.51 of the cheek, ours 0.72), its tint (linear) next to the iris
#: and toward the corners (from `WHITE_FROM` to `WHITE_TO` iris radii
#: out), and darker under the upper lid: by `LID_SHADE` at the ball's top,
#: from `SHADE_FROM` of its radius above its middle (Paul's white above
#: the iris is 0.59 as light as below it, ours was 0.72). Version 5: 0.5
#: (0.42): under the engine's top light the whites read grey.
#: 0.7 since the evening of 2026-12-25 (0.5): beside Paul's photographs the
#: whites by the iris read 0.57 of the cheek's light, his 0.65 to 0.79; now 0.66.
WHITE_LIGHT = 0.7
WHITE_NEAR, WHITE_FAR = np.array([0.95, 0.78, 0.7]), np.array([0.95, 0.55, 0.48])
WHITE_FROM, WHITE_TO = 1.1, 2.0
LID_SHADE, SHADE_FROM = 0.4, 0.05
#: The share of their opacity the lower lashes keep.
LOWER_LASHES = 0.35
#: The lashes' alpha cut-off (glTF's 0.5 by default): lower, the upper
#: lashes read as one soft dark line instead of separate spikes.
LASH_CUTOFF = 0.35
#: The upper lid's crease: how far above the lid's edge over the iris
#: (0.3 of it at the corners), how deep and how wide (metres).
CREASE_UP, CREASE_DEPTH, CREASE_WIDTH = 0.0042, 0.0005, 0.0018
#: The fold in the normal map: how deep (metres) and over how far below
#: and above the line its slopes run.
FOLD_DEPTH, FOLD_BELOW, FOLD_ABOVE = 0.0007, 0.0016, 0.0012
#: The share of their opacity the lashes over the inner corners keep, and
#: the share of the lashes' span from the nose that counts as inner.
INNER_LASHES, INNER_LASHES_REACH = 0.4, 0.2
#: The lashes drawn this share of their length from the lid (MakeHuman's
#: are long separate spikes whose shadows mark the white; Paul's read as a
#: dense dark line along the lid).
LASH_LENGTH = 0.5
#: The lashes' colour (sRGB share) blended in by this share, and
#: the share of their opacity they all keep: black and dense, they read as
#: a heavy painted line round each eye beside Paul's references (the
#: coordinator, 2026-12-25: lighten the lashes before moving the lids).
LASH_BROWN, LASH_BROWN_SHARE, LASH_OPACITY = (0.36, 0.26, 0.19), 0.7, 0.65
#: The lower lashes drawn this share of their length (version 5: as long
#: as the upper ones, they read as spider legs under the eye; real lower
#: lashes are about half as long).
LOWER_LENGTH = 0.45
#: Version 5: the lashes' painting is MakeHuman's `eyelashes03` (CC0, the
#: same cards as `eyelashes01`, the base's, laid out apart): many fine
#: hairs where `eyelashes01` paints a few thick ones, which read as
#: separate spikes in the previews and nearly vanished in the engine
#: (whose hashed alpha thins sparse hairs).
LASH_PAINTING, LASH_CARDS = "eyelashes03", "eyelashes01"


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


def lid_shade(model, primitive, uv, position, size):
    """Each texel's shade under the upper lid: 1 below `SHADE_FROM` of the
    ball's radius above its middle, down to 1 - `LID_SHADE` at its top, by
    the height of the ball's point that the texel paints."""
    from scipy.interpolate import griddata
    height, width = size
    ys, xs = np.mgrid[0:height, 0:width]
    shade = np.ones(size, np.float32)
    for side in (1.0, -1.0):
        ball = np.sign(position[:, 0]) == side
        centre, radius = sphere(position[ball])
        up = (position[ball, 1] - centre[1]) / radius
        low, high = uv[ball].min(axis=0), uv[ball].max(axis=0)
        x0, x1 = int(low[0] * width), int(np.ceil(high[0] * width))
        y0, y1 = int(low[1] * height), int(np.ceil(high[1] * height))
        gx, gy = (xs[y0:y1, x0:x1] + 0.5) / width, (ys[y0:y1, x0:x1] + 0.5) / height
        h = griddata(uv[ball], up, (gx, gy), method="linear")
        t = np.clip((np.nan_to_num(h, nan=-1.0) - SHADE_FROM) / (1.0 - SHADE_FROM), 0.0, 1.0)
        t = np.sqrt(t)
        shade[y0:y1, x0:x1] = np.minimum(shade[y0:y1, x0:x1], 1.0 - LID_SHADE * t)
    return shade


def limbus_angle(position, centre, axis, ball, drawn):
    """The angle from the eye's axis (radians) at which the drawn iris
    ends: halfway between its outermost corner and the white's nearest."""
    away = position - centre
    angle = np.arccos(np.clip(away @ axis / np.linalg.norm(away, axis=1), -1.0, 1.0))
    return 0.5 * (angle[ball & (drawn < 1.0)].max() + angle[ball & (drawn >= 1.0)].min())


def cornea_normals(points, centre, radius, axis, drawn, limbus):
    """Version 6: the normals of a cornea over the iris's corners `points`.

    A real cornea is a dome more sharply curved than the white (`CORNEA_SHARE`
    of the ball's radius) meeting it at the limbus; its normals face a
    light in front and above at a point a little above the pupil. The
    ball's own normals, flatter, put that point under the upper lid, so
    the eye showed no catchlight. Only the normals change: the iris keeps
    its place and its depth. From `CORNEA_BLEND[0]` of the drawn iris's
    radius to `CORNEA_BLEND[1]` they turn back to the ball's, so no ring
    shows where the cornea meets the white.
    """
    dome = CORNEA_SHARE * radius
    rise = radius * np.cos(limbus) - np.sqrt(dome ** 2 - (radius * np.sin(limbus)) ** 2)
    cornea = points - (centre + rise * axis)
    cornea /= np.linalg.norm(cornea, axis=1)[:, None]
    ball = points - centre
    ball /= np.linalg.norm(ball, axis=1)[:, None]
    t = np.clip((drawn - CORNEA_BLEND[0]) / (CORNEA_BLEND[1] - CORNEA_BLEND[0]), 0.0, 1.0)
    t = (t * t * (3 - 2 * t))[:, None]
    normals = cornea * (1 - t) + ball * t
    return normals / np.linalg.norm(normals, axis=1)[:, None]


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
        out = np.hypot((xs + 0.5) / width - middle[0], (ys + 0.5) / height - middle[1]) / (radius * IRIS_SIZE)
        edge = np.clip((out - IRIS_EDGE[0]) / (IRIS_EDGE[1] - IRIS_EDGE[0]), 0.0, 1.0)
        keep = np.minimum(keep, edge * edge * (3 - 2 * edge))
    source = image.copy()
    rim = np.ones((height, width), np.float32)
    for side in (1.0, -1.0):
        middle, radius = iris_of(source, uv[np.sign(position[:, 0]) == side])
        dx, dy = (xs + 0.5) / width - middle[0], (ys + 0.5) / height - middle[1]
        r = np.hypot(dx, dy) / radius
        # Drawn at `IRIS_SIZE` of its painted radius, its pupil squeezed;
        # the white just outside the painted iris stretched in to meet it.
        drawn = r / IRIS_SIZE
        inside = drawn < 1.0
        ring = (drawn >= 1.0) & (r < 1.3)
        wanted = np.where(inside, np.power(np.maximum(drawn, 1e-6), PUPIL_SQUEEZE),
                          1.0 + (r - IRIS_SIZE) * 0.3 / (1.3 - IRIS_SIZE))
        scale = np.where(inside | ring, wanted / np.maximum(r, 1e-6), 1.0)
        sx = np.clip(((middle[0] + dx * scale) * width - 0.5).astype(int), 0, width - 1)
        sy = np.clip(((middle[1] + dy * scale) * height - 0.5).astype(int), 0, height - 1)
        moved = inside | ring
        image[moved] = source[sy[moved], sx[moved]]
        r = drawn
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
        drawn = out / IRIS_SIZE
        axis = position[ball & (drawn < 0.3)].mean(axis=0) - centre
        axis /= np.linalg.norm(axis)
        dome = ball & (drawn < CORNEA_BLEND[1])
        normals[dome] = cornea_normals(position[dome], centre, size, axis, drawn[dome],
                                       limbus_angle(position, centre, axis, ball, drawn))
    write_positions(model, primitive["attributes"]["POSITION"], position)
    write_positions(model, primitive["attributes"]["NORMAL"], normals)
    linear = to_linear(image[..., :3])
    blurred = linear.copy()
    for side in (1.0, -1.0):
        middle, radius = iris_of(source, uv[np.sign(position[:, 0]) == side])
        radius *= IRIS_SIZE
        sigma = EDGE_BLUR * radius * width
        soft = np.asarray(Image.fromarray(np.clip(linear * 255, 0, 255).astype(np.uint8)).filter(
            ImageFilter.GaussianBlur(sigma)), dtype=np.float32) / 255.0
        r = np.hypot((xs + 0.5) / width - middle[0], (ys + 0.5) / height - middle[1]) / radius
        band = np.clip(1.0 - np.abs(r - (EDGE_BAND[0] + EDGE_BAND[1]) / 2) / ((EDGE_BAND[1] - EDGE_BAND[0]) / 2), 0, 1)
        blurred = blurred * (1 - band[..., None]) + soft * band[..., None]
    linear = blurred
    luma = np.array([0.2126, 0.7152, 0.0722])
    light = linear @ luma
    # The iris: its painting's lightness drawn nearer its own mean (so the
    # pupil and the fibres show less, as through a real cornea), the pupil
    # no darker than `PUPIL_LIGHT` of that mean, and from `NEUTRAL_FROM` of
    # its radius out its lightness and hue going to a dark neutral limbal
    # ring, so the blend into the white passes through grey, not tan.
    brown = np.zeros_like(linear)
    for side in (1.0, -1.0):
        middle, radius = iris_of(source, uv[np.sign(position[:, 0]) == side])
        radius *= IRIS_SIZE
        r = np.hypot((xs + 0.5) / width - middle[0], (ys + 0.5) / height - middle[1]) / radius
        own = r < 1.4
        mean = float(light[(r > 0.35) & (r < 0.85)].mean())
        lit = mean * np.power(np.maximum(light, 1e-5) / mean, IRIS_CONTRAST)
        lit = np.maximum(lit, PUPIL_LIGHT * mean)
        t = np.clip((r - NEUTRAL_FROM) / (1.0 - NEUTRAL_FROM), 0.0, 1.0)
        t = t * t * (3 - 2 * t)
        lit = lit * (1 - t) + mean * t
        hue = IRIS_HUE[None, None, :] * (1 - t[..., None]) + LIMBUS_HUE[None, None, :] * t[..., None]
        colour = (lit * rim)[..., None] * IRIS_LIGHT * hue / (hue @ luma)[..., None]
        brown = np.where(own[..., None], colour, brown)
    # The white: its painting's lightness times `WHITE_LIGHT`, in a warm
    # tint going pinker toward the eye's corners, shaded under the upper lid.
    out_r = np.full((height, width), 9.0, np.float32)
    for side in (1.0, -1.0):
        middle, radius = iris_of(source, uv[np.sign(position[:, 0]) == side])
        radius *= IRIS_SIZE
        out_r = np.minimum(out_r, np.hypot((xs + 0.5) / width - middle[0], (ys + 0.5) / height - middle[1]) / radius)
    toward = np.clip((out_r - WHITE_FROM) / (WHITE_TO - WHITE_FROM), 0.0, 1.0)[..., None]
    tint = WHITE_NEAR * (1 - toward) + WHITE_FAR * toward
    white = (light * WHITE_LIGHT * lid_shade(model, primitive, uv, position, (height, width)))[..., None] * tint / (tint @ luma)[..., None]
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


def softer_lower_lashes(model, report, assets):
    """Version 4: the lashes' map faded where only the lower lids' cards
    sample it (the cards below the eyes' middle). Version 5: the map is
    `LASH_PAINTING`'s, drawn into `LASH_CARDS`' layout, and the lower
    lashes shorter (`LOWER_LENGTH`)."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == "Lashes")
    primitive = mesh["primitives"][0]
    position = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    uv = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    eyes = next(m for m in model.json["meshes"] if m.get("name") == "Eyes")
    middle = float(read(model, eyes["primitives"][0]["attributes"]["POSITION"])[:, 1].mean())
    lower = (position[triangles][:, :, 1] < middle).all(axis=1)
    image = eye_texture(model, primitive["material"])
    folder = os.path.join(assets, "eyelashes")
    painting = np.asarray(Image.open(os.path.join(folder, LASH_PAINTING, LASH_PAINTING + ".png")).convert("RGBA"),
                          dtype=np.float32) / 255.0
    image = redrawn(os.path.join(folder, LASH_CARDS, LASH_CARDS + ".obj"),
                    os.path.join(folder, LASH_PAINTING, LASH_PAINTING + ".obj"), painting, image.shape[0])
    size = image.shape[:2]
    only_lower = triangle_mask(uv, triangles[lower], size) & ~triangle_mask(uv, triangles[~lower], size)
    image[..., 3] = np.where(only_lower, image[..., 3] * LOWER_LASHES, image[..., 3])
    # The cards at the inner corners (nearest the nose), whose roots stood
    # over the white as dark notches.
    across = np.abs(position[triangles][:, :, 0]).mean(axis=1)
    inner_x, outer_x = np.abs(position[:, 0]).min(), np.abs(position[:, 0]).max()
    inner = across < inner_x + INNER_LASHES_REACH * (outer_x - inner_x)
    only_inner = triangle_mask(uv, triangles[inner], size) & ~triangle_mask(uv, triangles[~inner], size)
    image[..., 3] = np.where(only_inner, image[..., 3] * INNER_LASHES, image[..., 3])
    image[..., :3] += (np.array(LASH_BROWN) - image[..., :3]) * LASH_BROWN_SHARE
    image[..., 3] *= LASH_OPACITY
    texture = model.json["materials"][primitive["material"]]["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    record = model.json["images"][model.json["textures"][texture]["source"]]
    data = io.BytesIO()
    Image.fromarray(np.clip(image * 255 + 0.5, 0, 255).astype(np.uint8), "RGBA").save(data, "PNG")
    writer = Writer(model)
    record["bufferView"] = writer._view(data.getvalue())
    record["mimeType"] = "image/png"
    writer.done()
    model.json["materials"][primitive["material"]]["alphaCutoff"] = LASH_CUTOFF
    # Shorter: each point drawn toward the skin point nearest it.
    from scipy.spatial import cKDTree
    body = next(m for m in model.json["meshes"] if m.get("name") == "Body")
    skin = read(model, body["primitives"][0]["attributes"]["POSITION"]).astype(np.float64)
    _, nearest = cKDTree(skin).query(position)
    root = skin[nearest]
    length = np.where(position[:, 1] < middle, LOWER_LENGTH, LASH_LENGTH)[:, None]
    write_positions(model, primitive["attributes"]["POSITION"], root + (position - root) * length)
    report["lower_lash_texels"] = int(only_lower.sum())


def vertex_normals(positions, triangles):
    """Area-weighted corner normals, shared by corners at the same place
    (so the map's seams don't show)."""
    _, welded = np.unique(np.round(positions / 1e-6).astype(np.int64), axis=0, return_inverse=True)
    welded = welded.ravel()
    a, b, c = (positions[triangles[:, k]] for k in range(3))
    face = np.cross(b - a, c - a)
    sums = np.zeros((welded.max() + 1, 3))
    for k in range(3):
        np.add.at(sums, welded[triangles[:, k]], face)
    sums /= np.maximum(np.linalg.norm(sums, axis=1), 1e-12)[:, None]
    return sums[welded]


def crease_lines(position, balls):
    """The upper lids' creases, from the skin's corners `position` and the
    eyeballs' `balls`: for each eye, (its middle, its radius, the lid's
    edge as x and y samples across it, its inner and outer x)."""
    lines = []
    for side in (1.0, -1.0):
        centre, radius = sphere(balls[np.sign(balls[:, 0]) == side])
        reach = np.linalg.norm(position - centre, axis=1)
        near = (reach < radius + 0.0015) & (position[:, 1] > centre[1]) & (position[:, 2] > centre[2]) \
            & (np.sign(position[:, 0]) == side)
        # The lid's edge: the lowest skin over the ball, across the eye.
        xs = position[near, 0]
        bins = np.linspace(xs.min(), xs.max(), 25)
        at = np.digitize(xs, bins)
        edge = np.array([(xs[at == k].mean(), position[near, 1][at == k].min()) for k in np.unique(at)])
        edge = edge[np.argsort(edge[:, 0])]
        # As one smooth arch (the bins' lowest corners zigzag between the
        # lid's front and its inside).
        fit = np.polyfit(edge[:, 0], edge[:, 1], 3)
        edge = np.c_[edge[:, 0], np.polyval(fit, edge[:, 0])]
        lines.append((centre, radius, edge, xs.min(), xs.max()))
    return lines


def crease_at(points, lines):
    """For each point: how far above its eye's crease it is (metres) and
    how much of the crease is there (none past the corners, behind the
    eye's front or far from it)."""
    above = np.full(len(points), 1.0)
    share = np.zeros(len(points))
    for centre, radius, edge, low, high in lines:
        u = np.clip((points[:, 0] - low) / (high - low), 0.0, 1.0)
        arch = np.sin(np.pi * u) ** 0.6
        crease_y = np.interp(points[:, 0], edge[:, 0], edge[:, 1]) + CREASE_UP * (0.3 + 0.7 * arch)
        inside = (points[:, 0] > low) & (points[:, 0] < high)
        amount = np.clip(np.sin(np.pi * u) * 1.6, 0.0, 1.0) * smooth((points[:, 2] - centre[2]) / 0.003) * inside
        amount *= np.linalg.norm(points - centre, axis=1) < radius + 0.01
        mine = amount > share
        above = np.where(mine, points[:, 1] - crease_y, above)
        share = np.maximum(share, amount)
    return above, share


def lid_crease(model, report):
    """Version 4: the upper lid's crease, `CREASE_UP` above the lid's edge
    over the iris and nearer it toward the corners. In the skin's shape, a
    soft groove `CREASE_DEPTH` deep and `CREASE_WIDTH` wide (the face's
    corners are about a millimetre apart there, too far apart for a fold),
    with the skin's normals made again; and in the normal map, which every
    skin shares, the fold itself (`FOLD_DEPTH`): the lid's skin sloping in
    to the line over `FOLD_BELOW` and the skin above it rising over
    `FOLD_ABOVE`. MakeHuman's base has no crease, and Paul's pictures show
    one in every face, a line following the lid's arch."""
    from PIL import ImageDraw
    from skin_detail import texel_size, normals as height_normals
    mesh = next(m for m in model.json["meshes"] if m.get("name") == "Body")
    primitive = mesh["primitives"][0]
    position = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    normals = read(model, primitive["attributes"]["NORMAL"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    eyes = next(m for m in model.json["meshes"] if m.get("name") == "Eyes")
    balls = read(model, eyes["primitives"][0]["attributes"]["POSITION"]).astype(np.float64)
    lines = crease_lines(position, balls)
    above, share = crease_at(position, lines)
    groove = np.exp(-(above / CREASE_WIDTH) ** 2) * share
    moved = position - (CREASE_DEPTH * groove)[:, None] * normals
    # The normals turned as much as the groove turns the faces (made again
    # outright, they no longer matched the smoother ones round them).
    turn = vertex_normals(moved, triangles) - vertex_normals(position, triangles)
    normals = normals + turn * (groove > 1e-4)[:, None]
    normals /= np.maximum(np.linalg.norm(normals, axis=1), 1e-12)[:, None]
    write_positions(model, primitive["attributes"]["POSITION"], moved)
    write_positions(model, primitive["attributes"]["NORMAL"], normals)
    # The fold in the normal map, at each texel's own point on the skin.
    material = model.json["materials"][primitive["material"]]
    texture = material["normalTexture"]["index"]
    record = model.json["images"][model.json["textures"][texture]["source"]]
    picture = Image.open(io.BytesIO(model.view(record["bufferView"]))).convert("RGB")
    size = picture.size[0]
    # Only the skin's outside faces near the crease, drawn into the map
    # (the lid's inside, round onto the eyeball, shares texels with it).
    uvs = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
    points, tris = position, triangles
    corner_normals = vertex_normals(position, triangles)
    facing = corner_normals[tris].mean(axis=1)[:, 2] > 0.3
    outside = np.ones(len(position), bool)
    for centre, radius, *_ in lines:
        outside &= np.linalg.norm(position - centre, axis=1) > radius + 0.0012
    chosen = np.nonzero((np.abs(above[tris]).min(axis=1) < 0.006) & (share[tris].max(axis=1) > 0)
                        & facing & outside[tris].all(axis=1))[0]
    index = Image.new("I", (size, size), 0)
    draw = ImageDraw.Draw(index)
    for k in chosen:
        draw.polygon([tuple(uvs[c] * size) for c in tris[k]], fill=int(k) + 1)
    under = np.asarray(index, dtype=np.int64) - 1
    texels = np.nonzero(under >= 0)
    t = tris[under[texels]]
    uv = np.c_[(texels[1] + 0.5) / size, (texels[0] + 0.5) / size]
    a, b, c = uvs[t[:, 0]], uvs[t[:, 1]], uvs[t[:, 2]]
    det = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (c[:, 0] - a[:, 0]) * (b[:, 1] - a[:, 1])
    det = np.where(np.abs(det) < 1e-14, 1e-14, det)
    wb = ((uv[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (c[:, 0] - a[:, 0]) * (uv[:, 1] - a[:, 1])) / det
    wc = ((b[:, 0] - a[:, 0]) * (uv[:, 1] - a[:, 1]) - (uv[:, 0] - a[:, 0]) * (b[:, 1] - a[:, 1])) / det
    at = position[t[:, 0]] * (1 - wb - wc)[:, None] + position[t[:, 1]] * wb[:, None] + position[t[:, 2]] * wc[:, None]
    d, amount = crease_at(at, lines)
    fold = np.where(d < 0, np.exp(-(d / FOLD_BELOW) ** 2), np.exp(-(d / FOLD_ABOVE) ** 2))
    height = np.zeros((size, size))
    height[texels] = -FOLD_DEPTH * 1000.0 * fold * amount
    mm = np.ones((size, size))
    mm[texels] = texel_size(points, uvs, tris, size)[under[texels]]
    slope = height_normals(height, mm)
    old = np.asarray(picture, dtype=np.float64) / 255.0 * 2.0 - 1.0
    old_x, old_y = old[..., 0] / np.maximum(old[..., 2], 0.05), old[..., 1] / np.maximum(old[..., 2], 0.05)
    new = np.stack([old_x + slope[..., 0] / slope[..., 2], old_y + slope[..., 1] / slope[..., 2], np.ones((size, size))], axis=-1)
    new /= np.linalg.norm(new, axis=-1, keepdims=True)
    changed = np.zeros((size, size), bool)
    changed[texels] = True
    out = np.where(changed[..., None], np.round((new * 0.5 + 0.5) * 255.0), np.asarray(picture)).astype(np.uint8)
    data = io.BytesIO()
    Image.fromarray(out, "RGB").save(data, "PNG")
    writer = Writer(model)
    record["bufferView"] = writer._view(data.getvalue())
    record["mimeType"] = "image/png"
    writer.done()
    report["crease_corners"] = int((groove > 0.1).sum())
    report["crease_texels"] = int(len(texels[0]))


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


def change(path, check=False, assets=None):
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
    softer_lower_lashes(model, report, assets)
    lid_crease(model, report)
    armature(model).setdefault("extras", {})[MARK] = VERSION
    report["bytes"] = model.write(path)
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    parser.add_argument("--assets", help="MakeHuman's system assets (the folder holding eyelashes/)")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    if not args.check and not args.assets:
        parser.error("--assets is needed (the lashes' painting)")
    report = change(path, check=args.check, assets=args.assets)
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
