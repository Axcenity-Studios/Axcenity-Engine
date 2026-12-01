"""The human base's body beyond its build: MakeHuman's own body sliders
(its `target.json` sections for the torso, bust, stomach, hips, arms,
hands, legs and feet) as identity parameters, each driving its pair of
opposite targets as shapes, mirrored where the part is paired; and what a
person can point at on the body (Paul, 2026-11-30: "I can only select
facial anatomy unlike in other character builders where I can select
almost every aspect of the character").

Only the sliders in `SLIDERS` are taken, each with a name written by hand.
Left out: the ones that move the body's parts along or about their bones
(MakeHuman's lengths, `trans` and the knees' valgus), which the
proportion sliders already do by the bones (`manifests.PROPORTIONS`) and
which a shape turned as it is (`build.Build.shape_moves`) would bend at
the joints, and the genitals. The bust's size and firmness are MakeHuman
macro controls, made as body shapes in `build.SHAPES`.

Plain Python and NumPy.
"""

import json
import os

import numpy as np

import face

Q, D, A = "quick", "detailed", "advanced"

#: The body's pages, in order: (group ID, label, a sentence).
GROUPS = (
    ("torso", "Torso", "The chest, back and waist."),
    ("bust", "Bust", "The breasts' size, shape and place."),
    ("stomach", "Stomach", "The belly and the navel."),
    ("hips", "Hips and seat", "The hips' curve and the buttocks."),
    ("arms", "Arms", "Each arm's muscle and fat."),
    ("hands", "Hands", "The fingers and the wrists."),
    ("legs", "Legs", "Each leg's muscle and fat."),
    ("feet", "Feet", "Each foot's width, length and ankle."),
)

