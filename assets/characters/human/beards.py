"""Makes beards and moustaches of our own for the human base: no community
pack has one that is CC0 in every file (`wardrobe.vet`), and the avatar
maker on axcenity.com is to match photos of faces that have one.

Nothing comes from outside: each is grown from the body's own skin.

- **Where it grows** (`regions`): a smooth share, 0 to 1, over the skin
  of the face, in the head's own directions: round the head's upright
  axis (`AXIS`, degrees from the front), and height. The edges are
  measured on the base mesh. They follow the cheek line from the
  sideburns (up in front of the ear, `FULL_BACK`) down to the corner of
  the mouth, under the nose, along the neckline under the jaw, and round
  the lips (`LIPS_TOP`, `LIPS_BOTTOM`: the outline as Google's face
  landmarker finds it on a front picture of the base, measured once).
  The moustache follows the top lip to a little past the corners
  (`MOUSTACHE_REACH`, thinner toward its ends, drooping past them), with
  a small gap under the nose's middle.
- **The shell.** The body's triangles under that share are copied and
  lifted off the skin along its normals (`lift`, less toward the edges).
  Each corner keeps its skin corner's joints, weights and every shape but
  the body's own (`Body_`, `Bust_`), so the beard follows the face and
  body sliders and every expression (the jaw, the smile) as the brows do,
  with nothing fitted at run time.
- **The painting.** At `SIZE`: strands drawn out along the way the hair
  grows (`grows`: down and in on the cheeks and chin, back under the
  jaw, down and out on the moustache), their alpha thinning to nothing at
  the region's edge, brought to the hair's authored brown (`hair.py`), so
  its colour variants mean the same as on every hairstyle. Clumps thin
  the hair in places so skin shows through, strands are short in some
  patches and long in others, each with its own shade, and toward the
  edge (`edge`) they thin out to sparse hairs rather than stopping at a
  line. `hair_detail.py` reads the flow back from the painting and makes
  the normal and data maps (the template's are dropped: they belong to
  its own painting).
- **Trimmed.** The full beard's strands stop at its neckline
  (`neckline`, read by `hair_strands.py`), so it ends in a line just
  above the Adam's apple rather than in strands hanging down the neck.

Writes, into a hair folder (this one's `hair/`), each
`<key>/<Name>.glb` and `<Name>.item.json`, and its entry in
`hair.report.json`, in the new Facial hair slot (`beard`). The skeleton
and material come from a hairstyle as `hair.py` wrote it (`--template`,
short02). Plain Python (NumPy, Pillow):

    python -I beards.py hair --template <short02 from hair.py> [--only <text>]...

then `hair_detail.py --only <key>`, `hair_strands.py --only <key>`,
`hair_thumbnails.py --only <key>` and, last, `pack_shapes.py` on the
models.

Made by the Axcenity Engine contributors, and given away the same way
(CC0 1.0).
"""

import argparse
import io
import json
import os
import shutil
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from hair_detail import blur, convolve, raster  # noqa: E402
from refine import Writer, read  # noqa: E402

SEED = 20261226
PARTS_FILE = "HumanParts.glb"
SIZE = 1024
AUTHOR = "Axcenity Engine contributors (CC0)"
MARK = "axcenity_beard"
#: As `hair.py`'s (which needs Blender to import): the hair's authored
#: brown (sRGB) and the Hair model's values a person may set.
AUTHORED = (0.283, 0.203, 0.137)
VALUES = ["melanin", "redness", "dye", "dye_amount", "tint", "highlight", "shift_scale", "roughness_scale"]
#: Shapes of the body a beard doesn't follow (as for hair).
BODY_SHAPES = ("Body_", "Bust_", "Corrective_")
#: Where the angle round the head is measured from (metres, in front of
#: the ears, behind the face).
AXIS = np.array([0.0, 0.0, 0.03])
#: The lips' outline on the base, one side (|x|, y in metres): its top
#: edge and its bottom edge, the corner shared.
LIPS_TOP = np.array([[0.0, 1.5765], [0.0066, 1.5772], [0.0144, 1.5752], [0.0185, 1.5719],
                     [0.0223, 1.5700], [0.0236, 1.5681]])
