#!/usr/bin/env python3
"""Makes the ground plants the Terrain Studio's biomes scatter
(`assets/plants/*.glb`) from CC0 photographs: Poly Haven's Fern 02 fronds
and Shrub Sorrel 01 plants, and ambientCG's Leaf Set 012 (dry oak leaves),
Leaf Set 016 (young oak leaves) and Moss 002. Each model is built here, in
Blender, and written as one glTF binary with its maps inside, at real size
in engine units (1 unit = 0.35 m), Y up, its foot at the origin.

Needs Blender 5.3 as a Python module (`pip install bpy`) and Pillow:

    python3 -I assets/plants/bake.py --fetch <empty download folder>
    python3 -I assets/plants/bake.py <download folder>

What each model is, its levels of detail and how it sways: README.md.
"""

import io
import json
import math
import random
import sys
import urllib.request
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

HERE = Path(__file__).resolve().parent
AGENT = {"User-Agent": "axcenity-plant-bake/1.0"}
UNITS_PER_METRE = 1.0 / 0.35

# Poly Haven models (their 1k glTF and maps, plus the alpha map).
POLY_HAVEN = ["fern_02", "shrub_sorrel_01"]
# ambientCG sets (1K JPEG zips).
AMBIENT_CG = ["LeafSet012", "LeafSet016", "Moss002"]


# ---------------------------------------------------------------- fetching


def download(url: str) -> bytes:
    return urllib.request.urlopen(urllib.request.Request(url, headers=AGENT)).read()


def fetch(folder: Path) -> None:
    for name in POLY_HAVEN:
        files = json.loads(download(f"https://api.polyhaven.com/files/{name}"))
        target = folder / name
        gltf = files["gltf"]["1k"]["gltf"]
        (target / "textures").mkdir(parents=True, exist_ok=True)
        (target / f"{name}.gltf").write_bytes(download(gltf["url"]))
        for path, file in gltf["include"].items():
            out = target / path
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_bytes(download(file["url"]))
        alpha = files["Alpha"]["1k"]
        alpha = alpha.get("png") or alpha["jpg"]
        (target / "textures" / "alpha_1k.png").write_bytes(download(alpha["url"]))
    for name in AMBIENT_CG:
        data = download(f"https://ambientcg.com/get?file={name}_1K-JPG.zip")
        zipfile.ZipFile(io.BytesIO(data)).extractall(folder / name)


# ---------------------------------------------------------------- pictures


def srgb_to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def linear_to_srgb(c):
    c = np.clip(c, 0.0, 1.0)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def graded(rgb: np.ndarray, mean_srgb, mask=None) -> np.ndarray:
    """`rgb` (0..1 sRGB) scaled in linear light so its mean (where `mask`)
    is `mean_srgb`: scans are exposed bright, real plants are dark."""
    linear = srgb_to_linear(rgb)
    pick = linear if mask is None else linear[mask]
    target = srgb_to_linear(np.asarray(mean_srgb, dtype=np.float32) / 255.0)
    scale = target / np.maximum(pick.reshape(-1, 3).mean(0), 1e-4)
    return linear_to_srgb(linear * scale)


def bleed(rgb: np.ndarray, alpha: np.ndarray, passes: int = 24) -> np.ndarray:
    """Spreads the colour of the opaque pixels into the see-through ones
    round them, so filtered and mipmapped edges keep the leaf's colour."""
    rgb = rgb.copy()
    known = alpha > 0.5
    for _ in range(passes):
        total = np.zeros_like(rgb)
        count = np.zeros(alpha.shape, dtype=np.float32)
        for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)):
            shifted = np.roll(np.roll(known, dy, 0), dx, 1)
            total += np.roll(np.roll(rgb, dy, 0), dx, 1) * shifted[..., None]
            count += shifted
        grow = (~known) & (count > 0)
        rgb[grow] = total[grow] / count[grow][:, None]
        known = known | grow
    rgb[~known] = rgb[known].mean(0)
    return rgb


def connected_to(mask: np.ndarray, seed: np.ndarray, steps: int = 4000) -> np.ndarray:
    """The pixels of `mask` joined to `seed` (4-neighbours)."""
    reached = seed & mask
    for _ in range(steps):
        grown = reached.copy()
        grown[1:] |= reached[:-1]
        grown[:-1] |= reached[1:]
        grown[:, 1:] |= reached[:, :-1]
        grown[:, :-1] |= reached[:, 1:]
        grown &= mask
        if (grown == reached).all():
            break
        reached = grown
    return reached


def load(path: Path, mode: str = "RGB", size=None) -> np.ndarray:
    image = Image.open(path).convert(mode)
    if size and image.size != size:
        image = image.resize(size, Image.LANCZOS)
    return np.asarray(image, dtype=np.float32) / 255.0


