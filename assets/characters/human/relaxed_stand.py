"""Stands the starter `Idle` the way a person stands at ease.

Every standing take in the library stands in the same ready stance: the
body turned 13 degrees to the right, the right foot 0.42 m behind the
left and turned out 44 degrees, the feet 0.41 m apart across, the upper
back rounded and the head pushed 6.6 cm in front of the shoulders. From
the side the character looked set to start a race (coordinator's review,
2026-12-26). A person standing at ease faces the way they look, stands
with the feet under the hips, one a little ahead, the weight mostly on
one leg, the pelvis dropping a little on the other side and the
shoulders tilting back against it, the ears over the shoulders; and now
and then shifts the weight to the other leg.

`relaxed_stand.py` builds the `Idle` again from the library's (its
breathing, arm and head movement kept, `LOOPS` times over) and at each
key:

- turns the hips and all above them to face ahead (`FACING`), the head
  kept where it looked;
- turns the spine and neck toward the human base's own upright rest
  (`UPRIGHT`: each bone's turn about the line across the body, worked
  out once from the library's first pose, so its breathing stays), the
  head kept level as it was;
- places the hips over the leg that holds the weight (`SHIFT` across,
  `DROP` degrees down on the free side, the chest leaning back so the
  head goes only `HEAD_FOLLOWS` of the way), the weight moving from the right leg to the left and back
  (`SHIFTS`, start and end seconds), and the hips as high as the
  standing leg reaches with the knee a little soft (`KNEE`);
- reaches each leg for its foot's place (`FEET`: across, ahead, turned
  out), each foot keeping the Idle's height and pitch so the sole stays
  on the ground, the knee over the toes.

    python relaxed_stand.py            (no Blender needed)
    python relaxed_stand.py --check

It rewrites the `Idle` in `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_relaxed_stand` on the armature) so a second run changes
nothing. Run it after `relaxed_arms.py` and before `jog_stop.py`, whose
stops end on the Idle, then copy the file into the sample projects as
`animations.py` says (test `the_idle_stands_at_ease_with_the_feet_under_the_hips`,
`crates/project/src/default_humanoid.rs`).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402
from posture import about, matrix_quat, quat_matrix  # noqa: E402
from jump_natural import (  # noqa: E402
    Take, append, between, smoothstep, world_places,
)

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_relaxed_stand", 1
TAKE = "Idle"
RATE = 30.0
#: How many times the library's Idle plays through in the new one, so a
#: weight shift comes only now and then (the library's is 2.5 s).
LOOPS = 4
UP = np.array([0.0, 1.0, 0.0])
ACROSS = np.array([1.0, 0.0, 0.0])
AHEAD = np.array([0.0, 0.0, 1.0])
#: Degrees the hips stay turned from straight ahead (to the right).
FACING = 2.0
#: Each trunk bone's lean from its own place to the next, degrees forward
#: of upright, seen from the side: the human base's rest stands upright
#: (-8, -9, 17, 20); the library's Idle leans the lower back away
#: (-13) and rounds the upper back and neck forward (-3, 32, 25).
UPRIGHT = (("Spine", "Chest", -9.0), ("Chest", "UpperChest", -8.0),
           ("UpperChest", "Neck", 17.0), ("Neck", "Head", 19.0))
#: The bones that keep hanging as the library's did, only turned to face
#: ahead with the body, while the trunk comes upright under them.
HANGING = ("LeftUpperArm", "RightUpperArm")
#: Where each wrist hangs: metres across from the hips' middle (the
#: library's hung 0.30 to 0.34 out, the hands well clear of the body as if
#: about to draw; the thighs' outside is 0.17 out at that height), and the
#: elbow's bend, degrees short of straight. The hand keeps its turn on the
#: forearm, its palm toward the thigh.
WRIST_OUT = 0.23
ELBOW = 22.0
#: How far ahead of its hip joint each wrist hangs, metres: over the
#: thigh's side seam, not in front of the thigh.
WRIST_AHEAD = 0.0
#: Where each ankle stands, metres in the file's space (x across, to the
#: character's left; z ahead), and how far its toes turn out, degrees.
FEET = {"Left": (0.115, 0.06, 10.0), "Right": (-0.115, -0.03, 10.0)}
#: How far the hips move across over the leg that holds the weight,
#: metres; how far the free side drops, degrees; and how much of the
#: hips' move the head goes with (the chest leaning back against it).
SHIFT = 0.03
DROP = 3.0
HEAD_FOLLOWS = 0.4
#: The standing knee's bend, degrees short of straight.
KNEE = 4.0
#: Seconds into the take the weight goes from the right leg to the left,
#: and back.
SHIFTS = ((3.6, 4.9), (8.7, 10.0))


def weight(t):
    """Where the weight is at `t` seconds: -1 on the right leg, 1 on the
    left."""
    (a, b), (c, d) = SHIFTS
    return -1.0 + 2.0 * smoothstep(a, b, t) - 2.0 * smoothstep(c, d, t)


def flat(v):
    v = np.array([v[0], 0.0, v[2]])
    return v / np.linalg.norm(v)


def lean(a, b):
    """Degrees forward of upright from `a` to `b`, seen from the side."""
    d = b - a
    return np.degrees(np.arctan2(d[2], d[1]))


class Keys:
    """The new take's channels and the poses they make."""

    def __init__(self, model, source, times):
        self.model, self.source = model, source
        span = source.duration
        # The library's take over and over; its last key ends a pass.
        self.channels = {k: np.array([source.at(k[0], k[1], t % span if t < times[-1] else span) for t in times])
                         for k in source.channels}
        self.every = range(len(model.json["nodes"]))

    def first(self):
        """The same keys at the first only."""
        out = Keys.__new__(Keys)
        out.model, out.source, out.every = self.model, self.source, self.every
        out.channels = {k: v[:1].copy() for k, v in self.channels.items()}
        return out

    def pose(self, key):
        turns = {i: self.channels[(i, "rotation")][key] if (i, "rotation") in self.channels
                 else self.source.at(i, "rotation", 0.0) for i in self.every}
        places = {i: self.channels[(i, "translation")][key] if (i, "translation") in self.channels
                  else self.source.at(i, "translation", 0.0) for i in self.every}
        return world_places(self.model, turns, places)

    def set_world_turn(self, placed, key, name, world):
        """Gives bone `name` the turn `world` (3x3, file space) at `key`."""
        i = self.model.names[name]
        above = placed[self.model.parent[i]][:3, :3]
        above = above / np.linalg.norm(above, axis=0)
        self.channels[(i, "rotation")][key] = matrix_quat(above.T @ world)

    def turn_world(self, placed, key, name, turn):
        """Turns bone `name` by `turn` (3x3, about its own place) in the
        world at `key`."""
        i = self.model.names[name]
        now = placed[i][:3, :3] / np.linalg.norm(placed[i][:3, :3], axis=0)
        self.set_world_turn(placed, key, name, turn @ now)

    def move_world(self, placed, key, name, by):
        i = self.model.names[name]
        above = placed[self.model.parent[i]][:3, :3]
        self.channels[(i, "translation")][key] = self.channels[(i, "translation")][key] + np.linalg.solve(above, by)