LIPS_BOTTOM = np.array([[0.0, 1.5547], [0.0064, 1.5552], [0.0131, 1.5566], [0.0179, 1.5612],
                        [0.0202, 1.5641], [0.0236, 1.5681]])
#: The beard's edges round the head (degrees from the front: height in
#: metres). The top: under the nose, then the cheek line sloping up from
#: the moustache's corner to the sideburn; the bottom: the neckline, one
#: rounded line under the chin and jaw, rising to under the ear.
FULL_TOP = ([0, 7, 15, 25, 40, 52, 58, 64], [1.5885, 1.5885, 1.584, 1.596, 1.618, 1.640, 1.655, 1.675])
FULL_BOTTOM = ([0, 20, 35, 50, 62, 72], [1.509, 1.511, 1.517, 1.527, 1.543, 1.562])
#: The sideburn's back edge (degrees: in front of the ear, whose front is
#: at about 75 degrees and whose lobe hangs to 1.59 m) and how soft each edge is: the
#: cheek line thinning over about a centimetre, the neckline sharper (a
#: trimmed line just above the Adam's apple), the moustache's top softer. Over how far below the cheek line the beard
#: thickens (metres).
FULL_BACK = 64.0
SOFT_ANGLE = 4.0
CHEEK_SOFT = 0.005
NECK_SOFT = 0.0015
MOUSTACHE_SOFT = 0.0035
CHEEK_FADE = 0.015
#: The moustache: along the top lip from the middle (|x| metres) to a
#: little past the mouth's corners, how far it reaches up from the lip
#: (thinner toward its ends), how far past the corners it droops (metres
#: down per metre out), and the gap under the nose's middle (half width).
MOUSTACHE_REACH = ([0.0, 0.008, 0.016, 0.0236, 0.030], [0.0095, 0.0095, 0.008, 0.0055, 0.0028])
MOUSTACHE_END = 0.030
MOUSTACHE_DROOP = 0.6
MOUSTACHE_GAP = 0.0014
#: Where a beard's own map is seen from (metres): inside the mouth.
MAP_FROM = np.array([0.0, 1.565, 0.05])
#: The hair thins to nothing between this far off the lips' outline and
#: this far over it (metres): a soft, even line just over the lip.
LIP_MARGIN = 0.0003
LIP_OVER = 0.0005
#: Over how far from the lips the shell comes down to the skin (metres).
LIP_LIFT_REACH = 0.005

#: key: label, words, region, how far the shell lies off the skin, how
#: much of the painting's strands are kept where the region is whole, and
#: over how many texels its edges thin out (and `scale`, see `painting`).
BEARDS = {
    "beard_short": ("Short full beard", ["beard", "short", "full"],
                    {"region": "full", "lift": 0.0035, "cover": 0.86, "edge": 14.0}),
    "moustache": ("Moustache", ["moustache"], {"region": "moustache", "lift": 0.003, "cover": 0.8, "edge": 11.0, "scale": 3.0}),
}


