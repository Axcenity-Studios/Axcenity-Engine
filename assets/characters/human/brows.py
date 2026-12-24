"""Seats the brows on the skin and keeps their fine hairs.

MakeHuman's brows (`eyebrow008`) are cards cut out by their painting's
alpha, and in Paul's pictures of the smiles (2026-12-24) they read as
thin, broken and speckled, "like low-res alpha cutouts hovering slightly
off the brow ridge". Two causes, both measured on the base:

- **The cut-off.** The painting draws the brow as many fine hairs, most of
  them faint: half of its painted texels are under half opacity, and the
  glTF default cut-off (0.5) kept 5.4 % of the map, the darkest cores of
  the hairs, as broken dashes where nothing hashes the cut (no TAA). At
  `CUTOFF` it keeps 8.3 %; under TAA the Hair model hashes the cut over
  0.3 either side of it (`HAIR_HASH_BAND`), so the faint hairs from 0.05
  up draw by their opacity and the brow is soft and whole. (0.2 kept 11 %
  and drew the brow as one solid dark shape.)
- **The seat.** The cards' corners lay from 0.8 mm inside the skin to 2.5
  mm off it (median 0.6, one in ten over 1.6), so parts of the cards sank
  under the skin and others stood off the ridge. Each corner is moved
  along the skin's normal to `SEAT` off it.

Laid over Paul's reference sheet (2026-12-24, his neutral and Happy
faces against ours, aligned on the eyes and nose), the brows still read as
too heavy and too dark, which made the smiles look cross: `eyebrow008` is
an even, blunt bar that thins at the inner end, where his brows are
fullest at the inner end and arch gently to a tapered tail; and the Hair
model starts from the painting's colour (`melanin` only moves it), which
is near black (sRGB 11, 5, 5), so the brow's core was 0.35 of the
forehead's light against 0.47 to 0.50 on his. A third change:

- **The painting.** MakeHuman's `eyebrow002` (the same cards' faces, laid
  out differently) is drawn into `eyebrow008`'s layout face by face, so
  the cards keep their place and the brow shapes, and painted `COLOUR`, a
  dark brown, in place of its near-black (its core is 0.48 of the
  forehead's light in Blender with the cut-off at `CUTOFF`).

This step, in plain Python with NumPy, SciPy and Pillow, rewrites the `Brows`
mesh's corners, its painting and its material's cut-off in
`HumanParts.glb`, in place,
and marks the file (`extras.axcenity_brows` on the armature). A second run
changes nothing. Run it before `face_shapes.py`, whose brow shapes
follow the skin round each corner as it is:

    python brows.py --assets <MakeHuman system assets, unpacked>
    python brows.py --check    (fails while the base still has the old brows)
"""

import argparse
import io
import os
import struct
import sys

import numpy as np
from PIL import Image
from scipy.spatial import cKDTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import Writer, armature, read  # noqa: E402

