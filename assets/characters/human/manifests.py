"""Writes the human base's manifest (`Human.base.json`) from what `build.py`
recorded (`Human.build.json`). Plain Python; `build.py` calls it, and it
runs alone after a change here:

    python -I assets/characters/human/manifests.py [--folder <built folder>]

The schema is `docs/development/character-studio/architecture.md` section 6.
"""

import argparse
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
BASE_ID = "axcenity/human"
ARMATURE = "AxcenityHuman"
# Items that stand in for garments taken out of the library, so a saved
# character that wore one opens wearing the nearest one we still have
# (the item's `replaces`). Of the garments taken out on 2026-12-26 (their
# meshes say AGPL3), the stockings become the high socks; the arm sleeves
# have nothing near enough, and are left out of a saved character, listed
# among its problems.
STOCKINGS = [f"makehuman/stockings-{kind}-{size}" for kind, sizes in (("fishnet", ("large", "medium", "small")), ("white", ("l", "m", "s"))) for size in sizes]
STAND_INS = {
    "makehuman/pants-wool": ["makehuman/cargo-pants"],
    "makehuman/female-casualsuit02-shorts": ["makehuman/jean-shorts"],
    "makehuman/crudehighsocks": STOCKINGS,
}
PARTS_FILE = "HumanParts.glb"
DATA_FILE = "Human.build.json"
MANIFEST = "Human.base.json"
REGIONS_MAP = "HumanRegions.png"
CREDIT = "MakeHuman (makehumancommunity.org), fitted with MPFB; Axcenity Engine contributors"

# (id, label), by map index from 1: the realistic family's regions, so an
# item's `hides` means the same on this body.
REGIONS = [
    ("head", "Head"), ("neck", "Neck"), ("torso", "Torso"), ("waist", "Waist"), ("hips", "Hips"),
    ("upper_arms_top", "Upper arms (top)"), ("upper_arms_low", "Upper arms (low)"),
    ("forearms", "Forearms"), ("hands", "Hands"), ("thighs_top", "Thighs (top)"),
    ("thighs_low", "Thighs (low)"), ("shins_top", "Shins (top)"), ("shins_low", "Shins (low)"),
    ("feet", "Feet"),
]
REGION_INDEX = {name: k + 1 for k, (name, _) in enumerate(REGIONS)}

GROUPS = [
    {"id": "frame", "label": "Frame", "category": "body"},
    {"id": "build", "label": "Build", "category": "body"},
    {"id": "proportions", "label": "Proportions", "category": "body"},
]
# The Skin and Makeup page: the skin choice (`skins.py`).
SKIN_GROUP = {"id": "skin", "label": "Skin", "category": "skin",
              "about": "The photographed skin the body wears."}
