"""Adds pulling up from a hang onto the ledge's top to the starter takes:
`PullUp`, played while the character controller pulls up from a hang
(`crates/character/src/climb.rs`, `HoldKind::PullUp`).

The library's only climb over a ledge is `ClimbUp`, a mantle from standing
beside a waist-high wall: played from a hang it bent the knees up through
the wall and ended half off the edge (seen on a frame strip, 2026-12-29).
A person pulling up from a hang onto a ledge (a climb-up, as climbers and
traceurs do it) goes through five parts:

1. The pull: the arms bend, the elbows driving down by the ribs, until the
   chest is at the edge.
2. The turn over: the elbows go up and back over the hands, the wrists turn
   over flat onto the top and the chest goes over the edge.
3. The press: the arms straighten, the hips rising to the edge, the body
   leaning over the hands.
4. A foot up: one knee comes up and its foot goes onto the top beside the
   hands, the other leg hanging back down the wall.
5. Standing: the body rises over that foot, the other foot comes up beside
   it and it stands.

The game plays the take by how far the controller has gone
(`AnimatorState::phase_hold`, set by the Humanoid): the box rises straight
up at `PullUpSpeed` from the hang to the ledge's top, then goes on along
the top at the same speed until its whole box is on it (`ONTO`), where the
take ends standing. So at each key its body is where the person is, less
the way the box has gone by then. The tables below are keyed by the way
up (`p`): in step with the rise until `STAND_FROM`, then stretched over
the rest of the rise and the way on along the top, so the stand-up isn't
rushed. The Natural preset's `PullUpSpeed` of 3.5 units a second makes it
`SECONDS` long; at any other speed it plays faster or slower, still in
step.

At each key, from a mix of the hang's pose (`Hang`, from `hang.py`) and
the idle's (`IDLE`), which takes over from the press on:

- The hips follow `HIPS` (height and how far toward the wall, from the
  feet's ground at the hang, metres) and pitch over by `PITCH` degrees; the
  chest curls over a little more as it turns over (`CURL`), and the head
  looks ahead (`LOOK`).
- The hands hold the corner as `hang.py` does, then turn over flat onto
  the top (`FLAT_FROM` to `FLAT_BY`) and let go once the foot is up
  (`LET_GO`), the elbows toward `ELBOWS`.
- The legs hang loose and clear of the wall, toes down; the right foot
  comes up in front of the wall and onto the top (`RIGHT_FOOT`), then the
  left (`LEFT_FOOT`); the knees come up toward the chest.
- From `SETTLE` on, everything goes to the idle standing on the top.

    python pull_up.py            (no Blender needed)
    python pull_up.py --check

It adds the take to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_pull_up` on the armature) so a second run changes
nothing. Run it after `hang.py`: it bends its own elbows and knees on
their hinges as `hinges.py` did the others' (`hinges.settle_take`). Then
copy the file into the sample projects as `animations.py` says (test
`the_pull_up_climbs_over_the_edge_clear_of_the_wall`,
`crates/project/src/default_humanoid.rs`).
"""

import argparse
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File  # noqa: E402
from jump_natural import Take, add, between, pose_at, slerp, smoothstep  # noqa: E402
from posture import about, matrix_quat, quat_matrix  # noqa: E402
from vault import axis_angle, palm_down, place_of, turn_world, two_bone  # noqa: E402
import hang  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_pull_up", 1
NAME = "PullUp"
IDLE = ("Idle", 0.0)
#: The ledge as `hang.py` has it (its top over the feet's ground at the
#: hang and its face ahead, metres), how far the box rises (its 5 units)
#: and how far it then steps onto the top (its whole box, 1.71 units deep,
#: and a skin), on the default character.
TOP, FACE = hang.TOP, hang.FACE
RISE, ONTO = 5.0 / 2.85, 1.764 / 2.85
#: Seconds at the Natural preset's `PullUpSpeed` (3.5 units a second).
SECONDS = (5.0 + 1.764) / 3.5
#: The share of the take the box rises in; then it goes on along the top.
RISING = RISE / (RISE + ONTO)
#: The tables below are keyed by the way up (`p`), from the share of the
#: take (`share`) by these knots: the stand-up on the top is slower.
STAND_FROM = 0.78
RATE = 60.0

