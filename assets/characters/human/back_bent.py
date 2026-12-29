"""Gives the default shirt a pose corrective shape for a bent back: its
back pulled taut as the chest bends forward.

The default shirt keeps the folds MakeHuman's casual suit was modelled
with, down its back and across the shoulder blades. Standing, walking and
running they read as cloth. In a landing the chest bends forward 30
degrees and more on each of its two bones, the back of the shirt is
stretched over it, and those folds stayed as they were: from the
third-person camera one of them showed as a diagonal crease from the
right shoulder blade toward the spine (Paul, 2026-12-25). Neither the
shoulder nor the arm makes it: posed with them at rest, the crease is
the same. A shirt stretched over a rounded back is pulled taut, and its
folds there flatten.

The shape is the shirt's back as linear skinning poses it with the
`Chest` and `UpperChest` each turned `FULL` degrees forward, its folds
smoothed away (`ROUNDS` rounds of Taubin's smoothing, which doesn't
shrink a surface as plain averaging does), and carried back to rest
through each corner's own skinning matrix, as `correctives.py` carries
the body's shapes. Only the back between the armholes moves (`mask`):
behind the body, mostly off the arms and shoulders, below the collar and
above the tuck at the waist, each easing out over a few centimetres. No corner
is drawn nearer the posed skin than `EASE`, or nearer than it stood.
Its normals are the smoothed surface's: the file's own carry the folds
too, and the engine shades by them. The shirt's normal and colour maps
have the folds painted in as well, and in the engine a diagonal line
stayed on the flattened back (Paul's PC check, 2026-12-26): `flat_maps`
takes them out of the back of both maps, under the same mask drawn on
the image and softened at its edge, keeping the weave and the seams.
Standing, the back keeps its modelled folds.

The engine leans the shirt on the shape as the `UpperChest` bends forward
about `AXIS`, from `START` degrees (a standing chest is bent about 11) to
`FULL` (`crates/anim/src/correctives.rs`'s `GARMENT_CORRECTIVES`, which a
test holds to the rule this writes). The body has no shape of the name:
it is the shirt's own, listed in its mesh's
`extras.axcenity_own_correctives`, which `wardrobe_shapes.carry` keeps.

    python back_bent.py            (plain Python and NumPy; a few seconds)
    python back_bent.py --check    (fails if a garment listed lacks it)

Run it after `garment_refit.py` and `armhole_weights.py` (it reads the
shirt's places and weights as they leave), then `../shipped_versions.py`.
A second run changes nothing: a garment with the rule already is left
alone, and so are maps marked done (`MAPS_MARK` in the material's extras).
To make it again, start from the shirt as `garment_refit.py` leaves it.
"""

import argparse
import io
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import correctives  # noqa: E402
from glb import Glb  # noqa: E402
from PIL import Image  # noqa: E402
from refine import Writer, read  # noqa: E402

ITEMS = ("wardrobe/male-casualsuit01-shirt/MaleCasualsuit01Shirt.glb",)
PARTS, BODY = "HumanParts.glb", "Body"
SHAPE = "Corrective_Back_Bent"
#: The rule: the bone, the axis (in its parent's space at rest: forward)
#: and the degrees at which the shape starts and is full.
BONE, AXIS, START, FULL = "UpperChest", (1.0, 0.0, 0.0), 12.0, 30.0
#: The bones bent for the pose the shape is made in, each `FULL` degrees.
BENT = ("Chest", "UpperChest")
#: The back (the file faces +Z): corners behind `BACK` metres, easing in
#: over `BACK_FADE`.
BACK, BACK_FADE = -0.01, 0.03
#: A corner eases out of the shape as its weight on the shoulders, arms,
#: neck and head grows to this. The shoulder blades are partly on the
#: collarbones and take most of it; the armholes and sleeves none (at
#: 0.15 the crease, beside the right armhole, stayed).
ARM = 0.45
ARMS = ("Shoulder", "UpperArm", "Neck", "Head")
#: Between the tuck at the waist and the collar (metres up), easing over
#: the fades.
LOW, LOW_FADE = 1.02, 0.06
HIGH, HIGH_FADE = 1.40, 0.05
#: Taubin's smoothing: rounds, and the two steps of each.
ROUNDS, GROW, SHRINK = 30, 0.5, -0.53
#: The least a corner the shape moves in stands off the posed skin.
EASE = 0.006
#: A corner the shape moves less than this (metres) is left out of it.
LEAST = 0.00002
MARK = "axcenity_own_correctives"
VERSION = 1
#: The painted folds in the shirt's maps (`flat_maps`), in pixels of a
#: 2048-pixel image: the normal map's tilts broader than `MAP_FOLD` are
#: the folds (finer is the weave and the seams, kept); the colour map's
#: changes of brightness between `MAP_SHADE` sizes are their painted
#: light and shade; `MAP_EDGE` softens the mask's edge on the image.
MAP_FOLD, MAP_SHADE, MAP_EDGE = 2.5, (6.0, 60.0), 12.0
MAPS_MARK, MAPS_VERSION = "axcenity_back_maps", 1


