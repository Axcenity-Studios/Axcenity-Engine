"""Grows each hairstyle's strands: a groom file (`*.groom`) beside its model.

MakeHuman's hairstyles are shells (one surface with strands painted on
it), and six of them have layers of cards over the shell
(`hair_cards.py`). Close up both read as a painted helmet (Paul,
2026-12-23: "strand based hair generation where individual hair strands
can be identified"). This grows real strands over the same shell, so the
fit, the parting and the way the hair falls stay MakeHuman's:

- **Roots.** Strands start where the shell lies over the scalp (within
  `OVER_SCALP` of the body's skin), spread evenly over that part of the
  shell, and are planted on the scalp under it (the nearest point of the
  body's skin, on its triangles, `ROOT_LIFT` out).
- **Growth.** From its root a strand rises to its depth in the hair
  (a share of the room between the scalp and the shell, at most
  `DEEPEST`), then walks over the shell along its flow map, away from
  the crown (`hair_cards.walk`), for its length: the style's, times a
  random share, so the ends are ragged. Where the walk leaves the shell
  (the hair's end) the strand goes on past it a little.
- **Clumps.** Every `CLUMP`-th strand leads a clump: the strands rooted
  nearest it are drawn toward it along their length, most at the tips,
  as real hair gathers into locks. Then each strand gets a little frizz
  (`FRIZZ`) and the curly styles their curl.
- **The file.** `docs/development/character-studio/architecture.md`
  section 11's groom file, version 2: the strands in a random order (so
  the engine's simpler copies are its first strands), each point's place
  (16-bit steps between the file's bounds) and width (`ROOT_WIDTH`
  tapering to `TIP_WIDTH`, an 8-bit share of the widest), no roots (the
  engine binds each point to the hairstyle's own model, which already
  follows the body), the clump each strand is in and a small melanin
  variation per strand. No guides yet. (Version 1, before 2026-12-26,
  stored places and widths as floats, and roots: twice the size.)

The engine reads the file when it loads the hairstyle's model: a file
named as the model with `.groom` for `.glb`, beside it
(`assets::model::groom`). The model itself is not changed; its shell or
cards stay what is drawn far away and where strands are switched off.

    python hair_strands.py [--folder hair] [--only bob01]...   (numpy and Pillow, no Blender)

About ten seconds a hairstyle. Run it after `hair_cards.py`; it also
names the file in the item manifest (`groom.strands`).
"""

import argparse
import json
import os
import struct
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from glb import Glb  # noqa: E402
from hair_cards import STEP, Near, head_middle, head_pieces, walk  # noqa: E402
from hair_detail import crown_distance, image_of  # noqa: E402
from refine import read  # noqa: E402

FOLDER = "hair"
PARTS = "HumanParts.glb"
SEED = 20261223
MAGIC = b"AXGROOM\0"
VERSION = 2

