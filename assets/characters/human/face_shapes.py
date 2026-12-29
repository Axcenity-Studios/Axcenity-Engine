"""Makes the human base's expression shapes again, with the ones the build
left out (Paul, 2026-12-23: "Facial expressions need to be fixed", with
four pictures of today's faces and four reference sheets of 48 named
expressions).

The build (`build.py`, `face.py`) made 30 of the 48 standard face
controls from MakeHuman's expression units and left 13 with no shape at
all. Those were the ones the faces in Paul's reference sheets lean on
most: the inner brows drawn up (worry, sadness, fear, pleading), the
cheeks raised (every real smile, laughing, pain, disgust), the mouth
pulled to one side, the cheeks puffed and the jaw pushed forward. So a
"happy" face was a mouth pulled up under still eyes, a "sad" one a frown
under flat brows, and the squint, the only thing that narrowed the eyes,
dropped the upper lids: a laugh shut the eyes.

This step, in plain Python and NumPy, gives the body every shape again:

- **From MakeHuman's units**, as the build did (`face.CONTROLS`), and
  with the five units the build didn't use: the inner brows up
  (`Brow_Inward_*`), the outer brows up (part of `Brow_Raise_*`, so a
  raised brow lifts along its length and not only in its middle), the
  lips pressed (`Mouth_Press`), the lower lip pushed up and out
  (`Chin_Raise`) and the neck's cords drawn (`Neck_Tense`).
- **Made here**, for what MakeHuman has no unit for (`SCULPTED`): the
  lower lid raised along the eyeball (part of `Eye_Squint_*` and
  `Cheek_Raise_*`, so the eye narrows from below, as it does), the
  cheek pushed up and out under the eye (`Cheek_Raise_*`), the cheeks
  puffed (`Cheek_Puff`), the lips and the skin round them turned to one
  side (`Mouth_Left`, `Mouth_Right`), the jaw's skin pushed forward
  with the jaw (`Jaw_Forward`) and the furrow between the brows as they
  lower (part of `Brow_Lower_*`, version 9). Each is a smooth falloff round a place
  read from the body (the eye's joint and ball, the mouth's corner, the
  jaw's weights), mirrored for the other side. `Smile_Corner_*` (version
  11) is a corrective only the open smiles drive: the upper lip's edge
  brought down to meet the lower lip in a point at each corner.

Only the tongue's three controls stay without a shape (`UNMAPPED`): the
tongue has no unit and no bones of its own.

MakeHuman's units are read from the MPFB add-on's data folder
(`--data`, the folder with `3dobjs/base.obj` and `targets`; CC0), as
`build.py` reads them. Its corners are matched to the body's by place:
MakeHuman's base mesh at the masculine middle of its macro controls,
scaled to the build's 1.75 m, lies on the body's own corners to a tenth
of a millimetre on the head, and the match is checked on the smile the
build made (the step stops if one corner is more than 0.02 mm off).

The brows' and lashes' cards hang on the body's skin by MakeHuman's clothes
files; their shapes here are the body's shapes at the skin they hang on,
by a binding read from the shapes they already carry (`binding`).

It rewrites `HumanParts.glb` in place and puts the controls it made in
`Human.build.json` (`face.controls`, `face.unmapped`), which
`default_model.py` keeps in `Humanoid.glb`. The file is marked
(`extras.axcenity_face_shapes` on the armature):

    python face_shapes.py --data <MPFB data>    (about 20 s)
    python face_shapes.py --check                (fails when the files don't have this version's shapes)

Run it after `correctives.py` and before `default_model.py`. A second
run writes the same shapes again.
"""

import argparse
import gzip
import json
import os
import sys

import numpy as np
from scipy.spatial import cKDTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import face  # noqa: E402
from correctives import corner_normals, smooth  # noqa: E402
from glb import Glb  # noqa: E402
from refine import Writer, armature, read  # noqa: E402

PARTS = "HumanParts.glb"
DATA = "Human.build.json"
MARK = "axcenity_face_shapes"
VERSION = 15
BODY = "Body"
#: The face parts that carry the face's shapes (the teeth and the tongue
#: ride the head and jaw bones).
CARDS = ("Brows", "Lashes")
#: Cards whose face shapes follow the skin round them smoothly
#: (`smooth_binding`) rather than by the fitted binding: the brows, whose
#: fitted binding bent them at up to 1.5 mm from the skin's move, which
#: showed as kinks and a heavy bar in Sad, Worried and Fearful (Paul,
#: 2026-12-24). Version 2.
SMOOTH_CARDS = ("Brows",)

#: The controls made from MakeHuman's units: control -> [(unit, weight)],
#: the build's (`face.CONTROLS`) and more. `{side}` is left or right.
UNIT_CONTROLS = {
    "Brow_Inward_{Side}": [("eyebrows-{side}-inner-up", 1.3)],
    "Brow_Lower_{Side}": [("eyebrows-{side}-down", 1.0)],
    "Brow_Raise_{Side}": [("eyebrows-{side}-up", 0.75), ("eyebrows-{side}-extern-up", 0.55),
                          ("eyebrows-{side}-inner-up", 0.35)],
    # A little of MakeHuman's eye slit (version 7: 0.15, was 0.4): it drops
    # the upper lid, and every squinting smile looked tired or drunk (Paul,
    # 2026-12-24).
    "Eye_Squint_{Side}": [("eye-{side}-slit", 0.15)],
    # MakeHuman's wide-open eye at 1 opened the lids 8 % of the eye's width
    # past rest, where Paul's Surprised and Fearful open them 10 %
    # (2026-12-24). Taken to 1.8 (2026-12-25) so that Fearful and Terrified
    # at full show white above the iris as his do, it rolled the lid's edge
    # into a crumpled flap with the lashes on end (the coordinator): now half
    # of it, and the rest is the lid turned up round the eyeball
    # (`upper_lid_turn`, `SCULPTED`). The expressions' values and
    # `awake.OPEN` were scaled for the 1.8.
    "Eye_Wide_{Side}": [("eye-{side}-opened-up", 0.5)],
    "Mouth_Press": [("mouth-compression", 1.0)],
    "Chin_Raise": [("mouth-eversion", 1.0)],
    "Neck_Tense": [("neck-platysma", 1.0)],
    # The lips forward and parted in a round funnel (the speech thread,
    # 2026-12-24: SH, CH, J and R): half of MakeHuman's protrusion, which
    # at 1 drops the lower lip 15 mm, and a little of its pursing to round
    # the corners in.
    "Mouth_Funnel": [("mouth-protusion", 0.4), ("mouth-pursing", 0.35)],
    # The facial action units the rig had no move of their own for
    # (version 6, Paul's brief of 2026-12-24 to check it against FACS):
    # the outer brow alone (AU2) and the nostrils (AU38).
    "Brow_Outer_Raise_{Side}": [("eyebrows-{side}-extern-up", 1.0)],
    "Nostril_Flare_{Side}": [("nose-{side}-dilatation", 1.0)],
}
#: The build's controls this step makes again from a share of the build's
#: own units (`face_unit_control`) and a sculpted move (`SCULPTED`). The
#: smile: MakeHuman's corner puller alone took each corner 10.7 mm up and
#: only 5 mm out, to a point that turned straight up, with nothing in the
#: cheek (Paul, 2026-12-24, circling Happy, Excited and Laughing); a third
#: of it is kept and the rest is the corner drawn out, up and back with the
#: lips round it, and the cheek bulging over a fold from the nose's wing
#: (`smile`). Version 3.
REMADE = {"Mouth_Smile_{Side}": 0.35}
#: The build's controls this step keeps only on the skin the jaw doesn't
#: carry. MakeHuman's upper lip raise (`mouth-upward-retraction`) also
#: pulls the lower lip's middle 5 to 7 mm down, which bared the lower
#: teeth in every smile that showed the upper ones (the coordinator,
#: 2026-12-24, beside Paul's sheets: his Happy shows upper teeth only).
#: The lower lip's own control is `Lower_Lip_Lower`.
UPPER_ONLY = ("Upper_Lip_Raise", "Upper_Lip_Raise_Left", "Upper_Lip_Raise_Right")
#: How many rounds of averaging with their neighbours those moves get:
#: MakeHuman's raise folds the skin beside the mouth's corner into a short,
#: sharp crease (the coordinator, 2026-12-24, laying our Happy over Paul's:
#: his has a long, soft fold there and no crease).
UPPER_RELAX = 12
#: The share of MakeHuman's raise those controls keep (version 5): the
#: rest of their move is the smile's own upper lip (`smile_lips`, which
#: `Mouth_Smile_*` carried until version 4). In the smile it parted the
#: lips as soon as the corners moved, so a weak smile read as a slack, open
#: mouth (the coordinator beside Paul's references, 2026-12-24); in the
#: upper lip's raise it follows the corners (`anim::face_play`'s
#: `PARTING_LATER`), and a smile shows its teeth by how far the preset
#: raises the upper lip.
UPPER_UNIT = 0.5
#: What the build made and this step keeps as it was.
KEPT = [c for c in face.CONTROLS
        if c not in UPPER_ONLY
        and not any(c == k.format(Side=s) for k in list(UNIT_CONTROLS) + list(REMADE) for s in ("Left", "Right"))]

#: The controls made here and how much of each sculpted move they take:
#: control -> [(move, amount)].
SCULPTED = {
    "Eye_Squint_{Side}": [("lower_lid", 0.75)],
    "Cheek_Raise_{Side}": [("cheek", 1.0), ("lower_lid", 0.55)],
    "Brow_Lower_{Side}": [("brows_together", 1.0), ("brow_down", 1.0), ("brow_furrow", 1.0)],
    "Brow_Raise_{Side}": [("brow_up", 1.0)],
    "Brow_Inward_{Side}": [("brow_inner_up", 1.0)],
    "Cheek_Puff": [("puff", 1.0)],
    "Mouth_Left": [("mouth_side", 1.0)],
    "Mouth_Right": [("mouth_side", -1.0)],
    "Jaw_Forward": [("jaw_forward", 1.0)],
    "Mouth_Smile_{Side}": [("smile", 1.0)],
    "Upper_Lip_Raise_{Side}": [("smile_lips", 1.0)],
    "Upper_Lip_Raise": [("smile_lips_both", 1.0)],
    "Lip_Roll_Lower": [("lip_roll_lower", 1.0)],
    "Lip_Roll_Upper": [("lip_roll_upper", 1.0)],
    "Brow_Outer_Raise_{Side}": [("brow_outer_up", 1.0)],
    "Dimple_{Side}": [("dimple", 1.0)],
    "Lower_Lid_Raise_{Side}": [("lower_lid", 1.0)],
    "Eye_Wide_{Side}": [("upper_lid", 1.0)],
    "Upper_Lip_Thin": [("upper_thin", 1.0)],
    "Upper_Lip_Full": [("upper_full", 1.0), ("upper_evert", 1.0)],
    "Lower_Lip_Thin": [("lower_thin", 1.0)],
    "Lower_Lip_Full": [("lower_full", 1.0)],
    "Upper_Lip_Arc": [("upper_arc", 1.0)],
    "Lower_Lip_Arc": [("lower_arc", 1.0)],
    "Mouth_Wide": [("widen_both", 1.0)],
}
#: The standard controls nothing here makes.
UNMAPPED = ("Tongue_Out", "Tongue_Up", "Tongue_Down")