def place(placed, model, name):
    return placed[model.names[name]][:3, 3].copy()


def turn(placed, model, name):
    m = placed[model.names[name]][:3, :3]
    return m / np.linalg.norm(m, axis=0)


def reach(keys, placed, key, side, ankle, foot_world):
    """Bends the leg on `side` so its ankle is at `ankle`, the knee
    pointing over the toes, the foot turned to `foot_world`."""
    model = keys.model
    a, b, c = (place(placed, model, side + bone) for bone in ("UpperLeg", "LowerLeg", "Foot"))
    upper, lower = np.linalg.norm(b - a), np.linalg.norm(c - b)
    to = ankle - a
    length = min(np.linalg.norm(to), upper + lower - 1e-4)
    way = to / np.linalg.norm(to)
    pole = flat(foot_world @ AHEAD)
    bent = pole - np.dot(pole, way) * way
    bent /= np.linalg.norm(bent)
    angle = np.arccos(np.clip((upper ** 2 + length ** 2 - lower ** 2) / (2 * upper * length), -1.0, 1.0))
    knee = a + upper * (np.cos(angle) * way + np.sin(angle) * bent)
    first = between(b - a, knee - a)
    second = between(first @ (c - b), a + way * length - knee)
    thigh = first @ turn(placed, model, side + "UpperLeg")
    shin = second @ first @ turn(placed, model, side + "LowerLeg")
    keys.set_world_turn(placed, key, side + "UpperLeg", thigh)
    placed = keys.pose(key)
    keys.set_world_turn(placed, key, side + "LowerLeg", shin)
    placed = keys.pose(key)
    keys.set_world_turn(placed, key, side + "Foot", foot_world)


