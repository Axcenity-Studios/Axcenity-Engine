"""Gives the human base teeth of a person's size.

MakeHuman's teeth are small for the face they sit in: the upper front
teeth show 5.5 mm of enamel below the gum (a person's are 10 to 11 mm), and
their edges end 1.3 mm above the lips' seam, where a person's show 1 to 3
mm below the relaxed upper lip. Laid over Paul's reference sheet
(2026-12-24, his Happy against ours, both measured from their own neutral
face), our smile lifted the upper lip as far as his and still showed a
strip of gum above short teeth and a dark gap under them, where his upper
teeth fill the smile down to the lower lip.

This step, in plain Python with NumPy:

- **The upper crowns are longer.** Every upper tooth corner below the front
  gum line (`GUM`, read from the teeth's own map: the enamel's last texel)
  is moved down from it by `LONGER` times its distance, and the whole upper
  set goes up by `DOWN`'s 1.5 mm (the canines and beyond less long,
  `SIDE_LONGER`), so the gum stays under the lifted lip and
  the edge ends lower: a smile that lifts the upper lip as far as
  Paul's shows teeth under it, not a strip of gum. (At 1.75 times the
  front two read as oversized, the coordinator beside his sheet.)
- **The front teeth come forward** (`FORWARD`, most at the middle, fading
  over `FORWARD_SPREAD` so the arch keeps its curve, less up the gum): the
  lips' inner side lay 5 to 6 mm in front of the middle teeth (1.4 mm at
  the canines), so a lifted upper lip showed its own pink inside and a dark
  gap instead of resting on them.
- **The sets widen behind the canines** (`WIDER`), so the teeth fill the
  smile toward its corners instead of ending in dark wedges.
- **Smaller, rounder teeth** (from Paul's Happy close up): each tooth is
  narrower and drawn nearer the middle along its arch (`NARROWER`,
  `WIDTH_KEPT`), so ten to twelve show; each upper face curves back toward
  its sides and widens toward its biting edge (`CONVEX`, `EDGE_WIDER`), so
  no dark triangles show between neighbours; the arch bends back toward
  the corners (`ARCH_BEND`); the dark marks painted where MakeHuman's
  teeth touched are lifted (`SPOTS_KEPT`: moved, they showed as a slit
  behind each canine) and each tooth's painted shading kept to within
  `SHADE_KEPT` of its own enamel (the first premolar's map is painted
  dark down the side its canine hid, which showed as a grey band with an
  edge once the teeth moved); and the teeth darken further back
  (`BACK_DARKEST`).
- **The lower teeth go down a little** (`LOWER`, the corners the jaw
  carries, and the tongue), keep their width (`LOWER_WIDTH_KEPT`) and
  widen toward their top edge (`LOWER_EDGE_WIDER`), so bared they touch.
- **The rows meet** (`BITE`): each upper tooth that ends above the lower
  teeth under it is lengthened from its top to come past them.

It rewrites the teeth's and the tongue's corners in `HumanParts.glb`, in
place, and marks the file (`extras.axcenity_teeth` on the armature). It
moves corners by how far they are from the gum, so it refuses a file it
has already changed:

    python teeth.py            (no Blender needed)
    python teeth.py --check    (fails while the base still has the old teeth)
"""

import argparse
import io
import os
import sys

import numpy as np
from PIL import Image, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from brows import part, write_positions  # noqa: E402
from correctives import smooth  # noqa: E402
from glb import Glb  # noqa: E402
from refine import Writer, armature, divide_mesh, read  # noqa: E402

PARTS = "HumanParts.glb"
MARK = "axcenity_teeth"
VERSION = 5
#: The upper front teeth's gum line above the base's feet (metres): where
#: the map turns from enamel to gum on their front.
GUM = 1.5735
#: How many times longer the upper crowns are, and how much less the two
#: middle ones (inside `MIDDLE_HALF` of the middle, fading over
#: `MIDDLE_FADE`): MakeHuman's are 0.9 mm longer than their neighbours, and
#: lengthened alike they hung 1.5 mm below them, larger than Paul's even
#: row; 1.41 leaves them 0.5 mm lower, a gentle smile arc.
LONGER, MIDDLE_LONGER = 1.65, 1.6
#: The canines and the teeth past them lengthened less (from how far out
#: from the middle, over how far): at the front teeth's length the canines
#: came to points like fangs with the mouth open (the coordinator beside
#: the locked Excited and Laughing, 2026-12-24).
SIDE_LONGER, SIDE_FROM, SIDE_OVER = 1.2, 0.011, 0.004
MIDDLE_HALF, MIDDLE_FADE = 0.005, 0.004
#: How far the lower teeth and the tongue go down (metres): at 1.2 mm
#: their edges showed as a thin pale line along the lower lip in Excited
#: and Laughing (the coordinator, 2026-12-25), where Paul's show none;
#: at 2 mm the engine still showed it (2026-12-25).
LOWER = 0.0026
#: The lower teeth from this far out (metres, over as far again) kept
#: this share of their height from their roots: the far side's back teeth
#: stood up inside the open mouth in three-quarter view as a dark broken
#: lump (the coordinator, 2026-12-25).
LOWER_BACK_FROM, LOWER_BACK_KEPT = 0.011, 0.2
#: How far the whole upper set then goes down (metres).
DOWN = -0.0015
#: How far the upper and lower sets widen behind the canines (metres), from
#: how far out it starts, over how far: MakeHuman's arch is narrow for a
#: smile as wide as Paul's, whose teeth fill it nearly to the corners.
WIDER, WIDER_FROM, WIDER_OVER = 0.0025, 0.011, 0.02
#: 2.5 mm over 2 cm since the evening of 2026-12-25 (5 mm over 1 cm): the
#: widening moves each corner by its own place, so a tooth across the ramp
#: was drawn out with it, and the canines and premolars stood 10 to 12 mm
#: wide in front view with dark gaps between them (Paul: "weird strange
#: gaps and separations").
#: How far the front teeth come forward at the middle (metres), and how
#: far to the side that fades (a Gaussian's width).
FORWARD, FORWARD_SPREAD = 0.004, 0.025


