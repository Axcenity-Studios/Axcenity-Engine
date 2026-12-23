"""Gives the human base pose corrective shapes: at the shoulders, the
elbows and the knees.

Linear skinning blends the corners where two bones meet by averaging
where each bone would carry them, and an average of two turned points
lies inside the arc they turn on: a bent elbow or knee goes thin and
pinched on its outside, and a raised or lowered arm loses the round of
its shoulder (Paul, 2026-12-22, after comparing Humanoit's characters,
whose bodies lean on corrective shapes as their joints turn). A
corrective shape puts that back: the engine leans the body on it as far
as its bone has turned (`crates/anim/src/correctives.rs`, whose
`CORRECTIVES` hold the rules this writes; a test holds the two to each
other).

Each shape is what **dual quaternion skinning** makes of the joint in the
pose the shape is full at, where linear skinning makes something else.
Dual quaternion skinning blends the bones' turns rather than the points
they carry, so a blended corner swings round the joint on the arc and the
joint keeps its thickness; the two agree wherever a corner follows one
bone, so the difference is the joint's alone. It is masked to the joint
(`near`, `far`) and carried back to rest through the corner's own skinning
matrix, so in that pose the skin is where dual quaternion skinning puts
it, and in poses short of it the engine's ramp leans part way.

- **Elbow** and **knee**: the lower bone bent forward (the hand) or back
  (the heel): `Bent` from 30 to 90 degrees and `Folded` from 90 to 135
  on top of it (the skin's error grows faster than the angle, which one
  ramp eased from 0 overshot early in the bend). The outside of the bend
  only: inside it dual quaternion skinning swells a lip over the crease.
- **Shoulder**: the upper arm raised from the base's rest (45 degrees
  below level) to level (`Level`, full at 45) and on to 60 degrees above
  level (`Raised`, from 45 to 105: what `Level` doesn't already give), on
  the top of the shoulder only (under it the armpit swells into a
  pillow), and lowered to hang (`Lowered`, full at 35).

Every bone's place, the skin's weights and the body at rest are
unchanged: a shape is nothing at rest. The garments in `wardrobe` and
`items` get copies by the skin under them (`wardrobe_shapes.py`), and
`default_model.py` keeps the shapes in `Humanoid.glb`.

    python correctives.py            (plain Python and NumPy; about half a minute)
    python correctives.py --check    (fails if the files don't have them as made now)

Run it after `refine.py` and before `default_model.py`; a second run
writes the same shapes again.
"""

import argparse
import glob
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import numpy as np  # noqa: E402

import wardrobe_shapes  # noqa: E402
from glb import Glb  # noqa: E402
from refine import Writer, read  # noqa: E402

PARTS = "HumanParts.glb"
DATA = "Human.build.json"
BODY = "Body"
PREFIX = "Corrective_"
SIDES = ("Left", "Right")
#: Up and forward in the file (glTF: Y up, the character facing +Z).
UP, FORWARD = np.array([0.0, 1.0, 0.0]), np.array([0.0, 0.0, 1.0])

