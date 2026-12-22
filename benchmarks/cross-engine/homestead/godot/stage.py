#!/usr/bin/env python3
"""Copies the dump's images and data into the Godot project, each image
with the import settings Godot reads it with:

    stage.py <dump folder> <Godot project folder>

In `res://homestead/`: `textures/` (the dump's images), `terrain/` (the
terrain layers' maps) and `data/` (the instances prepare.py wrote, and the
tour's camera). Colour and mask maps are compressed to BC7 (Godot's "high
quality" VRAM compression), normal maps to BC5 (RGTC: Godot keeps a
normal map's red and green and rebuilds blue), all with mipmaps and at
full size: the formats the engine gives the GPU. Run Godot's import
(`godot --headless --import`) after this.
"""
import json
import shutil
import sys
from pathlib import Path

# A texture's import settings; Godot fills in the rest as it imports.
IMPORT = """[remap]

importer="texture"
type="CompressedTexture2D"

[params]

compress/mode=2
compress/high_quality={high_quality}
compress/lossy_quality=0.7
compress/hdr_compression=1
compress/normal_map={normal_map}
compress/channel_pack=0
mipmaps/generate=true
mipmaps/limit=-1
roughness/mode=1
roughness/src_normal=""
process/fix_alpha_border=true
process/premult_alpha=false
process/normal_map_invert_y=false
process/hdr_as_srgb=false
process/hdr_clamp_exposure=false
process/size_limit=0
detect_3d/compress_to=0
"""


def copy(source, target):
    """Copies a file unless the copy is already as new."""
    if not target.exists() or source.stat().st_mtime > target.stat().st_mtime or source.stat().st_size != target.stat().st_size:
        shutil.copyfile(source, target)


def stage_image(source, target, normal):
    copy(source, target)
    # Normal maps: RGTC (BC5) comes from the S3TC/RGTC path, which Godot
    # takes for a normal map when "high quality" (BPTC) is off.
    settings = IMPORT.format(high_quality="false" if normal else "true", normal_map=1 if normal else 2)
    path = target.with_name(target.name + ".import")
    if not path.exists() or "[params]" not in path.read_text() or settings.split("[params]")[1] not in path.read_text():
        path.write_text(settings)


def main():
    dump, project = Path(sys.argv[1]), Path(sys.argv[2])
    root = project / "homestead"
    for folder in ("textures", "terrain", "data"):
        (root / folder).mkdir(parents=True, exist_ok=True)
    scene = json.loads((dump / "scene.json").read_text())
    normals = {t["name"] for t in scene["textures"] if t["usage"] == "normal"}
    for image in sorted((dump / "textures").glob("*.png")):
        stage_image(image, root / "textures" / image.name, image.stem in normals)
    for image in sorted((dump / "terrain").iterdir()):
        if image.suffix in (".jpg", ".png"):
            stage_image(image, root / "terrain" / image.name, image.stem.endswith("_normal"))
    # What the game reads as it starts (import.gd reads the rest from the
    # dump and adds catalog.json).
    copy(dump / "godot" / "instances.f32", root / "data" / "instances.f32")
    # As .txt: Godot imports a .csv as a translation and exports that, not the file.
    copy(dump / "tour.csv", root / "data" / "tour.txt")
    print(f"staged {len(list((root / 'textures').glob('*.png')))} textures and the data in {root}")


if __name__ == "__main__":
    main()
