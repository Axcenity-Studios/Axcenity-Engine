"""Adds two more of a boxer's reactions, so each kind of blow lands
differently (2026-12-29:
in the hand combat films the one struck kept the same upright guard):

- `BoxingBlocked`, a punch taken on the raised guard, made from `Guard`
  (`fight_stance.py`), which it plays over: the forearms are
  driven back toward the face (the upper arms turned back, `PUSH`), the
  upper body rocks back with them (`ROCK`, `ROCK_CHEST`) and the chin tucks
  behind the gloves (`TUCK`), then it all comes back.
- `BoxingHitBody`, a blow to the body, made from `FightStance`: it folds forward at the waist
  (`FOLD`, shared down the spine; the feet stay put), the elbows
  come down to cover the ribs (`COVER`) and the head stays up, eyes on the
  one who hit it (`HEAD_UP`), then it straightens.

The Fighter plays them in place of `BoxingHitHead` (a blocked blow, a body
shot) on a fighter in the stance (`crates/gameplay/src/combat_system.rs`).
Like `hit_reactions.py`'s takes, each is the give of a hard blow; a light
one plays it at part weight.

    python contact_reactions.py            (no Blender needed)
    python contact_reactions.py --check

It adds the takes to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_contact_reactions`) so a second run changes nothing. Run
it after `hit_reactions.py`, then copy the file into the sample projects as
`animations.py` says (test `the_boxing_hit_reactions_keep_the_guard_up`,
`crates/project/src/default_humanoid.rs`).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402
from jump_natural import Take, add  # noqa: E402
from posture import about  # noqa: E402
from vault import curve, turn_world  # noqa: E402

import hit_reactions  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_contact_reactions", 1
STANCE, GUARD = "FightStance", "Guard"
RATE = 60.0
UP, LEFT = np.array([0.0, 1.0, 0.0]), np.array([1.0, 0.0, 0.0])

#: A blocked blow: seconds, and how much of it is on over them (quick, as
#: the glove is struck, and back).
BLOCK_SECONDS = 0.45
BLOCK_GIVE = ((0.0, 0.0), (0.04, 1.0), (0.12, 0.8), (0.28, 0.25), (0.4, 0.0), (BLOCK_SECONDS, 0.0))
#: Degrees: the upper chest and chest back, the upper arms turned back
#: about the shoulder (the fists go back and up, toward the face), the
#: neck forward (the chin down).
ROCK, ROCK_CHEST, PUSH, TUCK = 11.0, 4.0, 14.0, 9.0

#: A body shot: it folds at once, stays folded a moment, and straightens
#: more slowly than a head snaps back.
BODY_SECONDS = 0.7
BODY_GIVE = ((0.0, 0.0), (0.07, 1.0), (0.22, 0.9), (0.45, 0.35), (0.62, 0.0), (BODY_SECONDS, 0.0))
#: Degrees: forward at the spine, chest and upper chest (the fold), the
#: neck back up by part of it (the eyes stay up), the upper arms turned
#: down and in (the elbows cover the ribs).
FOLD = (("Spine", 12.0), ("Chest", 10.0), ("UpperChest", 6.0))
HEAD_UP, COVER = 14.0, 10.0


def at(points, t):
    return float(curve(points, t))


def reaction(model, way):
    """`way` is "blocked" or "body"."""
    # Made from the pose it plays over: a whole pose from the stance,
    # played over the guard, pulled the fists down toward the stance's.
    stance = Take(model, GUARD if way == "blocked" else STANCE)
    seconds = BLOCK_SECONDS if way == "blocked" else BODY_SECONDS
    give = BLOCK_GIVE if way == "blocked" else BODY_GIVE
    times = np.linspace(0.0, seconds, int(round(seconds * RATE)) + 1)
    channels = {k: np.array([stance.at(*k, 0.0)] * len(times)) for k in hit_reactions.keyed(stance)}
    for key, t in enumerate(times):
        g = at(give, t)
        if g < 1e-4:
            continue
        # A turn about the body's left by a positive angle takes ahead
        # down: forward; a negative one, back.
        if way == "blocked":
            turn_world(model, channels, stance, key, "Chest", about(LEFT, np.radians(-ROCK_CHEST * g)))
            turn_world(model, channels, stance, key, "UpperChest", about(LEFT, np.radians(-ROCK * g)))
            for side in ("Left", "Right"):
                turn_world(model, channels, stance, key, side + "UpperArm", about(LEFT, np.radians(-PUSH * g)))
            turn_world(model, channels, stance, key, "Neck", about(LEFT, np.radians(TUCK * g)))
        else:
            for bone, degrees in FOLD:
                turn_world(model, channels, stance, key, bone, about(LEFT, np.radians(degrees * g)))
            turn_world(model, channels, stance, key, "Neck", about(LEFT, np.radians(-HEAD_UP * g)))
            for side, inward in (("Left", -1.0), ("Right", 1.0)):
                turn_world(model, channels, stance, key, side + "UpperArm",
                           about(UP, np.radians(inward * COVER * g)) @ about(LEFT, np.radians(COVER * g)))
    return times, channels


TAKES = (
    ("BoxingBlocked", "blocked"),
    ("BoxingHitBody", "body"),
)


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
        print(f"contact_reactions: {ANIMATIONS} already has the blocked and body reactions")
        return
    if args.check:
        print(f"contact_reactions: {ANIMATIONS} has no blocked and body reactions")
        sys.exit(1)
    if hit_reactions.marked(model, MARK) or {a["name"] for a in model.json["animations"]} & {n for n, _ in TAKES}:
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    if hit_reactions.marked(model) < hit_reactions.VERSION:
        raise ValueError(f"{path}: run hit_reactions.py first")
    import hinges
    written = {"done": {}, "users": hinges.users(model)}
    for name, way in TAKES:
        times, channels = reaction(model, way)
        add(model, name, times, channels)
        report = hinges.settle_take(model, model.json["animations"][-1], hinges.limbs_of(model), written)
        print(hinges.summary(name, report))
        print(f"contact_reactions: {name}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