#: The teeth's map times this (sRGB). A warmer tint (0.92, 0.89, 0.84, for
#: Paul's ivory) read yellow and dull beside the teeth of the Excited and
#: Laughing he locked (the coordinator, 2026-12-24): `mouth.py`'s own warm
#: ivory is kept.
#: 0.98, 0.97, 0.94 since the evening of 2026-12-25 (0.95, 0.93, 0.89 times
#: 0.94): beside Paul's photographs the teeth read a little yellow and flat.
ENAMEL_TINT = np.array([0.98, 0.97, 0.94])
#: The biting edge's see-through look: within `CLEAR_EDGE` of each tooth's
#: edge (metres) its colour goes toward `CLEAR_TINT` times itself, as the
#: enamel there lets the mouth's dark and the sky's blue through (the
#: coordinator beside Paul's photographs, 2026-12-25).
CLEAR_EDGE = 0.0016
#: (1.6 mm since late on 2026-12-25, from 1.2: the coordinator found the
#: crowns one cream colour.) The crowns warmer from `WARM_FROM` above
#: their edge, all of it `WARM_OVER` higher, toward the gum.
WARM_FROM, WARM_OVER = 0.005, 0.005
WARM_TINT = np.array([1.0, 0.965, 0.9])
CLEAR_TINT = np.array([0.86, 0.9, 0.96])
#: The teeth further back darker: their share of light kept from
#: `BACK_FROM` out from the middle, all of it `BACK_OVER` farther (in place of
#: `mouth.py`'s): Paul's smile darkens toward the corners, ours stayed
#: bright to the last tooth.
BACK_DARKEST, BACK_FROM, BACK_OVER = 0.55, 0.015, 0.014
#: The lower teeth's share of light (in shadow under the upper ones).
#: Paul (2026-12-24) beside his references: the back teeth were too even
#: in brightness, with no darker corridor toward the corners (0.5 from
#: 12 mm), and in an open grin both rows read equally bright where the
#: lower ones sit back in shadow. 0.85 since the evening of 2026-12-25
#: (0.55): the mouth's own shading already darkens them under the upper
#: row, and at 0.55 the bared lower teeth of Pain and Straining read flat
#: dark grey beside nearly white upper ones (the coordinator beside Paul's
#: photographs, where they are only a little darker).
LOWER_LIGHT = 0.85
#: Each tooth darker toward its sides, where it meets its neighbours: the
#: share of light kept at its very side, and from how far out (a share of
#: its half width along the arch). Clenched and bared, the rows read as one
#: flat white strip with no gaps (the coordinator, 2026-12-25, on Disgusted
#: and Wincing). At 0.42 the gaps read as dark lines between separate
#: pegs, where his are faint (the coordinator, 2026-12-25): half as dark.
GAP_DARKEST, GAP_FROM = 0.88, 0.6
#: 0.88 since late on 2026-12-25 (0.8): with the row on one arch the
#: teeth touch, and the painted sides still read as dark slits beside the
#: middle pair (the coordinator beside Paul's photographs).
#: The lower teeth darker toward the back than the upper ones (their
#: darkest share, from how far out): with the upper row as even as Paul's,
#: the lower side teeth stood bright and grey by the far corner in the
#: three-quarter view of Excited and Laughing, where the cheek shades them.
LOWER_BACK_DARKEST, LOWER_BACK_FROM = 0.5, 0.01
#: The share of that darkening the gum takes: at all of it the gum above
#: the upper back teeth, where a full smile lifts the lip off it, read as
#: a dark strip between lip and teeth (the coordinator, 2026-12-24); at
#: a third, Laughing's inner corners stood out bright from the cavity
#: (Paul, 2026-12-24).
GUM_SHARE = 0.5
#: How far the corners of each upper front tooth's edge are rounded up
#: (metres, at its sides, none at its middle), over its lowest
#: `ROUND_HEIGHT` share: MakeHuman's crowns end square, and lengthened
#: they read as flat blocks with a straight lower edge.
ROUND, ROUND_HEIGHT = 0.0004, 0.35
#: Each upper tooth's lowest `SQUARE_HEIGHT` share drawn down toward its
#: edge by this power: MakeHuman's crowns end in a U, and the row read as
#: a string of round lumps with dark notches between them where Paul's
#: teeth end nearly straight across.
SQUARE_HEIGHT, SQUARE_POWER = 0.4, 2.5
#: The teeth squared, out to this far from the middle (metres): all of
#: them since their edges are set onto the smile's curve both ways (when
#: edges were only lengthened, squared side teeth hung down like fangs;
#: left round, they stepped up unevenly beside the squared front ones).
SQUARE_TO = 0.04
#: Each tooth's share of its width kept, and of its place along the arch
#: from the middle: MakeHuman's teeth are wide for the mouth, so a smile
#: as wide as Paul's showed eight big teeth where his shows ten to twelve,
#: smaller toward the corners. Each set is drawn along its own arch at
#: `NARROWER` of the size, so the teeth stay touching and the arch's shape
#: is kept.
NARROWER = 0.72
#: Each tooth's width kept (more than its place's share, so neighbours
#: close up: at 0.86 the gaps between them showed as dark lines).
WIDTH_KEPT = 0.76
#: The two middle upper teeth's, widened about their inner sides, and the
#: two beside them narrowed about their outer sides by as much, out to
#: `LATERAL_TO` from the middle (where they stood before being drawn in
#: along the arch). In every one of Paul's photographs the
#: middle two are the widest, nearly as wide as the crown shows tall (the
#: coordinator, 2026-12-25: "a bit long like rabbit teeth", Paul); ours
#: showed 7.2 mm wide by 10 mm below the gum, as narrow as their
#: neighbours. At 0.76 before the crowns were shortened they had read as
#: wide flat blocks.
MIDDLE_WIDTH_KEPT = 0.8
#: 0.8 since the evening of 2026-12-25 (0.86): beside laterals 5.3 mm wide
#: the 8.4 mm middle pair stood out as buck teeth (Paul); now about 7.8 and
#: 5.9, nearer a real mouth's 0.78 between them.
LATERAL_TO = 0.0135
#: The side upper teeth's, reached over `SIDE_NARROWER_FROM` to twice
#: that out from the middle (they read as one even band, where Paul's
#: get narrower toward the corners).
SIDE_WIDTH_KEPT, SIDE_NARROWER_FROM = 0.64, 0.011
#: The same for the lower teeth: at 0.93 they stood apart with a dark line
#: down between each pair when a face bared them.
LOWER_WIDTH_KEPT = 1.0
#: The enamel's painted dark marks: each texel kept at least this share of
#: the enamel round it, blurred over this many texels (of 2048).
SPOTS_KEPT, SPOTS_BLUR = 0.9, 14
#: Each tooth's painted shading kept to within this share of its own
#: enamel (the brightest tenth of its island of the map), so the shading
#: MakeHuman painted for the teeth where they stood (dark where a
#: neighbour hid them) doesn't stand on them where they are now.
SHADE_KEPT = 0.9
#: The arch bent back from `ARCH_FROM` of the middle: `ARCH_BEND` behind
#: at 1 cm past it, growing as the square (Paul's Happy shows the laterals
#: and canines two thirds as wide as the middle teeth, turned away; ours
#: faced forward as wide as the middle ones).
ARCH_FROM, ARCH_BEND = 0.008, 0.001
#: The whole upper row laid on one smooth arch (late on 2026-12-25, the
#: coordinator beside Paul's photographs, after three rounds of turning
#: single teeth: seen from below the row should be one smooth arch, each
#: tooth turned a little to follow it, none stepped in front of its
#: neighbour): the curve round a point `ARCH_BEHIND` behind the farthest
#: back tooth, each tooth moved onto it, the first `ARCH_FACING` on each
#: side (the middle pair, the two beside them and the canines) facing
#: along it. The teeth keep their places along the arch, where they
#: already touch (placed again from their widths, the row came apart: the
#: back teeth's crowns overlap seen from below).
ARCH_BEHIND, ARCH_FACING = 0.005, 3
#: How far each upper tooth's sides are drawn back from its face's middle
#: (metres), and how much wider it is at its biting edge than at its gum.
CONVEX, EDGE_WIDER = 0.0003, 0.3
#: How far each upper face is drawn back at its edge and at its gum from
#: its middle height (metres): a crown curves down as well as across.
CURVE_DOWN = 0.0004
#: 0.2 mm and 0.3 since late on 2026-12-25 (0.4 mm, 0.24): each crown read
#: as a separate rounded block beside Paul's even row; 0.3 mm with the row
#: on one arch (`ARCH_OVERLAP`), where 0.2 read as flat slabs.
#: The same for each lower tooth (its edge is its top): left square and
#: apart, the lower row showed a dark outline round every tooth when bared.
LOWER_CONVEX, LOWER_EDGE_WIDER = 0.0004, 0.2
#: How far each upper tooth comes down past the lower teeth under it
#: (metres): the rows meet when the jaw is shut.
BITE = 0.0012
#: The upper teeth's edges on one gentle curve: each tooth's edge brought,
#: from its top, to this far above the middle pair's (metres), by its place
#: from the middle (the middle pair, the two beside them, the canines, the
#: premolars, the molars). A natural row (the coordinator beside Paul's
#: photographs, late on 2026-12-25): the middle pair half a millimetre to a
#: millimetre longer than the two beside them, the canines level with the
#: middle pair, the teeth behind rising gently. Until then the edges rose
#: as the square of the distance out (2.2 mm at 16 mm), which left the
#: canines 1.5 mm short of the middle pair, and in Pain and Screaming the
#: middle pair read as buck teeth. (Before that, from 2026-12-25, made
#: longer or shorter: kept only longer, the side teeth ended in square
#: blocks below the curve; at first ours stepped up from tooth to tooth,
#: the canines 3.3 mm and the premolars 5 mm above the middle teeth.)
EDGE_STEPS = (0.0, 0.0007, 0.0002, 0.0006, 0.0011, 0.0016, 0.0021, 0.0026)
#: The curve's middle this far below the middle teeth's own edge (metres):
#: Paul's open smiles show the upper teeth about half the opening's height.
#: 0.5 mm since the evening of 2026-12-25 (2 mm; Paul: "some of the teeth
#: are a bit long like rabbit teeth"): the middle two stood 17.3 mm tall
#: and 6.7 wide; now 15.8 by 7.2, and a smile shows as much tooth as his.
EDGE_DOWN = 0.0005
#: Times each of the teeth's triangles is divided in four by Loop's rules
#: (`refine.divide_mesh`), which round the surface between its corners:
#: MakeHuman's teeth have 7,120 triangles for 32 teeth and their gums, and
#: close up each crown showed flat facets and an angular outline (Paul's
#: brief, 2026-12-24: tooth curvature and edge bevels).
DIVISIONS = 1
#: The roughness of the teeth's and the tongue's materials (the build's
#: 0.6 for both, the same as the skin): wet enamel and a wet tongue show a
#: small, sharp highlight where at 0.6 the teeth read chalky and matte
#: (Paul's brief, 2026-12-24: tooth material properties). At 0.32 the
#: back teeth, darkened in their map for the shadow they sit in, kept a
#: bright highlight and read as grey metal.
#: The tongue at 0.4 showed a flat grey sheen under the upper teeth of
#: every open mouth (Surprised, Shocked, Awestruck), where Paul's photos
#: are dark (the coordinator, 2026-12-25): rougher.
TEETH_ROUGHNESS, TONGUE_ROUGHNESS = 0.5, 0.7
#: The tongue's own place and shade: further down and back than the lower
#: teeth (metres), so in an open smile it lies under the lower teeth instead
#: of standing as a flat pink slab behind them (the blind comparisons,
#: 2026-12-25), and its colour darker and less pink (a factor on its map:
#: in the mouth's shadow a real tongue reads dark red, not pink).
TONGUE_DOWN, TONGUE_BACK = 0.0025, 0.002
#: Since the preview takes the engine's light into the mouth (the
#: coordinator, 2026-12-25: Paul's mouths read dark red with the tongue
#: in view), the tongue at 0.6 read lavender grey: redder.
TONGUE_SHADE = (0.8, 0.5, 0.5)


