"""Adds a vault at a run to the starter takes: `Vault`, a speed vault over
a hip-high wall, played while the character controller takes it over a
thin wall at a run (`crates/character/src/vault.rs`).

The library has no vault: a character that ran at a low wall stopped
dead, climbed up it with `ClimbUp` and walked off the top (coordinator,
2026-12-29, on the movement list). A person running at a wall about hip
high doesn't stop: about a metre before it they push off one foot, the
other knee driving up, reach the near hand onto the top as the legs come
up, roll toward that hand and swing both legs over beside it, the hips a
little above the top, let go as the hips pass, and come down on the far
side on the leading foot, running on.

The take is the course's length (`SECONDS`, the controller's `UP`,
`OVER` and `DOWN`) and keyed in the course's own frame: the controller
moves the body along it (up to its crest over the top, down to the
ground beyond), so the keys hold the body where it is in that box. At
each key:

- Every part above the legs turns from the jog's pose where its right
  foot pushes off (`TAKE_OFF`) to the one where its left foot comes down
  ahead (`LAND`), so the take runs on into the jog.
- The hips roll toward the planted (right) hand, turn left toward where
  the legs go and tip back a little as they come up in front (`ROLL`,
  `YAW`, `PITCH`); the back bends forward over the hand and turns back
  toward the wall (`LEAN`, `UNWIND`), the head kept a share level
  (`STEADY`).
- The right hand reaches for the top where the course has it (`PLANT`,
  the wall of `NOMINAL` height and thickness at `SPEED`); the game puts
  it on the real top (`anim` `hands.rs`), the palm turned most of the way
  flat (`FLAT`). The left arm swings out for balance (`BALANCE`).
- The legs reach for where each ankle is in `FEET`, the knees toward
  `KNEES` as far as the hip turns (`leg_reach`, `TWIST`, `OUT`, `IN`,
  `FORWARD`) and folding on their hinges: the left knee drives up, both
  legs swing over to the left of the planted hand, and the left foot
  comes down ahead.

    python vault.py            (no Blender needed)
    python vault.py --check

It adds the take to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_vault` on the armature) so a second run changes
nothing. Run it after `hinges.py`: it starts and ends on the jog as that
leaves it, keeps the legs inside `anim`'s joint table (`leg_reach`) and
bends its own take's elbows and knees on their hinges as `hinges.py` did
the others' (`hinges.settle_take`), so a second run of `hinges.py` never
settles it again. Then copy the file into the sample projects as
`animations.py` says (test `the_vault_reaches_the_top_and_clears_it`,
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
from jump_natural import Take, add, between, pose_at, slerp, smoothstep  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_vault", 1
NAME = "Vault"
SOURCE = "Run"
CALM = ("Idle", 0.0)
RATE = 30.0
#: The controller's course, seconds: rising until the front is at the
#: wall, its middle going over, coming down (`vault.rs` `UP`, `OVER`,
#: `DOWN`).
UP, OVER, DOWN = 0.22, 0.2, 0.22
SECONDS = UP + OVER + DOWN
#: Where in the jog (a share of its length) the right foot pushes off, and
#: where the left comes down ahead.
TAKE_OFF, LAND = 0.62, 0.0
#: The wall the keys are made for, metres: its height and thickness, the
#: speed it's run at and the body's half width (the controller's radius).
NOMINAL = (1.0, 0.2)
SPEED = 5.0
RADIUS = 0.4
#: The controller's share of the body's height its box sinks below the top
#: going over (`TUCK`, `CREST`), and the body's height, metres.
TUCK, CREST, HEIGHT = 0.33, 0.02, 1.75
#: Degrees the hips roll toward the planted hand (right side down) and
#: pitch forward (back, below 0, as the legs come up in front), at times in seconds (Catmull-Rom between).
ROLL = ((0.0, 0.0), (0.12, 8.0), (0.22, 25.0), (0.32, 38.0), (0.42, 24.0), (0.54, 6.0), (SECONDS, 0.0))
PITCH = ((0.0, 0.0), (0.12, -4.0), (0.22, -6.0), (0.32, -10.0), (0.42, -8.0), (0.54, -2.0), (SECONDS, 0.0))
#: Degrees the back bends forward over the planted hand (shared by the
#: spine and chest), from the hips, at the same times.
LEAN = ((0.0, 0.0), (0.12, 20.0), (0.22, 32.0), (0.32, 36.0), (0.42, 24.0), (0.54, 8.0), (SECONDS, 0.0))
#: Degrees the hips turn to the left (away from the planted hand) as the
#: legs swing over: a hip bends forward far but out only 45 degrees, so
#: the hips face where the legs go and the spine turns back `UNWIND` of
#: it (shared by the spine, chest and upper chest), the shoulders staying
#: square to the wall.
YAW = ((0.0, 0.0), (0.12, 12.0), (0.22, 40.0), (0.32, 55.0), (0.42, 40.0), (0.54, 12.0), (SECONDS, 0.0))
UNWIND = 0.6
#: How much of the hips' roll and pitch the head turns back.
STEADY = 0.7
#: The planted (right) hand: from the jog's swing toward the top's near
#: edge (just past it, right of the middle), held there in the world while
#: the body goes over, let go from `LET_GO` (seconds).
REACH_FROM, PLANT_AT, LET_GO = 0.06, 0.2, 0.38
PLANT = (-0.16, 0.10)
#: How high the wrist's joint is over the top with the palm on it, metres.
PALM = 0.065
#: How much of the way to flat on the top the palm turns (a wrist bends
#: back only so far).
FLAT = 0.7
#: How far over the top the hand comes before it goes down onto it, metres.
OVER_EDGE = 0.14
#: The free (left) arm out to the side for balance: the hand's place
#: from the left shoulder (out, up, ahead), metres, eased in and out.
BALANCE = (np.array([0.42, -0.05, 0.12]), 0.08, 0.2, 0.42, 0.6)
#: Each ankle's place (x left, y up, z ahead of the hips' rest, metres, in
#: the course's box) at times in seconds, between the jog's at the start
#: and end; `None` keeps the blended jog's.
FEET = {
    "Left": ((0.0, None), (0.1, (0.16, 0.60, 0.30)), (0.2, (0.34, 0.76, 0.54)),
             (0.3, (0.50, 0.68, 0.60)), (0.42, (0.34, 0.50, 0.46)), (0.54, (0.16, 0.26, 0.50)),
             (SECONDS, None)),
    "Right": ((0.0, None), (0.08, (-0.10, 0.20, -0.40)), (0.18, (0.05, 0.56, 0.05)),
              (0.27, (0.36, 0.76, 0.30)), (0.36, (0.36, 0.68, 0.22)), (0.48, (0.10, 0.48, -0.10)),
              (SECONDS, None)),
}
#: Which way each knee points (x left, y up, z ahead, of the turned hips)
#: at the same times.
KNEES = {
    "Left": ((0.0, (0.1, 0.7, 0.7)), (0.3, (0.15, 0.7, 0.7)), (SECONDS, (0.1, 0.7, 0.7))),
    "Right": ((0.0, (-0.1, 0.7, 0.7)), (0.3, (0.0, 0.7, 0.7)), (SECONDS, (-0.1, 0.7, 0.7))),
}
#: How far a thigh may turn about its length, swing out and in and bend
#: forward at the hip, degrees: inside `anim`'s joint table (`anatomy.rs`).
TWIST, OUT, IN, FORWARD = 36.0, 42.0, 28.0, 118.0
#: Seconds over which the ankles leave the jog's and come back to it.
FREE = (0.0, 0.08, 0.5, SECONDS)


def curve(points, t):
    """`points` ((time, value), ...) at `t`: Catmull-Rom between them,
    held past the ends."""
    times = np.array([p[0] for p in points], float)
    values = [np.asarray(p[1], float) for p in points]
    if t <= times[0]:
        return values[0]
    if t >= times[-1]:
        return values[-1]
    i = int(np.searchsorted(times, t, side="right")) - 1
    p0, p1 = values[max(i - 1, 0)], values[i]
    p2, p3 = values[i + 1], values[min(i + 2, len(values) - 1)]
    t0, t1 = times[max(i - 1, 0)], times[i]
    t2, t3 = times[i + 1], times[min(i + 2, len(times) - 1)]
    u = (t - t1) / (t2 - t1)
    m1 = (p2 - p0) / max(t2 - t0, 1e-6) * (t2 - t1)
    m2 = (p3 - p1) / max(t3 - t1, 1e-6) * (t2 - t1)
    h00, h10 = 2 * u ** 3 - 3 * u ** 2 + 1, u ** 3 - 2 * u ** 2 + u
    h01, h11 = -2 * u ** 3 + 3 * u ** 2, u ** 3 - u ** 2
    return h00 * p1 + h10 * m1 + h01 * p2 + h11 * m2


def box_bottom(t):
    """Where the controller has the box's bottom `t` seconds in, metres
    over the ground it left (`Vault::feet_at`) for the `NOMINAL` wall."""
    crest = max(NOMINAL[0] - TUCK * HEIGHT, 0.08 * HEIGHT) + CREST * HEIGHT
    rise = UP + OVER
    if t <= rise:
        u = t / rise
        return crest * (1 - (1 - u) ** 3)
    u = min((t - rise) / DOWN, 1.0)
    return crest * (1 - u * u)


def wall_at(t):
    """The `NOMINAL` wall's near edge on top, in the box `t` seconds in:
    (how far ahead, how high)."""
    ahead = RADIUS + SPEED * UP - SPEED * t
    return ahead, NOMINAL[0] - box_bottom(t)


def place_of(placed, model, name):
    return placed[model.names[name]][:3, 3].copy()


def two_bone(model, channels, placed, names, target, pole, key, end_world=None, limb=None, free=1.0):
    """Bends the chain `names` (top, middle, end) so the end's joint is at
    `target`, the middle joint bent toward `pole`. The end keeps its turn
    on the middle bone, or takes `end_world`. Given its `limb` (a
    `hinges.Limb`), the top bone also turns about its length so the middle
    joint folds on its hinge, as a knee does, and not sideways."""
    top, mid, end = (model.names[n] for n in names)
    a, b, c = (placed[i][:3, 3] for i in (top, mid, end))
    upper, lower = np.linalg.norm(b - a), np.linalg.norm(c - b)
    to = target - a
    length = np.linalg.norm(to)
    reach = min(max(length, abs(upper - lower) + 1e-4), upper + lower - 1e-4)
    way = to / max(length, 1e-9)
    bent = np.asarray(pole, float) - np.dot(pole, way) * way
    if np.linalg.norm(bent) < 1e-6:
        bent = (b - a) - np.dot(b - a, way) * way
    bent /= np.linalg.norm(bent)
    angle = np.arccos(np.clip((upper ** 2 + reach ** 2 - lower ** 2) / (2 * upper * reach), -1.0, 1.0))
    joint = a + upper * (np.cos(angle) * way + np.sin(angle) * bent)
    tip = a + way * reach
    first = between(b - a, joint - a)
    if limb is not None:
        joint, first = leg_reach(model, placed, limb, a, tip, upper, angle, way, bent, free)
    second = between(first @ (c - b), tip - joint)
    top_world = first @ placed[top][:3, :3]
    mid_world = second @ first @ placed[mid][:3, :3]
    above = placed[model.parent[top]][:3, :3]
    channels[(top, "rotation")][key] = matrix_quat(above.T @ top_world)
    channels[(mid, "rotation")][key] = matrix_quat(top_world.T @ mid_world)
    if end_world is not None:
        channels[(end, "rotation")][key] = matrix_quat(mid_world.T @ end_world)


def palm_down(model, placed, side):
    """The way the palm of `side`'s hand faces, in the world: across the
    knuckles and along the fingers, from the back of the hand."""
    at = lambda name: place_of(placed, model, side + name)
    fingers = at("MiddleProximal") - at("Hand")
    across = at("IndexProximal") - at("LittleProximal")
    palm = np.cross(across, fingers) if side == "Right" else np.cross(fingers, across)
    return palm / np.linalg.norm(palm)


def axis_angle(turn, share):
    """`turn`'s axis and `share` of its angle."""
    angle = np.arccos(np.clip((np.trace(turn) - 1.0) / 2.0, -1.0, 1.0))
    if angle < 1e-9:
        return np.array([0.0, 1.0, 0.0]), 0.0
    axis = np.array([turn[2, 1] - turn[1, 2], turn[0, 2] - turn[2, 0], turn[1, 0] - turn[0, 1]])
    return axis / np.linalg.norm(axis), angle * share