def hang_arm(keys, placed, key, side, wrist):
    """Bends the arm on `side` so its wrist is at `wrist`, the elbow
    pointing back and a little out, the hand kept on the forearm."""
    model = keys.model
    a, b, c = (place(placed, model, side + bone) for bone in ("UpperArm", "LowerArm", "Hand"))
    upper, lower = np.linalg.norm(b - a), np.linalg.norm(c - b)
    to = wrist - a
    length = min(np.linalg.norm(to), upper + lower - 1e-4)
    way = to / np.linalg.norm(to)
    out = 1.0 if side == "Left" else -1.0
    pole = np.array([0.3 * out, 0.0, -1.0])
    bent = pole - np.dot(pole, way) * way
    bent /= np.linalg.norm(bent)
    angle = np.arccos(np.clip((upper ** 2 + length ** 2 - lower ** 2) / (2 * upper * length), -1.0, 1.0))
    elbow = a + upper * (np.cos(angle) * way + np.sin(angle) * bent)
    first = between(b - a, elbow - a)
    second = between(first @ (c - b), a + way * length - elbow)
    upper_turn = first @ turn(placed, model, side + "UpperArm")
    lower_turn = second @ first @ turn(placed, model, side + "LowerArm")
    keys.set_world_turn(placed, key, side + "UpperArm", upper_turn)
    keys.set_world_turn(keys.pose(key), key, side + "LowerArm", lower_turn)


def arm_reach(keys, placed, side):
    """How far from shoulder to wrist the arm on `side` reaches with its
    elbow `ELBOW` degrees short of straight."""
    model = keys.model
    a, b, c = (place(placed, model, side + bone) for bone in ("UpperArm", "LowerArm", "Hand"))
    upper, lower = np.linalg.norm(b - a), np.linalg.norm(c - b)
    inner = np.radians(180.0 - ELBOW)
    return np.sqrt(upper ** 2 + lower ** 2 - 2 * upper * lower * np.cos(inner))


def standing_height(keys, placed, side, ankle):
    """How far the hips go up or down so the leg on `side` reaches
    `ankle` with its knee `KNEE` degrees short of straight."""
    model = keys.model
    a, b, c = (place(placed, model, side + bone) for bone in ("UpperLeg", "LowerLeg", "Foot"))
    upper, lower = np.linalg.norm(b - a), np.linalg.norm(c - b)
    inner = np.radians(180.0 - KNEE)
    length = np.sqrt(upper ** 2 + lower ** 2 - 2 * upper * lower * np.cos(inner))
    across = np.array([ankle[0] - a[0], 0.0, ankle[2] - a[2]])
    down = np.sqrt(max(length ** 2 - across @ across, 0.0))
    return ankle[1] + down - a[1]


