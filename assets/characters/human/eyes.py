"""Gives the eyes depth and a wet, clear cornea.

MakeHuman's eye is a ball with the iris painted on it and, round it, a
second, slightly larger shell for the cornea, mapped onto a see-through
disc of the eye texture. The build drew the whole eye as one cut-out
material at roughness 0.6, so the cornea shell was cut away entirely:
the iris showed with nothing over it, and the eye had no wet highlight
at all (Paul, 2026-12-22, after comparing
Humanoit's eyes: a clear cornea, an iris with depth, a wet look).

This step, in plain Python, does what a real eye has:

- **The iris has depth already.** MakeHuman's ball carries its iris as a
  disc set back about 1 mm from the front of the white, and the shell's
  dome stands about 3.7 mm in front of its middle (a person's: about
  3 mm): only nothing was drawn over it. With the cornea drawn, the iris
  sits behind a clear dome and shifts against its reflections as the
  view turns.
- **The cornea is drawn.** The shell becomes a primitive of its own with
  the material `Cornea`: see-through (glTF `BLEND`), black, at opacity
  0.01 and roughness 0.05, so what the engine draws of it is almost all
  what it reflects (`see_through_specular`, the Standard model's) over
  the iris and the white: the sky, the sun's glint and the lamps, sharp
  as on a wet surface. Its opacity isn't 0: the renderer leaves out an
  item drawn at opacity 0 (a part at Transparency 1), reflections and
  all, which is how version 1 of this step drew nothing. It is
  one-sided, so its far half (behind the ball) isn't drawn.
- **The ball is solid.** `Eyes` was a cut-out only for the shell's
  sake; it is opaque now, at roughness 0.35 (the iris and the white
  under the tear film). The shell sharing its corners keeps every
  attribute and shape the eye had: the two primitives index the same
  corners, so a shape that moves the eye moves both.

It rewrites `HumanParts.glb` in place and marks it (`extras.axcenity_eyes`
on the armature), so a second run changes nothing (on a file of version 1
it sets only the cornea's material again), and adds `Cornea` to
the materials `Human.build.json` records (run `manifests.py` after it):

    python eyes.py            (no Blender needed)
    python eyes.py --check    (fails while the base still has the old eyes)

Run it after `skin_detail.py` and before `default_model.py`, which takes
the eyes from `HumanParts.glb`.
"""

import argparse
import io
import json
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from refine import Writer, armature, read  # noqa: E402

PARTS = "HumanParts.glb"
DATA = "Human.build.json"
MARK = "axcenity_eyes"
#: 2: the cornea at opacity 0.01, not 0 (which the renderer leaves out).
VERSION = 2
#: The ball's material: opaque now, and smoother than the build's 0.6.
BALL_ROUGHNESS = 0.35
#: The cornea's: black and all but clear, so what it reflects is nearly
#: all that's drawn of it. Not 0, or it isn't drawn at all.
CORNEA_OPACITY = 0.01
CORNEA = {
    "name": "Cornea",
    "alphaMode": "BLEND",
    "doubleSided": False,
    "pbrMetallicRoughness": {
        "baseColorFactor": [0.0, 0.0, 0.0, CORNEA_OPACITY],
        "metallicFactor": 0.0,
        "roughnessFactor": 0.05,
    },
}
#: A texel of the iris: far from the white's grey (saturated) or dark.
IRIS_SATURATION, IRIS_DARK = 0.35, 0.35


def marked(model):
    return (armature(model).get("extras") or {}).get(MARK, 0)