def teeth_of(model, positions):
    """Each corner's tooth: the connected pieces of the teeth's mesh
    (welded across the map's seams), one per tooth and one for the gums."""
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components
    for index in model.mesh_nodes():
        node = model.json["nodes"][index]
        if node["name"] == "Teeth":
            primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
    triangles = read(model, primitive["indices"]).reshape(-1, 3)
    _, welded = np.unique(np.round(positions / 1e-6).astype(np.int64), axis=0, return_inverse=True)
    welded = welded.ravel()
    edges = np.concatenate([welded[triangles[:, [0, 1]]], welded[triangles[:, [1, 2]]]])
    count = welded.max() + 1
    graph = coo_matrix((np.ones(len(edges)), (edges[:, 0], edges[:, 1])), shape=(count, count))
    _, piece = connected_components(graph, directed=False)
    return piece[welded]


def narrower(model, teeth, moved, lower):
    """Each tooth `NARROWER` as wide, moved along its set's arch to
    `NARROWER` of its place from the middle (in place on `moved`)."""
    piece = teeth_of(model, teeth)
    gums = np.bincount(piece).argmax()
    for in_set in (lower, ~lower):
        for side in (1.0, -1.0):
            ids = [p for p in np.unique(piece[in_set]) if p != gums
                   and np.sign(teeth[(piece == p), 0].mean()) == side]
            centres = np.array([moved[piece == p][:, [0, 2]].mean(axis=0) for p in ids])
            order = np.argsort(-centres[:, 1])
            ids, centres = [ids[k] for k in order], centres[order]
            # The arch: from the middle line through the teeth's middles.
            path = np.vstack([[0.0, centres[0, 1] + 0.0005], centres])
            along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
            grown = 0.0
            for k, p in enumerate(ids):
                s = along[k + 1] * NARROWER
                j = np.clip(np.searchsorted(along, s) - 1, 0, len(along) - 2)
                f = (s - along[j]) / max(along[j + 1] - along[j], 1e-9)
                target = path[j] + f * (path[j + 1] - path[j])
                tangent = path[j + 1] - path[j]
                old_tangent = path[k + 1] - path[k]
                turn = np.arctan2(tangent[1], tangent[0]) - np.arctan2(old_tangent[1], old_tangent[0])
                at = piece == p
                xz = moved[at][:, [0, 2]] - centres[k]
                c, s_ = np.cos(turn), np.sin(turn)
                direction = old_tangent / max(np.linalg.norm(old_tangent), 1e-9)
                across = xz @ direction
                kept = LOWER_WIDTH_KEPT if in_set is lower else WIDTH_KEPT
                inward = 0.0
                if in_set is not lower:
                    far = smooth((abs(centres[k, 0]) - SIDE_NARROWER_FROM) / SIDE_NARROWER_FROM)
                    kept = kept + (SIDE_WIDTH_KEPT - kept) * far
                if in_set is not lower and abs(centres[k, 0]) < MIDDLE_HALF:
                    # Widened about its inner side, so no gap opens
                    # between the two middle teeth.
                    inward = (kept - MIDDLE_WIDTH_KEPT) * np.abs(across).max()
                    kept = MIDDLE_WIDTH_KEPT
                    grown = -2.0 * inward
                elif in_set is not lower and abs(centres[k, 0]) < LATERAL_TO:
                    # Narrowed about its outer side by as much as the
                    # middle tooth beside it grew, so the two don't cross.
                    half = np.abs(across).max()
                    narrowed = max(kept - grown / (2.0 * half), 0.3)
                    inward = -(kept - narrowed) * half
                    kept = narrowed
                xz = xz - (1.0 - kept) * across[:, None] * direction
                xz = xz @ np.array([[c, s_], [-s_, c]])
                moved[np.nonzero(at)[0], 0] = target[0] + xz[:, 0] - side * inward
                moved[np.nonzero(at)[0], 2] = target[1] + xz[:, 1]


