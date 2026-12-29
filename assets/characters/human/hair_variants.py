"""Makes hairstyles MakeHuman has none of out of its own: receding at the
temples, bald on top, thin on top, a side parting, short curls, a buzz cut and short
hair combed back (2026-12-26:
the avatar maker on axcenity.com matches a photo's hair to the nearest
hairstyle, and these are what most faces it was tried on lacked; no
community pack has one that is CC0 in every file, `wardrobe.vet`).

Each variant starts from one of MakeHuman's system hairstyles as `hair.py`
converted it, before `hair_detail.py` and `hair_cards.py`, and changes it
in one of two ways:

- **Thinned** (`thin`): over a region of the head the painted strands go,
  all of them or a share (`keep` is the share left where the region is
  whole), so the hair there ends or thins out strand by strand as it would.
  Each strand has a value of its own, the same along it (noise drawn out
  along the painting's flow), and goes where the region asks more than its
  value. Where nothing is kept, the faces wholly inside the region go too,
  so `hair_cards.py` walks no cards over bare skin. The region is a smooth
  mask over the head (`regions`, in the head's own directions), each texel
  placed on the head through the faces under it (`hair_detail.raster`).
- **Lowered** (`lower`): every corner is brought nearer the head, keeping
  a share of how far off the skin it was (along the skin's normal), so a
  large style becomes a close one. Its shapes are kept: they are changes
  of place, and the face and body sliders move it as they did.

The variant is written into the library beside its source, with a manifest
of its own and its entry in `hair.report.json`, so `take_library.py`
takes it as it takes the rest. Plain Python (NumPy, Pillow):

    python -I hair_variants.py <library>/human/hair [--only <text>]...

then `take_library.py --add`, `hair_detail.py --only <key>` and, for the
ones in `hair_cards.STYLES`, `hair_cards.py --only <key>`.

Made by the Axcenity Engine contributors from MakeHuman's CC0 hairstyles,
and given away the same way (CC0 1.0).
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
from hair_detail import FLOW_SIGMA, LENGTH, blur, convolve, image_of, raster, strand_flow  # noqa: E402
from refine import Writer, read  # noqa: E402

SEED = 20261226
#: How far the edge of a thinned region's strands is spread (a share of
#: the strand noise's range): soft, so strands end one by one.
EDGE = 0.08
PARTS_FILE = "HumanParts.glb"
AUTHOR = "Axcenity Engine contributors, from MakeHuman's {source} (CC0)"
MARK = "axcenity_hair_variant"
# The head the regions are drawn on: `hair_detail.head_distance`'s.
MIDDLE = np.array([0.0, 1.655, 0.015])
RADII = np.array([0.078, 0.112, 0.098])

#: key: (source, label, words, change). A thinned variant names its region
#: and how much of the alpha is kept inside it; a lowered one the share of
#: its distance off the head it keeps.
VARIANTS = {
    "short04_receding": ("short04", "Short, receding at the temples", ["short", "receding"],
                         {"thin": "temples", "keep": 0.0}),
    "short01_bald_top": ("short01", "Short at the sides, bald on top", ["short", "bald"],
                         {"thin": "top", "keep": 0.0}),
    "short02_thin_top": ("short02", "Short, thin on top", ["short", "thinning"],
                         {"thin": "top", "keep": 0.4}),
    # MakeHuman's side-swept short hair parts on the left already; its
    # fringe hangs over an eye. Trimmed at the brows, it is a short cut
    # with a side parting.
    "short03_side_part": ("short03", "Short with a side parting", ["short", "parted"],
                          {"thin": "fringe", "keep": 0.0}),
    "afro01_short_curls": ("afro01", "Short curls", ["short", "curly"], {"lower": 0.4}),
    # 2026-12-29: the avatar maker's ordinary test photos needed a buzz cut and a short cut
    # combed back. MakeHuman's short hair brought down to the scalp is a buzz cut; its
    # swept-back short hair, lowered by half, lies flat instead of standing in spikes.
    "short01_buzz": ("short01", "Buzz cut", ["short", "buzz"], {"lower": 0.12}),
    "short04_swept_back": ("short04", "Short, combed back", ["short", "swept"], {"lower": 0.5}),
    "long01_soft_hairline": ("long01", "Long, lower hairline", ["long", "straight"],
                             {"hairline": 0.012, "temples": 0.016}),
    "long01_wavy": ("long01", "Long and wavy", ["long", "wavy"],
                    {"hairline": 0.012, "temples": 0.016,
                     "wave": 0.008, "length": 0.06, "from": 1.62, "volume": 0.006}),
    "long01_wavy_shoulder": ("long01", "Wavy, to the shoulders", ["medium", "wavy"],
                             {"hairline": 0.012, "temples": 0.016,
                              "wave": 0.007, "length": 0.05, "from": 1.62, "volume": 0.006, "cut": 1.45}),
    "ponytail01_bun": ("ponytail01", "Bun", ["bun", "tied"],
                       {"coil": {"root": 1.665, "behind": -0.05, "middle": (0.0, 1.70, -0.075),
                                 "axis": (0.0, 0.5, -1.0), "radius": 0.025, "turns": 2.2}}),
}


#: Hairline: how far above the hair's front edge its corners still move
#: (metres), and how near the skin a corner is to count as the cap.
HAIRLINE_REACH = 0.045
HAIRLINE_WHOLE = 0.012
HAIRLINE_CAP = 0.008
#: Softer: over this band above the new edge (metres) the strands thin out
#: toward it, to `HAIRLINE_THIN` of them gone at the edge, one by one.
HAIRLINE_SOFT = 0.012
HAIRLINE_THIN = 0.55


#: Waves: how far below their start they reach their full size (metres), and
#: how much the wave's phase turns round the head (so the crests don't line up).
WAVE_FULL = 0.12
WAVE_TWIST = 1.7
#: A cut hairstyle's strands thin out over this much above the cut (metres).
CUT_SOFT = 0.04
#: A bun's tube is squeezed to this share of the tail's thickness.
BUN_SQUEEZE = 0.5
#: How far out along its axis a bun's last turn sits, as a share of its radius.
BUN_DOME = 0.8


def smooth(edge0, edge1, x):
    t = np.clip((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def regions(name, points):
    """How bare each point is meant to be (0 to 1) for region `name`: in
    the head's directions, x to its left (+X), y up, z to its front (+Z)."""
    d = (points - MIDDLE) / RADII
    d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
    x, y, z = d[:, 0], d[:, 1], d[:, 2]
    if name == "temples":
        # One continuous hairline set back from MakeHuman's (at about z
        # 0.85 here): a little in the middle, more at the temples, and
        # smoothly between, so no tuft is left on the forehead.
        line = 0.83 - 0.13 * np.exp(-((np.abs(x) - 0.45) / 0.3) ** 2)
        return smooth(line - 0.03, line + 0.07, z) * smooth(0.0, 0.25, y)
    if name == "top":
        # The top of the head, from the forehead back to the crown; the
        # sides and the back stay.
        reach = y + 0.3 * np.clip(z, 0.0, 1.0) - 0.2 * np.clip(-z, 0.0, 1.0)
        return smooth(0.62, 0.9, reach)
    if name == "fringe":
        # What hangs in front of the face below the brows.
        return smooth(0.55, 0.7, z) * smooth(0.32, 0.18, y)
    raise ValueError(name)


