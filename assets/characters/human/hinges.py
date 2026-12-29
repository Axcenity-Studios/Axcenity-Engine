"""Bends the starter takes' elbows and knees as hinges.

An elbow folds about one axis, fixed across the upper arm, and doesn't
turn about the forearm's length: the forearm turns (the palm over) along
its whole length, between the elbow and the wrist, which the twist bones
spread over the skin. A knee is the same on the thigh, with a little turn
of the shin once it is bent, and none when it is straight.

The library's takes, brought onto this skeleton by `mocap.py`, break both
rules. Its elbows turn about the forearm (the thumbs up, `Yes`, turned the
left forearm 104 degrees about itself at a straight elbow, so the skin
there wound up and pinched like a sweet wrapper; Paul, 2026-12-29, on a
picture of it), bend off their hinge (the same arm 45 degrees sideways
on the way up; most takes 10 to 25 degrees, as the two skeletons' arms
roll differently at rest), and its standing knees turn the shin on the
thigh (`Idle`'s right one 42 degrees, which every take that starts from
the library's stance has).

For each arm and leg at each key this keeps every joint where it is and
the hand or foot turned in the world as it is, and moves the turn to
where a body makes it:

- **Bend on the hinge**: the upper arm (thigh) is turned about its own
  length, which moves neither the elbow nor anything below it, until the
  forearm (shin) lies across the hinge's axis. A nearly straight joint
  has no plane to bend in, so this fades in between `FLAT` and `BENT`
  degrees of bend.
- **No turn at a straight joint**: below `BENT`, the turn about the
  limb's length is shared between the shoulder (hip) and the wrist
  (ankle) in proportion to how far each turns that way (`SHARE`), as a
  straight arm turns from the shoulder and the forearm together.
- **The forearm turns, not the elbow**: what turn about the forearm's
  (shin's) length is left at the joint goes on to the hand (foot), which
  keeps its turn in the world, so the twist bones spread it from the
  elbow to the wrist. A bent knee keeps up to `KNEE_TURN` degrees.

    python hinges.py            (no Blender needed)
    python hinges.py --check
    python hinges.py --report   (what it would change, writing nothing)

It rewrites `HumanoidAnimations.glb` in place and marks it
(`extras.axcenity_hinges` on the armature) so a second run changes
nothing. Run it last of the steps that change takes (after `jog_stop.py`),
then copy the file into the sample projects as `animations.py` says.
"""

import argparse
import os
import struct
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from knuckles import File, turn  # noqa: E402
from posture import matrix_quat  # noqa: E402

ANIMATIONS = "HumanoidAnimations.glb"
MARK, VERSION = "axcenity_hinges", 2
SIDES = ("Left", "Right")
#: (limb, the bone above the hinge, the hinge's bone, the bone it carries).
LIMBS = (("arm", "UpperArm", "LowerArm", "Hand"), ("leg", "UpperLeg", "LowerLeg", "Foot"))
#: Degrees of bend below which the hinge's plane isn't used, and from
#: which it is used wholly.
FLAT, BENT = 10.0, 35.0
#: How far each end of a straight limb turns about its length, either way
#: from rest (degrees): the shoulder or hip, and the forearm or foot. A
#: straight limb's turn is shared between them in this proportion. The
#: forearm's is its whole range from the palm facing in (the A-pose's
#: rest, halfway between palm forward and palm back); a foot turns little
#: about the shin, so a straight leg turns from the hip.
SHARE = {"arm": (90.0, 85.0), "leg": (40.0, 8.0)}
#: Degrees of turn about the shin a fully bent knee keeps.
KNEE_TURN = 20.0
#: The most each end of a limb is turned to put a joint on its hinge, in
#: degrees about the limb from rest: the shoulder or hip, then the forearm
#: or foot. Each is just inside the twist limit `crates/anim/src/anatomy.rs`
#: gives that joint. Past them a take's own turn is kept (a sword swung over
#: the head still turns as far as it did), so what's left stays at the joint.
MOST = {"arm": (88.0, 83.0), "leg": (38.0, 23.0)}
#: A thigh may turn further about its length as the knee folds deep (a
#: slide's tucked leg, a kneel): from the leg's `MOST` at `DEEP[0]` degrees
#: of knee bend to `DEEP[2]` at `DEEP[1]`. A hip bent up turns further
#: than a straight one, and without it the knee is left bent off its hinge.
DEEP = (60.0, 100.0, 55.0)