def smooth(edge0, edge1, x):
    t = np.clip((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def round_the_head(points):
    """Each point's angle round the head's upright axis (degrees, 0 at the
    front, the same either side) and its side (+1 left, -1 right)."""
    d = points - AXIS
    return np.degrees(np.arctan2(np.abs(d[:, 0]), d[:, 2])), np.where(points[:, 0] >= 0.0, 1.0, -1.0)


def neckline(points):
    """The full beard's trimmed bottom edge under each point (metres):
    strands stop where they cross it (`hair_strands.py`)."""
    angle, _ = round_the_head(points)
    return np.interp(angle, *FULL_BOTTOM)


def off_the_lips(points, reach=None):
    """0 on the lips (and in the mouth behind them), 1 a little way off
    (`LIP_MARGIN`, or `reach` metres)."""
    x, y = np.abs(points[:, 0]), points[:, 1]
    top = np.interp(x, LIPS_TOP[:, 0], LIPS_TOP[:, 1])
    bottom = np.interp(x, LIPS_BOTTOM[:, 0], LIPS_BOTTOM[:, 1])
    middle = 0.5 * (top + bottom)
    half = 0.5 * (top - bottom)
    inside = half - np.abs(y - middle)
    # Past the corner: off the lips by how far beyond it.
    inside = np.where(x > LIPS_TOP[-1, 0], -(x - LIPS_TOP[-1, 0]) - np.abs(y - LIPS_TOP[-1, 1]), inside)
    near_face = points[:, 2] > 0.10
    return np.where(near_face, smooth(-LIP_OVER, reach or LIP_MARGIN, -inside), 1.0)


def regions(name, points):
    """How much of region `name` each point is in (0 to 1)."""
    angle, _ = round_the_head(points)
    y = points[:, 1]
    if name == "full":
        top = np.interp(angle, *FULL_TOP)
        bottom = np.interp(angle, *FULL_BOTTOM)
        share = smooth(-CHEEK_SOFT, CHEEK_SOFT, top - y) * smooth(-NECK_SOFT, NECK_SOFT, y - bottom)
        share *= smooth(-SOFT_ANGLE, SOFT_ANGLE, FULL_BACK - angle)
        # Thinner toward the cheek line, full from a little below it: the
        # chin, the jaw and round the mouth are densest.
        cheek = smooth(12.0, 22.0, angle)
        share *= 1.0 - cheek * 0.45 * (1.0 - smooth(0.0, CHEEK_FADE, top - y))
    elif name == "moustache":
        x = np.abs(points[:, 0])
        corner = LIPS_TOP[-1]
        # The top lip's edge, carried on past the corner and drooping.
        lip = np.where(x <= corner[0], np.interp(x, LIPS_TOP[:, 0], LIPS_TOP[:, 1]),
                       corner[1] - (x - corner[0]) * MOUSTACHE_DROOP)
        top = lip + np.interp(x, *MOUSTACHE_REACH)
        share = smooth(-0.5 * MOUSTACHE_SOFT, 0.5 * MOUSTACHE_SOFT, top - y)
        share *= smooth(-0.0008, 0.0008, y - (lip - 0.0006))
        share *= smooth(-0.002, 0.002, MOUSTACHE_END - x)
        # Thinner toward its ends, and a small gap under the nose's middle.
        share *= 1.0 - 0.55 * smooth(0.014, MOUSTACHE_END, x)
        share *= 1.0 - 0.4 * (1.0 - smooth(0.4 * MOUSTACHE_GAP, MOUSTACHE_GAP, x))
        # Only the front of the face (not the cheeks behind the corners).
        share *= points[:, 2] > 0.105
    else:
        raise ValueError(name)
    return share * off_the_lips(points) * outside_the_mouth(points) * (points[:, 2] > -0.02)


def facing_out(points, normals):
    """1 where the skin faces away from inside the mouth (`MAP_FROM`), as
    the face's outer skin does; 0 where it faces in (the mouth's inside,
    which the lips' outline doesn't reach)."""
    return (np.einsum("ij,ij->i", normals, points - MAP_FROM) > 0.0).astype(np.float64)


def outside_the_mouth(points):
    """0 inside the mouth: round the lips, the skin more than 3 mm behind
    the front of the face there (the lips' and cheeks' inner sides)."""
    box = (np.abs(points[:, 0]) < 0.034) & (points[:, 1] > 1.545) & (points[:, 1] < 1.588) & (points[:, 2] > 0.05)
    out = np.ones(len(points))
    index = np.nonzero(box)[0]
    p = points[index]
    across = np.hypot(p[:, None, 0] - p[None, :, 0], p[:, None, 1] - p[None, :, 1])
    front = np.where(across < 0.0025, p[None, :, 2], -np.inf).max(axis=1)
    out[index] = (p[:, 2] > front - 0.003).astype(np.float64)
    return out


def grows(name, points, normals):
    """The way the hair grows at each point, along the skin: down and a
    little in on the cheeks and chin (back toward the throat under the
    jaw), down and out on a moustache."""
    side = np.where(points[:, 0] >= 0.0, 1.0, -1.0)
    if name == "moustache":
        way = np.stack([0.8 * side, -np.ones(len(points)), np.zeros(len(points))], axis=1)
    else:
        way = np.stack([-0.2 * side, -np.ones(len(points)), -0.45 * np.ones(len(points))], axis=1)
        # The moustache part of a full beard grows down and out.
        lip = (points[:, 1] > 1.566) & (np.abs(points[:, 0]) < 0.026) & (points[:, 2] > 0.13)
        way[lip] = np.stack([0.8 * side[lip], -np.ones(int(lip.sum())), np.zeros(int(lip.sum()))], axis=1)
    way -= normals * np.einsum("ij,ij->i", way, normals)[:, None]
    return way / np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-9)


def body():
    model = Glb(os.path.join(HERE, PARTS_FILE))
    mesh = next(m for m in model.json["meshes"] if m.get("name") == "Body")
    primitive = mesh["primitives"][0]
    a = primitive["attributes"]
    parts = {k: read(model, a[v]) for k, v in (("points", "POSITION"), ("normals", "NORMAL"), ("uvs", "TEXCOORD_0"),
                                               ("joints", "JOINTS_0"), ("weights", "WEIGHTS_0"))}
    parts["triangles"] = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    parts["names"] = mesh["extras"]["targetNames"]
    parts["targets"] = primitive["targets"]
    parts["model"] = model
    return parts


def painting(points, triangles, uvs, share, way, cover, edge, scale, rng, lips=None):
    """The colour map (strands, alpha to the region's edge) and the flow
    the strands run along, at `SIZE`. Over `edge` texels in from the
    region's edge the strands thin out, the kept ones fading too, so it ends
    in sparse hairs over the skin rather than at a line. `scale` is how many
    texels a millimetre of skin spans against the full beard's (whose map
    spreads a whole jaw): strands and clumps are sized in millimetres."""
    under, ys, xs, tri, bary = raster(uvs, triangles, SIZE)
    # The way the hair grows, in texels: each triangle's along-u and
    # along-v directions over the skin, the growth written in them.
    p, t = points[triangles], uvs[triangles] * SIZE
    e1, e2 = p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]
    d1, d2 = t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
    w = (way[triangles] * bary_mean()).sum(axis=1)
    # Solve w = a e1 + b e2 (least squares), then (a, b) into texels.
    m = np.stack([e1, e2], axis=2)
    ab = np.einsum("nij,nj->ni", np.linalg.pinv(m), w)
    texel = ab[:, 0:1] * d1 + ab[:, 1:2] * d2
    texel /= np.maximum(np.linalg.norm(texel, axis=1, keepdims=True), 1e-9)
    flow = np.zeros((SIZE, SIZE, 2))
    flow[ys, xs] = texel[under[ys, xs]]
    # Spread past the islands' edges, so strands near them run on.
    inside = (under >= 0).astype(np.float64)
    for k in range(2):
        spread = blur(flow[..., k] * inside, 6.0) / np.maximum(blur(inside, 6.0), 1e-6)
        flow[..., k] = np.where(under >= 0, flow[..., k], spread)
    flow /= np.maximum(np.linalg.norm(flow, axis=-1, keepdims=True), 1e-6)
    there = np.zeros((SIZE, SIZE))
    there[ys, xs] = (share[tri] * bary).sum(axis=1)
    there = np.clip(blur(there, 1.0), 0.0, 1.0)
    # Strands: noise drawn out along the flow, short in some patches and
    # long in others, ranked, each kept where the region asks more than its
    # rank. Clumps (a broad noise) thin the hair here and thicken it there,
    # so skin shows through in places near the edges; each strand has its own shade.
    def ranked(field):
        out = np.empty(field.size)
        out[np.argsort(field, axis=None)] = np.linspace(0.0, 1.0, field.size)
        return out.reshape(field.shape)

    clumps = ranked(blur(rng.random((SIZE, SIZE)), 9.0 * scale))
    lengths = ranked(blur(rng.random((SIZE, SIZE)), 14.0 * scale))
    noise = rng.random((SIZE, SIZE))
    short, long = (round(6 * scale), round(15 * scale))
    strands = np.where(lengths < 0.5, ranked(convolve(noise, flow, short)), ranked(convolve(noise, flow, long)))
    rank = ranked(strands)
    # Along the lips the hair runs full to its edge (a soft, even line just
    # over the lip), so the lips count as inside the region there.
    inside = there > 0.5
    if lips is not None:
        on_lips = np.zeros((SIZE, SIZE))
        on_lips[ys, xs] = (lips[tri] * bary).sum(axis=1)
        inside |= blur(on_lips, 2.0 * scale) > 0.05
    depth = inward(inside, edge)
    # Clumps thin the hair toward the edges only: well inside, they barely do,
    # so the skin shows through near the outline and not in flecks mid-cheek.
    keep = there * cover * ((0.72 + 0.4 * clumps) * (1.0 - depth) + (0.95 + 0.15 * clumps) * depth) * depth
    alpha = np.clip((keep - rank) / 0.06 + 0.5, 0.0, 1.0) * (there > 0.01) * (0.35 + 0.65 * depth)
    shade = ranked(convolve(rng.random((SIZE, SIZE)), flow, round(10 * scale)))
    light = 0.55 + 0.7 * shade + 0.25 * (clumps - 0.5)
    colour = np.empty((SIZE, SIZE, 4))
    colour[..., :3] = np.clip(np.array(AUTHORED)[None, None, :] * light[..., None], 0.0, 1.0)
    colour[..., 3] = alpha
    flow_picture = np.dstack([flow * 0.5 + 0.5, np.zeros((SIZE, SIZE))])
    return (Image.fromarray(np.round(colour * 255).astype(np.uint8), "RGBA"),
            Image.fromarray(np.round(flow_picture * 255).astype(np.uint8), "RGB"),
            {"covered_texels": int((alpha > 0.5).sum())})


