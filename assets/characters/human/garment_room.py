"""Eases a tight garment out where it lies on the skin, so the skin under
it stays under it as the body moves.

The women's blue T-shirt (MakeHuman's `female_casualsuit01`) fits
skin-tight: at rest much of it stands a millimetre or less off the skin.
In a stride the skin's pose correctives and the cloth's (carried from
the skin, `wardrobe_shapes.py`) move them a little apart, and the skin
came through the cloth in specks, mostly over the top of the upper arm
and at the back collar, on every body of the feminine cast (2026-12-28:
drawn with a depth buffer, back faces left out, from 57 views round both
upper arms and the back collar in every second frame of the walk and the
run and in the held poses, the specks were skin a median 0.5 mm, and
90 % of them less than 4 mm, in front of the cloth). Hiding that skin
instead (the cover map, ADR-0045) opened holes: 196 of the 203 skin
triangles that showed lie bare in some other view or frame.

For each garment it lists (`ITEMS`), every point of the skin under the
garment's cloth at rest (the cloth's nearest point lies over it, along
the cloth's normal) is checked on the body of each build the garment is
worn on (at full weight: each frame it is worn on, the muscular and heavy
builds, and the sliders that swell what it covers: for the T-shirt the
arms, shoulders, chest and back, `BUILDS`; for trousers the thighs and
calves, `LEGS`). Where it lies less than `ROOM` under the cloth (a
garment's own in `ROOMS`), the corners
of the cloth's triangle over it move out along their normals until it
lies `ROOM` under, at most `MOST`. Within `EDGE` of an opening the cloth
keeps its place. The moves are spread over the cloth's neighbours
(`ROUNDS`, keeping the larger), so the cloth stays smooth, and corners
made at one place move as one. Weights, texture coordinates and normals
stay; the body's slider and corrective shapes are carried again from the
new places (`wardrobe_shapes.carry`). On the T-shirt every corner but
those at its openings moves, 2 to 5 mm: the specks fell by 83 % in the
same views, with no view showing anything new open.

The wool trousers (MakeHuman's `pants_wool`, both frames) let the skin
through in holes at the front of the thighs and the seat on the heavy
builds (2026-12-29), with the cloth off as well, and most in a stride,
where the thigh swung forward swells into the cloth. With 8 mm of room
(at most 12 mm) 1,066 corners move, at most 9 mm. Drawn from 16 views
round the body on the 14 benchmark builds of each frame, standing and
walking, the skin seen through them fell from 1,014 to 497 pixels
standing and 4,952 to 276 walking (with 4 mm, to 1,524 walking).

The fit gate's drawn check (`see_through`, 2026-12-29) found the skin
through more garments: the fisherman sweater's sides and sleeves, the
harem trousers' and the women's casual jeans' waistbands, the women's
sports top, and the sports set's lower band and legs; and the overalls
and the bodice top lay on the sports set. Each now has the same 4 mm.
The harem trousers have 8 mm since 2026-12-30 (at most 12), but at the
front of the groin (`ROOMS_OFF_MIDDLE`): with 4 mm the men's hip bones
still came through just under the waistband in a stride where the
cloth didn't run (the muscular man's 30.7 mm in the gate; drawn without
the cloth on three women and two men walking and running, 66 pixels to
4), and 8 mm at the groin folded the cloth deeper into it as the leg
came up (the average man's belly 5.1 to 10 mm out of it).
(The tucked T-shirt, once lengthened by `hem_length.py`, was eased
only below its chest at first: eased all over, it showed a new speck
at its sleeve's edge in the stride with the cloth running, which the
cloth's skin floor has since stopped. It is now eased all over, its
sleeves less, `SLEEVE_OUTSIDES`.) The sports set is pressed to the skin
under anything worn over it (`Shrink_Under`, 1 mm off it): its shape
takes back all but `PRESSED_ROOMS` of the easing, so pressed it lies
1 to 2 mm farther off the skin than before (pressed 1 mm off, the skin
came through its lower band in specks) and no farther, where the
clothes over it lie. In the gate the skin seen through them fell to
none at rest but for specks below the waistbands, and the sweater's
from 77 to 21 mm in the stride (the side of a square of it all).
The women's jeans still let it through in specks 1 to 2 cm below the
waistband, where the easing faded out toward the opening; with their
own `EDGES` (all of it from 8 mm off the waistband) none shows in the
gate.

    python -I garment_room.py    (no Blender needed)
    python -I garment_room.py --check

It rewrites each garment's file in place (and the body shapes its
manifest says it follows, as `wardrobe_shapes.py` does) and marks its mesh
(`extras.axcenity_room`), so a second run changes nothing. Run it after
`wardrobe_shapes.py`, then `../shipped_versions.py`.
"""