# The sculpted moves' sizes (metres, degrees).
#: How far the lower lid turns up round the eyeball's middle at 1.
LID_TURN = 13.0
#: The lower lid's reach from the eyeball's middle: all of it inside
#: `LID_NEAR`, none past `LID_FAR`.
LID_NEAR, LID_FAR = 0.0145, 0.0205
#: How far the upper lid turns up round the eyeball's middle at 1, on top
#: of MakeHuman's wide-open eye, and its reach (as `LID_NEAR`, `LID_FAR`).
#: The fade's middle is the lid crease's reach (about 24 mm, `eyes.py`
#: `lid_crease`), so the skin folds on the crease drawn in the normal map:
#: from 14.5 to 30 mm it folded 2 mm below it, two lines over the
#: wide-open eyes in the engine's sidelight (2026-12-25 capture).
UPPER_TURN = 26.0
UPPER_NEAR, UPPER_FAR = 0.0175, 0.031
#: The share of `UPPER_TURN` kept toward the eye's corners: all of it to
#: (`UPPER_ACROSS` - 1) x 12 mm either side of the ball's middle, none
#: past `UPPER_ACROSS` x 12 mm.
UPPER_ACROSS = 1.6
#: Rounds of averaging the turned lid gets with its neighbours: at 5 the
#: skin it bunched under the brow showed as a second crease above the
#: lid's own on one eye (2026-12-25 engine capture).
UPPER_LID_RELAX = 12
#: The lower lid's roll as it rises (version 8): the band of lid under the
#: lashes pushed out of the skin (metres), centred this far from the
#: eyeball's middle and this wide. The second model's blind check of our
#: smiles beside Paul's (2026-12-24): his lower lids are "raised and
#: puffed", ours flat.
LID_PUFF, LID_PUFF_AT, LID_PUFF_WIDTH = 0.002, 0.0155, 0.004
#: And the fold under that roll (metres in, how far from the eyeball's
#: middle, how wide): Paul's smiling lower lids push up in a soft curve with
#: a fold under them, where ours rose as a flat band (the coordinator
#: beside his Happy, 2026-12-25).
LID_FOLD, LID_FOLD_AT, LID_FOLD_WIDTH = 0.0012, 0.0185, 0.0015
#: How far the brow's inner end goes toward the nose as it lowers (in,
#: down), and the spread of that pull round it. Version 9: 2.2 mm in
#: (1.5), with the furrow below.
BROWS_TOGETHER, BROWS_SPREAD = np.array([-0.0022, -0.0004, 0.0]), 0.011
#: The furrow between the brows as they lower (AU4): an upright valley
#: from just inside the brow's inner end (in, lean out at the top, length,
#: depth, half-width, metres), the skin at the face's middle bulging beside
#: it and over the brow's head (out from the skin). Paul's Angry, Pain and
#: Disgusted photos: one or two deep furrows up from each inner brow with
#: soft skin between. The face's mesh there is a row of corners every
#: 7 mm across (the middle, 7 mm and 16 mm out) and 6 mm up, so the shape
#: can only make the valley on the 7 mm row; its sharp crease is left for
#: the planned wrinkle maps. 2.4 mm deep (1.8) beside the coordinator's look at Angry
#: and Pain (2026-12-28: too faint next to the photographs).
FURROW_IN, FURROW_LEAN, FURROW_LENGTH = 0.0022, 0.001, 0.024
FURROW_DEPTH, FURROW_WIDTH = 0.0024, 0.0035
FURROW_BULGE, FURROW_HEAD = 0.0013, 0.0007
#: How far below the top of the brow's inner end the furrow starts.
FURROW_BELOW = 0.003
#: The brows' own moves at 1 (metres): the whole brow up, the inner end
#: up (none at the outer end), and the brow down (forward a little, most
#: at the arch). MakeHuman's brow units move the brow's inner end 1.4 mm;
#: against Paul's sheets (2026-12-24) his Surprised brows went 4 mm up,
#: his Angry 4 mm down and his Sad inner ends 5 mm up past their outer ends
#: (the down move measured again once the cards kept their height: 3.4 mm,
#: with MakeHuman's own move on top).
BROW_UP, BROW_INNER_UP = 0.0032, 0.008
#: The outer end's drop as the inner end goes up (Paul's Sad, Worried,
#: Fearful and Grief: outer ends 1.5 mm down, inner ends 5 mm up).
BROW_OUTER_DOWN = 0.0018
#: The outer end's own raise (AU2, `Brow_Outer_Raise_*`): none at the
#: inner end, all of it at the tail.
BROW_OUTER_UP = 0.003
BROW_DOWN = np.array([0.0, -0.0034, 0.0006])
#: How far the brows' moves reach below the brow (into the upper lid,
#: none at the lid's edge) and above it (into the forehead), and past its
#: ends.
BROW_BELOW, BROW_ABOVE, BROW_PAST = 0.011, 0.03, 0.01
#: The cheek's lift (up, forward, out) at its middle, and its spread.
CHEEK_MOVE = np.array([0.0015, 0.013, 0.012])
CHEEK_SPREAD = 0.013
#: How far from the eyeball the cheek's lift fades in, and rounds of
#: averaging it gets.
CHEEK_FADE, CHEEK_RELAX = 0.016, 14
#: Where the cheek's middle is from the eye's joint: out, down.
CHEEK_AT = (0.004, -0.026)
#: The cheek's apple (version 5): a round swell out of the skin (metres)
#: on the cheekbone, where from the eye's joint (out, down) and how wide.
#: The lift alone moved the cheek up as one sheet, so from the front it
#: stayed flat, where Paul's cheeks lift into round apples. At 3.5 mm out
#: and none up they still read flat at sheet size (the coordinator: push
#: up as well as out, so the cheek crowds the lower lid): 6 mm out, 3 up,
#: and `Cheek_Raise_*` takes the lower lid all the squint's way up (0.8).
APPLE_OUT, APPLE_UP, APPLE_AT, APPLE_SPREAD = 0.012, 0.008, (0.002, -0.024), 0.02
#: The dimpler (AU14, `Dimple_*`): the corner drawn back, in and a little
#: up (metres), over `DIMPLE_SPREAD`, and a small dent into the skin
#: `DIMPLE_OUT` beside the corner, `DIMPLE_DEPTH` deep over `DIMPLE_WIDTH`.
DIMPLE_CORNER, DIMPLE_SPREAD = np.array([-0.0022, 0.0008, -0.0032]), 0.009
DIMPLE_OUT, DIMPLE_DEPTH, DIMPLE_WIDTH = 0.007, 0.003, 0.0045
#: `Mouth_Wide`'s own widening (version 8, 2026-12-25): MakeHuman's unit
#: draws the corner back more than out (3.1 mm out, 5.6 back), and laid
#: over Paul's Excited and Laughing our mouths widened 30 % where his widen
#: 43 %; the corner goes this much further (metres), over this reach.
WIDEN, WIDEN_SPREAD = np.array([0.0045, -0.0003, -0.0008]), 0.012
#: The puffed cheek's push out of the skin and its spread.
PUFF_MOVE, PUFF_SPREAD = 0.0065, 0.016
#: How far the mouth's middle goes sideways, and the spread of the turn
#: (across, up and down).
MOUTH_SIDE, MOUTH_ACROSS, MOUTH_UPDOWN = 0.0055, 0.024, 0.016
#: How far the jaw's skin goes forward.
JAW_FORWARD = 0.0045
#: The smiling corner's move (out, up, back) and the spread of it over the
#: lips and the skin round them. Version 5: 6.5 mm up (4): beside Paul's
#: Happy, Excited and Laughing the corners stayed nearly level with the
#: lower lip's middle, where his rise well above it (the coordinator,
#: 2026-12-24).
SMILE_CORNER, SMILE_SPREAD = np.array([0.0055, 0.0065, -0.0045]), 0.014
#: The cheek over the fold from the nose's wing past the mouth's corner:
#: its push out of the skin and up, how soon it starts beside the fold, and
#: how far it reaches into the cheek.
#: Version 5: 4.5 mm out (7): with the cheek's apple above it the 7 mm
#: bulge left a brown, stain-like band beside the corners of Excited and
#: Laughing (the coordinator, 2026-12-24) instead of a soft crease.
#: Version 9: 9.5 mm out, starting 6 mm beside the fold (7.5, 8), so the
#: fold reads as a shape at the whole face's distance and the wrinkle map
#: only sharpens it (the coordinator, 2026-12-26).
FOLD_OUT, FOLD_UP, FOLD_EDGE, FOLD_REACH = 0.0095, 0.003, 0.006, 0.03
#: The fold's line: from beside the nose's wing (its share of the corner's
#: distance from the middle, and its height over the corner) to below and
#: outside the corner (metres). On Paul's Happy it runs from beside the
#: nostril down and out, well outside the corner (7 mm at the corner's
#: height); ours ran 2 mm outside it and read as a moustache-shaped arc.
#: Version 12 (2026-12-28): from 26 mm over the corner (20) and to 18 mm
#: outside it (16). From 20 mm, once the smile had lifted the corner, the
#: fold left the nose's lower edge nearly level about 12 mm over the
#: corner and only then turned down, still a moustache; in the photographs
#: it runs diagonally from higher up the nose's wing to about 7 mm outside
#: the corner, as it now does.
FOLD_TOP, FOLD_BOTTOM = (0.69, 0.026), (0.018, -0.012)
#: The fold's own line drawn into the skin (metres), and how wide it is:
#: Paul's Happy has a clear fold from the nose's wing to past the corner,
#: and ours was a soft slope. 1.4 mm over 8 mm (2 over 6) since the
#: 2026-12-25 engine capture: under its high sun Excited's fold cast a
#: hard straight shadow from the nose's wing toward the corner. Version 9:
#: 2.2 mm over 5 mm, with the deeper bulge beside it.
FOLD_IN, FOLD_WIDTH = 0.0022, 0.005
#: Rounds of averaging the fold's line gets (version 13): drawn straight
#: into corners 3 to 4 mm apart it bent the cheek's faces at sharp angles,
#: and the nose's shadow across them came out kinked in the engine's
#: pictures (2026-12-28), most on the feminine body. The wrinkle map draws
#: the fine crease now.
FOLD_CREASE_RELAX = 4
#: The share of the fold's length from the nose's wing over which it
#: fades in: at a quarter it began halfway to the corner, a short patch
#: beside the mouth where Paul's runs from the nostril.
FOLD_START = 0.06
#: Rounds of averaging the fold's bulge gets with its neighbours: the
#: face's corners there are 3 to 4 mm apart, and unaveraged its top ended
#: in a hard-edged wedge. 28 (16), with the bulge 7.5 mm out (9), since
#: the 2026-12-25 engine capture: under its high sun the bulge's top edge
#: cast a hard straight shadow from the nose's wing to Excited's corner.
#: 18 since version 9, with the bulge 9.5 mm out.
FOLD_RELAX = 18
#: The upper lip thinning as it stretches: how far its edge on the teeth
#: goes up and back toward its top (none at the top), and how tall it is.
LIP_THIN, LIP_HEIGHT = np.array([0.0, 0.002, 0.0]), 0.014
#: The lower lip's middle lifted over the lower teeth, so that a smile shows
#: the upper ones (none at the lip's foot), and the lip's height. Version
#: 5: back 1 mm (forward 1): ours hung thick and forward and jutted in
#: side view, where Paul's thins and draws back against the teeth.
LOWER_LIFT, LOWER_HEIGHT = np.array([0.0, 0.0015, -0.001]), 0.012
#: The lower lip as a wide U (`lower_arc`, version 8): the controls that
#: lift the mouth's corners, and the power of the share of the way out to
#: the corner by which the lower lip goes up with them. Each of these drew
#: the lower lip up in nearly straight lines from the corners to its
#: middle, so every smile and open smile made a V (Paul, 2026-12-24: "very
#: rarely does anybody make that expression"); in Paul's Happy, Excited
#: and Laughing the lip's edge drops steeply just inside the corners and
#: runs nearly level under the front teeth: a quarter of the way in, it is
#: 78 to 87 % as deep as at the middle (a V is 50 %, ours were 61 to 69),
#: and an eighth of the way in about half. The lip stays level out to
#: `ARC_FROM` of the way to the corner and rises from there (a smoothstep),
#: which gives both.
ARC_CONTROLS = ("Mouth_Smile_{Side}", "Lip_Corner_Pull_{Side}", "Mouth_Wide")
ARC_FROM = 0.45
#: How far below the corner it reaches (all of it there, fading over 8 mm
#: below), and how much of the jaw's weight marks the lower lip.
ARC_DEPTH, ARC_FADE = 0.014, 0.008
ARC_JAW = 0.3
#: The controls whose moves hold the corner's skin together (`seal_corners`),
#: how much, how far round the corner it is held whole and over how much
#: further it fades (metres). Held whole near the corner, the opening ends
#: there round, as Paul's does; a plain fade from the corner itself closed
#: the opening as the square of the distance, into a long thin point.
SEALED = ("Mouth_Smile_Left", "Mouth_Smile_Right", "Lip_Corner_Pull_Left", "Lip_Corner_Pull_Right",
          "Mouth_Wide", "Upper_Lip_Raise", "Upper_Lip_Raise_Left", "Upper_Lip_Raise_Right",
          "Upper_Lip_Arc", "Lower_Lip_Arc", "Lower_Lip_Lower", "Upper_Lip_Thin", "Lower_Lip_Thin",
          "Smile_Fold_Left", "Smile_Fold_Right", "Mouth_Open", "Jaw_Open")
