"""Renders Humanoid's face for each entry of a spec (humanoid_spec.py) with
Blender's Cycles on the processor: the face controls as shape keys, the jaw
and eye bones turned as the engine's FaceRig turns them (lids following),
and the head's turn as the camera going round the head.

    python -m venv venv && venv/bin/pip install bpy
    venv/bin/python scripts/face-capture/humanoid_render.py -- \\
        assets/characters/human/Humanoid.glb <spec.json> <out dir> [width]

About 4 s a picture on two cores at 480 pixels (SAMPLES=16 by default).
"""
import math
import os
import sys
import json

import bpy
import mathutils

args = sys.argv[sys.argv.index("--") + 1:]
glb, spec_file, out = args[0], args[1], args[2]
size = int(args[3]) if len(args) > 3 else 480
spec = json.load(open(spec_file))

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=glb)
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = int(os.environ.get("SAMPLES", "16"))
scene.cycles.use_denoising = True
scene.render.resolution_x = size
scene.render.resolution_y = int(size * 1.15)
world = bpy.data.worlds.new("world")
scene.world = world
world.use_nodes = True
background = world.node_tree.nodes["Background"]
background.inputs[0].default_value = (0.55, 0.57, 0.6, 1)
background.inputs[1].default_value = 0.25
camera = bpy.data.cameras.new("camera")
camera.lens = 120
camera_object = bpy.data.objects.new("camera", camera)
scene.collection.objects.link(camera_object)
scene.camera = camera_object

aim = bpy.data.objects.new("aim", None)
scene.collection.objects.link(aim)
aim.location = (0, -0.12, 1.62)
for name, at, energy in [("key", (-0.35, -0.8, 1.95), 14), ("fill", (0.45, -0.7, 1.6), 5), ("rim", (0.2, 0.5, 1.9), 6)]:
    light = bpy.data.lights.new(name, "AREA")
    light.shape = "DISK"
    light.size = 0.15
    light.energy = energy
    light_object = bpy.data.objects.new(name, light)
    scene.collection.objects.link(light_object)
    light_object.location = at
    track = light_object.constraints.new("TRACK_TO")
    track.target = aim
    track.track_axis = "TRACK_NEGATIVE_Z"
    track.up_axis = "UP_Y"

meshes = [o for o in bpy.data.objects if o.type == "MESH"]
armature = [o for o in bpy.data.objects if o.type == "ARMATURE"][0]
for o in meshes:
    if o.name not in ("Body", "Brows", "Lashes", "Eyes", "Teeth", "Tongue"):
        o.hide_render = True

PIVOT = mathutils.Vector((0, -0.03, 1.60))
for entry in spec:
    name, controls = entry[0], entry[1]
    view = entry[2] if len(entry) > 2 else {}
    turn = mathutils.Euler((math.radians(view.get("pitch", 0)), 0, math.radians(view.get("yaw", 0))), "XYZ").to_matrix()
    camera_object.location = PIVOT + turn @ mathutils.Vector((0, -0.95, 0.015))
    roll = mathutils.Matrix.Rotation(math.radians(view.get("roll", 0)), 3, "Z")
    camera_object.rotation_euler = (turn @ mathutils.Euler((math.radians(90), 0, 0)).to_matrix() @ roll).to_euler()
    for o in meshes:
        if o.data.shape_keys:
            for key in o.data.shape_keys.key_blocks:
                if key.name != "Basis":
                    key.value = 0
            for control, value in controls.items():
                key = o.data.shape_keys.key_blocks.get(control)
                if key:
                    key.value = value
    for bone in armature.pose.bones:
        bone.rotation_mode = "XYZ"
        bone.rotation_euler = (0, 0, 0)
    jaw = armature.pose.bones.get("Jaw")
    if jaw and "Jaw_Open" in controls:
        jaw.rotation_euler = (math.radians(-25 * controls["Jaw_Open"]), 0, 0)
    # As FaceRig::turn: limits 30 sideways, 25 up, 20 down; lids follow.
    down = 20 * controls.get("Eye_Look_Down", 0) - 25 * controls.get("Eye_Look_Up", 0)
    yaw = 30 * (controls.get("Eye_Look_Left", 0) - controls.get("Eye_Look_Right", 0))
    look = (mathutils.Quaternion((0, 0, 1), math.radians(yaw)) @ mathutils.Quaternion((1, 0, 0), math.radians(down))).to_matrix().to_4x4()
    axes = armature.matrix_world.to_3x3().normalized().to_4x4()
    look = axes.inverted() @ look @ axes
    bpy.context.view_layer.update()
    for side in ("Left", "Right"):
        eye = armature.pose.bones.get(side + "Eye")
        if eye:
            head = eye.head.copy()
            eye.matrix = mathutils.Matrix.Translation(head) @ look @ mathutils.Matrix.Translation(-head) @ eye.matrix
    share = min(abs(down) / 60, 1)
    for o in meshes:
        if not o.data.shape_keys:
            continue
        for side in ("Left", "Right"):
            key = o.data.shape_keys.key_blocks.get(("Eye_Closed_" if down >= 0 else "Eye_Wide_") + side)
            if key and share > 0:
                key.value += (1 - key.value) * (share if down >= 0 else share * 0.5)
    scene.render.filepath = os.path.join(out, name + ".png")
    bpy.ops.render.render(write_still=True)
