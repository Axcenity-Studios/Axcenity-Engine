"""Draws the picture of each hairstyle that has none: the ones made here
(`hair_variants.py`, and the facial hair of `beards.py`), which MakeHuman
never photographed. Like
MakeHuman's own: the hairstyle alone, three-quarters from the front, on
a clear background, 256 pixels square, the head held out of the picture.
Blender (Cycles on the CPU; no MPFB):

    blender -b --python assets/characters/human/hair_thumbnails.py -- [--folder hair] [--only <text>]...

Writes `<Name>.png` beside the model and names it in the manifest
(`thumbnail`). A hairstyle that has a picture is left as it is.
"""

import argparse
import json
import math
import os
import struct
import sys

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
SIZE = 256
SAMPLES = 32
#: Where the camera looks (the middle of the head, metres, Blender's Z up)
#: and from how far and which side (degrees round from the front).
HEAD = Vector((0.0, 0.0, 1.66))
DISTANCE = 0.9
#: Facial hair (`beards.py`) is framed by its own size: the camera this
#: many times its widest side away, looking at its middle.
FRAME = 3.2
TURN = 35.0
LENS = 85.0


def bounds(model):
    """The model's first mesh's corners (from its positions' own bounds),
    in Blender's axes (Z up, the face toward -Y)."""
    with open(model, "rb") as f:
        f.seek(12)
        length, _ = struct.unpack("<II", f.read(8))
        gltf = json.loads(f.read(length))
    position = gltf["accessors"][gltf["meshes"][0]["primitives"][0]["attributes"]["POSITION"]]
    (x0, y0, z0), (x1, y1, z1) = position["min"], position["max"]
    return Vector((x0, -z1, y0)), Vector((x1, -z0, y1))


def draw(model, out, framed=False):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    # The default humanoid, held out: it hides the inside of the hairstyle behind the head
    # and is itself left clear, so the picture is the hairstyle alone, as MakeHuman's are.
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, "Humanoid.glb"))
    for obj in bpy.data.objects:
        obj.is_holdout = True
    bpy.ops.import_scene.gltf(filepath=model)
    aim, distance = HEAD, DISTANCE
    if framed:
        low, high = bounds(model)
        aim, distance = (low + high) / 2.0, FRAME * max(high - low)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = SAMPLES
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = SIZE
    world = bpy.data.worlds.new("Thumbnail")
    scene.world = world
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.8, 0.8, 0.82, 1.0)
    light = bpy.data.objects.new("Key", bpy.data.lights.new("Key", "AREA"))
    light.data.energy = 40.0
    light.data.size = 1.0
    light.location = (0.6, -1.2, 2.0)
    light.rotation_euler = (math.radians(55.0), 0.0, math.radians(25.0))
    scene.collection.objects.link(light)
    camera = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    camera.data.lens = LENS
    turn = math.radians(TURN)
    camera.location = aim + Vector((distance * math.sin(turn), -distance * math.cos(turn), 0.05))
    camera.rotation_euler = (aim - camera.location).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.filepath = out
    bpy.ops.render.render(write_still=True)


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=os.path.join(HERE, "hair"))
    parser.add_argument("--only", action="append", help="only hairstyles whose folder has this in its name")
    args = parser.parse_args(argv)
    for name in sorted(os.listdir(args.folder)):
        folder = os.path.join(args.folder, name)
        if not os.path.isdir(folder) or (args.only and not any(o in name for o in args.only)):
            continue
        for file in sorted(os.listdir(folder)):
            if not file.endswith(".item.json"):
                continue
            path = os.path.join(folder, file)
            with open(path, encoding="utf-8") as f:
                item = json.load(f)
            if item.get("thumbnail") or item.get("slot") not in ("hair", "beard"):
                continue
            stem = item["groom"]["mesh"]["file"][: -len(".glb")]
            draw(os.path.join(folder, stem + ".glb"), os.path.join(folder, stem + ".png"), item["slot"] == "beard")
            item["thumbnail"] = stem + ".png"
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                json.dump(item, f, indent=2)
                f.write("\n")
            print(f"hair_thumbnails: {name}/{stem}.png")


if __name__ == "__main__":
    main()