# The face's pages, in order (`face.SECTIONS`).
FACE_GROUPS = [
    {"id": "face_shape", "label": "Face shape", "category": "face"},
    {"id": "forehead", "label": "Forehead", "category": "face"},
    {"id": "brows", "label": "Brows", "category": "face"},
    {"id": "eyes", "label": "Eyes", "category": "face"},
    {"id": "nose", "label": "Nose", "category": "face"},
    {"id": "cheeks", "label": "Cheeks", "category": "face"},
    {"id": "lips", "label": "Lips", "category": "face"},
    {"id": "chin", "label": "Chin and jaw", "category": "face"},
    {"id": "ears", "label": "Ears", "category": "face"},
    {"id": "neck", "label": "Neck", "category": "face"},
]
SLOTS = [
    # Every hairstyle is still a draft (`hair.py`), and Randomize draws no
    # draft unless the slot says so: without this a random character is bald.
    {"id": "hair", "label": "Hairstyle", "category": "hair", "empty_label": "Bald", "random_drafts": True},
    # The cut underwear isn't drawn while a top or a bottom is worn over it
    # (`Slot::hidden_by`): it would show round a smaller garment's edges.
    {"id": "underwear_top", "label": "Underwear top", "category": "clothing", "hidden_by": ["top"]},
    {"id": "underwear_bottom", "label": "Underwear", "category": "clothing", "hidden_by": ["bottom"]},
    {"id": "top", "label": "Top", "category": "clothing"},
    {"id": "outerwear", "label": "Outerwear", "category": "clothing"},
    {"id": "bottom", "label": "Bottoms", "category": "clothing"},
    {"id": "shoes", "label": "Shoes", "category": "clothing"},
    {"id": "legwear", "label": "Socks and stockings", "category": "clothing"},
    {"id": "gloves", "label": "Gloves", "category": "clothing"},
    {"id": "headwear", "label": "Headwear", "category": "accessories"},
    {"id": "eyewear", "label": "Glasses", "category": "accessories"},
]
SOCKETS = [
    {"name": "HeadSocket", "bone": "Head"}, {"name": "BackSocket", "bone": "UpperChest"},
    {"name": "HipsSocket", "bone": "Hips"}, {"name": "LeftHandSocket", "bone": "LeftHand"},
    {"name": "RightHandSocket", "bone": "RightHand"}, {"name": "LeftFootSocket", "bone": "LeftFoot"},
    {"name": "RightFootSocket", "bone": "RightFoot"},
]
# The body sliders `anim` applies after the pose (architecture section 6,
# `attributes`), as the realistic family offered them.
PROPORTIONS = [
    ("height", "Height", "BodyHeight", (0.82, 1.13), "quick", "How tall the character stands."),
    ("leg_length", "Leg length", "LegLength", (0.85, 1.125), "detailed", "How long the legs are for the body."),
    ("arm_length", "Arm length", "ArmLength", (0.95, 1.08), "detailed", "How long the arms are for the body."),
    ("shoulder_width", "Shoulder width", "ShoulderWidth", (0.88, 1.12), "detailed", "How wide the shoulders are."),
    ("waist_width", "Waist width", "WaistWidth", (0.8, 1.175), "detailed", "How wide the waist is."),
    ("hip_width", "Hip width", "HipWidth", (0.85, 1.15), "detailed", "How wide the hips are."),
    ("head_size", "Head size", "HeadSize", (0.9, 1.1), "detailed", "How large the head is for the body."),
    ("hand_size", "Hand size", "HandSize", (0.85, 1.15), "advanced", "How large the hands are for the body."),
    ("foot_size", "Foot size", "FootSize", (0.9, 1.15), "advanced", "How large the feet are for the body."),
]
# The lids' placement, which `anim` adds to the eye controls by how open
# each eye is, so blinks still shut (`face_play::LidPlacement`): sliders
# on the Eyes page, as (id, label, attribute, range, level, tooltip).
LIDS = [
    ("upper_lid_height", "Upper lid height", "UpperLidHeight", (-1, 1), "quick",
     "Where the upper lids rest, from heavy to wide open. Blinks still close all the way."),
    ("lower_lid_height", "Lower lid height", "LowerLidHeight", (0, 1), "detailed",
     "How high the lower lids rest, from as built to raised. Blinks still close all the way."),
]
# What a new character starts with away from a slider's own default. The
# hands as MakeHuman models them are large for the body (201 mm from the
# wrist to the middle fingertip at 1.75 m, where an adult's are about
# 190 mm on average), so a new character's start at 0.94. A slider's own
# default stays 1: a description that leaves it out means that, and the
# characters saved before 2026-12-08 keep their hands.
START_VALUES = {"hand_size": 0.94}
MATERIAL_SHADING = {"Skin": "skin", "Eyes": "standard", "Teeth": "standard", "Tongue": "standard",
                    "Brows": "hair", "Lashes": "hair"}
# The values of its shading model a slot offers a person. The skin: its
# tone over whichever photographed skin is drawn, and how it takes light.
# Not the Skin model's `definition`, `softness` and `detail_strength`: they
# need the normal maps MakeHuman's skins don't have.
MATERIAL_VALUES = {
    "Skin": ["melanin", "undertone", "redness", "tint", "roughness_scale", "scatter_scale"],
    # Brows and lashes are painted cards: their colour along the pigment
    # curve, or dyed.
    "Brows": ["melanin", "redness", "dye", "dye_amount", "tint"],
    "Lashes": ["melanin", "redness", "dye", "dye_amount", "tint"],
}
MATERIAL_LABELS = {"Skin": "Skin", "Brows": "Brows", "Lashes": "Lashes"}

# What a new character wears: the boxer briefs cut from the body
# (`underwear.py`; MakeHuman's packs have no men's underwear).
BOXER_BRIEFS = "axcenity/human-boxer-briefs"
BANDEAU = "axcenity/human-bandeau"
# The feminine frame's own (Paul, 2026-11-30: the bandeau and the boxer
# briefs looked strange on her) were briefs and a triangle bralette cut
# from the body; since 2026-12-19 (Paul: the community packs' underwear
# looked better) punkduck's sports bra and briefs (`community_underwear.py`).
# The bandeau, briefs and bralette stay in the library.
BRIEFS = "axcenity/human-briefs"
BRALETTE = "axcenity/human-bralette"
SPORTS_BRA = "makehuman/sports-bra"
SPORTS_BRIEFS = "makehuman/sports-briefs"
MALE_WEARS = [BOXER_BRIEFS]
FEMALE_WEARS = [SPORTS_BRIEFS, SPORTS_BRA]
#: The garments shipped beside the base (the rest are downloaded: README).
SHIPPED = ("male_casualsuit01", "shoes01", "female_casualsuit01", "shoes04")