def save_png(path: Path, rgb: np.ndarray, alpha: np.ndarray | None = None) -> None:
    pixels = np.clip(rgb * 255.0 + 0.5, 0, 255).astype(np.uint8)
    if alpha is not None:
        a = np.clip(alpha * 255.0 + 0.5, 0, 255).astype(np.uint8)
        Image.fromarray(np.dstack([pixels, a]), "RGBA").save(path)
    else:
        Image.fromarray(pixels, "RGB").save(path)


def save_jpg(path: Path, rgb: np.ndarray) -> None:
    pixels = np.clip(rgb * 255.0 + 0.5, 0, 255).astype(np.uint8)
    Image.fromarray(pixels, "RGB").save(path, quality=90)


def orm(occlusion: np.ndarray, roughness: np.ndarray) -> np.ndarray:
    """glTF's packing: red occlusion, green roughness, blue metalness 0."""
    return np.dstack([occlusion, roughness, np.zeros_like(roughness)])


# Fern 02's six fronds in its 1024 maps: left, right, top, bottom (pixels,
# y down), each with its stalk at the bottom. The last is cut above a
# triangle of stray alpha in the map's corner.
FROND_RECTS = [
    (90, 250, 114, 971),
    (310, 470, 25, 877),
    (520, 690, 28, 509),
    (510, 690, 510, 988),
    (732, 860, 113, 990),
]


def fern_maps(src: Path, out: Path):
    """The fronds, cleaned of the map's stray bits (only what joins each
    frond's midrib is kept), graded to a shaded fern's green."""
    folder = src / "fern_02" / "textures"
    rgb = load(folder / "fern_02_diff_1k.jpg", size=(1024, 1024))
    alpha = load(folder / "alpha_1k.png", "L", (1024, 1024))
    normal = load(folder / "fern_02_nor_gl_1k.jpg", size=(1024, 1024))
    arm = load(folder / "fern_02_arm_1k.jpg", size=(1024, 1024))
    solid = alpha > 0.5
    keep = np.zeros_like(solid)
    for x0, x1, y0, y1 in FROND_RECTS:
        box = np.zeros_like(solid)
        box[y0 : y1 + 1, x0 : x1 + 1] = True
        middle = (x0 + x1) // 2
        seed = np.zeros_like(solid)
        seed[y0 : y1 + 1, middle - 3 : middle + 4] = True
        keep |= connected_to(solid & box, seed)
    alpha = np.where(keep, alpha, 0.0)
    rgb = graded(rgb, (70, 92, 38), keep)
    rgb = bleed(rgb, alpha)
    save_png(out / "fern_color.png", rgb, alpha)
    save_jpg(out / "fern_normal.jpg", normal)
    save_jpg(out / "fern_orm.jpg", orm(arm[..., 0], np.clip(arm[..., 1] * 0.9 + 0.1, 0, 1)))
    return [(x0 / 1024, x1 / 1024, 1 - y1 / 1024, 1 - y0 / 1024) for x0, x1, y0, y1 in FROND_RECTS]


