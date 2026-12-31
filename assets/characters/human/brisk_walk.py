"""Adds a brisk walk to the starter takes: `BriskWalk`, the library's walk
(`Walk`, 0.97 m a second) taken up to 1.75 m a second, the default
character's walking speed (the Natural preset's `WalkSpeed`, 5 units).

The library has no walk between its stroll and its jog. The default
walk's blend tree mixed the jog into the stroll from 1 m a second up, so
at 1.75 m a second the character took 95 steps a minute, 1.1 m long,
with both feet off the ground for 0.18 s of every step and the hips
bobbing 9.6 cm: a slow jog (coordinator, 2026-12-30, on the film of the
everyday moves). A person walks at that speed: about 120 steps a minute,
each about 0.87 m, one foot always down and both down for about a fifth
of the stride, the hips bobbing 4 to 5 cm; they break into a jog only
from about 2 m a second.

At each key the take plays the walk's pose at the same share of its
cycle, `CYCLE` seconds long (the walk's is 1.33), and then:

- Each ankle goes as far ahead and behind of the cycle's middle as the
  stride is longer (`STRIDE`: the speed over the walk's, for the cycle's
  length), the foot turned in the world as the walk has it, the knee
  toward where the walk has it, folding on its hinge
  (`vault.leg_reach`). A foot in the air goes only `SWING` as high as
  the walk lifts it: taken further back at the walk's height, the
  trailing foot kicked up behind nearly to the knee, a runner's leg
  (coordinator, 2026-12-30). Gait studies give about 60 degrees of knee
  bend at most in the swing, the toes passing a few centimetres off the
  ground (the stroll's knee bends 75 degrees, this take's 60).
- The hips keep `BOB` of the walk's rise and fall, and go down only as
  far as the legs need to reach the ankles (`REACH`, of the leg's length,
  eased over the cycle), so the body rides over the stance leg.
- The upper arms swing `ARMS` times as far about their middle, turned
  `ARMS_BACK` degrees further back so the hands swing behind the hips as
  well as in front (the stroll's barely went behind), and `ARMS_OUT`
  degrees further out, so they pass beside the hips, and the spine and
  chest stand `UPRIGHT` degrees straighter, the neck keeping the head's
  turn: the stroll leans 10 degrees forward, a walker 2 to 5. The arms
  keep only `ARM_HARMONICS` of their motion over the cycle: one smooth
  swing a stride, without the stroll's sharp turn at each end.

    python brisk_walk.py            (no Blender needed)
    python brisk_walk.py --check

It adds the take to `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_brisk_walk` on the armature) so a second run changes
nothing. Run it last, after `stance_breath.py` (after `hinges.py` like
the other added takes): it settles its own take's elbows and knees on their hinges
(`hinges.settle_take`). Then copy the file into the sample projects as
`animations.py` says (test `the_brisk_walk_strides_and_never_leaves_the_ground`,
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
from posture import about, matrix_quat, quat_matrix  # noqa: E402
from vault import place_of, turn_world, two_bone  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_brisk_walk", 2
NAME = "BriskWalk"
SOURCE = "Walk"
RATE = 30.0
#: The take's speed and its cycle (two steps), seconds; the walk's own
#: speed (`mocap.SPEEDS`).
SPEED = 1.75
CYCLE = 1.0
WALK_SPEED = 0.97
#: How much of the walk's rise and fall the hips keep, and how far along
#: the leg (a share of its length) an ankle may be from the hip: nearly
#: straight, as a heel comes down (0.985 bent the knee 20 degrees and
#: kept the hips low, crouched).
BOB = 0.5
REACH = 0.998
#: The most the hips rise and fall over a step, metres.
BOB_MOST = 0.045
#: How much further the upper arms swing, and how much further back, degrees.
ARMS = 1.35
ARMS_BACK = 12.0
#: How much further out the upper arms hang, degrees. The stroll's hands
#: pass the hips close in; taken further back and swinging further, they
#: went through the default body's hips at each pass, and keeping them
#: clear (`arms_clear.rs`) shoved each arm out 5 cm in a few frames and
#: dropped it back, twice a stride: the arm stuttering back and forth in
#: Paul's review (2026-12-30). A walker's hands pass beside the thighs.
ARMS_OUT = 5.0
#: How many of the arms' harmonics over the cycle are kept: the first
#: alone, one smooth swing a stride. Taken up to a brisk walk's pace, the
#: stroll's arms turned back sharply at each end of the swing, the hands
#: speeding up at 19 m/s² against the hips (2026-12-30, Paul: "his arm
#: is stuttering back and forth"); a walker's swing is nearly a sine
#: (100STYLE's walk 6, this take's now 9 to 11, the most a 40 cm swing
#: once a second can be smooth at 8).
ARM_HARMONICS = 1
#: The most a foot behind rolls up onto its ball, degrees, done fully
#: only while its lowest point is on the ground (to `ROLL_CLEAR` metres
#: up, less and less), so a foot in the air isn't tipped up.
HEEL_UP = 45.0
ROLL_CLEAR = 0.1
#: How much higher a foot in the air is than the ground, of the walk's.
SWING = 0.35
#: How much straighter the spine and chest stand than the walk's, degrees.
UPRIGHT = 9.0


def stride(walk):
    """How much longer the take's stride is than the walk's."""
    return SPEED * CYCLE / (WALK_SPEED * walk.duration)


def power(q, k):
    """The turn `q` (x, y, z, w) taken `k` times as far."""
    q = np.asarray(q, float)
    if q[3] < 0:
        q = -q
    angle = 2.0 * np.arccos(np.clip(q[3], -1.0, 1.0))
    s = np.sqrt(max(1.0 - q[3] ** 2, 0.0))
    if s < 1e-9:
        return np.array([0.0, 0.0, 0.0, 1.0])
    axis = q[:3] / s
    half = angle * k / 2.0
    return np.concatenate([axis * np.sin(half), [np.cos(half)]])


def multiply(a, b):
    """The turn `a` then... as quaternions (x, y, z, w): a * b."""
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return np.array([
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ])


def inverse(q):
    return np.array([-q[0], -q[1], -q[2], q[3]])


def mean_turn(qs):
    qs = np.array(qs, float)
    qs = np.where((qs @ qs[0] < 0)[:, None], -qs, qs)
    m = qs.mean(axis=0)
    return m / np.linalg.norm(m)


def circular_smooth(values, passes):
    v = np.asarray(values, float).copy()
    for _ in range(passes):
        v = (np.roll(v, 1) + 2.0 * v + np.roll(v, -1)) / 4.0
    return v


def low_pass(turns, keep):
    """A cycle of turns (the last the same as the first) with only its
    first `keep` harmonics."""
    q = np.array(turns[:-1], float)
    for k in range(1, len(q)):
        if np.dot(q[k], q[k - 1]) < 0:
            q[k] = -q[k]
    spectrum = np.fft.rfft(q, axis=0)
    spectrum[keep + 1:] = 0
    q = np.fft.irfft(spectrum, n=len(q), axis=0)
    q /= np.linalg.norm(q, axis=1, keepdims=True)
    return np.vstack([q, q[:1]])


def build(model):
    """The take's keys, {(node, path): values}, at `times`."""
    walk = Take(model, SOURCE)
    count = int(round(CYCLE * RATE))
    times = np.linspace(0.0, CYCLE, count + 1)
    # Each key's share of the cycle, the last the same as the first.
    shares = [(k % count) / count for k in range(count + 1)]
    channels = {}
    for (i, path) in walk.channels:
        if path == "scale":
            continue
        channels[(i, path)] = np.array([walk.at(i, path, f * walk.duration) for f in shares])
    import hinges
    legs = {limb.side: limb for limb in hinges.limbs_of(model) if limb.kind == "leg"}
    hips = model.names["Hips"]
    sides = ("Left", "Right")
    # The walk as it is: ankles, knees, hips and feet in the world.
    placed = [pose_at(model, walk, channels, k) for k in range(count + 1)]
    ankles = {s: np.array([place_of(p, model, s + "Foot") for p in placed]) for s in sides}
    feet_world = {s: [p[model.names[s + "Foot"]][:3, :3].copy() for p in placed] for s in sides}
    knee_ways = {}
    for s in sides:
        ways = []
        for p in placed:
            hip, knee = place_of(p, model, s + "UpperLeg"), place_of(p, model, s + "LowerLeg")
            ways.append((knee - hip) / np.linalg.norm(knee - hip))
        knee_ways[s] = ways
    long = stride(walk)
    targets = {}
    for s in sides:
        middle = ankles[s][:count, 2].mean()
        at = ankles[s].copy()
        at[:, 2] = middle + (at[:, 2] - middle) * long
        targets[s] = at
    # The hips: a share of the walk's bob, then down only as far as the
    # legs need once a foot behind has rolled up onto its ball.
    # A foot in the air lifted only `SWING` as high: by how far its lowest
    # point (the ball, or the heel by the ankle) is off the ground.
    balls = {s: np.array([place_of(p, model, s + "Toes") for p in placed]) for s in sides}
    clear = {}
    for s in sides:
        clear[s] = np.minimum(balls[s][:, 1] - balls[s][:count, 1].min(),
                              ankles[s][:, 1] - ankles[s][:count, 1].min())
        lower = (1.0 - SWING) * clear[s]
        targets[s][:, 1] -= lower
        balls[s][:, 1] -= lower
    rest = placed[0]
    lengths = {}
    for s in sides:
        a, b, c = (place_of(rest, model, s + n) for n in ("UpperLeg", "LowerLeg", "Foot"))
        lengths[s] = np.linalg.norm(b - a) + np.linalg.norm(c - b)
    hips_y = np.array([place_of(p, model, "Hips")[1] for p in placed])
    middle_y = hips_y[:count].mean()
    rise = (hips_y - middle_y) * BOB - (hips_y - middle_y)
    toes_world = {s: [p[model.names[s + "Toes"]][:3, :3].copy() for p in placed] for s in sides}
    axis = np.array([1.0, 0.0, 0.0])
    for k, p in enumerate(placed):
        for s in sides:
            hip = place_of(p, model, s + "UpperLeg") + np.array([0.0, rise[k], 0.0])
            ball = balls[s][k] + (targets[s][k] - ankles[s][k])
            most = lengths[s] * REACH
            if np.linalg.norm(targets[s][k] - hip) <= most or targets[s][k][2] > hip[2]:
                continue
            # Roll the foot up about its ball (the toes kept flat) until the
            # ankle is within reach, or as far as `HEEL_UP`.
            lift = lambda angle: ball + about(axis, angle) @ (targets[s][k] - ball)
            way = 1.0 if lift(0.1)[1] > targets[s][k][1] else -1.0
            low, high = 0.0, np.radians(HEEL_UP)
            if np.linalg.norm(lift(way * high) - hip) > most:
                low = high
            for _ in range(30):
                mid = (low + high) / 2.0
                if np.linalg.norm(lift(way * mid) - hip) > most:
                    low = mid
                else:
                    high = mid
            high *= max(0.0, 1.0 - clear[s][k] / ROLL_CLEAR)
            turn = about(axis, way * high)
            targets[s][k] = lift(way * high)
            feet_world[s][k] = turn @ feet_world[s][k]
    down = np.zeros(count + 1)
    for k, p in enumerate(placed):
        for s in sides:
            hip = place_of(p, model, s + "UpperLeg") + np.array([0.0, rise[k], 0.0])
            to = targets[s][k] - hip
            across = np.hypot(to[0], to[2])
            most = lengths[s] * REACH
            if across < most:
                needed = (hip[1] - targets[s][k][1]) - np.sqrt(most ** 2 - across ** 2)
                down[k] = max(down[k], needed)
            else:
                down[k] = max(down[k], hip[1] - targets[s][k][1])
    down[count] = down[0]
    # Eased over the cycle, and never less than needed.
    eased = circular_smooth(down[:count], 6)
    eased = np.maximum(eased, down[:count])
    eased = circular_smooth(eased, 2)
    eased = np.append(eased, eased[0])
    # The rise and fall kept to `BOB_MOST`, from the lowest the legs need:
    # the stance knee bends a little more over the foot (as a walker's
    # does, 15 to 20 degrees) rather than the hips going up as high.
    raw = hips_y + rise - eased
    low = raw.min()
    raw = low + (raw - low) * min(1.0, BOB_MOST / max(raw.max() - low, 1e-6))
    parent = model.parent.get(hips)
    for k in range(count + 1):
        by = np.array([0.0, raw[k] - hips_y[k], 0.0])
        if parent is not None:
            above = placed[k][parent][:3, :3]
            by = np.linalg.solve(above, by)
        channels[(hips, "translation")][k] = channels[(hips, "translation")][k] + by
    # The arms swing further about their middle, and further back; the
    # body stands straighter.
    for s in sides:
        i = model.names[s + "UpperArm"]
        turns = channels[(i, "rotation")]
        middle = mean_turn(turns[:count])
        channels[(i, "rotation")] = np.array(
            [multiply(middle, power(multiply(inverse(middle), q), ARMS)) for q in turns])
    for k in range(count + 1):
        p = pose_at(model, walk, channels, k)
        hips_turn = p[hips][:3, :3]
        across = hips_turn @ np.array([1.0, 0.0, 0.0])
        for s in sides:
            # An arm hangs down, so a turn that leans the body forward
            # takes the hand back.
            turn_world(model, channels, walk, k, s + "UpperArm", about(across, np.radians(ARMS_BACK)))
            ahead = hips_turn @ np.array([0.0, 0.0, 1.0])
            way = 1.0 if s == "Left" else -1.0
            turn_world(model, channels, walk, k, s + "UpperArm", about(ahead, way * np.radians(ARMS_OUT)))
        straighter = -np.radians(UPRIGHT)
        turn_world(model, channels, walk, k, "Spine", about(across, straighter * 0.5))
        turn_world(model, channels, walk, k, "Chest", about(across, straighter * 0.5))
        turn_world(model, channels, walk, k, "Neck", about(across, -straighter))
    # The arms keep only their first harmonics over the cycle.
    for s in sides:
        for bone in ("UpperArm", "LowerArm", "Hand"):
            i = model.names[s + bone]
            channels[(i, "rotation")] = low_pass(channels[(i, "rotation")], ARM_HARMONICS)
    # The legs reach for the longer stride's ankles.
    for k in range(count + 1):
        for s in sides:
            p = pose_at(model, walk, channels, k)
            two_bone(model, channels, p, (s + "UpperLeg", s + "LowerLeg", s + "Foot"),
                     targets[s][k], knee_ways[s][k], k, end_world=feet_world[s][k], limb=legs[s])
            toes = model.names[s + "Toes"]
            channels[(toes, "rotation")][k] = matrix_quat(feet_world[s][k].T @ toes_world[s][k])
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
        print(f"brisk_walk: {ANIMATIONS} already has the brisk walk")
        return
    if args.check:
        print(f"brisk_walk: {ANIMATIONS} has no brisk walk")
        sys.exit(1)
    if marked(model) or any(a["name"] == NAME for a in model.json["animations"]):
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    import hinges
    if marked(model, hinges.MARK) < hinges.VERSION:
        raise ValueError(f"{path}: run hinges.py first, whose joints the walk's legs keep to")
    times, channels = build(model)
    add(model, NAME, times, channels)
    written = {"done": {}, "users": hinges.users(model)}
    report = hinges.settle_take(model, model.json["animations"][-1], hinges.limbs_of(model), written)
    print(hinges.summary(NAME, report))
    print(f"brisk_walk: {NAME}, {len(times)} keys over {times[-1]:.2f} s, stride x{stride(Take(model, SOURCE)):.2f}")
    mark(model)
    model.write()


if __name__ == "__main__":
    main()