def about(axis, angle):
    """A turn by `angle` radians about the unit `axis`."""
    x, y, z = axis
    c, s = np.cos(angle), np.sin(angle)
    t = 1 - c
    return np.array([[c + x * x * t, x * y * t - z * s, x * z * t + y * s],
                     [y * x * t + z * s, c + y * y * t, y * z * t - x * s],
                     [z * x * t - y * s, z * y * t + x * s, c + z * z * t]])


def unit(v):
    return v / np.linalg.norm(v)


def arc(a, b):
    """The shortest turn from unit `a` to unit `b`."""
    axis = np.cross(a, b)
    s, c = np.linalg.norm(axis), float(np.dot(a, b))
    if s < 1e-9:
        if c > 0:
            return np.eye(3)
        other = np.array([1.0, 0, 0]) if abs(a[0]) < 0.9 else np.array([0, 1.0, 0])
        return about(unit(np.cross(a, other)), np.pi)
    return about(axis / s, np.arctan2(s, c))


def twist(m, axis):
    """The turn of matrix `m` about unit `axis` (radians), its swing taken out."""
    q = matrix_quat(m)
    angle = 2 * np.arctan2(np.dot(q[:3], axis), q[3])
    return (angle + np.pi) % (2 * np.pi) - np.pi


def signed(a, b, axis):
    """The angle (radians) from `a` to `b` about `axis`, both across it."""
    return np.arctan2(np.dot(axis, np.cross(a, b)), np.dot(a, b))


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def held(x, start, limit):
    """`x` (radians) brought within ±`limit`, or within ±|`start`| if
    that's further: smoothly, so it is nearly `x` well inside."""
    limit = max(limit, abs(start))
    knee = 0.8 * limit
    if abs(x) <= knee:
        return x
    over = abs(x) - knee
    room = limit - knee
    return np.sign(x) * (knee + room * np.tanh(over / room))


def soft(x, limit):
    """`x` held within ±`limit` by a smooth curve (nearly `x` well inside)."""
    return 0.0 if limit <= 1e-9 else limit * np.tanh(x / limit)