#: The hips' way, by the share risen: (share, height, toward the wall,
#: pitch over in degrees). Heights and depths are metres from the hang's
#: box; `None` is the hang's own (first) or the idle's on the top (last).
HIPS = [
    (0.00, None, None, 0.0),
    (0.28, 0.42, -0.03, -4.0),
    (0.45, 0.70, -0.04, 8.0),
    (0.62, 1.12, -0.06, 38.0),
    (0.71, 1.30, -0.20, 55.0),
    (0.78, 1.40, -0.02, 45.0),
    (0.86, 1.62, 0.15, 30.0),
    (0.93, 1.78, 0.40, 12.0),
    (1.00, None, None, 0.0),
]
#: Extra degrees the chest curls over as it turns over the edge, at its
#: most by `CURL_AT`, and the share of the hips' pitch the head turns back
#: to look ahead.
CURL, CURL_AT, LOOK = 10.0, 0.6, 0.55
#: The share of that pitch the hips take; the low back takes the rest
#: (all of it at the hips tipped the thigh's rest back, and a knee brought
#: up in front went past the hip's limit and swung out flat to the side).
HIPS_SHARE = 0.45
#: The hands: round the corner until `FLAT_FROM`, flat on the top by
#: `FLAT_BY` (`PALM_UP` over it and `IN` onto it), let go and back to the
#: idle's arms between `LET_GO` and `SETTLE`.
FLAT_FROM, FLAT_BY, PALM_UP, IN = 0.25, 0.45, 0.05, 0.035
LET_GO, SETTLE = 0.80, 0.93
#: Which way the elbows bend, by the share risen (the left's; the right's
#: is mirrored across): down and out pulling, up and back turning over,
#: back pressing.
ELBOWS = [
    (0.00, (1.0, -0.15, -0.3)),
    (0.28, (1.0, -0.3, -0.6)),
    (0.45, (0.4, 0.6, -1.0)),
    (0.62, (0.5, 0.2, -1.0)),
    (1.00, (0.5, 0.0, -1.0)),
]
#: The feet. Hanging, each ankle `HANG_DOWN` of the leg's length under its
#: hip and at least `CLEAR` back from the face, the toes `TOES` degrees
#: down. Each foot's way up by the share risen: (share, across, height over
#: the top, toward the wall); `None` hangs, `"idle"` is the idle's place on
#: the top.
HANG_DOWN, CLEAR, TOES = 0.96, 0.12, 30.0
#: How high a foot on the top lifts stepping on to stand, metres.
STEP_UP = 0.06
RIGHT_FOOT = [
    (0.64, None),
    (0.675, (-0.10, -0.25, -0.48)),
    (0.71, (-0.10, 0.05, -0.45)),
    (0.75, (-0.12, 0.14, 0.05)),
    (0.78, (-0.12, 0.095, 0.28)),
    (0.92, (-0.12, 0.095, 0.28)),
    (1.00, "idle"),
]
LEFT_FOOT = [
    (0.80, None),
    (0.83, (0.13, -0.35, -0.48)),
    (0.86, (0.13, 0.02, -0.38)),
    (0.90, (0.12, 0.15, 0.10)),
    (0.96, "idle"),
    (1.00, "idle"),
]


def way_up(share):
    """The way up the tables are keyed by (`p`) at `share` of the take:
    in step with the box's rise to `STAND_FROM`, then over the rest of the
    rise and its way on along the top."""
    bend = STAND_FROM * RISING
    if share <= bend:
        return share / RISING
    return STAND_FROM + (1.0 - STAND_FROM) * (share - bend) / (1.0 - bend)


def curve(knots, p):
    """A smooth way through `knots` [(share, value)] at share `p`: a cubic
    between each pair, its slope the mean of the two sides' (none at the
    ends)."""
    ps = np.array([k[0] for k in knots], float)
    vs = np.array([np.asarray(k[1], float) for k in knots])
    if p <= ps[0]:
        return vs[0]
    if p >= ps[-1]:
        return vs[-1]
    i = int(np.searchsorted(ps, p, side="right")) - 1
    def slope(j):
        if j == 0 or j == len(ps) - 1:
            return np.zeros_like(vs[0])
        return 0.5 * ((vs[j + 1] - vs[j]) / (ps[j + 1] - ps[j]) + (vs[j] - vs[j - 1]) / (ps[j] - ps[j - 1]))
    h = ps[i + 1] - ps[i]
    u = (p - ps[i]) / h
    h00, h10, h01, h11 = 2 * u ** 3 - 3 * u ** 2 + 1, u ** 3 - 2 * u ** 2 + u, -2 * u ** 3 + 3 * u ** 2, u ** 3 - u ** 2
    return h00 * vs[i] + h10 * h * slope(i) + h01 * vs[i + 1] + h11 * h * slope(i + 1)


def foot_way(knots, p):
    """Where a foot goes at share `p`: `None` hangs, else (across, height
    over the top, toward the wall) or `"idle"`, mixed between knots."""
    if p <= knots[0][0]:
        return knots[0][1], None, 0.0
    for (a, va), (b, vb) in zip(knots, knots[1:]):
        if p <= b:
            return va, vb, smoothstep(a, b, p)
    return knots[-1][1], None, 0.0


