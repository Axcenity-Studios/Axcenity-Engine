#!/usr/bin/env python3
"""Writes the asset credits in NOTICE, one asset at a time.

NOTICE ships with every editor package and, inside LICENSES.txt, with every
built game (docs/project/licensing.md). Its "Third-party assets" part names
every model, texture, sound, animation and font that comes with the engine
and wasn't made for it from scratch: its author, licence, source and the
files it is. This script writes that part from the assets' own records, so
a credit can't be left out or go stale:

  * fonts: each family's `<Family>-OFL.txt` (its copyright lines), with the
    OFL's full text once at the end;
  * the prototype textures and the tree textures: the
    `LICENSE.txt` and README beside them, and `TREE_MAPS` below;
  * footstep sounds: `assets/sounds/footsteps/sources.json`, file by file;
  * hit sounds: `assets/sounds/hits/sources.json`, file by file;
  * rain recordings: `assets/sounds/rain/sources.json`, file by file;
  * the human character: the character library's catalogue, every item's
    manifest `source` (author, licence, page) and the `CREDITS.md` tables
    (pack), MakeHuman's skins and the body's parts;
  * the starter animations: `assets/characters/human/mocap.py`'s `TAKES`;
  * the starter furniture: `assets/furniture-library/sources.json`, model
    by model, and `FURNITURE_PHOTOS` below;
  * the sample projects: every texture set whose `.texture.json` names a
    `source`, and `SAMPLE_MODELS` below.

It also checks that every asset file under `assets/` is accounted for, either
credited here or known to be the engine's own, and fails on one that isn't:
a new third-party file needs its record (or a line here) before it ships.

Usage (from the repository root):
  python scripts/asset-credits.py           # rewrite NOTICE's asset part
  python scripts/asset-credits.py --check   # fail if NOTICE is out of date

Exit code 1 when NOTICE is out of date (with --check) or an asset file has
no credit.
"""

from __future__ import annotations

import argparse
import ast
import json
import re
import subprocess
import sys
import textwrap
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NOTICE = ROOT / "NOTICE"
ASSETS = ROOT / "assets"
FONTS = ASSETS / "fonts"
CHARACTERS = ASSETS / "characters"
HUMAN = CHARACTERS / "human"
FOOTSTEPS = ASSETS / "sounds" / "footsteps"
HITS = ASSETS / "sounds" / "hits"
RAIN = ASSETS / "sounds" / "rain"
TREES = ASSETS / "trees" / "textures"
GROUND = ASSETS / "terrain" / "textures"
SURFACES = ASSETS / "surfaces"
DEBRIS = ASSETS / "debris" / "textures"
PLANTS = ASSETS / "plants"
IVY = ASSETS / "ivy" / "textures"
HEDGES = ASSETS / "hedges" / "textures"
FINISHES = ASSETS / "finishes"
ARCHITECTURE = ASSETS / "architecture"
FURNITURE = ASSETS / "furniture-library"
ROADS = ASSETS / "roads" / "textures"
RAIL = ASSETS / "rail" / "textures"
VEHICLES = ASSETS / "vehicles" / "textures"
PROTOTYPE = ASSETS / "textures" / "prototype"
SAMPLES = ROOT / "crates" / "samples" / "projects"

START = "Third-party assets"
END = "(End of the third-party assets.)"
WIDTH = 76

CC0 = "CC0 1.0 Universal (https://creativecommons.org/publicdomain/zero/1.0/)"
LICENCES = {
    "CC0-1.0": "CC0 1.0",
    "CC0 1.0": "CC0 1.0",
    "CC-BY-3.0": "CC BY 3.0",
    "CC-BY-4.0": "CC BY 4.0",
}
LICENCE_URLS = {
    "CC0 1.0": "https://creativecommons.org/publicdomain/zero/1.0/",
    "CC BY 3.0": "https://creativecommons.org/licenses/by/3.0/",
    "CC BY 4.0": "https://creativecommons.org/licenses/by/4.0/",
}

# Font families: the name the font calls itself and where it comes from.
FONT_FAMILIES = {
    "Bangers": ("Bangers", "https://github.com/google/fonts/tree/main/ofl/bangers"),
    "BebasNeue": ("Bebas Neue", "https://github.com/google/fonts/tree/main/ofl/bebasneue"),
    "Inter": ("Inter", "https://github.com/rsms/inter"),
    "JetBrainsMono": ("JetBrains Mono", "https://github.com/JetBrains/JetBrainsMono"),
    "Lobster": ("Lobster", "https://github.com/google/fonts/tree/main/ofl/lobster"),
    "Lora": ("Lora", "https://github.com/google/fonts/tree/main/ofl/lora"),
    "Montserrat": ("Montserrat", "https://github.com/JulietaUla/Montserrat"),
    "Nunito": ("Nunito", "https://github.com/google/fonts/tree/main/ofl/nunito"),
    "Oswald": ("Oswald", "https://github.com/google/fonts/tree/main/ofl/oswald"),
    "Overpass": ("Overpass", "https://github.com/google/fonts/tree/main/ofl/overpass"),
    "PlusJakartaSans": (
        "Plus Jakarta Sans",
        "https://github.com/google/fonts/tree/main/ofl/plusjakartasans",
    ),
    "Poppins": ("Poppins", "https://github.com/google/fonts/tree/main/ofl/poppins"),
    "PressStart2P": ("Press Start 2P", "https://github.com/google/fonts/tree/main/ofl/pressstart2p"),
    "Roboto": ("Roboto", "https://github.com/google/fonts/tree/main/ofl/roboto"),
}

# The tree textures (`assets/trees/textures/`, baked by `bake.py`): each
# file's prefix, what it is and the ambientCG sets it is made from (none:
# drawn for the engine).
TREE_MAPS = {
    "bark_oak": ("Oak bark", ["Bark001"]),
    "bark_pine": ("Pine bark", ["Bark014"]),
    "bark_birch": ("Birch bark (made pale and grey)", ["Bark013"]),
    "bark_mossy": ("Mossy bark", ["Bark016"]),
    "bark_smooth": ("Smooth bark", ["Bark003"]),
    "leaves_broad_sprays": ("Broad leaf sprays", ["LeafSet024"]),
    "leaves_small_sprays": ("Small leaf sprays", ["LeafSet024"]),
    "leaves_birch_shoots": ("Birch leaf shoots", ["LeafSet014"]),
    "leaves_oak_shoots": ("Oak leaf shoots", ["LeafSet016"]),
    "leaves_maple_sprays": ("Maple leaf sprays", ["LeafSet027"]),
    "leaves_shrub_shoots": ("Shrub shoots of paired leaves", ["LeafSet024"]),
    "leaves_willow_sprays": ("Willow leaf sprays (narrowed)", ["LeafSet024"]),
    "leaves_autumn_sprays": ("Autumn oak leaf sprays", ["LeafSet030"]),
    "needles_pine": ("Pine needles", []),
    "needles_pine_long": ("Long pine needles", []),
    "needles_spruce": ("Spruce sprays", []),
}

