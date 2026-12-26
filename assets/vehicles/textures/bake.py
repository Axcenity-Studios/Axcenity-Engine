#!/usr/bin/env python3
"""Makes the built-in vehicles' cabin maps (README.md) from ambientCG's
CC0 1K JPEG photo sets, with the architectural materials' helpers
(assets/architecture/bake.py): each a light, even grey for its material's
colour to tint, one copy covering the real width the table gives.

  <name>_color.jpg     the pattern in light grey (sRGB)
  <name>_normal.jpg    the OpenGL normal map (green up)
  <name>_orm.jpg       glTF's order: ambient occlusion in red, roughness
                       in green, metalness in blue (linear), so a model
                       file names it as both its occlusion and its
                       metal-roughness texture

    python3 -I assets/vehicles/textures/bake.py --fetch <empty download folder>

After a change, rerun `python3 scripts/asset-credits.py`.
"""

import importlib.util
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("architecture_bake", HERE.parents[1] / "architecture" / "bake.py")
bake = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bake)

# Our name -> (ambientCG set, metres one copy covers, how much of its broad
# patches to take out, the grey it's brought to (linear), its average
# roughness, how much of its bumps to keep, how much of its pattern's
# light and dark to keep).
SETS = {
    "seat_fabric": ("Fabric082A", 0.25, 0.95, (0.62, 0.62, 0.62), 0.92, 1.0, 1.0),
    "soft_grain": ("Leather026", 0.35, 0.95, (0.62, 0.62, 0.62), 0.6, 0.7, 0.3),
    "car_carpet": ("Carpet016", 0.6, 0.95, (0.62, 0.62, 0.62), 0.97, 1.0, 1.0),
}


def one(name: str, folder: Path) -> None:
    sid, _metres, flatten, target, rough_mean, bumps, contrast = SETS[name]
    color = bake.evened(bake.read(bake.find(folder, sid, "Color")), flatten, target)
    mean = color.reshape(-1, 3).mean(axis=0)
    color = mean + contrast * (color - mean)
    normal = bake.read(bake.find(folder, sid, "NormalGL"))
    if bumps != 1.0:
        n = normal * 2 - 1
        n[..., 0:2] *= bumps
        normal = (n / np.linalg.norm(n, axis=-1, keepdims=True) + 1) / 2
    rough = bake.read(bake.find(folder, sid, "Roughness"), "L")
    ao_path = bake.find(folder, sid, "AmbientOcclusion")
    ao = bake.read(ao_path, "L") if ao_path else np.ones((bake.SIZE, bake.SIZE), np.float32)
    bake.save(bake.to_srgb(color), HERE / f"{name}_color.jpg")
    bake.save(normal, HERE / f"{name}_normal.jpg")
    rough_ao_metal = bake.packed(rough, rough_mean, ao, 0.0)
    bake.save(rough_ao_metal[..., [1, 0, 2]], HERE / f"{name}_orm.jpg")


def main() -> None:
    args = sys.argv[1:]
    if len(args) != 2 or args[0] != "--fetch":
        sys.exit(__doc__)
    folder = Path(args[1])
    bake.PHOTOS = {name: (f"ambientcg:{sid}",) for name, (sid, *_) in SETS.items()}
    bake.fetch(folder)
    for name in SETS:
        one(name, folder)
        print("made", name)


if __name__ == "__main__":
    main()
