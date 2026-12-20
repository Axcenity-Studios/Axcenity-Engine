"""The feminine frame's underwear, made from two MakeHuman community
garments: punkduck's sports bra and sports briefs (the Underwear 02 asset
pack, CC BY 3.0 by their files). Paul, 2026-12-19: the underwear cut from
the body (`underwear.py`) had no fabric to it, and the packs' clothes looked
better; of the bras and briefs converted and drawn beside it, these two
were the clean ones (the lace sets are see-through, the bow set came out
of MPFB's fit in spikes). The boxer briefs stay cut from the body: no
pack has men's underwear.

    blender -b --python assets/characters/human/community_underwear.py -- \
        --assets <Underwear 02, unpacked> --system <MakeHuman system assets, unpacked>

Each garment is fitted by MPFB and brought onto the body's skeleton with
the body's shapes as `wardrobe.py` does, then made the body's own
underwear as `underwear.py`'s are:
- in the base's underwear slots, so it is always worn and hidden under a
  top or a bottom (`Slot::hidden_by`), and with no place on the skin
  (`build.SKIN_UV`): nothing is ever worn under it;
- a `Shrink_Under` shape presses each corner down its skin's normal to
  `underwear.PRESSED` off it (ADR-0046), for a jacket worn over it;
- its cover map leaves out the skin its cloth is over, on the feminine
  frame and halfway to it (the frame's choice switches at half), the skin
  its file hides (one ring of faces more was tried: it left holes round
  the hems, where the skin went and no cloth was over it);
- its maker's name printed round the bands and the logo on the back are
  painted out of the colour map (`PRINT`), so no character wears them;
- its material is called `Underwear`, the base's recolourable cloth.

Writes `items/<folder>/<Name>.glb`, `.cover.png` and `.item.json`, and
`items/CREDITS.md`. Run `refine_covers.py` after it.
"""

import argparse
import json
import os
import shutil
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import bpy  # noqa: E402
import numpy as np  # noqa: E402
from mathutils import Vector  # noqa: E402
from mathutils.bvhtree import BVHTree  # noqa: E402

import build as body_build  # noqa: E402
import manifests  # noqa: E402
import mh  # noqa: E402
import cut  # noqa: E402
import underwear  # noqa: E402
import wardrobe  # noqa: E402

ITEMS_DIR = os.path.join(HERE, "items")
FRAME = "Frame_Feminine"
#: (pack folder, object, items folder, item ID, label, slot).
CHOSEN = (
    ("punkduck_sport_bra", "SportsBra", "sports-bra", manifests.SPORTS_BRA, "Sports bra", "underwear_top"),
    ("punkduck_sport_briefs", "SportsBriefs", "sports-briefs", manifests.SPORTS_BRIEFS, "Sports briefs",
     "underwear_bottom"),
)
#: Print painted out of each colour map: (pack folder, image, boxes). A
#: box is (left, top, right, bottom) in pixels of the 1024 map and the
#: direction its lines run: `rows` (where a pixel of a row strays from the
#: row's middle colour it is painted that colour: the lettering on a band
#: that runs across, and the logo on the plain cloth of the back) or
#: `columns` (the same down a band that runs up).
PRINT = {
    "punkduck_sport_briefs": ("sport_briefs01.png", (
        ((0, 40, 1024, 100), "rows"),
        ((0, 156, 1024, 214), "rows"),
    )),
    "punkduck_sport_bra": ("sport_bra01.png", (
        ((770, 100, 816, 672), "columns"),
        ((380, 134, 560, 212), "rows"),
    )),
}
#: How far (0 to 255, the mean of red, green and blue) a pixel of a band
#: may be from its line's middle colour and still be cloth, and how many
#: pixels round what is farther are painted too (the letters' soft edges).
PRINT_STRAY = 12
PRINT_GROW = 2
#: The frame's weights the cover is measured at (how far off the skin it
#: counts cloth as over it is `build.cloth_over`'s).
FRAME_AT = (0.5, 1.0)


