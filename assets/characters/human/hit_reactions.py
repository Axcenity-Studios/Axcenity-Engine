"""Adds a boxer's reactions to a blow, from `FightStance` (`fight_stance.py`):
`BoxingHitHead` for a straight blow to the face, and `BoxingHitLeft` and
`BoxingHitRight` for one that lands on that side of the head (a hook), and
`BoxingHitBack` for one from behind. The
Fighter plays them on a fighter in the stance instead of the library's
`HitReact` and `HitHead` (`crates/gameplay/src/combat_system.rs`).

The library's reactions are a standing body's: struck, its arms swing down
and out to the waist (seen on the Hand Combat sample's side-view strips,
2026-12-29). A boxer's guard stays up and the head and shoulders give way
the way the blow goes:

- `BoxingHitHead`: the head snaps back (`NECK`), the upper chest goes with
  it a little (`CHEST`), the chin comes up, and it all comes back to the
  stance.
- `BoxingHitLeft`, struck on its left: the head turns and tips away to the
  right (`TURN`, `TIP`), the shoulders turn with it (`SHOULDERS`), and back.
  `BoxingHitRight` is the same the other way.
- `BoxingHitBack`, struck from behind: the head is knocked forward and down
  (`FORWARD`), the upper chest goes with it (`CHEST_FORWARD`), and back.

Each is the full give of a hard blow. The Fighter plays a light one (a jab)
at under half weight over the stance, so a cross or hook moves the head
and shoulders about twice as far as a jab (version 2, 2026-12-29: version 1
gave way 26 degrees at the neck for a cross and 0.7 of that for a jab, and
on the sample's strips the blows looked alike).

The arms keep the stance's guard: they ride on the chest, so the fists stay
at the face. The legs and feet don't move: the Fighter's push moves the
body back, a light blow too, so the one struck gives ground with a step
rather than bending away. Version 3 (2026-12-29, beside real boxers):
the upper chest gives way less to a straight blow (9 degrees, was 15) and
the neck 30 (was 34), since the body now goes back with it.

    python hit_reactions.py            (no Blender needed)
    python hit_reactions.py --check

It adds the takes to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_hit_reactions`) so a second run changes nothing. Run it
after `body_blows.py`, then copy the file into the sample projects as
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

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_hit_reactions", 3
STANCE = "FightStance"
RATE = 60.0
#: The file's axes: up, the body's left (+X) and ahead (+Z).
UP, LEFT, AHEAD = np.array([0.0, 1.0, 0.0]), np.array([1.0, 0.0, 0.0]), np.array([0.0, 0.0, 1.0])

#: Seconds each takes, and how much of the reaction is on (0 to 1): at once
#: as the blow lands, held a moment, then eased back to the stance.
SECONDS = 0.5
GIVE = ((0.0, 0.0), (0.05, 1.0), (0.13, 0.85), (0.3, 0.3), (0.45, 0.0), (SECONDS, 0.0))
#: Degrees, for a straight blow: the neck back, the upper chest back.
NECK, CHEST = 30.0, 9.0
#: Degrees, for a blow on one side: the head turned away and tipped away,
#: the shoulders turned with it, the neck back a little.
TURN, TIP, SHOULDERS, SIDE_BACK = 55.0, 20.0, 22.0, 8.0
#: Degrees, for a blow from behind: the neck forward and the upper chest.
FORWARD, CHEST_FORWARD = 30.0, 12.0


def at(points, t):
    return float(curve(points, t))


def keyed(take):
    return sorted(k for k in take.channels if k[1] != "scale")


def reaction(model, way):
    """`way` is "head", "back", or the side struck: "left" or "right"."""
    stance = Take(model, STANCE)
    times = np.linspace(0.0, SECONDS, int(round(SECONDS * RATE)) + 1)
    channels = {k: np.array([stance.at(*k, 0.0)] * len(times)) for k in keyed(stance)}
    # Struck on the left, the head goes right: a turn about up by a
    # negative angle turns ahead toward the body's right.
    away = {"head": 0.0, "back": 0.0, "left": -1.0, "right": 1.0}[way]
    for key, t in enumerate(times):
        g = at(GIVE, t)
        if g < 1e-4:
            continue
        if way == "head":
            turn_world(model, channels, stance, key, "UpperChest", about(LEFT, np.radians(-CHEST * g)))
            turn_world(model, channels, stance, key, "Neck", about(LEFT, np.radians(-NECK * g)))
        elif way == "back":
            # Forward and down is a turn about the body's left by a
            # positive angle (ahead goes toward -Y).
            turn_world(model, channels, stance, key, "UpperChest", about(LEFT, np.radians(CHEST_FORWARD * g)))
            turn_world(model, channels, stance, key, "Neck", about(LEFT, np.radians(FORWARD * g)))
        else:
            turn_world(model, channels, stance, key, "UpperChest", about(UP, np.radians(away * SHOULDERS * g)))
            # Tipping toward the right shoulder is a turn about ahead by a
            # positive angle (up goes toward -X).
            turn_world(model, channels, stance, key, "Neck",
                       about(AHEAD, np.radians(-away * TIP * g))
                       @ about(LEFT, np.radians(-SIDE_BACK * g))
                       @ about(UP, np.radians(away * TURN * g)))
    return times, channels


def marked(model, mark=MARK):
    return max((node.get("extras") or {}).get(mark, 0) for node in model.json["nodes"])


def mark(model):
    top = model.json["skins"][0]["joints"][0] if model.json.get("skins") else model.names["Root"]
    while top in model.parent:
        top = model.parent[top]
    model.json["nodes"][top].setdefault("extras", {})[MARK] = VERSION


TAKES = (
    ("BoxingHitHead", "head"),
    ("BoxingHitLeft", "left"),
    ("BoxingHitRight", "right"),
    ("BoxingHitBack", "back"),
)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    args = parser.parse_args()
    path = os.path.join(args.folder, ANIMATIONS)
    model = File(path)
    if marked(model) >= VERSION:
        print(f"hit_reactions: {ANIMATIONS} already has the boxer's hit reactions")
        return
    if args.check:
        print(f"hit_reactions: {ANIMATIONS} has no boxer's hit reactions")
        sys.exit(1)
    if marked(model) or {a["name"] for a in model.json["animations"]} & {name for name, _ in TAKES}:
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    import body_blows
    import hinges
    if marked(model, body_blows.MARK) < body_blows.VERSION:
        raise ValueError(f"{path}: run body_blows.py first")
    written = {"done": {}, "users": hinges.users(model)}
    for name, way in TAKES:
        times, channels = reaction(model, way)
        add(model, name, times, channels)
        report = hinges.settle_take(model, model.json["animations"][-1], hinges.limbs_of(model), written)
        print(hinges.summary(name, report))
        print(f"hit_reactions: {name}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