SEAL, SEAL_HELD, SEAL_REACH = 1.0, 0.003, 0.004
#: Where the lips' seam ends (the mouth's corner as seen), from the smile's
#: most moved corner (metres): that is skin 4.6 mm outside it.
LIP_CORNER = np.array([-0.0046, -0.0014, -0.0005])
#: The jaw's skin weights fall from 0.89 at the lower lip's middle to 0.7
#: a quarter of the way in and 0.2 at the corner, so the open mouth's lower
#: lip dropped in a V as well. `Jaw_Open` gets a shape (beside its bone)
#: that drops the lower lip as if its weight held at `JAW_LIP` out to
#: `JAW_ARC[0]` of the way to the corner, falling to none at
#: `JAW_ARC[1]`, for the profile's jaw turn (`JAW_DEGREES`), and how far
#: below the corner that reaches (all of it there, fading over 10 mm).
JAW_LIP, JAW_ARC, JAW_DEGREES = 0.86, (0.58, 0.78), 25.0
JAW_DEPTH, JAW_FADE = 0.02, 0.01
#: `Smile_Corner_*` (version 11), a corrective only the open smiles drive
#: (Laughing at 1, Excited at 0.7): the upper lip's edge brought down
#: `DROP` from 3 mm in from the corner, fading over `DROP_REACH` past that,
#: so it comes down into the corner; the corner itself, and the lips
#: within `DROP_CORNER` of it, `DROP_AT` of that (all of it pushed the
#: lower lip by the corner down into a step, seen from three quarters);
#: the cheek beside the corner fading over `DROP_OUTSIDE` (4 mm folded the
#: skin there over itself); and the lower lip's edge lifted `LIFT`,
#: growing over the first `LIFT_IN` from the corner and fading over
#: `LIFT_REACH` past `LIFT_FROM` (lifted only over the last 6 mm, it
#: pinched up into a notch). Laughing's upper edge rose 2.4 mm toward its
#: corners over its middle (Paul's photograph about 1) and the opening
#: ended in a round dark end; now the gap between the lips' edges is 14,
#: 9, 5 and 3 mm at 15, 10, 5 and 2 mm from the corner (the photograph
#: 16, 13, 8 and 3.5 by face landmarks; the coordinator, 2026-12-28).
#: Closer than 2 mm the mesh has only the lips' insides left to move, and
#: lifting the lower one there crossed it into the upper one. Version 10
#: held the corners together in `Jaw_Open` and `Mouth_Open` themselves,
#: which squared off the top corners of the mouths that open round
#: (Yawning, Screaming, Surprised, Shocked, Panting); a first version of
#: this one took the jaw's drop off the lower lip's sides, which made it a
#: V with straight sides. Version 14 lifts the lower lip's edge more and
#: further in (5 mm, from 5 mm, fading over 14 mm; it was 2 mm from 4 mm
#: over 11 mm): in the engine's pictures the lower row's side teeth stood
#: up in Laughing's and Excited's corners, where the photographs show the
#: lower lip over them (the coordinator, 2026-12-29). Lifted more (6.5 to
#: 8 mm) the lower lip turned into a V. Version 15 takes that lift back
#: (it was the V: the lower lip rose in a straight line from its middle to
#: the corners, 11, 41, 56, 71 and 87 % of the corner's rise at 25, 50, 62,
#: 75 and 88 % of the way out) and lowers the lower lip's edge instead
#: round `LEVEL_AT` of the way out (`LEVEL_DROP`, as wide as `LEVEL_WIDE`,
#: none at the corner), the middle raised `LEVEL_MID`, over the lip and the
#: skin `LEVEL_DEPTH` below the corner, fading over `LEVEL_FADE`: 1, 18,
#: 31, 50 and 73 %, a wide U like the photograph's 4, 16, 30, 45 and 70
#: (traced by hand). The side teeth that stood up in the corners are hidden
#: by the open smiles' presets opening the jaw less and lowering the lower
#: lip instead, as the photographs do (their lower teeth sit just under
#: the upper ones); the coordinator, 2026-12-29.
DROP, DROP_AT, DROP_REACH, DROP_CORNER, DROP_OUTSIDE = 0.003, 0.5, 0.012, 0.008, 0.012
LIFT, LIFT_IN, LIFT_FROM, LIFT_REACH = 0.002, 0.004, 0.004, 0.011
LEVEL_DROP, LEVEL_AT, LEVEL_WIDE, LEVEL_MID = 0.0025, 0.6, 0.25, 0.001
LEVEL_DEPTH, LEVEL_FADE = 0.012, 0.008
#: The whole upper lip and the skin over it to the nose lifted with the
#: smile (Paul's Happy: the upper lip's top 3.4 mm up, measured on his
#: sheet against his neutral), and how high above the corners it fades out.
UPPER_LIFT, UPPER_FADE = np.array([0.0, 0.0075, 0.0]), 0.022
#: The upper lip's middle lifted a little more (its edge dipped there over
#: the front teeth, where Paul's runs in one smooth curve), and how wide.
MIDDLE_LIFT, MIDDLE_WIDTH = 0.002, 0.008

#: The controls Paul asked to place by hand (version 8, 2026-12-24),
#: which the shapes are fitted to his references with. The lips' red
#: parts' heights (from the seam: the upper lip up, the lower lip down),
#: over which their edges move against their borders, which stay.
UPPER_RED, LOWER_RED = 0.009, 0.011
#: Thinning: the edge toward the border and back into the mouth; at the
#: middle only `THIN_MIDDLE` of it, so the upper lip keeps its bow.
UPPER_THIN = np.array([0.0, 0.002, -0.0015])
#: The lower lip thins the other way: its foot (the border with the chin's
#: skin) drawn up toward its edge, which stays on the teeth, the skin under
#: it following less over `LOWER_THIN_FADE`.
LOWER_THIN, LOWER_THIN_FADE = np.array([0.0, 0.002, 0.0]), 0.008
THIN_MIDDLE = 0.5
#: Filling out: the edge away from the border and forward, rolled out
#: (the upper one only 0.5 mm down: turned out as well, more covered the
#: teeth in the smiles).
UPPER_FULL, LOWER_FULL = np.array([0.0, -0.0005, 0.0015]), np.array([0.0, 0.0015, 0.0015])
#: The upper lip's arc: the whole lip up most toward the corners (full
#: from `UPPER_ARC_AT` of the way out), and the lower lip's: the whole lip
#: down, level out to `LOWER_ARC_FROM` of the way to the corner, rising
#: to none at it (metres), fading into the chin below.
UPPER_ARC, UPPER_ARC_AT = 0.0025, 0.75
LOWER_ARC, LOWER_ARC_FROM = np.array([0.0, -0.003, -0.0005]), 0.45

#: The lips rolled in for speech (F and V, M, B and P): each lip turned
#: round a left-right line at its foot (the lower lip's fold over the chin,
#: the upper lip's under the nose: from the mouth's corner, up, forward),
#: most at its edge and none at that line, by these degrees, and kept this
#: far in front of the teeth.
LOWER_ROLL_AT, LOWER_ROLL = (-0.016, 0.004), 26.0
UPPER_ROLL_AT, UPPER_ROLL = (0.013, 0.010), 20.0
#: The upper lip turned out round the same line (degrees), part of
#: Upper_Lip_Full: stretched over the teeth in a smile its red faced down
#: and showed as a thin line, where Paul's keeps an even band to the corners.
UPPER_EVERT = 16.0
ROLL_CLEAR = 0.0008
#: Rounds of holding the lips off the teeth and averaging them, and the
#: averaging's rounds each time.
ROLL_ROUNDS, ROLL_RELAX = 4, 3
#: With the lower lip rolled in: its edge up, and the upper lip up off the
#: upper teeth (at its edge, metres).
ROLL_LOWER_UP, ROLL_UPPER_OFF = 0.0018, 0.0035
#: The broad smile's fold: the face as Happy makes it at 1 (`SMILE_MIX`)
#: smoothed round the mouth's corner, where its own shapes together dent
#: the skin beside the corner with a hard edge (the coordinator,
#: 2026-12-24: "a small torn dent, not a fold"). `Smile_Fold_*` is the
#: difference, so it plays only where a smile drives it. Where the
#: smoothing is whole (from the corner: out, up) and how far: all of it
#: within the first reach, none past the second; rounds of smoothing.
SMILE_MIX = {"Mouth_Smile_Left": 1.0, "Upper_Lip_Raise": 1.0, "Cheek_Raise_Left": 1.0, "Chin_Raise": 0.15}
SMILE_FOLD_AT, SMILE_FOLD_NEAR, SMILE_FOLD_FAR = (0.006, 0.0), 0.008, 0.016
SMILE_FOLD_ROUNDS = 18
#: How far into the lips from their corner the smoothing reaches.
SMILE_FOLD_LIPS = 0.006
#: Each round's steps toward the neighbours' mean.
SMILE_FOLD_STEPS = (0.5,)

RACES = face.RACES
SIDES = (("left", "Left", 1.0), ("right", "Right", -1.0))
#: The most a corner may be off between this step's reading of the build's
#: own smile and the smile in the file (metres).
MATCH = 2e-5
#: How strongly a card corner's shares are held to sum to 1 (as a move of
#: this many metres).
SUM = 0.01


# ---------------------------------------------------------------- MakeHuman


class MakeHuman:
    """MakeHuman's base mesh at the build's body and its expression units,
    in glTF's axes (Y up, +Z front, +X the body's left) and the body's
    metres, matched to the body's corners."""

    def __init__(self, data, body_points, scale):
        self.data = data
        base, skin, group = [], set(), None
        with open(os.path.join(data, "3dobjs", "base.obj"), encoding="utf-8") as f:
            for line in f:
                if line.startswith("v "):
                    base.append([float(w) for w in line.split()[1:4]])
                elif line.startswith("g "):
                    group = line.split()[1]
                elif line.startswith("f ") and group == "body":
                    skin.update(int(w.split("/")[0]) - 1 for w in line.split()[1:])
        self.base = np.array(base)
        # The skin's corners only (the base mesh also holds helpers: tights,
        # a skirt, hair, the joint cubes).
        self.skin = np.array(sorted(skin))
        # The masculine middle of the macro controls, as `build.py` makes it
        # (MPFB's defaults otherwise: the ethnicities in equal thirds).
        rest = self.base.copy()
        for race in RACES:
            rest += self.target(f"macrodetails/{race}-male-young") / len(RACES)
        rest += self.target("macrodetails/universal-male-young-averagemuscle-averageweight")
        self.scale = scale * 0.1
        found = self.match(rest[self.skin] * self.scale, body_points)
        self.corner = np.where(found >= 0, self.skin[np.maximum(found, 0)], -1)
        self.units = {}

    def target(self, name):
        """A target's moves of the base mesh's corners (MakeHuman's
        decimetres, Y up, +Z front)."""
        out = np.zeros_like(self.base)
        with gzip.open(os.path.join(self.data, "targets", name + ".target.gz"), "rt", encoding="utf-8",
                       errors="replace") as f:
            for line in f:
                words = line.split()
                if len(words) == 4 and not line.startswith("#"):
                    out[int(words[0])] = [float(w) for w in words[1:]]
        return out

    @staticmethod
    def match(theirs, points):
        """Each body corner's MakeHuman corner (-1 where none is near: the
        hands' and toes' divided skin, which no face unit moves): the two
        are put on each other by their heads' middles and spans, then
        corner by corner."""
        head = points[:, 1] > points[:, 1].max() - 0.33
        mine = theirs[theirs[:, 1] > theirs[:, 1].max() - 0.33]
        offset = np.median(points[head], axis=0) - np.median(mine, axis=0)
        corner = np.full(len(points), -1)
        for _ in range(4):
            near, gap = nearest(theirs + offset, points[head])
            a, b = theirs[near] + offset, points[head]
            offset += np.median(b - a, axis=0)
        near, gap = nearest(theirs + offset, points)
        corner[gap < 0.002] = near[gap < 0.002]
        return corner

    def unit(self, name):
        """A unit's moves of each body corner (the ethnicities' mean)."""
        if name not in self.units:
            moves = sum(self.target(f"expression/units/{race}/{name}") for race in RACES) / len(RACES)
            out = np.zeros((len(self.corner), 3))
            found = self.corner >= 0
            out[found] = moves[self.corner[found]] * self.scale
            self.units[name] = out
        return self.units[name]


def nearest(points, queries, chunk=2048):
    """(index of the nearest of `points`, distance) for each query."""
    order = np.argsort(points[:, 1])
    ys = points[order, 1]
    index = np.zeros(len(queries), dtype=np.int64)
    gap = np.full(len(queries), np.inf)
    for start in range(0, len(queries), chunk):
        q = queries[start:start + chunk]
        lo = np.searchsorted(ys, q[:, 1].min() - 0.01)
        hi = np.searchsorted(ys, q[:, 1].max() + 0.01)
        cand = points[order[lo:hi]]
        if not len(cand):
            continue
        d = ((q[:, None, :] - cand[None, :, :]) ** 2).sum(axis=2)
        k = d.argmin(axis=1)
        index[start:start + chunk] = order[lo:hi][k]
        gap[start:start + chunk] = np.sqrt(d[np.arange(len(q)), k])
    return index, gap


# ---------------------------------------------------------------- the body


