"""Adds a boxer's stance and guard to the starter takes: `FightStance`,
which a Fighter stands in between blows while it squares up to someone,
and `Guard`, held while its guard is up (`crates/gameplay/src/combat_system.rs`).

The library has neither. Between blows a fighter stood in the idle,
upright with its arms hanging, and its guard was the sword block held part
way, crouched with the arms swung back behind it (seen on the Hand Combat
sample's frame strips, 2026-12-29). A boxer between punches stands side
on, lead foot ahead, knees a little bent and the weight between the feet,
the lead fist up at eye height out in front and the rear one by the chin,
elbows down, the hands loosely closed; they bob a little on the balls of
their feet. With the guard up the forearms come in and up in front of the
face, the fists at the cheekbones, elbows in over the ribs, the chin
tucked and the hands shut.

Both start from the library's jab as it begins (`STANCE`), which is
exactly that stance with the lead (left) fist forward. At each key:

- `FightStance`: the body bobs `BOB` metres down and back over `CYCLE`
  seconds, the chest rocking `ROCK` degrees with it; the fingers are
  `LOOSE` of the way from the idle's open hand to the jab's fist. Over
  `LOOP` seconds the weight shifts from foot to foot (`WEIGHT` metres
  each way, twice), and the chest breathes (`BREATH` degrees): version 2
  (2026-12-29), since a fighter standing over a fallen one held one pose
  for the whole time it was down. Version 3 (2026-12-29, Paul found the
  fighting stiff): a boxer's bounce on the balls of the feet, 2.8 cm four
  times over the loop (version 2 bobbed 1.2 cm twice, about a third as
  much and half as often), each fist going round a small loop
  (`HANDS`) and the head swaying (`HEAD_SWAY`, `HEAD_NOD`), where the
  hands had stood still. The Fighter plays it at each fighter's own pace
  and from its own place in the loop. Version 4 (2026-12-29, beside real
  boxers): taller and narrower (`RAISE`, `NARROW`), the knees soft where
  the jab's first frame was a deep, wide lunge; a smaller bounce (1.8 cm);
  the weight going from foot to foot; the head slipping off the line
  twice a loop (`SLIPS`) and a feint with the lead hand (`FEINT`), over a
  4.4 s loop.
- `Guard`: each hand comes to its place in front of the face (`COVER`,
  from the head; mirrored for the right, the rear hand a little lower),
  the elbow toward `ELBOW`, the palm turned in; the neck tips the chin
  down `TUCK` degrees; the fists close; the same bob, smaller (`HOLD`).

    python fight_stance.py            (no Blender needed)
    python fight_stance.py --check

It adds the takes to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_fight_stance` on the armature) so a second run changes
nothing. Run it after `hang.py`: it bends its own takes' elbows and knees
on their hinges as `hinges.py` did the others' (`hinges.settle_take`).
Then copy the file into the sample projects as `animations.py` says (test
`the_fight_stance_and_guard_hold_the_hands_up`,
`crates/project/src/default_humanoid.rs`).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402
from jump_natural import Take, add, pose_at, slerp  # noqa: E402
from posture import about  # noqa: E402
from vault import place_of, turn_world, two_bone  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_fight_stance", 4
STANCE_TAKE, GUARD_TAKE = "FightStance", "Guard"
#: The pose both start from: the jab's first, a boxer's stance.
STANCE = ("PunchJab", 0.0)
#: The open hand the stance's fingers are loosened toward.
OPEN = ("Idle", 0.0)
#: The stance's bob: metres down (and a third of it back), over seconds.
BOB, CYCLE = 0.018, 0.55
#: The loop's seconds (eight bobs), the weight's shift from foot to foot
#: (metres either way along the line from the rear foot to the lead,
#: twice over the loop), and the breath's degrees at the chest.
LOOP = 4.4
WEIGHT = 0.04
BREATH = 1.2
#: Taller and narrower than the jab's deep first frame (version 4): the
#: hips `RAISE` metres higher and the feet `NARROW` of their width apart
#: across (their length apart, lead to rear, kept), so the knees are soft
#: rather than in a lunge.
RAISE, NARROW = 0.022, 0.6
#: The head off the line (version 4): the upper body leans aside and a
#: little forward (`SLIP` degrees, a third of it forward), quickly in and
#: slower back, over `SLIP_TIME` seconds, at these seconds of the loop,
#: to the lead side (1) or the rear (-1).
SLIP, SLIP_TIME = 9.0, 0.55
SLIPS = ((0.9, 1.0), (3.2, -1.0))
#: A feint (version 4): the lead fist starts out `FEINT` metres and comes
#: back over `FEINT_TIME` seconds, the lead shoulder turning in a little
#: (`FEINT_TURN` degrees), at `FEINT_AT` seconds of the loop.
FEINT, FEINT_TIME, FEINT_TURN, FEINT_AT = 0.11, 0.32, 6.0, 2.1
#: Degrees the chest rocks with the bob.
ROCK = 2.0
#: The hands never still (version 3): each fist goes round a small loop
#: (metres across, up and ahead in the body's frame; the lead's, then the
#: rear's) once every `HAND_LOOP` seconds, the two a third of a turn
#: apart; and the head sways (`HEAD_SWAY` degrees side to side, `HEAD_NOD`
#: up and down with the bounce).
HANDS = (np.array([0.03, 0.025, 0.02]), np.array([0.018, 0.015, 0.012]))
HAND_LOOP = 1.1
HEAD_SWAY, HEAD_NOD = 3.0, 1.5
#: How far the stance's fingers are from open (0) to the jab's fist (1).
LOOSE = 0.6
#: With the guard up: where each fist goes from the head's joint (the left,
#: the lead; the right is mirrored and `REAR_LOWER` lower), in metres:
#: across, up and ahead (the body faces +Z).
COVER = np.array([0.075, -0.02, 0.17])
REAR_LOWER = 0.02
#: Which way the guard's elbows bend (the left's; the right's mirrored):
#: down and a little out.
ELBOW = np.array([0.25, -1.0, 0.1])
#: Degrees the chin tips down with the guard up, and its bob's share.
TUCK, HOLD = 7.0, 0.5
FINGERS = ("Thumb", "Index", "Middle", "Ring", "Little")
JOINTS = ("Proximal", "Intermediate", "Distal")
RATE = 30.0
UP_AXIS = np.array([0.0, 1.0, 0.0])


def sides():
    return (("Left", 1.0), ("Right", -1.0))


def finger_bones(model):
    return [model.names[side + finger + joint] for side, _ in sides() for finger in FINGERS for joint in JOINTS
            if side + finger + joint in model.names]


def build(model, guard):
    """One take's keys, {(node, path): values}, at `times`."""
    jab = Take(model, STANCE[0])
    calm = Take(model, OPEN[0])
    times = np.linspace(0.0, LOOP, int(round(LOOP * RATE)) + 1)
    keyed = sorted({k for k in jab.channels if k[1] != "scale"} | {k for k in calm.channels if k[1] == "rotation"})
    channels = {k: np.array([jab.at(*k, STANCE[1])] * len(times)) for k in keyed}
    names = model.names
    hips = names["Hips"]
    x, _, z = np.eye(3)
    # The hands loosely closed in the stance, shut with the guard up.
    if not guard:
        for i in finger_bones(model):
            if (i, "rotation") in channels:
                fist = jab.at(i, "rotation", STANCE[1])
                hand = calm.at(i, "rotation", OPEN[1])
                channels[(i, "rotation")][:] = slerp(hand, fist, LOOSE)
    share = HOLD if guard else 1.0
    # Where the feet stand (version 4): narrower across than the jab's.
    standing = pose_at(model, jab, {k: v[:1] for k, v in channels.items()}, 0)
    planted = {name: place_of(standing, model, name + "Foot") for name, _ in sides()}
    middle = (planted["Left"] + planted["Right"]) / 2.0
    for name in planted:
        planted[name] = middle + (planted[name] - middle) * np.array([NARROW, 1.0, 1.0])
    line = planted["Left"] - planted["Right"]
    line = np.array([line[0], 0.0, line[2]]) / max(np.hypot(line[0], line[2]), 1e-9)
    for key, t in enumerate(times):
        down = 0.5 - 0.5 * np.cos(2.0 * np.pi * t / CYCLE)
        placed = pose_at(model, jab, channels, key)
        above = placed[model.parent[hips]][:3, :3] if hips in model.parent else np.eye(3)
        shift = np.sin(4.0 * np.pi * t / LOOP)
        channels[(hips, "translation")][key] = channels[(hips, "translation")][key] + above.T @ (
            share * BOB * down * np.array([0.0, -1.0, -0.33]) + RAISE * UP_AXIS
            + share * WEIGHT * shift * line)
        turn_world(model, channels, jab, key, "Chest", about(x, np.radians(share * ROCK * (down - 0.5))))
        breath = 0.5 - 0.5 * np.cos(2.0 * np.pi * t / LOOP)
        turn_world(model, channels, jab, key, "UpperChest", about(x, np.radians(-share * BREATH * breath)))
        turn_world(model, channels, jab, key, "Neck",
                   about(UP_AXIS, np.radians(share * HEAD_SWAY * np.sin(4.0 * np.pi * t / LOOP + 1.0)))
                   @ about(x, np.radians(share * HEAD_NOD * (down - 0.5))))
        # The head off the line, now and then.
        for at, side in SLIPS:
            lean = share * SLIP * side * slip(t - at)
            if lean:
                turn_world(model, channels, jab, key, "Spine",
                           about(z, np.radians(-0.6 * lean)) @ about(x, np.radians(0.2 * abs(lean))))
                turn_world(model, channels, jab, key, "Chest",
                           about(z, np.radians(-0.4 * lean)) @ about(x, np.radians(0.13 * abs(lean))))
        if not guard:
            turn_world(model, channels, jab, key, "Chest",
                       about(UP_AXIS, np.radians(-FEINT_TURN * feint(t - FEINT_AT))))
        # The feet stay where they stand: the legs take the bob.
        placed = pose_at(model, jab, channels, key)
        for name, _ in sides():
            foot = planted[name]
            knee = place_of(placed, model, name + "LowerLeg") - place_of(placed, model, name + "UpperLeg")
            two_bone(model, channels, placed, (name + "UpperLeg", name + "LowerLeg", name + "Foot"), foot,
                     knee / np.linalg.norm(knee), key)
            placed = pose_at(model, jab, channels, key)
        if not guard:
            loop_hands(model, channels, jab, key, t, share)
            continue
        # The chin tucked, the fists up in front of the face.
        turn_world(model, channels, jab, key, "Neck", about(x, np.radians(TUCK)))
        placed = pose_at(model, jab, channels, key)
        head = place_of(placed, model, "Head")
        for name, sign in sides():
            target = head + COVER * np.array([sign, 1.0, 1.0]) - (np.array([0.0, REAR_LOWER, 0.0])
                                                                 if sign < 0 else 0.0)
            two_bone(model, channels, placed, (name + "UpperArm", name + "LowerArm", name + "Hand"), target,
                     ELBOW * np.array([sign, 1.0, 1.0]), key)
            placed = pose_at(model, jab, channels, key)
            # The knuckles up and the palm turned in, toward the face.
            hand = place_of(placed, model, name + "MiddleProximal") - place_of(placed, model, name + "Hand")
            want = np.array([-sign * 0.25, 1.0, 0.35])
            turn_world(model, channels, jab, key, name + "Hand", turn_between(hand, want))
            placed = pose_at(model, jab, channels, key)
        loop_hands(model, channels, jab, key, t, share)
    return times, channels