def leg_reach(model, placed, limb, hip, tip, upper, angle, way, pole, free):
    """The knee's place and the thigh's world turn (from where it is) for a
    leg reaching from `hip` to `tip`: of the knee's places round the line
    between them, the one nearest `pole` the hip can take. A hip bends far
    forward but turns about the thigh only `TWIST` degrees and swings out
    `OUT` and in `IN` (`anim` `anatomy.rs`), and the knee folds on its
    hinge (`hinges.Limb`)."""
    thigh = limb.upper
    hips = placed[model.parent[thigh]][:3, :3]
    rest_local = model.local(thigh)[:3, :3]
    # The thigh as it would be at rest under the hips as they are now, and
    # the hips' own ahead and out (their rest axes, as the body's).
    rest_world = hips @ rest_local
    rest_dir = rest_world @ limb.along_upper
    hips_rest = model.world(model.parent[thigh])[:3, :3]

    out = hips @ hips_rest.T @ np.array([1.0 if limb.side == "Left" else -1.0, 0.0, 0.0])
    side_of = np.cross(way, pole)
    best = None
    for k in range(144):
        psi = np.radians(k * 2.5 - 180.0)
        bend_way = pole * np.cos(psi) + side_of * np.sin(psi)
        joint = hip + upper * (np.cos(angle) * way + np.sin(angle) * bend_way)
        along = (joint - hip) / upper
        zero = between(rest_dir, along) @ rest_world
        lower = tip - joint
        lower_side = lower - along * np.dot(lower, along)
        wanted = np.cross(along, lower_side / max(np.linalg.norm(lower_side), 1e-9))
        now = zero @ limb.axis
        now = now - along * np.dot(now, along)
        now /= max(np.linalg.norm(now), 1e-9)
        twist = np.degrees(np.arctan2(np.dot(np.cross(now, wanted), along), np.dot(now, wanted)))
        outward = np.degrees(np.arcsin(np.clip(np.dot(along, out), -1, 1)))
        swing = np.degrees(np.arccos(np.clip(np.dot(along, rest_dir), -1.0, 1.0)))
        cost = abs(np.degrees(psi)) + 20.0 * free * (max(abs(twist) - TWIST, 0.0) + max(outward - OUT, 0.0)
                                               + max(-outward - IN, 0.0) + max(swing - FORWARD, 0.0))
        if best is None or cost < best[0]:
            best = (cost, joint, about(along, np.radians(twist)) @ zero)
    _, joint, thigh_world = best
    return joint, thigh_world @ placed[thigh][:3, :3].T