MASCULINE = {"parameter": "frame", "from": [0, 1], "to": [1, 0]}
FEMININE = {"parameter": "frame", "from": [0, 1], "to": [0, 1]}
UP = {"from": [0, 1], "to": [0, 1]}
DOWN = {"from": [0, -1], "to": [0, 1]}


def corners(shapes, bones=None):
    """The corner drivers of the frame's own muscle, fat and age shapes:
    MakeHuman mixes a target per gender, muscle and weight, so each is
    driven by the product of the sliders it belongs to (section 7). Each
    carries the joints its shape moves (`bones`, from `build.py`'s
    `corner_bones`), so the skin turns about joints that are in it."""
    bones = bones or {}
    out = []
    for frame, factor in (("Masculine", MASCULINE), ("Feminine", FEMININE)):
        for way, span in (("Up", UP), ("Down", DOWN)):
            out.append((f"{frame}_Muscle_{way}", [factor, {"parameter": "muscle", **span}]))
            out.append((f"{frame}_Fat_{way}", [factor, {"parameter": "fat", **span}]))
        for mw, ms in (("Up", UP), ("Down", DOWN)):
            for fw, fs in (("Up", UP), ("Down", DOWN)):
                out.append((f"{frame}_Muscle_{mw}_Fat_{fw}",
                            [factor, {"parameter": "muscle", **ms}, {"parameter": "fat", **fs}]))
        out.append((f"{frame}_Age_Old", [factor, {"parameter": "age", **UP}]))
    return [{"shape": shape, "factors": factors,
             **({"bones": [{"bone": b, "offset": o} for b, o in sorted(bones[shape].items())]}
                if bones.get(shape) else {})}
            for shape, factors in out if shape in shapes]