def smooth(t):
    t = np.clip(t, 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def bent(rig, names):
    """Every joint's skinning matrix with the `BENT` bones turned."""
    local = list(rig.local)
    for name in names:
        i = rig.index[name]
        m = local[i].copy()
        m[:3, :3] = correctives.turn_about(np.array(AXIS), FULL) @ m[:3, :3]
        local[i] = m
    world = rig.world(local)
    return np.stack([world[j] @ rig.inverse_bind[k] for k, j in enumerate(rig.joints)])


def mesh_of(model, name=None):
    mesh = next(m for m in model.json["meshes"] if name is None or m.get("name") == name)
    primitive = mesh["primitives"][0]
    attributes = primitive["attributes"]
    points = read(model, attributes["POSITION"]).astype(np.float64)
    joints = read(model, attributes["JOINTS_0"]).astype(np.int64)
    weights = read(model, attributes["WEIGHTS_0"]).astype(np.float64)
    weights /= np.maximum(weights.sum(axis=1, keepdims=True), 1e-12)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    return mesh, primitive, points, joints, weights, triangles


def posed_skin(folder):
    """The body's skin with the `BENT` bones turned: its places and
    normals."""
    model = Glb(os.path.join(folder, PARTS))
    rig = correctives.Rig(model)
    _, _, points, joints, weights, triangles = mesh_of(model, BODY)
    posed = correctives.linear(points, joints, weights, bent(rig, BENT))[0]
    _, first, welded = np.unique(np.round(points / 1e-6).astype(np.int64), axis=0,
                                 return_index=True, return_inverse=True)
    normals = correctives.corner_normals(posed, triangles, welded.ravel(), len(first))
    return posed, normals


def stand_off(skin, points):
    """Each point's distance from the nearest corner of `skin`, measured
    out along that corner's normal (below 0 inside)."""
    places, normals = skin
    out = np.empty(len(points))
    for start in range(0, len(points), 256):
        chunk = points[start:start + 256]
        d = ((chunk[:, None, :] - places[None, :, :]) ** 2).sum(axis=2)
        near = np.argmin(d, axis=1)
        out[start:start + 256] = ((chunk - places[near]) * normals[near]).sum(axis=1)
    return out


def mask(rest, joints, weights, names):
    """How much of the shape each corner takes (0 to 1)."""
    on_arm = np.zeros(len(rest))
    for k, name in enumerate(names):
        if any(part in name for part in ARMS):
            on_arm += (weights * (joints == k)).sum(axis=1)
    return (smooth((BACK - rest[:, 2]) / BACK_FADE)
            * smooth(1.0 - on_arm / ARM)
            * smooth((rest[:, 1] - LOW) / LOW_FADE)
            * smooth((HIGH - rest[:, 1]) / HIGH_FADE))


def make(path, skin):
    """The shape of the garment at `path`: (moves, normal turns) per corner."""
    model = Glb(path)
    rig = correctives.Rig(model)
    _, primitive, rest, joints, weights, triangles = mesh_of(model)
    normals = read(model, primitive["attributes"]["NORMAL"]).astype(np.float64)
    _, first, welded = np.unique(np.round(rest / 1e-6).astype(np.int64), axis=0,
                                 return_index=True, return_inverse=True)
    welded = welded.ravel()
    count = len(first)
    edges = correctives.mesh_edges(triangles, welded)
    mats = bent(rig, BENT)
    posed, blended = correctives.linear(rest, joints, weights, mats)
    # Smoothed by places (corners at one place are one), each place as
    # far as its mask lets it.
    free = np.zeros(count)
    np.maximum.at(free, welded, mask(rest, joints, weights, rig.joint_names))
    at = np.zeros((count, 3))
    np.add.at(at, welded, posed)
    at /= np.bincount(welded, minlength=count)[:, None]
    around = np.bincount(edges.ravel(), minlength=count)[:, None]

    def pull(points):
        summed = np.zeros_like(points)
        np.add.at(summed, edges[:, 0], points[edges[:, 1]])
        np.add.at(summed, edges[:, 1], points[edges[:, 0]])
        return summed / np.maximum(around, 1) - points

    smoothed = at.copy()
    for _ in range(ROUNDS):
        smoothed = smoothed + GROW * free[:, None] * pull(smoothed)
        smoothed = smoothed + SHRINK * free[:, None] * pull(smoothed)
    target = smoothed[welded]
    # No nearer the skin than `EASE`, or than it stood.
    moved = np.linalg.norm(target - posed, axis=1) > LEAST
    was = stand_off(skin, posed[moved])
    now = stand_off(skin, target[moved])
    least = np.minimum(was, EASE)
    for _ in range(8):
        short = now < least
        if not short.any():
            break
        idx = np.nonzero(moved)[0][short]
        target[idx] = posed[idx] + (target[idx] - posed[idx]) * 0.5
        now[short] = stand_off(skin, target[idx])
    # Carried back to rest through each corner's own blended matrix.
    back = np.einsum("vij,vj->vi", np.linalg.inv(blended), np.c_[target, np.ones(len(target))])[:, :3]
    moves = back - rest
    moves[np.linalg.norm(moves, axis=1) < LEAST] = 0.0
    # The normals the smoothed back faces with, carried back to rest, in
    # place of the file's (as far as the mask lets them): the file's own
    # normals carry the folds too, and the engine shades by them, so a
    # shape that only turned them as its faces turned left the crease's
    # light and shade on the flattened cloth.
    shaped = correctives.corner_normals(target, triangles, welded, count)
    wanted = np.einsum("vij,vj->vi", np.linalg.inv(blended[:, :3, :3]), shaped)
    wanted /= np.maximum(np.linalg.norm(wanted, axis=1, keepdims=True), 1e-12)
    turns = (wanted - normals) * free[welded][:, None]
    return moves, turns


def blur(a, sigma):
    """`a` blurred by about a Gaussian of `sigma` pixels (three box
    blurs each way), its edges held."""
    width = int(round(np.sqrt(4.0 * sigma * sigma + 1.0))) | 1
    half = width // 2
    for axis in (0, 1):
        for _ in range(3):
            pad = [(0, 0)] * a.ndim
            pad[axis] = (half + 1, half)
            summed = np.cumsum(np.pad(a, pad, mode="edge"), axis=axis)
            size = summed.shape[axis]
            a = (np.take(summed, range(width, size), axis=axis)
                 - np.take(summed, range(0, size - width), axis=axis)) / width
    return a


def on_image(uv, triangles, values, size):
    """`values` (one per corner) drawn over the garment's triangles on a
    `size` image (texture space, v down): each pixel's value across its
    triangle, and 1 wherever a triangle lies."""
    drawn, cover = np.zeros((size, size)), np.zeros((size, size))
    at = uv * size
    for triangle in triangles:
        x, y = at[triangle, 0], at[triangle, 1]
        x0, x1 = max(int(x.min()), 0), min(int(x.max()) + 1, size - 1)
        y0, y1 = max(int(y.min()), 0), min(int(y.max()) + 1, size - 1)
        area = (y[1] - y[2]) * (x[0] - x[2]) + (x[2] - x[1]) * (y[0] - y[2])
        if x0 > x1 or y0 > y1 or abs(area) < 1e-12:
            continue
        gx, gy = np.meshgrid(np.arange(x0, x1 + 1) + 0.5, np.arange(y0, y1 + 1) + 0.5)
        a = ((y[1] - y[2]) * (gx - x[2]) + (x[2] - x[1]) * (gy - y[2])) / area
        b = ((y[2] - y[0]) * (gx - x[2]) + (x[0] - x[2]) * (gy - y[2])) / area
        c = 1.0 - a - b
        inside = (a >= -0.02) & (b >= -0.02) & (c >= -0.02)
        value = a * values[triangle[0]] + b * values[triangle[1]] + c * values[triangle[2]]
        part = drawn[y0:y1 + 1, x0:x1 + 1]
        part[inside] = np.maximum(part[inside], value[inside])
        cover[y0:y1 + 1, x0:x1 + 1][inside] = 1.0
    return drawn, cover


def flat_maps(model):
    """Takes the painted folds out of the back of the garment's normal and
    colour maps, as far as `mask` lets the shape flatten it: (normal map,
    colour map) as RGB pixels, and the images they replace."""
    rig = correctives.Rig(model)
    _, primitive, rest, joints, weights, triangles = mesh_of(model)
    uv = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
    material = model.json["materials"][primitive["material"]]
    textures, images = model.json["textures"], model.json["images"]
    normal_image = images[textures[material["normalTexture"]["index"]]["source"]]
    colour_image = images[textures[material["pbrMetallicRoughness"]["baseColorTexture"]["index"]]["source"]]

    def pixels(image):
        return np.asarray(Image.open(io.BytesIO(model.view(image["bufferView"]))).convert("RGB")).astype(np.float64)

    normal, colour = pixels(normal_image), pixels(colour_image)
    size = normal.shape[0]
    scale = size / 2048.0
    free, cover = on_image(uv, triangles, mask(rest, joints, weights, rig.joint_names), size)
    free = np.clip(blur(free, MAP_EDGE * scale) * cover, 0.0, 1.0)

    def within(values, sigma):
        """Blurred over the garment only (its background left out)."""
        return blur(values * cover, sigma) / (blur(cover, sigma) + 1e-6)

    # The normal map: its broad tilts taken out, the finer kept.
    tilts = normal / 127.5 - 1.0
    broad = np.stack([within(tilts[..., k], MAP_FOLD * scale) for k in (0, 1)], axis=-1)
    xy = tilts[..., :2] - free[..., None] * broad
    z = np.sqrt(np.clip(1.0 - (xy ** 2).sum(axis=-1), 0.0, 1.0))
    normal = (np.concatenate([xy, z[..., None]], axis=-1) + 1.0) * 127.5
    # The colour map: its folds' painted light and shade evened out.
    light = colour @ np.array([0.2126, 0.7152, 0.0722]) + 1.0
    middle = within(light, MAP_SHADE[0] * scale)
    wide = within(light, MAP_SHADE[1] * scale)
    colour = colour * ((wide / np.maximum(middle, 1.0)) ** free)[..., None]
    return (normal, normal_image), (colour, colour_image)


def write_maps(path):
    model = Glb(path)
    made = flat_maps(model)
    writer = Writer(model)
    for pixels, image in made:
        out = io.BytesIO()
        Image.fromarray(np.clip(pixels, 0, 255).round().astype(np.uint8)).save(out, "JPEG", quality=92)
        image["bufferView"] = writer._view(out.getvalue())
        image["mimeType"] = "image/jpeg"
    writer.done()
    primitive = model.json["meshes"][0]["primitives"][0]
    material = model.json["materials"][primitive["material"]]
    material.setdefault("extras", {})[MAPS_MARK] = MAPS_VERSION
    model.write(path)


def maps_done(model):
    primitive = model.json["meshes"][0]["primitives"][0]
    material = model.json["materials"][primitive["material"]]
    return (material.get("extras") or {}).get(MAPS_MARK) == MAPS_VERSION


def rule():
    return {"bone": BONE, "axis": list(AXIS), "start": START, "full": FULL, "version": VERSION}


def done(model):
    return any(SHAPE in ((mesh.get("extras") or {}).get(MARK) or {}) for mesh in model.json["meshes"])


def write(path, moves, turns):
    model = Glb(path)
    mesh = model.json["meshes"][0]
    primitive = mesh["primitives"][0]
    names = mesh["extras"]["targetNames"]
    writer = Writer(model)
    target = {"POSITION": writer.delta(moves, bounds=True)}
    if all("NORMAL" in t for t in primitive.get("targets") or []):
        target["NORMAL"] = writer.delta(turns)
    writer.done()
    primitive.setdefault("targets", []).append(target)
    names.append(SHAPE)
    mesh["weights"] = [0.0] * len(names)
    mesh["extras"].setdefault(MARK, {})[SHAPE] = rule()
    model.write(path)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE, help="the built human folder")
    parser.add_argument("--check", action="store_true", help="fail if a garment listed lacks the shape")
    args = parser.parse_args()
    paths = [os.path.join(args.folder, item) for item in ITEMS]
    todo = [path for path in paths if not done(Glb(path))]
    maps = [path for path in paths if not maps_done(Glb(path))]
    if args.check:
        for path in todo:
            print(f"{os.path.relpath(path, args.folder)} has no {SHAPE}")
        for path in maps:
            print(f"{os.path.relpath(path, args.folder)} has its back's painted folds")
        sys.exit(1 if todo or maps else 0)
    if not todo and not maps:
        print("back_bent: every garment has its shape and flattened maps")
        return
    skin = posed_skin(args.folder) if todo else None
    for path in todo:
        moves, turns = make(path, skin)
        moved = np.linalg.norm(moves, axis=1)
        write(path, moves, turns)
        print(f"  {os.path.relpath(path, args.folder)}: {SHAPE}, {int((moved > 0).sum())} corners,"
              f" at most {moved.max() * 1000:.1f} mm")
    for path in maps:
        write_maps(path)
        print(f"  {os.path.relpath(path, args.folder)}: the back's painted folds taken out of its maps")


if __name__ == "__main__":
    main()