def build(model):
    """The take's keys, {(node, path): values}, at `times`."""
    calm, hung = Take(model, IDLE[0]), Take(model, hang.HANG)
    times = np.linspace(0.0, SECONDS, int(round(SECONDS * RATE)) + 1)
    keyed = sorted(k for k in set(calm.channels) | set(hung.channels) if k[1] != "scale")
    names = model.names
    hips = names["Hips"]
    if (hips, "translation") not in keyed:
        keyed.append((hips, "translation"))
    idle = {k: calm.at(*k, IDLE[1]) for k in keyed}
    hanging = {k: hung.at(*k, 0.0) for k in keyed}
    channels = {k: np.array([idle[k]] * len(times)) for k in keyed}
    import hinges
    legs = {limb.side: limb for limb in hinges.limbs_of(model) if limb.kind == "leg"}
    x, y, z = np.eye(3)
    # Where the hang's and the idle's hips and feet are, from the box.
    hang_pose = pose_at(model, calm, {k: np.array([v]) for k, v in hanging.items()}, 0)
    idle_pose = pose_at(model, calm, {k: np.array([v]) for k, v in idle.items()}, 0)
    hang_hips = place_of(hang_pose, model, "Hips")
    idle_hips = place_of(idle_pose, model, "Hips")
    idle_feet = {name: place_of(idle_pose, model, name + "Foot") for name, _ in hang.sides()}
    idle_feet_turn = {name: idle_pose[names[name + "Foot"]][:3, :3] for name, _ in hang.sides()}
    end = np.array([idle_hips[1] + RISE, idle_hips[2] + ONTO])
    hips_way = [(p, end[0] if h is None and p > 0.0 else hang_hips[1] + (h or 0.0)) for p, h, _, _ in HIPS]
    depth_way = [(p, end[1] if d is None and p > 0.0 else hang_hips[2] + (d or 0.0)) for p, _, d, _ in HIPS]
    pitch_way = [(p, a) for p, _, _, a in HIPS]
    for key, t in enumerate(times):
        share = t / SECONDS
        p = way_up(share)
        risen = RISE * min(share / RISING, 1.0)
        on = ONTO * max(share - RISING, 0.0) / (1.0 - RISING)
        # The pose under it all: the hang's, going over to the idle's.
        towards_idle = smoothstep(0.3, SETTLE, p)
        for k in keyed:
            a, b = hanging[k], idle[k]
            channels[k][key] = slerp(a, b, towards_idle) if k[1] == "rotation" else a + (b - a) * towards_idle
        # The hips where the body is, less the box's rise.
        placed = pose_at(model, calm, channels, key)
        want = np.array([0.0, curve(hips_way, p), curve(depth_way, p)])
        want[1] -= risen
        want[2] -= on
        have = place_of(placed, model, "Hips")
        above = placed[model.parent[hips]][:3, :3] if hips in model.parent else np.eye(3)
        channels[(hips, "translation")][key] = channels[(hips, "translation")][key] + above.T @ (
            np.array([0.0, want[1], want[2]]) - np.array([0.0, have[1], have[2]]))
        pitch = np.radians(curve(pitch_way, p))
        settle = smoothstep(SETTLE, 1.0, p)
        # Over from the hips, and the rest from the low back, so the hips
        # stay level enough for a knee to come up in front.
        turn_world(model, channels, calm, key, "Hips", about(x, HIPS_SHARE * pitch * (1.0 - settle)))
        turn_world(model, channels, calm, key, "Spine", about(x, (1.0 - HIPS_SHARE) * pitch * (1.0 - settle)))
        curl = np.radians(CURL) * np.exp(-((p - CURL_AT) / 0.12) ** 2) * (1.0 - settle)
        turn_world(model, channels, calm, key, "Chest", about(x, curl))
        turn_world(model, channels, calm, key, "Neck", about(x, -LOOK * (pitch + curl) * (1.0 - settle)))
        # The hands: round the corner, then flat on the top, then off.
        wrap = np.radians(hang.WRAP)
        round_palm = -y * np.cos(wrap) + z * np.sin(wrap)
        round_ahead = z * np.cos(wrap) + y * np.sin(wrap)
        flat = smoothstep(FLAT_FROM, FLAT_BY, p)
        palm = round_palm * (1.0 - flat) + -y * flat
        palm /= np.linalg.norm(palm)
        ahead = round_ahead * (1.0 - flat) + z * flat
        ahead /= np.linalg.norm(ahead)
        off = smoothstep(LET_GO, SETTLE, p)
        pole_way = curve([(q, v) for q, v in ELBOWS], p)
        for name, sign in hang.sides():
            if off >= 1.0:
                break
            corner = np.array([sign * hang.APART / 2, TOP, FACE])
            on_corner = corner - round_ahead * hang.PALM_BACK - round_palm * hang.PALM_OFF
            on_top = corner + np.array([0.0, PALM_UP, IN])
            target = on_corner * (1.0 - flat) + on_top * flat
            target = target - np.array([0.0, risen, on])
            arm = [(names[name + b], "rotation") for b in ("Shoulder", "UpperArm", "LowerArm", "Hand")]
            before = {k: channels[k][key].copy() for k in arm}
            placed = pose_at(model, calm, channels, key)
            pole = np.array(pole_way) * np.array([sign, 1.0, 1.0])
            two_bone(model, channels, placed, (name + "UpperArm", name + "LowerArm", name + "Hand"), target, pole, key)
            placed = pose_at(model, calm, channels, key)
            facing = between(palm_down(model, placed, name), palm)
            turn_world(model, channels, calm, key, name + "Hand", about(*axis_angle(facing, 1.0)))
            placed = pose_at(model, calm, channels, key)
            fingers = place_of(placed, model, name + "MiddleProximal") - place_of(placed, model, name + "Hand")
            fingers = fingers - palm * (fingers @ palm)
            turn_world(model, channels, calm, key, name + "Hand",
                       between(fingers / np.linalg.norm(fingers), ahead))
            if off > 0.0:
                for k in arm:
                    channels[k][key] = slerp(channels[k][key], before[k], off)
        # The legs: hanging clear of the wall, then each foot up onto the top.
        for name, sign in hang.sides():
            placed = pose_at(model, calm, channels, key)
            hip = place_of(placed, model, name + "UpperLeg")
            knee, ankle = place_of(placed, model, name + "LowerLeg"), place_of(placed, model, name + "Foot")
            length = np.linalg.norm(knee - hip) + np.linalg.norm(ankle - knee)
            hung_at = hip + np.array([sign * 0.03, -HANG_DOWN * length, -0.03])
            hung_at[2] = min(hung_at[2], FACE - CLEAR)
            idle_at = idle_feet[name] + np.array([0.0, RISE - risen, ONTO - on])
            down = about(x, np.radians(TOES)) @ placed[names[name + "Foot"]][:3, :3]

            def spot(way):
                if way is None:
                    return hung_at, down
                if way == "idle":
                    return idle_at, idle_feet_turn[name]
                across, up, inward = way
                return np.array([across, TOP + up - risen, FACE + inward - on]), down if up < 0.0 else idle_feet_turn[name]
            a, b, share = foot_way(RIGHT_FOOT if name == "Right" else LEFT_FOOT, p)
            pa, ta = spot(a)
            pb, tb = spot(b) if share > 0.0 else (pa, ta)
            target = pa + (pb - pa) * share
            # A foot going on along the top to stand steps, not slides.
            if b == "idle" and a not in (None, "idle"):
                target = target + np.array([0.0, STEP_UP * np.sin(np.pi * share), 0.0])
            foot_turn = quat_matrix(slerp(matrix_quat(ta), matrix_quat(tb), share))
            # Hanging, the knee back off the wall; coming up, ahead to the
            # chest.
            rising = 0.0 if a is None and (b is None or share < 0.2) else 1.0
            pole = np.array([sign * 0.2, 0.0, -1.0]) if not rising else np.array([sign * 0.05, 0.6, 1.0])
            two_bone(model, channels, placed, (name + "UpperLeg", name + "LowerLeg", name + "Foot"), target,
                     pole, key, end_world=foot_turn, limb=legs[name], free=1.0)
        # Standing on the top: the idle, the hips where the box steps to.
        if settle > 0.0:
            for k in keyed:
                if k == (hips, "translation"):
                    goal = idle[k] + above.T @ np.array([0.0, RISE - risen, ONTO - on])
                    channels[k][key] = channels[k][key] + (goal - channels[k][key]) * settle
                elif k[1] == "rotation":
                    channels[k][key] = slerp(channels[k][key], idle[k], settle)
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
        print(f"pull_up: {ANIMATIONS} already has the pull-up")
        return
    if args.check:
        print(f"pull_up: {ANIMATIONS} has no pull-up")
        sys.exit(1)
    names = {a["name"] for a in model.json["animations"]}
    if marked(model) or NAME in names:
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    import hinges
    if marked(model, hinges.MARK) < hinges.VERSION:
        raise ValueError(f"{path}: run hinges.py first")
    if marked(model, hang.MARK) < hang.VERSION:
        raise ValueError(f"{path}: run hang.py first")
    written = {"done": {}, "users": hinges.users(model)}
    times, channels = build(model)
    add(model, NAME, times, channels)
    report = hinges.settle_take(model, model.json["animations"][-1], hinges.limbs_of(model), written)
    print(hinges.summary(NAME, report))
    print(f"pull_up: {NAME}, {len(times)} keys over {times[-1]:.2f} s")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