#: Each hairstyle: how many strands, how long the longest is (metres),
#: how much shorter a strand may be (a share), how strongly strands gather
#: into their clump's lock at the tip (0 to 1), and how curly it is
#: (the curl's radius in metres, 0 for none, and its turns per metre).
STYLES = {
    "afro01": {"strands": 26000, "longest": 0.07, "ragged": 0.35, "clump": 0.55, "curl": (0.004, 90.0)},
    "bob01": {"strands": 26000, "longest": 0.16, "ragged": 0.2, "clump": 0.45, "curl": (0.0, 0.0)},
    "bob02": {"strands": 26000, "longest": 0.16, "ragged": 0.2, "clump": 0.45, "curl": (0.0, 0.0)},
    "braid01": {"strands": 22000, "longest": 0.62, "ragged": 0.1, "clump": 0.6, "curl": (0.0, 0.0),
                "gather": (0.005, 1.565, -0.075)},
    "long01": {"strands": 24000, "longest": 0.75, "ragged": 0.25, "clump": 0.5, "curl": (0.0012, 8.0)},
    "long01_soft_hairline": {"strands": 24000, "longest": 0.75, "ragged": 0.25, "clump": 0.5, "curl": (0.0012, 8.0)},
    "long01_wavy": {"strands": 24000, "longest": 0.75, "ragged": 0.25, "clump": 0.55, "curl": (0.005, 14.0)},
    "long01_wavy_shoulder": {"strands": 24000, "longest": 0.35, "ragged": 0.25, "clump": 0.55, "curl": (0.005, 16.0)},
    "ponytail01": {"strands": 22000, "longest": 0.45, "ragged": 0.2, "clump": 0.55, "curl": (0.0, 0.0)},
    "ponytail01_bun": {"strands": 22000, "longest": 0.25, "ragged": 0.2, "clump": 0.55, "curl": (0.0, 0.0)},
    "short01": {"strands": 24000, "longest": 0.07, "ragged": 0.35, "clump": 0.35, "curl": (0.0, 0.0)},
    "short02": {"strands": 24000, "longest": 0.08, "ragged": 0.4, "clump": 0.4, "curl": (0.0008, 25.0)},
    "short03": {"strands": 24000, "longest": 0.08, "ragged": 0.35, "clump": 0.35, "curl": (0.0, 0.0)},
    "short04": {"strands": 24000, "longest": 0.08, "ragged": 0.35, "clump": 0.35, "curl": (0.0, 0.0)},
    # Margaret Toigo's bobs (Hair 01): the inverted ones are longer at the front.
    "bob_blunt": {"strands": 26000, "longest": 0.18, "ragged": 0.2, "clump": 0.45, "curl": (0.0, 0.0)},
    "bob_blunt_bangs": {"strands": 26000, "longest": 0.18, "ragged": 0.2, "clump": 0.45, "curl": (0.0, 0.0)},
    "bob_curled_under": {"strands": 26000, "longest": 0.18, "ragged": 0.2, "clump": 0.45, "curl": (0.0, 0.0)},
    "bob_curled_under_bangs": {"strands": 26000, "longest": 0.18, "ragged": 0.2, "clump": 0.45,
                               "curl": (0.0, 0.0)},
    "bob_inverted": {"strands": 26000, "longest": 0.24, "ragged": 0.2, "clump": 0.45, "curl": (0.0, 0.0)},
    "bob_inverted_bangs": {"strands": 26000, "longest": 0.24, "ragged": 0.2, "clump": 0.45, "curl": (0.0, 0.0)},
    # Our own (`hair_variants.py`): fewer strands where less of the head
    # has hair, so they lie as thick as on the hairstyle they came from.
    "short04_receding": {"strands": 19000, "longest": 0.08, "ragged": 0.35, "clump": 0.35, "curl": (0.0, 0.0)},
    "short01_bald_top": {"strands": 12000, "longest": 0.07, "ragged": 0.35, "clump": 0.35, "curl": (0.0, 0.0)},
    "short02_thin_top": {"strands": 16000, "longest": 0.08, "ragged": 0.4, "clump": 0.4, "curl": (0.0008, 25.0)},
    "short03_side_part": {"strands": 22000, "longest": 0.07, "ragged": 0.35, "clump": 0.35, "curl": (0.0, 0.0)},
    "afro01_short_curls": {"strands": 22000, "longest": 0.04, "ragged": 0.35, "clump": 0.5,
                           "curl": (0.003, 110.0)},
    # A buzz cut: short hair a few millimetres long, close as on the style it came from;
    # short hair combed back, as long as its source's but lying flatter.
    "short01_buzz": {"strands": 30000, "longest": 0.008, "ragged": 0.2, "clump": 0.15, "curl": (0.0, 0.0)},
    "short04_swept_back": {"strands": 24000, "longest": 0.08, "ragged": 0.3, "clump": 0.4, "curl": (0.0, 0.0)},
    # Beards and moustaches (`beards.py`): coarser hair, a few to the
    # square centimetre, falling as they grow (down; back under the jaw)
    # rather than away from a crown. The moustache's count keeps its
    # strands as close as before it was narrowed to the top lip (about
    # 175 to the square centimetre over 10 cm2).
    "beard_short": {"strands": 34000, "longest": 0.012, "ragged": 0.25, "clump": 0.3, "curl": (0.0011, 110.0),
                    "width": 1.7, "falls": (0.0, -1.0, -0.45), "segment": 0.002, "past": 0.001, "trim": 0.35,
                    "neckline": True},
    "moustache": {"strands": 1800, "longest": 0.013, "ragged": 0.35, "clump": 0.2, "curl": (0.0, 0.0),
                  "width": 1.3, "falls": (0.0, -1.0, 0.0), "segment": 0.002, "past": 0.002, "trim": 0.3},
}
#: Shell over the scalp: within this of the body's skin (metres).
OVER_SCALP = 0.03
#: A root lies this far out from the skin, and rises to its depth in the
#: hair over this much of its length (metres).
ROOT_LIFT = 0.0004
RISE = 0.012
#: The deepest a strand lies under the shell (metres): where the shell
#: hangs free of the head the hair is a layer this thick behind it.
DEEPEST = 0.007
#: A point every this far along a strand (metres), and at most this many
#: points to a strand.
SEGMENT = 0.006
MOST_POINTS = 24
#: Every this-many-th strand leads a clump.
CLUMP = 24
#: The frizz's size at the tip (metres).
FRIZZ = 0.0009
#: How unevenly a trimmed beard's strands stop at its neckline (metres).
NECKLINE_JITTER = 0.0006
#: How far past the shell's edge a strand may run on (metres).
PAST_THE_EDGE = 0.008
#: A strand's width at the root and at the tip (metres).
ROOT_WIDTH = 8.0e-5
TIP_WIDTH = 3.0e-5
#: How much a strand's melanin may differ from the material's.
MELANIN_SPREAD = 0.12


