"""Underwear for the human base, cut from the body's own surface: boxer
briefs (the CC0 and CC BY MakeHuman packs hold no men's underwear) and a
bandeau top to go with them on the feminine frame.

The garment is the body's skin between smooth hem lines: a number on each
body corner (`field`: above zero inside the garment) and the skin cut
along its zero line through the faces, so a hem is a curve and not the
quads' stair steps. Each garment corner is a fixed mix of two body
corners, so it takes their weights and every shape the body has: the
item follows the body by shapes (`fit: shapes`) with nothing fitted at
run time. The cloth stands `GAP` off the skin and is relaxed so it spans
the hollows (between the buttocks, at the groin) instead of following
them, each corner moving only out from the skin it lies over (along one
line, never sideways), and each hem has a short rim turned in under the
skin so the cloth has an edge.

NumPy, and Blender's `mathutils` for the nearest point on the skin.
Units are metres, Blender axes (Z up, the character faces -Y, left is +X).
"""

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

#: How far the cloth stands off the skin, and how far its rim turns in.
GAP = 0.003
RIM = 0.005
#: How much farther off the skin the cloth stands at a hem, and how far in
#: from the hem that eases away.
HEM_LIFT = 0.002
HEM_BAND = 0.03
#: The waistband's height above the hip joints, and how far down the
#: thigh (as a share of hip to knee) the legs reach.
WAIST_ABOVE_HIPS = 0.085
LEG_SHARE = 0.36
#: Skin whose every corner is this far inside the hems (metres along the
#: field) is left out of the body when the garment is worn (its cover
#: map): all of it but the faces a hem crosses. The cloth is 3 mm off the
#: skin's corners, but a cloth face split along the other diagonal than
#: the skin's own dips to a tenth of a millimetre from it, so skin left
#: drawn under the cloth shows through in specks; the rim covers the edge.
SETBACK = 0.0005
#: The shape that presses the cloth onto the skin while something is worn
#: over it (the engine turns it on by this name: `avatar::fit`'s
#: `SHRINK_UNDER_SHAPE`), and how far off the skin it is left.
SHRINK_UNDER = "Shrink_Under"
PRESSED = 0.001
RELAX_ROUNDS = 30
#: How often a garment that covers bumps (`cut_garment`'s `cover`) is
#: smoothed after relaxing.
COVER_ROUNDS = 40
#: How far inside its hems (metres along the garment's number) a corner is
#: smoothed fully; nearer them it is left as it was relaxed.
COVER_INSIDE = 0.015
#: The farthest the cloth is let stand off its own skin where it spans a
#: hollow (between the buttocks, at the groin, under the bust).
SPAN = 0.03
#: The bones whose skin the garment may take (never a hand hanging by the hip).
BONES = ("Hips", "Spine", "LeftUpperLeg", "RightUpperLeg", "LeftUpperLegTwist", "RightUpperLegTwist")


def field(points, joints, allowed):
    """Above zero inside the garment, in metres from its nearest hem
    (`allowed`: [`on_bones`], the hem its bones make)."""
    hip_l, knee_l = (np.array(joints[n][0]) for n in ("LeftUpperLeg", "LeftLowerLeg"))
    hip_r, knee_r = (np.array(joints[n][0]) for n in ("RightUpperLeg", "RightLowerLeg"))
    waist = (hip_l[2] + hip_r[2]) / 2 + WAIST_ABOVE_HIPS - points[:, 2]

    def leg(hip, knee):
        axis = knee - hip
        length = np.linalg.norm(axis)
        along = (points - hip) @ (axis / length)
        return LEG_SHARE * length - along

    legs = np.where(points[:, 0] >= 0, leg(hip_l, knee_l), leg(hip_r, knee_r))
    return np.minimum(np.minimum(waist, legs), allowed)


