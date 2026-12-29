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
- **iPhone depth camera: Epic's Live Link Face** (Paul, 2026-12-25): free
  and the usual app for it. Its licence isn't published online (the App
  Store's link is blank and its pages frame it for Unreal Engine), so Paul
  reads the in-app licence on the phone during C5 before games rely on
  it. The engine only reads the network stream it sends; nothing of Epic's
  is in our repositories.
- **Sides are the performer's own** (a puppet, not a mirror; mirror is an
  option). Google's weights use the same sides as Apple's: closing the eye
  on the picture's left, the performer's right, raises `eyeBlinkRight`.

## Stages

| Stage | What | State |
| --- | --- | --- |
| C1 | `facecap` crate: model download, face finder, 478 points, head pose, Google's weights; checked against Google's own runner | Built |
| C2 | Per-performer calibration, solver onto `FACE_CONTROLS`, blinks, gaze, lip seal, filters, lost face | Built |
| C3 | Editor: Face source in the Mocap view, camera, live preview, calibration prompts, record `.facetake`, bake to clips | Built (camera untested on hardware until C5) |
| C3b | A playing face take holds the parts it moves (`FaceState::captured`), and the face's life and speech step aside for them | Built |
| C4 | iPhone depth camera through Live Link Face's network stream: the Face camera's iPhone source, takes and clips as the webcam's | Built (no phone tried yet; a side-by-side compare tool waits for C5) |
| C5 | Paul's check on the Fedora PC: webcam, Pixel as USB webcam, iPhone; webcam against depth on the same Live Link Face video | Not yet run: the Face camera panel says so in a warning line until it is |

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

## C3: the editor's Face camera

**Camera** (`crates/camera`, `axcenity-camera`): lists cameras and gives
each new picture as RGB, keeping only the newest when the tracker is
slower than the camera. Linux talks to the kernel's video devices (V4L2)
itself: memory-mapped capture, Motion JPEG first (most webcams' only way
to send 720p at 30 a second; the standard Huffman tables are put back when
a camera leaves them out) and YUYV after it. That needs no C headers to
build: `nokhwa`'s Linux binding runs bindgen at build time, which needs
libclang and kernel headers. Windows (Media Foundation) and macOS
(AVFoundation) go through `nokhwa` 0.10 (Apache-2.0) with its own picture
decoding off; NV12, YUYV, Motion JPEG and raw RGB are turned into RGB by
`camera::convert`. macOS asks the person once for the camera. The Windows
and macOS code is checked by cross-compiling (clippy, no warnings); none
of the three has been run against a real camera yet (C5).

**Face camera in the Mocap view** (`editor/src/animation/mocap/face.rs`):
Headset or Face camera at the top of the panel. The face models download
once on a button press (3.8 MB from Google) into the editor's data folder
(`FaceCapture`), with the performer's calibration (`calibration.json`).
The camera and the tracker run on their own thread; the panel shows the
camera, how fast faces are tracked, and whether a face is found or small.
Calibrate walks through the prompts over the preview (each face held for
a couple of seconds, then a slow head turn), with Again for a face that
went wrong; Neutral face only is the quick way. The character copies the
face live in the preview: its face controls through a FaceControls of the
preview's own (so the face profile, eye bones, jaw and lids are as in
Play), and its neck and head through `anim::HeadTurn` (the neck takes 0.4
of the turn). Copy chooses eyes, gaze, brows, mouth and head; Mirror
swaps sides. The camera picture shows in a corner as a mirror, with the
face's points on it.

**Recording**: Record counts down three seconds; Stop solves the take
from its first frame with the calibration and options in use, and it
plays on the character until saved. Save writes
`assets/mocap/<name>.facetake` and `assets/animations/Mocap/<name>.anim.json`,
one undo step:

- the `.facetake` (`facecap::take`) holds what the tracker saw in each
  picture (478 points, Google's weights, head pose, crop) and the face
  solved from it, never a picture, so a take can be solved again when the
  solver improves;
- the clip keys each face control that moves on the FaceControls named
  `FaceControls` inside the character's body, and the neck and head bones,
  with keys the keys around them already make left out (0.01 for a
  control, 0.004 radians for a bone). It plays like any property clip
  and holds the parts it keys (C3b below).

Not yet: a face take can't be solved again from the editor (the file can);
calibrations are one per editor, not per performer; no timecode or sound
is recorded with a take.

## C3b: a take holds the face

A take's clip plays like any clip; what it keys tells the face what it
holds. The parts are the lids, the gaze, the brows, the mouth (with the
jaw, cheeks, nose and neck controls) and, when the clip also keys the head
or neck bone, the head. While it plays, the face's own blinks, glances,
brow drift, head follow and speech's mouth, brow and nod for those parts
stand aside; the lip sync keeps time underneath, and everything eases back
over 0.3 s when the clip stops or fades. The breath and body sway carry on.
How it works: [animation](../rendering/animation.md) ("Performances hold
the face").

No script method: a game plays a take with an Animation like any clip. A
script that drives the face from a live feed (C4) would need one; that
waits until there is such a feed.

## C4: the iPhone depth camera

The Face camera's **iPhone depth camera** source listens on UDP port
11111 for Epic's Live Link Face app (Live Link (ARKit) mode, with this
computer's address added as a target in its Live Link settings; the panel
shows the address). `facecap::live_link` reads each packet (version 6:
the phone's id and subject name, frame number and rate, then 61
big-endian floats: ARKit's 52 weights in the app's order, the head's yaw,
pitch and roll, and each eye's; a little-endian sender is told apart
because a weight read the wrong way round is huge or vanishingly small),
and `Receiver` keeps the newest frame.

There is no walk-through: ARKit already fits each face, so the only
calibration is the performer's **resting face** (1.5 s held still,
averaged; saved as `phone-neutral.json` beside the webcam's calibration).
`live_link::solve` gives the same `Solved` as the webcam's solver: each
control is the mean of its ARKit weights counted from the resting face
(`(v - rest) / (1 - rest)`; Brow_Raise from the outer brow, Brow_Inward
from the inner, Lip_Corner_Pull from the dimple, Chin_Raise from the lower
shrug, Mouth_Narrow from the funnel, Tongue_Out from the tongue, which the
webcam can't see), the eyes' turn from the look weights over the face
profile's look limits, the lips sealed while the jaw's opening is within
0.05 of ARKit's lips-together weight, and the head's turn from where it
rested.

Takes are format 2: a depth take keeps the resting face in its header
and, per frame, the time and the 61 numbers (not the webcam's points), so
it can be solved again (Mirror). Clips are made the same way as a
webcam's.

**To check on a phone (C5):** the head's yaw, pitch and roll are read as
radians, turning toward the performer's left, down and toward the left
shoulder; neither the unit nor the signs is confirmed. Then the
side-by-side: the webcam against the depth camera on the same
performance.