def upper_rows(model, points, lower):
    """The upper teeth on each side in order from the middle: {side: [tooth,
    ...]} (side 1.0 for +x), with each tooth's pieces id."""
    piece = teeth_of(model, points)
    sizes = np.bincount(piece)
    gums = sizes.argmax()
    rows = {1.0: [], -1.0: []}
    for tooth in np.unique(piece[~lower]):
        at = piece == tooth
        if tooth == gums or (at & ~lower).sum() != sizes[tooth]:
            continue
        rows[float(np.sign(points[at, 0].mean()))].append(tooth)
    for side in rows:
        # The arch runs from the front back, so from the middle out is
        # from the farthest forward back.
        rows[side].sort(key=lambda tooth: -points[piece == tooth, 2].mean())
    return rows, piece


def arch_row(model, teeth, moved, lower):
    """The whole upper row laid on one smooth arch, in place on `moved`:
    the curve through the teeth's faces, round a point behind them (its
    distance from that point even in the angle, to the fourth power, so it
    has no kinks and is level at the middle); each tooth moved straight out
    or in from that point until its face is on the curve, the front ones
    (`ARCH_FACING` on each side) turned to face along it. Both sides take
    the same curve. Returns the most a face moved (metres) and the most a
    tooth turned (degrees)."""
    rows, piece = upper_rows(model, moved, lower)
    crowns, faces, across = {}, {}, {}
    for side, row in rows.items():
        for tooth in row:
            at = piece == tooth
            y = moved[at, 1]
            low = (y - y.min()) / max(y.max() - y.min(), 1e-9)
            crowns[tooth] = moved[at][low < 0.5][:, [0, 2]] * [side, 1.0]
    middles = np.array([crown.mean(axis=0) for crown in crowns.values()])
    centre = np.array([0.0, middles[:, 1].min() - ARCH_BEHIND])

    def polar(points):
        offset = points - centre
        return np.arctan2(offset[..., 0], offset[..., 1]), np.linalg.norm(offset, axis=-1)

    def fitted(points):
        angle, reach = polar(points)
        basis = np.stack([np.ones_like(angle), angle ** 2, angle ** 4], axis=1)
        return np.linalg.lstsq(basis, reach, rcond=None)[0]

    def on(curve, angle):
        reach = curve[0] + curve[1] * angle ** 2 + curve[2] * angle ** 4
        point = centre + reach * np.array([np.sin(angle), np.cos(angle)])
        slope = 2.0 * curve[1] * angle + 4.0 * curve[2] * angle ** 3
        tangent = slope * np.array([np.sin(angle), np.cos(angle)]) + reach * np.array([np.cos(angle), -np.sin(angle)])
        return point, tangent / np.linalg.norm(tangent)

    rough = fitted(middles)
    for tooth, crown in crowns.items():
        middle = crown.mean(axis=0)
        _, tangent = on(rough, polar(middle)[0])
        out = np.array([tangent[1], -tangent[0]])
        reach = (crown - middle) @ out
        face = crown[reach > np.percentile(reach, 70)]
        faces[tooth] = face.mean(axis=0)
        axis = np.linalg.svd(face - faces[tooth], full_matrices=False)[2][0]
        across[tooth] = axis if axis @ tangent > 0 else -axis
    curve = fitted(np.array(list(faces.values())))
    most_moved = most_turned = 0.0
    for side, row in rows.items():
        for k, tooth in enumerate(row):
            at = np.nonzero(piece == tooth)[0]
            target, tangent = on(curve, polar(faces[tooth])[0])
            turn = 0.0
            if k < ARCH_FACING:
                was = across[tooth]
                turn = np.arctan2(tangent[1], tangent[0]) - np.arctan2(was[1], was[0])
            c, s_ = np.cos(turn), np.sin(turn)
            xz = moved[at][:, [0, 2]] * [side, 1.0] - faces[tooth]
            xz = np.stack([c * xz[:, 0] - s_ * xz[:, 1], s_ * xz[:, 0] + c * xz[:, 1]], axis=1) + target
            moved[at, 0] = side * xz[:, 0]
            moved[at, 2] = xz[:, 1]
            most_moved = max(most_moved, float(np.linalg.norm(target - faces[tooth])))
            most_turned = max(most_turned, abs(float(np.degrees(turn))))
    return most_moved, most_turned