def litter_maps(src: Path, out: Path):
    """Leaf Set 012's eight dry oak leaves, each half size in a 4 x 8 grid
    of 256 x 128 cells, three times over: fresh tan, orange-brown and an
    older, damp brown, as a forest floor's are (lighter than the soil they
    lie on, which is what makes them read as leaves)."""
    folder = src / "LeafSet012"
    rgb = load(folder / "LeafSet012_1K-JPG_Color.jpg", size=(1024, 1024))
    alpha = load(folder / "LeafSet012_1K-JPG_Opacity.jpg", "L", (1024, 1024))
    normal = load(folder / "LeafSet012_1K-JPG_NormalGL.jpg", size=(1024, 1024))
    rough = load(folder / "LeafSet012_1K-JPG_Roughness.jpg", "L", (1024, 1024))
    solid = alpha > 0.5
    looks = [(156, 112, 64), (138, 84, 42), (104, 72, 46)]
    atlas = np.zeros((1024, 1024, 3), np.float32)
    atlas_alpha = np.zeros((1024, 1024), np.float32)
    atlas_normal = np.zeros((1024, 1024, 3), np.float32) + [0.5, 0.5, 1.0]
    atlas_rough = np.ones((1024, 1024), np.float32)
    cells = []
    # The source's cells: two across (512 wide), four down (256 tall).
    sources = [(col * 512, row * 256) for row in range(4) for col in range(2)]
    for look, mean in enumerate(looks):
        tinted = graded(rgb, mean, solid)
        for index, (sx, sy) in enumerate(sources):
            slot = look * 8 + index
            cx, cy = (slot % 4) * 256, (slot // 4) * 128
            if cy >= 1024:
                break

            def half(values):
                image = Image.fromarray(
                    np.clip(values * 255 + 0.5, 0, 255).astype(np.uint8)
                ).resize((256, 128), Image.LANCZOS)
                return np.asarray(image, np.float32) / 255.0

            atlas[cy : cy + 128, cx : cx + 256] = half(tinted[sy : sy + 256, sx : sx + 512])
            atlas_alpha[cy : cy + 128, cx : cx + 256] = half(alpha[sy : sy + 256, sx : sx + 512])
            atlas_normal[cy : cy + 128, cx : cx + 256] = half(normal[sy : sy + 256, sx : sx + 512])
            atlas_rough[cy : cy + 128, cx : cx + 256] = half(rough[sy : sy + 256, sx : sx + 512])
            cells.append((cx / 1024, (cx + 256) / 1024, 1 - (cy + 128) / 1024, 1 - cy / 1024))
    atlas = bleed(atlas, atlas_alpha)
    save_png(out / "litter_color.png", atlas, atlas_alpha)
    save_jpg(out / "litter_normal.jpg", atlas_normal)
    save_jpg(out / "litter_orm.jpg", orm(np.ones_like(atlas_rough), np.clip(atlas_rough, 0.6, 1)))
    return cells


def seedling_maps(src: Path, out: Path):
    """Leaf Set 016's six young oak leaves, graded to a shaded green."""
    folder = src / "LeafSet016"
    rgb = load(folder / "LeafSet016_1K-JPG_Color.jpg", size=(1024, 1024))
    alpha = load(folder / "LeafSet016_1K-JPG_Opacity.jpg", "L", (1024, 1024))
    normal = load(folder / "LeafSet016_1K-JPG_NormalGL.jpg", size=(1024, 1024))
    rough = load(folder / "LeafSet016_1K-JPG_Roughness.jpg", "L", (1024, 1024))
    rgb = graded(rgb, (84, 104, 42), alpha > 0.5)
    # A stalk's brown in the map's empty bottom-right corner, for the stems.
    rgb[1000:, 1000:] = [0.24, 0.17, 0.1]
    alpha[1000:, 1000:] = 1.0
    rgb = bleed(rgb, alpha)
    save_png(out / "seedling_color.png", rgb, alpha)
    save_jpg(out / "seedling_normal.jpg", normal)
    save_jpg(out / "seedling_orm.jpg", orm(np.ones_like(rough), np.clip(rough, 0.45, 1)))
    columns = [(37, 325), (346, 640), (675, 956)]
    rows = [(35, 467), (573, 966)]
    cells = [
        (x0 / 1024, x1 / 1024, 1 - y1 / 1024, 1 - y0 / 1024) for y0, y1 in rows for x0, x1 in columns
    ]
    stalk = (1004 / 1024, 1020 / 1024, 4 / 1024, 20 / 1024)
    return cells, stalk


def blob(size: int, seed: int) -> np.ndarray:
    """A soft-edged patch shape, 0 to 1, its rim broken up by noise."""
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:size, 0:size] / (size - 1) * 2 - 1
    angle = np.arctan2(y, x)
    radius = np.hypot(x, y)
    edge = 0.8
    for k in range(2, 9):
        edge = edge + rng.uniform(-0.06, 0.06) * np.cos(k * angle + rng.uniform(0, 6.28))
    noise = np.asarray(
        Image.fromarray((rng.random((size // 8, size // 8)) * 255).astype(np.uint8)).resize(
            (size, size), Image.BICUBIC
        ),
        np.float32,
    ) / 255.0
    edge = edge + (noise - 0.5) * 0.18
    return np.clip((edge - radius) / 0.06, 0, 1)


def moss_maps(src: Path, out: Path):
    """Two moss patches side by side: Moss 002's photograph, darkened to a
    shaded cushion moss, inside two noise-edged shapes."""
    folder = src / "Moss002"
    rgb = load(folder / "Moss002_1K-JPG_Color.jpg", size=(1024, 1024))
    normal = load(folder / "Moss002_1K-JPG_NormalGL.jpg", size=(1024, 1024))
    ao = load(folder / "Moss002_1K-JPG_AmbientOcclusion.jpg", "L", (1024, 1024))
    rough = load(folder / "Moss002_1K-JPG_Roughness.jpg", "L", (1024, 1024))
    rgb = graded(rgb, (74, 94, 32))
    # Cushion moss isn't one green: brighter, yellower clumps and darker,
    # browner hollows, in patches a few centimetres across.
    rng = np.random.default_rng(41)
    patches = np.asarray(
        Image.fromarray((rng.random((24, 24)) * 255).astype(np.uint8)).resize(
            (1024, 1024), Image.BICUBIC
        ),
        np.float32,
    )[..., None] / 255.0
    tint = np.concatenate([0.9 + 0.25 * patches, np.ones_like(patches), 1.1 - 0.4 * patches], axis=2)
    rgb = np.clip(rgb * (0.75 + 0.5 * patches) * tint, 0, 1)
    atlas = np.zeros((512, 1024, 3), np.float32)
    alpha = np.zeros((512, 1024), np.float32)
    for half in range(2):
        x = half * 512
        atlas[:, x : x + 512] = rgb[256 * half : 256 * half + 512, x : x + 512]
        shape = blob(512, 7 + half) > 0.5
        seed = np.zeros_like(shape)
        seed[250:262, 250:262] = True
        alpha[:, x : x + 512] = connected_to(shape, seed)
    alpha = np.where(alpha > 0.5, 1.0, 0.0)
    atlas = bleed(atlas, alpha, 8)
    save_png(out / "moss_color.png", atlas, alpha)
    save_jpg(out / "moss_normal.jpg", normal[:512])
    save_jpg(out / "moss_orm.jpg", orm(ao[:512], rough[:512]))
    return [(0.0, 0.5, 0.0, 1.0), (0.5, 1.0, 0.0, 1.0)]


def sorrel_maps(src: Path, out: Path):
    folder = src / "shrub_sorrel_01" / "textures"
    rgb = load(folder / "shrub_sorrel_01_diff_1k.jpg", size=(1024, 1024))
    alpha = load(folder / "alpha_1k.png", "L", (1024, 1024))
    normal = load(folder / "shrub_sorrel_01_nor_gl_1k.jpg", size=(1024, 1024))
    arm = load(folder / "shrub_sorrel_01_arm_1k.jpg", size=(1024, 1024))
    solid = alpha > 0.5
    # Its leaves (not the pink flowers) to a shaded clover green.
    green = solid & (rgb[..., 1] > rgb[..., 0])
    linear = srgb_to_linear(rgb)
    target = srgb_to_linear(np.asarray([78, 102, 40], np.float32) / 255)
    scale = target / np.maximum(linear[green].mean(0), 1e-4)
    rgb = linear_to_srgb(np.where(green[..., None], linear * scale, linear * 0.7))
    rgb = bleed(rgb, alpha)
    save_png(out / "sorrel_color.png", rgb, alpha)
    save_jpg(out / "sorrel_normal.jpg", normal)
    save_jpg(out / "sorrel_orm.jpg", orm(arm[..., 0], arm[..., 1]))


# ---------------------------------------------------------------- Blender


def blender():
    import bpy

    return bpy


def reset():
    bpy = blender()
    bpy.ops.wm.read_factory_settings(use_empty=True)


def image_node(tree, path: Path, non_color: bool):
    bpy = blender()
    node = tree.nodes.new("ShaderNodeTexImage")
    node.image = bpy.data.images.load(str(path))
    if non_color:
        node.image.colorspace_settings.name = "Non-Color"
    return node


def material(name: str, maps: Path, stem: str, extras: dict, cut_out: bool = True):
    """A glTF-ready material from `<stem>_color.png`, `_normal.jpg` and
    `_orm.jpg`, its `extras` (the engine's wind and leaf keys) kept as
    custom properties, which the exporter writes."""
    bpy = blender()
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    tree = mat.node_tree
    bsdf = tree.nodes["Principled BSDF"]
    color = image_node(tree, maps / f"{stem}_color.png", False)
    tree.links.new(color.outputs["Color"], bsdf.inputs["Base Color"])
    if cut_out:
        # A Round between them is how the exporter knows a cut-out
        # (glTF MASK at 0.5) from a blend.
        clip = tree.nodes.new("ShaderNodeMath")
        clip.operation = "ROUND"
        tree.links.new(color.outputs["Alpha"], clip.inputs[0])
        tree.links.new(clip.outputs[0], bsdf.inputs["Alpha"])
        mat.surface_render_method = "DITHERED"
    normal = image_node(tree, maps / f"{stem}_normal.jpg", True)
    normal_map = tree.nodes.new("ShaderNodeNormalMap")
    tree.links.new(normal.outputs["Color"], normal_map.inputs["Color"])
    tree.links.new(normal_map.outputs["Normal"], bsdf.inputs["Normal"])
    packed = image_node(tree, maps / f"{stem}_orm.jpg", True)
    split = tree.nodes.new("ShaderNodeSeparateColor")
    tree.links.new(packed.outputs["Color"], split.inputs["Color"])
    tree.links.new(split.outputs["Green"], bsdf.inputs["Roughness"])
    tree.links.new(split.outputs["Blue"], bsdf.inputs["Metallic"])
    # The exporter finds occlusion in a glTF Settings group's Occlusion.
    group = bpy.data.node_groups.get("glTF Material Output")
    if group is None:
        group = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        group.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    settings = tree.nodes.new("ShaderNodeGroup")
    settings.node_tree = group
    tree.links.new(split.outputs["Red"], settings.inputs["Occlusion"])
    mat.use_backface_culling = False
    for key, value in extras.items():
        mat[key] = value
    return mat


def mesh_object(name: str, vertices, faces, uvs, mat, smooth=True):
    """An object from `vertices` (engine units, Blender's Z up), `faces`
    (lists of corner indices) and `uvs` (one per face corner, flattened)."""
    bpy = blender()
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    layer = mesh.uv_layers.new(name="UVMap")
    for i, uv in enumerate(uvs):
        layer.data[i].uv = uv
    mesh.materials.append(mat)
    for polygon in mesh.polygons:
        polygon.use_smooth = smooth
    mesh.validate()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


class Builder:
    """Gathers one object's corners, faces and UVs."""

    def __init__(self):
        self.vertices, self.faces, self.uvs = [], [], []

    def grid(self, rows, uv_of):
        """A strip of quads from `rows` (lists of points, the same length),
        `uv_of(row, column)` giving each corner's UV."""
        base = len(self.vertices)
        width = len(rows[0])
        for r, row in enumerate(rows):
            self.vertices.extend(row)
        for r in range(len(rows) - 1):
            for c in range(width - 1):
                a = base + r * width + c
                quad = [a, a + 1, a + width + 1, a + width]
                self.faces.append(quad)
                self.uvs.extend(
                    uv_of(r + dr, c + dc) for dr, dc in ((0, 0), (0, 1), (1, 1), (1, 0))
                )

    def add_object(self, name, mat, smooth=True):
        return mesh_object(name, self.vertices, self.faces, self.uvs, mat, smooth)


def vec(x, y, z):
    return (x, y, z)


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def scale(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def frond(builder, rect, length, yaw, rise, droop, roll, segments, rng, base=(0, 0, 0)):
    """One fern frond: a card `length` units long along a curve that leaves
    the crown at `rise` radians above level and bends down by `droop` by
    its tip, folded a little along its midrib, its picture `rect`."""
    u0, u1, v0, v1 = rect
    aspect = (u1 - u0) / (v1 - v0)
    # A touch wider than the picture: the leaflets spread flatter than the
    # scan was photographed, and a frond seen from above reads fuller.
    width = length * aspect * 1.2
    forward = (math.cos(yaw), math.sin(yaw), 0.0)
    side = (-math.sin(yaw), math.cos(yaw), 0.0)
    point = base
    rows = []
    step = length / segments
    for i in range(segments + 1):
        t = i / segments
        angle = rise - droop * t**1.4
        direction = add(scale(forward, math.cos(angle)), (0.0, 0.0, math.sin(angle)))
        # The card's sideways axis tilts with the roll, so fronds aren't all flat.
        tilt = roll * (0.4 + 0.6 * t)
        across = add(scale(side, math.cos(tilt)), (0.0, 0.0, math.sin(tilt)))
        up = (
            direction[1] * across[2] - direction[2] * across[1],
            direction[2] * across[0] - direction[0] * across[2],
            direction[0] * across[1] - direction[1] * across[0],
        )
        half = width / 2
        fold = half * 0.25
        rows.append(
            [
                add(point, scale(across, -half)),
                add(point, scale(up, fold)),
                add(point, scale(across, half)),
            ]
        )
        point = add(point, scale(direction, step))

    def uv_of(r, c):
        t = r / segments
        return (u0 + (u1 - u0) * c / 2, v0 + (v1 - v0) * t)

    builder.grid(rows, uv_of)


def fern(name, maps, rects, size, fronds, seed):
    """A fern's crown: fronds round it, the inner ones shorter and more
    upright, in three levels of detail (fewer fronds and segments each)."""
    mat = material(
        "FernLeaves",
        maps,
        "fern",
        {"axcenity_sway": 0.45, "axcenity_flutter": 0.05, "axcenity_translucency": 0.45},
    )
    objects = []
    for level, (keep, segments) in enumerate([(1.0, 8), (0.65, 4), (0.4, 2)]):
        rng = random.Random(seed)
        builder = Builder()
        count = max(4, round(fronds * keep))
        for i in range(fronds):
            yaw = i / fronds * math.tau + rng.uniform(-0.25, 0.25)
            inner = rng.random()
            length = size * rng.uniform(0.7, 1.0) * (1.0 - 0.3 * inner)
            rise = math.radians(rng.uniform(50, 75) + 12 * inner)
            droop = math.radians(rng.uniform(80, 120) - 40 * inner)
            roll = rng.uniform(-0.5, 0.5)
            rect = rects[rng.randrange(len(rects))]
            if i % round(fronds / count) == 0 or level == 0:
                frond(builder, rect, length, yaw, rise, droop, roll, segments, rng)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def leaf_card(builder, rect, centre, length, yaw, curl, tilt, lift):
    """A leaf lying on the ground: a 2 x 2 card folded along its midrib,
    its ends curled up a little, `lift` above the ground."""
    u0, u1, v0, v1 = rect
    width = length * (v1 - v0) / (u1 - u0)
    along = (math.cos(yaw), math.sin(yaw), 0.0)
    across = (-math.sin(yaw), math.cos(yaw), 0.0)
    rows = []
    for r in range(3):
        a = (r - 1) / 1.0  # -1, 0, 1 along the leaf
        row = []
        for c in range(3):
            b = (c - 1) / 1.0
            height = lift + curl * (a * a) * length * 0.25 + curl * 0.35 * abs(b) * width * 0.3
            height += tilt * a * length * 0.5
            point = add(
                add(centre, scale(along, a * length / 2)),
                scale(across, b * width / 2),
            )
            row.append(add(point, (0.0, 0.0, height)))
        rows.append(row)

    def uv_of(r, c):
        return (u0 + (u1 - u0) * r / 2, v0 + (v1 - v0) * c / 2)

    builder.grid(rows, uv_of)


def litter(name, maps, cells, leaves, radius, seed):
    """A drift of fallen leaves, thickest in its middle, the ones on top
    lying a little higher, in three levels of detail."""
    mat = material("Litter", maps, "litter", {})
    rng = random.Random(seed)
    placed = []
    for i in range(leaves):
        distance = radius * math.sqrt(rng.random()) ** 1.3
        angle = rng.uniform(0, math.tau)
        centre = (distance * math.cos(angle), distance * math.sin(angle), 0.0)
        # Dry oak leaves 7 to 12 cm long.
        length = rng.uniform(0.1, 0.16) * UNITS_PER_METRE
        placed.append(
            dict(
                rect=cells[rng.randrange(len(cells))],
                centre=centre,
                length=length,
                yaw=rng.uniform(0, math.tau),
                curl=rng.uniform(0.1, 0.6),
                tilt=rng.uniform(-0.12, 0.12),
                lift=(0.002 + 0.015 * i / leaves) * UNITS_PER_METRE,
            )
        )
    objects = []
    for level, share in enumerate([1.0, 0.5, 0.25]):
        builder = Builder()
        for i, leaf in enumerate(placed):
            # The far copies keep the top leaves (the last laid).
            if i >= len(placed) * (1 - share):
                leaf_card(builder, **leaf)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat, smooth=True))
    return objects


def moss(name, maps, rect, size, seed):
    """A cushion of moss: a disc lifted into hummocks (clumps a few
    centimetres high, the way cushion moss grows), its rim cut out by the
    map, sunk a little at the edge so it meets the ground."""
    mat = material("Moss", maps, "moss", {})
    u0, u1, v0, v1 = rect
    rng = random.Random(seed)
    half = size / 2
    metre = UNITS_PER_METRE
    clumps = [
        (
            rng.uniform(-0.8, 0.8) * half,
            rng.uniform(-0.8, 0.8) * half,
            rng.uniform(0.04, 0.10) * metre,
            rng.uniform(0.012, 0.035) * metre,
        )
        for _ in range(int(14 * size / metre / 0.7) + 6)
    ]

    def height(x, y):
        d = math.hypot(x, y) / half
        lift = max(0.0, 1 - d * d) * 0.02 * metre
        for cx, cy, radius, top in clumps:
            r = math.hypot(x - cx, y - cy) / radius
            if r < 1:
                lift += top * (1 - r * r) ** 2
        # Sinks at the rim so no edge shows against the ground.
        return lift * min(1.0, (1 - d) * 4) - 0.004 * metre

    objects = []
    for level, cells in enumerate([22, 10, 4]):
        builder = Builder()
        rows = []
        for r in range(cells + 1):
            row = []
            for c in range(cells + 1):
                x = (c / cells - 0.5) * size
                y = (r / cells - 0.5) * size
                row.append((x, y, height(x, y)))
            rows.append(row)

        def uv_of(r, c):
            return (u0 + (u1 - u0) * c / cells, v0 + (v1 - v0) * r / cells)

        builder.grid(rows, uv_of)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def twig_maps(src: Path, out: Path):
    """Bark for the twigs: the tree textures' mossy Bark 016 set, made
    small (a twig is a centimetre across) and graded to the weathered
    grey-brown of dead wood that has lain a winter."""
    trees = HERE.parent / "trees" / "textures"
    color = load(trees / "bark_mossy_color.jpg", size=(512, 512))
    save_png(out / "twig_color.png", graded(color, (112, 98, 80)))
    for kind in ("normal", "orm"):
        image = Image.open(trees / f"bark_mossy_{kind}.jpg").convert("RGB").resize((512, 512), Image.LANCZOS)
        image.save(out / f"twig_{kind}.jpg", quality=90)


def twig(builder, start, yaw, length, radius, sides, segments, rng, bend):
    """One twig lying on the ground: a tapering tube along a gently bent
    line, resting on its own thickness; returns points along it for forks."""
    rows = []
    points = []
    x, y = start
    heading = yaw
    for i in range(segments + 1):
        t = i / segments
        r = radius * (1 - 0.7 * t)
        # Lifted a little in the middle, as a twig rests on the litter.
        z = r + math.sin(t * math.pi) * length * 0.04
        ring = []
        for k in range(sides + 1):
            a = k / sides * math.tau
            ring.append(
                (
                    x - math.sin(heading) * math.cos(a) * r,
                    y + math.cos(heading) * math.cos(a) * r,
                    z + math.sin(a) * r,
                )
            )
        rows.append(ring)
        points.append((x, y, heading, r))
        step = length / segments
        heading += rng.uniform(-bend, bend)
        x += math.cos(heading) * step
        y += math.sin(heading) * step

    def uv_of(row, column):
        return (column / sides * 0.25, row / segments * length / (0.3 * UNITS_PER_METRE))

    builder.grid(rows, uv_of)
    return points


def twigs(name, maps, count, radius, seed):
    """Fallen twigs: thin, crooked, forked once or twice, the size of what
    a broadleaf wood drops every winter (sticks and branches are the Rocks
    and wood pieces')."""
    mat = material("Twig", maps, "twig", {}, cut_out=False)
    metre = UNITS_PER_METRE
    objects = []
    for level, (sides, segments, forks) in enumerate([(6, 6, True), (4, 3, True), (3, 2, False)]):
        rng = random.Random(seed)
        builder = Builder()
        for _ in range(count):
            d = radius * math.sqrt(rng.random())
            a = rng.uniform(0, math.tau)
            length = rng.uniform(0.2, 0.5) * metre
            thick = rng.uniform(0.004, 0.009) * metre
            points = twig(builder, (math.cos(a) * d, math.sin(a) * d), rng.uniform(0, math.tau), length, thick, sides, segments, rng, 0.25)
            for _ in range(rng.choice([1, 1, 2])):
                x, y, heading, r = points[rng.randrange(1, segments)]
                side = rng.choice([-1, 1]) * rng.uniform(0.4, 0.8)
                fork_length = length * rng.uniform(0.25, 0.5)
                if forks:
                    twig(builder, (x, y), heading + side, fork_length, r * 0.8, sides, max(2, segments // 2), rng, 0.3)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def seedling(name, maps, cells, stalk, height, leaves, seed):
    """An oak seedling: a thin stem with young leaves along its top half,
    each on its own short stalk, turning round the stem."""
    mat = material(
        "SeedlingLeaves",
        maps,
        "seedling",
        {"axcenity_sway": 0.7, "axcenity_flutter": 0.04, "axcenity_translucency": 0.5},
    )
    objects = []
    for level, (keep, sides) in enumerate([(1.0, 4), (0.6, 3), (0.4, 3)]):
        rng = random.Random(seed)
        builder = Builder()
        lean = (rng.uniform(-0.08, 0.08), rng.uniform(-0.08, 0.08))
        radius = 0.0025 * UNITS_PER_METRE
        stem_rows = []
        for r in range(3):
            t = r / 2
            centre = (lean[0] * t * height, lean[1] * t * height, t * height)
            ring = []
            for s in range(sides + 1):
                a = s / sides * math.tau
                ring.append(add(centre, (radius * (1 - 0.6 * t) * math.cos(a), radius * (1 - 0.6 * t) * math.sin(a), 0)))
            stem_rows.append(ring)
        su0, su1, sv0, sv1 = stalk
        builder.grid(stem_rows, lambda r, c: (su0 + (su1 - su0) * c / sides, sv0 + (sv1 - sv0) * r / 2))
        count = max(2, round(leaves * keep))
        for i in range(count):
            t = 0.55 + 0.45 * (i + 0.5) / count
            at = (lean[0] * t * height, lean[1] * t * height, t * height)
            yaw = i * 2.4 + rng.uniform(-0.3, 0.3)
            rect = cells[rng.randrange(len(cells))]
            u0, u1, v0, v1 = rect
            length = rng.uniform(0.06, 0.09) * UNITS_PER_METRE * (1.25 - 0.3 * t)
            width = length * (u1 - u0) / (v1 - v0)
            rise = math.radians(rng.uniform(25, 55))
            forward = (math.cos(yaw) * math.cos(rise), math.sin(yaw) * math.cos(rise), math.sin(rise))
            across = (-math.sin(yaw), math.cos(yaw), 0.0)
            rows = []
            for r in range(3):
                f = r / 2
                droop = (0.0, 0.0, -0.25 * length * f * f)
                centre = add(add(at, scale(forward, f * length)), droop)
                rows.append(
                    [
                        add(centre, scale(across, -width / 2)),
                        add(centre, (0, 0, width * 0.12)),
                        add(centre, scale(across, width / 2)),
                    ]
                )
            builder.grid(rows, lambda r, c, rect=rect: (rect[0] + (rect[1] - rect[0]) * c / 2, rect[2] + (rect[3] - rect[2]) * r / 2))
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    return objects


def sorrel(name, src, maps, plants, radius, seed):
    """Wood sorrel: a clump of Shrub Sorrel 01's small plants, turned and
    sized each its own way, the far copies with fewer of them."""
    bpy = blender()
    bpy.ops.import_scene.gltf(filepath=str(src / "shrub_sorrel_01" / "shrub_sorrel_01.gltf"))
    sources = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    for o in sources:
        o.data.transform(o.matrix_world)
        o.matrix_world.identity()
    # Each source plant's foot (the middle of its bottom) to the origin.
    feet = []
    for o in sources:
        xs = [v.co.x for v in o.data.vertices]
        ys = [v.co.y for v in o.data.vertices]
        zs = [v.co.z for v in o.data.vertices]
        feet.append(((min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2, min(zs)))
    mat = material(
        "SorrelLeaves",
        maps,
        "sorrel",
        {"axcenity_sway": 0.6, "axcenity_flutter": 0.03, "axcenity_translucency": 0.5},
    )
    rng = random.Random(seed)
    layout = []
    for i in range(plants):
        distance = radius * math.sqrt(rng.random())
        angle = rng.uniform(0, math.tau)
        layout.append(
            (
                rng.randrange(len(sources)),
                (distance * math.cos(angle), distance * math.sin(angle)),
                rng.uniform(0, math.tau),
                rng.uniform(1.0, 1.6),
            )
        )
    objects = []
    for level, share in enumerate([1.0, 0.5, 0.25]):
        builder = Builder()
        for index, (source, (x, y), yaw, size) in enumerate(layout):
            if index >= max(2, round(plants * share)):
                break
            mesh = sources[source].data
            fx, fy, fz = feet[source]
            c, s = math.cos(yaw), math.sin(yaw)
            base = len(builder.vertices)
            for v in mesh.vertices:
                k = size * UNITS_PER_METRE
                px, py, pz = (v.co.x - fx) * k, (v.co.y - fy) * k, (v.co.z - fz) * k
                builder.vertices.append((x + c * px - s * py, y + s * px + c * py, pz))
            uv = mesh.uv_layers.active.data
            for polygon in mesh.polygons:
                builder.faces.append([base + i for i in polygon.vertices])
                builder.uvs.extend(tuple(uv[li].uv) for li in polygon.loop_indices)
        suffix = "" if level == 0 else f"_LOD{level}"
        objects.append(builder.add_object(f"{name}{suffix}", mat))
    for o in sources:
        bpy.data.objects.remove(o)
    return objects


def export(path: Path):
    bpy = blender()
    for o in bpy.context.scene.objects:
        o.select_set(o.type == "MESH")
    bpy.ops.export_scene.gltf(
        filepath=str(path),
        export_format="GLB",
        use_selection=True,
        export_extras=True,
        export_yup=True,
        export_apply=True,
        export_image_format="AUTO",
    )


def build(src: Path) -> None:
    maps = Path(src) / "baked"
    maps.mkdir(exist_ok=True)
    fronds = fern_maps(src, maps)
    cells = litter_maps(src, maps)
    young, stalk = seedling_maps(src, maps)
    patches = moss_maps(src, maps)
    sorrel_maps(src, maps)
    twig_maps(src, maps)
    # Sizes in metres, made into units.
    models = [
        ("Fern", lambda: fern("Fern", maps, fronds, 0.8 * UNITS_PER_METRE, 24, 3)),
        ("FernSmall", lambda: fern("FernSmall", maps, fronds, 0.45 * UNITS_PER_METRE, 16, 5)),
        ("LeafLitter", lambda: litter("LeafLitter", maps, cells, 130, 0.4 * UNITS_PER_METRE, 11)),
        ("LeafLitterWide", lambda: litter("LeafLitterWide", maps, cells, 260, 0.75 * UNITS_PER_METRE, 13)),
        ("MossPatch", lambda: moss("MossPatch", maps, patches[0], 0.7 * UNITS_PER_METRE, 17)),
        ("MossPatchLarge", lambda: moss("MossPatchLarge", maps, patches[1], 1.2 * UNITS_PER_METRE, 19)),
        ("OakSeedling", lambda: seedling("OakSeedling", maps, young, stalk, 0.22 * UNITS_PER_METRE, 6, 23)),
        ("Twigs", lambda: twigs("Twigs", maps, 7, 0.4 * UNITS_PER_METRE, 31)),
        ("WoodSorrel", lambda: sorrel("WoodSorrel", src, maps, 11, 0.11 * UNITS_PER_METRE, 29)),
    ]
    for name, make in models:
        reset()
        make()
        export(HERE / f"{name}.glb")
        print(f"wrote {name}.glb")


def main() -> None:
    args = sys.argv[1:]
    if args and args[0] == "--fetch":
        folder = Path(args[1])
        folder.mkdir(parents=True, exist_ok=True)
        fetch(folder)
        args = args[1:]
    if len(args) != 1:
        sys.exit(__doc__)
    build(Path(args[0]))


if __name__ == "__main__":
    main()