#: Each shape: (name, bone, the bone it turns towards, which way that bone's
#: end goes, degrees it starts at, degrees it is full at, the mask's full
#: radius and its edge (metres from the bone's head at rest), and which
#: side of the bend it keeps, if only one: on the elbows and knees the
#: outside, since inside dual quaternion skinning swells the skin into a
#: lip over the crease; on a raised arm the inside, the top of the
#: shoulder, since under it the armpit swells into a pillow).
OUTSIDE, INSIDE = -1.0, 1.0
#: The fingers that have shapes (not the thumb).
FINGERS = ("Index", "Middle", "Ring", "Little")
#: A finger's joints, by the ends of their bones' names.
JOINTS = ("Proximal", "Intermediate", "Distal")
SHAPES = [
    ("Shoulder_Level", "UpperArm", "LowerArm", UP, 0.0, 45.0, 0.10, 0.17, INSIDE),
    ("Shoulder_Raised", "UpperArm", "LowerArm", UP, 45.0, 105.0, 0.10, 0.17, INSIDE),
    ("Shoulder_Lowered", "UpperArm", "LowerArm", -UP, 0.0, 35.0, 0.10, 0.17, None),
    ("Elbow_Bent", "LowerArm", "Hand", FORWARD, 30.0, 90.0, 0.07, 0.12, OUTSIDE),
    ("Elbow_Folded", "LowerArm", "Hand", FORWARD, 90.0, 135.0, 0.07, 0.12, OUTSIDE),
    ("Knee_Bent", "LowerLeg", "Foot", -FORWARD, 30.0, 90.0, 0.09, 0.15, OUTSIDE),
    ("Knee_Folded", "LowerLeg", "Foot", -FORWARD, 90.0, 135.0, 0.09, 0.15, OUTSIDE),
]
#: The fingers (not the thumb), agreed with the pistol work (2026-12-22):
#: each joint's shape is full at these degrees of curl toward the palm,
#: and only the back of the finger moves (the palm side, the pads and the
#: web hold a grip and stay as they are). A finger curls about one axis,
#: square to its first bone and the palm, as the editor's hand posing
#: turns it (`Rig.curl`).
FINGER_FULL = {"Proximal": 90.0, "Intermediate": 110.0, "Distal": 70.0}
#: How wide (metres) a one-sided mask fades from one side of the bend to the other.
SIDE = 0.04
#: The same on a finger, a few millimetres thick: 6 mm.
FINGER_SIDE = 0.006
#: How far (metres) a finger's correction blends from one joint's shape to
#: the next's, across the point halfway between them.
FINGER_BLEND = 0.006
#: A corner a shape moves less than this (metres) is left out of it.
LEAST = 0.00002


# ---------------------------------------------------------------- the rig