PARTS = "HumanParts.glb"
MARK = "axcenity_brows"
VERSION = 3
#: The brows' alpha cut-off: where the painting's faint hairs still count
#: (0.35 with `eyebrow008`, whose hairs are fainter).
CUTOFF = 0.5
#: The painting drawn on the cards, and the cards' own (whose layout the
#: base's brows have).
PAINTING, CARDS = "eyebrow008", "eyebrow008"
#: The painting's colour (sRGB): the Hair model's starting colour.
COLOUR = (72, 50, 38)
#: The colour's share at a hair's faint edge and at its core.
HAIR_LIGHT, HAIR_DARK = 1.35, 0.55
#: How thick the painted brow is kept, at its inner end and at its tail
#: (a share of the painting's): laid over Paul's faces (2026-12-24) ours
#: drew nearly twice as thick at the inner end, a heavy, blunt head that
#: read as stern in the smiles (the coordinator, beside his Happy, Excited
#: and Laughing); at 0.62 they read as pencil lines. Version 3.
THICK_INNER, THICK_TAIL = 0.8, 1.0
#: The painting softened (a blur this wide, in its texels; none: blurred
#: 1.2 and denser at 0.8 the brows read as smooth smears without hairs,
#: the coordinator beside the locked faces, 2026-12-24), its opacity to
#: this power (over 1 the faint hairs fainter, so the hairs show apart) and faded in over this share of the brow at
#: the inner end: at 0.62 thick the brows read as pencil lines beside the
#: full, soft brows of Paul's photos, which he had asked for thicker and
#: less patchy (2026-12-24 04:59Z).
SOFTEN, DENSER, INNER_FADE_IN = 0.0, 1.0, 0.25
#: The inner end tapered: its thickness there this share of the rest of
#: the brow's, growing to all of it over `TAPER_OVER` of the brow. Beside
#: Paul's Happy (2026-12-24) our inner ends were thick, blunt and dark,
#: and the smile read as stern; his taper and are lighter (faded in over
#: a fifth of the brow, not 8 %).
INNER_TAPER, TAPER_OVER = 0.85, 0.3
#: How far off the skin each card corner sits (metres): clear of the skin
#: where the cards' brow shapes follow it less closely than the skin moves
#: (up to 0.6 mm, `face_shapes.smooth_binding`); 0.25 mm showed the skin
#: through the cards' seams in Happy and Worried.
SEAT = 0.0007
#: How far the brows' inner ends go up (metres), fading out over how far
#: along the brow: laid over Paul's neutral face, ours slanted down to the
#: nose where his are level at the inner end.
INNER_UP, INNER_FADE = 0.0038, 0.02
#: The whole brow up (metres): measured against Paul's Neutral (2026-12-24,
#: brow above the eye's corners, as a share of the eye's width) ours sat
#: 1.2 mm lower at the middle and 1.7 mm at the inner end.
BROW_UP = 0.0018
#: Points drawn on each skin triangle near the brows to find the skin under
#: a corner (the same each run).
SAMPLES = 200


def part(model, name):
    """(primitive, positions) of the mesh node named `name`."""
    for index in model.mesh_nodes():
        node = model.json["nodes"][index]
        if node["name"] == name:
            primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
            return primitive, read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    raise SystemExit(f"{PARTS} has no {name}")


def skin_under(body, normals, triangles, points):
    """Each point's offset along the skin's normal, and that normal: the
    nearest of points drawn over the skin's triangles round them."""
    low, high = points.min(axis=0) - 0.02, points.max(axis=0) + 0.02
    near = np.all([((body[triangles[:, k]] > low) & (body[triangles[:, k]] < high)).all(axis=1)
                   for k in range(3)], axis=0)
    tris = triangles[near]
    draw = np.random.default_rng(0).random((len(tris), SAMPLES, 2))
    over = draw.sum(axis=2) > 1
    draw[over] = 1 - draw[over]
    a, b, c = (body[tris[:, k]][:, None] for k in range(3))
    drawn = (a * (1 - draw[..., :1] - draw[..., 1:]) + b * draw[..., :1] + c * draw[..., 1:]).reshape(-1, 3)
    normal = normals[tris].sum(axis=1)
    normal /= np.linalg.norm(normal, axis=1)[:, None]
    normal = np.repeat(normal, SAMPLES, axis=0)
    _, nearest = cKDTree(drawn).query(points)
    return ((points - drawn[nearest]) * normal[nearest]).sum(axis=1), normal[nearest]


def layout(path):
    """(texture coordinates, faces as lists of their indices) of an OBJ."""
    uv, faces = [], []
    with open(path) as file:
        for line in file:
            if line.startswith("vt "):
                uv.append([float(v) for v in line.split()[1:3]])
            elif line.startswith("f "):
                faces.append([int(corner.split("/")[1]) - 1 for corner in line.split()[1:]])
    return np.array(uv), faces


