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
}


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
    bare_at = regions(region, points)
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
    report = thin(model, primitive, change["thin"], change["keep"]) if "thin" in change \
        else lower(model, primitive, change["lower"], head_skin())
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
    kept = [t for t in item.get("tags", []) if t not in ("short", "medium", "long", "makehuman")]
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
