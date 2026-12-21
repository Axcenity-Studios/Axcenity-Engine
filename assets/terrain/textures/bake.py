#!/usr/bin/env python3
"""Makes the Terrain Studio's built-in ground textures from Poly Haven's CC0
sets (see README.md). For each set it writes three 1024 x 1024 JPEGs:

  <name>_color.jpg              the colour map (sRGB)
  <name>_normal.jpg             the OpenGL normal map
  <name>_height_rough_ao.jpg    height in red, roughness in green, ambient
                                occlusion in blue (linear)

    python3 assets/terrain/textures/bake.py <download folder>

The download folder holds each set's 1k JPEGs as Poly Haven names them
(<set>_diff_1k.jpg, <set>_nor_gl_1k.jpg, <set>_rough_1k.jpg, <set>_ao_1k.jpg,
<set>_disp_1k.jpg); with --fetch it downloads them there first.
"""

import json
import sys
import urllib.request
from pathlib import Path

from PIL import Image

# Our name -> Poly Haven set.
SETS = {
    "grass": "leafy_grass",
    "dirt": "forest_ground_04",
    "rock": "rock_boulder_dry",
    "sand": "coast_sand_01",
    "snow": "snow_02",
    "mud": "brown_mud_02",
    "gravel": "gravel_ground_01",
}
# Poly Haven's file kinds -> the suffix of the file it names.
KINDS = {"Diffuse": "diff", "nor_gl": "nor_gl", "Rough": "rough", "AO": "ao", "Displacement": "disp"}
SIZE = 1024
AGENT = {"User-Agent": "axcenity-terrain-bake/1.0"}


def fetch(folder: Path) -> None:
    for set_id in SETS.values():
        request = urllib.request.Request(f"https://api.polyhaven.com/files/{set_id}", headers=AGENT)
        files = json.load(urllib.request.urlopen(request))
        for kind, suffix in KINDS.items():
            url = files[kind]["1k"]["jpg"]["url"]
            target = folder / f"{set_id}_{suffix}_1k.jpg"
            if not target.exists():
                data = urllib.request.urlopen(urllib.request.Request(url, headers=AGENT)).read()
                target.write_bytes(data)


def load(folder: Path, set_id: str, suffix: str, mode: str) -> Image.Image:
    image = Image.open(folder / f"{set_id}_{suffix}_1k.jpg").convert(mode)
    return image.resize((SIZE, SIZE), Image.LANCZOS) if image.size != (SIZE, SIZE) else image


def bake(folder: Path, out: Path) -> None:
    for name, set_id in SETS.items():
        load(folder, set_id, "diff", "RGB").save(out / f"{name}_color.jpg", quality=90)
        load(folder, set_id, "nor_gl", "RGB").save(out / f"{name}_normal.jpg", quality=92)
        packed = Image.merge(
            "RGB",
            (
                load(folder, set_id, "disp", "L"),
                load(folder, set_id, "rough", "L"),
                load(folder, set_id, "ao", "L"),
            ),
        )
        packed.save(out / f"{name}_height_rough_ao.jpg", quality=92)


def main() -> None:
    args = [arg for arg in sys.argv[1:] if arg != "--fetch"]
    if len(args) != 1:
        sys.exit(__doc__)
    folder = Path(args[0])
    folder.mkdir(parents=True, exist_ok=True)
    if "--fetch" in sys.argv:
        fetch(folder)
    bake(folder, Path(__file__).resolve().parent)


if __name__ == "__main__":
    main()
