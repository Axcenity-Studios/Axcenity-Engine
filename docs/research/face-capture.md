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

## Stages

| Stage | What | State |
| --- | --- | --- |
| C1 | `facecap` crate: model download, face finder, 478 points, head pose, Google's weights; checked against Google's own runner | Built |
| C2 | Per-performer calibration, region solver onto `FACE_CONTROLS`, blinks, gaze, lip seal, filters, lost face | Next |
| C3 | Editor: Face source in the Mocap view, camera, live preview, calibration prompts, record `.facetake`, bake to clips | |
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