def cut(faces, f):
    """The faces where `f` is above zero, cut along its zero line. Returns
    (garment faces, mixes): a garment corner is `(i, j, t)`, the point a
    share `t` of the way from body corner `i` to `j`."""
    index, mixes, out = {}, [], []

    def corner(i, j=None, t=0.0):
        key = (i, i) if j is None else (min(i, j), max(i, j))
        if key not in index:
            index[key] = len(mixes)
            if j is None:
                mixes.append((i, i, 0.0))
            else:
                a, b = key
                mixes.append((a, b, t if a == i else 1.0 - t))
        return index[key]

    for face in faces:
        values = [f[c] for c in face]
        if max(values) <= 0:
            continue
        if min(values) > 0:
            out.append([corner(c) for c in face])
            continue
        clipped = []
        for k, a in enumerate(face):
            b = face[(k + 1) % len(face)]
            fa, fb = f[a], f[b]
            if fa > 0:
                clipped.append(corner(a))
            if (fa > 0) != (fb > 0):
                clipped.append(corner(a, b, fa / (fa - fb)))
        if len(clipped) >= 3:
            out.append(clipped)
    return out, mixes


def normals_of(points, faces):
    out = np.zeros_like(points)
    for face in faces:
        p = points[face]
        n = np.zeros(3)
        for k in range(len(face)):
            n += np.cross(p[k], p[(k + 1) % len(face)])
        out[face] += n
    length = np.linalg.norm(out, axis=1, keepdims=True)
    return out / np.maximum(length, 1e-12)


def boundary_of(faces, count):
    """(is on an open edge, {corner: its two neighbours along the edge})."""
    uses = {}
    for face in faces:
        for k, a in enumerate(face):
            b = face[(k + 1) % len(face)]
            uses[(min(a, b), max(a, b))] = uses.get((min(a, b), max(a, b)), 0) + 1
    along = {}
    for (a, b), n in uses.items():
        if n == 1:
            along.setdefault(a, []).append(b)
            along.setdefault(b, []).append(a)
    on = np.zeros(count, dtype=bool)
    on[list(along)] = True
    return on, along, [edge for edge, n in uses.items() if n == 1]


#: How far (metres) inside a garment a corner wholly on its bones counts
#: as being, by its weights alone: what makes "mostly on these bones" a
#: number that crosses zero inside a face, like a hem's.
BONE_REACH = 0.1


def on_bones(weights, bones, count):
    """How much each body corner is on `bones`, as a number like a hem's:
    above zero where it is mostly on them (`BONE_REACH` where wholly),
    below where it is mostly on others. A garment's edge by its bones (the
    bandeau's under the arm) is then a line cut through the faces, not the
    faces' own stair steps."""
    total = np.zeros(count)
    for bone in bones:
        if bone in weights:
            idx, w = weights[bone]
            total[idx] += w
    return (total - 0.5) * 2 * BONE_REACH


def boxer_briefs(points, faces, weights, joints):
    """Boxer briefs on a body whose corners are `points` ([`cut_garment`])."""
    return cut_garment(points, faces, weights, field(points, joints, on_bones(weights, BONES, len(points))))


#: The bandeau: how far above and below the bust's most forward point it
#: reaches, and the bones whose skin it may take.
BAND_ABOVE = 0.06
BAND_BELOW = 0.085
BAND_BONES = ("Chest", "UpperChest", "Spine", "LeftShoulder", "RightShoulder")


def bandeau(points, faces, weights, joints):
    """A bandeau top round the chest of a body whose corners are `points`
    (laid out on the feminine frame, which it is for)."""
    allowed = on_bones(weights, BAND_BONES, len(points))
    chest = np.array(joints["Chest"][0])
    neck = np.array(joints["Neck"][0])
    front = (allowed > 0) & (points[:, 2] > chest[2]) & (points[:, 2] < neck[2] - 0.08) & (np.abs(points[:, 0]) < 0.12)
    apex = points[front][points[front][:, 1].argmin(), 2]
    f = np.minimum(apex + BAND_ABOVE - points[:, 2], points[:, 2] - (apex - BAND_BELOW))
    return cut_garment(points, faces, weights, np.minimum(f, allowed))