def base_manifest(data):
    shapes = set(data["shapes"])
    frame = {
        "id": "frame", "label": "Body type", "group": "frame", "range": [0, 1], "level": "quick",
        "about": "The body type the character is built on: male or female.",
        # A slider under the two choices for a frame between them (Paul,
        # 2026-11-25: "Restore the ability to adjust character frame
        # options"): every shape of the frame is driven across the whole
        # range, the garments' copies with them.
        "between": "Masculine to feminine",
        "shapes": [{"shape": "Frame_Feminine"}],
        "bones": [{"bone": bone, "offset": offset} for bone, offset in sorted(data["frame_bones"].items())],
        "choices": [{"value": 0, "label": "Male", "items": MALE_WEARS},
                    {"value": 1, "label": "Female", "items": FEMALE_WEARS}],
    }
    parameters = [
        frame,
        {"id": "muscle", "label": "Muscle", "group": "build", "range": [-1, 1], "level": "quick",
         "about": "How much muscle the whole body carries, from slight to strong."},
        {"id": "fat", "label": "Body fat", "group": "build", "range": [-1, 1], "level": "quick",
         "about": "How much fat the whole body carries, from lean to heavy."},
        # Randomize draws any age (by default it would keep to the middle half
        # of the slider, and so to the middle-aged skins: `skins.AGES`).
        {"id": "age", "label": "Age", "group": "build", "range": [0, 1], "level": "quick", "random": [0, 1],
         "about": "How old the body looks, from a young adult to an old one. The skin ages with it."},
    ]
    for pid, label, attribute, span, level, about in PROPORTIONS:
        parameters.append({"id": pid, "label": label, "group": "proportions", "range": list(span),
                           "default": 1, "level": level, "about": about,
                           "attributes": [{"attribute": attribute, "from": list(span)}]})
    # The bust's size and firmness, MakeHuman's macro controls (`build.SHAPES`).
    for pid, label, stem, level, about in (
            ("bust_size", "Bust size", "Bust_Size", "quick", "The breasts' size, from small to full."),
            ("bust_firmness", "Bust firmness", "Bust_Firmness", "detailed", "How the breasts sit, from soft to firm.")):
        if f"{stem}_Up" in shapes and f"{stem}_Down" in shapes:
            parameters.append({"id": pid, "label": label, "group": "bust", "range": [-1, 1], "level": level,
                               "random": [-0.3, 0.3], "about": about,
                               "shapes": [{"shape": f"{stem}_Down", "from": [0, -1], "to": [0, 1]},
                                          {"shape": f"{stem}_Up", "from": [0, 1]}]})
    face = data.get("face", {})
    # The body's sliders past its build (`body.py`), then the face's: both
    # drive MakeHuman's targets as shapes the same way.
    body = data.get("body", {})
    for spec, section in ([(spec, body) for spec in body.get("parameters", [])]
                          + [(spec, face) for spec in face.get("parameters", [])]):
        low, high = spec.get("low"), spec.get("high")
        p = {"id": spec["id"], "label": spec["label"], "group": spec["group"],
             "range": [-1 if low else 0, 1 if high else 0], "level": spec.get("level", "detailed"),
             "about": spec["about"],
             "random": [-0.3 if low else 0, 0.3 if high else 0]}
        if "mirror" in spec:
            p["mirror"] = spec["mirror"]
        p["shapes"], bones = [], []
        for shape, span in ((low, {"from": [0, -1], "to": [0, 1]}), (high, {"from": [0, 1]})):
            if shape:
                p["shapes"].append({"shape": shape, **span})
                bones += [{"bone": bone, **span, "offset": offset}
                          for bone, offset in sorted(section.get("bones", {}).get(shape, {}).items())]
        if bones:
            p["bones"] = bones
        parameters.append(p)
    for pid, label, attribute, span, level, about in LIDS:
        parameters.append({"id": pid, "label": label, "group": "eyes", "range": list(span),
                           "default": 0, "level": level, "about": about,
                           "attributes": [{"attribute": attribute, "from": list(span)}]})
    # The skin (ADR-0048): one choice a person makes. Which of its skins
    # is drawn follows the body type and the age (`material_maps`).
    skins = data.get("skins", {})
    if skins.get("maps"):
        parameters.append({
            "id": "skin", "label": "Skin", "group": "skin", "level": "quick",
            "range": [skins["choices"][0]["value"], skins["choices"][-1]["value"]],
            "default": skins["default"],
            # Randomize draws the photographed skins, not the painted bodysuit.
            "random": [skins["choices"][0]["value"], skins["last_random"]],
            "about": "The skin the body wears, one of MakeHuman's photographed skins. "
                     "It is the male or the female one with the body type, and the young, "
                     "middle-aged or old one with Age.",
            "choices": [{"value": c["value"], "label": c["label"]} for c in skins["choices"]],
        })
    for p in parameters:
        p["advanced"] = p["level"] == "advanced"
    parts = [f"{ARMATURE}/{name}" for name in data["objects"] if name != "Body"]
    return {
        "format_version": 1,
        "id": BASE_ID,
        "label": "Human",
        # The engine's one family (ADR-0050): benchmarks and presets are
        # named by family.
        "family": "human",
        "model": {"file": PARTS_FILE, "body": f"{ARMATURE}/Body", "parts": parts, "regions_map": REGIONS_MAP},
        "skeleton": {"convention": "humanoid", "height": 1.75, "pose": "a-pose-45",
                     "added_bones": data["added_bones"]},
        "groups": GROUPS + [g for g in body.get("groups", []) + FACE_GROUPS + [SKIN_GROUP]
                            if any(p["group"] == g["id"] for p in parameters)],
        "parameters": parameters,
        "corners": corners(shapes, data.get("corner_bones")),
        "regions": [{"id": rid, "label": label, "map_index": k + 1} for k, (rid, label) in enumerate(REGIONS)],
        "slots": SLOTS,
        "sockets": SOCKETS,
        "materials": [{"name": name, "shading": MATERIAL_SHADING.get(name, "standard"),
                       **({"label": MATERIAL_LABELS[name]} if name in MATERIAL_LABELS else {}),
                       **({"values": MATERIAL_VALUES[name]} if name in MATERIAL_VALUES else {})}
                      for name in sorted(data["materials"])],
        "face": {"profile": "axcenity", "eye_bones": ["LeftEye", "RightEye"], "jaw_bone": "Jaw"},
        "defaults": {"items": MALE_WEARS, "parameters": START_VALUES},
        **({"material_maps": skins["maps"]} if skins.get("maps") else {}),
        **({"features": body.get("features", []) + face.get("features", [])}
           if body.get("features") or face.get("features") else {}),
        **({"handles": face["handles"]} if face.get("handles") else {}),
    }


def write(folder):
    with open(os.path.join(folder, DATA_FILE)) as f:
        data = json.load(f)
    with open(os.path.join(folder, MANIFEST), "w", newline="\n") as f:
        json.dump(base_manifest(data), f, indent=2)
        f.write("\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    write(parser.parse_args().folder)
