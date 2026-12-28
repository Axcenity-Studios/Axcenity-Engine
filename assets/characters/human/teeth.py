"""Gives the human base's mouth its materials, on MakeHuman's own teeth.

The teeth are MakeHuman's `teeth_base` exactly as it ships them: its mesh,
its smooth normals and its painted map. From 2026-12-24 to 2026-12-26
this step reshaped them (longer crowns, the front brought forward, the
rows widened, each tooth narrowed, turned and laid on one arch, the edges
levelled, the crowns rounded, the mesh divided) and repainted their map
(the gaps and the back teeth darkened, the edges cooler, the enamel
warmer). After four rounds the teeth still read wrong beside Paul's
photographs (fused front teeth, a twisted canine, stepped side teeth, a
hole where Pain's lower side teeth should be), and MakeHuman's own teeth,
shown beside them at the same size, were better: separate teeth on a
natural arch, a full lower row meeting the upper in Pain, side teeth in
Screaming (Paul, 2026-12-26: "The original teeth likely are fine").

What is left changes only materials, in plain Python:

- **The enamel a little warmer** (`ENAMEL_TINT`, the teeth's base colour
  factor): MakeHuman's map paints the enamel a cool blue-grey; measured
  in the smiles' Blender previews it came out (200, 194, 194) in sRGB
  where Paul's photographs show (202, 185, 172). The tint takes out some
  of the blue and green toward a soft off-white, not the photographs'
  whole warmth (much of that is their light). As bright as the
  photographs' teeth already: they read grey beside the skin because the
  skin is lit brighter than the inside of the mouth, which a factor (at
  most 1) can't change.
- **The enamel's painted shading lighter** (`ENAMEL_LIFT`, once, on the
  map): MakeHuman paints dark grey round each tooth and over the side
  teeth. In the open smiles (Excited, Laughing) the rows read grey with
  dark outlines and the side teeth as dark points; the brightest teeth
  measured (179 to 191) in sRGB where Paul's photographs show (206 to
  220). Each enamel texel keeps `ENAMEL_LIFT` of its distance from white,
  so the dark lines between the teeth stay, lighter; the gums (red) are
  left as they are.
- **The tongue rougher and redder** (`TONGUE_ROUGHNESS`, `TONGUE_SHADE`).

It writes `HumanParts.glb` in place and marks it (`extras.axcenity_teeth`
on the armature). Setting a material twice gives the same material, and
the map is lifted only on a base that hasn't had it, so it runs again on
its own output:

    python teeth.py            (no Blender needed)
    python teeth.py --check    (fails while the base has another version)
"""

import argparse
import io
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import Writer, armature, read  # noqa: E402

PARTS = "HumanParts.glb"
MARK = "axcenity_teeth"
#: Version 6 (2026-12-26): MakeHuman's own teeth, materials only.
#: Version 7 (2026-12-28): their map's shading lighter (`ENAMEL_LIFT`).
VERSION = 7
#: The teeth's base colour factor, in linear light: (1, 0.96, 0.91) in
#: sRGB, on the map's (200, 194, 194) about (200, 186, 176).
ENAMEL_TINT = (1.0, 0.914, 0.813)
#: The tongue's roughness: at 0.4 it showed a flat grey sheen under the
#: upper teeth of every open mouth, where Paul's photos are dark (the
#: coordinator, 2026-12-25).
TONGUE_ROUGHNESS = 0.7
#: The tongue's colour, a factor on its map: at 0.6 grey it read lavender
#: in the mouth's light; a real tongue in the mouth's shadow reads dark red.
TONGUE_SHADE = (0.8, 0.5, 0.5)
#: The share of each enamel texel's distance from white it keeps.
ENAMEL_LIFT = 0.75
#: Gum texels are redder than this (red less green, 0 to 1); the enamel
#: fades in below it over `GUM_FADE`.
GUM_FROM, GUM_FADE = 0.08, 0.12


def material_of(model, mesh_name):
    mesh = next(m for m in model.json["meshes"] if m.get("name") == mesh_name)
    material = model.json["materials"][mesh["primitives"][0]["material"]]
    return material.setdefault("pbrMetallicRoughness", {})


def lifted(rgb):
    """The teeth's map (0 to 255) with its enamel lighter."""
    a = rgb / 255.0
    enamel = np.clip(1.0 - ((a[..., 0] - a[..., 1]) - GUM_FROM) / GUM_FADE, 0.0, 1.0)
    # Not the black round the map's islands, which mips bleed in.
    enamel *= a.mean(axis=-1) > 0.08
    light = 1.0 - (1.0 - a) * ENAMEL_LIFT
    return 255.0 * (a + (light - a) * enamel[..., None])


def lift_map(model):
    teeth = material_of(model, "Teeth")
    texture = model.json["textures"][teeth["baseColorTexture"]["index"]]
    image = model.json["images"][texture["source"]]
    rgb = np.asarray(Image.open(io.BytesIO(model.view(image["bufferView"]))).convert("RGB"), dtype=np.float64)
    writer = Writer(model)
    out = io.BytesIO()
    Image.fromarray(np.clip(lifted(rgb) + 0.5, 0, 255).astype(np.uint8)).save(out, "JPEG", quality=92)
    image["bufferView"] = writer._view(out.getvalue())
    image["mimeType"] = "image/jpeg"
    writer.done()


def jaw_share(model, name):
    """How much of each corner of the mesh named `name` the jaw carries
    (`face_shapes.py` uses it)."""
    for index in model.mesh_nodes():
        node = model.json["nodes"][index]
        if node["name"] == name:
            primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
            joints = read(model, primitive["attributes"]["JOINTS_0"])
            weights = read(model, primitive["attributes"]["WEIGHTS_0"]).astype(np.float64)
            skin = model.json["skins"][node["skin"]]
            names = [model.json["nodes"][j]["name"] for j in skin["joints"]]
            return (weights * (joints == names.index("Jaw"))).sum(axis=1)
    raise SystemExit(f"{PARTS} has no {name}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail while the base has another version")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    model = Glb(path)
    done = (armature(model).get("extras") or {}).get(MARK, 0)
    if args.check:
        if done != VERSION:
            print(f"{PARTS} has teeth version {done}, not {VERSION}")
        raise SystemExit(0 if done == VERSION else 1)
    if done and done < 6:
        # Versions 1 to 5 moved the teeth's corners and repainted their map.
        raise SystemExit(f"{PARTS} has teeth version {done}: build it again, then run this")
    if done < 7:
        lift_map(model)
    material_of(model, "Teeth")["baseColorFactor"] = [*ENAMEL_TINT, 1.0]
    tongue = material_of(model, "Tongue")
    tongue["roughnessFactor"] = TONGUE_ROUGHNESS
    tongue["baseColorFactor"] = [*TONGUE_SHADE, 1.0]
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(path)
    print(f"Teeth: MakeHuman's own, enamel tinted {ENAMEL_TINT}, its shading lifted to {ENAMEL_LIFT}; tongue roughness {TONGUE_ROUGHNESS}, shade {TONGUE_SHADE}")


if __name__ == "__main__":
    main()