def quat_matrix(q):
    x, y, z, w = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def matrix_quat(m):
    """A rotation matrix's quaternion (x, y, z, w)."""
    trace = np.trace(m)
    if trace > 0:
        s = np.sqrt(trace + 1.0) * 2
        return np.array([(m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s, 0.25 * s])
    i = int(np.argmax(np.diag(m)))
    j, k = (i + 1) % 3, (i + 2) % 3
    s = np.sqrt(1.0 + m[i, i] - m[j, j] - m[k, k]) * 2
    q = np.zeros(4)
    q[i] = 0.25 * s
    q[j] = (m[j, i] + m[i, j]) / s
    q[k] = (m[k, i] + m[i, k]) / s
    q[3] = (m[k, j] - m[j, k]) / s
    return q


def turn_about(axis, degrees):
    a = np.asarray(axis, dtype=np.float64)
    a = a / np.linalg.norm(a)
    t = np.radians(degrees)
    k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + np.sin(t) * k + (1 - np.cos(t)) * k @ k


def local_matrix(node):
    if "matrix" in node:
        return np.array(node["matrix"], dtype=np.float64).reshape(4, 4).T
    m = np.eye(4)
    m[:3, :3] = quat_matrix(node.get("rotation", [0, 0, 0, 1])) @ np.diag(node.get("scale", [1, 1, 1]))
    m[:3, 3] = node.get("translation", [0, 0, 0])
    return m


class Rig:
    """The parts file's skeleton at rest, and its skinning matrices in a pose."""

    def __init__(self, model):
        nodes = model.json["nodes"]
        self.parent = {c: i for i, node in enumerate(nodes) for c in node.get("children", [])}
        self.index = {node.get("name"): i for i, node in enumerate(nodes)}
        skin = model.json["skins"][0]
        self.joints = skin["joints"]
        self.joint_names = [nodes[j].get("name") for j in self.joints]
        self.inverse_bind = read(model, skin["inverseBindMatrices"]).astype(np.float64).reshape(-1, 4, 4).transpose(0, 2, 1)
        self.local = [local_matrix(node) for node in nodes]
        self.rest = self.world(self.local)

    def world(self, local):
        out = [None] * len(local)

        def of(i):
            if out[i] is None:
                out[i] = of(self.parent[i]) @ local[i] if i in self.parent else local[i]
            return out[i]

        for i in range(len(local)):
            of(i)
        return out

    def head(self, bone):
        return self.rest[self.index[bone]][:3, 3]

    def axis(self, bone, toward, way):
        """The axis (in the bone's parent at rest) that turns `bone` so its
        end (`toward`'s head) goes `way`."""
        along = self.head(toward) - self.head(bone)
        axis = np.cross(along, way)
        axis /= np.linalg.norm(axis)
        parent = self.rest[self.parent[self.index[bone]]][:3, :3]
        local = parent.T @ axis
        return local / np.linalg.norm(local)

    def curl(self, side, finger, bone):
        """How a finger bone curls toward the palm, as the editor's hand
        posing (`editor-tools` `posing/hands.rs`) curls it: the palm faces
        along the hand crossed with the line of knuckles (mirrored between
        the hands), and every joint of the finger turns about one axis,
        square to its first bone and the palm. Returns that axis in
        `bone`'s parent at rest, and for each of the finger's bones its
        head and its way toward the palm (square to that bone), which the
        one-sided mask reads a corner by (`finger_side`)."""
        knuckles = [self.head(f"{side}{f}Proximal") for f in FINGERS]
        along = np.mean(knuckles, axis=0) - self.head(f"{side}Hand")
        along /= np.linalg.norm(along)
        across = knuckles[0] - knuckles[-1]
        across /= np.linalg.norm(across)
        palm = np.cross(along, across) * (1.0 if side == "Left" else -1.0)
        palm /= np.linalg.norm(palm)
        bones = [f"{side}{finger}{joint}" for joint in JOINTS]
        heads = [self.head(b) for b in bones]
        axis = np.cross(heads[1] - heads[0], palm)
        axis /= np.linalg.norm(axis)
        frames = {}
        for k, b in enumerate(bones):
            seg = heads[min(k + 1, 2)] - heads[min(k, 1)]
            way = np.cross(axis, seg)
            frames[b] = (heads[k], way / np.linalg.norm(way))
        parent = self.rest[self.parent[self.index[bone]]][:3, :3]
        local = parent.T @ axis
        return local / np.linalg.norm(local), frames

    def skinning(self, bone=None, axis=None, degrees=0.0):
        """Every joint's skinning matrix with `bone` turned `degrees` about
        `axis` (in its parent's space), as the engine turns it: the turn
        before the bone's own rest rotation."""
        local = list(self.local)
        if bone is not None:
            i = self.index[bone]
            m = local[i].copy()
            m[:3, :3] = turn_about(axis, degrees) @ m[:3, :3]
            local[i] = m
        world = self.world(local)
        return np.stack([world[j] @ self.inverse_bind[k] for k, j in enumerate(self.joints)])


# ---------------------------------------------------------------- skinning


def linear(points, joints, weights, mats):
    """Linear blend skinning: the points and each corner's blended matrix."""
    blended = np.einsum("vk,vkij->vij", weights, mats[joints])
    return np.einsum("vij,vj->vi", blended, np.c_[points, np.ones(len(points))])[:, :3], blended


def qmul(a, b):
    ax, ay, az, aw = np.moveaxis(a, -1, 0)
    bx, by, bz, bw = np.moveaxis(b, -1, 0)
    return np.stack([aw * bx + ax * bw + ay * bz - az * by,
                     aw * by - ax * bz + ay * bw + az * bx,
                     aw * bz + ax * by - ay * bx + az * bw,
                     aw * bw - ax * bx - ay * by - az * bz], -1)


def dual_quaternion(points, joints, weights, mats):
    """Dual quaternion skinning (Kavan et al. 2007) of the same corners."""
    real = np.stack([matrix_quat(m[:3, :3]) for m in mats])
    moved = np.c_[mats[:, :3, 3], np.zeros(len(mats))]
    dual = 0.5 * qmul(moved, real)
    main = real[joints[np.arange(len(joints)), np.argmax(weights, axis=1)]]
    sign = np.sign((real[joints] * main[:, None, :]).sum(-1))
    sign[sign == 0] = 1
    r = (weights[..., None] * sign[..., None] * real[joints]).sum(1)
    d = (weights[..., None] * sign[..., None] * dual[joints]).sum(1)
    length = np.linalg.norm(r, axis=1, keepdims=True)
    r, d = r / length, d / length
    u, w = r[:, :3], r[:, 3:]
    t = 2 * np.cross(u, points)
    turned = points + w * t + np.cross(u, t)
    return turned + 2 * qmul(d, r * np.array([-1, -1, -1, 1]))[:, :3]


def corner_normals(points, triangles, welded, count):
    """Area-weighted normals, shared by corners in the same place."""
    a, b, c = (points[triangles[:, i]] for i in range(3))
    face = np.cross(b - a, c - a)
    out = np.zeros((count, 3))
    for i in range(3):
        np.add.at(out, welded[triangles[:, i]], face)
    out = out[welded]
    return out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-12)