#: (MakeHuman's section, its slider, group, ID, label, low end, high end,
#: level), in page order. A paired slider (one per side in MakeHuman) is
#: two parameters, `<ID>_left` and `<ID>_right`, labelled with the side
#: first; with it a label is at most 22 characters (the panel's width,
#: `shipped_library.rs` checks).
SLIDERS = (
    ("torso", "torso-scale-horiz-decr-incr", "torso", "torso_width", "Torso width", "narrow", "wide", Q),
    ("torso", "torso-scale-depth-decr-incr", "torso", "torso_depth", "Torso depth", "flat", "deep", D),
    ("torso", "torso-vshape-decr-incr", "torso", "torso_taper", "Torso taper", "straight", "V-shaped", D),
    ("torso", "torso-muscle-pectoral-decr-incr", "torso", "chest_muscle", "Chest muscle", "slight", "strong", Q),
    ("torso", "torso-muscle-dorsi-decr-incr", "torso", "back_muscle", "Back muscle", "slight", "broad", D),
    ("torso", "measure-bust-circ-decr-incr", "torso", "chest_girth", "Chest girth", "smaller", "larger", D),
    ("torso", "measure-underbust-circ-decr-incr", "torso", "ribcage", "Ribcage", "narrow", "wide", A),
    ("torso", "measure-waist-circ-decr-incr", "torso", "waist", "Waist", "slim", "thick", Q),
    ("breast", "breast-trans-down-up", "bust", "bust_height", "Bust height", "lower", "higher", D),
    ("breast", "breast-dist-decr-incr", "bust", "bust_spacing", "Bust spacing", "closer", "wider apart", D),
    ("breast", "breast-volume-vert-down-up", "bust", "bust_fullness", "Bust fullness", "fuller below",
     "fuller above", D),
    ("breast", "breast-point-decr-incr", "bust", "bust_projection", "Bust projection", "flatter", "more pointed", A),
    ("breast", "nipple-size-decr-incr", "bust", "nipple_size", "Nipple size", "smaller", "larger", A),
    ("breast", "nipple-point-decr-incr", "bust", "nipple_projection", "Nipple projection", "flatter", "more raised",
     A),
    ("stomach", "stomach-pregnant-decr-incr", "stomach", "belly", "Belly", "flat", "round", Q),
    ("stomach", "stomach-tone-decr-incr", "stomach", "stomach_tone", "Stomach tone", "soft", "toned", D),
    ("stomach", "stomach-navel-in-out", "stomach", "navel_depth", "Navel depth", "in", "out", A),
    ("stomach", "stomach-navel-down-up", "stomach", "navel_height", "Navel height", "lower", "higher", A),
    ("hip", "hip-scale-horiz-decr-incr", "hips", "hip_curve", "Hip curve", "straight", "curvy", Q),
    ("hip", "hip-scale-depth-decr-incr", "hips", "hip_depth", "Hip depth", "flat", "deep", D),
    ("torso", "measure-hips-circ-decr-incr", "hips", "hip_girth", "Hip girth", "smaller", "larger", D),
    ("buttocks", "buttocks-volume-decr-incr", "hips", "seat", "Seat", "flat", "full", Q),
    ("hip", "hip-waist-down-up", "hips", "waistline", "Waistline", "lower", "higher", A),
    ("arms", "upperarm-muscle-decr-incr", "arms", "upper_arm_muscle", "upper arm muscle", "slight", "strong", Q),
    ("arms", "upperarm-shoulder-muscle-decr-incr", "arms", "shoulder_muscle", "shoulder muscle", "slight",
     "strong", Q),
    ("arms", "upperarm-fat-decr-incr", "arms", "upper_arm_fat", "upper arm fat", "lean", "soft", D),
    ("arms", "lowerarm-muscle-decr-incr", "arms", "forearm_muscle", "forearm muscle", "slight", "strong", D),
    ("arms", "lowerarm-fat-decr-incr", "arms", "forearm_fat", "forearm fat", "lean", "soft", D),
    ("arms", "measure-upperarm-circ-decr-incr", "arms", "upper_arm_girth", "Upper arm girth", "thinner", "thicker",
     D),
    ("arms", "upperarm-scale-horiz-decr-incr", "arms", "upper_arm_width", "upper arm width", "narrow", "wide", A),
    ("arms", "upperarm-scale-depth-decr-incr", "arms", "upper_arm_depth", "upper arm depth", "flat", "deep", A),
    ("arms", "lowerarm-scale-horiz-decr-incr", "arms", "forearm_width", "forearm width", "narrow", "wide", A),
    ("arms", "lowerarm-scale-depth-decr-incr", "arms", "forearm_depth", "forearm depth", "flat", "deep", A),
    ("hands", "hand-fingers-length-decr-incr", "hands", "finger_length", "finger length", "shorter", "longer", D),
    ("hands", "hand-fingers-diameter-decr-incr", "hands", "finger_width", "finger width", "slender", "thick", D),
    ("hands", "hand-fingers-distance-decr-incr", "hands", "finger_spread", "finger spread", "closer", "apart", A),
    ("hands", "measure-wrist-circ-decr-incr", "hands", "wrist_girth", "Wrist girth", "thinner", "thicker", D),
    ("legs", "upperleg-muscle-decr-incr", "legs", "thigh_muscle", "thigh muscle", "slight", "strong", Q),
    ("legs", "upperleg-fat-decr-incr", "legs", "thigh_fat", "thigh fat", "lean", "soft", D),
    ("legs", "lowerleg-muscle-decr-incr", "legs", "calf_muscle", "calf muscle", "slight", "strong", Q),
    ("legs", "lowerleg-fat-decr-incr", "legs", "calf_fat", "calf fat", "lean", "soft", D),
    ("legs", "measure-thigh-circ-decr-incr", "legs", "thigh_girth", "Thigh girth", "thinner", "thicker", D),
    ("legs", "measure-calf-circ-decr-incr", "legs", "calf_girth", "Calf girth", "thinner", "thicker", D),
    ("legs", "measure-knee-circ-decr-incr", "legs", "knee_girth", "Knee girth", "thinner", "thicker", A),
    ("legs", "upperleg-scale-horiz-decr-incr", "legs", "thigh_width", "thigh width", "narrow", "wide", A),
    ("legs", "upperleg-scale-depth-decr-incr", "legs", "thigh_depth", "thigh depth", "flat", "deep", A),
    ("legs", "lowerleg-scale-horiz-decr-incr", "legs", "calf_width", "calf width", "narrow", "wide", A),
    ("legs", "lowerleg-scale-depth-decr-incr", "legs", "calf_depth", "calf depth", "flat", "deep", A),
    ("feet", "foot-scale-horiz-decr-incr", "feet", "foot_width", "foot width", "narrow", "wide", D),
    ("feet", "foot-scale-vert-decr-incr", "feet", "instep", "instep", "low", "high", A),
    ("feet", "measure-ankle-circ-decr-incr", "feet", "ankle_girth", "Ankle girth", "thinner", "thicker", D),
)

