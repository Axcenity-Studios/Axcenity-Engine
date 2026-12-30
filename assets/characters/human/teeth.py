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

- **The enamel ivory** (`ENAMEL_TINT`, the teeth's base colour factor):
  MakeHuman's map paints the enamel a cool blue-grey, (200, 194, 194) in
  sRGB at its lightest. The tint takes out some of the blue and green,
  to about the warmth of the eye whites by the iris (`eyes.WHITE_NEAR`).
- **The enamel lighter** (`ENAMEL_GAIN`, `ENAMEL_SHADING_KEPT`, once, on
  the map): beside the skin the teeth read grey in the smiles, in the
  engine's pictures (2026-12-29) and in the Blender previews, where the
  brightest teeth measured 184 to 190 in sRGB against the photographs'
  206 to 220 (and 0.80 to 0.87 of the cheek's light against 1.24 to
  1.31). A factor is at most 1, so the map is lightened: each enamel
  texel times `ENAMEL_GAIN` in linear light, then keeping
  `ENAMEL_SHADING_KEPT` of its distance from white, so the painted lines
  between the teeth stay, lighter. The gums (red) are left as they are.
  In the previews the brightest teeth now read 201 to 231 (0.94 to 1.05
  of the cheek), and under the studio's light 0.97 of the cheek (0.79)
  without going yellow.
- **The tongue rougher and redder** (`TONGUE_ROUGHNESS`, `TONGUE_SHADE`).
- **The mouth's shade** (`MOUTH_SHADE`, version 9): the teeth (and their
  gums) and the tongue are marked `axcenity_mouth_shade`, so the engine
  darkens them the deeper they lie behind the front teeth, as the lips
  and cheeks keep the light out (`docs/rendering/skin.md`): the front
  teeth as bright as they are, the side teeth by the mouth's corners
  darker (in the smiles they read as a full ring of lower teeth, like
  dentures, beside Paul's photographs: the coordinator, 2026-12-29). The
  teeth's mesh and map are not touched for it. Version 10 darkens them
  sooner and deeper (0.06 from 4 to 14 mm); version 11 lets them darken
  gradually along the arch (0.35 at most, from 6 to 30 mm), so the back
  teeth stay tooth-coloured and neighbours never differ much.

It writes `HumanParts.glb` in place and marks it (`extras.axcenity_teeth`
on the armature). Setting a material twice gives the same material, and
the map is lightened only on a base that hasn't had it, so it runs again
on its own output:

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
#: Version 7 (2026-12-28, withdrawn): their map's shading lighter.
#: Version 8 (2026-12-29): ivory, and their map lighter.
#: Version 9 (2026-12-29): the mouth's shade on the teeth and tongue.
#: Version 10 (2026-12-30): the teeth's shade deeper sooner.
#: Version 11 (2026-12-30): its darkest share lighter, 0.12.
VERSION = 11
#: The teeth's base colour factor, in linear light: (1, 0.94, 0.90) in
#: sRGB (version 6: (1, 0.96, 0.91)).
ENAMEL_TINT = (1.0, 0.879, 0.794)
#: Each enamel texel's linear light times this, at most 1.
ENAMEL_GAIN = 1.5
#: The share of each lightened enamel texel's distance from white it keeps.
ENAMEL_SHADING_KEPT = 0.8
#: Gum texels are redder than this (red less green, 0 to 1); the enamel
#: fades in below it over `GUM_FADE`.
GUM_FROM, GUM_FADE = 0.08, 0.12
#: The tongue's roughness: at 0.4 it showed a flat grey sheen under the
#: upper teeth of every open mouth, where Paul's photos are dark (the
#: coordinator, 2026-12-25).
TONGUE_ROUGHNESS = 0.7
#: The tongue's colour, a factor on its map: at 0.6 grey it read lavender
#: in the mouth's light; a real tongue in the mouth's shadow reads dark red.
TONGUE_SHADE = (0.8, 0.5, 0.5)
#: The mouth's shade, in metres behind the front teeth's front: as bright
#: as they are to `from` (the four front teeth's faces lie within 8 mm,
#: the canines' 7 to 15 mm, the side teeth's by the corners 10 to 30 mm),
#: then darker, to `darkest` of the light from `to` on. (0.15 from 10 to
#: 32 mm left the side teeth by the corners grey walls in the engine.)
#: Version 10: 0.06 from 4 to 14 mm (0.1 from 8 to 25): with the lips
#: brought back toward the teeth (`lips_back.py`) the lower teeth showed
#: from three-quarters as a pale heap on the tongue; from 2 mm the upper
#: canines and the teeth beside them went grey (the coordinator,
#: 2026-12-30).
#: Version 11: 0.35 from 6 to 30 mm. With the renderer darkening the sun's
#: light deep in a mouth as much as the sky's (`docs/rendering/skin.md`),
#: 0.06 left a laugh's back teeth dark lumps, and 0.12 by 14 mm still a
#: grey-brown block beside the bright canines at both corners ("rotten or
#: metal", the coordinator, 2026-12-30). Spread over the side teeth (10 to
#: 30 mm behind the front), each tooth is only a little darker than the one
#: before it and the last molars a third as bright as the front; only the
#: space behind them goes black. 0.25 read greyer; the lower teeth from
#: three-quarters stay in shadow with either.
MOUTH_SHADE = {"darkest": 0.35, "from": 0.006, "to": 0.030}
#: The tongue's, from its own tip: a character is put together from the
#: parts of `HumanParts.glb`, each its own model, so the tongue's front is
#: its tip (10 mm behind the front teeth's). With the teeth's values its
#: top between the rows read pink where the photographs show a dark gap,
#: and still pink from 4 to 18 mm, the part that shows lying 0 to 12 mm
#: behind its tip.
TONGUE_MOUTH_SHADE = {"darkest": 0.06, "from": 0.0, "to": 0.012}


def material_of(model, mesh_name):
    mesh = next(m for m in model.json["meshes"] if m.get("name") == mesh_name)
    material = model.json["materials"][mesh["primitives"][0]["material"]]
    return material.setdefault("pbrMetallicRoughness", {})


def lightened(rgb):
    """The teeth's map (sRGB, 0 to 255) with its enamel lighter."""
    a = rgb / 255.0
    enamel = np.clip(1.0 - ((a[..., 0] - a[..., 1]) - GUM_FROM) / GUM_FADE, 0.0, 1.0)
    # Not the black round the map's islands, which mips bleed in.
    enamel *= a.mean(axis=-1) > 0.08
    linear = np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)
    light = 1.0 - (1.0 - np.minimum(linear * ENAMEL_GAIN, 1.0)) * ENAMEL_SHADING_KEPT
    linear = linear + (light - linear) * enamel[..., None]
    srgb = np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)
    return 255.0 * srgb


