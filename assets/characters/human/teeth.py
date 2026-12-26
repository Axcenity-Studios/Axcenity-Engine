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
- **The tongue rougher and redder** (`TONGUE_ROUGHNESS`, `TONGUE_SHADE`).

It writes `HumanParts.glb` in place and marks it (`extras.axcenity_teeth`
on the armature). Setting a material twice gives the same material, so it
runs again on its own output:

    python teeth.py            (no Blender needed)
    python teeth.py --check    (fails while the base has another version)
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import armature, read  # noqa: E402

PARTS = "HumanParts.glb"
MARK = "axcenity_teeth"
#: Version 6 (2026-12-26): MakeHuman's own teeth, materials only.
VERSION = 6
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


def material_of(model, mesh_name):
    mesh = next(m for m in model.json["meshes"] if m.get("name") == mesh_name)
    material = model.json["materials"][mesh["primitives"][0]["material"]]
    return material.setdefault("pbrMetallicRoughness", {})


def jaw_share(model, name):
    """How much of each corner of the mesh named `name` the jaw carries
    (`face_shapes.py` and `lip_fit.py` use it)."""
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
    if done and done < VERSION:
        # Versions 1 to 5 moved the teeth's corners and repainted their map.
        raise SystemExit(f"{PARTS} has teeth version {done}: build it again, then run this")
    material_of(model, "Teeth")["baseColorFactor"] = [*ENAMEL_TINT, 1.0]
    tongue = material_of(model, "Tongue")
    tongue["roughnessFactor"] = TONGUE_ROUGHNESS
    tongue["baseColorFactor"] = [*TONGUE_SHADE, 1.0]
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(path)
    print(f"Teeth: MakeHuman's own, enamel tinted {ENAMEL_TINT}; tongue roughness {TONGUE_ROUGHNESS}, shade {TONGUE_SHADE}")


if __name__ == "__main__":
    main()