#: What a person can point at on the body (the manifest's `features`,
#: category body): group -> (the bone its anchor rides, a pair?, the body
#: regions (`manifests.REGIONS`, the body's second texture coordinates:
#: `build.make_object`) that light and pick it, and where its anchor is:
#: halfway to a bone, the middle of its regions (`IN_REGIONS`), or None for
#: the middle of what its sliders move). A feature's label and sentence
#: are its page's (`GROUPS`).
#: The hips take the thighs' tops (the seat: the hip bone itself weighs
#: most on few corners). The bust is no feature: Character Studio lights a
#: feature with no regions by the skin its shapes move and shares it with
#: the face's, so it would change how the face is picked; its page is in
#: the list. A limb's anchor is halfway along it, a hand's in its palm
#: (the middle of what their sliders move leans to the hand or the foot,
#: which a forearm's or a shin's width moves as a whole, and a hand's is
#: between the fingers, where no ray meets the skin), a foot's halfway to
#: its toes (what its sliders move is in the middle at the ankle, on the
#: leg's border). The hips have one
#: anchor a side, the middle of that side's regions, at the seat (their
#: bone's is above it, on the waist's skin, and the middle of both sides
#: is the cleft between them).
IN_REGIONS = "regions"
FEATURES = {
    "torso": ("Chest", False, ("torso",), None),
    "stomach": ("Spine", False, ("waist",), None),
    "hips": ("Hips", True, ("hips", "thighs_top"), IN_REGIONS),
    "arms": ("{Side}UpperArm", True, ("upper_arms_top", "upper_arms_low", "forearms"), "{Side}Hand"),
    "hands": ("{Side}Hand", True, ("hands",), "{Side}MiddleProximal"),
    "legs": ("{Side}UpperLeg", True, ("thighs_low", "shins_top", "shins_low"), "{Side}Foot"),
    "feet": ("{Side}Foot", True, ("feet",), "{Side}Toes"),
}


def shape_name(target):
    """A MakeHuman target's name as a blend shape's: `l-upperarm-fat-incr`
    is `Body_Upperarm_Fat_Incr_Left`."""
    return "Body" + face.shape_name(target)[len("Face"):]