# ---------------------------------------------------------------- the shapes


def mesh_edges(triangles, welded):
    """The mesh's edges between places (corners welded), each once."""
    pairs = welded[np.r_[triangles[:, [0, 1]], triangles[:, [1, 2]], triangles[:, [2, 0]]]]
    pairs = np.unique(np.sort(pairs, axis=1), axis=0)
    return pairs[pairs[:, 0] != pairs[:, 1]]


def averaged_once(normals, edges, welded, count):
    """`normals` (per corner) each added to its neighbours' once: so where
    the body's coarse mesh folds at a deep bend (a knee at 135 degrees
    turns 77 degrees between neighbours) the fold doesn't shade as a dark
    crease. It halves the worst turn between neighbours and keeps the
    normals within about 5 degrees of the faces' at the middle."""
    place = np.zeros((count, 3))
    np.add.at(place, welded, normals)
    summed = place.copy()
    np.add.at(summed, edges[:, 0], place[edges[:, 1]])
    np.add.at(summed, edges[:, 1], place[edges[:, 0]])
    summed /= np.maximum(np.linalg.norm(summed, axis=1, keepdims=True), 1e-12)
    return summed[welded]


def smooth(t):
    t = np.clip(t, 0.0, 1.0)
    return t * t * (3 - 2 * t)


def finger_side(rest, joints, weights, rig, frames, bone, kept):
    """A finger shape's one-sided mask: each corner on the side of the
    finger bone that carries it most (the hand's own skin by `bone`'s),
    fading over `FINGER_SIDE`. A finger curves at rest, so one plane
    through its knuckle would cut its far joints on a slant. Corners a
    neighbouring finger carries most are left out: MakeHuman shares some
    weight between fingers, and a finger's palm side would move with its
    neighbour's back."""
    top = np.array([rig.joint_names[j] for j in joints[np.arange(len(rest)), np.argmax(weights, axis=1)]])
    hand = bone[:bone.index(next(f for f in FINGERS if f in bone))] + "Hand"
    heads = np.tile(frames[bone][0], (len(rest), 1))
    ways = np.tile(frames[bone][1], (len(rest), 1))
    for name, (head, way) in frames.items():
        heads[top == name] = head
        ways[top == name] = way
    own = (top == hand) | np.isin(top, list(frames))
    return own * smooth(0.5 + kept * np.einsum("vi,vi->v", rest - heads, ways) / FINGER_SIDE)


def made_of(made, rules, bone, axis, start):
    """What the shapes already `made` give that are full where a shape of
    `bone` about `axis` starting at `start` starts (its chain)."""
    return [made[other] for other, (o_bone, o_axis, _, o_full) in rules.items()
            if other in made and o_bone == bone and np.allclose(o_axis, axis) and o_full == start]