import argparse
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import wardrobe_shapes  # noqa: E402
from glb import Glb  # noqa: E402
from knuckles import File  # noqa: E402

#: Each garment, with the frames it is worn on (`None` the base's,
#: masculine) and the builds kept on each.
ITEMS = {}
#: How far (metres) the skin under the cloth is to lie under it at
#: least, and the most a corner moves out for it.
ROOM, MOST = 0.004, 0.006
#: Skin farther than this from the cloth isn't under it.
REACH = 0.03
ROUNDS = 3
#: Near its openings (a hem, a cuff, the neckline) the cloth keeps its
#: place: none of the move within `EDGE` of one, all of it from
#: `EDGE + EDGE_FADE` (metres). The cover map's setback from an opening
#: is worked out from how far the cloth there stands off the skin, so
#: moved, a sleeve's hem showed hidden skin under the arm (the fit gate,
#: the muscular woman at rest, 14.7 mm).
EDGE, EDGE_FADE = 0.005, 0.015
#: A garment's own, where not `EDGE` and `EDGE_FADE`.
EDGES = {"FemaleCasualsuit01Jeans.glb": (0.002, 0.006)}
#: A garment eased only below a height (metres, the file at rest), eased
#: in over `BELOW_FADE` under it. None now: the tucked T-shirt was, until
#: the cloth's skin floor stopped the speck its eased shoulders showed in
#: the stride.
BELOWS = {}
BELOW_FADE = 0.04
#: Garments whose sleeves are eased less, and only on their outside: eased on the
#: side facing the body, a sleeve swung forward in the stride pressed
#: into the chest by the front of the armpit (the tucked T-shirt, the
#: fit gate's muscular man, 7 mm).
SLEEVE_OUTSIDES = {"TShirtBasicTucked.glb", "MaleCasualsuit01Shirt.glb"}
#: The bones a sleeve hangs from, and the share of them (of a corner's
#: weights) at which a sleeve is eased none: at 0.3 the fit gate still
#: saw the skin through the shirt 39 mm in the stride (27 at 0.7); at
#: 0.85 the sleeve pressed 4.4 mm into the chest.
ARM_BONES = ("UpperArm", "UpperArmTwist", "LowerArm", "LowerArmTwist")
ARM_FULL = 0.7
#: The builds the room is kept in, besides the base: the frame the
#: garment is cut for, alone and with each build, and the arm, shoulder,
#: chest and back sliders.
FRAME = "Frame_Feminine"
BUILDS = ("Feminine_Muscle_Up", "Feminine_Fat_Up", "Feminine_Muscle_Up_Fat_Up",
          "Feminine_Muscle_Down_Fat_Up", "Feminine_Muscle_Up_Fat_Down",
          "Body_Torso_Muscle_Pectoral_Incr", "Body_Torso_Muscle_Dorsi_Incr", "Body_Torso_Vshape_Incr",
          "Body_Upperarm_Muscle_Incr_Left", "Body_Upperarm_Muscle_Incr_Right",
          "Body_Upperarm_Shoulder_Muscle_Incr_Left", "Body_Upperarm_Shoulder_Muscle_Incr_Right",
          "Body_Upperarm_Fat_Incr_Left", "Body_Upperarm_Fat_Incr_Right")
