---
date: 2026-12-24
history: System inventory gains face capture (stage C1, the tracker)
pages: Architecture/System-Inventory
by: Claude
---
- **Face capture tracker** (`facecap`, `vendor/tract-tflite`): a new crate follows a face in camera pictures with Google's Face Landmarker models (downloaded on first use, pinned by size and SHA-256, never committed) run in pure Rust through `tract-tflite`, giving 478 points with irises, head turn and Google's 52 face weights. Matches Google's own runner to 0.03 % of the eye span on public-domain test video. **Decision:** accuracy will come from our own per-performer solver onto `FACE_CONTROLS` (stage C2), since Google's weights move by up to 0.5 with a pixel's shift of the crop. `docs/research/face-capture.md`.
