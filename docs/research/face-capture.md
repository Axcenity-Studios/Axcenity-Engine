# Face capture from a webcam or phone

Paul's ask (2026-12-24): reliable face capture from a phone or webcam that
maps every facial feature onto a character realistically. Plan document:
https://claude.ai/artifact/FwArKJiATDotGDAjAfhrmt (stages C1 to C5 below).

## Decisions

- **Tracker:** Google's MediaPipe Face Landmarker (`face_landmarker.task`,
  version 1, half-size weights; Apache-2.0 per its model cards): a
  128 × 128 face finder, a 256 × 256 face points model (478 points, both
  irises included) and a face weights model (52 ARKit-named weights from
  146 of the points). It is downloaded on first use from Google's own
  storage with a pinned size and SHA-256 (`crates/facecap/src/models.rs`)
  and never committed to any of our repositories.
- **Runtime:** `tract-tflite` 0.23.12 (MIT OR Apache-2.0), pure Rust on the
  processor: no CUDA, no graphics driver, no C library. One fix in
  `vendor/tract-tflite` so the weights model loads (vendor/README.md).
- **Not taken:** DECA, EMOCA, SMIRK and SPECTRE (research-only licences or
  FLAME), NVIDIA Audio2Face and Maxine (CUDA), OpenSeeFace (68 points),
  Phiz (GPL-3.0).
- **Accuracy comes from our own solver (C2), not Google's 52 weights.**
  The weights move by up to 0.5 when the crop around the face shifts by a
  pixel or two (measured below), so they are one input among several.
- **Sides are the performer's own** (a puppet, not a mirror; mirror is an
  option). Google's weights use the same sides as Apple's: closing the eye
  on the picture's left, the performer's right, raises `eyeBlinkRight`.

## Stages

| Stage | What | State |
| --- | --- | --- |
| C1 | `facecap` crate: model download, face finder, 478 points, head pose, Google's weights; checked against Google's own runner | Built |
| C2 | Per-performer calibration, solver onto `FACE_CONTROLS`, blinks, gaze, lip seal, filters, lost face | Built |
| C3 | Editor: Face source in the Mocap view, camera, live preview, calibration prompts, record `.facetake`, bake to clips | Next |
| C4 | iPhone depth camera through Live Link Face's network stream, same calibration, side-by-side compare tool | |
| C5 | Paul's check on the Fedora PC: webcam, Pixel as USB webcam, iPhone; webcam against depth on the same Live Link Face video | |

## C1 measurements (2026-12-24, cloud, one 2.1 GHz Xeon core)

Test pictures: 80 frames of two public-domain US government weekly
addresses (Hugging Face dataset `masawho/obama-face-videos`, 1, 6), 14 of
them a title card with no face. Google's results come from the
`mediapipe` 1.5.0 Python package on the same files
(`scripts/face-capture/reference.py`), ours from the `facecap-track`
example, set side by side by `scripts/face-capture/compare.py`.

| Check | Result |
| --- | --- |
| Faces found | 66 of 66, none on the 14 title cards (same as Google) |
| Face finder key points | Same to 0.1 px; boxes within 1.4 px (Google rounds its boxes to whole pixels) |
| 478 points, picture by picture | Mean 0.03 % of the eye span apart (about 0.03 px), worst picture 0.08 % |
| Depth of the points | Mean 0.18 % of the eye span apart |
| Google's 52 weights | Median largest difference 0.003, worst 0.026 |
| Head turn against Google's matrix | Within about 2° (ours fits without perspective; Google's assumes a camera) |
| Models alone, same input | Points within 0.0002 px, weights exact (tract against Google's LiteRT) |
| Time per picture | Face finder 3 ms, points 37 ms, weights 1.5 ms |

Following a face from frame to frame (90 frames in a row) instead of
finding it in each: ours against Google's video mode is 0.92 % of the eye
span apart, weights median 0.056; Google's own picture mode against its own
video mode is 1.33 % and weights up to 0.50 apart. The crop's place moves the
weights that much, so C2 steadies the crop and solves from the points.

What made the first try 0.7 % off: Google's runner maps a crop's pixel
corners, not centres, onto the picture (an affine warp over pixel indices),
which moved a 1280-pixel picture's face finder about 4 pixels.

## C2: calibration and solver

`calibrate.rs`, `solve.rs`, `measure.rs`, `filter.rs`.

- **Signals.** Each picture gives 19 measures of the face's own shape, taken
  after the head's turn is fitted out (`Measures`: lid gaps over eye width,
  brow heights, the jaw's drop, the mouth's corners against the nose's
  base, mouth width, lip thickness, the irises), and Google's 52 weights.
  Brows and corners are measured against the face, not the eye's corners
  or the lips' middle: a closing eye moves its corners, and an open jaw
  drops the lips' middle (both read as raised brows or a smile before).
- **Calibration.** The performer holds a neutral face, then 15 prompted
  faces (eyes closed, eyes wide, brows up, frown, worry, smile, jaw open,
  pucker, wide mouth, sad, mouth left and right, lips pressed, cheeks
  puffed, sneer), 2.5 s each, keeping the median of the settled last
  second; then turns the head slowly round for 8 s with a still face. The
  calibration saves as JSON (`Calibration`), by signal name.