class Body:
    def __init__(self, model, data):
        self.model = model
        mesh = next(m for m in model.json["meshes"] if m.get("name") == BODY)
        self.mesh = mesh
        primitive = mesh["primitives"][0]
        attributes = primitive["attributes"]
        self.rest = read(model, attributes["POSITION"]).astype(np.float64)
        self.normals = read(model, attributes["NORMAL"]).astype(np.float64)
        self.triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
        joints = read(model, attributes["JOINTS_0"]).astype(np.int64)
        weights = read(model, attributes["WEIGHTS_0"]).astype(np.float64)
        names = model.joint_names()
        jaw = names.index("Jaw")
        self.jaw = (weights * (joints == jaw)).sum(axis=1)
        _, first, welded = np.unique(np.round(self.rest / 1e-6).astype(np.int64), axis=0,
                                     return_index=True, return_inverse=True)
        self.welded, self.places = welded.ravel(), len(first)
        self.shapes = {name: read(model, target["POSITION"]).astype(np.float64)
                       for name, target in zip(mesh["extras"]["targetNames"], primitive["targets"])}
        self.joints = data["joints"]

    def joint(self, name):
        return np.array(self.joints[name][:3] if isinstance(self.joints[name][0], (int, float))
                        else self.joints[name][0])

    def mirror(self, moves):
        """`moves` made for the left side, made for the right."""
        near, gap = nearest(self.rest, self.rest * [-1.0, 1.0, 1.0])
        out = moves[near] * [-1.0, 1.0, 1.0]
        out[gap > 1e-4] = 0.0
        return out

    def turns(self, moves):
        """The normals' change under `moves`."""
        before = corner_normals(self.rest, self.triangles, self.welded, self.places)
        after = corner_normals(self.rest + moves, self.triangles, self.welded, self.places)
        turns = after - before
        reached = np.zeros(len(self.rest), dtype=bool)
        reached[self.triangles[np.any(moves[self.triangles] != 0.0, axis=(1, 2))].ravel()] = True
        turns[~reached] = 0.0
        return turns


def turn_about(points, centre, axis, degrees):
    """`points` turned round `axis` through `centre` (each by its own angle
    in `degrees`), less the points: their moves."""
    a = np.radians(degrees)[:, None]
    p = points - centre
    k = axis / np.linalg.norm(axis)
    turned = p * np.cos(a) + np.cross(k, p) * np.sin(a) + k * (p @ k)[:, None] * (1 - np.cos(a))
    return turned - p


def eyeball(model, side):
    """The eyeball's middle and radius on `side` (+1 the left), from the
    eyes' mesh: the middle of its box and its corners' median reach."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == "Eyes")
    points = read(model, mesh["primitives"][0]["attributes"]["POSITION"]).astype(np.float64)
    points = points[points[:, 0] * side > 0]
    middle = (points.max(axis=0) + points.min(axis=0)) / 2
    return middle, float(np.median(np.linalg.norm(points - middle, axis=1)))


X = np.array([1.0, 0.0, 0.0])


def upper_lid_turn(points, eye, radius):
    """How far (degrees) each of `points` turns up round the left eyeball's
    left-right line as the upper lid opens wide (`UPPER_TURN` at 1): the
    skin above the eye's middle and in front of it, all of it to
    `UPPER_NEAR` from the ball's middle, fading out to `UPPER_FAR` (the lid
    crease). Made here since 2026-12-25: MakeHuman's wide-open eye taken
    far enough to show white above the iris rolled the lid's edge into a
    crumpled flap (the coordinator, on Fearful and Terrified)."""
    above = smooth((points[:, 1] - eye[1] + 0.0005) / 0.004)
    front = smooth((points[:, 2] - eye[2]) / 0.004)
    reach = np.linalg.norm(points - eye, axis=1)
    inside = smooth((UPPER_FAR - reach) / (UPPER_FAR - UPPER_NEAR))
    across = smooth(UPPER_ACROSS - np.abs(points[:, 0] - eye[0]) / 0.012)
    left = smooth(points[:, 0] / 0.006)
    # By arc length: a turn about the ball's left-right line moves the
    # lid's ends (nearer that line, as the ball curves back) less than its
    # middle.
    rho = np.hypot(points[:, 1] - eye[1], points[:, 2] - eye[2])
    even = np.clip(radius / np.maximum(rho, 1e-6), 1.0, 2.0)
    return UPPER_TURN * above * front * inside * across * left * even


def lash_roots(primitive, model, points, skin):
    """Each lash corner's root: the corner of its strip, across the lid
    from it (within 0.8 mm along the lid), nearest the skin. Moved by the
    skin under each corner, a lash's tip (over skin higher up the lid)
    went up less than its root, and the lashes stood on end as the lid
    opened wide; moved by their roots' skin, they keep their angle."""
    triangles = read(model, primitive["indices"]).reshape(-1, 3)
    strip = np.arange(len(points))
    def find(a):
        while strip[a] != a:
            strip[a] = strip[strip[a]]
            a = strip[a]
        return a
    for a, b, c in triangles:
        for u, v in ((a, b), (b, c)):
            ru, rv = find(u), find(v)
            if ru != rv:
                strip[ru] = rv
    strip = np.array([find(a) for a in range(len(points))])
    _, gap = nearest(skin, points)
    out = np.arange(len(points))
    for k in range(len(points)):
        across = np.flatnonzero((strip == strip[k]) & (np.abs(points[:, 0] - points[k, 0]) < 0.0008))
        out[k] = across[np.argmin(gap[across])]
    return out