class Limb:
    """One arm or leg of the skeleton: its axes, in the upper bone's space."""

    def __init__(self, model, side, kind, upper, hinge, end):
        nodes = model.json["nodes"]
        self.kind, self.side = kind, side
        self.upper, self.hinge, self.end = (model.names[side + b] for b in (upper, hinge, end))
        self.name = f"{side} {kind}"
        rest = lambda i: turn(nodes[i].get("rotation", (0, 0, 0, 1)))
        place = lambda i: np.array(nodes[i].get("translation", (0, 0, 0)), float)
        self.rest_upper, self.rest_hinge, self.rest_end = rest(self.upper), rest(self.hinge), rest(self.end)
        #: Each bone's length, in its own axes.
        self.along_upper = unit(place(self.hinge))
        self.along_hinge = unit(place(self.end))
        #: Where the hinge's bone points at rest, in the upper bone's axes.
        self.rest_dir = self.rest_hinge @ self.along_hinge
        # The body's axes at rest, as `anatomy.rs` works them out.
        world = lambda name: model.world(model.names[name])
        hips, chest = world("Hips")[:3, 3], world("Chest")[:3, 3]
        up = unit(chest - hips)
        left = world("LeftUpperLeg")[:3, 3] - world("RightUpperLeg")[:3, 3]
        left = unit(left - up * left.dot(up))
        ahead = np.cross(left, up)
        upper_world = world(side + upper)[:3, :3]
        dir_world = upper_world @ self.rest_dir
        # An elbow folds the forearm ahead, a knee the shin behind.
        axis = np.cross(dir_world, ahead if kind == "arm" else -ahead)
        self.axis = unit(upper_world.T @ axis)
        #: The way the hinge's bone goes as the joint starts to bend.
        self.fold = unit(np.cross(self.axis, self.rest_dir))

    def settle(self, upper, hinge, end):
        """New (upper, hinge, end) local turns for one key, and what it did."""
        u = self.along_upper
        d = hinge @ self.along_hinge
        off0 = np.degrees(np.arcsin(np.clip(abs(d.dot(self.axis)), 0, 1)))
        bent = np.degrees(np.arccos(np.clip(d.dot(self.rest_dir), -1, 1)))
        w = smoothstep(FLAT, BENT, bent)
        # The roll that puts the bend across the hinge's axis.
        across = lambda v: v - u * v.dot(u)
        fold, now = across(self.fold), across(d)
        plane = 0.0
        if np.linalg.norm(now) > 1e-6 and np.linalg.norm(fold) > 1e-6:
            # Always onto the side it folds to: a joint bent backward
            # bends too little for the plane to count (`FLAT`).
            plane = signed(unit(fold), unit(now), u)
        # The straight limb's turn about its length, shared.
        swing = arc(self.rest_dir, d)
        roll0 = twist(swing.T @ hinge @ self.rest_hinge.T, self.rest_dir)
        top0 = twist(upper @ self.rest_upper.T, self.rest_upper @ u)
        low0 = twist(end @ self.rest_end.T, self.along_hinge)
        top_range, low_range = SHARE[self.kind]
        a, b = 1 / top_range ** 2, 1 / low_range ** 2
        # The roll moved to the top end minimising a*(top)^2 + b*(low)^2.
        split = (b * (low0 + roll0) - a * top0) / (a + b)
        phi = w * plane + (1 - w) * split
        top_most, low_most = MOST[self.kind]
        if self.kind == "leg":
            top_most += (DEEP[2] - top_most) * smoothstep(DEEP[0], DEEP[1], bent)
        top_most, low_most = np.radians(top_most), np.radians(low_most)
        phi = held(top0 + phi, top0, top_most) - top0
        spin = about(u, phi)
        upper = upper @ spin
        hinge = spin.T @ hinge
        # What turn about the hinge's bone is left, past what it may keep.
        d = hinge @ self.along_hinge
        swing = arc(self.rest_dir, d)
        roll = twist(swing.T @ hinge @ self.rest_hinge.T, self.rest_dir)
        keep = soft(roll, np.radians(KNEE_TURN) * w) if self.kind == "leg" else 0.0
        moved = held(low0 + roll - keep, low0, low_most) - low0
        spin = about(self.along_hinge, -moved)
        hinge = hinge @ spin
        end = spin.T @ end
        off = np.degrees(np.arcsin(np.clip(abs((hinge @ self.along_hinge).dot(self.axis)), 0, 1)))
        return upper, hinge, end, dict(
            bend=bent, roll_before=np.degrees(roll0), roll_after=np.degrees(roll - moved),
            off_before=off0,
            off_after=off, top=np.degrees(twist(upper @ self.rest_upper.T, self.rest_upper @ u)),
            low=np.degrees(twist(end @ self.rest_end.T, self.along_hinge)), top0=np.degrees(top0),
            low0=np.degrees(low0))


