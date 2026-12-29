# `facecap`

- Face capture from a camera picture: tracker (478 points, head turn, Google's 52 weights), per-performer calibration and the solver onto `FACE_CONTROLS`. Plan, design and measurements: `docs/research/face-capture.md`; check solver changes against its Humanoid render table.
- The models are downloaded on first use (`models.rs`, pinned size + SHA-256), never committed. Tests that need them look in `AXCENITY_FACE_MODELS` and skip when it is unset.
- `take.rs` is the `.facetake` format: tracked points (or a depth camera's numbers) and the solved face per frame, never pictures.
- `live_link.rs` reads an iPhone's ARKit face from Epic's Live Link Face app (UDP) into the same `Solved`.
- Runs on the processor through `tract-tflite` (patched in `vendor/`). No camera, renderer or UI crates here.