def loop_hands(model, channels, take, key, t, share):
    """Each fist round its small loop (`HANDS`), the elbow bending the way
    it bends now."""
    placed = pose_at(model, take, channels, key)
    hips = placed[model.names["Hips"]][:3, :3]
    for (name, sign), size, phase in zip(sides(), HANDS, (0.0, 2.0 * np.pi / 3.0)):
        a = 2.0 * np.pi * t / HAND_LOOP + phase
        offset = share * size * np.array([sign * np.cos(a), np.sin(a), np.sin(a + 1.0)])
        if sign > 0 and share == 1.0:
            offset = offset + FEINT * feint(t - FEINT_AT) * np.array([0.0, 0.15, 1.0])
        shoulder = place_of(placed, model, name + "UpperArm")
        elbow = place_of(placed, model, name + "LowerArm")
        hand = place_of(placed, model, name + "Hand")
        pole = elbow - (shoulder + hand) / 2.0
        two_bone(model, channels, placed, (name + "UpperArm", name + "LowerArm", name + "Hand"),
                 hand + hips @ offset, pole / max(np.linalg.norm(pole), 1e-9), key)
        placed = pose_at(model, take, channels, key)


def slip(t):
    """How far into a slip `t` seconds after it starts: in over its first
    third, eased, and back over the rest; 0 outside it."""
    if t <= 0.0 or t >= SLIP_TIME:
        return 0.0
    u = t / SLIP_TIME
    s = u / 0.3 if u < 0.3 else 1.0 - (u - 0.3) / 0.7
    return s * s * (3.0 - 2.0 * s)