#: The legs' builds: the heavy and muscular builds of each frame and the
#: sliders that swell the hips, thighs and calves (the wool trousers let
#: the skin through in holes at the seat and thighs on the heavy soft
#: build, 2026-12-29, with the cloth off as well).
LEGS = ("Body_Upperleg_Fat_Incr_Left", "Body_Upperleg_Fat_Incr_Right",
        "Body_Lowerleg_Fat_Incr_Left", "Body_Lowerleg_Fat_Incr_Right",
        "Body_Upperleg_Muscle_Incr_Left", "Body_Upperleg_Muscle_Incr_Right",
        "Body_Lowerleg_Muscle_Incr_Left", "Body_Lowerleg_Muscle_Incr_Right")
MASCULINE = ("Masculine_Muscle_Up", "Masculine_Fat_Up", "Masculine_Muscle_Up_Fat_Up",
             "Masculine_Muscle_Down_Fat_Up", "Masculine_Muscle_Up_Fat_Down")
FEMININE = ("Feminine_Muscle_Up", "Feminine_Fat_Up", "Feminine_Muscle_Up_Fat_Up",
            "Feminine_Muscle_Down_Fat_Up", "Feminine_Muscle_Up_Fat_Down")
assert BUILDS[:len(FEMININE)] == FEMININE
#: The upper body's sliders (`BUILDS` past the frame's builds).
UPPER = BUILDS[len(FEMININE):]
ITEMS = {
    "wardrobe/female-casualsuit01-tshirt/FemaleCasualsuit01Tshirt.glb": ((FRAME, BUILDS),),
    "wardrobe/pants_wool/PantsWool.glb": ((None, MASCULINE + LEGS), (FRAME, FEMININE + LEGS)),
    "wardrobe/sweater_fisherman/SweaterFisherman.glb": ((None, MASCULINE + UPPER), (FRAME, BUILDS)),
    "wardrobe/pants_harem/PantsHarem.glb": ((None, MASCULINE + LEGS), (FRAME, FEMININE + LEGS)),
    "wardrobe/female-casualsuit01-jeans/FemaleCasualsuit01Jeans.glb": ((FRAME, FEMININE + LEGS),),
    "wardrobe/female-sportsuit01-top/FemaleSportsuit01Top.glb": ((FRAME, BUILDS),),
    "wardrobe/male-worksuit01-overalls/MaleWorksuit01Overalls.glb": ((None, MASCULINE + UPPER + LEGS),
                                                                     (FRAME, BUILDS + LEGS)),
    "wardrobe/bodice_style_top/BodiceStyleTop.glb": ((None, MASCULINE + UPPER), (FRAME, BUILDS)),
    "wardrobe/t-shirt_basic_tucked/TShirtBasicTucked.glb": ((None, MASCULINE + UPPER + LEGS), (FRAME, BUILDS + LEGS)),
    "wardrobe/male-casualsuit01-shirt/MaleCasualsuit01Shirt.glb": ((None, MASCULINE + UPPER + LEGS),),
    "items/sports-bra/SportsBra.glb": ((FRAME, BUILDS),),
    "items/sports-briefs/SportsBriefs.glb": ((FRAME, FEMININE + LEGS),),
}
#: A garment's own room and most, where not `ROOM` and `MOST`: in a
#: stride the thigh swung forward swells into the trousers' front by more
#: than 4 mm on the heavy builds.
ROOMS = {"wardrobe/pants_wool/PantsWool.glb": (0.008, 0.012), "wardrobe/pants_harem/PantsHarem.glb": (0.008, 0.012)}
#: A garment whose own room (`ROOMS`) is kept from the middle of its front
#: (`ROOM` there): within the first distance (metres, the file at rest) of
#: the middle and in front of the body's middle, the cloth has `ROOM`; past
#: the second, all of its own. The harem trousers' 8 mm, given for the
#: men's hip bones in the stride, made the cloth fold deeper into the groin
#: as the leg came up (2026-12-30).
ROOMS_OFF_MIDDLE = {"PantsHarem.glb": (0.04, 0.07)}
MARK, VERSION = "axcenity_room", 1
#: The underwear's shape pressing it to the skin under other clothes,
#: and how much of the easing it keeps pressed (metres).
SHRINK_UNDER = "Shrink_Under"
PRESSED_ROOM = 0.002
PRESSED_ROOMS = {"SportsBriefs.glb": 0.001}