class Scalp:
    """The body's skin, for where roots go: its surface (the nearest point
    on its triangles, not only on its corners) and the way out there.

    Snapped to the nearest corner, the 24,000 roots of a short hairstyle
    started from only 470 places (the skin's corners under the hair), so
    each grew a tuft of about 50 strands from one point, and the grower's
    clumps, found from the roots, gathered unevenly (2 to 567 strands)."""

    def __init__(self, path):
        model = Glb(path)
        mesh = next(m for m in model.json["meshes"] if m.get("name") == "Body")
        primitive = mesh["primitives"][0]
        points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
        normals = read(model, primitive["attributes"]["NORMAL"]).astype(np.float64)
        normals = normals / np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)
        triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
        # Only the head and neck matter.
        keep = points[:, 1] > 1.35
        renumber = np.full(len(points), -1, dtype=np.int64)
        renumber[keep] = np.arange(int(keep.sum()))
        triangles = renumber[triangles]
        self.triangles = triangles[(triangles >= 0).all(axis=1)]
        self.points, self.normals = points[keep], normals[keep]
        self.near = CoarseNear(self.points)
        # The triangles round each corner (padded with -1).
        corner = self.triangles.reshape(-1)
        owner = np.repeat(np.arange(len(self.triangles)), 3)
        order = np.argsort(corner, kind="stable")
        corner, owner = corner[order], owner[order]
        counts = np.bincount(corner, minlength=len(self.points))
        starts = np.concatenate([[0], np.cumsum(counts)[:-1]])
        self.around = np.full((len(self.points), max(int(counts.max()), 1)), -1, dtype=np.int64)
        slot = np.arange(len(corner)) - starts[corner]
        self.around[corner, slot] = owner

    def under(self, places):
        """The nearest point of the skin to each of `places`, the skin's
        (interpolated) normal there and the distance to it. Found on the
        triangles round the nearest corner, which holds for skin as finely
        made as the body's."""
        index, _ = self.near(places)
        candidates = self.around[index]
        best = np.full(len(places), np.inf)
        point = self.points[index].copy()
        normal = self.normals[index].copy()
        for k in range(candidates.shape[1]):
            triangle = candidates[:, k]
            valid = triangle >= 0
            corners = self.triangles[np.where(valid, triangle, 0)]
            closest, weights = closest_on_triangles(places, *(self.points[corners[:, j]] for j in range(3)))
            distance = np.linalg.norm(places - closest, axis=1)
            better = valid & (distance < best)
            best = np.where(better, distance, best)
            point[better] = closest[better]
            blended = (self.normals[corners] * weights[..., None]).sum(axis=1)
            normal[better] = blended[better]
        normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
        return point, normal, np.linalg.norm(places - point, axis=1)