def paint_out(path, boxes, out):
    """The colour map at `path` with its print painted out, written to `out`."""
    from PIL import Image, ImageFilter
    image = Image.open(path).convert("RGBA")
    pixels = np.array(image)
    for (left, top, right, bottom), how in boxes:
        box = pixels[top:bottom, left:right]
        lines = box if how == "rows" else box.transpose(1, 0, 2)
        light = lines[..., :3].astype(np.float32).mean(axis=-1)
        cloth = lines[..., 3] > 127
        stray = np.zeros(light.shape, dtype=bool)
        middle = np.zeros(lines.shape[:2] + (3,), dtype=np.float32)
        for k in range(len(lines)):
            if cloth[k].sum() < 8:
                continue
            centre = np.median(light[k][cloth[k]])
            stray[k] = cloth[k] & (np.abs(light[k] - centre) > PRINT_STRAY)
            middle[k] = np.median(lines[k][cloth[k] & ~stray[k], :3], axis=0)
        grown = Image.fromarray((stray * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(2 * PRINT_GROW + 1))
        paint = (np.array(grown) > 127) & cloth
        lines[..., :3][paint] = middle[paint].round().astype(np.uint8)
    Image.fromarray(pixels).save(out)


def licence_id(clothes, licence):
    """The SPDX code of the garment's licence: its file's own version where
    its header names one (punkduck's say CC BY 3.0), else the converter's."""
    text = " ".join(clothes.header).lower()
    if licence == "CC-BY" and "3.0" in text:
        return "CC-BY-3.0"
    return wardrobe.LICENCE_ID[licence]


def pressed(points, body_points, body_faces):
    """`Shrink_Under`: each corner down its skin's normal to `PRESSED` off it."""
    tree = BVHTree.FromPolygons([Vector(p) for p in body_points], [tuple(int(c) for c in f) for f in body_faces])
    out = np.zeros_like(points)
    for v, p in enumerate(points):
        near, normal, _, _ = tree.find_nearest(Vector(p))
        if near is None:
            continue
        n = np.array(normal)
        height = (p - np.array(near)) @ n
        out[v] = -n * max(height - underwear.PRESSED, 0.0)
    return out


def material(name, folder, mhmat, scratch):
    """The garment's material, from a copy of its pack folder's material
    and maps with the print painted out of its colour map."""
    copy = os.path.join(scratch, os.path.basename(folder))
    shutil.copytree(folder, copy)
    image, boxes = PRINT[os.path.basename(folder)]
    paint_out(os.path.join(folder, image), boxes, os.path.join(copy, image))
    return body_build.material_of(name, os.path.join(copy, os.path.basename(mhmat)), alpha="cut")


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    parser = argparse.ArgumentParser()
    parser.add_argument("--assets", required=True)
    parser.add_argument("--system", required=True)
    args = parser.parse_args(argv)

    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    build = body_build.Build(args.system)
    joints = build.joints()
    body_points = build.body_points()
    body_shapes = build.body_shapes()
    carried = set(body_shapes)
    body_groups, _ = body_build.humanoid_weights(build.body.weights, build.names, build.parent_of)
    body_hidden_of = np.full(len(build.rest), -1, dtype=np.int64)
    body_hidden_of[build.skin] = np.arange(len(build.skin))
    metadata = wardrobe.pack_metadata(args.assets)

    work = []
    for pack_name, name, folder, item_id, label, slot in CHOSEN:
        source = os.path.join(args.assets, "clothes", pack_name)
        path = os.path.join(source, pack_name + ".mhclo")
        clothes = mh.Clothes(path)
        entry = metadata.get(clothes.name) or metadata.get(pack_name)
        ok, reason = wardrobe.vet(clothes, entry)
        if not ok:
            raise SystemExit(f"{pack_name}: {reason}")
        obj = mh.add_asset(build.base, path, "Clothes")
        piece, points, shapes = build.hung(obj, clothes)
        groups, loose = body_build.humanoid_weights(piece.weights, build.names, build.parent_of)
        if loose.any():
            raise SystemExit(f"{pack_name}: {int(loose.sum())} corners with no weights")
        deleted = body_hidden_of[[d for d in clothes.delete if d < len(body_hidden_of)]]
        hidden = np.zeros(len(build.skin), dtype=bool)
        hidden[deleted[deleted >= 0]] = True
        mhmat = os.path.join(clothes.folder, clothes.fields.get("material", ""))
        ok = (licence_id(clothes, ok[0]),) + ok[1:]
        # Its own tags, and who it is made for (`cut.py`), as `wardrobe.py` writes them.
        tags = cut.tags_with_cut(item_id, {t.lower() for t in clothes.tags if "makehuman" not in t.lower()}
                                 | {"makehuman"})
        work.append((pack_name, name, folder, item_id, label, slot, source, entry, ok, piece, points, shapes,
                     groups, hidden, mhmat, tags))
    mh.remove(build.base)
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)

    taken = []
    with tempfile.TemporaryDirectory() as scratch:
        for (pack_name, name, folder, item_id, label, slot, source, entry, (licence, author, url), piece, points,
             shapes, groups, hidden, mhmat, tags) in work:
            out = os.path.join(ITEMS_DIR, folder)
            if os.path.isdir(out):
                shutil.rmtree(out)
            os.makedirs(out)
            # The skin its cloth is over, on every frame that wears it.
            for weight in FRAME_AT:
                on = body_points + weight * body_shapes[FRAME]
                cloth = points + weight * shapes.get(FRAME, 0.0)
                over, _ = body_build.cloth_over(on, build.body.faces, cloth, piece.faces)
                hidden_here = over if weight == FRAME_AT[0] else hidden_here & over
            hidden = hidden | hidden_here
            follows = sorted(set(shapes) & carried)
            shapes = dict(shapes)
            shapes[underwear.SHRINK_UNDER] = pressed(points, body_points, build.body.faces)
            armature = body_build.build_armature(joints)
            cloth = material("Underwear", source, mhmat, scratch)
            obj = body_build.make_object(name, piece, points, shapes, groups, cloth, armature)
            body_build.export(os.path.join(out, name + ".glb"), armature, [obj])
            for o in list(bpy.data.objects):
                bpy.data.objects.remove(o)
            for a in list(bpy.data.armatures):
                bpy.data.armatures.remove(a)
            bpy.data.materials.remove(cloth)  # the next item's is named the same
            under, whole = body_build.cloth_cover(build.body, body_points, body_groups, points, piece.faces,
                                                  hidden, bottom=slot == "underwear_bottom")
            lit = body_build.write_cover(os.path.join(out, name + ".cover.png"), build.body, hidden, under, whole)
            item = {
                "format_version": 1, "id": item_id, "label": label, "kind": "garment",
                "slot": slot, "layer": 0, "tier": "built_in", "bases": [manifests.BASE_ID],
                "model": {"file": name + ".glb", "object": f"{manifests.ARMATURE}/{name}"},
                "cover_map": name + ".cover.png",
                "materials": [{"name": "Underwear", "shading": "cloth", "label": "Cloth", "role": "primary"}],
                "fit": {"method": "shapes", "follows": follows},
                "tags": tags,
            }
            # No thumbnail: the pack's shows the maker's name on the band.
            item.update({
                "about": "A MakeHuman community garment, fitted with the body's shapes, so it follows every "
                         "body slider.",
                "source": {"author": author, "licence": licence, "url": url},
                "quality": "draft",
            })
            with open(os.path.join(out, name + ".item.json"), "w", newline="\n") as f:
                json.dump(item, f, indent=2)
                f.write("\n")
            taken.append({"id": item_id, "label": label, "author": author, "licence": licence, "url": url,
                          "pack": entry.get("pack", ""), "corners": int(len(points)), "faces": len(piece.faces),
                          "hidden_faces": lit})
            print(f"{item_id}: {len(points)} corners, {len(piece.faces)} faces, {len(follows)} shapes, "
                  f"{lit} skin faces hidden")
    credits(os.path.join(ITEMS_DIR, "CREDITS.md"), taken)


def credits(path, taken):
    lines = [
        "# Underwear credits", "",
        "The boxer briefs and the bandeau, briefs and bralette here are cut from MakeHuman's base mesh",
        "(CC0 1.0) by `assets/characters/human/underwear.py`. The sports bra and sports briefs are MakeHuman",
        "community garments, converted by `assets/characters/human/community_underwear.py` with the MPFB",
        "add-on: re-posed, re-skinned to the Axcenity Humanoid skeleton and given the body's shapes, and the",
        "maker's name and logo printed on them painted out of their colour maps. CC BY asks for this",
        "credit: keep this file with the items wherever they go.", "",
        "| Item | Author | Licence | Pack | Source |", "|---|---|---|---|---|",
    ]
    for t in sorted(taken, key=lambda t: t["id"]):
        licence = t["licence"].replace("-", " ")
        lines.append(f"| {t['label']} (`{t['id']}`) | {t['author']} | {licence} | {t['pack']} | {t['url']} |")
    lines += ["", "CC BY 3.0: https://creativecommons.org/licenses/by/3.0/ . "
              "CC BY 4.0: https://creativecommons.org/licenses/by/4.0/", ""]
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines))


if __name__ == "__main__":
    main()
