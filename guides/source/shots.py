"""Converts the guide_snapshots test's PNGs to the guides' WebP images.

    python3 guides/source/shots.py <AXCENITY_SNAPSHOTS folder> guides/images
"""

import sys
from pathlib import Path

from PIL import Image

# guide-<test name>.png -> images/<guide>/<shot>.webp
SHOTS = {
    "scripting-open": "scripting/script-tab",
    "scripting-object-scripts": "scripting/object-scripts",
    "blocks-blocks": "visual-scripting/blocks",
    "blocks-graph": "visual-scripting/graph",
    "animation-empty": "animation/empty",
    "animation-keyed": "animation/keyed",
    "animation-curves": "animation/curves",
    "animation-state-machine": "state-machines/graph",
    "animation-humanoid": "rigging-and-ik/humanoid",
    "rigging-bones": "rigging-and-ik/bones",
    "rigging-weights": "rigging-and-ik/weights",
    "sequencer-open": "sequencer-and-film/sequencer",
    "sequencer-camera": "sequencer-and-film/camera",
    "sequencer-look-through": "sequencer-and-film/look-through",
    "sequencer-movie": "sequencer-and-film/render-movie",
    "materials-part": "materials/part",
    "materials-tab": "materials/material-tab",
    "materials-graph": "materials/graph",
    "ui-design": "ui-designer/design",
    "ui-components": "ui-designer/components",
    "ui-event-graph": "ui-designer/event-graph",
    "terrain-sculpt": "terrain/sculpt",
    "terrain-materials": "terrain/materials",
    "terrain-generate": "terrain/generate",
    "terrain-scatter": "terrain/scatter",
    "character-studio": "character-studio/workspace",
    "collaborate-panel": "collaborate/panel",
    "collaborate-board": "collaborate/board",
    "weathering-house": "weathering-and-breakage/house",
    "weathering-age": "weathering-and-breakage/age",
    "weathering-new": "weathering-and-breakage/new",
    "weathering-icicles": "weathering-and-breakage/icicles",
    "weathering-breakable": "weathering-and-breakage/breakable",
    "weathering-broken": "weathering-and-breakage/broken",
}


def main():
    src, out = Path(sys.argv[1]), Path(sys.argv[2])
    for test, image in SHOTS.items():
        png = src / f"guide-{test}.png"
        if not png.exists():
            continue
        webp = out / f"{image}.webp"
        webp.parent.mkdir(parents=True, exist_ok=True)
        Image.open(png).convert("RGB").save(webp, "WEBP", quality=85, method=6)
        print(f"{png.name} -> {webp}")


if __name__ == "__main__":
    main()