def closest_on_triangles(p, a, b, c):
    """The nearest point to each `p` on the triangle `a`, `b`, `c` (rows
    alike), and its barycentric weights (Ericson, Real-Time Collision
    Detection, 5.1.5)."""
    ab, ac, ap = b - a, c - a, p - a
    d1, d2 = np.einsum("ij,ij->i", ab, ap), np.einsum("ij,ij->i", ac, ap)
    bp = p - b
    d3, d4 = np.einsum("ij,ij->i", ab, bp), np.einsum("ij,ij->i", ac, bp)
    cp = p - c
    d5, d6 = np.einsum("ij,ij->i", ab, cp), np.einsum("ij,ij->i", ac, cp)
    va = d3 * d6 - d5 * d4
    vb = d5 * d2 - d1 * d6
    vc = d1 * d4 - d3 * d2
    # Inside the face first, then overwritten by the edge and corner
    # regions, the corners last.
    denom = np.where(np.abs(va + vb + vc) < 1e-30, 1e-30, va + vb + vc)
    v, w = vb / denom, vc / denom
    weights = np.stack([1.0 - v - w, v, w], axis=1)

    def edge(mask, t, i, j):
        t = np.clip(np.nan_to_num(t), 0.0, 1.0)
        new = np.zeros_like(weights)
        new[:, i], new[:, j] = 1.0 - t, t
        weights[mask] = new[mask]

    with np.errstate(divide="ignore", invalid="ignore"):
        edge((va <= 0) & (d4 - d3 >= 0) & (d5 - d6 >= 0), (d4 - d3) / ((d4 - d3) + (d5 - d6)), 1, 2)
        edge((vb <= 0) & (d2 >= 0) & (d6 <= 0), d2 / (d2 - d6), 0, 2)
        edge((vc <= 0) & (d1 >= 0) & (d3 <= 0), d1 / (d1 - d3), 0, 1)
    for mask, i in (((d1 <= 0) & (d2 <= 0), 0), ((d3 >= 0) & (d4 <= d3), 1), ((d6 >= 0) & (d5 <= d6), 2)):
        corner = np.zeros_like(weights)
        corner[:, i] = 1.0
        weights[mask] = corner[mask]
    closest = a * weights[:, 0:1] + b * weights[:, 1:2] + c * weights[:, 2:3]
    return closest, weights


class CoarseNear(Near):
    """`Near` with cells big enough for the shell's distance to the skin."""

    CELL = 0.035