class Cloth(wardrobe_shapes.Skin):
    """A garment's surface for finding the cloth over a point (the same
    nearest-triangle search as the skin's, the other way round)."""

    def __init__(self, points, faces):
        self.points = points
        self.faces = faces
        self.touching = [[] for _ in range(len(points))]
        for index, corners in enumerate(faces):
            for corner in corners:
                self.touching[corner].append(index)


def corner_normals(points, faces):
    normals = np.zeros_like(points)
    face = np.cross(points[faces[:, 1]] - points[faces[:, 0]], points[faces[:, 2]] - points[faces[:, 0]])
    for i in range(3):
        np.add.at(normals, faces[:, i], face)
    return normals / np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)


def needs(skin_points, cloth_points, faces, room=ROOM, most=MOST):
    """Each cloth corner's move out (metres) so the skin under it lies
    `room` under the cloth (moving at most `most`): the most any skin
    point under one of its triangles asks."""
    cloth = Cloth(cloth_points, faces)
    near = np.full(len(skin_points), np.inf)
    lo, hi = cloth_points.min(axis=0) - REACH, cloth_points.max(axis=0) + REACH
    candidates = np.nonzero(((skin_points >= lo) & (skin_points <= hi)).all(axis=1))[0]
    corners, weights = cloth.bind(skin_points[candidates])
    at = (cloth_points[corners] * weights[:, :, None]).sum(axis=1)
    a, b, c = (cloth_points[corners[:, i]] for i in range(3))
    normal = np.cross(b - a, c - a)
    normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-12)
    away = skin_points[candidates] - at
    distance = np.linalg.norm(away, axis=1)
    along = -(away * normal).sum(axis=1)  # how far under the cloth
    across = np.linalg.norm(away + normal * along[:, None], axis=1)
    under = (distance < REACH) & (along > -0.001) & (across <= 0.85 * np.abs(along) + 0.0005)
    want = np.where(under, np.clip(room - along, 0.0, most), 0.0)
    out = np.zeros(len(cloth_points))
    for i in range(3):
        np.maximum.at(out, corners[:, i], want)
    return out


def spread(moves, points, faces):
    """Corners at one place move as one; the moves are spread over the
    cloth's neighbours, keeping the larger."""
    places = {}
    place_of = np.array([places.setdefault(tuple(np.round(p, 5)), len(places)) for p in points])
    count = len(places)
    one = np.zeros(count)
    np.maximum.at(one, place_of, moves)
    around = [set() for _ in range(count)]
    for triangle in faces:
        for x, y in ((0, 1), (1, 2), (2, 0)):
            a, b = place_of[triangle[x]], place_of[triangle[y]]
            around[a].add(b)
            around[b].add(a)
    neighbours = [np.array(sorted(n)) for n in around]
    for _ in range(ROUNDS):
        one = np.array([max(one[i], 0.5 * one[i] + 0.5 * one[n].mean()) if len(n) else one[i]
                        for i, n in enumerate(neighbours)])
    return one[place_of], place_of


def edge_share(points, faces, place_of, edge=EDGE, fade=EDGE_FADE):
    """How much of its move each corner takes by how far it is from the
    cloth's openings: the corners on sides only one triangle has (corners
    at one place are one)."""
    sides = {}
    for triangle in faces:
        for x, y in ((0, 1), (1, 2), (2, 0)):
            a, b = sorted((place_of[triangle[x]], place_of[triangle[y]]))
            sides[(a, b)] = sides.get((a, b), 0) + 1
    open_places = {p for side, count in sides.items() if count == 1 for p in side}
    edge = np.isin(place_of, list(open_places))
    if not edge.any():
        return np.ones(len(points))
    away = np.full(len(points), np.inf)
    rims = points[edge]
    for start in range(0, len(points), 512):
        chunk = points[start:start + 512]
        away[start:start + 512] = np.sqrt(((chunk[:, None, :] - rims[None]) ** 2).sum(-1)).min(axis=1)
    x = np.clip((away - edge) / fade, 0.0, 1.0)
    return x * x * (3 - 2 * x)


