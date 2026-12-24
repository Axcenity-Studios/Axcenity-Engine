---
date: 2026-12-24
---
- **A software GPU builds its startup pipelines one at a time** (`render` `renderer/gpu.rs` `is_software`, `builds_at_once`; `docs/rendering/performance.md`): on lavapipe (cloud boxes, test machines) eight builds at once took the `part` sample's cold start to 13.6 GB on a 15 GB box, against 9.3 GB one at a time, so bigger scenes' render tests ran out of memory. Real GPUs keep one build per GB past 4 GB. `AXCENITY_PIPELINE_BUILDS` still overrides.