def identity(root, read):
    """(parameters, {shape: moves}) for `SLIDERS`, in `face.identity`'s
    form: {id, label, about, group, level, stem, mirror?, low?, high?}."""
    with open(os.path.join(root, "target.json"), encoding="utf-8") as f:
        listed = json.load(f)
    categories = {(section, c["name"]): c for section in listed
                  if isinstance(listed[section], dict) for c in listed[section].get("categories", [])}
    parameters, shapes = [], {}

    def shape(section, target):
        if not target or not os.path.exists(os.path.join(root, section, target + ".target.gz")):
            return None
        name = shape_name(target)
        if name not in shapes:
            shapes[name] = read(section, target)
        return name

    for section, slider, group, pid, label, low_word, high_word, level in SLIDERS:
        category = categories.get((section, slider))
        if category is None:
            continue
        opposites = category.get("opposites") or {}
        paired = category["has_left_and_right"]
        for side, key in ((("left", "left"), ("right", "right")) if paired else (("", "unsided"),)):
            low = shape(section, opposites.get(f"negative-{key}"))
            high = shape(section, opposites.get(f"positive-{key}"))
            if not (low or high):
                continue
            name = f"{side.capitalize()} {label}" if side else label
            entry = {"id": f"{pid}_{side}" if side else pid, "group": group, "label": name,
                     "about": f"{name}: from {low_word} to {high_word}.", "level": level, "stem": pid}
            if low:
                entry["low"] = low
            if high:
                entry["high"] = high
            if side:
                entry["mirror"] = f"{pid}_{'right' if side == 'left' else 'left'}"
            parameters.append(entry)
    ids = [p["id"] for p in parameters]
    assert len(ids) == len(set(ids)), ids
    return parameters, shapes


def features(parameters, moves, points, heads, regions, region_index):
    """The body's features for the manifest: each page in `FEATURES` a
    feature (one anchor a side for a pair), in
    `face.features_and_handles`'s way. `moves` holds every body corner's
    move per shape, `points` the body's corners, both in the engine's pose
    and Blender's axes, `heads` {bone: its joint}, `regions` each corner's
    region index and `region_index` {region: index}."""
    labels = {group: (label, about) for group, label, about in GROUPS}
    out = []
    for group, (bone, pair, feature_regions, reach) in FEATURES.items():
        own = [p for p in parameters if p["group"] == group]
        if not own:
            continue
        anchors, spread = [], 0.0
        for side, cap in ((("_left", "Left"), ("_right", "Right")) if pair else (("", ""),)):
            weight = np.zeros(len(points))
            for p in own:
                if not pair or p["id"].endswith(side) or "mirror" not in p:
                    for end in ("low", "high"):
                        if p.get(end) in moves:
                            # Each shape by its own size: where it moves at all
                            # counts, not how far (a forearm's width moves
                            # it 6 cm, a wrist's girth 1).
                            moved = np.linalg.norm(moves[p[end]], axis=1)
                            weight += moved / moved.max()
            if pair:
                # An unsided slider (a girth) moves both sides: this side's half.
                weight = np.where(points[:, 0] > 0 if cap == "Left" else points[:, 0] < 0, weight, 0.0)
            keep = weight > weight.max() * 0.5
            w = weight[keep][:, None]
            middle = (points[keep] * w).sum(axis=0) / w.sum()
            spread = max(spread, float(np.sqrt((np.linalg.norm(points[keep] - middle, axis=1) ** 2 * w[:, 0]).sum()
                                               / w.sum())))
            on = bone.format(Side=cap)
            if reach == IN_REGIONS:
                # This side's half of the regions: the middle of both would fall
                # on the cleft between them, which is neither.
                inside = np.isin(regions, [region_index[r] for r in feature_regions])
                if pair:
                    inside &= points[:, 0] > 0 if cap == "Left" else points[:, 0] < 0
                middle = points[inside].mean(axis=0)
                spread = max(spread, float(np.linalg.norm(points[inside] - middle, axis=1).mean()))
            elif reach:
                end = heads[reach.format(Side=cap)]
                middle = (heads[on] + end) / 2
                spread = max(spread, float(np.linalg.norm(end - heads[on])) / 2)
            anchors.append({"bone": on, "offset": face._gltf(middle - heads[on])})
        label, about = labels[group]
        feature = {"id": group, "label": label, "category": "body", "about": about, "anchors": anchors,
                   "radius": round(max(0.03, 1.2 * spread), 4)}
        if feature_regions:
            feature["regions"] = list(feature_regions)
        out.append(feature)
    return out