def thinner(alpha):
    """The painting with each brow drawn thinner toward its middle line,
    most at the inner end (`THICK_INNER`), least at the tail
    (`THICK_TAIL`): every column of texels squeezed up or down toward
    where the column's hairs are thickest, so the hairs keep their
    drawing. The painting holds two brows, one above the other, each
    inner end at its blunter (taller) end."""
    out = np.zeros_like(alpha)
    height, width = alpha.shape
    rows = np.arange(height, dtype=np.float64)
    # The two brows split at the emptiest row between them (`eyebrow008`'s
    # upper brow crosses the map's middle).
    rows_sum = alpha.astype(np.float64).sum(axis=1)
    painted = np.nonzero(rows_sum > rows_sum.max() * 0.01)[0]
    first, last = painted.min(), painted.max()
    span = last - first
    middle = rows_sum[first + span // 4:last - span // 4 + 1]
    split = first + span // 4 + int(np.argmin(middle))
    for top, bottom in ((0, split), (split, height)):
        part = alpha[top:bottom].astype(np.float64)
        weight = part.sum(axis=0)
        columns = np.nonzero(weight > weight.max() * 0.02)[0]
        if len(columns) < 8:
            out[top:bottom] = part
            continue
        y = rows[top:bottom]
        middle = (part * y[:, None]).sum(axis=0)[columns] / weight[columns]
        line = np.polyval(np.polyfit(columns, middle, 3), np.arange(width))
        thick = (part > 64).sum(axis=0)
        first, last = columns.min(), columns.max()
        span = max(last - first, 1)
        inner_first = thick[first:first + span // 5].mean() > thick[last - span // 5:last + 1].mean()
        along = (np.arange(width) - first) / span
        toward_tail = np.clip(along if inner_first else 1.0 - along, 0.0, 1.0)
        keep = THICK_INNER + (THICK_TAIL - THICK_INNER) * toward_tail
        taper = np.clip(toward_tail / TAPER_OVER, 0.0, 1.0)
        keep = keep * (INNER_TAPER + (1.0 - INNER_TAPER) * taper * taper * (3 - 2 * taper))
        # Each texel takes the painting's from farther out from the line.
        source = line[None, :] + (y[:, None] - line[None, :]) / keep[None, :]
        inside = (source >= top) & (source <= bottom - 1)
        s0 = np.clip(np.floor(source).astype(int), top, bottom - 1)
        s1 = np.minimum(s0 + 1, bottom - 1)
        f = source - s0
        xs = np.broadcast_to(np.arange(width), s0.shape)
        sampled = alpha[s0, xs] * (1 - f) + alpha[s1, xs] * f
        fade = np.clip(toward_tail / INNER_FADE_IN, 0.0, 1.0)
        fade = fade * fade * (3 - 2 * fade)
        out[top:bottom] = np.where(inside, sampled, 0.0) * (0.35 + 0.65 * fade)[None, :]
    from scipy.ndimage import gaussian_filter
    out = gaussian_filter(out, SOFTEN)
    return 255.0 * (np.clip(out, 0.0, 255.0) / 255.0) ** DENSER


def painting_on_cards(assets, size):
    """`PAINTING` drawn into `CARDS`' layout: each texel of a card's face
    takes the colour at the same place in the painting's face (the two
    share their faces, in order), alpha kept, colour `COLOUR`."""
    folder = os.path.join(assets, "eyebrows")
    cards_uv, cards = layout(os.path.join(folder, CARDS, CARDS + ".obj"))
    paint_uv, painted = layout(os.path.join(folder, PAINTING, PAINTING + ".obj"))
    if [len(f) for f in cards] != [len(f) for f in painted]:
        raise SystemExit(f"{PAINTING} and {CARDS} don't share their faces")
    source = np.asarray(Image.open(os.path.join(folder, PAINTING, PAINTING + ".png")).convert("RGBA"),
                        dtype=np.float32)[..., 3]
    source = thinner(source)
    height, width = source.shape
    alpha = np.zeros((size, size), np.float32)
    ys, xs = np.mgrid[0:size, 0:size]
    u, v = (xs + 0.5) / size, 1 - (ys + 0.5) / size
    for card, paint in zip(cards, painted):
        for tri in [(0, k, k + 1) for k in range(1, len(card) - 1)]:
            a, b = cards_uv[[card[i] for i in tri]], paint_uv[[paint[i] for i in tri]]
            edges = np.array([a[1] - a[0], a[2] - a[0]]).T
            if abs(np.linalg.det(edges)) < 1e-12:
                continue
            l1, l2 = np.tensordot(np.linalg.inv(edges), np.stack([u - a[0, 0], v - a[0, 1]]), axes=1)
            inside = (l1 >= -1e-3) & (l2 >= -1e-3) & (l1 + l2 <= 1 + 1e-3)
            su = b[0, 0] + l1 * (b[1, 0] - b[0, 0]) + l2 * (b[2, 0] - b[0, 0])
            sv = b[0, 1] + l1 * (b[1, 1] - b[0, 1]) + l2 * (b[2, 1] - b[0, 1])
            x = np.clip(su * width - 0.5, 0, width - 1)
            y = np.clip((1 - sv) * height - 0.5, 0, height - 1)
            x0, y0 = x.astype(int), y.astype(int)
            x1, y1 = np.minimum(x0 + 1, width - 1), np.minimum(y0 + 1, height - 1)
            fx, fy = x - x0, y - y0
            sample = (source[y0, x0] * (1 - fx) * (1 - fy) + source[y0, x1] * fx * (1 - fy)
                      + source[y1, x0] * (1 - fx) * fy + source[y1, x1] * fx * fy)
            alpha[inside] = sample[inside]
    rgba = np.empty((size, size, 4), np.uint8)
    # Each hair darkest at its core and lighter toward its faint edges, so
    # the hairs show apart: in one flat colour, with alpha alone, the brows
    # read as smooth smears beside the near-black, many-toned painting
    # Paul locked (the coordinator, 2026-12-24).
    shade = HAIR_LIGHT - (HAIR_LIGHT - HAIR_DARK) * (alpha / 255.0)
    rgba[..., :3] = np.clip(np.array(COLOUR, np.float32) * shade[..., None] + 0.5, 0, 255).astype(np.uint8)
    rgba[..., 3] = np.clip(alpha + 0.5, 0, 255).astype(np.uint8)
    return rgba


def write_positions(model, accessor_index, positions):
    """Writes `positions` over the accessor's own bytes, with its bounds."""
    accessor = model.json["accessors"][accessor_index]
    view = model.json["bufferViews"][accessor["bufferView"]]
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    stride = view.get("byteStride", 12)
    data = bytearray(model.bin)
    for i, p in enumerate(positions.astype(np.float32)):
        struct.pack_into("<3f", data, start + i * stride, *p)
    model.bin = bytes(data)
    accessor["min"] = [float(v) for v in positions.min(axis=0)]
    accessor["max"] = [float(v) for v in positions.max(axis=0)]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--assets", help="MakeHuman's system assets, unpacked (for the painting)")
    parser.add_argument("--check", action="store_true", help="fail while the base still has the old brows")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    model = Glb(path)
    done = (armature(model).get("extras") or {}).get(MARK, 0)
    if args.check:
        if done != VERSION:
            print(f"{PARTS} has brows version {done}, not {VERSION}")
        raise SystemExit(0 if done == VERSION else 1)
    if done == VERSION:
        print(f"{PARTS} already has brows version {VERSION}")
        return
    if not args.assets:
        raise SystemExit("--assets: MakeHuman's system assets, unpacked (for the brows' painting)")
    # Version 1 only seated the cards: seating them again moves nothing, so
    # every step runs on either.
    body_primitive, body = part(model, "Body")
    normals = read(model, body_primitive["attributes"]["NORMAL"]).astype(np.float64)
    triangles = read(model, body_primitive["indices"]).reshape(-1, 3)
    brows_primitive, brows = part(model, "Brows")
    if done < 2:
        # The inner ends up, then seated on the skin with the rest.
        inner = np.abs(brows[:, 0]).min()
        along = (np.abs(brows[:, 0]) - inner) / INNER_FADE
        brows[:, 1] += INNER_UP * (1.0 - np.clip(along, 0.0, 1.0)) ** 2 + BROW_UP
    off, normal = skin_under(body, normals, triangles, brows)
    seated = brows + (SEAT - off)[:, None] * normal
    write_positions(model, brows_primitive["attributes"]["POSITION"], seated)
    material = model.json["materials"][brows_primitive["material"]]
    material["alphaCutoff"] = CUTOFF
    texture = material["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    image = model.json["images"][model.json["textures"][texture]["source"]]
    size = Image.open(io.BytesIO(model.view(image["bufferView"]))).size[0]
    out = io.BytesIO()
    Image.fromarray(painting_on_cards(args.assets, size), "RGBA").save(out, "PNG")
    writer = Writer(model)
    image["bufferView"] = writer._view(out.getvalue())
    image["mimeType"], image["name"] = "image/png", f"{PAINTING}_on_{CARDS}"
    writer.done()
    print(f"Brows: {len(brows)} corners from {off.min() * 1000:.2f} to {off.max() * 1000:.2f} mm off the skin "
          f"(median {np.median(off) * 1000:.2f}) seated at {SEAT * 1000:.2f} mm; cut-off {CUTOFF}; "
          f"{PAINTING} painted on {CARDS}'s cards at {size}")
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(path)


if __name__ == "__main__":
    main()