# The terrain ground textures (`assets/terrain/textures/`, baked by
# `bake.py`): each file's prefix, the Poly Haven set it is made from and its
# authors.
GROUND_MAPS = {
    "grass": ("Leafy Grass", "leafy_grass", "Charlotte Baglioni"),
    "dirt": ("Forest Ground 04", "forest_ground_04", "Rob Tuytel, Rico Cilliers"),
    "rock": ("Rock Boulder Dry", "rock_boulder_dry", "Dimitrios Savva, Rico Cilliers"),
    "sand": ("Coast Sand 01", "coast_sand_01", "Rob Tuytel"),
    "snow": ("Snow 02", "snow_02", "Rob Tuytel"),
    "mud": ("Brown Mud 02", "brown_mud_02", "Rob Tuytel"),
    "gravel": ("Gravel Ground 01", "gravel_ground_01", "Rob Tuytel"),
    "leaf_litter": ("Dry Decay Leaves", "dry_decay_leaves", "Amal Kumar"),
    "needle_litter": ("Forest Ground 03", "forrest_ground_03", "Rob Tuytel"),
    "swamp_mud": ("Mud Forest", "mud_forest", "eye-candy.xyz"),
    "dune_sand": ("Sand 02", "sand_02", "Charlotte Baglioni"),
    "forest_moss": ("Forest Ground 01", "forrest_ground_01", "Rob Tuytel"),
    "beach_sand": ("Sand 02", "sand_02", "Charlotte Baglioni"),
    "path_gravel": ("Gravel Floor 02", "gravel_floor_02", "Jenelle van Heerden, Dimitrios Savva"),
    "packed_earth": ("Dirt Floor", "dirt_floor", "eye-candy.xyz"),
    "bark_mulch": ("Wood Chip Path", "wood_chip_path", "Dimitrios Savva"),
}

# The rocks and wood generator's stone and moss photographs
# (`assets/debris/textures/`, baked by `bake.py`): each file's prefix, the
# Poly Haven set and its authors.
DEBRIS_MAPS = {
    "granite": ("Rock 3", "rock_3", "Rob Tuytel"),
    "lichen": ("Mossy Rock", "mossy_rock", "Rob Tuytel"),
    "sandstone": ("Sandstone Cracks", "sandstone_cracks", "Rob Tuytel"),
    "basalt": ("Dark Rock 02", "dark_rock_02", "Amal Kumar"),
    "riverstone": ("Rock Surface", "rock_surface", "Amal Kumar"),
    "moss": ("Moss Wood", "moss_wood", "Rob Tuytel"),
}

# The Poly Haven photo sets the starter furniture's models use
# (`assets/furniture-library/sources.json` names them per model): id,
# title and authors.
FURNITURE_PHOTOS = {
    "oak_veneer_01": ("Oak Veneer 01", "Jenelle van Heerden"),
    "white_oak_veneer": ("White Oak Veneer", "Jenelle van Heerden"),
    "rough_wood": ("Rough Wood", "Rob Tuytel"),
    "fine_grained_wood": ("Fine Grained Wood", "Rob Tuytel"),
    "marble_01": ("Marble 01", "Rob Tuytel"),
    "fabric_pattern_05": ("Fabric Pattern 05", "Rob Tuytel"),
}

# The built-in part materials' photographed maps (`assets/surfaces/`, baked
# by `bake.py`): each file's prefix, the Poly Haven set and its authors.
SURFACE_MAPS = {
    "wood_planks": ("Wood Floor", "wood_floor", "Dimitrios Savva"),
    "wood": ("Oak Veneer 01", "oak_veneer_01", "Jenelle van Heerden"),
    "marble": ("Marble Rock 02", "marble_rock_02", "Amal Kumar"),
    "concrete": ("Brushed Concrete", "brushed_concrete", "Dario Barresi, Dimitrios Savva"),
    "brick": ("Red Brick 03", "red_brick_03", "Rob Tuytel"),
    "fabric": ("Rough Linen", "rough_linen", "colormass, Rico Cilliers"),
    "sand": ("Dense Sand", "dense_sand", "Dimitrios Savva"),
}

# The biomes' ground plants (`assets/plants/`, built by `bake.py`): each
# model and what it is made from, Poly Haven models as (title, id,
# authors) and ambientCG sets by id.
PLANT_MODELS = {
    "OakSeedling": ([], ["LeafSet016"]),
    "LeafLitter": ([], ["LeafSet012"]),
    "LeafLitterWide": ([], ["LeafSet012"]),
    "MossPatch": ([], ["Moss002"]),
    "MossPatchLarge": ([], ["Moss002"]),
    "Twigs": ([], ["Bark016"]),
    "SedgeTuft": ([("Grass Medium 02", "grass_medium_02", "Rico Cilliers")], []),
    "DuneGrass": ([("Grass Medium 02", "grass_medium_02", "Rico Cilliers")], []),
    "DuneScrub": ([("Grass Medium 02", "grass_medium_02", "Rico Cilliers")], []),
    "Cattails": ([("Grass Medium 02", "grass_medium_02", "Rico Cilliers")], []),
    "PineCones": ([], ["Bark014"]),
    # The needle sprays are drawn by the tree textures' script; the stem
    # is the twigs' bark.
    "SpruceSeedling": ([], ["Bark016"]),
    "MossDrift": ([], ["Moss002"]),
    "MossCushion": ([], ["Moss002"]),
    "BarkChips": ([], ["Bark014"]),
    # Drawn by bake.py itself.
    "Duckweed": ([], []),
    "NeedleCarpet": ([], []),
    "WoodSorrel": ([], []),
    "Fern": ([], []),
    "FernSmall": ([], []),
    "Bilberry": ([], []),
    "Dandelion": ([], []),
    "Plantain": ([], []),
    "CloverPatch": ([], []),
    "MeadowGrass": ([], []),
    "SowThistle": ([], []),
    "Lavender": ([], []),
    "Hosta": ([], []),
    "HostaVariegated": ([], []),
    "Geranium": ([], []),
    "TerracottaPot": ([], []),
    "SquarePlanter": ([], []),
    "FountainGrass": ([], []),
}

# The road surface photographs (`assets/roads/textures/`, baked by
# `bake.py`): each file's prefix, the set, its page and its authors.
ROAD_MAPS = {
    "asphalt": ("Asphalt 015 from ambientCG", "https://ambientcg.com/view?id=Asphalt015", "Lennart Demes"),
    "cobblestone": (
        "Cobblestone Floor 03 from Poly Haven",
        "https://polyhaven.com/a/cobblestone_floor_03",
        "Rob Tuytel",
    ),
    "bridge_concrete": (
        "Concrete Wall 008 from Poly Haven",
        "https://polyhaven.com/a/concrete_wall_008",
        "Dario Barresi, Charlotte Baglioni",
    ),
    "weathering_steel": (
        "Rust Coarse 01 from Poly Haven",
        "https://polyhaven.com/a/rust_coarse_01",
        "Dimitrios Savva, Rico Cilliers",
    ),
}

# The railway ballast photograph (`assets/rail/textures/`, baked by its
# `bake.py`): each file's prefix, the set, its page and its authors.
RAIL_MAPS = {
    "ballast": ("Rocks 006 from ambientCG", "https://ambientcg.com/view?id=Rocks006", "Lennart Demes"),
}

# The built-in vehicles' cabin maps (`assets/vehicles/textures/`, baked
# by its `bake.py`): each file's prefix, the set, its page and its authors.
VEHICLE_MAPS = {
    "seat_fabric": ("Fabric 082 A from ambientCG", "https://ambientcg.com/view?id=Fabric082A", "Lennart Demes"),
    "soft_grain": ("Leather 026 from ambientCG", "https://ambientcg.com/view?id=Leather026", "Lennart Demes"),
    "car_carpet": ("Carpet 016 from ambientCG", "https://ambientcg.com/view?id=Carpet016", "Lennart Demes"),
}

