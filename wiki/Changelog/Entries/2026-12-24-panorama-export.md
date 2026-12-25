---
date: 2026-12-24
---
- **360° panorama export** (editor `panorama.rs`, `app/panorama.rs`; render `Renderer::auto_exposure_now`): File ▸ Export ▸ Export 360° Panorama… draws six 90° views round the Scene View's camera on a thread, at the exposure the view shows, without lens effects, and samples them into a 4096 × 2048 equirectangular JPEG (with photo sphere XMP tags) or PNG. Also in the command palette. Tool comparison stage 5a. `docs/editor/panorama.md`.