def sculpted(body, human, model):
    """The moves `SCULPTED` uses, each made for the left side (or the
    whole face): {move: corner moves}."""
    rest = body.rest
    out = {}
    eye, radius = eyeball(model, 1.0)
    reach = np.linalg.norm(rest - eye, axis=1)
    # The lower lid: the skin below the eye's middle and in front of it,
    # turned up round the eyeball's left-right line so it slides over the
    # ball (a lid moved straight up would sink into it). All of it to
    # `LID_NEAR`, fading out to `LID_FAR` (into the cheek); none above the
    # eye's middle or behind its front half; less toward the corners.
    below = smooth((eye[1] + 0.0005 - rest[:, 1]) / 0.004)
    front = smooth((rest[:, 2] - eye[2]) / 0.004)
    inside = smooth((LID_FAR - reach) / (LID_FAR - LID_NEAR))
    corners = smooth(1.15 - np.abs(rest[:, 0] - eye[0]) / 0.014)
    left = smooth(rest[:, 0] / 0.006)
    amount = below * front * inside * corners * left
    out["lower_lid"] = turn_about(rest, eye, np.array([1.0, 0.0, 0.0]), -LID_TURN * amount)
    roll = below * front * corners * left * np.exp(-((reach - LID_PUFF_AT) / LID_PUFF_WIDTH) ** 2)
    fold = below * front * corners * left * np.exp(-((reach - LID_FOLD_AT) / LID_FOLD_WIDTH) ** 2)
    out["lower_lid"] += relaxed(body, (LID_PUFF * roll - LID_FOLD * fold)[:, None] * body.normals, 3)
    out["upper_lid"] = relaxed(body, turn_about(rest, eye, X, -upper_lid_turn(rest, eye, radius)), UPPER_LID_RELAX)
    # The cheek: up, forward and a little out round its middle below the
    # outer eye, fading out above the mouth's corner and into the lid.
    corner = rest[np.linalg.norm(face_unit_control(human, "Mouth_Smile_Left", rest), axis=1).argmax()]
    middle = np.array([eye[0] + CHEEK_AT[0], eye[1] + CHEEK_AT[1], 0.0])
    across = np.linalg.norm((rest - middle)[:, :2], axis=1)
    facing = smooth((rest[:, 2] - (corner[2] - 0.03)) / 0.02)
    lift = np.exp(-(across / CHEEK_SPREAD) ** 2) * facing * left
    lift *= smooth((rest[:, 1] - (corner[1] - 0.006)) / 0.02)
    # Faded in over `CHEEK_FADE` from the eyeball (over 6 mm, the cheek
    # pushed forward past the lid in a small sharp step under the eye, seen
    # from the side: the coordinator, 2026-12-24) and averaged with its
    # neighbours.
    lift *= smooth((reach - radius) / CHEEK_FADE)
    apple_at = np.array([eye[0] + APPLE_AT[0], eye[1] + APPLE_AT[1]])
    apple = np.exp(-(np.linalg.norm(rest[:, :2] - apple_at, axis=1) / APPLE_SPREAD) ** 2) * facing * left
    apple *= smooth((reach - radius) / CHEEK_FADE)
    swell = (APPLE_OUT * apple)[:, None] * body.normals + (APPLE_UP * apple)[:, None] * np.array([0.0, 1.0, 0.0])
    out["cheek"] = relaxed(body, lift[:, None] * CHEEK_MOVE + swell, CHEEK_RELAX)
    # The puffed cheek: out of the skin between the mouth's corner and the
    # jaw's corner, both sides at once.
    puff_at = np.array([abs(corner[0]) + 0.02, corner[1] + 0.003])
    side_x = np.abs(rest[:, 0])
    spread = np.hypot(side_x - puff_at[0], rest[:, 1] - puff_at[1])
    puff = np.exp(-(spread / PUFF_SPREAD) ** 2) * smooth((rest[:, 2] - (corner[2] - 0.05)) / 0.02)
    puff *= smooth((side_x - 0.004) / 0.012)
    out["puff"] = (PUFF_MOVE * puff)[:, None] * body.normals
    # The mouth to the body's left: the lips and the skin round them turned
    # round an upright line through the head, so they slide over the face.
    mouth_y = corner[1]
    head = np.array([0.0, mouth_y, corner[2] - 0.09])
    weight = np.exp(-(rest[:, 0] / MOUTH_ACROSS) ** 2 - ((rest[:, 1] - mouth_y) / MOUTH_UPDOWN) ** 2)
    weight *= smooth((rest[:, 2] - (corner[2] - 0.035)) / 0.02)
    degrees = np.degrees(MOUTH_SIDE / (corner[2] + 0.005 - head[2])) * weight
    out["mouth_side"] = turn_about(rest, head, np.array([0.0, 1.0, 0.0]), degrees)
    # The brows drawn together as they lower (MakeHuman's lowered brow
    # moves straight down): the inner end and the skin between the brows
    # toward the nose, fading out to nothing at the middle of the face and
    # above the eye.
    inner = rest[np.linalg.norm(human.unit("eyebrows-left-down"), axis=1).argmax()]
    spread = np.linalg.norm((rest - inner)[:, :2], axis=1)
    together = np.exp(-(spread / BROWS_SPREAD) ** 2) * smooth(rest[:, 0] / 0.008)
    together *= smooth((rest[:, 1] - (eye[1] + 0.006)) / 0.006) * front
    out["brows_together"] = together[:, None] * BROWS_TOGETHER
    # The brows: the skin under the left brow and round it, most along the
    # brow's own line, fading into the upper lid below it (none at the
    # lid's edge), into the forehead above and past its ends.
    brows = next(m for m in model.json["meshes"] if m.get("name") == "Brows")
    cards = read(model, brows["primitives"][0]["attributes"]["POSITION"]).astype(np.float64)
    cards = cards[cards[:, 0] > 0]
    brow_in, brow_out = cards[:, 0].min(), cards[:, 0].max()
    line = np.polyfit(cards[:, 0], cards[:, 1], 2)
    brow_y = np.polyval(line, np.clip(rest[:, 0], brow_in, brow_out))
    # All of the skin under the cards (the brow's height) moves alike, so
    # it stays under them.
    height = cards[:, 1] - np.polyval(line, cards[:, 0])
    up_down = rest[:, 1] - brow_y
    below_card, above_card = np.minimum(up_down - height.min(), 0.0), np.maximum(up_down - height.max(), 0.0)
    vertical = (1.0 - smooth(-below_card / BROW_BELOW)) * (1.0 - smooth(above_card / BROW_ABOVE))
    past = np.maximum(brow_in - rest[:, 0], 0.0) + np.maximum(rest[:, 0] - brow_out, 0.0)
    region = vertical * (1.0 - smooth(past / BROW_PAST)) * front * left
    region *= smooth((rest[:, 1] - (eye[1] + 0.004)) / 0.004)
    toward_inner = 1.0 - np.clip((rest[:, 0] - brow_in) / (brow_out - brow_in), 0.0, 1.0)
    out["brow_up"] = (BROW_UP * region)[:, None] * np.array([0.0, 1.0, 0.0])
    out["brow_outer_up"] = (BROW_OUTER_UP * region * (1.0 - toward_inner) ** 1.5)[:, None] * np.array([0.0, 1.0, 0.0])
    tilt = BROW_INNER_UP * toward_inner ** 2.0 - BROW_OUTER_DOWN * (1.0 - toward_inner) ** 2.0
    out["brow_inner_up"] = (tilt * region)[:, None] * np.array([0.0, 1.0, 0.0])
    # Down most at the arch, so the brow flattens as it lowers, and least
    # at the inner end, which MakeHuman's own unit already takes down (Paul's
    # Angry, Confused and Frustrated brows: nearly straight, inner ends 1 mm
    # higher than ours were).
    arch = 4.0 * toward_inner * (1.0 - toward_inner)
    out["brow_down"] = (region * (0.95 + 0.4 * arch - 0.3 * toward_inner ** 2))[:, None] * BROW_DOWN
    # The furrow above the brow's inner end, and the skin bunched beside
    # it: toward the face's middle (half of it from each side there, where
    # `left` would give none) and over the brow's head.
    inner_top = cards[cards[:, 0] < brow_in + 0.003][:, 1].max()
    start = np.array([brow_in - FURROW_IN, inner_top - FURROW_BELOW])
    up = np.array([FURROW_LEAN, FURROW_LENGTH]) / np.hypot(FURROW_LEAN, FURROW_LENGTH)
    offset = rest[:, :2] - start
    t = offset @ up / FURROW_LENGTH
    across = offset @ np.array([up[1], -up[0]])
    length = smooth(t / 0.2) * smooth((1.0 - t) / 0.35) * front
    furrow = -FURROW_DEPTH * np.exp(-(across / FURROW_WIDTH) ** 2) * length * left
    middle = np.exp(-(rest[:, 0] / 0.004) ** 2 - ((rest[:, 1] - (inner_top + 0.007)) / 0.008) ** 2)
    middle *= front * smooth(0.5 + rest[:, 0] / 0.012)
    head = np.exp(-((rest[:, 0] - (brow_in + 0.006)) / 0.004) ** 2 - ((rest[:, 1] - (inner_top + 0.006)) / 0.005) ** 2)
    bunched = furrow + FURROW_BULGE * middle + FURROW_HEAD * head * front * left
    # Not averaged: on corners 7 mm apart one round took the bulge at the
    # middle into the valleys beside it and left nothing.
    out["brow_furrow"] = bunched[:, None] * body.normals
    # The smile: the corner out, up and back, the lips and the skin round
    # it going with it less the farther they are (so the lips curve up to
    # the corner instead of hooking at it), and the cheek beside the fold
    # from the nose's wing to past the corner pushed out and up, which
    # makes the fold.
    spread = np.linalg.norm((rest - corner)[:, :2], axis=1)
    near_corner = np.exp(-(spread / SMILE_SPREAD) ** 2) * smooth((rest[:, 2] - (corner[2] - 0.03)) / 0.02) * left
    smile = near_corner[:, None] * SMILE_CORNER
    wing = np.array([FOLD_TOP[0] * corner[0], corner[1] + FOLD_TOP[1]])
    below = np.array([corner[0] + FOLD_BOTTOM[0], corner[1] + FOLD_BOTTOM[1]])
    along = below - wing
    length = float(np.linalg.norm(along))
    along /= length
    out_of_line = np.array([along[1], -along[0]])
    if out_of_line[0] < 0:
        out_of_line = -out_of_line
    offset = rest[:, :2] - wing
    t = offset @ along / length
    beside = offset @ out_of_line
    fold = smooth(beside / FOLD_EDGE) * np.exp(-(np.maximum(beside - FOLD_EDGE, 0.0) / FOLD_REACH) ** 2)
    fold *= smooth(t / FOLD_START) * smooth((1.0 - t) / 0.25 + 0.4)
    fold *= smooth((rest[:, 2] - (corner[2] - 0.035)) / 0.02) * left
    smile += relaxed(body, fold[:, None] * (FOLD_OUT * body.normals + np.array([0.0, FOLD_UP, 0.0])), FOLD_RELAX)
    crease = np.exp(-(beside / FOLD_WIDTH) ** 2) * smooth(t / FOLD_START) * smooth((1.0 - t) / 0.25 + 0.4)
    crease *= smooth((rest[:, 2] - (corner[2] - 0.035)) / 0.02) * left
    smile -= relaxed(body, (FOLD_IN * crease)[:, None] * body.normals, FOLD_CREASE_RELAX)
    # The upper lip thins as it stretches over the teeth: its edge goes up
    # and back toward its top, which stays.
    # From below the lips' seam (which dips under the corners at the
    # middle), on the skin the jaw doesn't carry: the upper lip.
    rise = (rest[:, 1] - (corner[1] - 0.003)) / LIP_HEIGHT
    lip = smooth(rise / 0.1) * np.clip(1.0 - rise, 0.0, 1.0) * (1.0 - body.jaw) ** 2
    # Half of it on each side at the middle (a smoothstep and its mirror
    # sum to one), where `left` would give none.
    lip *= smooth((abs(corner[0]) - 0.004 - rest[:, 0]) / 0.012) * smooth((rest[:, 2] - (corner[2] - 0.004)) / 0.004)
    lip *= smooth(0.5 + rest[:, 0] / 0.012)
    # The lower lip, on the skin the jaw carries, lifted toward the upper
    # teeth's edges as the corners go up, so that it stays a shallow curve
    # under them and doesn't bare the lower teeth.
    drop = ((corner[1] + 0.001) - rest[:, 1]) / LOWER_HEIGHT
    lower = smooth(drop / 0.1) * np.clip(1.0 - drop, 0.0, 1.0) * body.jaw ** 2
    lower *= smooth((abs(corner[0]) - 0.004 - rest[:, 0]) / 0.01) * smooth((rest[:, 2] - (corner[2] - 0.004)) / 0.004)
    lower *= smooth(0.5 + rest[:, 0] / 0.012)
    lips = lip[:, None] * LIP_THIN
    # The whole upper lip up, and the skin above it less toward the nose.
    above = (rest[:, 1] - (corner[1] + 0.004)) / (UPPER_FADE - 0.004)
    whole = smooth((rest[:, 1] - (corner[1] - 0.003)) / 0.002) * (1.0 - smooth(above))
    whole *= (1.0 - body.jaw) ** 2 * smooth((abs(corner[0]) - 0.003 - rest[:, 0]) / 0.014)
    whole *= smooth((rest[:, 2] - (corner[2] - 0.004)) / 0.004) * smooth(0.5 + rest[:, 0] / 0.012)
    lips += whole[:, None] * UPPER_LIFT
    # On the thinning's own corners (half from each side at the middle).
    lips[:, 1] += MIDDLE_LIFT * lip * np.exp(-(rest[:, 0] / MIDDLE_WIDTH) ** 2)
    smile += lower[:, None] * LOWER_LIFT
    out["smile"] = smile
    # The upper lip's part of the smile, made for the left side (half of it
    # at the middle) and for both (`UPPER_UNIT`).
    out["smile_lips"] = lips
    out["smile_lips_both"] = lips + body.mirror(lips)
    # The dimpler: the corner tightened back and in, the lips round it with
    # it less the farther they are, and a small dent beside it, averaged so
    # it has no edge.
    tight = np.exp(-(spread / DIMPLE_SPREAD) ** 2) * smooth((rest[:, 2] - (corner[2] - 0.02)) / 0.015) * left
    dent_at = np.array([corner[0] + DIMPLE_OUT, corner[1]])
    dent = np.exp(-(np.linalg.norm(rest[:, :2] - dent_at, axis=1) / DIMPLE_WIDTH) ** 2)
    dent *= smooth((rest[:, 2] - (corner[2] - 0.02)) / 0.015) * left
    out["dimple"] = relaxed(body, tight[:, None] * DIMPLE_CORNER - (DIMPLE_DEPTH * dent)[:, None] * body.normals, 3)
    # The mouth widened: the corner straight out with the lips and cheek
    # round it, less the farther they are (`Mouth_Wide`, both sides).
    wide = np.exp(-(spread / WIDEN_SPREAD) ** 2) * smooth((rest[:, 2] - (corner[2] - 0.02)) / 0.015) * left
    widened = relaxed(body, wide[:, None] * WIDEN, 3)
    out["widen_both"] = widened + body.mirror(widened)
    # The jaw's skin forward, as far as the jaw holds it.
    out["jaw_forward"] = body.jaw[:, None] * np.array([0.0, 0.0, JAW_FORWARD])
    out["lip_roll_lower"], out["lip_roll_upper"], out["upper_evert"] = lip_rolls(body, model, corner)
    out.update(lip_controls(body, corner))
    return out


def lip_controls(body, corner):
    """The lips' thickness and arcs (both sides): {move: corner moves}."""
    rest = body.rest
    share = np.clip(np.abs(rest[:, 0]) / abs(corner[0]), 0.0, 1.0)
    # Fading out at the corners, which these leave where they are, and
    # behind the lips' front.
    toward = smooth((abs(corner[0]) - np.abs(rest[:, 0])) / 0.008)
    front = smooth((rest[:, 2] - (corner[2] - 0.012)) / 0.006)
    upper = (1.0 - body.jaw) ** 2 * front
    lower = smooth((body.jaw - 0.05) / 0.3) * front
    rise = (rest[:, 1] - (corner[1] - 0.003)) / UPPER_RED
    upper_edge = smooth(rise / 0.15 + 0.5) * np.clip(1.0 - rise, 0.0, 1.0) * upper * toward
    drop = ((corner[1] + 0.001) - rest[:, 1]) / LOWER_RED
    lower_edge = smooth(drop / 0.15 + 0.5) * np.clip(1.0 - drop, 0.0, 1.0) * lower * toward
    middle = THIN_MIDDLE + (1.0 - THIN_MIDDLE) * smooth(np.abs(rest[:, 0]) / 0.012)
    # The lower lip's foot: none at its edge, all of it at its foot, less
    # below it into the chin.
    foot = np.clip(drop, 0.0, 1.0) * (1.0 - smooth((drop - 1.0) * LOWER_RED / LOWER_THIN_FADE))
    lower_foot = smooth(drop / 0.15 + 0.5) * foot * lower * toward
    out = {
        "upper_thin": (upper_edge * middle)[:, None] * UPPER_THIN,
        "lower_thin": lower_foot[:, None] * LOWER_THIN,
        "upper_full": upper_edge[:, None] * UPPER_FULL,
        "lower_full": lower_edge[:, None] * LOWER_FULL,
    }
    # The arcs move each lip whole, the skin beyond it less.
    above = (rest[:, 1] - (corner[1] + 0.004)) / (UPPER_FADE - 0.004)
    upper_lip = smooth((rest[:, 1] - (corner[1] - 0.003)) / 0.002) * (1.0 - smooth(above)) * upper
    arc = smooth(share / UPPER_ARC_AT) * smooth((abs(corner[0]) + 0.004 - np.abs(rest[:, 0])) / 0.008)
    out["upper_arc"] = (UPPER_ARC * arc * upper_lip)[:, None] * np.array([0.0, 1.0, 0.0])
    below = ((corner[1] - LOWER_RED) - rest[:, 1]) / 0.012
    lower_lip = smooth(((corner[1] + 0.002) - rest[:, 1]) / 0.003) * (1.0 - smooth(below)) * lower
    level = 1.0 - smooth((share - LOWER_ARC_FROM) / (1.0 - LOWER_ARC_FROM))
    out["lower_arc"] = (level * lower_lip)[:, None] * LOWER_ARC
    return {name: relaxed(body, moves, 3) for name, moves in out.items()}


def lower_arc(body, shapes, corner):
    """The lower lip's rise in `ARC_CONTROLS` made a wide U: on the lower
    lip and the skin below it, each corner of the skin goes up as the
    mouth's corner on its side does, times its share of the way out to
    that corner past `ARC_FROM`, smoothed. Left and right moves are kept."""
    rest = body.rest
    left_corner = int(np.linalg.norm(rest - corner, axis=1).argmin())
    right_corner = int(np.linalg.norm(rest - corner * [-1.0, 1.0, 1.0], axis=1).argmin())
    share = smooth((np.abs(rest[:, 0]) / abs(corner[0]) - ARC_FROM) / (1.0 - ARC_FROM))
    lip = smooth((body.jaw - 0.05) / ARC_JAW)
    lip *= smooth(((corner[1] + 0.002) - rest[:, 1]) / 0.003)
    lip *= 1.0 - smooth(((corner[1] - ARC_DEPTH) - rest[:, 1]) / ARC_FADE)
    lip *= smooth((abs(corner[0]) + 0.003 - np.abs(rest[:, 0])) / 0.006)
    lip *= smooth((rest[:, 2] - (corner[2] - 0.006)) / 0.004)
    on_left = rest[:, 0] > 0.0
    names = [c.format(Side=cap) for c in ARC_CONTROLS for cap in (("Left", "Right") if "{Side}" in c else (None,))]
    for name in names:
        if name not in shapes:
            continue
        moves = shapes[name]
        rise = np.where(on_left, moves[left_corner, 1], moves[right_corner, 1]) * share
        moves[:, 1] = moves[:, 1] * (1.0 - lip) + rise * lip