def fingers(rig, side, rest, joints, weights, triangles, welded, first, normals, edges, shapes, rules):
    """The fingers' shapes on one hand (`FINGER_FULL`). A finger's
    corners are carried by two or three bones at once, some of them a
    neighbouring finger's, so one joint bent alone asks for a different
    correction than the closed hand does (at one corner of the little
    finger, 5 mm against 0.1 mm). So the closed hand, every finger joint
    at its full curl, is corrected as one: where dual quaternion skinning
    puts the backs of the fingers, carried to rest. That is shared out to
    the shapes by which finger carries each corner most (the hand's own
    skin: the nearest knuckle's) and which joint it is nearest along that
    finger, so they add up to it when the hand closes."""
    local = list(rig.local)
    axes, frames, mask = {}, {}, np.zeros(len(rest))
    for finger in FINGERS:
        for joint in JOINTS:
            bone = f"{side}{finger}{joint}"
            axes[bone], frames[finger] = rig.curl(side, finger, bone)
            i = rig.index[bone]
            turned = local[i].copy()
            turned[:3, :3] = turn_about(axes[bone], FINGER_FULL[joint]) @ turned[:3, :3]
            local[i] = turned
        mask = np.maximum(mask, finger_side(rest, joints, weights, rig, frames[finger],
                                            f"{side}{finger}Proximal", OUTSIDE))
    world = rig.world(local)
    mats = np.stack([world[j] @ rig.inverse_bind[k] for k, j in enumerate(rig.joints)])
    linear_points, blended = linear(rest, joints, weights, mats)
    dual_points = dual_quaternion(rest, joints, weights, mats)
    target = linear_points + (dual_points - linear_points) * mask[:, None]
    back = np.einsum("vij,vj->vi", np.linalg.inv(blended), np.c_[target, np.ones(len(target))])[:, :3]
    moves = back - rest
    moves[np.linalg.norm(moves, axis=1) < LEAST] = 0.0
    posed = linear(rest + moves, joints, weights, mats)[0]
    seen = averaged_once(corner_normals(posed, triangles, welded, len(first)), edges, welded, len(first))
    wanted = np.einsum("vij,vj->vi", np.linalg.inv(blended[:, :3, :3]), seen)
    wanted /= np.maximum(np.linalg.norm(wanted, axis=1, keepdims=True), 1e-12)
    turns = wanted - normals
    reached = np.any(moves != 0.0, axis=1)
    ring = np.zeros(len(rest), dtype=bool)
    ring[triangles[reached[triangles].any(axis=1)].ravel()] = True
    shared = np.zeros(len(first), dtype=bool)
    np.logical_or.at(shared, welded, ring | reached)
    turns[~shared[welded]] = 0.0
    # Which finger each corner is: the one whose bone carries it most, or
    # for the hand's own skin the nearest knuckle.
    top = np.array([rig.joint_names[j] for j in joints[np.arange(len(rest)), np.argmax(weights, axis=1)]])
    knuckles = np.stack([rig.head(f"{side}{finger}Proximal") for finger in FINGERS])
    nearest = np.argmin(np.linalg.norm(rest[:, None] - knuckles[None], axis=2), axis=1)
    owner = np.array([FINGERS[k] for k in nearest])
    for finger in FINGERS:
        owner[np.char.startswith(top.astype(str), side + finger)] = finger
    for finger in FINGERS:
        mine = (owner == finger).astype(float)
        # Up to halfway to the next joint a corner is the nearer joint's,
        # blended over `FINGER_BLEND` either side.
        heads = [rig.head(f"{side}{finger}{joint}") for joint in JOINTS]
        line = (heads[2] - heads[0]) / np.linalg.norm(heads[2] - heads[0])
        t = (rest - heads[0]) @ line
        cuts = [0.5 * ((heads[k] - heads[0]) @ line + (heads[k + 1] - heads[0]) @ line) for k in range(2)]
        past = [smooth(0.5 + (t - cut) / FINGER_BLEND) for cut in cuts]
        for joint, share in zip(JOINTS, [1.0 - past[0], past[0] - past[1], past[1]]):
            share = share * mine
            shape = f"{PREFIX}{finger}_{joint}_{side}"
            shapes[shape] = (moves * share[:, None], turns * share[:, None])
            rules[shape] = (f"{side}{finger}{joint}", axes[f"{side}{finger}{joint}"], 0.0, FINGER_FULL[joint])


