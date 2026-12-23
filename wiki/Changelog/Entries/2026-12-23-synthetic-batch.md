---
date: 2026-12-23
---
- **Seeded synthetic data batches** (editor `movie/synthetic.rs`, `axcenity-editor --synthetic <project> --config <file>.json`; engineering toolkit M8b). Renders N samples, each with a seeded environment preset, time of day, date and camera (the world's Cameras by path or tag, or a free camera in a box), written as a picture with its depth, normals, object IDs and JSON. **Decision:** each sample is a one-frame Render Movie job, so samples look exactly like movie frames (warm-up, weather, a Camera's lens) and no second render path is kept; picks use a SplitMix64 stream per sample, so the same seed gives the same set on every machine and adding samples keeps the earlier ones. `docs/editor/movie.md`.
