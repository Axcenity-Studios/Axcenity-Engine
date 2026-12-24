---
date: 2026-12-24
by: Claude
---
- **Three render tests brought up to date** (`crates/render/src/renderer/tests/`). The GPU limits report now checks `cluster_culling.wgsl`, `depth_pyramid.wgsl` and `eye_panel.wgsl`, which were added after it. The default snow shares are compared within a rounding step, since the crowns' share has been worked out from the open's since bare winter crowns let snow through. The translucent leaf test skips on a machine with no graphics adapter, as the other drawing tests do, instead of comparing two black pixels. No engine code changed.