class Shell:
    """The hairstyle's own surface (its shell, without its cards), sampled
    evenly: as `hair_cards.Shell`, with a sample spacing for the strands
    wanted and only the shell's triangles."""

    def __init__(self, model, rng, spacing, gather=None, falls=None):
        primitive = model.json["meshes"][0]["primitives"][0]
        material = model.json["materials"][primitive.get("material", 0)]
        points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
        normals = read(model, primitive["attributes"]["NORMAL"]).astype(np.float64)
        uvs = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64)
        triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
        if material.get("extras", {}).get("axcenity_hair_cards"):
            # The cards' corners use the atlas's other three quarters.
            shell = (uvs[:, 0] < 0.5) & (uvs[:, 1] < 0.5)
            triangles = triangles[shell[triangles].all(axis=1)]
        self.points, self.normals, self.uvs, self.triangles = points, normals, uvs, triangles
        colour = image_of(model, material["pbrMetallicRoughness"]["baseColorTexture"]["index"]).convert("RGBA")
        flow = image_of(model, material["extras"]["axcenity_hair_flow"]["index"]).convert("RGB")
        self.alpha = np.asarray(colour, dtype=np.float32)[..., 3] / 255.0
        flow = np.asarray(flow.resize(colour.size), dtype=np.float64) / 255.0
        self.flow = flow[..., :2] * 2.0 - 1.0

        p = points[triangles]
        t = uvs[triangles]
        e1, e2 = p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]
        cross = np.cross(e1, e2)
        area = 0.5 * np.linalg.norm(cross, axis=1)
        face_normal = cross / np.maximum(2.0 * area[:, None], 1e-12)
        d1, d2 = t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
        det = d1[:, 0] * d2[:, 1] - d1[:, 1] * d2[:, 0]
        det = np.where(np.abs(det) < 1e-12, 1e-12, det)
        along_u = (e1 * d2[:, 1:2] - e2 * d1[:, 1:2]) / det[:, None]
        along_v = (e2 * d1[:, 0:1] - e1 * d2[:, 0:1]) / det[:, None]
        crown = crown_distance(points, triangles)
        c = crown[triangles]
        away = (c[:, 0:1] * np.cross(face_normal, p[:, 2] - p[:, 1])
                + c[:, 1:2] * np.cross(face_normal, p[:, 0] - p[:, 2])
                + c[:, 2:3] * np.cross(face_normal, p[:, 1] - p[:, 0]))

        count = int(area.sum() / spacing ** 2)
        tri = rng.choice(len(area), count, p=area / area.sum())
        s, r = np.sqrt(rng.random(count)), rng.random(count)
        bary = np.stack([1.0 - s, s * (1.0 - r), s * r], axis=1)
        uv = (t[tri] * bary[..., None]).sum(axis=1)
        h, w = self.alpha.shape
        col = np.clip((uv[:, 0] * w).astype(np.int64), 0, w - 1)
        row = np.clip((uv[:, 1] * h).astype(np.int64), 0, h - 1)
        keep = self.alpha[row, col] > 0.5
        self.tri, self.bary, self.uv = tri[keep], bary[keep], uv[keep]
        col, row = col[keep], row[keep]
        self.place = (p[self.tri] * self.bary[..., None]).sum(axis=1)
        normal = (normals[triangles[self.tri]] * self.bary[..., None]).sum(axis=1)
        normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
        normal *= np.sign(np.einsum("ij,ij->i", normal, self.place - head_middle(self.place)))[:, None] + 1e-9
        self.normal = normal / np.linalg.norm(normal, axis=1, keepdims=True)
        f = self.flow[row, col]
        way = f[:, 0:1] * along_u[self.tri] + f[:, 1:2] * along_v[self.tri]
        way -= self.normal * np.einsum("ij,ij->i", way, self.normal)[:, None]
        length = np.linalg.norm(way, axis=1)
        # The way strands leave the root: away from the crown, or for a
        # beard (`falls`) the way it grows.
        away = away if falls is None else np.broadcast_to(np.asarray(falls, dtype=np.float64), away.shape)
        down = away[self.tri] - self.normal * np.einsum("ij,ij->i", away[self.tri], self.normal)[:, None]
        down /= np.maximum(np.linalg.norm(down, axis=1, keepdims=True), 1e-9)
        way = np.where(length[:, None] > 1e-9, way / np.maximum(length[:, None], 1e-12), down)
        way *= np.where(np.einsum("ij,ij->i", way, down) < 0.0, -1.0, 1.0)[:, None]
        if gather is not None:
            over_head = head_pieces(points, triangles)[self.tri]
            to = np.asarray(gather) - self.place
            to -= self.normal * np.einsum("ij,ij->i", to, self.normal)[:, None]
            to /= np.maximum(np.linalg.norm(to, axis=1, keepdims=True), 1e-9)
            way = np.where(over_head[:, None], to, way)
        self.way = way
        self.near = Near(self.place)


def spacing_for(model, wanted, scalp, falls=None):
    """The sample spacing that gives about `wanted` roots: the shell's area
    over the scalp, measured on a coarse sampling first."""
    rng = np.random.default_rng(1)
    probe = Shell(model, rng, 0.004, falls=falls)
    _, _, distance = scalp.under(probe.place)
    over = max(float((distance < OVER_SCALP).sum()), 1.0) * 0.004 ** 2
    return float(np.sqrt(over / wanted))


