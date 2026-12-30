"""Adds `FightStanceEasy`: a boxer's stance between exchanges, made from
`FightStance` (`fight_stance.py`), which the Fighter fades it in over once
nothing has happened for a moment (`crates/gameplay/src/combat_system.rs`).

In the hand combat films (2026-12-29) both fighters stood in the same bent
stance from blow to blow, which looked rigid. Between exchanges a boxer
settles a little: they stand a touch taller (`STRAIGHTEN`), the hands
drop a little (`LOWER`), the weight rocks slowly back onto the rear foot
and on toward the lead (`ROCK_BACK`, `ROCK_ON`, once over the loop, on
top of the stance's own shifts) and they breathe, the chest lifting and the shoulders rising with
each breath (`BREATH`, `SHOULDERS`, twice over the loop), the head kept
level (`HEAD_LEVEL`). The feet stay where the stance's are.

It keeps the stance's loop (4.4 s) and starts where it starts, so the two
can be faded into each other at the same time in the loop.

    python stance_breath.py            (no Blender needed)
    python stance_breath.py --check

It adds the take to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_stance_breath`) so a second run changes nothing. Run it
after `contact_reactions.py`, then copy the file into the sample projects
as `animations.py` says (test
`the_easy_stance_breathes_and_shifts_its_weight_with_the_feet_still`,
`crates/project/src/default_humanoid.rs`).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402
from jump_natural import Take, add, pose_at  # noqa: E402
from posture import about  # noqa: E402
from vault import place_of, turn_world, two_bone  # noqa: E402

import contact_reactions  # noqa: E402
import hit_reactions  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_stance_breath", 1
STANCE, TAKE = "FightStance", "FightStanceEasy"
RATE = 30.0
UP, LEFT, AHEAD = np.array([0.0, 1.0, 0.0]), np.array([1.0, 0.0, 0.0]), np.array([0.0, 0.0, 1.0])

#: Degrees the spine and chest straighten (it stands a little taller;
#: the stance's rear leg is nearly straight, so the hips can't rise).
STRAIGHTEN = (("Spine", 3.0), ("Chest", 2.0))
#: Degrees the upper arms turn down (the hands a little lower and nearer;
#: part of it makes up for the straightened chest, which lifts them).
LOWER = 14.0
#: Metres the weight rocks back onto the rear foot (sitting into its
#: knee) and on toward the lead, once over the loop: the stance's rear
#: leg is nearly straight, so it goes forward much less than back.
ROCK_BACK, ROCK_ON = 0.05, 0.012
#: Each breath (two over the loop): degrees the upper chest lifts back
#: and the shoulders rise, and the share of the chest's lift the neck
#: takes back so the head stays level.
BREATH, SHOULDERS, HEAD_LEVEL = 3.5, 5.0, 0.8


def build(model):
    """The take's keys, {(node, path): values}, at `times`."""
    stance = Take(model, STANCE)
    loop = stance.duration
    times = np.linspace(0.0, loop, int(round(loop * RATE)) + 1)
    keyed = hit_reactions.keyed(stance)
    channels = {k: np.array([stance.at(*k, t) for t in times]) for k in keyed}
    hips = model.names["Hips"]
    for key, t in enumerate(times):
        placed = pose_at(model, stance, channels, key)
        feet = {side: place_of(placed, model, side + "Foot") for side in ("Left", "Right")}
        line = feet["Left"] - feet["Right"]
        line = np.array([line[0], 0.0, line[2]]) / max(np.hypot(line[0], line[2]), 1e-9)
        rock = np.sin(2.0 * np.pi * t / loop)
        rock = rock * (ROCK_ON if rock > 0.0 else ROCK_BACK)
        breath = 0.5 - 0.5 * np.cos(4.0 * np.pi * t / loop)
        above = placed[model.parent[hips]][:3, :3] if hips in model.parent else np.eye(3)
        channels[(hips, "translation")][key] = channels[(hips, "translation")][key] + above.T @ (
            rock * line)
        # A turn about the body's left by a negative angle takes the chest
        # back (up); about ahead, a positive one lifts the left shoulder.
        for bone, degrees in STRAIGHTEN:
            turn_world(model, channels, stance, key, bone, about(LEFT, np.radians(-degrees)))
        turn_world(model, channels, stance, key, "UpperChest", about(LEFT, np.radians(-BREATH * breath)))
        turn_world(model, channels, stance, key, "Neck", about(LEFT, np.radians(HEAD_LEVEL * BREATH * breath)))
        turn_world(model, channels, stance, key, "LeftShoulder", about(AHEAD, np.radians(SHOULDERS * breath)))
        turn_world(model, channels, stance, key, "RightShoulder", about(AHEAD, np.radians(-SHOULDERS * breath)))
        for side in ("Left", "Right"):
            turn_world(model, channels, stance, key, side + "UpperArm", about(LEFT, np.radians(LOWER)))
        # The feet stay where the stance's stand: the legs take the rest.
        placed = pose_at(model, stance, channels, key)
        for side in ("Left", "Right"):
            knee = place_of(placed, model, side + "LowerLeg") - place_of(placed, model, side + "UpperLeg")
            two_bone(model, channels, placed, (side + "UpperLeg", side + "LowerLeg", side + "Foot"), feet[side],
                     knee / np.linalg.norm(knee), key)
            placed = pose_at(model, stance, channels, key)
    return times, channels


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
    if hit_reactions.marked(model, MARK) >= VERSION:
        print(f"stance_breath: {ANIMATIONS} already has the easy stance")
        return
    if args.check:
        print(f"stance_breath: {ANIMATIONS} has no easy stance")
        sys.exit(1)
    if hit_reactions.marked(model, MARK) or TAKE in {a["name"] for a in model.json["animations"]}:
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    if hit_reactions.marked(model, contact_reactions.MARK) < contact_reactions.VERSION:
        raise ValueError(f"{path}: run contact_reactions.py first")
    import hinges
    written = {"done": {}, "users": hinges.users(model)}
    times, channels = build(model)
    add(model, TAKE, times, channels)
    report = hinges.settle_take(model, model.json["animations"][-1], hinges.limbs_of(model), written)
    print(hinges.summary(TAKE, report))
    print(f"stance_breath: {TAKE}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