def round_edges(model, teeth, moved, lower):
    """Rounds the edge corners of the upper teeth in front (`ROUND`), in
    place on `moved`; returns how many teeth."""
    piece = teeth_of(model, teeth)
    sizes = np.bincount(piece)
    gums = sizes.argmax()
    front = teeth[:, 2].max()
    done = 0
    for tooth in np.unique(piece):
        at = (piece == tooth) & ~lower
        if tooth == gums or at.sum() != sizes[tooth] or teeth[at, 2].max() < front - 0.012:
            continue
        xz = moved[at][:, [0, 2]]
        middle = xz.mean(axis=0)
        across = np.linalg.svd(xz - middle, full_matrices=False)[2][0]
        side = (xz - middle) @ across
        half = np.abs(side).max()
        y = moved[at, 1]
        low = (y - y.min()) / max(y.max() - y.min(), 1e-6)
        lift = ROUND * (side / half) ** 2 * (1.0 - smooth(low / ROUND_HEIGHT))
        moved[np.nonzero(at)[0], 1] += lift
        done += 1
    return done


def lower_back(model, teeth, moved, lower):
    """The lower back teeth shortened from their tops toward their roots
    (`LOWER_BACK_FROM`, `LOWER_BACK_KEPT`), in place on `moved`."""
    piece = teeth_of(model, teeth)
    sizes = np.bincount(piece)
    gums = sizes.argmax()
    for tooth in np.unique(piece):
        at = (piece == tooth) & lower
        if tooth == gums or at.sum() != sizes[tooth]:
            continue
        far = smooth((abs(teeth[at, 0].mean()) - LOWER_BACK_FROM) / LOWER_BACK_FROM)
        if far <= 0.0:
            continue
        index = np.nonzero(at)[0]
        root = moved[index, 1].min()
        kept = 1.0 - (1.0 - LOWER_BACK_KEPT) * far
        moved[index, 1] = root + (moved[index, 1] - root) * kept


def square_edges(model, teeth, moved, lower):
    """Each upper front tooth's (to `SQUARE_TO`) lowest share (`SQUARE_HEIGHT`) drawn down toward
    its edge (`SQUARE_POWER`), so it ends straighter across; in place on
    `moved`, returns how many teeth."""
    piece = teeth_of(model, teeth)
    sizes = np.bincount(piece)
    gums = sizes.argmax()
    done = 0
    for tooth in np.unique(piece):
        at = (piece == tooth) & ~lower
        if tooth == gums or at.sum() != sizes[tooth] or abs(moved[at, 0].mean()) > SQUARE_TO:
            continue
        index = np.nonzero(at)[0]
        y = moved[index, 1]
        bottom, height = y.min(), max(y.max() - y.min(), 1e-6)
        low = (y - bottom) / height
        near = low < SQUARE_HEIGHT
        low[near] = SQUARE_HEIGHT * (low[near] / SQUARE_HEIGHT) ** SQUARE_POWER
        moved[index, 1] = bottom + low * height
        done += 1
    return done