def sleeve_inside(model, attributes, points):
    """How much of the easing each corner goes without (0 to 1): the
    more it hangs from the arm's bones, and all of it on a sleeve's side
    facing the body (its normal toward the body's middle or down)."""
    joints = model.json["skins"][0]["joints"]
    names = [model.json["nodes"][n]["name"] for n in joints]
    arm = np.array([any(name.endswith(b) for b in ARM_BONES) for name in names])
    bones = model.read(attributes["JOINTS_0"]).astype(np.int64)
    weights = model.read(attributes["WEIGHTS_0"]).astype(float)
    if weights.max() > 1.5:  # stored as normalised integers
        weights = weights / weights.max()
    on_arm = (weights * arm[bones]).sum(axis=1) / np.maximum(weights.sum(axis=1), 1e-9)
    normals = model.read(attributes["NORMAL"]).astype(float)
    inward = np.stack([-np.sign(points[:, 0]), -np.ones(len(points)), np.zeros(len(points))], axis=1) / np.sqrt(2.0)
    facing = np.clip((normals * inward).sum(axis=1) / 0.3, 0.0, 1.0)
    return np.maximum(np.clip(on_arm / ARM_FULL, 0.0, 1.0), np.clip((on_arm - 0.3) / 0.4, 0.0, 1.0) * facing)


def room_file(skin, path, frames, room=ROOM, most=MOST, check=False):
    """Does it to one garment file: (corners moved, the most, mm), or None
    if it was done."""
    model = File(path)
    if any((mesh.get("extras") or {}).get(MARK, 0) >= VERSION for mesh in model.json["meshes"]):
        return None
    if check:
        return -1
    report = None
    eased = {}
    glb = Glb(path)  # reads the sparse shapes
    for which, mesh in enumerate(model.json["meshes"]):
        names = (mesh.get("extras") or {}).get("targetNames") or []
        for primitive in mesh["primitives"]:
            attributes = primitive["attributes"]
            points = model.read(attributes["POSITION"]).astype(float)
            faces = model.read(primitive["indices"]).reshape(-1, 3).astype(np.int64)
            # The base, each frame, and each build on its frame: the
            # garment by its own shape where it has one (MakeHuman's fit
            # of the builds), else as the skin under it moves.
            bound, place = skin.bind(points)

            def shape(name):
                if name in names and not name.startswith(wardrobe_shapes.CARRIED):
                    return wardrobe_shapes.read(glb, primitive["targets"][names.index(name)]["POSITION"]).astype(float)
                return (skin.builds[name][bound] * place[:, :, None]).sum(axis=1)

            bodies = [(skin.points, points)]
            for frame_name, builds in frames:
                body = skin.points + (skin.builds[frame_name] if frame_name else 0.0)
                cloth = points + (shape(frame_name) if frame_name else 0.0)
                bodies.append((body, cloth))
                for name in builds:
                    bodies.append((body + skin.builds[name], cloth + shape(name)))
            want = np.zeros(len(points))
            for body, placed in bodies:
                want = np.maximum(want, needs(body, placed, faces, room, most))
            if os.path.basename(path) in ROOMS_OFF_MIDDLE:
                middle = np.zeros(len(points))
                for body, placed in bodies:
                    middle = np.maximum(middle, needs(body, placed, faces))
                near, far = ROOMS_OFF_MIDDLE[os.path.basename(path)]
                x = np.clip((np.abs(points[:, 0]) - near) / (far - near), 0.0, 1.0)
                x = np.where(points[:, 2] > 0.0, x, 1.0)
                want = middle + (want - middle) * x * x * (3 - 2 * x)
            moves, place_of = spread(want, points, faces)
            moves = moves * edge_share(points, faces, place_of, *EDGES.get(os.path.basename(path), (EDGE, EDGE_FADE)))
            if os.path.basename(path) in SLEEVE_OUTSIDES:
                moves = moves * (1.0 - sleeve_inside(model, attributes, points))
            if os.path.basename(path) in BELOWS:
                x = np.clip((BELOWS[os.path.basename(path)] - points[:, 1]) / BELOW_FADE, 0.0, 1.0)
                moves = moves * x * x * (3 - 2 * x)
            normals = model.read(attributes["NORMAL"]).astype(float)
            model.put(attributes["POSITION"], (points + normals * moves[:, None]).astype(np.float32))
            kept = PRESSED_ROOMS.get(os.path.basename(path), PRESSED_ROOM)
            eased[which] = normals * (moves - np.minimum(moves, kept))[:, None]
            report = (int((moves > 1e-4).sum()), float(moves.max() * 1000))
        mesh.setdefault("extras", {})[MARK] = VERSION
    model.write()
    pressed_where_it_was(path, eased)
    follow(path, wardrobe_shapes.carry(skin, path))
    return report