class Keys:
    """One take's rotation keys for some bones, on one set of times."""

    def __init__(self, model, animation, bones):
        self.model, self.animation = model, animation
        self.channels = {}
        for index, channel in enumerate(animation["channels"]):
            target = channel["target"]
            if target["path"] == "rotation":
                self.channels[target["node"]] = channel
        samplers = [animation["samplers"][self.channels[b]["sampler"]] for b in bones if b in self.channels]
        # The times of the bone keyed most often.
        best = max(samplers, key=lambda s: model.json["accessors"][s["input"]]["count"])
        self.input = best["input"]
        self.times = model.read(self.input)[:, 0]

    def turns(self, bone):
        nodes = self.model.json["nodes"]
        channel = self.channels.get(bone)
        if channel is None:
            q = np.tile(np.array(nodes[bone].get("rotation", (0, 0, 0, 1)), float), (len(self.times), 1))
        else:
            sampler = self.animation["samplers"][channel["sampler"]]
            times = self.model.read(sampler["input"])[:, 0]
            values = self.model.read(sampler["output"]).astype(float)
            if len(times) == len(self.times) and np.allclose(times, self.times):
                q = values
            elif sampler.get("interpolation") == "STEP" or len(times) == 1:
                index = np.clip(np.searchsorted(times, self.times, side="right") - 1, 0, len(times) - 1)
                q = values[index]
            else:
                # Keys at other times are read between them (lerped and
                # normalised, as the engine plays linear keys).
                for k in range(1, len(values)):
                    if np.dot(values[k], values[k - 1]) < 0:
                        values[k] = -values[k]
                q = np.stack([np.interp(self.times, times, values[:, k]) for k in range(4)], axis=1)
                q /= np.linalg.norm(q, axis=1, keepdims=True)
        return np.array([turn(v) for v in q])


def append(model, values):
    """Adds `values` (rows of 4 floats) as a new accessor; returns its index."""
    data = np.ascontiguousarray(values, dtype="<f4").tobytes()
    model.bin += b"\0" * (-len(model.bin) % 4)
    offset = len(model.bin)
    model.bin += data
    views, accessors = model.json["bufferViews"], model.json["accessors"]
    views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(data)})
    accessors.append({"bufferView": len(views) - 1, "componentType": 5126, "count": len(values),
                      "type": "VEC4"})
    return len(accessors) - 1


def chain_key(model, animation, bones):
    """What a take's keys for `bones` are: their samplers' accessors."""
    out = []
    for channel in animation["channels"]:
        target = channel["target"]
        if target["path"] == "rotation" and target["node"] in bones:
            sampler = animation["samplers"][channel["sampler"]]
            out.append((target["node"], sampler["input"], sampler["output"], sampler.get("interpolation")))
    return tuple(sorted(out))


def users(model):
    """Each accessor: the (take, channel index) pairs whose samplers read it."""
    out = {}
    for animation in model.json["animations"]:
        for index, channel in enumerate(animation["channels"]):
            sampler = animation["samplers"][channel["sampler"]]
            for accessor in (sampler["input"], sampler["output"]):
                out.setdefault(accessor, set()).add(animation["name"])
    return out