def lighten_map(model):
    teeth = material_of(model, "Teeth")
    texture = model.json["textures"][teeth["baseColorTexture"]["index"]]
    image = model.json["images"][texture["source"]]
    rgb = np.asarray(Image.open(io.BytesIO(model.view(image["bufferView"]))).convert("RGB"), dtype=np.float64)
    writer = Writer(model)
    out = io.BytesIO()
    Image.fromarray(np.clip(lightened(rgb) + 0.5, 0, 255).astype(np.uint8)).save(out, "JPEG", quality=92)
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
    if done and (done < 6 or done == 7):
        # Versions 1 to 5 moved the teeth's corners and repainted their map;
        # version 7 lightened it another way.
        raise SystemExit(f"{PARTS} has teeth version {done}: build it again, then run this")
    if done < 8:
        lighten_map(model)
    material_of(model, "Teeth")["baseColorFactor"] = [*ENAMEL_TINT, 1.0]
    tongue = material_of(model, "Tongue")
    tongue["roughnessFactor"] = TONGUE_ROUGHNESS
    tongue["baseColorFactor"] = [*TONGUE_SHADE, 1.0]
    for name, shade in (("Teeth", MOUTH_SHADE), ("Tongue", TONGUE_MOUTH_SHADE)):
        mesh = next(m for m in model.json["meshes"] if m.get("name") == name)
        material = model.json["materials"][mesh["primitives"][0]["material"]]
        material.setdefault("extras", {})["axcenity_mouth_shade"] = dict(shade)
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(path)
    print(f"Teeth: MakeHuman's own, enamel tinted {ENAMEL_TINT}, lightened {ENAMEL_GAIN} keeping {ENAMEL_SHADING_KEPT} of its shading; tongue roughness {TONGUE_ROUGHNESS}, shade {TONGUE_SHADE}; mouth shade {MOUTH_SHADE}, tongue {TONGUE_MOUTH_SHADE}")


if __name__ == "__main__":
    main()
