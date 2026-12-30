---
date: 2026-12-30
---
- **Ray traced GI at Medium traces 48 probes a frame at rest** (`RayTracedGlobalIllumination::probes_traced_at_rest`, `renderer/ray_gi.rs`): once every camera probe in the cache has been traced where it stands, 48 rather than 64, and 64 again as soon as one waits. Lit changes settle a few frames slower; a run into a house is the same as before. `AXCENITY_GI_FULL_TRACE_AT_REST=1` traces 64 always. See `docs/rendering/ray-tracing.md`.