def follow(path, follows):
    """Its manifest names the body shapes it follows now, as
    `wardrobe_shapes.py` writes them: moved, a corner can come out of a
    shape's reach."""
    folder = os.path.dirname(path)
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".item.json"):
            continue
        manifest = os.path.join(folder, name)
        with open(manifest, encoding="utf-8") as f:
            item = json.load(f)
        if (item.get("model") or {}).get("file") != os.path.basename(path):
            continue
        fit = item.get("fit") or {}
        if fit.get("method") == "shapes":
            fit["follows"] = sorted(set(follows) - {SHRINK_UNDER})
        with open(manifest, "w", encoding="utf-8", newline="\n") as f:
            json.dump(item, f, indent=2)
            f.write("\n")


def pressed_where_it_was(path, eased):
    """Underwear presses down to the skin under anything worn over it
    (`Shrink_Under`, `community_underwear.py`): the shape takes back the
    corners' easing, so pressed they lie where they did."""
    glb = Glb(path)
    changed = False
    for which, mesh in enumerate(glb.json["meshes"]):
        names = (mesh.get("extras") or {}).get("targetNames") or []
        if SHRINK_UNDER not in names or which not in eased:
            continue
        target = mesh["primitives"][0]["targets"][names.index(SHRINK_UNDER)]
        moves = wardrobe_shapes.read(glb, target["POSITION"]).astype(float) - eased[which]
        target["POSITION"] = wardrobe_shapes.add_sparse(glb, moves, np.linalg.norm(moves, axis=1) > 1e-7)
        changed = True
    if changed:
        glb.write(path)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE, help="the built human folder")
    parser.add_argument("--check", action="store_true", help="say what is still to do and change nothing")
    args = parser.parse_args()
    parts = os.path.join(args.folder, wardrobe_shapes.PARTS_FILE)
    skin = wardrobe_shapes.Skin(parts)
    wanted = tuple({name for frames in ITEMS.values() for frame, builds in frames
                    for name in builds + ((frame,) if frame else ())})
    skin.builds = {name: moves for name, (moves, _) in
                   wardrobe_shapes.Skin(parts, prefixes=wanted).shapes.items() if name in wanted}
    todo = False
    for item, frames in ITEMS.items():
        room, most = ROOMS.get(item, (ROOM, MOST))
        done = room_file(skin, os.path.join(args.folder, item), frames, room, most, check=args.check)
        if done is None:
            continue
        if done == -1:
            todo = True
            print(f"garment room: {item} still lies on the skin")
            continue
        moved, most = done
        print(f"garment room: {item}: {moved} corners eased out, at most {most:.1f} mm")
    if args.check and todo:
        sys.exit(1)


if __name__ == "__main__":
    main()