def feint(t):
    """How far out a feint's fist is `t` seconds after it starts: quickly
    out over its first third and back; 0 outside it."""
    if t <= 0.0 or t >= FEINT_TIME:
        return 0.0
    u = t / FEINT_TIME
    s = u / 0.35 if u < 0.35 else 1.0 - (u - 0.35) / 0.65
    return s * s * (3.0 - 2.0 * s)


def turn_between(a, b):
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    axis = np.cross(a, b)
    s = np.linalg.norm(axis)
    if s < 1e-9:
        return np.eye(3)
    return about(axis / s, np.arctan2(s, np.dot(a, b)))


def marked(model, mark=MARK):
    return max((node.get("extras") or {}).get(mark, 0) for node in model.json["nodes"])


def mark(model):
    top = model.json["skins"][0]["joints"][0] if model.json.get("skins") else model.names["Root"]
    while top in model.parent:
        top = model.parent[top]
    model.json["nodes"][top].setdefault("extras", {})[MARK] = VERSION


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    args = parser.parse_args()
    path = os.path.join(args.folder, ANIMATIONS)
    model = File(path)
    if marked(model) >= VERSION:
        print(f"fight_stance: {ANIMATIONS} already has the stance and guard")
        return
    if args.check:
        print(f"fight_stance: {ANIMATIONS} has no stance or guard")
        sys.exit(1)
    names = {a["name"] for a in model.json["animations"]}
    if marked(model) or names & {STANCE_TAKE, GUARD_TAKE}:
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    import hang
    import hinges
    if marked(model, hinges.MARK) < hinges.VERSION:
        raise ValueError(f"{path}: run hinges.py first")
    if marked(model, hang.MARK) < hang.VERSION:
        raise ValueError(f"{path}: run hang.py first")
    written = {"done": {}, "users": hinges.users(model)}
    for name, guard in ((STANCE_TAKE, False), (GUARD_TAKE, True)):
        times, channels = build(model, guard)
        add(model, name, times, channels)
        report = hinges.settle_take(model, model.json["animations"][-1], hinges.limbs_of(model), written)
        print(hinges.summary(name, report))
        print(f"fight_stance: {name}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