- **Head turn drift.** The tracker sees a turned face a little differently
  (its depth is an estimate): on Humanoid, 25° of yaw moved the mouth
  sideways 0.35 cm and 12° of pitch the brows 0.25 cm with a still face.
  The head-turning step fits each signal's drift as a curve in yaw and
  pitch and takes it out of every picture (`TurnDrift`).
- **Solver.** Each prompt becomes moves, split by area (eyes, brows, mouth)
  and half (right, left; middle signals shared). A smile is a mouth move
  and an eye move (squint and raised cheek) on each side. Every picture is
  fitted as a mix of all moves at once, each 0 to 1.3 (box-bounded least
  squares, signals weighted by their noise, a prior of 6 holding weak
  moves back), so moves compete: the jaw move explains the corners an open
  jaw drops, and the smile isn't read from it. A move's amount drives its
  controls. Prompts not made, or made too small to tell from noise, use a
  typical face's move. Controls no prompt covers (upper and lower lip,
  corner pull, chin raise, lip rolls, narrow mouth, jaw forward) come from
  what Google's weights show beyond the fitted moves.
- **Google's weights count for less than the shape** (noise 0.2 against
  0.05 cm): they are far from proportional. On Humanoid, a half smile
  lifted the corners 70 % of the way and Google's smile weight 7 %.
- **Eyes.** Gaze from the irises against neutral, as degrees (eyeball
  radius 0.8 of the half eye width), held as a lid closes (the tracker's
  iris drops with the lid). The character's lids follow its eyes by
  themselves (`FaceRig::lids`), so the share of a blink or wide eye that
  the performer's own lids made by following their eyes is taken out.
- **Afterwards:** values under 0.15 read as 0 (the rest stretched back to
  0 to 1); One Euro smoothing per area (eyes barely held back, so a
  five-picture blink keeps its depth); lips count as sealed within 0.08 cm
  of the neutral gap (and the lower lip then stays up); a lost face holds
  0.4 s, then eases to neutral over 0.8 s.
- **Steady crop.** The points model's crop stays put until the face moves
  3 % of its size or turns 0.03 rad (`TrackerOptions::steady`).

### C2 measurements (2026-12-25, cloud)

Known faces: 60 Blender renders of Humanoid with 2 to 4 random controls
(0.3 to 1, one side or both), 40 of them with the head turned (yaw up to
25°, pitch 12°, roll 8°), calibrated from 16 prompt renders and 30
head-turn renders. Mean error per control and picture, over the 41
controls Humanoid has (lower is better):

| Method | Facing | Turned | Error on a control that moved | False move on one that didn't |
| --- | --- | --- | --- | --- |
| Nothing (every control 0) | 0.046 | 0.056 | 0.63 | 0 |
| Google's weights through `arkit.face.json`, less neutral | 0.054 | 0.065 | 0.54 | 0.018 |
| Ours, neutral only | 0.056 | 0.079 | 0.49 | 0.033 |
| Ours, prompts but no head-turn step | 0.041 | 0.073 | 0.47 | 0.025 |
| Ours, full calibration | **0.040** | **0.059** | **0.47** | **0.014** |

To run it again (about 8 minutes for the 114 renders on two cores):
`scripts/face-capture/humanoid_spec.py <dir>`, then `humanoid_render.py`
in a Python with `bpy` (Blender as a module), then
`cargo run --release -p axcenity-facecap --example facecap-track --
<models> <dir>/out <result.json> --calibration <dir>/prompts.json` (also
`prompts-no-turn.json`, `prompts-neutral.json`), then `humanoid_score.py`.
Renders stay out of git.

Found of the true amount, by control (full calibration): Jaw_Open 98 %,
Mouth_Press 94 %, eye turns sideways 83 %, Mouth_Pucker 77 %, Blink 74 %,
Mouth_Wide 72 %, Mouth_Smile 41 %, brows 16 to 41 %, eyes up 29 % and down
9 %, Eye_Wide 10 %, squint and cheek 5 to 7 %, and 0 % for sneer, puff,
narrow mouth, corner pull, chin raise and the lip raises. Those last ones
barely change Google's points or weights on Humanoid at all (each prompt
render moved its signals less than a still face's noise), so on this
character no webcam solver could find them; Humanoid's shapes are also
gentler than a real face's. The real check is a person: C5 records Paul
with Live Link Face on the iPhone (Apple's depth camera gives its own 52
weights) and solves the same video as a webcam.

Test video (40 s of a public-domain address, followed picture to picture,
neutral from the first 2 s): a still face's controls change by a median
0.0000 a picture (95th percentile 0.04); 18 blinks found by the lid gap,
13 of them read over half closed (11 smoothed), and the blink controls
average 0.001 between blinks. Eyes looking back at the camera while the
head turns read as eye turns against the head, as they are.

Not yet: eyes up and down read short (the tracker's iris barely moves up
and down under the lids); the head-turn step is fitted on yaw and pitch,
not roll; tongue isn't tracked.