def thin(model, primitive, region, keep):
    """Takes the colour map's alpha down over `region` (to `keep` of it
    where the region is whole) and drops the faces wholly inside it."""
    material = model.json["materials"][primitive.get("material", 0)]
    points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    uvs = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    index = material["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    colour = np.asarray(image_of(model, index).convert("RGBA"), dtype=np.float64)
    size = colour.shape[0]
    under, ys, xs, tri, bary = raster(uvs, triangles, size)
    bare_at = region(points) if callable(region) else regions(region, points)
    bare = np.zeros((size, size))
    bare[ys, xs] = (bare_at[tri] * bary).sum(axis=1)
    # A texel is on several faces where islands overlap: a little blur
    # keeps the edge of the region from showing the faces' own edges.
    bare = np.clip(blur(bare, 1.5 * size / 2048.0), 0.0, 1.0)
    # Each strand a value of its own, the same along it (noise drawn out
    # along the painting's flow, `hair_detail.convolve`), ranked 0 to 1:
    # a strand goes where the region asks more than its value.
    alpha = colour[..., 3] / 255.0
    light = colour[..., :3] @ np.array([0.2126, 0.7152, 0.0722]) / 255.0
    flow = strand_flow(light, alpha, FLOW_SIGMA * size / 2048.0) * 2.0 - 1.0
    flow /= np.maximum(np.linalg.norm(flow, axis=-1, keepdims=True), 1e-6)
    rng = np.random.default_rng(SEED)
    strands = convolve(rng.random((size, size)), flow, max(4, int(round(LENGTH * size / 2048.0))))
    rank = np.empty(strands.size)
    rank[np.argsort(strands, axis=None)] = np.linspace(0.0, 1.0, strands.size)
    rank = rank.reshape(strands.shape)
    gone = bare * (1.0 - keep) * (1.0 + EDGE)
    colour[..., 3] *= np.clip((rank - gone) / EDGE + 1.0, 0.0, 1.0) * (gone > 0) + (gone <= 0)
    picture = Image.fromarray(np.round(np.clip(colour, 0, 255)).astype(np.uint8), "RGBA")
    out = io.BytesIO()
    picture.save(out, format="PNG")
    image = model.json["images"][model.json["textures"][index]["source"]]
    binary = bytearray(model.bin)
    binary.extend(b"\0" * (-len(binary) % 4))
    model.json["bufferViews"].append({"buffer": 0, "byteOffset": len(binary), "byteLength": out.tell()})
    binary.extend(out.getvalue())
    image["bufferView"] = len(model.json["bufferViews"]) - 1
    image["mimeType"] = "image/png"
    model.bin = bytes(binary)
    kept = triangles
    if keep == 0.0:
        kept = triangles[bare_at[triangles].min(axis=1) < 0.999]
    writer = Writer(model)
    primitive["indices"] = writer.dense(kept.reshape(-1, 1), np.uint32, target=34963)
    model.bin = bytes(writer.bin)
    return {"faces": int(len(kept)), "faces_dropped": int(len(triangles) - len(kept)),
            "bare_texels": int((bare > 0.5).sum())}


def lower(model, primitive, share, skin):
    """Brings every corner nearer the head, along the skin's normal under
    it, to `share` of its distance off it."""
    accessor = primitive["attributes"]["POSITION"]
    points = read(model, accessor).astype(np.float64)
    places, normals = skin
    near = np.empty(len(points), dtype=np.int64)
    for start in range(0, len(points), 512):
        chunk = points[start:start + 512]
        near[start:start + 512] = np.argmin(((chunk[:, None, :] - places[None]) ** 2).sum(axis=2), axis=1)
    off = np.clip(((points - places[near]) * normals[near]).sum(axis=1), 0.0, None)
    out = points - normals[near] * (off * (1.0 - share))[:, None]
    writer = Writer(model)
    primitive["attributes"]["POSITION"] = writer.dense(out, np.float32, bounds=True)
    model.bin = bytes(writer.bin)
    return {"lowered_mm": round(float((off * (1.0 - share)).max() * 1000.0), 1)}


def hairline(model, primitive, middle, temples, skin):
    """Brings the hair's front edge down the forehead, `middle` metres at
    the middle and `temples` at the temples (smoothly between), along the
    skin, fading out `HAIRLINE_REACH` above the edge, so the hair over the
    forehead stretches and nothing behind moves; each corner keeps its
    distance off the skin. Returns the report and the new edge (`edge_at`)."""
    accessor = primitive["attributes"]["POSITION"]
    points = read(model, accessor).astype(np.float64)
    places, normals = skin

    def under(at):
        near = np.empty(len(at), dtype=np.int64)
        for start in range(0, len(at), 512):
            chunk = at[start:start + 512]
            near[start:start + 512] = np.argmin(((chunk[:, None, :] - places[None]) ** 2).sum(axis=2), axis=1)
        return near

    near = under(points)
    off = ((points - places[near]) * normals[near]).sum(axis=1)
    d = (points - MIDDLE) / RADII
    d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
    # The cap over the forehead: near the skin, in front, between the temples.
    cap = (d[:, 2] > 0.5) & (off < HAIRLINE_CAP) & (np.abs(d[:, 0]) < 0.62) & (d[:, 1] > -0.15)
    # Only the forehead's edge moves, not the hair down the sides of the face.
    forehead = smooth(0.05, 0.2, d[:, 1])
    # Its edge, the lowest cap corner across the forehead, interpolated.
    columns = np.linspace(-0.6, 0.6, 13)
    edge = np.array([points[cap & (np.abs(d[:, 0] - c) < 0.06), 1].min() for c in columns])
    edge_y = np.interp(d[:, 0], columns, edge)
    above = points[:, 1] - edge_y
    weight = cap * forehead * smooth(HAIRLINE_REACH, HAIRLINE_WHOLE, above) * (above > -0.003)
    drop = middle + (temples - middle) * smooth(0.15, 0.45, np.abs(d[:, 0]))
    moved = points.copy()
    steps = 4
    for _ in range(steps):
        n = normals[under(moved)]
        down = np.array([0.0, -1.0, 0.0]) - n[:, 1:2] * n
        down /= np.maximum(np.linalg.norm(down, axis=1, keepdims=True), 1e-9)
        moved = moved + down * (drop * weight / steps)[:, None]
        k = under(moved)
        moved = moved - normals[k] * (((moved - places[k]) * normals[k]).sum(axis=1) - off)[:, None] \
            * (weight > 0)[:, None]
    writer = Writer(model)
    primitive["attributes"]["POSITION"] = writer.dense(moved, np.float32, bounds=True)
    model.bin = bytes(writer.bin)
    new_edge = np.array([moved[cap & (np.abs(d[:, 0] - c) < 0.06), 1].min() for c in columns])
    report = {"hairline_mm": round(float((edge - new_edge).mean() * 1000.0), 1),
              "corners_moved": int((weight > 0).sum())}
    return report, (columns, new_edge)


def waved(model, primitive, change):
    """Waves down the hanging hair: from `from` (metres up, about the temples)
    downward each corner goes out from the head's upright axis and to the
    side by a wave of `length` metres, its size growing to `wave` metres by
    `WAVE_FULL` below the start (and `volume` more out, as wavy hair stands
    off the head). With `cut`, the hair ends there: faces wholly below go,
    and the strands thin out over `CUT_SOFT` above it."""
    accessor = primitive["attributes"]["POSITION"]
    points = read(model, accessor).astype(np.float64)
    start, length, size = change["from"], change["length"], change["wave"]
    grow = smooth(start, start - WAVE_FULL, points[:, 1])
    side = points[:, [0, 2]] - MIDDLE[[0, 2]]
    radius = np.maximum(np.linalg.norm(side, axis=1), 1e-6)
    out = np.zeros_like(points)
    out[:, [0, 2]] = side / radius[:, None]
    across = np.zeros_like(points)
    across[:, 0], across[:, 2] = -out[:, 2], out[:, 0]
    angle = np.arctan2(side[:, 0], side[:, 1])
    phase = 2.0 * np.pi * (start - points[:, 1]) / length + WAVE_TWIST * angle
    lift = grow * (change.get("volume", 0.0) + size * (0.5 + 0.5 * np.sin(phase)))
    sway = grow * size * 0.6 * np.cos(phase)
    moved = points + out * lift[:, None] + across * sway[:, None]
    writer = Writer(model)
    primitive["attributes"]["POSITION"] = writer.dense(moved, np.float32, bounds=True)
    model.bin = bytes(writer.bin)
    report = {"waved_mm": round(float(np.abs(lift).max() * 1000.0), 1)}
    if "cut" in change:
        cut = change["cut"]
        report.update(thin(model, primitive, lambda p: smooth(cut + CUT_SOFT, cut, p[:, 1]), 0.0))
    return report


def coiled(model, primitive, change):
    """Winds a ponytail's tail into a bun: the tail (below `root` metres up and
    behind `behind`) is a tube hanging down from the tie; each of its corners
    goes, in turn down the tail, round a flat spiral `turns` times about the
    bun's middle (`middle`, out along `axis`), from `radius` in to a third of
    it, keeping its place round the tube (squeezed to `BUN_SQUEEZE`)."""
    accessor = primitive["attributes"]["POSITION"]
    points = read(model, accessor).astype(np.float64)
    root, behind = change["root"], change["behind"]
    tail = (points[:, 1] < root) & (points[:, 2] < behind)
    lowest = points[tail, 1].min()
    s = np.clip((root - points[:, 1]) / (root - lowest), 0.0, 1.0)
    # The tube's own middle down the tail, to tell each corner's place round it.
    rows = np.linspace(lowest, root, 24)
    centre = np.array([[np.median(points[tail & (np.abs(points[:, 1] - y) < 0.012), k]) for k in (0, 2)]
                       for y in rows])
    cx = np.interp(points[:, 1], rows, centre[:, 0])
    cz = np.interp(points[:, 1], rows, centre[:, 1])
    axis = np.array(change["axis"], dtype=np.float64)
    axis /= np.linalg.norm(axis)
    across = np.cross([0.0, 1.0, 0.0], axis)
    across /= np.linalg.norm(across)
    up = np.cross(axis, across)
    middle = np.array(change["middle"], dtype=np.float64)
    angle = -np.pi / 2 + 2.0 * np.pi * change["turns"] * s
    radius = change["radius"] * (1.0 - (2.0 / 3.0) * s)
    # Wound from the bun's base by the head up over its dome: each turn
    # smaller and further out along the axis, so it is round from the side too.
    rise = change["radius"] * BUN_DOME * np.sqrt(s)
    path = middle + radius[:, None] * (np.cos(angle)[:, None] * across + np.sin(angle)[:, None] * up) \
        + axis * rise[:, None]
    # Round the tube: its sideways place along the spiral's outward line
    # (squeezed, so the turns lie close), its depth along the bun's axis.
    outward = np.cos(angle)[:, None] * across + np.sin(angle)[:, None] * up
    ring = BUN_SQUEEZE * (points[:, 0] - cx)[:, None] * outward + (points[:, 2] - cz)[:, None] * -axis
    coil = path + ring
    # Near the tie the tail eases into the bun rather than jumping to it.
    ease = smooth(0.0, 0.06, s)[:, None]
    moved = np.where(tail[:, None], points + ease * (coil - points), points)
    writer = Writer(model)
    primitive["attributes"]["POSITION"] = writer.dense(moved, np.float32, bounds=True)
    model.bin = bytes(writer.bin)
    return {"coiled_corners": int(tail.sum())}


def head_skin():
    """The body's skin above the neck: its corners and their normals."""
    body = Glb(os.path.join(HERE, PARTS_FILE))
    mesh = next(m for m in body.json["meshes"] if m.get("name") == "Body")
    attributes = mesh["primitives"][0]["attributes"]
    places = read(body, attributes["POSITION"]).astype(np.float64)
    normals = read(body, attributes["NORMAL"]).astype(np.float64)
    head = places[:, 1] > 1.5
    return places[head], normals[head]


def make(folder, key, source, label, words, change):
    """Writes variant `key` of the hairstyle in `folder/source` beside it;
    returns its report entry."""
    src = os.path.join(folder, source)
    manifest_path = next(os.path.join(src, f) for f in os.listdir(src) if f.endswith(".item.json"))
    with open(manifest_path, encoding="utf-8") as f:
        item = json.load(f)
    old_name = item["groom"]["mesh"]["file"][:-len(".glb")]
    name = "Hair" + "".join(part.capitalize() for part in key.split("_"))
    target = os.path.join(folder, key)
    if os.path.isdir(target):
        shutil.rmtree(target)
    os.makedirs(target)
    model = Glb(os.path.join(src, old_name + ".glb"))
    if model.json["materials"][0].get("extras", {}).get("axcenity_hair_detail"):
        raise SystemExit(f"{source} has its maps already: make variants from hair.py's own output")
    primitive = model.json["meshes"][0]["primitives"][0]
    # The changes, in this order, as many as the variant names.
    report = {}
    if "hairline" in change:
        found, (columns, edge) = hairline(model, primitive, change["hairline"], change["temples"], head_skin())

        def soft(points):
            d = (points - MIDDLE) / RADII
            d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
            above = points[:, 1] - np.interp(d[:, 0], columns, edge)
            front = smooth(0.4, 0.55, d[:, 2]) * smooth(0.55, 0.4, np.abs(d[:, 0])) * smooth(0.1, 0.25, d[:, 1])
            return HAIRLINE_THIN * smooth(HAIRLINE_SOFT, 0.0, above) * front

        report.update(found, softened=thin(model, primitive, soft, 0.0)["bare_texels"])
    if "wave" in change:
        report.update(waved(model, primitive, change))
    if "coil" in change:
        report.update(coiled(model, primitive, change["coil"]))
    if "thin" in change:
        report.update(thin(model, primitive, change["thin"], change["keep"]))
    if "lower" in change:
        report.update(lower(model, primitive, change["lower"], head_skin()))
    for node in model.json["nodes"]:
        if node.get("name") == old_name:
            node["name"] = name
    for mesh in model.json["meshes"]:
        if mesh.get("name") == old_name:
            mesh["name"] = name
    model.json["materials"][0].setdefault("extras", {})[MARK] = {"from": source, **change}
    model.write(os.path.join(target, name + ".glb"))
    author = AUTHOR.format(source=source)
    item = dict(item, id="axcenity/hair-" + key.replace("_", "-"), label=label)
    item["groom"] = {"mesh": {"file": name + ".glb",
                              "object": item["groom"]["mesh"]["object"].rsplit("/", 1)[0] + "/" + name}}
    # A variant's own words replace its source's length (and straight, for a wavy one).
    replaced = ("short", "medium", "long", "makehuman") + (("straight",) if "wavy" in words else ())
    kept = [t for t in item.get("tags", []) if t not in replaced]
    item["tags"] = sorted(set(kept) | set(words))
    item.pop("thumbnail", None)
    item["source"] = {"author": author, "licence": "CC0-1.0", "url": "http://www.makehumancommunity.org"}
    with open(os.path.join(target, name + ".item.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(item, f, indent=2)
        f.write("\n")
    return {"id": item["id"], "label": label, "name": key, "licence": "CC0", "author": author,
            "url": "http://www.makehumancommunity.org", "pack": "makehuman_system_assets", "slot": "hair",
            "made_from": source, **report}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", help="a library's hair folder, as hair.py wrote it")
    parser.add_argument("--only", action="append", help="only variants whose key has this text")
    args = parser.parse_args()
    report_path = os.path.join(args.folder, "hair.report.json")
    with open(report_path, encoding="utf-8") as f:
        report = json.load(f)
    for key, (source, label, words, change) in VARIANTS.items():
        if args.only and not any(o in key for o in args.only):
            continue
        if not os.path.isdir(os.path.join(args.folder, source)):
            print(f"hair_variants: {key}: no {source} in {args.folder}")
            continue
        entry = make(args.folder, key, source, label, words, change)
        report["taken"] = [t for t in report["taken"] if t["id"] != entry["id"]] + [entry]
        print(f"hair_variants: {key}:", json.dumps({k: v for k, v in entry.items() if k not in ("author", "url")}))
    with open(report_path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(report, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