def make(model):
    """Every corrective shape of the body: {name: (moves, normal turns)}
    and its rule {name: (bone, axis, start, full)}."""
    rig = Rig(model)
    mesh = next(m for m in model.json["meshes"] if m.get("name") == BODY)
    primitive = mesh["primitives"][0]
    attributes = primitive["attributes"]
    rest = read(model, attributes["POSITION"]).astype(np.float64)
    joints = read(model, attributes["JOINTS_0"]).astype(np.int64)
    weights = read(model, attributes["WEIGHTS_0"]).astype(np.float64)
    weights /= np.maximum(weights.sum(axis=1, keepdims=True), 1e-12)
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    _, first, welded = np.unique(np.round(rest / 1e-6).astype(np.int64), axis=0,
                                 return_index=True, return_inverse=True)
    welded = welded.ravel()
    normals = corner_normals(rest, triangles, welded, len(first))
    edges = mesh_edges(triangles, welded)
    shapes, rules = {}, {}
    for side in SIDES:
        made, turned = {}, {}
        for name, bone, toward, way, start, full, near, far, kept in SHAPES:
            bone, toward = side + bone, side + toward
            axis = rig.axis(bone, toward, way)
            mats = rig.skinning(bone, axis, full)
            linear_points, blended = linear(rest, joints, weights, mats)
            dual_points = dual_quaternion(rest, joints, weights, mats)
            reach = np.linalg.norm(rest - rig.head(bone), axis=1)
            mask = smooth((far - reach) / (far - near))
            if kept is not None:
                # One side of the bend only (`SHAPES`).
                mask *= smooth(0.5 + kept * ((rest - rig.head(bone)) @ way) / SIDE)
            target = linear_points + (dual_points - linear_points) * mask[:, None]
            back = np.einsum("vij,vj->vi", np.linalg.inv(blended), np.c_[target, np.ones(len(target))])[:, :3]
            moves = back - rest
            # A shape that starts where another of the same bone and way is
            # full takes only what that one doesn't already give.
            for before in made_of(made, rules, bone, axis, start):
                moves = moves - before
            moves[np.linalg.norm(moves, axis=1) < LEAST] = 0.0
            # The normals the shaped skin has in the pose it is full at,
            # carried back to rest through each corner's blended turn (the
            # engine turns a shaped normal by it, as it does the corner):
            # the rest mesh's own normals with the moves would be wrong
            # there, since neighbouring corners are turned differently.
            # Every corner the moves reach gets them, and the ring round
            # them (its faces moved too); a shape that starts where
            # another is full takes only what that one doesn't give.
            posed = linear(rest + moves + sum(made_of(made, rules, bone, axis, start)), joints, weights, mats)[0]
            seen = averaged_once(corner_normals(posed, triangles, welded, len(first)), edges, welded, len(first))
            wanted = np.einsum("vij,vj->vi", np.linalg.inv(blended[:, :3, :3]), seen)
            wanted /= np.maximum(np.linalg.norm(wanted, axis=1, keepdims=True), 1e-12)
            earlier = sum(made_of(turned, rules, bone, axis, start))
            turns = wanted - normals - earlier
            reached = np.any(moves != 0.0, axis=1)
            for before in made_of(made, rules, bone, axis, start):
                reached |= np.any(before != 0.0, axis=1)
            ring = np.zeros(len(rest), dtype=bool)
            ring[triangles[reached[triangles].any(axis=1)].ravel()] = True
            shared = np.zeros(len(first), dtype=bool)
            np.logical_or.at(shared, welded, ring | reached)
            turns[~shared[welded]] = 0.0
            shape = f"{PREFIX}{name}_{side}"
            shapes[shape] = (moves, turns)
            made[shape] = moves
            turned[shape] = turns
            rules[shape] = (bone, axis, start, full)
        fingers(rig, side, rest, joints, weights, triangles, welded, first, normals, edges, shapes, rules)
    return shapes, rules


