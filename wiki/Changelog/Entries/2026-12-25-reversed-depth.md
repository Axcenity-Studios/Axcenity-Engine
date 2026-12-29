---
date: 2026-12-25
---
- **The camera's depth is reversed** (`render` `renderer/types.rs` `DEPTH_CLEAR`/`NEARER`, `lighting::reversed_depth`; [ADR-0070](../../Architecture/Architecture-Decisions/ADR-0070-The-Cameras-Depth-Is-Reversed.md)): 1 near, 0 far, tested with `Greater`, so a depth step 100 m off is about 0.01 mm, not 17 mm, and surfaces a few millimetres apart far off (a sign's face, a painted line) no longer flicker through each other. Every reader of the camera's depth follows (sky tests, depth pyramid and occlusion culling, TAA, FSR3, screen-space reflections, the depth start, biases); shadow maps are unchanged. Test `renderer/tests/far_depth.rs`. `docs/rendering/pipeline.md`.