def rounder_crowns(model, teeth, moved, lower, upper=True):
    """Each tooth's face of one set (the upper, or with `upper` false the
    lower) made rounder across (its sides drawn back by up to `CONVEX`, as
    a real crown curves round from its middle) and wider toward its biting
    edge (by up to `EDGE_WIDER` of its width there, so neighbours touch
    near the edge as real incisors do and the dark mouth no longer shows in
    triangles between their corners). The lower set's edge is its top, and
    it gets `LOWER_CONVEX` and `LOWER_EDGE_WIDER`. In place on `moved`;
    returns how many teeth."""
    piece = teeth_of(model, teeth)
    sizes = np.bincount(piece)
    gums = sizes.argmax()
    in_set = ~lower if upper else lower
    convex, edge_wider = (CONVEX, EDGE_WIDER) if upper else (LOWER_CONVEX, LOWER_EDGE_WIDER)
    done = 0
    for tooth in np.unique(piece):
        at = (piece == tooth) & in_set
        if tooth == gums or at.sum() != sizes[tooth]:
            continue
        index = np.nonzero(at)[0]
        xz = moved[at][:, [0, 2]]
        middle = xz.mean(axis=0)
        axes = np.linalg.svd(xz - middle, full_matrices=False)[2]
        across, depth = axes[0], axes[1]
        if depth @ middle < 0:
            depth = -depth
        side = (xz - middle) @ across
        half = max(np.abs(side).max(), 1e-6)
        front = (xz - middle) @ depth
        front_share = smooth(front / max(front.max(), 1e-6))
        y = moved[at, 1]
        low = (y - y.min()) / max(y.max() - y.min(), 1e-6)
        if not upper:
            low = 1.0 - low
        wider = 1.0 + edge_wider * (1.0 - smooth(low / 0.6))
        xz = middle + np.outer(side * wider, across) + np.outer(front, depth)
        xz -= np.outer(convex * (side / half) ** 2 * front_share, depth)
        # And down: drawn back toward the edge and the gum from the face's
        # middle height (`CURVE_DOWN`).
        if upper:
            xz -= np.outer(CURVE_DOWN * ((low - 0.5) / 0.5) ** 2 * front_share, depth)
        moved[index, 0] = xz[:, 0]
        moved[index, 2] = xz[:, 1]
        done += 1
    return done


def closed_bite(model, teeth, moved, lower):
    """Each upper tooth that ends above the lower teeth under it made
    longer, from its top, until it comes `BITE` below their highest
    corner (in place on `moved`); returns how many teeth. The upper set
    went up 3.5 mm and the lower down 1.6 mm, and only the crowns below
    the front gum line were lengthened, so the side teeth ended 1.4 to 1.7
    mm above the lower ones and a clenched face showed a dark slit between
    the rows, which read as a skeleton's grin beside Paul's Pain, whose
    rows meet."""
    piece = teeth_of(model, teeth)
    sizes = np.bincount(piece)
    gums = sizes.argmax()
    under = lower & (piece != gums)
    done = 0
    for tooth in np.unique(piece[~lower]):
        at = (piece == tooth) & ~lower
        if tooth == gums or at.sum() != sizes[tooth]:
            continue
        x = moved[at, 0]
        below = under & (moved[:, 0] > x.min()) & (moved[:, 0] < x.max())
        if not below.any():
            continue
        target = moved[below, 1].max() - BITE
        top, bottom = moved[at, 1].max(), moved[at, 1].min()
        y = moved[at, 1]
        moved[np.nonzero(at)[0], 1] = top - (top - y) * (top - target) / (top - bottom)
        done += 1
    return done


def even_edges(model, teeth, moved, lower):
    """Each upper tooth's edge set, from its top, to its place in the row
    above the middle pair's (`EDGE_STEPS`), in place on `moved`; returns
    how many teeth."""
    rows, piece = upper_rows(model, moved, lower)
    middle = [row[0] for row in rows.values() if row]
    if not middle:
        return 0
    edge = np.mean([moved[piece == tooth, 1].min() for tooth in middle]) - EDGE_DOWN
    done = 0
    for row in rows.values():
        for k, tooth in enumerate(row):
            at = piece == tooth
            target = edge + EDGE_STEPS[min(k, len(EDGE_STEPS) - 1)]
            top, bottom = moved[at, 1].max(), moved[at, 1].min()
            y = moved[at, 1]
            moved[np.nonzero(at)[0], 1] = top - (top - y) * (top - target) / (top - bottom)
            done += 1
    return done


def without_spots(rgb):
    """The enamel's painted dark marks lifted: MakeHuman paints each tooth
    dark where it touched its neighbours, and with the teeth moved those
    marks stood on their faces as dark slits (behind each canine). Each
    enamel texel is kept at least `SPOTS_KEPT` of the enamel round it
    (blurred over `SPOTS_BLUR` texels, gums and background left out)."""
    from scipy.ndimage import gaussian_filter
    value = rgb.max(axis=2)
    saturation = (value - rgb.min(axis=2)) / np.maximum(value, 1.0)
    enamel = ((value > 25) & (saturation < 0.35)).astype(np.float32)
    weight = gaussian_filter(enamel, SPOTS_BLUR)
    around = np.stack([gaussian_filter(rgb[..., k] * enamel, SPOTS_BLUR) for k in range(3)], axis=2)
    around /= np.maximum(weight, 1e-3)[..., None]
    lifted = np.maximum(rgb, SPOTS_KEPT * around)
    return np.where(enamel[..., None] > 0, evened(lifted, enamel > 0), rgb)


def evened(rgb, enamel):
    """Each enamel island of the map (one tooth, or a few) kept to within
    `SHADE_KEPT` of its brightest tenth."""
    from scipy.ndimage import label
    islands, count = label(enamel)
    value = rgb.max(axis=2)
    out = rgb.copy()
    for island in range(1, count + 1):
        inside = islands == island
        if inside.sum() < 50:
            continue
        bright = np.percentile(value[inside], 90)
        floor = SHADE_KEPT * bright
        texel = value[inside]
        scale = np.maximum(floor / np.maximum(texel, 1.0), 1.0)
        out[inside] = np.minimum(rgb[inside] * scale[:, None], 255.0)
    return out