def write_body(model, shapes):
    """Replaces the body's corrective shapes with `shapes`."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == BODY)
    primitive = mesh["primitives"][0]
    names = mesh["extras"]["targetNames"]
    kept = [k for k, name in enumerate(names) if not name.startswith(PREFIX)]
    targets = [primitive["targets"][k] for k in kept]
    names = [names[k] for k in kept]
    writer = Writer(model)
    for name, (moves, turns) in shapes.items():
        targets.append({"POSITION": writer.delta(moves, bounds=True), "NORMAL": writer.delta(turns)})
        names.append(name)
    writer.done()
    primitive["targets"] = targets
    mesh["extras"]["targetNames"] = names
    mesh["weights"] = [0.0] * len(names)


def rules_record(rules):
    return {name: {"bone": bone, "axis": [round(float(v), 5) + 0.0 for v in axis], "start": start, "full": full}
            for name, (bone, axis, start, full) in rules.items()}


def garments(folder):
    for manifest in sorted(glob.glob(os.path.join(folder, "wardrobe", "*", "*.item.json"))
                           + glob.glob(os.path.join(folder, "items", "*", "*.item.json"))):
        with open(manifest, encoding="utf-8") as f:
            item = json.load(f)
        yield manifest, item, os.path.join(os.path.dirname(manifest), item["model"]["file"])


def carry(folder):
    """Gives every garment the body's corrective shapes, by the skin under it."""
    skin = wardrobe_shapes.Skin(os.path.join(folder, PARTS), prefixes=(PREFIX,))
    for manifest, item, model in garments(folder):
        with open(model, "rb") as f:
            was = f.read()
        before = Glb(model)
        follows = wardrobe_shapes.carry(skin, model)
        after = Glb(model)
        if after.json == before.json and after.bin == before.bin:
            # Nothing of it moves: the file stays as it was, byte for byte.
            with open(model, "wb") as f:
                f.write(was)
        fit = item.get("fit") or {}
        if fit.get("method") == "shapes":
            # Only the corrective shapes' names change in what it follows.
            listed = fit.get("follows", [])
            now = [n for n in listed if not n.startswith(PREFIX)]
            now += sorted(n for n in follows if n.startswith(PREFIX))
            if listed == sorted(listed):
                now.sort()
            if now != listed:
                fit["follows"] = now
                with open(manifest, "w", encoding="utf-8", newline="\n") as f:
                    json.dump(item, f, indent=2)
                    f.write("\n")
        print(f"  {item['id']}: {sum(n.startswith(PREFIX) for n in follows)} corrective shapes")


def body_names(path):
    model = Glb(path)
    mesh = next(m for m in model.json["meshes"] if m.get("name") == BODY)
    return [n for n in mesh["extras"]["targetNames"] if n.startswith(PREFIX)]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE, help="the built human folder (its parts file and garments)")
    parser.add_argument("--check", action="store_true", help="fail if the files don't have the shapes")
    args = parser.parse_args()
    parts = os.path.join(args.folder, PARTS)
    data_path = os.path.join(args.folder, DATA)
    model = Glb(parts)
    shapes, rules = make(model)
    with open(data_path, encoding="utf-8") as f:
        data = json.load(f)
    record = rules_record(rules)
    if args.check:
        problems = []
        if body_names(parts) != list(shapes):
            problems.append(f"{PARTS} has {body_names(parts)}, not {list(shapes)}")
        if data.get("correctives") != record:
            problems.append(f"{DATA}'s correctives aren't the rules made now")
        for problem in problems:
            print(problem)
        raise SystemExit(1 if problems else 0)
    write_body(model, shapes)
    model.write(parts)
    data["correctives"] = record
    with open(data_path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(data, f, indent=1)
    for name, (moves, _) in shapes.items():
        length = np.linalg.norm(moves, axis=1)
        print(f"{name}: {int((length > 0).sum())} corners, up to {length.max() * 1000:.1f} mm "
              f"(axis {record[name]['axis']}, {record[name]['start']} to {record[name]['full']} degrees)")
    carry(args.folder)


if __name__ == "__main__":
    main()