def resample(points, segment, most):
    """`points` (a polyline) as evenly spaced points `segment` apart, at
    most `most` of them, the ends kept."""
    run = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
    length = run[-1]
    count = int(np.clip(np.ceil(length / segment) + 1, 2, most))
    at = np.linspace(0.0, length, count)
    return np.stack([np.interp(at, run, points[:, k]) for k in range(3)], axis=1)


def perpendiculars(heading):
    """Two unit directions across each heading."""
    up = np.where(np.abs(heading[:, 1:2]) < 0.9, np.array([[0.0, 1.0, 0.0]]), np.array([[1.0, 0.0, 0.0]]))
    a = np.cross(heading, up)
    a /= np.maximum(np.linalg.norm(a, axis=1, keepdims=True), 1e-9)
    b = np.cross(heading, a)
    return a, b


def grow(model, style, scalp, rng):
    """The strands of one hairstyle: a list of (points, widths) root first,
    each strand's clump, and its melanin variation."""
    spacing = spacing_for(model, style["strands"], scalp, style.get("falls"))
    shell = Shell(model, rng, spacing, style.get("gather"), style.get("falls"))
    skin, skin_normal, room = scalp.under(shell.place)
    roots = np.nonzero(room < OVER_SCALP)[0]
    rng.shuffle(roots)
    roots = roots[: style["strands"]]
    steps = int(style["longest"] / STEP) + 1
    ahead, ahead_under, lasted, off_edge = walk(shell, roots, shell.way[roots], steps, 1.0)
    depth_share = rng.random(len(roots)) ** 0.7
    lengths = style["longest"] * (1.0 - style["ragged"] * rng.random(len(roots)))
    if style.get("trim"):
        # A beard's shell lies lower toward its edges (`beards.py`): the
        # hair there is shorter, so the edge is neat rather than ragged.
        lift = room[roots] / max(float(np.percentile(room[roots], 90)), 1e-6)
        lengths *= np.clip((lift - 0.35) / 0.65, style["trim"], 1.0)

    paths = []
    for k, sample in enumerate(roots):
        n = int(lasted[k]) + 1
        path = ahead[:n, k]
        under = ahead_under[:n, k]
        if off_edge[k] or n < 2:
            last = path[-1] - path[-2] if n >= 2 else shell.way[sample] * STEP
            last /= max(np.linalg.norm(last), 1e-9)
            more = int(rng.uniform(0.3, 1.0) * style.get("past", PAST_THE_EDGE) / STEP) + 1
            path = np.concatenate([path, path[-1] + last * STEP * np.arange(1, more + 1)[:, None]])
            under = np.concatenate([under, np.full(more, under[-1])])
        run = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
        keep = run <= lengths[k] + 1e-9
        keep[:2] = True
        paths.append((path[keep], under[keep], run[keep]))

    # The room between skin and shell along every strand, found at once.
    _, _, gaps = scalp.under(np.concatenate([path for path, _, _ in paths]))
    ends = np.cumsum([len(path) for path, _, _ in paths])
    strands = []
    for k, ((path, under, run), gap) in enumerate(zip(paths, np.split(gaps, ends[:-1]))):
        sample = roots[k]
        # Down into the hair: a share of the room between skin and shell.
        normal = shell.normal[under]
        depth = depth_share[k] * np.clip(gap - ROOT_LIFT, 0.0, DEEPEST)
        body = path - normal * depth[:, None]
        # The root on the scalp, rising to the strand's depth over `RISE`.
        root = skin[sample] + skin_normal[sample] * ROOT_LIFT
        rise = np.clip(run / RISE, 0.0, 1.0)[:, None]
        rise = rise * rise * (3.0 - 2.0 * rise)
        body = root + (body - root) * rise + (body - body[0]) * (1.0 - rise)
        strands.append(resample(body, style.get("segment", SEGMENT), MOST_POINTS))

    # Clumps: each strand gathers toward the lead strand rooted nearest it.
    leads = np.arange(0, len(strands), CLUMP)
    lead_roots = np.array([strands[i][0] for i in leads])
    lead_near = Near(lead_roots)
    clump_of = np.zeros(len(strands), dtype=np.int64)
    curl_radius, curl_turns = style["curl"]
    out, dropped = [], []
    neckline = None
    if style.get("neckline"):
        from beards import neckline
    nearest_lead, _ = lead_near(np.array([points[0] for points in strands]))
    for k, points in enumerate(strands):
        clump = int(nearest_lead[k])
        clump_of[k] = clump
        lead = strands[leads[clump]]
        count = len(points)
        share = np.linspace(0.0, 1.0, count)
        lead_at = np.stack([np.interp(share, np.linspace(0.0, 1.0, len(lead)), lead[:, j]) for j in range(3)],
                           axis=1)
        # Its own way near the root, gathered into the lock toward the tip.
        pull = style["clump"] * rng.uniform(0.6, 1.0) * share[:, None] ** 1.5
        points = points + (lead_at - points) * pull
        heading = np.gradient(points, axis=0)
        heading /= np.maximum(np.linalg.norm(heading, axis=1, keepdims=True), 1e-9)
        a, b = perpendiculars(heading)
        run = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
        if curl_radius > 0.0:
            phase = rng.uniform(0.0, 2.0 * np.pi)
            angle = 2.0 * np.pi * curl_turns * run + phase
            grow_in = np.clip(run / 0.01, 0.0, 1.0)[:, None]
            radius = curl_radius * rng.uniform(0.7, 1.3)
            points = points + grow_in * radius * (np.cos(angle)[:, None] * a + np.sin(angle)[:, None] * b)
        frizz = FRIZZ * share[:, None] ** 2 * rng.normal(0.0, 1.0, (count, 2))
        frizz = np.cumsum(frizz, axis=0) / np.sqrt(np.arange(1, count + 1))[:, None]
        points = points + frizz[:, 0:1] * a + frizz[:, 1:2] * b
        widths = ROOT_WIDTH + (TIP_WIDTH - ROOT_WIDTH) * share ** 1.5
        widths *= rng.uniform(0.85, 1.15) * style.get("width", 1.0)
        if neckline is not None:
            # Trimmed: the strand stops where it crosses the neckline, so
            # the beard ends in a line rather than strands hanging on.
            below = points[:, 1] < neckline(points) + rng.uniform(0.0, NECKLINE_JITTER)
            if below[0]:
                dropped.append(k)
                continue
            if below.any():
                cut = max(int(np.argmax(below)), 2)
                points, widths = points[:cut], widths[:cut]
        out.append((points, widths))
    clump_of = np.delete(clump_of, dropped)
    melanin = rng.normal(0.0, MELANIN_SPREAD / 2.0, len(out)).clip(-MELANIN_SPREAD, MELANIN_SPREAD)
    return out, clump_of, melanin


