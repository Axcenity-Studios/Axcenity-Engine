---
date: 2026-12-24
---
- **Cut-out meshes draw as clusters** (`assets` `model/clusters.rs` `build_keeping_outline`, `outline_locks`, `CUT_OUT_SAVING`; `render` `lighting.rs` `casters_in_views`, `virtual_geometry.rs` `plan_shadows`; cinematic assets CA3; `docs/rendering/virtual-geometry.md`): leaves and fences (`AlphaMode::Mask`) of 16,384 triangles or more get virtual geometry clusters whose every level keeps each leaf's outline (corners on open edges locked, no permissive or sloppy simplifying, which dropped 40,000 card triangles to 43), drawn and cast through the cut-out pipelines. One whose levels can't come down to 60% of its triangles (flat cards) keeps the plain levels.