def inward(mask, edge):
    """0 at the edge of `mask` to 1 `edge` texels in (4-neighbour steps),
    softened a little. Holes in it (the mouth, inside the full beard) are
    counted as inside, so the hair runs full to the lips; a band narrower
    than twice `edge` (the full beard over the top lip) still keeps its
    middle."""
    outside = np.zeros(mask.shape, dtype=bool)
    outside[0, :] = outside[-1, :] = outside[:, 0] = outside[:, -1] = True
    outside &= ~mask
    # The background, grown from the border through everything not in the mask.
    while True:
        grown = outside.copy()
        grown[1:, :] |= outside[:-1, :]
        grown[:-1, :] |= outside[1:, :]
        grown[:, 1:] |= outside[:, :-1]
        grown[:, :-1] |= outside[:, 1:]
        grown &= ~mask
        if (grown == outside).all():
            break
        outside = grown
    current = ~outside
    steps = np.zeros(mask.shape)
    for _ in range(int(round(edge))):
        current = (current & np.roll(current, 1, 0) & np.roll(current, -1, 0)
                   & np.roll(current, 1, 1) & np.roll(current, -1, 1))
        steps += current
    return np.clip(blur(steps / max(edge, 1.0), 1.5), 0.0, 1.0)


def bary_mean():
    return np.full((1, 3, 1), 1.0 / 3.0)