def groom_bytes(strands, clump_of, melanin):
    """Section 11's groom file, version 2, for `strands` (no guides)."""
    first = np.zeros(len(strands) + 1, dtype=np.uint32)
    first[1:] = np.cumsum([len(points) for points, _ in strands])
    points = np.concatenate([p for p, _ in strands]).astype(np.float32)
    widths = np.concatenate([w for _, w in strands]).astype(np.float32)
    attributes = np.zeros(len(strands), dtype=[("clump", "<u2"), ("reserved", "<u2"), ("melanin", "<f4")])
    attributes["clump"] = np.minimum(clump_of, 0xFFFF)
    attributes["melanin"] = melanin
    return small_groom(first, points, widths, attributes)


def small_groom(first, points, widths, attributes):
    """Version 2's bytes: each place three 16-bit steps between the bounds,
    each width an 8-bit share of the widest, no roots (nothing reads them:
    the engine binds strands to the hairstyle's own model)."""
    low, high = points.min(axis=0), points.max(axis=0)
    # The bounds as the file stores them (f32), so the steps land on them.
    low, high = low.astype(np.float32), high.astype(np.float32)
    span = np.maximum(high - low, np.float32(1e-9))
    steps = np.round((points - low) / span * 65535.0).clip(0, 65535).astype("<u2")
    widest = np.float32(max(float(widths.max()), 1e-9))
    shares = np.round(np.clip(widths, 0.0, None) / widest * 255.0).clip(0, 255).astype(np.uint8)
    out = bytearray()
    out += MAGIC
    out += struct.pack("<5I", VERSION, 0, len(first) - 1, len(points), 0)
    out += struct.pack("<7f", *low, *high, widest)
    out += np.asarray(first, dtype="<u4").tobytes()
    out += steps.tobytes()
    out += shares.tobytes()
    out += np.asarray(attributes).tobytes()
    return bytes(out)


