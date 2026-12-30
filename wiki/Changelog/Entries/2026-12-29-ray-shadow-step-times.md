---
date: 2026-12-29
---
- **Ray traced shadows timed step by step** (`render` `renderer/gpu_timer.rs` `RayShadowStep`, `ray_shadows.rs`): `AXCENITY_RAY_STEP_TIMES` now also stamps ray traced shadows' steps (sun and lamp rays, the fog's air in a pass of its own, filling, smoothing), shown by `--bench` as `Ray traced shadows: <step>`. With the owner's settings and hardware ray tracing on, ray traced shadows are the biggest pass (5.5 ms of a 17.5 ms frame at 1080p, 2026-12-29), and the far-cut-outs and fewer-far-rays experiments saved nothing, so the split comes first. `docs/rendering/ray-tracing.md`.