def back_light(model, size=512):
    """The share of light each texel of the teeth keeps, by how far out
    from the middle its point is (`BACK_FROM`, over `BACK_OVER`) and, on
    the lower teeth, `LOWER_LIGHT` of that (and their own
    `LOWER_BACK_DARKEST` from `LOWER_BACK_FROM`): by its
    depth behind the front, each tooth's outer face and its sides took
    different shares, and the back teeth showed hard-edged grey patches.
    Texels no triangle covers take their neighbours' (they bleed into
    mips)."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == "Teeth")
    primitive = mesh["primitives"][0]
    points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    uvs = read(model, primitive["attributes"]["TEXCOORD_0"]).astype(np.float64) * size
    triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    # Each corner's distance out from the middle and its share carried by
    # the jaw (the lower teeth).
    jaw = jaw_share(model, "Teeth")
    # How far each corner is from its own tooth's biting edge (the gums,
    # the largest piece, far from any).
    piece = teeth_of(model, points)
    gums = np.bincount(piece).argmax()
    from_edge = np.ones(len(points))
    for tooth in np.unique(piece):
        at = piece == tooth
        if tooth == gums:
            continue
        y = points[at, 1]
        from_edge[at] = np.where(jaw[at] > 0.5, y.max() - y, y - y.min())
    values = np.stack([np.abs(points[:, 0]), jaw, tooth_sides(points, triangles), from_edge], axis=1)
    out = np.full((size, size, 4), -1.0)
    for a, b, c in triangles:
        ua, ub, uc = uvs[a], uvs[b], uvs[c]
        x0, y0 = np.floor(np.minimum(np.minimum(ua, ub), uc)).astype(int)
        x1, y1 = np.ceil(np.maximum(np.maximum(ua, ub), uc)).astype(int)
        x0, y0, x1, y1 = max(x0, 0), max(y0, 0), min(x1, size - 1), min(y1, size - 1)
        if x1 < x0 or y1 < y0:
            continue
        ys, xs = np.mgrid[y0:y1 + 1, x0:x1 + 1]
        p = np.stack([xs.ravel() + 0.5, ys.ravel() + 0.5], axis=1)
        d = (ub[1] - uc[1]) * (ua[0] - uc[0]) + (uc[0] - ub[0]) * (ua[1] - uc[1])
        if abs(d) < 1e-12:
            continue
        w0 = ((ub[1] - uc[1]) * (p[:, 0] - uc[0]) + (uc[0] - ub[0]) * (p[:, 1] - uc[1])) / d
        w1 = ((uc[1] - ua[1]) * (p[:, 0] - uc[0]) + (ua[0] - uc[0]) * (p[:, 1] - uc[1])) / d
        w2 = 1 - w0 - w1
        inside = (w0 >= -0.02) & (w1 >= -0.02) & (w2 >= -0.02)
        at = w0[:, None] * values[a] + w1[:, None] * values[b] + w2[:, None] * values[c]
        out[ys.ravel()[inside], xs.ravel()[inside]] = at[inside]
    have = out[..., 0] >= 0
    for _ in range(8):
        total = np.zeros_like(out)
        count = np.zeros(out.shape[:2])
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                total += np.roll(np.roll(np.where(have[..., None], out, 0.0), dy, 0), dx, 1)
                count += np.roll(np.roll(have, dy, 0), dx, 1)
        grow = ~have & (count > 0)
        out[grow] = total[grow] / count[grow][:, None]
        have |= grow
    out[~have] = 0.0
    jaw = np.clip(out[..., 1], 0.0, 1.0)
    back = 1.0 - (1.0 - BACK_DARKEST) * smooth((out[..., 0] - BACK_FROM) / BACK_OVER)
    lower_back = 1.0 - (1.0 - LOWER_BACK_DARKEST) * smooth((out[..., 0] - LOWER_BACK_FROM) / BACK_OVER)
    back = back + (lower_back - back) * jaw
    sides = 1.0 - (1.0 - GAP_DARKEST) * smooth((out[..., 2] - GAP_FROM) / (1.0 - GAP_FROM))
    clear = 1.0 - smooth(out[..., 3] / CLEAR_EDGE)
    warm = smooth((out[..., 3] - WARM_FROM) / WARM_OVER)
    return back * sides * (1.0 - (1.0 - LOWER_LIGHT) * jaw), clear, warm


def tooth_sides(points, triangles):
    """How far each corner lies toward its tooth's sides along the arch: 0
    in the tooth's middle, 1 at its side. A tooth is a connected piece of
    the mesh; its line along the arch is the longer way across its points
    seen from above (left-right on the front teeth, front-back on the
    back ones)."""
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components
    n = len(points)
    a = np.concatenate([triangles[:, 0], triangles[:, 1]])
    b = np.concatenate([triangles[:, 1], triangles[:, 2]])
    _, piece = connected_components(coo_matrix((np.ones(len(a)), (a, b)), shape=(n, n)), directed=False)
    out = np.zeros(n)
    for k in np.unique(piece):
        at = piece == k
        flat = points[at][:, [0, 2]]
        middle = flat.mean(axis=0)
        _, _, axes = np.linalg.svd(flat - middle, full_matrices=False)
        along = (flat - middle) @ axes[0]
        half = max(np.abs(along).max(), 1e-6)
        out[at] = np.abs(along) / half
    return out


def jaw_share(model, name):
    """How much of each corner of the mesh named `name` the jaw carries."""
    for index in model.mesh_nodes():
        node = model.json["nodes"][index]
        if node["name"] == name:
            primitive = model.json["meshes"][node["mesh"]]["primitives"][0]
            joints = read(model, primitive["attributes"]["JOINTS_0"])
            weights = read(model, primitive["attributes"]["WEIGHTS_0"]).astype(np.float64)
            skin = model.json["skins"][node["skin"]]
            names = [model.json["nodes"][j]["name"] for j in skin["joints"]]
            return (weights * (joints == names.index("Jaw"))).sum(axis=1)
    raise SystemExit(f"{PARTS} has no {name}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail while the base still has the old teeth")
    args = parser.parse_args()
    path = os.path.join(args.folder, PARTS)
    model = Glb(path)
    done = (armature(model).get("extras") or {}).get(MARK, 0)
    if args.check:
        if done != VERSION:
            print(f"{PARTS} has teeth version {done}, not {VERSION}")
        raise SystemExit(0 if done == VERSION else 1)
    if done:
        raise SystemExit(f"{PARTS} has teeth version {done}: build it again, then run this")
    teeth_primitive, teeth = part(model, "Teeth")
    lower = jaw_share(model, "Teeth") > 0.5
    moved = teeth.copy()
    crown = ~lower & (teeth[:, 1] < GUM)
    middle = 1.0 - smooth((np.abs(teeth[:, 0]) - MIDDLE_HALF) / MIDDLE_FADE)
    longer = LONGER + (MIDDLE_LONGER - LONGER) * middle
    side = smooth((np.abs(teeth[:, 0]) - SIDE_FROM) / SIDE_OVER)
    longer = longer + (SIDE_LONGER - longer) * side
    moved[crown, 1] = GUM - (GUM - teeth[crown, 1]) * longer[crown]
    moved[~lower, 1] -= DOWN
    narrower(model, teeth, moved, lower)
    rounded = round_edges(model, teeth, moved, lower)
    rounder_crowns(model, teeth, moved, lower)
    rounder_crowns(model, teeth, moved, lower, upper=False)
    moved[lower, 1] -= LOWER
    lower_back(model, teeth, moved, lower)
    closed = closed_bite(model, teeth, moved, lower)
    square_edges(model, teeth, moved, lower)
    evened_out = even_edges(model, teeth, moved, lower)
    forward = FORWARD * np.exp(-(teeth[:, 0] / FORWARD_SPREAD) ** 2)
    # Not into the skin over the upper gum.
    forward[~lower] *= 1.0 - smooth((teeth[~lower, 1] - (GUM + 0.002)) / 0.006)
    moved[:, 2] += forward
    out = np.abs(teeth[:, 0])
    moved[:, 0] += np.sign(teeth[:, 0]) * WIDER * smooth((out - WIDER_FROM) / WIDER_OVER)
    # The arch bent back toward the corners, so the side teeth turn away.
    bend = np.maximum(np.abs(moved[:, 0]) - ARCH_FROM, 0.0)
    moved[:, 2] -= ARCH_BEND * (bend / 0.01) ** 2
    arch_moved, arch_turned = arch_row(model, teeth, moved, lower)
    # `mouth.py` darkened the map by each texel's depth behind the teeth's
    # front, on the teeth as they were: moved, its shares fall across the
    # back teeth as a dark band with an edge. It is taken out again here
    # and the teeth darken by `back_light` alone.
    from mouth import depth_map, light_kept
    mouth_depth = depth_map(model, "Teeth", float(teeth[:, 2].max()))
    write_positions(model, teeth_primitive["attributes"]["POSITION"], moved)
    material = model.json["materials"][teeth_primitive["material"]]
    material["pbrMetallicRoughness"]["roughnessFactor"] = TEETH_ROUGHNESS
    texture = material["pbrMetallicRoughness"]["baseColorTexture"]["index"]
    image = model.json["images"][model.json["textures"][texture]["source"]]
    rgb = np.asarray(Image.open(io.BytesIO(model.view(image["bufferView"]))).convert("RGB"), dtype=np.float32)
    rgb = without_spots(rgb)
    rgb = rgb / np.maximum(light_kept(mouth_depth, (rgb.shape[1], rgb.shape[0])), 0.3)
    kept, clear, warm = back_light(model)
    kept, clear, warm = (np.asarray(Image.fromarray(np.clip(v * 255, 0, 255).astype(np.uint8)).resize(
        (rgb.shape[1], rgb.shape[0]), Image.BILINEAR), dtype=np.float32)[..., None] / 255.0
        for v in (kept, clear, warm))
    value = rgb.max(axis=2)
    saturation = (value - rgb.min(axis=2)) / np.maximum(value, 1.0)
    gum = np.asarray(Image.fromarray(((saturation >= 0.35) * 255).astype(np.uint8)).filter(
        ImageFilter.GaussianBlur(4)), dtype=np.float32)[..., None] / 255.0
    rgb = rgb * (kept + (1.0 - kept) * (1.0 - GUM_SHARE) * gum)
    # The biting edges a little see-through: cooler and greyer (no light
    # passes through in the engine's shading, so it is painted).
    rgb = rgb * (1.0 + (CLEAR_TINT - 1.0) * clear * (1.0 - gum))
    # And warmer toward the gum, where the enamel is thinner over the
    # dentine.
    rgb = rgb * (1.0 + (WARM_TINT - 1.0) * warm * (1.0 - gum))
    out = io.BytesIO()
    Image.fromarray(np.clip(rgb * ENAMEL_TINT + 0.5, 0, 255).astype(np.uint8)).save(out, "JPEG", quality=92)
    writer = Writer(model)
    image["bufferView"] = writer._view(out.getvalue())
    image["mimeType"] = "image/jpeg"
    writer.done()
    tongue_primitive, tongue = part(model, "Tongue")
    tongue_material = model.json["materials"][tongue_primitive["material"]]
    tongue_material.setdefault("pbrMetallicRoughness", {})["roughnessFactor"] = TONGUE_ROUGHNESS
    tongue_material["pbrMetallicRoughness"]["baseColorFactor"] = [*TONGUE_SHADE, 1.0]
    tongue_moved = tongue - np.array([0.0, LOWER + TONGUE_DOWN, TONGUE_BACK])
    tongue_moved[:, 2] += FORWARD * np.exp(-(tongue[:, 0] / FORWARD_SPREAD) ** 2) * 0.5
    write_positions(model, tongue_primitive["attributes"]["POSITION"], tongue_moved)
    edge = moved[~lower, 1].min()
    print(f"Teeth: upper edge {(teeth[~lower, 1].min() - edge) * 1000:.1f} mm lower, "
          f"{crown.sum()} crown corners {LONGER}x longer, {lower.sum()} lower corners and the tongue "
          f"{LOWER * 1000:.1f} mm down, the front {FORWARD * 1000:.1f} mm forward, {rounded} edges rounded, {closed} upper teeth brought down to the bite, "
          f"{evened_out} onto the smile's curve, faces onto one arch (moved up to "
          f"{arch_moved * 1000:.1f} mm, turned up to {arch_turned:.0f} degrees)")
    report = {}
    for _ in range(DIVISIONS):
        divide_mesh(model, "Teeth", lambda names, top, corners: np.ones(len(corners), dtype=bool), report)
    print(f"Teeth: divided {DIVISIONS} times to {report.get('triangles', [0, 0])[1]} triangles, "
          f"the surface moved at most {report.get('moved_mm', 0)} mm")
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(path)


if __name__ == "__main__":
    main()