def build(model):
    source = Take(model, TAKE)
    seconds = source.duration * LOOPS
    times = np.linspace(0.0, seconds, int(round(seconds * RATE)) + 1)
    keys = Keys(model, source, times)
    first = keys.pose(0)
    # The trunk's turns toward upright, from the first pose: the breathing
    # and swaying the take has on top of it stay.
    hip_line = place(first, model, "LeftUpperLeg") - place(first, model, "RightUpperLeg")
    facing = np.degrees(np.arctan2(-hip_line[2], hip_line[0]))
    straighten = about(UP, np.radians(-facing - FACING))
    upright = {}
    probe = keys.first()
    probe.turn_world(probe.pose(0), 0, "Hips", straighten)
    for bone, child, wanted in UPRIGHT:
        placed = probe.pose(0)
        now = lean(place(placed, model, bone), place(placed, model, child))
        upright[bone] = np.radians(wanted - now)
        probe.turn_world(placed, 0, bone, about(ACROSS, upright[bone]))
    stance = {}
    for side, (x, z, out) in FEET.items():
        foot = turn(first, model, side + "Foot")
        toes = flat(foot @ AHEAD)
        heading = np.degrees(np.arctan2(toes[0], toes[2]))
        wanted = out if side == "Left" else -out
        stance[side] = (np.array([x, place(first, model, side + "Foot")[1], z]),
                        about(UP, np.radians(wanted - heading)))
    middle = (stance["Left"][0] + stance["Right"][0]) / 2.0
    first_sway = {side: straighten @ (place(first, model, side + "Hand") - place(first, model, side + "UpperArm"))
                  for side in ("Left", "Right")}
    for key, t in enumerate(times):
        placed = keys.pose(key)
        head = turn(placed, model, "Head")
        arms = {name: straighten @ turn(placed, model, name) for name in HANGING}
        sway = {side: straighten @ (place(placed, model, side + "Hand") - place(placed, model, side + "UpperArm"))
                for side in ("Left", "Right")}
        breathing = place(placed, model, "Hips") - place(first, model, "Hips")
        neck = place(placed, model, "Neck")[0] - place(placed, model, "Hips")[0]
        w = weight(t)
        # Face ahead, the free side of the pelvis a little lower.
        keys.turn_world(placed, key, "Hips", about(AHEAD, np.radians(DROP * w)) @ straighten)
        for bone, _, _ in UPRIGHT:
            keys.turn_world(keys.pose(key), key, bone, about(ACROSS, upright[bone]))
        # The hips over the standing leg, a centimetre behind the feet's
        # middle as the library's stood.
        placed = keys.pose(key)
        wanted = np.array([middle[0] + SHIFT * w + breathing[0], 0.0, middle[2] - 0.01 + breathing[2]])
        now = place(placed, model, "Hips")
        keys.move_world(placed, key, "Hips", np.array([wanted[0] - now[0], 0.0, wanted[2] - now[2]]))
        # The chest leans back against the pelvis so the head goes only
        # `HEAD_FOLLOWS` of the way over with it.
        placed = keys.pose(key)
        chest = place(placed, model, "Chest")
        over = place(placed, model, "Neck") - chest
        goal = wanted[0] + neck - (1.0 - HEAD_FOLLOWS) * SHIFT * w
        tilt = np.arcsin(np.clip((goal - chest[0]) / np.hypot(over[0], over[1]), -1.0, 1.0))
        keys.turn_world(placed, key, "Chest", about(AHEAD, np.arctan2(over[0], over[1]) - tilt))
        placed = keys.pose(key)
        keys.set_world_turn(placed, key, "Head", head)
        for name, hang in arms.items():
            keys.set_world_turn(keys.pose(key), key, name, hang)
        # The arms in beside the thighs, the elbows soft, swaying as the
        # library's did; the wrists across from the hips, so they keep
        # clear as the hips go over.
        for side, out in (("Left", 1.0), ("Right", -1.0)):
            placed = keys.pose(key)
            shoulder = place(placed, model, side + "UpperArm")
            moved = sway[side] - first_sway[side]
            across = wanted[0] + out * WRIST_OUT - shoulder[0] + moved[0]
            hip = place(placed, model, side + "UpperLeg")
            ahead = hip[2] + WRIST_AHEAD - shoulder[2] + moved[2]
            reach_ = arm_reach(keys, placed, side)
            down = np.sqrt(max(reach_ ** 2 - across ** 2 - ahead ** 2, 0.0))
            hang_arm(keys, placed, key, side, shoulder + np.array([across, -down + moved[1], ahead]))
        # As high as the standing leg reaches; while the weight crosses,
        # no higher than the other can reach too.
        placed = keys.pose(key)
        standing = "Left" if w > 0 else "Right"
        free = "Right" if standing == "Left" else "Left"
        lift_standing = standing_height(keys, placed, standing, stance[standing][0])
        lift_free = standing_height(keys, placed, free, stance[free][0])
        share = 0.5 + 0.5 * abs(w)
        lift = lift_standing * share + min(lift_standing, lift_free) * (1 - share)
        keys.move_world(placed, key, "Hips", np.array([0.0, lift + breathing[1], 0.0]))
        for side in ("Left", "Right"):
            placed = keys.pose(key)
            ankle, toe_out = stance[side]
            reach(keys, placed, key, side, ankle, toe_out @ turn(first, model, side + "Foot"))
    return times, keys.channels


def marked(model):
    return max((node.get("extras") or {}).get(MARK, 0) for node in model.json["nodes"])


def mark(model):
    top = model.json["skins"][0]["joints"][0] if model.json.get("skins") else model.names["Root"]
    while top in model.parent:
        top = model.parent[top]
    model.json["nodes"][top].setdefault("extras", {})[MARK] = VERSION


def replace(model, times, channels):
    """Points the Idle's channels at the new keys."""
    animation = next(a for a in model.json["animations"] if a["name"] == TAKE)
    stamps = append(model, times.reshape(-1, 1), limits=True)
    for channel in animation["channels"]:
        target = channel["target"]
        sampler = animation["samplers"][channel["sampler"]]
        sampler["input"] = stamps
        sampler["output"] = append(model, channels[(target["node"], target["path"])])
        sampler["interpolation"] = "LINEAR"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    args = parser.parse_args()
    path = os.path.join(args.folder, ANIMATIONS)
    model = File(path)
    if marked(model) >= VERSION:
        print(f"relaxed_stand: {ANIMATIONS} already stands at ease")
        return
    if args.check:
        print(f"relaxed_stand: {ANIMATIONS} still stands in the library's stance")
        sys.exit(1)
    if marked(model):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    if any(a["name"] in ("JogStopLeft", "JogStopRight") for a in model.json["animations"]):
        raise ValueError(f"{path} already has the stops from a jog, which end on the old Idle: run this first")
    times, channels = build(model)
    replace(model, times, channels)
    mark(model)
    model.write()
    print(f"relaxed_stand: {TAKE}, {len(times)} keys over {times[-1]:.2f} s")


if __name__ == "__main__":
    main()