def seal_corners(body, shapes, corner):
    """The skin round each corner of the mouth moved as the corner itself
    is, by `SEAL` (all of it within `SEAL_HELD`, fading over `SEAL_REACH`), in
    the controls that stretch the mouth: the lips' seam there opened a
    small dark tear into the mouth in every smile (Character Studio,
    2026-12-24)."""
    for name in SEALED:
        if name not in shapes:
            continue
        moves = shapes[name]
        moves[:] = sealed(body, moves, corner, SEAL_HELD, SEAL_REACH)


def seam_corners(body, corner):
    """The two corners of the lips' seam, as corner indices."""
    seam = corner + LIP_CORNER
    return [int(np.linalg.norm(body.rest - seam * [sx, 1.0, 1.0], axis=1).argmin()) for sx in (1.0, -1.0)]


def sealed(body, moves, corner, held, reach):
    """`moves` with the skin round each seam corner moved as the corner
    is, by `SEAL`: all of it within `held`, fading over `reach`."""
    moves = moves.copy()
    for at in seam_corners(body, corner):
        away = np.linalg.norm(body.rest - body.rest[at], axis=1)
        near = (1.0 - smooth((away - held) / reach)) * SEAL
        moves = moves * (1.0 - near[:, None]) + near[:, None] * moves[at]
    return moves


def smile_corner(body, corner):
    """`Smile_Corner_Left`: the upper lip's edge brought down to meet the
    lower lip at the left corner (`corner_dropped`), and the lower lip's
    edge made a wide U on that side (`lower_level`)."""
    left = smooth(0.5 + np.sign(corner[0]) * body.rest[:, 0] / 0.004)
    return (corner_dropped(body, corner) + lower_level(body, corner)) * left[:, None]


def lower_level(body, corner):
    """The lower lip's edge lowered round `LEVEL_AT` of the way out to the
    corner and its middle raised `LEVEL_MID` (each side's shape carries the
    middle's rise on its own side, so the two add to all of it there), so
    it is level under the front teeth and curves up only toward the
    corner: a U, not a V."""
    rest = body.rest
    share = np.clip(np.sign(corner[0]) * rest[:, 0] / abs(corner[0]), -0.2, 1.5)
    lower = smooth((body.jaw - 0.2) / 0.3)
    lower *= smooth(((corner[1] + 0.002) - rest[:, 1]) / 0.003)
    lower *= 1.0 - smooth(((corner[1] - LEVEL_DEPTH) - rest[:, 1]) / LEVEL_FADE)
    lower *= smooth((rest[:, 2] - (corner[2] - 0.012)) / 0.004)
    drop = LEVEL_DROP * np.exp(-(((share - LEVEL_AT) / LEVEL_WIDE) ** 2)) * (1.0 - smooth((share - 0.92) / 0.08))
    rise = LEVEL_MID * (1.0 - smooth(np.abs(share) / 0.4))
    moves = np.zeros_like(rest)
    moves[:, 1] = (rise - drop) * lower
    return moves


def corner_dropped(body, corner):
    """The upper lip's edge brought down toward the left corner (`DROP`),
    the corner and the lower lip next to it with it, and the lower lip's
    edge lifted a little short of the corner (`LIFT`)."""
    rest = body.rest
    side = np.sign(corner[0])
    at = max(seam_corners(body, corner), key=lambda i: side * rest[i, 0])
    inward = abs(rest[at, 0]) - side * rest[:, 0]
    above = rest[:, 1] - rest[at, 1]
    front = smooth((rest[:, 2] - (rest[at, 2] - 0.012)) / 0.004)
    # The lips told apart by the jaw's weight (the upper lip's skin about
    # none of it, the lower's 0.6 or more), smoothly so no crease runs
    # where they meet beside the corner.
    upper = (1.0 - smooth((body.jaw - 0.2) / 0.3)) * smooth((above + 0.004) / 0.002)
    # The corner itself comes down `DROP_AT` of the way, the upper lip's
    # edge all of it from 3 mm in, so the edge comes down into the corner.
    along = DROP_AT + (1.0 - DROP_AT) * smooth(inward / 0.003)
    along *= 1.0 - smooth((inward - 0.003) / DROP_REACH)
    along *= 1.0 - smooth(-inward / DROP_OUTSIDE)
    lip = 1.0 - smooth((above - 0.008) / 0.006)
    near = DROP_AT * (1.0 - smooth(np.linalg.norm(rest - rest[at], axis=1) / DROP_CORNER))
    near *= 1.0 - smooth(-inward / DROP_OUTSIDE)
    # The lower lip's lift grows from none at the corner (where it comes
    # down with it) over `LIFT_IN` and fades over `LIFT_REACH` past
    # `LIFT_FROM`, as long as the upper lip's drop, so no step shows.
    lift = smooth(inward / LIFT_IN) * (1.0 - smooth((inward - LIFT_FROM) / LIFT_REACH))
    lift *= (1.0 - upper) * (1.0 - near / DROP_AT) * (1.0 - smooth((-above - 0.010) / 0.006))
    moves = np.zeros_like(rest)
    # Beside the corner, outside it, the cheek under it comes down with the
    # corner too (held, the skin there folded over itself, a thin line
    # from three quarters).
    beside = (1.0 - smooth((inward + 0.002) / 0.002)) * along * (1.0 - smooth((-above - 0.008) / 0.006))
    moves[:, 1] = front * (-DROP * np.maximum(np.maximum(upper * along * lip, near), beside) + LIFT * lift)
    return moves


def jaw_arc(body, corner):
    """`Jaw_Open`'s shape: the lower lip dropped with the jaw as a wide U
    (`JAW_LIP`), on top of the jaw bone's turn."""
    rest = body.rest
    share = np.clip(np.abs(rest[:, 0]) / abs(corner[0]), 0.0, 1.0)
    wanted = JAW_LIP * (1.0 - smooth((share - JAW_ARC[0]) / (JAW_ARC[1] - JAW_ARC[0])))
    region = smooth((body.jaw - 0.05) / 0.1)
    region *= smooth(((corner[1] + 0.002) - rest[:, 1]) / 0.003)
    region *= 1.0 - smooth(((corner[1] - JAW_DEPTH) - rest[:, 1]) / JAW_FADE)
    region *= smooth((rest[:, 2] - (corner[2] - 0.014)) / 0.006)
    more = np.maximum(wanted - body.jaw, 0.0) * region
    pivot = body.joint("Jaw")
    angle = np.radians(JAW_DEGREES)
    turn = np.array([[1.0, 0.0, 0.0], [0.0, np.cos(angle), -np.sin(angle)], [0.0, np.sin(angle), np.cos(angle)]])
    turned = (rest - pivot) @ turn.T + pivot
    chin = int(np.argmax(rest[:, 2] - 10.0 * np.abs(rest[:, 0]) - 10.0 * np.maximum(rest[:, 1] - (corner[1] - 0.02), 0.0)))
    if turned[chin, 1] > rest[chin, 1]:
        turned = (rest - pivot) @ turn + pivot
    return relaxed(body, more[:, None] * (turned - rest), 1)


def lip_rolls(body, model, corner):
    """The lower and the upper lip rolled in (both sides): each turned round
    a left-right line at its foot, most at its edge, toward the mouth's
    corners less, and held in front of the teeth. Third, the upper lip
    turned out round its line (`UPPER_EVERT`)."""
    from brows import part
    rest = body.rest
    width = smooth((abs(corner[0]) + 0.002 - np.abs(rest[:, 0])) / 0.01)
    facing = smooth((rest[:, 2] - (corner[2] - 0.004)) / 0.003)
    drop = (corner[1] + 0.002 - rest[:, 1]) / -LOWER_ROLL_AT[0]
    lower = smooth(np.clip(1.0 - drop, 0.0, 1.0) * 1.5) * smooth(drop / 0.05 + 0.5) * body.jaw ** 2 * width * facing
    rise = (rest[:, 1] - (corner[1] - 0.003)) / UPPER_ROLL_AT[0]
    upper = smooth(np.clip(1.0 - rise, 0.0, 1.0) * 1.5) * smooth(rise / 0.05 + 0.5) * (1.0 - body.jaw) ** 2 * width * facing
    x = np.array([1.0, 0.0, 0.0])
    lower_at = np.array([0.0, corner[1] + LOWER_ROLL_AT[0], corner[2] + LOWER_ROLL_AT[1]])
    upper_at = np.array([0.0, corner[1] + UPPER_ROLL_AT[0], corner[2] + UPPER_ROLL_AT[1]])
    # Turned round +X, a lip's edge above its line goes back with a turn
    # under nought, one below its line with one over.
    rolls = [turn_about(rest, lower_at, x, -LOWER_ROLL * lower), turn_about(rest, upper_at, x, UPPER_ROLL * upper)]
    # A lip turned in neither leaves the other (the lower lip doesn't drop,
    # the upper one doesn't rise and bare the teeth) nor goes into the teeth:
    # the lower teeth's fronts, or the upper ones' over their edge, by how
    # far out from the middle (1 mm steps).
    rolls[0][:, 1] = np.maximum(rolls[0][:, 1], 0.0)
    rolls[1][:, 1] = np.minimum(rolls[1][:, 1], 0.0)
    # F and V: the lower lip comes up under the upper teeth's edges, which
    # it pushes the upper lip off, so they show resting on it.
    rolls[0][:, 1] += ROLL_LOWER_UP * lower ** 2 + ROLL_UPPER_OFF * upper
    _, teeth = part(model, "Teeth")
    lower_teeth = teeth_jaw(model) > 0.5
    fronts = []
    for these in (teeth[lower_teeth], teeth[~lower_teeth]):
        step = np.round(np.abs(these[:, 0]) / 0.001).astype(int)
        front = np.full(64, -np.inf)
        np.maximum.at(front, np.minimum(step, 63), these[:, 2])
        fronts.append(front)
    edge = teeth[~lower_teeth, 1].min()
    out = []
    at = np.minimum(np.round(np.abs(rest[:, 0]) / 0.001).astype(int), 63)
    for moves, lip in zip(rolls, (lower, upper)):
        # Held off the teeth and averaged with their neighbours by turns:
        # held corner by corner alone, the lips' inside stood through their
        # seam in lumps.
        for _ in range(ROLL_ROUNDS + 1):
            moved = rest + moves
            least = np.where(moved[:, 1] < edge, fronts[0][at], fronts[1][at]) + ROLL_CLEAR
            held = (lip > 0) & (rest[:, 2] > least) & (moved[:, 2] < least)
            moves[held, 2] = (least - rest[:, 2])[held]
            if _ < ROLL_ROUNDS:
                moves = relaxed(body, moves, ROLL_RELAX)
        out.append(moves)
    # (Never down: turned out about that line its edge dropped over the
    # upper teeth.)
    evert = turn_about(rest, upper_at, x, -UPPER_EVERT * upper)
    evert[:, 1] = np.maximum(evert[:, 1], 0.0)
    out.append(relaxed(body, evert, 3))
    return out


def teeth_jaw(model):
    """How much of each of the teeth's corners the jaw carries."""
    from teeth import jaw_share
    return jaw_share(model, "Teeth")


def smile_fold(body, shapes, corner):
    """`Smile_Fold_Left`: the face as `SMILE_MIX` makes it, smoothed round
    the left corner of the mouth, less that face. Smoothing that keeps a
    bulge's size (Taubin's) kept the dent too."""
    made = body.rest + sum(amount * shapes[name] for name, amount in SMILE_MIX.items())
    return smoothed_by_corner(body, made, corner, SMILE_FOLD_AT, SMILE_FOLD_NEAR, SMILE_FOLD_FAR, SMILE_FOLD_ROUNDS)


def smoothed_by_corner(body, made, corner, at_corner, near, far, rounds):
    """The moves that smooth the face `made` (corner places) round the left
    corner of the mouth: each round, each corner a share of the way to the
    mean of its neighbours, all of it within `near` of the point
    `at_corner` (out, up) from the corner and none past `far`."""
    rest = body.rest
    middle = corner + np.array([at_corner[0], at_corner[1], 0.0])
    reach = np.linalg.norm(rest - middle, axis=1)
    amount = smooth((far - reach) / (far - near))
    # Not the lips past their corners (inside the corner) or the mouth's
    # inside: smoothed only from outside the corner, it left a notch there.
    amount *= smooth((rest[:, 0] - (corner[0] - SMILE_FOLD_LIPS)) / 0.003)
    # The cheek outside the corner turns back 8 mm or more from it, so only
    # inside the corner's line is the deep skin the mouth's own.
    inside = smooth((corner[0] - 0.002 - rest[:, 0]) / 0.002)
    amount *= 1.0 - inside * (1.0 - smooth((rest[:, 2] - (corner[2] - 0.008)) / 0.003))
    places = body.places
    at = np.zeros((places, 3))
    np.add.at(at, body.welded, made)
    count = np.bincount(body.welded, minlength=places)[:, None]
    at /= np.maximum(count, 1)
    share = np.zeros(places)
    np.maximum.at(share, body.welded, amount)
    tri = body.welded[body.triangles]
    a = np.concatenate([tri[:, 0], tri[:, 1], tri[:, 2]])
    b = np.concatenate([tri[:, 1], tri[:, 2], tri[:, 0]])
    a, b = np.concatenate([a, b]), np.concatenate([b, a])
    degree = np.maximum(np.bincount(a, minlength=places), 1)[:, None]
    start = at.copy()
    for _ in range(rounds):
        for step in SMILE_FOLD_STEPS:
            mean = np.zeros_like(at)
            np.add.at(mean, a, at[b])
            at = at + (step * share)[:, None] * (mean / degree - at)
    return (at - start)[body.welded]


