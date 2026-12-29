"""Deepens the lips' colour in the human base's skins.

MakeHuman's light photographed skins paint the lips a pale pink close to
the skin round them: beside Paul's reference faces (2026-12-25, measured
against the cheek on his Neutral and Happy) ours were 20 to 30 % lighter
and the upper lip's red faded into the skin toward the corners, so in a
smile the upper lip read as a thin line. Where a skin paints its lips
redder than the skin round them, `deepened` takes the lips (found by that
redness, within `LIPS_REACH` of `LIPS_AT` on the base's texture
coordinates, which every MakeHuman skin shares) toward `LIP_SHADE` of their
colour, all of it where they are reddest and fading out at their edge. A
skin whose lips aren't redder than its skin by `REDDER` (the darker skins,
whose lips are as light as the skin or lighter) is left as it is.

`skins.write` calls `deepened` on every skin it writes. Run as a script,
this deepens the model file's own colour map in `HumanParts.glb` (the
default character's skin, drawn until a character's skin is read, and the
one the Blender previews draw) and marks the armature
(`extras.axcenity_lips`); it refuses a file it has changed:

    python lips.py            (no Blender needed)
    python lips.py --check

Run it after `build.py` and before `default_model.py`.
"""

import argparse
import io
import os
import sys

import numpy as np
from PIL import Image, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

PARTS = "HumanParts.glb"
MARK, VERSION = "axcenity_lips", 1
#: The mouth's middle on the base's texture (u, v as a share of the
#: image, v down), and the lips' reach from it (a share of the image's
#: width): the front of the upper and lower lips' middles and the corners
#: lie within 0.02 of it.
LIPS_AT, LIPS_REACH = (0.9097, 0.5127), 0.034
#: What the lips' colour is multiplied by where they are reddest (sRGB,
#: per channel): darker and a little less green and blue, toward the
#: rose of Paul's references.
LIP_SHADE = (0.8, 0.68, 0.72)
#: How much redder (red over the mean of green and blue, in sRGB levels)
#: a skin's lips must be than its skin round them to be deepened.
REDDER = 20.0


def deepened(image):
    """`image` (a skin, RGB) with its lips deepened, or as it was."""
    pixels = np.asarray(image.convert("RGB")).astype(np.float32)
    size = pixels.shape[0]
    cx, cy = LIPS_AT[0] * size, LIPS_AT[1] * size
    reach = LIPS_REACH * size
    y0, y1 = int(cy - 1.6 * reach), int(cy + 1.6 * reach)
    x0, x1 = int(cx - 1.6 * reach), min(int(cx + 1.6 * reach), size)
    patch = pixels[y0:y1, x0:x1]
    ys, xs = np.mgrid[y0:y1, x0:x1]
    away = np.hypot(xs - cx, ys - cy) / reach
    redness = patch[..., 0] - (patch[..., 1] + patch[..., 2]) / 2
    # The skin's own redness in a ring round the lips, and the lips' at
    # their reddest.
    skin = np.median(redness[(away > 1.1) & (away < 1.5)])
    lips = np.percentile(redness[away < 0.8], 90)
    if lips - skin < REDDER:
        return image.convert("RGB")
    share = np.clip((redness - skin) / (lips - skin), 0.0, 1.0)
    # Softened (a pixel per 1024 of the image), so the lips' edge has no
    # speckle, and none past the lips' reach.
    share = Image.fromarray((share * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(size / 1024))
    share = np.asarray(share).astype(np.float32) / 255 * np.clip((1.2 - away) / 0.3, 0.0, 1.0)
    shade = np.array(LIP_SHADE, np.float32)
    pixels[y0:y1, x0:x1] = np.clip(patch * (1.0 - share[..., None] * (1.0 - shade)), 0, 255)
    return Image.fromarray(pixels.astype(np.uint8))


def body_material(model):
    """The `Body` mesh's material."""
    for index in model.mesh_nodes():
        node = model.json["nodes"][index]
        if node["name"] == "Body":
            primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
            return model.json["materials"][primitive["material"]]
    raise SystemExit(f"{PARTS} has no Body")


def main():
    from glb import Glb
    from refine import Writer, armature

    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail if the lips aren't deepened yet")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    model = Glb(path)
    done = (armature(model).get("extras") or {}).get(MARK, 0)
    if args.check:
        if done != VERSION:
            print(f"{PARTS} has lips version {done}, not {VERSION}")
        raise SystemExit(0 if done == VERSION else 1)
    if done:
        raise SystemExit(f"{PARTS} already has its lips deepened (version {done}): build it again first")
    material = body_material(model)
    texture = material["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    image = model.json["images"][model.json["textures"][texture]["source"]]
    skin = Image.open(io.BytesIO(model.view(image["bufferView"])))
    out = io.BytesIO()
    deepened(skin).save(out, "JPEG", quality=92)
    writer = Writer(model)
    image["bufferView"] = writer._view(out.getvalue())
    image["mimeType"] = "image/jpeg"
    writer.done()
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(path)
    print(f"lips: deepened to {LIP_SHADE} of their colour")


if __name__ == "__main__":
    main()