# Where a sample texture set's `.texture.json` `source` comes from.
TEXTURE_SOURCES = {
    "ambientcg": ("ambientCG (https://ambientcg.com)", "Lennart Demes", "CC0 1.0"),
}

# Third-party models in the sample projects that have no record of their own.
SAMPLE_MODELS = [
    (
        "crates/samples/projects/pbr/assets/models/DamagedHelmet/DamagedHelmet.glb",
        '"Damaged Helmet" by theblueturtle_ (Cesare Ferronato), from the Khronos '
        "glTF-Sample-Models repository "
        "(https://github.com/KhronosGroup/glTF-Sample-Models/tree/master/2.0/DamagedHelmet), "
        "licensed under Creative Commons Attribution 4.0 International (CC BY 4.0, "
        "https://creativecommons.org/licenses/by/4.0/). Unchanged: the file is the "
        "repository's glTF-Binary copy, byte for byte.",
    ),
]

# The body's parts: MakeHuman system assets (assets/characters/human/build.py).
BODY_PARTS = [
    ("Body", "MakeHuman's base mesh (hm08) and its targets"),
    ("Eyes", "eyes/high-poly"),
    ("Teeth", "teeth/teeth_base"),
    ("Tongue", "tongue/tongue01"),
    ("Brows", "eyebrows/eyebrow008"),
    ("Lashes", "eyelashes/eyelashes01"),
]
MAKEHUMAN_TEAM = "The MakeHuman team (Data Collection AB, Joel Palmius, Jonas Hauquier)"

# Files under assets/ that are the engine's own (made for it, generated by
# its scripts, or not shipped), by path prefix.
OWN = [
    ("assets/branding/", "the engine's logo, supplied by its developer"),
    ("assets/readme/", "the README's pictures (not shipped)"),
    ("assets/characters/benchmarks/", "fit-gate records"),
    ("assets/characters/human/presets/", "presets made for the engine"),
    ("assets/trees/pictures/", "the Tree Studio gallery's species pictures, drawn by the editor's renderer from the built-in trees (test draw_the_shipped_tree_pictures)"),
    ("assets/roofing/", "the roof coverings' maps, generated by its make.py"),
    ("assets/roads/textures/sidewalk_", "the sidewalk concrete's maps, generated by its sidewalk.py"),
    ("assets/roads/textures/curb_", "the curb concrete's maps, generated by its curb.py"),
    ("assets/roads/textures/pavers_", "the brick pavers' maps, generated by its pavers.py"),
    ("assets/roads/textures/road_paint_", "the worn road paint's maps, generated by its road_paint.py"),
    ("assets/roads/textures/ashlar_", "a stone arch bridge's dressed stone maps, generated by its ashlar.py"),
    ("assets/roads/hardware/", "the roadside hardware's galvanized steel maps, generated by its make.py"),
]


class Problems(list):
    def need(self, ok: bool, message: str) -> None:
        if not ok:
            self.append(message)


# Words a line shouldn't break between.
UNBROKEN = ("CC0 1.0", "CC BY 3.0", "CC BY 4.0", "OFL 1.1")


def wrap(text: str, first: str, rest: str) -> str:
    for phrase in UNBROKEN:
        text = text.replace(phrase, phrase.replace(" ", "\0"))
    return textwrap.fill(
        text,
        WIDTH,
        initial_indent=first,
        subsequent_indent=rest,
        break_long_words=False,
        break_on_hyphens=False,
    ).replace("\0", " ")


def fill(text: str, indent: str = "") -> str:
    return wrap(text, indent, indent)


def item(text: str) -> str:
    """One entry of a list: a dash, then the text, wrapped under it."""
    return wrap(text, "- ", "  ")


def heading(title: str) -> list[str]:
    return [title, "-" * len(title)]


def tracked(folder: Path) -> list[str]:
    """The files git tracks under `folder`, relative to the repository."""
    out = subprocess.run(
        ["git", "ls-files", "-z", "--", str(folder.relative_to(ROOT))],
        cwd=ROOT,
        capture_output=True,
        check=True,
    ).stdout.decode("utf-8")
    return sorted(path for path in out.split("\0") if path)


def rel(path: Path) -> str:
    return path.relative_to(ROOT).as_posix()


# ------------------------------------------------------------------ fonts


def ofl_copyright(path: Path) -> list[str]:
    lines = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("This Font Software is licensed"):
            break
        if line.strip():
            lines.append(line.strip())
    return lines


def copyright_sentence(path: Path) -> str:
    """A font's copyright lines as one sentence: "A; B." """
    return "; ".join(line.rstrip(".") for line in ofl_copyright(path)) + "."


def ofl_text() -> str:
    """The SIL Open Font License 1.1, from the first dashed line of Inter's
    licence file to its end."""
    text = (FONTS / "Inter-OFL.txt").read_text(encoding="utf-8")
    start = text.index("-----------------------------------------------------------")
    return text[start:].rstrip() + "\n"