#: The frown smoothed round each corner of the mouth (as `smile_fold`):
#: MakeHuman's corner depressor left a short, hard crease beside each
#: corner in Shivering and Crying (the coordinator, 2026-12-25). Out and
#: up from the corner (metres), all of it within the first reach and none
#: past the second, and the rounds.
FROWN_SOFT_AT, FROWN_SOFT_NEAR, FROWN_SOFT_FAR = (0.004, -0.004), 0.008, 0.018
FROWN_SOFT_ROUNDS = int(os.environ.get("FROWN_ROUNDS", "18"))


def frown_softened(body, human, shapes, corner):
    """`Mouth_Frown_*` smoothed round their corners (`FROWN_SOFT_AT`), from
    MakeHuman's own units, so that a second run gives the same."""
    left = face_unit_control(human, "Mouth_Frown_Left", body.rest)
    soft = smoothed_by_corner(body, body.rest + left, corner, FROWN_SOFT_AT, FROWN_SOFT_NEAR, FROWN_SOFT_FAR,
                              FROWN_SOFT_ROUNDS)
    shapes["Mouth_Frown_Left"] = left + soft
    shapes["Mouth_Frown_Right"] = face_unit_control(human, "Mouth_Frown_Right", body.rest) + body.mirror(soft)


#: The smile's controls and the share of their move they keep on the
#: nose: together the smiles pulled the nose's wings 1 mm out and 1.8 mm
#: up, and beside Paul's smiles ours read wide and heavy where his widen
#: only a little (the coordinator, 2026-12-25). The nose is the skin above
#: `NOSE_ABOVE` over the corner and inside `NOSE_HALF` of the middle, both
#: fading over `NOSE_FADE`.
NOSE_CONTROLS = ("Mouth_Smile_Left", "Mouth_Smile_Right", "Lip_Corner_Pull_Left", "Lip_Corner_Pull_Right",
                 "Mouth_Wide", "Cheek_Raise_Left", "Cheek_Raise_Right")
NOSE_KEPT, NOSE_ABOVE, NOSE_HALF, NOSE_FADE = 0.4, 0.016, 0.02, 0.005


def nose_kept(body, shapes, corner):
    """`NOSE_CONTROLS` move the nose only `NOSE_KEPT` as far (in place)."""
    rest = body.rest
    nose = smooth((rest[:, 1] - (corner[1] + NOSE_ABOVE)) / NOSE_FADE)
    nose *= smooth((NOSE_HALF - np.abs(rest[:, 0])) / NOSE_FADE)
    nose *= smooth((rest[:, 2] - (corner[2] - 0.01)) / NOSE_FADE)
    kept = 1.0 - (1.0 - NOSE_KEPT) * nose
    for name in NOSE_CONTROLS:
        if name in shapes:
            shapes[name] = shapes[name] * kept[:, None]


def relaxed(body, moves, rounds):
    """`moves` averaged `rounds` times, each corner halfway to the mean of
    the corners it shares an edge with (welded across the map's seams), on
    the corners they move only, so the move's edge stays where it was."""
    places = body.places
    at = np.zeros((places, 3))
    np.add.at(at, body.welded, moves)
    count = np.bincount(body.welded, minlength=places)[:, None]
    at /= np.maximum(count, 1)
    tri = body.welded[body.triangles]
    a = np.concatenate([tri[:, 0], tri[:, 1], tri[:, 2]])
    b = np.concatenate([tri[:, 1], tri[:, 2], tri[:, 0]])
    a, b = np.concatenate([a, b]), np.concatenate([b, a])
    moving = np.linalg.norm(at, axis=1) > 1e-7
    degree = np.bincount(a, minlength=places)[:, None]
    for _ in range(rounds):
        mean = np.zeros_like(at)
        np.add.at(mean, a, at[b])
        mean /= np.maximum(degree, 1)
        at = np.where(moving[:, None], 0.5 * at + 0.5 * mean, at)
    return at[body.welded]


def make(body, human, model):
    """({control: corner moves} for every control this step makes, and
    {control: the part of it made here})."""
    shapes, own = {}, {}
    for control in KEPT:
        shapes[control] = body.shapes[control]
    upper = 1.0 - smooth((body.jaw - 0.2) / 0.5)
    for control in UPPER_ONLY:
        # From MakeHuman's own unit, so that a second run gives the same.
        moves = relaxed(body, face_unit_control(human, control, body.rest), UPPER_RELAX)
        shapes[control] = UPPER_UNIT * moves * upper[:, None]
    for control, share in REMADE.items():
        for side, cap, _ in SIDES:
            name = control.format(Side=cap)
            shapes[name] = share * face_unit_control(human, name, body.rest)
    for control, terms in UNIT_CONTROLS.items():
        sides = SIDES if "{side}" in str(terms) else ((None, None, 1.0),)
        for side, cap, _ in sides:
            name = control.format(Side=cap) if cap else control
            moves = np.zeros_like(body.rest)
            for unit, weight in terms:
                moves += weight * human.unit(unit.format(side=side) if side else unit)
            shapes[name] = moves
    moves = sculpted(body, human, model)
    for control, terms in SCULPTED.items():
        paired = "{Side}" in control
        made = sum(amount * moves[move] for move, amount in terms)
        if paired:
            for side, cap, _ in SIDES:
                name = control.format(Side=cap)
                these = made if side == "left" else body.mirror(made)
                shapes[name] = shapes.get(name, 0.0) + these
                own[name] = these
        else:
            shapes[control] = shapes.get(control, 0.0) + made
            own[control] = made
    corner = body.rest[np.linalg.norm(face_unit_control(human, "Mouth_Smile_Left", body.rest), axis=1).argmax()]
    lower_arc(body, shapes, corner)
    shapes["Jaw_Open"] = jaw_arc(body, corner)
    closing = smile_corner(body, corner)
    shapes["Smile_Corner_Left"], shapes["Smile_Corner_Right"] = closing, body.mirror(closing)
    seal_corners(body, shapes, corner)
    fold = smile_fold(body, shapes, corner)
    shapes["Smile_Fold_Left"], shapes["Smile_Fold_Right"] = fold, body.mirror(fold)
    nose_kept(body, shapes, corner)
    frown_softened(body, human, shapes, corner)
    above = body.rest[:, 1] > corner[1] + UNFOLD_ABOVE
    held = unfold_held(body, model)
    # The brows' cards follow the skin as it was: smoothing reaches skin a
    # card's binding reads, and took a frown's brows 3.5 mm less far down.
    for_cards = {name: shapes[name].copy() for name in shapes if name.startswith(UNFOLDED)}
    for name in for_cards:
        side = name[name.rfind("_"):]
        squeezed = sum(shapes[lid + side] * share for lid, share in UNFOLD_SQUEEZED.items()
                       if lid + side in shapes)
        shapes[name] = unfolded(body, shapes[name], above, [0.0, squeezed], held)
    for name, moves in shapes.items():
        moves[np.linalg.norm(moves, axis=1) < 1e-6] = 0.0
    return shapes, own, for_cards


#: The controls whose skin is kept from folding through itself
#: (`unfolded`), in the face above `UNFOLD_ABOVE` over the mouth's corner:
#: the brows' alone. The lids' own shapes must meet exactly where they
#: close; smoothing Eye_Closed opened a dark slit in Pain's shut eyes.
UNFOLDED = ("Brow_",)
#: Lids that `unfolded` also keeps a brow's shape from folding over: the
#: squeezed eye of Pain, Angry and Disgusted (their controls on the brow's
#: side, at these strengths). Lowered brows folded more over the squeeze
#: than over the open eye.
UNFOLD_SQUEEZED = {"Eye_Squint": 1.0, "Eye_Closed": 0.4, "Cheek_Raise": 1.0}
UNFOLD_ABOVE = 0.03
#: At most this many rounds of smoothing where the skin folds.
UNFOLD_ROUNDS = 400
#: How near the brows' cards the skin is that `unfold_held` holds, in metres.
UNFOLD_CARD_NEAR = 0.002
#: Every this many rounds, one more ring round a fold is smoothed too.
UNFOLD_WIDEN = 10
#: A face is taken as folding once it turns this far from how it faces at
#: rest (the cosine): short of upside down, so the awake eyes' rest
#: (awake.py, after this) doesn't tip one over.
UNFOLD_FACING = 0.5


def unfold_held(body, model):
    """The corners `unfolded` leaves as they are: the skin under the brows'
    cards (within `UNFOLD_CARD_NEAR`), so the brows move as far as they
    did, and the lids from the eye's middle down, so they open and close
    as they did. Smoothing them too halved how far a frown took the inner
    brows down, and smoothing the lids' shapes opened a slit in Pain's
    shut eyes."""
    brows = next(m for m in model.json["meshes"] if m.get("name") == "Brows")
    cards = read(model, brows["primitives"][0]["attributes"]["POSITION"]).astype(np.float64)
    near = cKDTree(cards).query(body.rest)[0] < UNFOLD_CARD_NEAR
    eye, _ = eyeball(model, 1.0)
    return near | (body.rest[:, 1] < eye[1])