def settle_take(model, animation, limbs, written):
    """Does it to one take. Returns its limbs' summaries.

    `written` maps a take's keys (`chain_key`) to the new samplers made for
    them, so a take's copy with root motion, which plays the same keys,
    gets the same ones (None: change nothing)."""
    bones = [b for limb in limbs for b in (limb.upper, limb.hinge, limb.end)]
    key = chain_key(model, animation, bones)
    keys = Keys(model, animation, bones)
    if written is not None and key in written["done"]:
        made = written["done"][key]
        for bone, sampler in made.items():
            channel = keys.channels.get(bone)
            animation["samplers"].append(dict(sampler))
            if channel is None:
                animation["channels"].append({"sampler": len(animation["samplers"]) - 1,
                                              "target": {"node": bone, "path": "rotation"}})
            else:
                channel["sampler"] = len(animation["samplers"]) - 1
        return None
    turns = {b: keys.turns(b) for b in bones}
    report = {}
    for limb in limbs:
        stats = []
        for k in range(len(keys.times)):
            u, h, e, s = limb.settle(turns[limb.upper][k], turns[limb.hinge][k], turns[limb.end][k])
            turns[limb.upper][k], turns[limb.hinge][k], turns[limb.end][k] = u, h, e
            stats.append(s)
        report[limb.name] = stats
    if written is None:
        return report
    # The takes that play these keys (the take and its root motion copy).
    group = {a["name"] for a in model.json["animations"] if chain_key(model, a, bones) == key}
    made = {}
    for bone in bones:
        rows = np.array([matrix_quat(m) for m in turns[bone]])
        # One hemisphere, so keys read between don't go the long way.
        for k in range(1, len(rows)):
            if np.dot(rows[k], rows[k - 1]) < 0:
                rows[k] = -rows[k]
        channel = keys.channels.get(bone)
        sampler = animation["samplers"][channel["sampler"]] if channel is not None else None
        # Written where the keys were when only these takes read them and
        # they are keyed on the same times; else added.
        if (sampler is not None and sampler["input"] == keys.input
                and sampler.get("interpolation", "LINEAR") == "LINEAR"
                and model.json["accessors"][sampler["output"]]["count"] == len(rows)
                and written["users"].get(sampler["output"], set()) <= group):
            model.put(sampler["output"], rows.astype(np.float32))
            made[bone] = sampler
            continue
        output = append(model, rows)
        sampler = {"input": keys.input, "output": output, "interpolation": "LINEAR"}
        animation["samplers"].append(sampler)
        if channel is None:
            animation["channels"].append({"sampler": len(animation["samplers"]) - 1,
                                          "target": {"node": bone, "path": "rotation"}})
        else:
            channel["sampler"] = len(animation["samplers"]) - 1
        made[bone] = sampler
    written["done"][key] = made
    return report


def marked(model):
    return max((node.get("extras") or {}).get(MARK, 0) for node in model.json["nodes"])


def mark(model):
    top = model.json["skins"][0]["joints"][0] if model.json.get("skins") else model.names["Root"]
    while top in model.parent:
        top = model.parent[top]
    model.json["nodes"][top].setdefault("extras", {})[MARK] = VERSION


def limbs_of(model):
    return [Limb(model, side, *limb) for side in SIDES for limb in LIMBS]


def summary(name, report):
    parts = []
    for limb, stats in report.items():
        worst = lambda key: max(stats, key=lambda s: abs(s[key]))[key]
        parts.append(f"{limb}: roll {worst('roll_before'):+5.0f}->{worst('roll_after'):+4.0f} "
                     f"off {max(s['off_before'] for s in stats):3.0f}->{max(s['off_after'] for s in stats):2.0f} "
                     f"top {worst('top0'):+4.0f}->{worst('top'):+4.0f} low {worst('low0'):+4.0f}->{worst('low'):+4.0f}")
    return f"{name:22s} " + " | ".join(parts)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="say whether it is still to do and change nothing")
    parser.add_argument("--report", action="store_true", help="print what it would change and write nothing")
    parser.add_argument("--takes", nargs="*", help="only these takes (with --report)")
    args = parser.parse_args()
    path = os.path.join(args.folder, ANIMATIONS)
    model = File(path)
    if marked(model) >= VERSION and not args.report:
        print(f"hinges: {ANIMATIONS} already bends its takes' elbows and knees as hinges")
        return
    if args.check:
        print(f"hinges: {ANIMATIONS} still bends elbows and knees as the library does")
        sys.exit(1)
    if marked(model) and not args.report:
        raise ValueError(f"{path} carries an older version of this change: build it again first")
    limbs = limbs_of(model)
    written = None if args.report else {"done": {}, "users": users(model)}
    for animation in model.json["animations"]:
        if args.takes and animation["name"] not in args.takes:
            continue
        report = settle_take(model, animation, limbs, written)
        if report is None:
            print(f"{animation['name']:22s} plays keys already done")
        else:
            print(summary(animation["name"], report))
    if written is not None:
        mark(model)
        model.write()


if __name__ == "__main__":
    main()