def turn_world(model, channels, calm, key, name, turn):
    """Turns bone `name` by `turn` (a world rotation) about its own joint."""
    placed = pose_at(model, calm, channels, key)
    i = model.names[name]
    above = placed[model.parent[i]][:3, :3] if i in model.parent else np.eye(3)
    local = quat_matrix(channels[(i, "rotation")][key])
    channels[(i, "rotation")][key] = matrix_quat(above.T @ turn @ above @ local)


def build(model):
    """The take's keys, {(node, path): values}, at `times`."""
    jog, calm = Take(model, SOURCE), Take(model, CALM[0])
    times = np.linspace(0.0, SECONDS, int(round(SECONDS * RATE)) + 1)
    start, end = TAKE_OFF * jog.duration, LAND * jog.duration
    keyed = sorted(set(jog.channels) | {k for k in calm.channels if k[1] != "scale"})
    channels = {}
    shares = [smoothstep(0.0, SECONDS, t) for t in times]
    for (i, path) in keyed:
        a, b = jog.at(i, path, start), jog.at(i, path, end)
        if path == "rotation":
            channels[(i, path)] = np.array([slerp(a, b, f) for f in shares])
        else:
            channels[(i, path)] = np.array([a + (b - a) * f for f in shares])
    hips = model.names["Hips"]
    # The jog's ankles at the start and the end, where the free keys leave
    # and rejoin them.
    first = pose_at(model, calm, {k: v[:1] for k, v in channels.items()}, 0)
    last = pose_at(model, calm, {k: v[-1:] for k, v in channels.items()}, 0)
    jog_feet = {s: (place_of(first, model, s + "Foot"), place_of(last, model, s + "Foot")) for s in ("Left", "Right")}
    rest_hips = place_of(pose_at(model, calm, {k: np.array([calm.at(k[0], k[1], 0.0)]) for k in calm.channels}, 0),
                         model, "Hips")
    import hinges
    legs = {limb.side: limb for limb in hinges.limbs_of(model) if limb.kind == "leg"}
    held_hand = None
    for key, t in enumerate(times):
        # The body: lower as the legs come up, rolled and pitched over the
        # planted hand, the head turned back toward level.
        roll, pitch = np.radians(float(curve(ROLL, t))), np.radians(float(curve(PITCH, t)))
        yaw = np.radians(float(curve(YAW, t)))
        facing = about(np.array([0.0, 1.0, 0.0]), yaw)
        trunk = facing @ about(np.array([0.0, 0.0, 1.0]), roll) @ about(np.array([1.0, 0.0, 0.0]), pitch)
        turn_world(model, channels, calm, key, "Hips", trunk)
        lean = np.radians(float(curve(LEAN, t)))
        across = trunk @ np.array([1.0, 0.0, 0.0])
        unwind = about(np.array([0.0, 1.0, 0.0]), -yaw * UNWIND / 3.0)
        turn_world(model, channels, calm, key, "Spine", about(across, lean * 0.5) @ unwind)
        turn_world(model, channels, calm, key, "Chest", about(across, lean * 0.5) @ unwind)
        turn_world(model, channels, calm, key, "UpperChest", unwind)
        bow = pitch + lean
        back = about(np.array([1.0, 0.0, 0.0]), -bow * STEADY) @ about(np.array([0.0, 0.0, 1.0]), -roll * STEADY)
        turn_world(model, channels, calm, key, "Neck", back)
        # The right hand: toward the top's edge, then held there.
        placed = pose_at(model, calm, channels, key)
        ahead, high = wall_at(t)
        on_top = np.array([rest_hips[0] + PLANT[0], high + PALM, rest_hips[2] + ahead + PLANT[1]])
        if t >= PLANT_AT and held_hand is None:
            held_hand = (t, on_top.copy())
        if held_hand is not None and t <= LET_GO:
            since = t - held_hand[0]
            target = held_hand[1] + np.array([0.0, box_bottom(held_hand[0]) - box_bottom(t), -SPEED * since])
            f = 1.0
        else:
            # Coming onto the top from above it, not through its face.
            target = on_top + np.array([0.0, OVER_EDGE * (1.0 - smoothstep(PLANT_AT - 0.05, PLANT_AT, t)), 0.0])
            f = smoothstep(REACH_FROM, PLANT_AT, t) * (1.0 - smoothstep(LET_GO, LET_GO + 0.14, t))
        hand = place_of(placed, model, "RightHand")
        if f > 0:
            two_bone(model, channels, placed, ("RightUpperArm", "RightLowerArm", "RightHand"),
                     hand + (target - hand) * f, np.array([-0.6, -0.2, -1.0]), key)
            # The palm turned toward flat on the top as it comes down on it.
            palm = palm_down(model, pose_at(model, calm, channels, key), "Right")
            flat = between(palm, np.array([0.0, -1.0, 0.0]))
            turn_world(model, channels, calm, key, "RightHand", about(*axis_angle(flat, f * FLAT)))
        # The left arm out for balance.
        placed = pose_at(model, calm, channels, key)
        out, s0, s1, s2, s3 = BALANCE
        g = smoothstep(s0, s1, t) * (1.0 - smoothstep(s2, s3, t))
        if g > 0:
            shoulder = place_of(placed, model, "LeftUpperArm")
            hand = place_of(placed, model, "LeftHand")
            two_bone(model, channels, placed, ("LeftUpperArm", "LeftLowerArm", "LeftHand"),
                     hand + (shoulder + out - hand) * g, np.array([0.3, -0.3, -1.0]), key)
        # The legs.
        for side in ("Left", "Right"):
            placed = pose_at(model, calm, channels, key)
            free = smoothstep(FREE[0], FREE[1], t) * (1.0 - smoothstep(FREE[2], FREE[3], t))
            jog_ankle = jog_feet[side][0] + (jog_feet[side][1] - jog_feet[side][0]) * shares[key]
            points = [(pt, jog_ankle if p is None else rest_hips * np.array([1, 0, 1]) + np.array(p, float))
                      for pt, p in FEET[side]]
            wanted = curve(points, t)
            ankle = jog_ankle + (wanted - jog_ankle) * free
            # The knee: the jog's at the ends, where the ankle is the jog's.
            hip, jog_knee = (place_of(placed, model, side + b) for b in ("UpperLeg", "LowerLeg"))
            jog_way = (jog_knee - hip) / np.linalg.norm(jog_knee - hip)
            knee = jog_way + (trunk @ curve(KNEES[side], t) - jog_way) * free
            two_bone(model, channels, placed, (side + "UpperLeg", side + "LowerLeg", side + "Foot"),
                     ankle, knee, key, limb=legs[side], free=free)
    return times, channels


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
        print(f"vault: {ANIMATIONS} already has the vault")
        return
    if args.check:
        print(f"vault: {ANIMATIONS} has no vault")
        sys.exit(1)
    if marked(model) or any(a["name"] == NAME for a in model.json["animations"]):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    import hinges
    if marked(model, hinges.MARK) < hinges.VERSION:
        raise ValueError(f"{path}: run hinges.py first, whose joints the vault's legs keep to")
    times, channels = build(model)
    add(model, NAME, times, channels)
    # Its elbows and knees on their hinges as `hinges.py` did the others'.
    written = {"done": {}, "users": hinges.users(model)}
    report = hinges.settle_take(model, model.json["animations"][-1], hinges.limbs_of(model), written)
    print(hinges.summary(NAME, report))
    print(f"vault: {NAME}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