def unfolded(body, moves, where, under, held, skip_held=False, facing_least=UNFOLD_FACING):
    """`moves` with the skin kept from folding through itself in `where`,
    on top of each of `under` (other shapes' moves it goes with, or 0):
    while a face there turns far from how it faces without them, the moves
    of its corners and of more rings round them the longer it lasts are
    averaged with their neighbours', all but `held`'s. Brow_Lower took the brow's skin 3.4 mm down onto a lid
    that stays, and the skin between folded over: in Pain and Angry the
    upside-down faces drew a hard dark line along the upper lid (2026-12-25
    engine capture). With `skip_held`, faces whose corners are all held
    are not looked at; `facing_least` is how far (the cosine) a face may
    turn."""
    places = body.places
    at = np.zeros((places, 3))
    np.add.at(at, body.welded, moves)
    count = np.bincount(body.welded, minlength=places)[:, None]
    at /= np.maximum(count, 1)
    rest = np.zeros((places, 3))
    np.add.at(rest, body.welded, body.rest)
    rest /= np.maximum(count, 1)
    inside = np.zeros(places, bool)
    inside[body.welded[where]] = True
    kept = np.zeros(places, bool)
    kept[body.welded[held]] = True
    tri = body.welded[body.triangles]
    tri = tri[inside[tri].all(axis=1)]
    if skip_held:
        # faces whose corners are all held can't be helped: left unlooked at
        tri = tri[~kept[tri].all(axis=1)]
    a = np.concatenate([tri[:, 0], tri[:, 1], tri[:, 2], tri[:, 1], tri[:, 2], tri[:, 0]])
    b = np.concatenate([tri[:, 1], tri[:, 2], tri[:, 0], tri[:, 0], tri[:, 1], tri[:, 2]])
    degree = np.bincount(a, minlength=places)[:, None]
    def facing(points):
        f = np.cross(points[tri[:, 1]] - points[tri[:, 0]], points[tri[:, 2]] - points[tri[:, 0]])
        return f / np.maximum(np.linalg.norm(f, axis=1), 1e-15)[:, None]
    def welded_moves(points):
        out = np.zeros((places, 3))
        np.add.at(out, body.welded, np.broadcast_to(points, body.rest.shape))
        return out / np.maximum(count, 1)
    bases = [rest + welded_moves(other) for other in under]
    befores = [facing(base) for base in bases]
    for step in range(UNFOLD_ROUNDS):
        flipped = np.zeros(len(tri), bool)
        for base, before in zip(bases, befores):
            flipped |= (facing(base + at) * before).sum(axis=1) < facing_least
        if not flipped.any():
            break
        near = np.zeros(places, bool)
        near[tri[flipped].ravel()] = True
        # and the corners round them, wider the longer it folds: next to a
        # still lid, the brow's move must spread to undo it
        for _ in range(1 + step // UNFOLD_WIDEN):
            ring = np.zeros(places, bool)
            ring[b[near[a]]] = True
            near |= ring
        near &= ~kept
        mean = np.zeros_like(at)
        np.add.at(mean, a, at[b])
        mean /= np.maximum(degree, 1)
        at = np.where(near[:, None], 0.5 * at + 0.5 * mean, at)
    return at[body.welded]


# ---------------------------------------------------------------- the cards


def binding(model, part, body, keep=16):
    """How the face part `part` hangs on the body: for each of its corners,
    the body corners near it and their shares, read from the shapes the
    part already carries (each the body's at those corners, by
    MakeHuman's clothes file). Returns (corners, shares, worst miss)."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == part)
    primitive = mesh["primitives"][0]
    points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    names = (mesh.get("extras") or {}).get("targetNames") or []
    theirs = {n: read(model, t["POSITION"]).astype(np.float64) for n, t in zip(names, primitive["targets"])}
    # The face's own shapes: MakeHuman scales a clothes file's offsets by
    # the head's measures, which the identity shapes change and these don't.
    controls = set(standard_controls())
    common = [n for n in theirs if n in body.shapes and n in controls]
    count = len(points)
    near = np.zeros((count, keep), dtype=np.int64)
    for k in range(count):
        d = np.linalg.norm(body.rest - points[k], axis=1)
        near[k] = np.argsort(d)[:keep]
    shares = np.zeros((count, keep))
    worst = 0.0
    for k in range(count):
        a = np.stack([np.concatenate([body.shapes[n][j] for n in common]) for j in near[k]], axis=1)
        b = np.concatenate([theirs[n][k] for n in common])
        # And shares that sum to 1, as a clothes file's do: so a corner no
        # face shape moves yet follows its skin.
        shares[k] = nnls(np.vstack([a, np.full((1, keep), SUM)]), np.append(b, SUM))
        worst = max(worst, float(np.abs(a @ shares[k] - b).max()))
    return near, shares, worst


def nnls(a, b, rounds=100):
    """The `x` of no number below 0 that brings `a @ x` nearest `b`
    (Lawson and Hanson's active set method)."""
    n = a.shape[1]
    x = np.zeros(n)
    free = np.zeros(n, dtype=bool)
    for _ in range(rounds):
        gradient = a.T @ (b - a @ x)
        if free.all() or gradient[~free].max(initial=0.0) <= 1e-12:
            break
        free[np.argmax(np.where(free, -np.inf, gradient))] = True
        while True:
            z = np.zeros(n)
            z[free] = np.linalg.lstsq(a[:, free], b, rcond=None)[0]
            if z[free].min() > 0:
                x = z
                break
            bad = free & (z <= 0)
            step = np.min(x[bad] / np.maximum(x[bad] - z[bad], 1e-300))
            x = x + step * (z - x)
            free &= x > 1e-12
    return x


def card_shapes(model, part, body, near, shares, shapes, own):
    """The card `part`'s face shapes: those of the build it has kept as
    they are (`KEPT`), the parts made from
    MakeHuman's units carried by its binding, and the parts made here by
    the skin under each corner (a lash rides the lid's edge: the binding,
    read from shapes that hardly move the lower lid, doesn't know it)."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == part)
    primitive = mesh["primitives"][0]
    names = (mesh.get("extras") or {}).get("targetNames") or []
    points = read(model, primitive["attributes"]["POSITION"]).astype(np.float64)
    theirs = {n: read(model, t["POSITION"]).astype(np.float64) for n, t in zip(names, primitive["targets"])}
    under, _ = nearest(body.rest, points)
    card_triangles = read(model, primitive["indices"]).reshape(-1, 3).astype(np.int64)
    if part == "Lashes":
        rooted = lash_roots(primitive, model, points, body.rest)
    if part in SMOOTH_CARDS:
        near, shares = smooth_binding(body.rest, along_line(points))
    out = {}
    for control, moves in shapes.items():
        if control in KEPT:
            if control in theirs:
                out[control] = theirs[control]
            continue
        made_here = own.get(control, np.zeros_like(moves))
        if part in SMOOTH_CARDS:
            made = carried(near, shares, moves)
            made += kept_off(body, points + made, body.rest + moves, card_triangles)
        elif part == "Lashes" and control in ("Eye_Wide_Left", "Eye_Wide_Right"):
            made = carried(near, shares, moves - made_here) + made_here[under[rooted]]
        else:
            made = carried(near, shares, moves - made_here) + made_here[under]
        if np.abs(made).max() > 1e-5:
            made[np.linalg.norm(made, axis=1) < 1e-6] = 0.0
            out[control] = made
    return out


def pack(near, shares):
    """A binding as the record keeps it: each corner's skin corners and
    shares, those above a millionth."""
    out = []
    for corners, weights in zip(near, shares):
        kept = weights > 1e-6
        out.append([[int(c), round(float(w), 6)] for c, w in zip(corners[kept], weights[kept])])
    return out


def unpack(rows):
    width = max(len(r) for r in rows)
    near = np.zeros((len(rows), width), dtype=np.int64)
    shares = np.zeros((len(rows), width))
    for k, row in enumerate(rows):
        for i, (c, w) in enumerate(row):
            near[k, i], shares[k, i] = c, w
    return near, shares


#: The least a smooth card's corner keeps off the skin as a shape moves
#: both (metres; the brows sit 0.7 mm off it, `brows.SEAT`).
KEEP_OFF = 0.0005


def kept_off(body, points, skin, card_triangles):
    """Each moved card corner's push out along the skin's normal to keep
    it, and the middle of each card face, `KEEP_OFF` off the moved skin:
    the skin bunched between lowered brows stood in front of their inner
    ends, which showed as pale wedges of skin over the brows in Angry
    (2026-12-24), and flat cards sank into the skin round the temple at
    their middles as the brows rose (`brows.clearing`)."""
    from brows import clearing
    return clearing(skin, body.normals, body.triangles, points, card_triangles, KEEP_OFF)


def along_line(points):
    """Each card corner moved up or down onto the cards' middle line (a
    curve through them, the same on both sides), so that a card hangs on
    the skin along that line and keeps its height as the skin round it
    stretches or bunches: carried by the skin at its own corners, a brow
    lowered 4 mm was squeezed from 9.7 to 4.4 mm at its inner end, into a
    thin line down the nose (the coordinator, 2026-12-24, beside Paul's
    Angry, whose brows stay full)."""
    line = np.polyfit(np.abs(points[:, 0]), points[:, 1], 2)
    out = points.copy()
    out[:, 1] = np.polyval(line, np.abs(points[:, 0]))
    return out


def smooth_binding(points, queries, keep=12):
    """Each query's `keep` nearest of `points`, with smooth shares (a
    Gaussian as wide as half the farthest of them, summing to one): a
    card carried by it moves as the skin round it does, with no step where
    the nearest skin corner changes."""
    near = np.zeros((len(queries), keep), dtype=np.int64)
    shares = np.zeros((len(queries), keep))
    lo, hi = queries.min(axis=0) - 0.03, queries.max(axis=0) + 0.03
    around = np.nonzero(((points >= lo) & (points <= hi)).all(axis=1))[0]
    for start in range(0, len(queries), 1024):
        q = queries[start:start + 1024]
        d = np.sqrt(((q[:, None, :] - points[around][None, :, :]) ** 2).sum(axis=2))
        k = np.argsort(d, axis=1)[:, :keep]
        dk = np.take_along_axis(d, k, axis=1)
        width = np.maximum(dk[:, -1:] * 0.5, 1e-6)
        w = np.exp(-(dk / width) ** 2)
        near[start:start + 1024] = around[k]
        shares[start:start + 1024] = w / w.sum(axis=1, keepdims=True)
    return near, shares


def carried(near, shares, moves):
    return (moves[near] * shares[:, :, None]).sum(axis=1)


# ---------------------------------------------------------------- writing


def write(model, mesh_name, shapes, turns=None):
    """Puts `shapes` in the mesh `mesh_name` in place of its face shapes."""
    mesh = next(m for m in model.json["meshes"] if m.get("name") == mesh_name)
    primitive = mesh["primitives"][0]
    names = (mesh.get("extras") or {}).get("targetNames") or []
    controls = set(standard_controls())
    kept = [k for k, n in enumerate(names) if n not in controls]
    targets = [primitive["targets"][k] for k in kept]
    names = [names[k] for k in kept]
    # The face's shapes go first, as the build put them.
    writer = Writer(model)
    face_targets, face_names = [], []
    for name, moves in shapes.items():
        if not np.any(moves):
            continue
        target = {"POSITION": writer.delta(moves, bounds=True)}
        if turns is not None:
            target["NORMAL"] = writer.delta(turns[name], least=1e-4)
        elif "NORMAL" in (primitive.get("targets") or [{}])[0]:
            target["NORMAL"] = writer.delta(np.zeros_like(moves))
        face_targets.append(target)
        face_names.append(name)
    writer.done()
    primitive["targets"] = face_targets + targets
    mesh.setdefault("extras", {})["targetNames"] = face_names + names
    mesh["weights"] = [0.0] * len(primitive["targets"])
    return face_names


def standard_controls():
    """The names of the standard face controls, from the engine's list."""
    path = os.path.join(HERE, "..", "..", "..", "crates", "core", "src", "face.rs")
    with open(path, encoding="utf-8") as f:
        text = f.read()
    start = text.index("pub const FACE_CONTROLS")
    end = text.index("];", start)
    import re
    return re.findall(r'control\(\s*"([A-Za-z_]+)"', text[start:end])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--data", help="MPFB's data folder (with 3dobjs/base.obj and targets)")
    parser.add_argument("--folder", default=HERE)
    parser.add_argument("--check", action="store_true", help="fail if the files don't have this version's shapes")
    args = parser.parse_args()
    parts = os.path.join(args.folder, PARTS)
    data_path = os.path.join(args.folder, DATA)
    model = Glb(parts)
    with open(data_path, encoding="utf-8") as f:
        data = json.load(f)
    if args.check:
        problems = []
        if (armature(model).get("extras") or {}).get(MARK) != VERSION:
            problems.append(f"{PARTS} doesn't have version {VERSION} of the face's shapes")
        if data["face"].get("unmapped") != list(UNMAPPED):
            problems.append(f"{DATA}'s face.unmapped isn't {list(UNMAPPED)}")
        for problem in problems:
            print(problem)
        raise SystemExit(1 if problems else 0)
    if not args.data:
        parser.error("--data is needed (MPFB's data folder)")
    body = Body(model, data)
    human = MakeHuman(args.data, body.rest, data["scale"])
    # The build's frown, read again here, must be the file's, before this
    # step has smoothed it (`frown_softened`).
    if "Mouth_Frown_Left" in body.shapes and not (armature(model).get("extras") or {}).get(MARK):
        mine = face_unit_control(human, "Mouth_Frown_Left", body.rest)
        miss = float(np.linalg.norm(mine - body.shapes["Mouth_Frown_Left"], axis=1).max())
        if miss > MATCH:
            raise SystemExit(f"MakeHuman's corners don't match the body's: the frown is {miss * 1000:.3f} mm off")
        print(f"matched MakeHuman's corners: the build's frown within {miss * 1e6:.1f} micrometres")
    shapes, own, for_cards = make(body, human, model)
    order = [c for c in standard_controls() if c in shapes]
    shapes = {c: shapes[c] for c in order}
    turns = {c: body.turns(m) for c, m in shapes.items()}
    # The cards' bindings are read from the build's own shapes, so once:
    # a file this step has written keeps them in its record.
    marked_before = (armature(model).get("extras") or {}).get(MARK)
    stored = data["face"].get("cards")
    bindings = {}
    for part in CARDS:
        if stored and part in stored:
            bindings[part] = unpack(stored[part])
            continue
        if marked_before:
            raise SystemExit(f"{DATA} has no binding for {part}, and {PARTS} has this step's shapes: build again")
        near, shares, worst = binding(model, part, body)
        print(f"{part}: bound to the skin within {worst * 1000:.3f} mm")
        bindings[part] = (near, shares)
    made = write(model, BODY, shapes, turns)
    for part, (near, shares) in bindings.items():
        write(model, part, card_shapes(model, part, body, near, shares, {**shapes, **for_cards}, own))
    armature(model).setdefault("extras", {})[MARK] = VERSION
    model.write(parts)
    data["face"]["controls"] = sorted(made)
    data["face"]["cards"] = {part: pack(*bindings[part]) for part in CARDS}
    data["face"]["unmapped"] = list(UNMAPPED)
    with open(data_path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(data, f, indent=1)
    for name in made:
        print(f"{name}: up to {np.linalg.norm(shapes[name], axis=1).max() * 1000:.1f} mm")


def face_unit_control(human, control, rest):
    """A control as `face.expressions` makes it (a unit split across the
    face's middle where it says a side)."""
    left = face.left_weight(rest[:, 0])[:, None]
    total = np.zeros_like(rest)
    for name, weight, side in face.CONTROLS[control]:
        moves = human.unit(name) * weight
        total += moves * (left if side == "L" else (1 - left) if side == "R" else 1.0)
    return total


if __name__ == "__main__":
    main()