def read_groom(data):
    """A groom file's strands (either version): first, points, widths and
    the per-strand attributes."""
    if data[:8] != MAGIC:
        raise ValueError("not a groom file")
    version, _, strands, count, _guides = struct.unpack_from("<5I", data, 8)
    at = 28
    low = np.array(struct.unpack_from("<3f", data, at), dtype=np.float32)
    high = np.array(struct.unpack_from("<3f", data, at + 12), dtype=np.float32)
    at += 24
    widest = None
    if version >= 2:
        widest = struct.unpack_from("<f", data, at)[0]
        at += 4
    first = np.frombuffer(data, "<u4", strands + 1, at)
    at += 4 * (strands + 1)
    if version >= 2:
        steps = np.frombuffer(data, "<u2", 3 * count, at).reshape(-1, 3).astype(np.float32)
        at += 6 * count
        points = low + steps / 65535.0 * (high - low)
        widths = np.frombuffer(data, np.uint8, count, at).astype(np.float32) / 255.0 * widest
        at += count
    else:
        points = np.frombuffer(data, "<f4", 3 * count, at).reshape(-1, 3)
        at += 12 * count
        widths = np.frombuffer(data, "<f4", count, at)
        at += 4 * count + 12 * strands
    attributes = np.frombuffer(data, [("clump", "<u2"), ("reserved", "<u2"), ("melanin", "<f4")], strands, at)
    return first, points, widths, attributes


def name_in_manifest(folder, model_file, groom_file):
    """Names the groom file in the item manifest beside the model."""
    for file in sorted(os.listdir(folder)):
        if not file.endswith(".item.json"):
            continue
        path = os.path.join(folder, file)
        with open(path, encoding="utf-8") as f:
            manifest = json.load(f)
        groom = manifest.get("groom") or {}
        tiers = [groom.get(tier) or {} for tier in ("cards", "mesh")]
        if not any(tier.get("file") == model_file for tier in tiers):
            continue
        if groom.get("strands") == groom_file:
            return
        groom["strands"] = groom_file
        # The tiers in the contract's order.
        manifest["groom"] = {key: groom[key] for key in ("cards", "strands", "mesh") if key in groom}
        with open(path, "w", encoding="utf-8") as f:
            json.dump(manifest, f, indent=2, ensure_ascii=False)
            f.write("\n")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=os.path.join(HERE, FOLDER))
    parser.add_argument("--only", action="append", help="only hairstyles whose folder has this in its name")
    parser.add_argument("--strands", type=float, default=1.0, help="a share of each style's strands (to test)")
    args = parser.parse_args()
    scalp = Scalp(os.path.join(HERE, PARTS))
    for name in sorted(STYLES):
        folder = os.path.join(args.folder, name)
        if not os.path.isdir(folder) or (args.only and not any(o in name for o in args.only)):
            continue
        rng = np.random.default_rng([SEED, sum(name.encode())])
        style = dict(STYLES[name])
        style["strands"] = max(int(style["strands"] * args.strands), 100)
        for file in sorted(os.listdir(folder)):
            if not file.endswith(".glb"):
                continue
            model = Glb(os.path.join(folder, file))
            strands, clump_of, melanin = grow(model, style, scalp, rng)
            groom_file = file[: -len(".glb")] + ".groom"
            data = groom_bytes(strands, clump_of, melanin)
            with open(os.path.join(folder, groom_file), "wb") as f:
                f.write(data)
            name_in_manifest(folder, file, groom_file)
            points = sum(len(p) for p, _ in strands)
            print(f"hair_strands: {name}/{groom_file}: {len(strands)} strands, {points} points, {len(data)} bytes")


if __name__ == "__main__":
    main()