def png(picture):
    out = io.BytesIO()
    picture.save(out, format="PNG")
    return out.getvalue()


def make(folder, key, label, words, how, skin, template, colours):
    """Writes beard `key` into `folder`; returns its report entry."""
    rng = np.random.default_rng(SEED)
    points = skin["points"].astype(np.float64)
    normals = skin["normals"].astype(np.float64)
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)
    # Only the face's outer skin: the inside of the mouth faces in.
    share = regions(how["region"], points) * facing_out(points, normals)
    head = points[:, 1] > 1.45
    tris = skin["triangles"]
    # Every triangle the region touches, so the painting thins out inside
    # the shell rather than stopping at its triangles' edges; along the lips,
    # the triangles reaching onto them too, so the hair ends in the
    # painting's soft line over the lip rather than in triangles' notches.
    chosen = tris[(share[tris] > 0.02).any(axis=1) & head[tris].all(axis=1)
                  & (outside_the_mouth(points)[tris] > 0).all(axis=1) & (off_the_lips(points)[tris] > 0).any(axis=1)
                  & (facing_out(points, normals)[tris] > 0).all(axis=1)]
    # One corner for each place: the skin's map has a seam under the jaw
    # (its corners doubled there), which would leave the shell in two
    # pieces and the strands parting along it.
    keys = np.round(points * 1e5).astype(np.int64)
    _, first_at, place = np.unique(keys, axis=0, return_index=True, return_inverse=True)
    chosen = first_at[place.reshape(-1)][chosen]
    chosen = chosen[(chosen[:, 0] != chosen[:, 1]) & (chosen[:, 1] != chosen[:, 2]) & (chosen[:, 0] != chosen[:, 2])]
    used = np.unique(chosen)
    renumber = np.full(len(points), -1, dtype=np.int64)
    renumber[used] = np.arange(len(used))
    triangles = renumber[chosen]
    s = share[used]
    # Lifted less by the lips: lifted along the skin's normals there, the
    # shell's edge stands off the lips and leaves a rim of bare skin round them.
    lift = how["lift"] * (0.35 + 0.65 * s) * (0.15 + 0.85 * off_the_lips(points[used], LIP_LIFT_REACH))
    shell = points[used] + normals[used] * lift[:, None]
    # A map of its own: the shell seen from inside the mouth (`MAP_FROM`),
    # by angle round and up, which unfolds the face, the jaw and the
    # throat without overlapping (the skin's own map has them in pieces
    # far apart).
    d = shell - MAP_FROM
    uv = np.stack([np.arctan2(d[:, 0], d[:, 2]), -np.arctan2(d[:, 1], np.hypot(d[:, 0], d[:, 2]))], axis=1)
    low, high = uv.min(axis=0), uv.max(axis=0)
    span = float((high - low).max()) * 1.04
    uv = (uv - low - 0.5 * ((high - low) - span)) / span
    colour, flow, painted = painting(shell, triangles, uv, s, grows(how["region"], points[used], normals[used]),
                                     how["cover"], how["edge"], how.get("scale", 1.0), rng,
                                     lips=1.0 - off_the_lips(points[used]))

    model = Glb(template)
    name = "".join(part.capitalize() for part in key.split("_"))
    j = model.json
    mesh = j["meshes"][0]
    primitive = mesh["primitives"][0]
    writer = Writer(model)
    joint_of = {n: i for i, n in enumerate(model.joint_names())}
    body_joints = skin["model"].joint_names()
    remap = np.array([joint_of.get(n, 0) for n in body_joints])
    joints = remap[skin["joints"][used].astype(np.int64)]
    primitive["attributes"] = {
        "POSITION": writer.dense(shell, np.float32, bounds=True),
        "NORMAL": writer.dense(normals[used], np.float32),
        "TEXCOORD_0": writer.dense(uv, np.float32),
        "JOINTS_0": writer.dense(joints, np.uint8 if len(remap) < 256 else np.uint16),
        "WEIGHTS_0": writer.dense(skin["weights"][used].astype(np.float32), np.float32),
    }
    primitive["indices"] = writer.dense(triangles.reshape(-1, 1), np.uint32, target=34963)
    names, targets = [], []
    for target_name, target in zip(skin["names"], skin["targets"]):
        if target_name.startswith(BODY_SHAPES):
            continue
        moved = read(skin["model"], target["POSITION"])[used].astype(np.float32)
        if np.abs(moved).max() <= 1e-5:
            continue
        names.append(target_name)
        targets.append({"POSITION": writer.delta(moved, least=1e-6, bounds=True)})
    primitive["targets"] = targets
    mesh["extras"] = dict(mesh.get("extras") or {}, targetNames=names)
    mesh["weights"] = [0.0] * len(names)
    mesh["name"] = name
    writer.done()
    for node in j["nodes"]:
        if "mesh" in node:
            node["name"] = name
    binary = bytearray(model.bin)
    material = j["materials"][0]
    # The template's normal and data maps are its own painting's, on its own
    # texture coordinates: drop them, so hair_detail.py makes the beard's.
    material.pop("normalTexture", None)
    for mark in ("axcenity_hair_data", "axcenity_hair_detail"):
        material.get("extras", {}).pop(mark, None)
    for index, picture in ((material["pbrMetallicRoughness"]["baseColorTexture"]["index"], colour),
                           (material["extras"]["axcenity_hair_flow"]["index"], flow)):
        image = j["images"][j["textures"][index]["source"]]
        data = png(picture)
        binary.extend(b"\0" * (-len(binary) % 4))
        j["bufferViews"].append({"buffer": 0, "byteOffset": len(binary), "byteLength": len(data)})
        binary.extend(data)
        image["bufferView"] = len(j["bufferViews"]) - 1
        image["mimeType"] = "image/png"
        image["name"] = name + ("_Colour" if picture is colour else "_Flow")
    model.bin = bytes(binary)
    material.setdefault("extras", {})[MARK] = {"region": how["region"]}
    target = os.path.join(folder, key)
    if os.path.isdir(target):
        shutil.rmtree(target)
    os.makedirs(target)
    model.write(os.path.join(target, name + ".glb"))
    item = {
        "format_version": 1,
        "id": "axcenity/" + key.replace("_", "-"),
        "label": label,
        "kind": "groom",
        "slot": "beard",
        "tier": "built_in",
        "bases": ["axcenity/human"],
        "materials": [{"name": "Hair", "shading": "hair", "label": "Hair", "role": "primary", "values": VALUES}],
        "fit": {"method": "shapes", "follows": names},
        "groom": {"mesh": {"file": name + ".glb", "object": "AxcenityHuman/" + name}},
        "variants": colours,
        "tags": sorted(set(words) | {"facial-hair"}),
        "source": {"author": AUTHOR, "licence": "CC0-1.0", "url": "https://github.com/Axcenity-Studios/Axcenity-Engine"},
        # Made here, not yet passed in the engine and in review
        # (docs/development/character-studio/asset-quality.md): a draft, like the hairstyles.
        "quality": "draft",
    }
    with open(os.path.join(target, name + ".item.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(item, f, indent=2)
        f.write("\n")
    return {"id": item["id"], "label": label, "name": key, "licence": "CC0", "author": AUTHOR,
            "url": item["source"]["url"], "pack": None, "slot": "beard", "made_from": "the body's skin",
            "faces": len(triangles), "shapes": len(names), **painted}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", help="a library's hair folder, as hair.py wrote it")
    parser.add_argument("--template", required=True, help="a hairstyle as hair.py wrote it, for its skeleton and material")
    parser.add_argument("--only", action="append", help="only beards whose key has this text")
    args = parser.parse_args()
    report_path = os.path.join(args.folder, "hair.report.json")
    with open(report_path, encoding="utf-8") as f:
        report = json.load(f)
    skin = body()
    # The hairstyles' colours, from the template's manifest beside it.
    beside = os.path.dirname(args.template)
    with open(next(os.path.join(beside, f) for f in os.listdir(beside) if f.endswith(".item.json")),
              encoding="utf-8") as f:
        colours = json.load(f).get("variants", [])
    for key, (label, words, how) in BEARDS.items():
        if args.only and not any(o in key for o in args.only):
            continue
        entry = make(args.folder, key, label, words, how, skin, args.template, colours)
        report["taken"] = [t for t in report["taken"] if t["id"] != entry["id"]] + [entry]
        print(f"beards: {key}:", json.dumps({k: v for k, v in entry.items() if k not in ("author", "url")}))
    with open(report_path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(report, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
