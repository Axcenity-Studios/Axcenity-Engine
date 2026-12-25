# `facecap`

- Face capture from a camera picture: face finder, 478 face points with irises, head turn, Google's 52 face weights. Plan, stages and measurements: `docs/research/face-capture.md`.
- The models are downloaded on first use (`models.rs`, pinned size + SHA-256), never committed. Tests that need them look in `AXCENITY_FACE_MODELS` and skip when it is unset.
- Runs on the processor through `tract-tflite` (patched in `vendor/`). No camera, renderer or UI crates here.