def fonts(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Fonts")
    out.append(
        fill(
            "Built into the editor and the player (the editor's interface and "
            "code fonts, and the fonts game UI can use; assets/fonts/README.md). "
            "Each is licensed under the SIL Open Font License, Version 1.1, whose "
            "full text is at the end of this list; each file also carries its "
            "copyright and licence in its own metadata."
        )
    )
    families: dict[str, list[str]] = defaultdict(list)
    for path in tracked(FONTS):
        name = Path(path).name
        if path.startswith("assets/fonts/axcenity-sans/"):
            families["axcenity-sans"].append(path)
        elif name.endswith((".ttf", ".otf")):
            families[name.split("-")[0]].append(path)
    for key in sorted(families, key=str.lower):
        files = families[key]
        if key == "axcenity-sans":
            licence = FONTS / "axcenity-sans" / "OFL.txt"
            out.append("")
            out.append(
                item(
                    "Axcenity Sans (assets/fonts/axcenity-sans/): the engine's own "
                    "typeface, built from Inter by scripts/fonts/axcenity-sans/build.py. "
                    + copyright_sentence(licence)
                    + " Licence: assets/fonts/axcenity-sans/OFL.txt."
                )
            )
            credited.update(files)
            continue
        licence = FONTS / f"{key}-OFL.txt"
        problems.need(licence.is_file(), f"font family `{key}` has no `{rel(licence)}`")
        problems.need(key in FONT_FAMILIES, f"font family `{key}` isn't in FONT_FAMILIES (scripts/asset-credits.py)")
        if not licence.is_file() or key not in FONT_FAMILIES:
            continue
        label, source = FONT_FAMILIES[key]
        names = ", ".join(Path(f).name for f in files)
        out.append("")
        out.append(
            item(
                f"{label} ({names} in assets/fonts/). "
                + copyright_sentence(licence)
                + f" Source: {source}. Licence: {rel(licence)}."
            )
        )
        credited.update(files)
        credited.add(rel(licence))
    return out


# ---------------------------------------------------------------- textures


def prototype(credited: set[str]) -> list[str]:
    palettes: dict[str, int] = defaultdict(int)
    for path in tracked(PROTOTYPE):
        if path.endswith(".png"):
            palettes[Path(path).parent.name] += 1
            credited.add(path)
    counted = ", ".join(f"{name} ({count})" for name, count in sorted(palettes.items()))
    return heading("Prototype textures") + [
        item(
            "assets/textures/prototype/ (built into the editor's Material tool): "
            "Prototype Textures 1.0 by Kenney (https://www.kenney.nl), unchanged: "
            f"the palettes {counted}, texture_NN.png in each. Licence: {CC0}."
        )
    ]


def ambientcg(asset_id: str) -> str:
    return f"{asset_id} (https://ambientcg.com/a/{asset_id})"


def trees(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Tree textures")
    out.append(
        fill(
            "assets/trees/textures/ (built into the editor's Tree Studio and "
            "written into projects with their trees) are baked by bake.py from "
            "ambientCG's 4K scans by Lennart Demes (https://ambientcg.com): "
            "recoloured to measured albedo, cut into sprays, with ORM maps "
            f"packed from them. Licence of every set: {CC0}."
        )
    )
    used: dict[str, list[str]] = defaultdict(list)
    for path in tracked(TREES):
        name = Path(path).name
        if not name.endswith((".png", ".jpg")):
            continue
        prefix = next(
            (p for p in sorted(TREE_MAPS, key=len, reverse=True) if name.startswith(p + "_") or name.startswith(p + ".")),
            None,
        )
        problems.need(prefix is not None, f"`{path}` has no credit: add its prefix to TREE_MAPS")
        if prefix:
            used[prefix].append(name)
            credited.add(path)
    for prefix, (what, sets) in TREE_MAPS.items():
        if prefix not in used:
            continue
        made = "from " + ", ".join(ambientcg(s) for s in sets) if sets else "drawn for the engine"
        out.append(item(f"{what}: {', '.join(sorted(used[prefix]))}, {made}."))
    return out


# --------------------------------------------------------------- footsteps


def ground(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Terrain ground textures")
    out.append(
        fill(
            "assets/terrain/textures/ (built into the editor's Terrain Studio and "
            "written into projects with the layers that use them) are baked by "
            "bake.py from Poly Haven's 1K maps (https://polyhaven.com): the "
            "colour and OpenGL normal maps, and height, roughness and ambient "
            f"occlusion packed into one. Licence of every set: {CC0}."
        )
    )
    used: dict[str, list[str]] = defaultdict(list)
    for path in tracked(GROUND):
        name = Path(path).name
        if not name.endswith((".png", ".jpg")):
            continue
        prefix = next((p for p in GROUND_MAPS if name.startswith(p + "_")), None)
        problems.need(prefix is not None, f"`{path}` has no credit: add its prefix to GROUND_MAPS")
        if prefix:
            used[prefix].append(name)
            credited.add(path)
    for prefix, (title, set_id, authors) in GROUND_MAPS.items():
        if prefix not in used:
            continue
        out.append(
            item(
                f"{title} by {authors} (https://polyhaven.com/a/{set_id}): "
                f"{', '.join(sorted(used[prefix]))}."
            )
        )
    return out


def surfaces(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Built-in part material textures")
    out.append(
        fill(
            "assets/surfaces/ (built into the engine: the Wood, WoodPlanks, Marble, "
            "Concrete, Brick, Fabric and Sand materials) are baked by bake.py from "
            "Poly Haven's 2K maps (https://polyhaven.com): the colour made grey, the "
            "OpenGL normal map, and roughness and ambient occlusion packed into one. "
            f"Licence of every set: {CC0}."
        )
    )
    used: dict[str, list[str]] = defaultdict(list)
    for path in tracked(SURFACES):
        name = Path(path).name
        if not name.endswith(".jpg"):
            continue
        # The longest prefix first: `wood_planks_` before `wood_`.
        prefix = next(
            (p for p in sorted(SURFACE_MAPS, key=len, reverse=True) if name.startswith(p + "_")),
            None,
        )
        problems.need(prefix is not None, f"`{path}` has no credit: add its prefix to SURFACE_MAPS")
        if prefix:
            used[prefix].append(name)
            credited.add(path)
    for prefix, (title, set_id, authors) in SURFACE_MAPS.items():
        if prefix not in used:
            continue
        out.append(
            item(
                f"{title} by {authors} (https://polyhaven.com/a/{set_id}): "
                f"{', '.join(sorted(used[prefix]))}."
            )
        )
    return out


def roads(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Road surface photographs")
    out.append(
        fill(
            "assets/roads/textures/ (built into the editor and written into a project "
            "with the material file of a road's asphalt or cobblestone surface) are baked by bake.py "
            "from ambientCG's and Poly Haven's 1K maps: the colour, the OpenGL "
            f"normal map, and roughness and ambient occlusion packed into one. Licence: {CC0}."
        )
    )
    used: dict[str, list[str]] = defaultdict(list)
    for path in tracked(ROADS):
        name = Path(path).name
        if not name.endswith(".jpg") or any(path.startswith(own) for own, _ in OWN):
            continue
        prefix = next((p for p in ROAD_MAPS if name.startswith(p + "_")), None)
        problems.need(prefix is not None, f"`{path}` has no credit: add its prefix to ROAD_MAPS")
        if prefix:
            used[prefix].append(name)
            credited.add(path)
    for prefix, (title, set_id, authors) in ROAD_MAPS.items():
        if prefix in used:
            out.append(
                item(
                    f"{title} by {authors} ({set_id}): "
                    f"{', '.join(sorted(used[prefix]))}."
                )
            )
    return out


def rail(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Railway ballast photographs")
    out.append(
        fill(
            "assets/rail/textures/ (built into the editor and written into a project "
            "with the material file of a railway's ballast bed) are baked by bake.py "
            "from ambientCG's 1K maps: the colour, the OpenGL normal map, and "
            f"roughness and ambient occlusion packed into one. Licence: {CC0}."
        )
    )
    used: dict[str, list[str]] = defaultdict(list)
    for path in tracked(RAIL):
        name = Path(path).name
        if not name.endswith(".jpg"):
            continue
        prefix = next((p for p in RAIL_MAPS if name.startswith(p + "_")), None)
        problems.need(prefix is not None, f"`{path}` has no credit: add its prefix to RAIL_MAPS")
        if prefix:
            used[prefix].append(name)
            credited.add(path)
    for prefix, (title, set_id, authors) in RAIL_MAPS.items():
        if prefix in used:
            out.append(
                item(
                    f"{title} by {authors} ({set_id}): "
                    f"{', '.join(sorted(used[prefix]))}."
                )
            )
    return out


def debris(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Rocks and wood photographs")
    out.append(
        fill(
            "assets/debris/textures/ (built into the editor; each generated rock "
            "and stick's own maps are baked from them, with the terrain's sand and "
            "snow and the trees' bark) are baked by bake.py from Poly Haven's 1K "
            "maps (https://polyhaven.com): the colour and OpenGL normal maps, and "
            "height, roughness and ambient occlusion packed into one. Licence of "
            f"every set: {CC0}."
        )
    )
    used: dict[str, list[str]] = defaultdict(list)
    for path in tracked(DEBRIS):
        name = Path(path).name
        if not name.endswith(".jpg"):
            continue
        prefix = next((p for p in DEBRIS_MAPS if name.startswith(p + "_")), None)
        problems.need(prefix is not None, f"`{path}` has no credit: add its prefix to DEBRIS_MAPS")
        if prefix:
            used[prefix].append(name)
            credited.add(path)
    for prefix, (title, set_id, authors) in DEBRIS_MAPS.items():
        if prefix not in used:
            continue
        out.append(
            item(
                f"{title} by {authors} (https://polyhaven.com/a/{set_id}): "
                f"{', '.join(sorted(used[prefix]))}."
            )
        )
    return out


def plants(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Ground plants")
    out.append(
        fill(
            "assets/plants/ (built into the editor's Terrain Studio and written "
            "into projects with the biomes' scatter rules that place them) are "
            "built by bake.py from Poly Haven's 1K models and maps "
            "(https://polyhaven.com) and ambientCG's 1K scans by Lennart Demes "
            "(https://ambientcg.com): fronds, leaves and moss laid out into new "
            f"plants, recoloured to measured albedo. Licence of every source: {CC0}."
        )
    )
    for path in tracked(PLANTS):
        name = Path(path).name
        if not name.endswith(".glb"):
            continue
        stem = name[: -len(".glb")]
        problems.need(stem in PLANT_MODELS, f"`{path}` has no credit: add it to PLANT_MODELS")
        if stem not in PLANT_MODELS:
            continue
        credited.add(path)
        models, sets = PLANT_MODELS[stem]
        sources = [f"{title} by {authors} (https://polyhaven.com/a/{set_id})" for title, set_id, authors in models]
        sources += [ambientcg(s) for s in sets]
        if sources:
            out.append(item(f"{name}: from {', '.join(sources)}."))
        else:
            out.append(item(f"{name}: drawn by bake.py, no third-party source."))
    return out


def ivy(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Ivy leaves")
    out.append(
        fill(
            "assets/ivy/textures/ (built into the editor and written into projects "
            "with the ivy it grows on parts) are laid out by bake.py into one leaf "
            f"atlas from ambientCG's 2K leaf scans by Lennart Demes "
            f"(https://ambientcg.com): mature ivy from {ambientcg('LeafSet017')} and "
            f"young ivy from {ambientcg('LeafSet029')}; the dead ivy's leaves are the "
            f"same scans dried brown. Licence of every source: {CC0}."
        )
    )
    files = [path for path in tracked(IVY) if not path.endswith((".py", ".md", ".txt"))]
    problems.need(not files or len(files) >= 4, "assets/ivy/textures/ is missing some of its maps")
    for path in files:
        credited.add(path)
    if files:
        out.append(item(", ".join(Path(path).name for path in files) + "."))
    return out


def hedges(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Hedge leaves")
    out.append(
        fill(
            "assets/hedges/textures/ (built into the editor and written into projects "
            "with the hedges it makes from blocks) are drawn by bake.py beside them: "
            "the privet, box and yew sprigs and the tiles of each hedge's shaded "
            "inside, leaf by leaf, with no photograph or third-party source "
            "(Axcenity Engine's own)."
        )
    )
    files = [path for path in tracked(HEDGES) if not path.endswith((".py", ".md", ".txt"))]
    problems.need(not files or len(files) >= 18, "assets/hedges/textures/ is missing some of its maps")
    for path in files:
        credited.add(path)
    if files:
        out.append(item(", ".join(Path(path).name for path in files) + "."))
    return out


# The floor plan's wall finishes (assets/finishes/bake.py): each one's
# ambientCG set, or None for the ones the script draws itself.
FINISH_MAPS = {
    "brick": "Bricks101",
    "lap_siding": "WoodSiding009",
    "board_and_batten": "WoodSiding005",
    "fieldstone": "Bricks102",
    "stucco": "Plaster003",
    "concrete": "Concrete017",
    "metal_cladding": "CorrugatedSteel007A",
    "drywall": "PaintedPlaster017",
    "old_brick": "Bricks090",
    "wood_paneling": "WoodFloor040",
    "venetian_plaster": "Plaster005",
    "ashlar": "Bricks038",
    "painted_brick": "Bricks060",
    "adobe": "Plaster006",
    # Drawn by the script over a set's photo: credited to the set.
    "ledgestone": "Rock030",
    "concrete_block": "Concrete017",
    "limewashed_brick": "Bricks101",
    "shiplap": "Wood048",
    "tongue_and_groove": "Wood026",
    "fish_scale_shingles": "Wood048",
    # Timbers from one set, the plaster between them from another.
    "half_timber": ("Wood026", "Plaster003"),
    "logs": "Wood063",
    "wood_shingles": None,
    "subway_tile": None,
    "awning_canvas": None,
    "cathedral_glass": None,
    "floral_wallpaper": None,
    "geometric_wallpaper": None,
    "wainscoting": None,
}


def finishes(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Wall finishes")
    out.append(
        fill(
            "assets/finishes/ (built into the editor and written into a project "
            "when a floor plan uses one) are baked by bake.py: fourteen from "
            "ambientCG's 1K and 2K JPEG photo sets by Lennart Demes "
            "(https://ambientcg.com), the colour, OpenGL normal, roughness and "
            "ambient occlusion maps; the wood shingles, subway tile, awning canvas, "
            "cathedral glass, "
            "both wallpapers and the wainscoting drawn by the script itself; the "
            "concrete's form joints and tie holes, the limewash over the brick, "
            "the ledgestone and concrete block faces, and the wood boards, "
            "shingles, timbers and logs drawn over ambientCG photos (Rock030, "
            "Concrete017, Bricks101, Wood026, Wood048, Wood063, Plaster003). Licence "
            f"of every set: {CC0}."
        )
    )
    used: dict[str, list[str]] = defaultdict(list)
    for path in tracked(FINISHES):
        name = Path(path).name
        if not name.endswith(".jpg"):
            continue
        prefix = next(
            (p for p in sorted(FINISH_MAPS, key=len, reverse=True) if name.startswith(p + "_")),
            None,
        )
        problems.need(prefix is not None, f"`{path}` has no credit: add its prefix to FINISH_MAPS")
        if prefix:
            used[prefix].append(name)
            credited.add(path)
    for prefix, set_id in FINISH_MAPS.items():
        if prefix not in used:
            continue
        sets = (set_id,) if isinstance(set_id, str) else set_id or ()
        source = (
            " and ".join(f"{s} by Lennart Demes (https://ambientcg.com/a/{s})" for s in sets)
            if sets
            else "Drawn by assets/finishes/bake.py (Axcenity Engine's own)"
        )
        out.append(item(f"{source}: {', '.join(sorted(used[prefix]))}."))
    return out


# The editor's architectural materials (assets/architecture/bake.py): each
# one's source as (site, set, authors), or None for the ones the script
# draws itself.
ARCHITECTURE_MAPS = {
    "light_oak_planks": ("polyhaven", "laminate_floor_02", "Dario Barresi, Charlotte Baglioni"),
    "dark_walnut_planks": ("ambientcg", "WoodFloor064", "Lennart Demes"),
    "herringbone_parquet": ("polyhaven", "herringbone_parquet", "Jenelle van Heerden, Sergej Majboroda"),
    "large_porcelain_tile": None,
    "checkerboard_tile": ("ambientcg", "Tiles074", "Lennart Demes"),
    "terracotta_tile": ("polyhaven", "terracotta_floor_tiles", "Dimitrios Savva"),
    "hexagon_mosaic": ("ambientcg", "Tiles071", "Lennart Demes"),
    "travertine_slab": ("ambientcg", "Travertine009", "Lennart Demes"),
    "low_pile_carpet": ("ambientcg", "Carpet016", "Lennart Demes"),
    "loop_carpet": ("ambientcg", "Carpet015", "Lennart Demes"),
    "polished_concrete": None,
    "garage_epoxy": ("polyhaven", "garage_floor", "Jenelle van Heerden"),
    "vinyl_sheet": ("polyhaven", "linoleum_brown", "Rob Tuytel"),
    "painted_satin_wood": ("polyhaven", "white_maple_veneer", "Jenelle van Heerden"),
    "stained_oak": ("polyhaven", "oak_veneer_01", "Jenelle van Heerden"),
    "dark_walnut": ("polyhaven", "american_walnut_veneer", "Jenelle van Heerden"),
    "matte_black_metal": None,
    "brushed_brass": None,
    "brushed_stainless": None,
    "clear_glass": None,
    "frosted_glass": None,
    "honed_quartz": ("ambientcg", "Marble021", "Lennart Demes"),
    "soapstone": ("ambientcg", "Marble016", "Lennart Demes"),
    "terrazzo": ("ambientcg", "Terrazzo005", "Lennart Demes"),
    "butcher_block": ("polyhaven", "white_maple_veneer", "Jenelle van Heerden"),
    "subway_tile": None,
    "deck_boards": ("polyhaven", "wood_floor_deck", "Dimitrios Savva"),
    "stamped_concrete": ("polyhaven", "stone_pathway", "Amal Kumar"),
    "bluestone_flagstone": ("polyhaven", "slate_driveway", "Dimitrios Savva"),
    "brick_pavers": ("polyhaven", "brick_floor_02", "Charlotte Baglioni"),
    "pea_gravel": ("polyhaven", "gravel_floor_02", "Jenelle van Heerden, Dimitrios Savva"),
    "poured_concrete": ("polyhaven", "concrete_wall_006", "Dario Barresi, Charlotte Baglioni"),
    "formed_concrete": ("polyhaven", "concrete_wall_008", "Dario Barresi, Charlotte Baglioni"),
    "honed_granite": ("ambientcg", "Granite002A", "Lennart Demes"),
    "galvanized_steel": None,
    "new_deck_boards": ("polyhaven", "wood_floor_deck", "Dimitrios Savva"),
    "painted_lap_siding": ("polyhaven", "white_maple_veneer", "Jenelle van Heerden"),
    "painted_board_and_batten": ("polyhaven", "white_maple_veneer", "Jenelle van Heerden"),
}


def architecture(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Architectural materials")
    out.append(
        fill(
            "assets/architecture/ (built into the editor and written into a "
            "project when one is picked) are baked by bake.py from Poly Haven's "
            "(https://polyhaven.com) and ambientCG's (https://ambientcg.com) 1K "
            "JPEG photo sets: the colour, OpenGL normal, roughness and ambient "
            "occlusion maps, some brought to a light colour to be tinted; the "
            "large porcelain tile, polished concrete, subway tile, metals and glass drawn by the "
            "script, and "
            "the travertine's joints and the epoxy's flakes drawn over their "
            f"photos. Licence of every set: {CC0}."
        )
    )
    used: dict[str, list[str]] = defaultdict(list)
    for path in tracked(ARCHITECTURE):
        name = Path(path).name
        if not name.endswith(".jpg"):
            continue
        prefix = next(
            (p for p in sorted(ARCHITECTURE_MAPS, key=len, reverse=True) if name.startswith(p + "_")),
            None,
        )
        problems.need(prefix is not None, f"`{path}` has no credit: add its prefix to ARCHITECTURE_MAPS")
        if prefix:
            used[prefix].append(name)
            credited.add(path)
    for prefix, source in ARCHITECTURE_MAPS.items():
        if prefix not in used:
            continue
        if source is None:
            text = "Drawn by assets/architecture/bake.py (Axcenity Engine's own)"
        elif source[0] == "polyhaven":
            text = f"{source[1]} by {source[2]} (https://polyhaven.com/a/{source[1]})"
        else:
            text = f"{source[1]} by {source[2]} (https://ambientcg.com/a/{source[1]})"
        out.append(item(f"{text}: {', '.join(sorted(used[prefix]))}."))
    return out


def furniture(credited: set[str], problems: Problems) -> list[str]:
    models = [path for path in tracked(FURNITURE) if path.endswith(".glb")]
    if not models:
        return []
    out = heading("Starter furniture")
    out.append(
        fill(
            "assets/furniture-library/ (the furniture the editor's Place panel "
            "offers every project) was modelled for Axcenity Engine from scratch "
            "by script; most of its textures are drawn by those scripts too. "
            "These Poly Haven (https://polyhaven.com) photo sets are baked into "
            f"some of its models, each capped at 512 px. Licence of every set: {CC0}."
        )
    )
    sources = json.loads((FURNITURE / "sources.json").read_text(encoding="utf-8"))["models"]
    used: dict[str, list[str]] = defaultdict(list)
    for path in models:
        relative = path.removeprefix(rel(FURNITURE) + "/")
        problems.need(relative in sources, f"`{path}` isn't in assets/furniture-library/sources.json")
        if relative not in sources:
            continue
        credited.add(path)
        for photo in sources[relative]["photos"]:
            problems.need(photo in FURNITURE_PHOTOS, f"`{path}`: add {photo!r} to FURNITURE_PHOTOS")
            used[photo].append(Path(path).stem)
    for photo, (title, authors) in FURNITURE_PHOTOS.items():
        if photo in used:
            pieces = ", ".join(sorted(used[photo]))
            out.append(item(f"{title} by {authors} (https://polyhaven.com/a/{photo}): {pieces}."))
    return out


def vehicles(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Vehicle cabin photographs")
    out.append(
        fill(
            "assets/vehicles/textures/ (built into the editor and written into a "
            "project with a built-in vehicle's model files) are baked by bake.py "
            "from ambientCG's 1K maps: the colour brought to a light grey to be "
            "tinted, the OpenGL normal map, and occlusion, roughness and "
            f"metalness packed into one. Licence: {CC0}."
        )
    )
    used: dict[str, list[str]] = defaultdict(list)
    for path in tracked(VEHICLES):
        name = Path(path).name
        if not name.endswith(".jpg"):
            continue
        prefix = next((p for p in VEHICLE_MAPS if name.startswith(p + "_")), None)
        problems.need(prefix is not None, f"`{path}` has no credit: add its prefix to VEHICLE_MAPS")
        if prefix:
            used[prefix].append(name)
            credited.add(path)
    for prefix, (title, page, authors) in VEHICLE_MAPS.items():
        if prefix in used:
            out.append(item(f"{title} by {authors} ({page}): {', '.join(sorted(used[prefix]))}."))
    return out


def wear_decals(credited: set[str], problems: Problems) -> list[str]:
    out = heading("Wear decals")
    out.append(
        fill(
            "The built-in wear decals (cracks, potholes and patches, worn paint, "
            "rubber, oil, drifts, debris and litter, a dirt trail) are made by "
            "the editor's seeded generator (crates/procedural/src/wear_decals/) "
            "when one is inserted, from photographs credited above: the road's "
            "asphalt, the built-in Concrete and the terrain's gravel, dirt, mud "
            "and sand. No picture of their own is stored in the repository."
        )
    )
    return out


def footsteps(credited: set[str], problems: Problems) -> list[str]:
    sources = json.loads((FOOTSTEPS / "sources.json").read_text(encoding="utf-8"))
    out = heading("Footstep sounds")
    out.append(
        fill(
            "assets/sounds/footsteps/ (built into the editor and the player, "
            "played as builtin:footsteps/...). Every file was trimmed of silence, "
            "mixed to mono 44.1 kHz, matched in loudness, faded out over its "
            "last 15 ms and encoded as Ogg Vorbis (build.sh); "
            "assets/sounds/footsteps/sources.json has each one's mirror commit."
        )
    )
    groups: dict[tuple, list[str]] = defaultdict(list)
    for name, source in sorted(sources.items()):
        key = (source["author"], source["pack"], source["page"], source["licence"])
        groups[key].append(f"{name} ({source['original']})")
    for path in tracked(FOOTSTEPS):
        if path.endswith(".ogg"):
            problems.need(Path(path).name in sources, f"`{path}` isn't in sources.json")
            credited.add(path)
    for (author, pack, page, licence), files in groups.items():
        url = LICENCE_URLS.get(licence, "")
        out.append("")
        out.append(item(f"{author}, {pack} ({page}). Licence: {licence} ({url}). Files: {', '.join(files)}."))
    return out


def hits(credited: set[str], problems: Problems) -> list[str]:
    sources = json.loads((HITS / "sources.json").read_text(encoding="utf-8"))
    out = heading("Hit sounds")
    out.append(
        fill(
            "assets/sounds/hits/ (built into the editor and the player, played "
            "as builtin:hits/... by a Fighter's blows). Every file was trimmed of "
            "silence, mixed to mono 44.1 kHz, low-passed, matched in loudness, "
            "faded out over its last 15 ms and encoded as Ogg Vorbis (build.sh); "
            "assets/sounds/hits/sources.json has each one's mirror commit."
        )
    )
    groups: dict[tuple, list[str]] = defaultdict(list)
    for name, source in sorted(sources.items()):
        key = (source["author"], source["pack"], source["page"], source["licence"])
        groups[key].append(f"{name} ({source['original']})")
    for path in tracked(HITS):
        if path.endswith(".ogg"):
            problems.need(Path(path).name in sources, f"`{path}` isn't in sources.json")
            credited.add(path)
    for (author, pack, page, licence), files in groups.items():
        url = LICENCE_URLS.get(licence, "")
        out.append("")
        out.append(item(f"{author}, {pack} ({page}). Licence: {licence} ({url}). Files: {', '.join(files)}."))
    return out


def rain(credited: set[str], problems: Problems) -> list[str]:
    sources = json.loads((RAIN / "sources.json").read_text(encoding="utf-8"))
    out = heading("Rain recordings")
    out.append(
        fill(
            "assets/sounds/rain/ (built into the editor and the player: rain "
            "heard on hard ground, metal, glass, wood and water). Each file is "
            "a stretch of a Freesound recording's high-quality preview, "
            "high-passed, made to loop, matched in loudness and encoded as Ogg "
            "Vorbis (build.sh); assets/sounds/rain/sources.json has each one's "
            "stretch and changes."
        )
    )
    for path in tracked(RAIN):
        if path.endswith(".ogg"):
            problems.need(Path(path).name in sources, f"`{path}` isn't in sources.json")
            credited.add(path)
    for name, source in sorted(sources.items()):
        url = LICENCE_URLS.get(source["licence"], source.get("licence_url", ""))
        out.append("")
        out.append(
            item(
                f"{name}: \"{source['title']}\" by {source['author']} ({source['page']}). "
                f"Licence: {source['licence']} ({url})."
            )
        )
    return out


# ------------------------------------------------------- human character


def credit_tables() -> dict[str, str]:
    """Item id -> its pack, from the CREDITS.md tables beside the items."""
    packs = {}
    for credits in sorted(HUMAN.glob("*/CREDITS.md")):
        for line in credits.read_text(encoding="utf-8").splitlines():
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            found = re.search(r"\(`([^`]+)`\)", cells[0]) if cells else None
            if found and len(cells) >= 4:
                packs[found.group(1)] = cells[3]
    return packs


def character(credited: set[str], problems: Problems) -> list[str]:
    catalogue = json.loads((CHARACTERS / "catalogue.json").read_text(encoding="utf-8"))
    packs = credit_tables()
    out = heading("Human character (Character Studio and the default humanoid)")
    out.append(
        fill(
            "assets/characters/human/ is the engine's character: its body, the "
            "default humanoid (Humanoid.glb, built into the editor and the "
            "player), and the garments and hairstyles of Character Studio's "
            "library, shipped in every editor package's assets/characters/. It "
            "is made with MPFB (https://static.makehumancommunity.org/mpfb.html), "
            "the MakeHuman Plugin For Blender by Joel Palmius and the MakeHuman "
            "community, licensed GPL-3.0-or-later, used as a tool: no MPFB or "
            "MakeHuman source code is in the engine or in anything built from it."
        )
    )
    out.append("")
    out.append(
        fill(
            "The body (HumanParts.glb, Humanoid.glb, HumanRegions.png) is made "
            "from MakeHuman's (http://www.makehumancommunity.org) base mesh, "
            "targets and system assets, by "
            f"{MAKEHUMAN_TEAM}, released as {CC0}. Subdivided at the toes, "
            "re-rigged to the Axcenity Humanoid skeleton and given a normal map "
            "made by the engine's scripts. Its parts:"
        )
    )
    for part, made_of in BODY_PARTS:
        out.append(item(f"{part}: {made_of}."))
    for name in ("HumanParts.glb", "Humanoid.glb", "HumanRegions.png"):
        credited.add(rel(HUMAN / name))

    skins = [Path(p).name for p in tracked(HUMAN / "skins") if p.endswith(".jpg")]
    out.append("")
    out.append(
        item(
            f"Skins (skins/): MakeHuman's photographed skin textures, from its "
            f"system assets' skins/ folder, by {MAKEHUMAN_TEAM}, {CC0}; "
            f"re-saved as JPEG at most 2048 pixels across by skins.py: {', '.join(skins)}."
        )
    )
    credited.update(rel(HUMAN / "skins" / s) for s in skins)

    out.append("")
    out.append(
        fill(
            "Garments and hairstyles, one by one (the item's id, folder, author, "
            "licence, MakeHuman pack and page). Each was converted for the "
            "Axcenity human by the scripts beside it with MPFB: re-posed, "
            "re-skinned to the Axcenity Humanoid skeleton and given the body's "
            "shapes; its textures are as its author made them unless the entry "
            "says otherwise. The packs: "
            "https://static.makehumancommunity.org/assets/assetpacks.html."
        )
    )
    by_licence: dict[str, int] = defaultdict(int)
    folders = set()
    for entry in catalogue["items"]:
        manifest_path = CHARACTERS / entry["manifest"]
        folder = manifest_path.parent
        folders.add(rel(folder) + "/")
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        source = manifest.get("source") or {}
        author = source.get("author")
        licence = LICENCES.get(source.get("licence", ""))
        problems.need(bool(author), f"`{rel(manifest_path)}` has no source.author")
        problems.need(licence is not None, f"`{rel(manifest_path)}` has an unknown licence {source.get('licence')!r}")
        if not author or licence is None:
            continue
        by_licence[licence] += 1
        where = folder.relative_to(HUMAN).as_posix() + "/"
        if entry["id"].startswith("axcenity/hair-"):
            # Our own hairstyles, made from one of MakeHuman's
            # (`hair_variants.py`): their source names it.
            made_from = author.split("from MakeHuman's ", 1)[-1].split(" (", 1)[0]
            text = (
                f"{entry['label']} ({entry['id']}, {where}): made for the engine by "
                f"hair_variants.py from MakeHuman's {made_from} hairstyle, by "
                f"{MAKEHUMAN_TEAM}. {licence}."
            )
        elif manifest.get("slot") == "beard":
            # Our own facial hair (`beards.py`), grown over the base's skin.
            text = (
                f"{entry['label']} ({entry['id']}, {where}): made for the engine by "
                f"beards.py over the skin of MakeHuman's base mesh, by {MAKEHUMAN_TEAM}. {licence}."
            )
        elif entry["id"].startswith("axcenity/"):
            text = (
                f"{entry['label']} ({entry['id']}, {where}): cut from MakeHuman's "
                f"base mesh for the engine by underwear.py. {licence}."
            )
        else:
            pack = packs.get(entry["id"])
            problems.need(pack is not None, f"`{entry['id']}` isn't in a CREDITS.md table")
            text = f"{entry['label']} ({entry['id']}, {where}): by {author}. {licence}"
            if licence != "CC0 1.0":
                text += f" ({LICENCE_URLS[licence]})"
            text += f". Pack {pack}. {source.get('url', 'http://www.makehumancommunity.org')}"
            if entry["id"] in ("makehuman/sports-bra", "makehuman/sports-briefs"):
                text += (
                    ". Changed: converted as above by community_underwear.py, and "
                    "the maker's printed name and logo painted out of its colour map"
                )
            text += "."
        out.append(item(text))
    licences = "; ".join(f"{count} {name}" for name, count in sorted(by_licence.items()))
    out.append("")
    out.append(
        fill(
            f"({licences}. A CC BY item may be shipped in a game as long as its "
            "credit goes with it: a game that wears one should credit its author "
            "as above.)"
        )
    )

    for path in tracked(HUMAN):
        if any(path.startswith(f) for f in folders):
            credited.add(path)

    out.append("")
    out.extend(animations(credited))
    return out


def animations(credited: set[str]) -> list[str]:
    tree = ast.parse((HUMAN / "mocap.py").read_text(encoding="utf-8"))
    takes = None
    for node in tree.body:
        target = node.targets[0] if isinstance(node, ast.Assign) else getattr(node, "target", None)
        if getattr(target, "id", None) == "TAKES":
            takes = ast.literal_eval(node.value)
    if takes is None:
        raise SystemExit("assets/characters/human/mocap.py has no TAKES")
    out = heading("Starter animations")
    out.append(
        fill(
            f"assets/characters/human/HumanoidAnimations.glb (built into the "
            f"editor and the player) holds {len(takes)} animations from the "
            "Universal Animation Library and the Universal Animation Library 2 "
            "(Standard) by Quaternius (https://quaternius.com), released as "
            f"{CC0}. They were brought onto the Axcenity Humanoid skeleton by "
            "mocap.py and renamed. Each is listed as its name here, then its "
            "name in the library:"
        )
    )
    for pack, library in ((1, "Universal Animation Library"), (2, "Universal Animation Library 2")):
        names = [f"{name} ({theirs})" for name, of_pack, theirs, _ in takes if of_pack == pack]
        if names:
            out.append(item(f"{library}: {', '.join(names)}."))
    credited.add(rel(HUMAN / "HumanoidAnimations.glb"))
    return out


# ----------------------------------------------------------------- samples


def samples(problems: Problems) -> list[str]:
    out = heading("Sample projects")
    out.append(
        fill(
            "crates/samples/projects/ (the samples Learn and the Documentation "
            "open are in every editor package's samples/). Everything in them "
            "is made for the engine or generated by its tests and scripts, "
            "except:"
        )
    )
    for path, text in SAMPLE_MODELS:
        problems.need((ROOT / path).is_file(), f"`{path}` (SAMPLE_MODELS) doesn't exist")
        out.append(item(f"{path} is {text}"))
    sets: dict[str, list[str]] = defaultdict(list)
    for path in tracked(SAMPLES):
        if not path.endswith(".texture.json"):
            continue
        record = json.loads((ROOT / path).read_text(encoding="utf-8"))
        source = record.get("source")
        if not source:
            continue
        problems.need(source in TEXTURE_SOURCES, f"`{path}`: unknown texture source {source!r}")
        if source in TEXTURE_SOURCES:
            sets[(source, record.get("assetId"), record.get("link"))].append(str(Path(path).parent.as_posix()) + "/")
    for (source, asset_id, link), folders in sorted(sets.items()):
        site, author, licence = TEXTURE_SOURCES[source]
        out.append(
            item(
                f"{', '.join(sorted(folders))}: {asset_id} ({link}) by {author}, "
                f"from {site}, its JPG maps unchanged. Licence: {licence} "
                f"({LICENCE_URLS[licence]})."
            )
        )
    return out


# -------------------------------------------------------------------- check


def unaccounted(credited: set[str]) -> list[str]:
    """Asset files under assets/ that are neither credited nor the engine's
    own (scripts, records, licences and docs aren't assets)."""
    data = (".py", ".md", ".sh", ".txt", ".json")
    missing = []
    for path in tracked(ASSETS):
        if path in credited or path.endswith(data):
            continue
        if any(path.startswith(prefix) for prefix, _ in OWN):
            continue
        missing.append(path)
    return missing


def generate() -> tuple[str, Problems]:
    problems = Problems()
    credited: set[str] = set()
    blocks = [
        fonts(credited, problems),
        prototype(credited),
        trees(credited, problems),
        ground(credited, problems),
        surfaces(credited, problems),
        debris(credited, problems),
        plants(credited, problems),
        ivy(credited, problems),
        hedges(credited, problems),
        finishes(credited, problems),
        architecture(credited, problems),
        furniture(credited, problems),
        wear_decals(credited, problems),
        roads(credited, problems),
        rail(credited, problems),
        vehicles(credited, problems),
        footsteps(credited, problems),
        hits(credited, problems),
        rain(credited, problems),
        character(credited, problems),
        samples(problems),
    ]
    for path in unaccounted(credited):
        problems.append(f"`{path}` has no credit: give it a record or a line in scripts/asset-credits.py")
    intro = [
        START,
        "=" * len(START),
        fill(
            "Every model, texture, sound, animation and font that comes with "
            "Axcenity Engine (built into its programs, in the editor packages' "
            "character library or in the sample projects) and wasn't made for "
            "it from scratch: its author, licence, source and files. CC0 asks "
            "for no credit; it is given all the same, with thanks. "
            "scripts/asset-credits.py writes this part from the assets' own "
            "records: don't edit it by hand."
        ),
    ]
    parts = ["\n".join(intro)] + ["\n".join(block) for block in blocks]
    parts.append("SIL Open Font License 1.1 (the fonts above)\n" + "-" * 43 + "\n" + ofl_text().rstrip())
    return "\n\n".join(parts) + "\n\n" + END + "\n", problems


def spliced(notice: str, credits: str) -> str:
    start = notice.find("\n" + START + "\n")
    end = notice.find(END)
    if start < 0 or end < 0:
        raise SystemExit(f"NOTICE has no `{START}` heading or `{END}` line to write between")
    return notice[: start + 1] + credits + notice[end + len(END) + 1 :]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="fail if NOTICE is out of date; change nothing")
    args = parser.parse_args()

    credits, problems = generate()
    for problem in problems:
        print(f"error: {problem}", file=sys.stderr)
    notice = NOTICE.read_text(encoding="utf-8")
    wanted = spliced(notice, credits)
    if args.check:
        if wanted != notice:
            print("error: NOTICE's asset credits are out of date: run python scripts/asset-credits.py", file=sys.stderr)
            return 1
    elif wanted != notice:
        NOTICE.write_text(wanted, encoding="utf-8", newline="\n")
        print("NOTICE: asset credits rewritten")
    else:
        print("NOTICE: asset credits are current")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
