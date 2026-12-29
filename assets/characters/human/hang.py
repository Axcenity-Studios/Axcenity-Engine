"""Adds hanging from a ledge to the starter takes: `Hang`, held while the
character controller hangs from a ledge with `LedgeGrab` on, and
`ShimmyLeft` and `ShimmyRight`, played while it goes along the ledge
(`crates/character/src/climb.rs`).

The library has no hang: a character hanging from a ledge stood in its
idle, feet dangling, while the game's hand placement (`anim` `hands.rs`)
bent its standing arms up to the top, the elbows splayed out above the
shoulders (seen on a frame strip, 2026-12-29). A person hanging from a
ledge hangs from nearly straight arms, the shoulders drawn up, the body
against the wall below the hands and the legs loose under it, knees a
little bent and toes down, looking up at the top; it sways a little.
Going along the ledge they go hand over hand, the hips and legs trailing
the way they go.

The takes are keyed where the controller holds the body (`climb.rs`
`shimmy`: the top of its box at the ledge's top, the box `FACE` from the
wall): the ledge's top is `TOP` over the feet's ground and its face
`FACE` ahead, on the default character. At each key, from the idle's
pose (`IDLE`):

- The body hangs `DROP` lower and `FORWARD` nearer the wall, swaying back
  off it and side to side over `SWAY`'s seconds (`SWAY_BACK`,
  `SWAY_SIDE`); the collarbones are drawn up (`SHRUG`) and the head looks
  up at the top (`LOOK_UP`).
- Each hand holds the corner `APART` across (v2, 2026-12-29): the palm
  on the corner, turned `WRAP` degrees from facing down toward the wall,
  the fingers over the top, the elbow toward `ELBOW` (out and back from
  the wall). The game puts it on the real ledge and hooks the fingers
  over the top. Holding the corner brings the wrists about 7 cm under the
  top, so the body hangs that much lower than v1 did, keeping the arms
  near straight.
- The legs hang under the hips, knees bent `KNEE` degrees, the feet a
  little back (`FEET_BACK`) and pointed (`TOES`).
- Shimmying (`SHIMMY_SPEED` along the ledge, a stride of each hand in
  `CYCLE` seconds), each hand holds while the body goes past it and reaches
  on past its place (`REACH_SHARE` of the cycle), lifted `LIFT` off the
  top, the other hand half a cycle later; the hips and legs trail the way
  it goes by `TRAIL`. The game steps the hands itself (`hands.rs`
  `hang_grips`) when HandPlacement is on, at whatever speed it goes.

    python hang.py            (no Blender needed)
    python hang.py --check

It adds the takes to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_hang` on the armature) so a second run changes
nothing. Run it after `hinges.py`, `vault.py` and `land_roll.py`: it bends
its own takes' elbows and knees on their hinges as `hinges.py` did the
others' (`hinges.settle_take`). Then copy the file into the sample
projects as `animations.py` says (test
`the_hang_reaches_up_to_the_ledge_and_shimmies_hand_over_hand`,
`crates/project/src/default_humanoid.rs`).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402
from jump_natural import Take, add, pose_at, smoothstep  # noqa: E402
from posture import about  # noqa: E402
from vault import axis_angle, between, palm_down, place_of, turn_world, two_bone  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_hang", 2
HANG, LEFT, RIGHT = "Hang", "ShimmyLeft", "ShimmyRight"
#: The pose it starts from: the idle's first.
IDLE = ("Idle", 0.0)
#: The ledge's top over the feet's ground and its face ahead of the body's
#: middle, in metres, where the controller holds the default character
#: (its box 5 units high, 0.6 units from the face; 2.85 units a metre).
TOP, FACE = 1.755, 0.21
#: How much lower than standing the body hangs, and how much nearer the
#: wall: arms nearly straight, the chest a few centimetres off it.
DROP, FORWARD = 0.23, 0.03
#: Each hand holds the corner (`hands.rs` `WRAP`, 2026-12-29, v2): `APART`
#: across from the body's middle, the palm on the corner turned `WRAP`
#: degrees from facing down toward facing the wall, the fingers over the
#: top; the hand's joint `PALM_BACK` back along the hand from the middle of
#: the palm and `PALM_OFF` off its skin (metres).
APART, WRAP, PALM_BACK, PALM_OFF = 0.38, 65.0, 0.052, 0.02
#: Which way each elbow bends (the left's; the right's is mirrored): out
#: to the side and a little back from the wall.
ELBOW = np.array([1.0, -0.15, -0.3])
#: Degrees the collarbones are drawn up and the head looks up.
SHRUG, LOOK_UP = 14.0, 12.0
#: The legs: knees bent this many degrees, the ankles this far back of the
#: hips and this far out, the feet pointed this many degrees.
KNEE, FEET_BACK, FEET_OUT, TOES = 14.0, 0.06, 0.03, 30.0
#: The hang sways back off the wall by up to `SWAY_BACK` metres and side to
#: side by `SWAY_SIDE` degrees over `SWAY` seconds (the take's length).
SWAY, SWAY_BACK, SWAY_SIDE = 3.0, 0.015, 1.2
#: Shimmying: how fast it goes along (metres a second; the Natural
#: preset's `ClimbSpeed` of 2 units), the seconds a hand takes to step and
#: hold once, the share of that it is off the top reaching on, lifted
#: `LIFT` metres, and the degrees the hips and legs trail the way it goes.
SHIMMY_SPEED, CYCLE, REACH_SHARE, LIFT = 0.7, 0.62, 0.3, 0.035
TRAIL = 5.0
RATE = 30.0


def sides():
    return (("Left", 1.0), ("Right", -1.0))


def hand_offset(t, sign, way):
    """Where a shimmying hand is across from its place (metres along the
    ledge, the character's left positive) and how far it is lifted (0 to
    1), `t` seconds into the cycle; the leading hand (`sign` the way it
    goes, `way`) steps first, the other half a cycle later."""
    if way == 0.0:
        return 0.0, 0.0
    phase = (t / CYCLE + (0.0 if sign == way else 0.5)) % 1.0
    holding = SHIMMY_SPEED * CYCLE * (1.0 - REACH_SHARE)
    if phase < REACH_SHARE:
        u = phase / REACH_SHARE
        return way * holding * (smoothstep(0.0, 1.0, u) - 0.5), np.sin(np.pi * u)
    u = (phase - REACH_SHARE) / (1.0 - REACH_SHARE)
    return way * holding * (0.5 - u), 0.0


def build(model, way):
    """One take's keys, {(node, path): values}, at `times`: hanging still
    (`way` 0) or shimmying to its left (1) or right (-1)."""
    calm = Take(model, IDLE[0])
    seconds = SWAY if way == 0.0 else CYCLE
    times = np.linspace(0.0, seconds, int(round(seconds * RATE)) + 1)
    keyed = sorted(k for k in calm.channels if k[1] != "scale")
    channels = {k: np.array([calm.at(*k, IDLE[1])] * len(times)) for k in keyed}
    names = model.names
    hips = names["Hips"]
    if (hips, "translation") not in channels:
        channels[(hips, "translation")] = np.array([calm.at(hips, "translation", IDLE[1])] * len(times))
    import hinges
    legs = {limb.side: limb for limb in hinges.limbs_of(model) if limb.kind == "leg"}
    x, y, z = np.eye(3)
    for key, t in enumerate(times):
        swing = 2.0 * np.pi * t / SWAY
        back = SWAY_BACK * (0.5 - 0.5 * np.cos(swing)) if way == 0.0 else 0.0
        placed = pose_at(model, calm, channels, key)
        above = placed[model.parent[hips]][:3, :3] if hips in model.parent else np.eye(3)
        channels[(hips, "translation")][key] = channels[(hips, "translation")][key] + above.T @ np.array(
            [0.0, -DROP, FORWARD - back])
        # Side to side, or trailing the way it goes: about the hips' front.
        side = SWAY_SIDE * np.sin(swing) if way == 0.0 else -way * TRAIL
        turn_world(model, channels, calm, key, "Hips", about(z, np.radians(side)))
        # The chest back upright over the trailing hips, the shoulders up.
        turn_world(model, channels, calm, key, "Chest", about(z, np.radians(-side * 0.7)))
        for name, sign in sides():
            raise_up = [about(z, sign * s * np.radians(SHRUG)) for s in (1.0, -1.0)]
            turn_world(model, channels, calm, key, name + "Shoulder",
                       max(raise_up, key=lambda turn: trial_height(model, calm, channels, key, name + "Shoulder",
                                                                   turn, name + "UpperArm")))
        # The head looks up at the top.
        ups = [about(x, s * np.radians(LOOK_UP)) for s in (1.0, -1.0)]
        turn_world(model, channels, calm, key, "Neck",
                   max(ups, key=lambda turn: trial_facing_up(model, calm, channels, key, "Neck", turn)))
        # The hands on the top.
        for name, sign in sides():
            across, lift = hand_offset(t, sign, way)
            wrap = np.radians(WRAP)
            palm = -y * np.cos(wrap) + z * np.sin(wrap)
            ahead = z * np.cos(wrap) + y * np.sin(wrap)
            corner = np.array([sign * APART / 2 + across, TOP + lift * LIFT, FACE])
            target = corner - ahead * PALM_BACK - palm * PALM_OFF
            placed = pose_at(model, calm, channels, key)
            pole = ELBOW * np.array([sign, 1.0, 1.0])
            two_bone(model, channels, placed, (name + "UpperArm", name + "LowerArm", name + "Hand"), target, pole, key)
            placed = pose_at(model, calm, channels, key)
            facing = between(palm_down(model, placed, name), palm)
            turn_world(model, channels, calm, key, name + "Hand", about(*axis_angle(facing, 1.0)))
            placed = pose_at(model, calm, channels, key)
            fingers = place_of(placed, model, name + "MiddleProximal") - place_of(placed, model, name + "Hand")
            fingers = fingers - palm * (fingers @ palm)
            turn = between(fingers / np.linalg.norm(fingers), ahead)
            turn_world(model, channels, calm, key, name + "Hand", turn)
        # The legs hang loose.
        for name, sign in sides():
            placed = pose_at(model, calm, channels, key)
            hip, knee, ankle = (place_of(placed, model, name + b) for b in ("UpperLeg", "LowerLeg", "Foot"))
            upper, lower = np.linalg.norm(knee - hip), np.linalg.norm(ankle - knee)
            reach = np.sqrt(upper ** 2 + lower ** 2 + 2 * upper * lower * np.cos(np.radians(KNEE)))
            hips_turn = placed[hips][:3, :3] @ np.linalg.inv(pose_at(model, calm, {
                k: v[key:key + 1] for k, v in channels.items() if k != (hips, "rotation")}, 0)[hips][:3, :3])
            down = hips_turn @ np.array([sign * FEET_OUT, -1.0, -FEET_BACK])
            target = hip + reach * down / np.linalg.norm(down)
            two_bone(model, channels, placed, (name + "UpperLeg", name + "LowerLeg", name + "Foot"), target,
                     hips_turn @ z, key, limb=legs[name], free=1.0)
            points = [about(x, s * np.radians(TOES)) for s in (1.0, -1.0)]
            turn_world(model, channels, calm, key, name + "Foot",
                       min(points, key=lambda turn: trial_height(model, calm, channels, key, name + "Foot",
                                                                 turn, name + "Toes")))
    return times, channels


def trial(model, calm, channels, key, bone, turn):
    tried = {k: v[key:key + 1].copy() for k, v in channels.items()}
    turn_world(model, calm=calm, channels=tried, key=0, name=bone, turn=turn)
    return pose_at(model, calm, tried, 0)


def trial_height(model, calm, channels, key, bone, turn, of):
    return place_of(trial(model, calm, channels, key, bone, turn), model, of)[1]


def trial_facing_up(model, calm, channels, key, bone, turn):
    return trial(model, calm, channels, key, bone, turn)[model.names["Head"]][1, 2]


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
        print(f"hang: {ANIMATIONS} already has the hang")
        return
    if args.check:
        print(f"hang: {ANIMATIONS} has no hang")
        sys.exit(1)
    names = {a["name"] for a in model.json["animations"]}
    if marked(model) or names & {HANG, LEFT, RIGHT}:
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    import hinges
    import land_roll
    if marked(model, hinges.MARK) < hinges.VERSION:
        raise ValueError(f"{path}: run hinges.py first")
    if marked(model, land_roll.MARK) < land_roll.VERSION:
        raise ValueError(f"{path}: run land_roll.py first")
    written = {"done": {}, "users": hinges.users(model)}
    for name, way in ((HANG, 0.0), (LEFT, 1.0), (RIGHT, -1.0)):
        times, channels = build(model, way)
        add(model, name, times, channels)
        report = hinges.settle_take(model, model.json["animations"][-1], hinges.limbs_of(model), written)
        print(hinges.summary(name, report))
        print(f"hang: {name}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