def mixed(mix, values):
    """Per-body-corner `values` carried to the corners a mix (`(index,
    weight)` arrays, a row per corner) makes."""
    index, weight = mix
    return np.einsum("nk,nk...->n...", weight, values[index])


#: How near a garment's hem (metres along its number) a skin face must be
#: to be divided when the garment asks for finer skin (halved each time).
DIVIDE_MARGIN = 0.025


def subdivide(points, faces, f, levels):
    """The skin's faces near the garment's hems split into four, `levels`
    times, so a strap narrower than the skin's own faces is still cut
    along its lines; a face beside a split one is split to meet it (no
    cracks), and the rest are left whole. `f` is the garment's number as
    a function of (corners, mixer). Returns (corners, faces, mix): the
    body's corners first, then the new ones, each a mix of body corners
    (`mixed`), and every face the garment can be cut from."""
    count = len(points)
    index = np.arange(count)[:, None]
    weight = np.ones((count, 1))
    corners = points
    values = f(points, lambda v: v)
    margin = DIVIDE_MARGIN
    for _ in range(levels):
        values_of = np.asarray(values)
        near = lambda face: max(values_of[c] for c in face) > -margin and min(values_of[c] for c in face) < margin
        split = [near(face) for face in faces]
        edges = set()
        for face, red in zip(faces, split):
            if red:
                edges.update((min(a, b), max(a, b)) for a, b in zip(face, face[1:] + face[:1]))
        # A face with all three edges split is split into four too.
        for k, face in enumerate(faces):
            if not split[k] and all((min(a, b), max(a, b)) in edges for a, b in zip(face, face[1:] + face[:1])):
                split[k] = True
        middle, rows = {}, []
        for key in sorted(edges):
            middle[key] = len(index) + len(rows)
            rows.append(key)

        def mid(a, b):
            return middle.get((min(a, b), max(a, b)))

        new_faces = []
        for face, red in zip(faces, split):
            a, b, c = face
            ab, bc, ca = mid(a, b), mid(b, c), mid(c, a)
            if red:
                new_faces += [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
                continue
            cuts = [m is not None for m in (ab, bc, ca)]
            if not any(cuts):
                new_faces.append(face)
                continue
            # Turned so its unsplit edges come last: (a, b) is split.
            while not cuts[0] or (sum(cuts) == 2 and not cuts[1]):
                a, b, c = b, c, a
                ab, bc, ca = bc, ca, ab
                cuts = cuts[1:] + cuts[:1]
            if sum(cuts) == 1:
                new_faces += [[a, ab, c], [ab, b, c]]
            else:
                new_faces += [[ab, b, bc], [a, ab, bc], [a, bc, c]]
        k = index.shape[1]
        a = np.array([r[0] for r in rows], dtype=np.int64)
        b = np.array([r[1] for r in rows], dtype=np.int64)
        index = np.vstack([np.hstack([index, np.zeros_like(index)]), np.hstack([index[a], index[b]])])
        weight = np.vstack([np.hstack([weight, np.zeros((len(weight), k))]),
                            np.hstack([weight[a], weight[b]]) * 0.5])
        faces = new_faces
        corners = mixed((index, weight), points)
        values = f(corners, lambda v, mix=(index, weight): mixed(mix, v))
        margin /= 2
    return corners, faces, (index, weight)


def clear_of_skin(tree, skin, out_of_skin, height, gap):
    """Lets each cloth corner out along its line (`height`, in place) until
    it is no nearer any skin than its gap and on the skin's outside."""
    for v in range(len(skin)):
        for _ in range(8):
            at = skin[v] + out_of_skin[v] * height[v]
            near, normal, _, distance = tree.find_nearest(Vector(at))
            if near is None:
                break
            outside = (at - np.array(near)) @ np.array(normal) >= 0
            if distance >= gap[v] - 1e-5 and outside:
                break
            height[v] += 0.0005


def cut_garment(points, faces, weights, f, levels=0, span=None, cover=0.0, lift=HEM_LIFT):
    """The garment where the number `f` is above zero, on a body whose
    corners are `points` (the engine's pose), with faces `faces` and
    weights `weights` ({bone: (corners, weights)}). `f` is a number per
    body corner, or a function of (corners, mixer) that gives it for the
    finer skin `levels` divisions make (`subdivide`; the mixer carries a
    per-body-corner number to those corners). Returns a dict: `faces`,
    `points`, `mix` (each corner's body corners and their shares:
    `mixed`) and `offset` (each corner's own stand-off from the mixed
    skin), `uvs` per face, `groups` and `hidden` (the body corners it
    covers inside its hems). `span` is how far the cloth may stand off
    its skin over a hollow, a function of the garment corners' skin
    (`SPAN` everywhere by default); `cover` (metres), when not zero,
    smooths it as a moulded cup is, well inside its hems, and lets it out
    by a smooth swell that wide over any bump the smoothing would sink it
    into (a nipple under a cup); `lift` is how much farther off it stands
    at a hem."""
    count = len(points)
    if callable(f):
        coarse = f(points, lambda values: values)
        if levels:
            fine, fine_faces, fine_mix = subdivide(points, faces, f, levels)
            fine_f = f(fine, lambda values: mixed(fine_mix, values))
        else:
            fine, fine_faces, fine_mix = points, faces, (np.arange(count)[:, None], np.ones((count, 1)))
            fine_f = coarse
        f = coarse
    else:
        fine, fine_faces, fine_f = points, faces, f
        fine_mix = (np.arange(count)[:, None], np.ones((count, 1)))
    garment_faces, mixes = cut(fine_faces, fine_f)
    i = np.array([m[0] for m in mixes])
    j = np.array([m[1] for m in mixes])
    t = np.array([m[2] for m in mixes])[:, None]
    # Each garment corner as a mix of body corners.
    gi = np.hstack([fine_mix[0][i], fine_mix[0][j]])
    gw = np.hstack([fine_mix[1][i] * (1 - t), fine_mix[1][j] * t])
    skin = mixed((gi, gw), points)
    inside_f = fine_f[i] * (1 - t[:, 0]) + fine_f[j] * t[:, 0]

    tree = BVHTree.FromPolygons([Vector(p) for p in points], [tuple(face) for face in faces])
    # A little more room at the hems, where the skin under the cloth is
    # still drawn (the faces a hem crosses).
    ease = np.clip(inside_f / HEM_BAND, 0.0, 1.0)
    gap = GAP + lift * (1 - ease * ease * (3 - 2 * ease))
    # Out of the skin at each corner: the body's own normal there, which
    # is the same on both sides of a hem (the garment's own faces stop at
    # it, and their normal at a hem leans along the skin).
    body_normals = normals_of(points, faces)
    out_of_skin = mixed((gi, gw), body_normals)
    out_of_skin /= np.maximum(np.linalg.norm(out_of_skin, axis=1, keepdims=True), 1e-12)
    on_edge, along, open_edges = boundary_of(garment_faces, len(skin))
    neighbours = [set() for _ in skin]
    for face in garment_faces:
        for k, a in enumerate(face):
            b = face[(k + 1) % len(face)]
            neighbours[a].add(b)
            neighbours[b].add(a)
    rings = [np.array(along[v] if on_edge[v] else sorted(neighbours[v]), dtype=np.int64) for v in range(len(skin))]
    # Each corner stays on the line out of its own skin and only its
    # height on it changes: a corner that left that line (even to keep
    # its distance from the nearest skin, which near a ridge is another
    # face's) walked sideways a little each round, up to 2 cm, and its
    # faces then lay across skin they weren't cut from, with the skin
    # through them at the leg hems and the hems themselves ragged.
    reach = np.full(len(skin), SPAN) if span is None else np.broadcast_to(span(skin), (len(skin),)).astype(float)
    height = gap.copy()
    for _ in range(RELAX_ROUNDS):
        cloth = skin + out_of_skin * height[:, None]
        pull = np.array([
            0.5 * (cloth[ring].mean(axis=0) - cloth[v]) @ out_of_skin[v] if len(ring) else 0.0
            for v, ring in enumerate(rings)])
        # Out over a hollow as far as its neighbours span it, in over a
        # ridge no nearer its own skin than the gap.
        height = np.clip(height + pull, gap, gap + reach)
        # And no nearer any other skin than the gap (a crease's far wall).
        clear_of_skin(tree, skin, out_of_skin, height, gap)
    if cover:
        # Smooth as a moulded cup: the cloth smoothed (`COVER_ROUNDS`
        # rounds toward its neighbours' middle), and wherever that took it
        # nearer the skin than its gap (over a bump the smoothing flattens),
        # let out again by a smooth swell `cover` wide, so a nipple makes a
        # gentle rise in the cup and not a point.
        ring_of = np.concatenate([np.full(len(ring), v) for v, ring in enumerate(rings)]).astype(np.int64)
        ring_to = np.concatenate(rings).astype(np.int64)
        size = np.maximum(np.bincount(ring_of, minlength=len(skin)), 1)[:, None]
        smooth = skin + out_of_skin * height[:, None]
        for _ in range(COVER_ROUNDS):
            middle = np.zeros_like(smooth)
            np.add.at(middle, ring_of, smooth[ring_to])
            smooth = smooth + 0.5 * (middle / size - smooth)
        smooth_height = ((smooth - skin) * out_of_skin).sum(axis=1)
        need = np.maximum(gap - smooth_height, 0.0)
        swell = np.zeros(len(skin))
        short = np.nonzero(need > 1e-5)[0]
        if len(short):
            from mathutils.kdtree import KDTree
            tree_short = KDTree(len(short))
            for k, v in enumerate(short):
                tree_short.insert(Vector(skin[v]), k)
            tree_short.balance()
            for v in range(len(skin)):
                for _, k, d in tree_short.find_range(Vector(skin[v]), cover):
                    w = (1.0 - (d / cover) ** 2) ** 2
                    swell[v] = max(swell[v], need[short[k]] * w)
        # Never nearer the skin than it was relaxed, and only well inside
        # the hems (`COVER_INSIDE`): near them (the cleft below the cups'
        # inner corners) the skin came through the smoothed cloth.
        inside = np.clip(inside_f / COVER_INSIDE, 0.0, 1.0)
        inside = inside * inside * (3 - 2 * inside)
        smoothed = np.clip(np.maximum(height, smooth_height + swell), gap, gap + reach)
        height = height + inside * (smoothed - height)
    cloth = skin + out_of_skin * height[:, None]

    # The rim: each hem's corners again, turned in under the skin's own
    # surface along the same line.
    rim_of = {}
    extra_points, extra_mix = [], []
    for v in np.nonzero(on_edge)[0]:
        rim_of[int(v)] = len(cloth) + len(extra_points)
        extra_points.append(skin[v] - out_of_skin[v] * RIM)
        extra_mix.append(v)
    all_points = np.vstack([cloth, np.array(extra_points)]) if extra_points else cloth
    all_faces = [list(face) for face in garment_faces]
    orientation = {}
    for face in garment_faces:
        for k, a in enumerate(face):
            orientation[(a, face[(k + 1) % len(face)])] = True
    for a, b in open_edges:
        if (a, b) not in orientation:
            a, b = b, a
        # Wound against the cloth's own edge, so the rim faces outward.
        all_faces.append([b, a, rim_of[a], rim_of[b]])
    source = np.concatenate([np.arange(len(cloth)), np.array(extra_mix, dtype=np.int64)])
    mix = (gi[source], gw[source])
    offset = all_points - mixed(mix, points)
    # Pressed: each cloth corner down its own line to `PRESSED` off its
    # skin; the rim, already under the skin, stays.
    shrink = np.zeros_like(all_points)
    shrink[:len(cloth)] = -out_of_skin * np.maximum(height - PRESSED, 0.0)[:, None]

    dense = np.zeros((count, 0))
    bones = sorted(weights)
    dense = np.zeros((count, len(bones)))
    for k, bone in enumerate(bones):
        idx, w = weights[bone]
        dense[idx, k] = w
    by_bone = mixed(mix, dense)
    if by_bone.shape[1] > 4:
        keep = np.partition(by_bone, -4, axis=1)[:, -4][:, None]
        by_bone = np.where(by_bone >= keep, by_bone, 0.0)
    by_bone /= np.maximum(by_bone.sum(axis=1, keepdims=True), 1e-9)
    groups = {}
    for k, bone in enumerate(bones):
        idx = np.nonzero(by_bone[:, k] > 0)[0]
        if len(idx):
            groups[bone] = (idx, by_bone[idx, k])
    # Flat texture coordinates round the body: the cloth is one colour.
    angle = np.arctan2(all_points[:, 0], -all_points[:, 1]) / (2 * np.pi) + 0.5
    height = (all_points[:, 2] - all_points[:, 2].min()) / max(np.ptp(all_points[:, 2]), 1e-6)
    uvs = [[(float(angle[c]), float(height[c])) for c in face] for face in all_faces]
    return {"faces": all_faces, "points": all_points, "mix": mix, "offset": offset, "uvs": uvs,
            "groups": groups, "hidden": f > SETBACK, "shrink": shrink}


def shape_moves(garment, body_moves):
    """A body shape's moves, carried to the garment's corners."""
    return mixed(garment["mix"], body_moves)


# -- the feminine frame's underwear (Paul, 2026-11-30: the bandeau and the
# boxer briefs on her looked strange; "remodeled to look more natural") ---

#: Briefs: the leg opening is a plane per side, low at the gusset and high
#: at the hip (a brief's diagonal leg line), lower behind than in front so
#: the seat is covered. Where it meets the gusset and the hip, as shares of
#: the hip joint's distance from the middle; how far above the hip joint it
#: is at the side; how much lower it is behind (metres down per metre back).
#: (2026-11-30: a wider side than at first, which read as a string at the
#: hip; a narrower gusset left the skin beside the crotch out from under
#: it on the athletic body, by 3.6 cm.)
BRIEF_GUSSET_X = 0.35
BRIEF_SIDE_X = 1.75
BRIEF_SIDE_ABOVE = 0.0
BRIEF_BACK_SLOPE = 0.5
#: The gusset's floor below the crotch (the lowest skin in the body's
#: middle), and the waistband above the hip joints (a little higher behind:
#: metres up per metre back). Any nearer the crotch and on a body whose
#: shapes take the skin there lower (the slim and athletic ones) it came
#: out below the cloth by 2 to 4 cm.
GUSSET_BELOW = 0.012
#: How round the corner where the gusset meets a leg line is (metres).
GUSSET_ROUND = 0.012
BRIEF_WAIST_ABOVE = 0.072
BRIEF_WAIST_TILT = 0.0
#: How far the briefs may stand off the skin over a hollow in front, between
#: the groins (Paul, 2026-11-30: with `SPAN` the cloth bridged them like a
#: pouch), and how far out from the middle that is (metres); elsewhere as
#: far as any garment (closer, the skin came through at the groin's crease
#: in the walk).
BRIEF_SPAN = 0.004
BRIEF_SPAN_WIDTH = 0.04


def crotch_height(points, hip, knee):
    """The lowest skin in the body's middle between hip and knee height."""
    middle = (np.abs(points[:, 0]) < 0.01) & (points[:, 2] < hip[2]) & (points[:, 2] > knee[2])
    return float(points[middle, 2].min())


def briefs(points, faces, weights, joints):
    """Women's briefs on a body whose corners are `points` (laid out on
    the feminine frame, which they are for)."""
    allowed = on_bones(weights, BONES, len(points))
    hip_l, hip_r = (np.array(joints[n][0]) for n in ("LeftUpperLeg", "RightUpperLeg"))
    crotch = crotch_height(points, hip_l, np.array(joints["LeftLowerLeg"][0]))

    def f(p, mix):
        hip = np.where((p[:, 0] >= 0)[:, None], hip_l, hip_r)
        x, hx = np.abs(p[:, 0]), np.abs(hip[:, 0])
        x0, z0 = BRIEF_GUSSET_X * hx, crotch
        x1, z1 = BRIEF_SIDE_X * hx, hip[:, 2] + BRIEF_SIDE_ABOVE
        rise = (z1 - z0) / (x1 - x0)
        back = p[:, 1] - hip[:, 1]
        leg = (p[:, 2] - (z0 + rise * (x - x0) - BRIEF_BACK_SLOPE * back)) / np.sqrt(
            1 + rise * rise + BRIEF_BACK_SLOPE ** 2)
        # The gusset: a strip down the middle, front to back, that the leg
        # line never cuts into (in front the leg line rises from the
        # gusset, and without it the skin below the strip's edge showed),
        # joined to the leg lines by a smooth corner.
        gusset = x0 - x
        leg = (leg + gusset + np.sqrt((leg - gusset) ** 2 + GUSSET_ROUND ** 2)) / 2
        floor = p[:, 2] - (crotch - GUSSET_BELOW)
        waist = hip[:, 2] + BRIEF_WAIST_ABOVE + BRIEF_WAIST_TILT * back - p[:, 2]
        return np.minimum.reduce([leg, floor, waist, mix(allowed)])

    hip_y = (hip_l[1] + hip_r[1]) / 2

    def span(q):
        front = np.clip((hip_y - q[:, 1]) / 0.03, 0.0, 1.0)
        middle = np.clip((BRIEF_SPAN_WIDTH - np.abs(q[:, 0])) / 0.015, 0.0, 1.0)
        return SPAN - (SPAN - BRIEF_SPAN) * front * middle

    # (Cut from skin divided once near the hems, for smoother leg lines,
    # the skin came through at the groin in the walk: whole faces.)
    return cut_garment(points, faces, weights, f, span=span)


#: The bralette: a band under the bust (its height, and how far below the
#: bust's most forward point its lower edge is), a triangle cup over each
#: breast (how far out past the bust point its outer corner reaches, how
#: far above it its top is, and how near the middle its inner corner is),
#: and a strap from each cup's top over the shoulder to the band behind.
BRA_BAND = 0.024
BRA_BELOW = 0.085
CUP_OUT = 0.072
CUP_UP = 0.072
CUP_INNER = 0.012
#: How far back of the bust point a cup reaches (beyond, it is the band's).
CUP_DEPTH = 0.09
STRAP = 0.013
#: Where a strap crosses the shoulder, as a share of the way from the
#: neck's middle out to the upper arm's joint.
STRAP_ACROSS = 0.62
#: The cups stand over any bump this narrow (metres) at its height, so
#: the nipples don't show through them (Paul, 2026-11-30).
CUP_COVER = 0.03
BRA_BONES = BAND_BONES + ("Neck",)


def _skin_from(tree, origin, direction):
    """The first skin a ray from outside the body meets."""
    hit = tree.ray_cast(Vector(origin), Vector(direction))[0]
    return None if hit is None else np.array(hit)


def _polyline_distance(points, line):
    best = np.full(len(points), np.inf)
    for a, b in zip(line[:-1], line[1:]):
        ab = b - a
        t = np.clip((points - a) @ ab / max(ab @ ab, 1e-12), 0.0, 1.0)
        best = np.minimum(best, np.linalg.norm(points - (a + t[:, None] * ab), axis=1))
    return best


def strap_line(tree, start_x, start_z, across_x, back_x, end_z, centre_y, steps=40):
    """A strap's line on the left side's skin: up the front from
    (`start_x`, `start_z`), over the shoulder at `across_x`, and down the
    back to `end_z` at `back_x`. Each point is where a ray from outside,
    aimed at the shoulder's middle, meets the skin."""
    line = []
    # Over the shoulder: a half turn from the front (-Y) through up to the back.
    for a in np.linspace(0.0, np.pi, steps):
        x = np.interp(a, [0.0, np.pi / 2, np.pi], [start_x, across_x, back_x])
        aim = np.array([0.0, -np.cos(a), np.sin(a)])
        hit = _skin_from(tree, np.array([x, centre_y, start_z]) + aim * 0.5, -aim)
        if hit is not None:
            line.append(hit)
    # Down the back to the band.
    for z in np.linspace(start_z, end_z, steps // 2)[1:]:
        hit = _skin_from(tree, np.array([back_x, 0.5, z]), np.array([0.0, -1.0, 0.0]))
        if hit is not None:
            line.append(hit)
    return np.array(line)


def bralette(points, faces, weights, joints):
    """A soft triangle bralette on a body whose corners are `points` (laid
    out on the feminine frame, which it is for). Its straps are narrower
    than the skin's faces, so it is cut from skin divided twice."""
    allowed = on_bones(weights, BRA_BONES, len(points))
    chest = np.array(joints["Chest"][0])
    neck = np.array(joints["Neck"][0])
    arm = np.array(joints["LeftUpperArm"][0])
    front = (allowed > 0) & (points[:, 2] > chest[2]) & (points[:, 2] < neck[2] - 0.08) & (np.abs(points[:, 0]) < 0.15)
    left = front & (points[:, 0] > 0)
    apex = points[left][points[left][:, 1].argmin()]
    bottom = apex[2] - BRA_BELOW
    top = bottom + BRA_BAND
    tree = BVHTree.FromPolygons([Vector(p) for p in points], [tuple(face) for face in faces])
    peak = apex[0] - 0.004
    strap = strap_line(tree, peak, apex[2] + CUP_UP, neck[0] + STRAP_ACROSS * (arm[0] - neck[0]),
                       peak - 0.006, top - 0.004, neck[1])
    # The triangle's corners (|x|, z): inner and outer at the band's top, and its top.
    corners = np.array([[CUP_INNER, top], [apex[0] + CUP_OUT, top], [peak, apex[2] + CUP_UP]])

    def triangle(q):
        out = np.full(len(q), np.inf)
        for k in range(3):
            a, b, c = corners[k], corners[(k + 1) % 3], corners[(k + 2) % 3]
            edge = b - a
            normal = np.array([-edge[1], edge[0]]) / np.linalg.norm(edge)
            if (c - a) @ normal < 0:
                normal = -normal
            out = np.minimum(out, (q - a) @ normal)
        return out

    def f(p, mix):
        band = BRA_BAND / 2 - np.abs(p[:, 2] - (bottom + top) / 2)
        q = np.stack([np.abs(p[:, 0]), p[:, 2]], axis=1)
        cup = np.minimum(triangle(q), apex[1] + CUP_DEPTH - p[:, 1])
        mirrored = np.stack([np.abs(p[:, 0]), p[:, 1], p[:, 2]], axis=1)
        straps = STRAP / 2 - _polyline_distance(mirrored, strap)
        return np.minimum(np.maximum.reduce([band, cup, straps]), mix(allowed))

    return cut_garment(points, faces, weights, f, levels=2, cover=CUP_COVER)
