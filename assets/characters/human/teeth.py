"""Gives the human base teeth of a person's size.

MakeHuman's teeth are small for the face they sit in: the upper front
teeth show 5.5 mm of enamel below the gum (a person's are 10 to 11 mm), and
their edges end 1.3 mm above the lips' seam, where a person's show 1 to 3
mm below the relaxed upper lip. Laid over Paul's reference sheet
(2026-12-24, his Happy against ours, both measured from their own neutral
face), our smile lifted the upper lip as far as his and still showed a
strip of gum above short teeth and a dark gap under them, where his upper
teeth fill the smile down to the lower lip.

This step, in plain Python with NumPy:

- **The upper crowns are longer.** Every upper tooth corner below the front
  gum line (`GUM`, read from the teeth's own map: the enamel's last texel)
  is moved down from it by `LONGER` times its distance, and the whole upper
  set goes up by `DOWN`'s 2 mm, so the gum stays under the lifted lip and
  the edge ends lower: a smile that lifts the upper lip as far as
  Paul's shows teeth under it, not a strip of gum. (At 1.75 times the
  front two read as oversized, the coordinator beside his sheet.)
- **The front teeth come forward** (`FORWARD`, most at the middle, fading
  over `FORWARD_SPREAD` so the arch keeps its curve, less up the gum): the
  lips' inner side lay 5 to 6 mm in front of the middle teeth (1.4 mm at
  the canines), so a lifted upper lip showed its own pink inside and a dark
  gap instead of resting on them.
- **The sets widen behind the canines** (`WIDER`), so the teeth fill the
  smile toward its corners instead of ending in dark wedges.
- **The lower teeth go down with them** (`LOWER`, the corners the jaw
  carries, and the tongue), so the bite stays as it was.

It rewrites the teeth's and the tongue's corners in `HumanParts.glb`, in
place, and marks the file (`extras.axcenity_teeth` on the armature). It
moves corners by how far they are from the gum, so it refuses a file it
has already changed:

    python teeth.py            (no Blender needed)
    python teeth.py --check    (fails while the base still has the old teeth)
"""

import argparse
import io
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from brows import part, write_positions  # noqa: E402
from correctives import smooth  # noqa: E402
from glb import Glb  # noqa: E402
from refine import Writer, armature, read  # noqa: E402

PARTS = "HumanParts.glb"
MARK = "axcenity_teeth"
VERSION = 1
#: The upper front teeth's gum line above the base's feet (metres): where
#: the map turns from enamel to gum on their front.
GUM = 1.5735
#: How many times longer the upper crowns are, and how much less the two
#: middle ones (inside `MIDDLE_HALF` of the middle, fading over
#: `MIDDLE_FADE`): MakeHuman's are 0.9 mm longer than their neighbours, and
#: lengthened alike they hung 1.5 mm below them, larger than Paul's even
#: row; 1.41 leaves them 0.5 mm lower, a gentle smile arc.
LONGER, MIDDLE_LONGER = 1.92, 1.67
MIDDLE_HALF, MIDDLE_FADE = 0.005, 0.004
#: How far the lower teeth and the tongue go down (metres): as far as the
#: upper front teeth's edges.
LOWER = 0.0016
#: How far the whole upper set then goes down (metres).
DOWN = -0.0035
#: How far the upper and lower sets widen behind the canines (metres), from
#: how far out it starts, over how far: MakeHuman's arch is narrow for a
#: smile as wide as Paul's, whose teeth fill it nearly to the corners.
WIDER, WIDER_FROM, WIDER_OVER = 0.0035, 0.012, 0.01
#: How far the front teeth come forward at the middle (metres), and how
#: far to the side that fades (a Gaussian's width).
FORWARD, FORWARD_SPREAD = 0.004, 0.025


#: The teeth's map times this (sRGB): the enamel `mouth.py` paints read as a
#: flat, bright white beside Paul's teeth, which are a warmer ivory a little
#: darker than the lips' highlights.
ENAMEL_TINT = np.array([0.92, 0.89, 0.84])


def jaw_share(model, name):
    """How much of each corner of the mesh named `name` the jaw carries."""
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
    parser.add_argument("--check", action="store_true", help="fail while the base still has the old teeth")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    model = Glb(path)
    done = (armature(model).get("extras") or {}).get(MARK, 0)
    if args.check:
        if done != VERSION:
            print(f"{PARTS} has teeth version {done}, not {VERSION}")
        raise SystemExit(0 if done == VERSION else 1)
    if done:
        raise SystemExit(f"{PARTS} has teeth version {done}: build it again, then run this")
    teeth_primitive, teeth = part(model, "Teeth")
    lower = jaw_share(model, "Teeth") > 0.5
    moved = teeth.copy()
    crown = ~lower & (teeth[:, 1] < GUM)
    middle = 1.0 - smooth((np.abs(teeth[:, 0]) - MIDDLE_HALF) / MIDDLE_FADE)
    longer = LONGER + (MIDDLE_LONGER - LONGER) * middle
    moved[crown, 1] = GUM - (GUM - teeth[crown, 1]) * longer[crown]
    moved[~lower, 1] -= DOWN
    moved[lower, 1] -= LOWER
    forward = FORWARD * np.exp(-(teeth[:, 0] / FORWARD_SPREAD) ** 2)
    # Not into the skin over the upper gum.
    forward[~lower] *= 1.0 - smooth((teeth[~lower, 1] - (GUM + 0.002)) / 0.006)
    moved[:, 2] += forward
    out = np.abs(teeth[:, 0])
    moved[:, 0] += np.sign(teeth[:, 0]) * WIDER * smooth((out - WIDER_FROM) / WIDER_OVER)
    write_positions(model, teeth_primitive["attributes"]["POSITION"], moved)
    material = model.json["materials"][teeth_primitive["material"]]
    texture = material["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    image = model.json["images"][model.json["textures"][texture]["source"]]
    rgb = np.asarray(Image.open(io.BytesIO(model.view(image["bufferView"]))).convert("RGB"), dtype=np.float32)
    out = io.BytesIO()
    Image.fromarray(np.clip(rgb * ENAMEL_TINT + 0.5, 0, 255).astype(np.uint8)).save(out, "JPEG", quality=92)
    writer = Writer(model)
    image["bufferView"] = writer._view(out.getvalue())
    image["mimeType"] = "image/jpeg"
    writer.done()
    tongue_primitive, tongue = part(model, "Tongue")
    tongue_moved = tongue - np.array([0.0, LOWER, 0.0])
    tongue_moved[:, 2] += FORWARD * np.exp(-(tongue[:, 0] / FORWARD_SPREAD) ** 2) * 0.5
    write_positions(model, tongue_primitive["attributes"]["POSITION"], tongue_moved)
    edge = moved[~lower, 1].min()
    print(f"Teeth: upper edge {(teeth[~lower, 1].min() - edge) * 1000:.1f} mm lower, "
          f"{crown.sum()} crown corners {LONGER}x longer, {lower.sum()} lower corners and the tongue "
          f"{LOWER * 1000:.1f} mm down, the front {FORWARD * 1000:.1f} mm forward")
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(path)


if __name__ == "__main__":
    main()