def eye_texture(model, material):
    """The eye material's colour map, as floats 0 to 1 (RGBA)."""
    texture = model.json["materials"][material]["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    image = model.json["images"][model.json["textures"][texture]["source"]]
    data = model.view(image["bufferView"])
    return np.asarray(Image.open(io.BytesIO(data)).convert("RGBA"), dtype=np.float32) / 255.0


def texel(image, uvs):
    """The texels at texture coordinates `uvs` (nearest)."""
    height, width = image.shape[:2]
    x = np.clip((uvs[:, 0] * width).astype(int), 0, width - 1)
    y = np.clip((uvs[:, 1] * height).astype(int), 0, height - 1)
    return image[y, x]


def sphere(points):
    """The sphere nearest `points`: its middle and radius (least squares)."""
    a = np.c_[2.0 * points, np.ones(len(points))]
    b = (points ** 2).sum(axis=1)
    x = np.linalg.lstsq(a, b, rcond=None)[0]
    middle = x[:3]
    return middle, float(np.sqrt(x[3] + middle @ middle))


def iris_of(image, uvs):
    """The painted iris of the eye whose ball has texture coordinates
    `uvs`: its middle and radius in texture space, from the iris texels
    inside the ball's island."""
    height, width = image.shape[:2]
    low, high = uvs.min(axis=0), uvs.max(axis=0)
    x0, x1 = int(low[0] * width), int(np.ceil(high[0] * width))
    y0, y1 = int(low[1] * height), int(np.ceil(high[1] * height))
    rgb = image[y0:y1, x0:x1, :3]
    brightest, darkest = rgb.max(axis=2), rgb.min(axis=2)
    saturation = (brightest - darkest) / np.maximum(brightest, 1e-3)
    iris = (saturation > IRIS_SATURATION) | (brightest < IRIS_DARK)
    ys, xs = np.nonzero(iris)
    if len(xs) == 0:
        raise ValueError("no painted iris found on an eye")
    middle = np.array([(xs.mean() + x0 + 0.5) / width, (ys.mean() + y0 + 0.5) / height])
    radius = float(np.sqrt(len(xs) / np.pi)) / width
    return middle, radius


def change_eyes(model, report):
    mesh = next(m for m in model.json["meshes"] if m.get("name") == "Eyes")
    if len(mesh["primitives"]) != 1:
        raise ValueError("the Eyes mesh should have one primitive before this step")
    primitive = mesh["primitives"][0]
    attributes = primitive["attributes"]
    position = read(model, attributes["POSITION"]).astype(np.float64)
    uv = read(model, attributes["TEXCOORD_0"]).astype(np.float64)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    image = eye_texture(model, primitive["material"])

    # The cornea is the shell mapped onto the see-through disc.
    cornea = texel(image, uv)[:, 3] < 0.5
    in_cornea = cornea[triangles]
    if (in_cornea.any(axis=1) & ~in_cornea.all(axis=1)).any():
        raise ValueError("a triangle joins the ball and the cornea")
    shell = in_cornea.all(axis=1)

    # MakeHuman's ball already has its iris as a disc set back from the
    # white, and the shell's dome stands in front of it: measured here.
    sides = []
    for side in (1.0, -1.0):
        ball = (np.sign(position[:, 0]) == side) & ~cornea
        middle, radius = sphere(position[ball])
        iris_uv, iris_radius = iris_of(image, uv[ball])
        iris = ball & (np.linalg.norm(uv - iris_uv, axis=1) < 0.5 * iris_radius)
        axis = position[iris].mean(axis=0) - middle
        axis /= np.linalg.norm(axis)
        along = (position - middle) @ axis
        front = float(along[(np.sign(position[:, 0]) == side) & cornea].max())
        sides.append({"ball_radius_mm": round(radius * 1000, 2),
                      "white_front_mm": round((float(along[ball].max()) - float(along[iris].mean())) * 1000, 2),
                      "cornea_front_to_iris_mm": round((front - float(along[iris].mean())) * 1000, 2)})

    writer = Writer(model)
    index_kind = np.uint16 if len(position) < 65536 else np.uint32
    primitive["indices"] = writer.dense(triangles[~shell].reshape(-1, 1), index_kind, target=34963)
    cornea_primitive = {key: value for key, value in primitive.items() if key not in ("indices", "material")}
    cornea_primitive["attributes"] = dict(attributes)
    cornea_primitive["indices"] = writer.dense(triangles[shell].reshape(-1, 1), index_kind, target=34963)
    model.json["materials"].append(json.loads(json.dumps(CORNEA)))
    cornea_primitive["material"] = len(model.json["materials"]) - 1
    mesh["primitives"].append(cornea_primitive)
    writer.done()

    ball = model.json["materials"][primitive["material"]]
    ball.pop("alphaMode", None)
    ball.pop("alphaCutoff", None)
    ball.setdefault("pbrMetallicRoughness", {})["roughnessFactor"] = BALL_ROUGHNESS

    report.update({"eyes": sides, "ball_triangles": int((~shell).sum()),
                   "cornea_triangles": int(shell.sum())})


def set_cornea(model, report):
    """Version 1 to 2: the cornea's material as `CORNEA` has it now."""
    corneas = [m for m in model.json["materials"] if m.get("name") == CORNEA["name"]]
    if len(corneas) != 1:
        raise ValueError("a file of version 1 should have one Cornea material")
    corneas[0].clear()
    corneas[0].update(json.loads(json.dumps(CORNEA)))
    report["cornea"] = "material set again"


def change(path, check=False):
    model = Glb(path)
    done = marked(model)
    if done >= VERSION:
        return None
    if check:
        return {"todo": True}
    report = {}
    if done == 1:
        set_cornea(model, report)
    elif done:
        raise ValueError(f"{path} carries an unknown version of this change: build it again first")
    else:
        change_eyes(model, report)
    armature(model).setdefault("extras", {})[MARK] = VERSION
    report["bytes"] = model.write(path)
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    report = change(path, check=args.check)
    if report is None:
        print(f"eyes: {PARTS} already has its clear corneas")
        return
    if args.check:
        print(f"eyes: {PARTS} still has the painted, cut-out eyes or an undrawn cornea")
        sys.exit(1)
    print("eyes:", json.dumps(report))
    # The base's manifest lists every material of the parts file.
    data_path = os.path.join(args.folder, DATA)
    with open(data_path) as file:
        data = json.load(file)
    if CORNEA["name"] not in data["materials"]:
        data["materials"].append(CORNEA["name"])
        with open(data_path, "w") as file:
            json.dump(data, file, indent=1)
        print(f"eyes: {DATA} lists {CORNEA['name']}: run manifests.py")


if __name__ == "__main__":
    main()
