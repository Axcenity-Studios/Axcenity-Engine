---
date: 2026-12-30
---
- **Leaves deep in a crown glow against the sun** (`crown_sun_through` and `LEAF_PASS_ON` in `render/src/lighting.wgsl` and `shader.wgsl`, `LEAF_SUN_HUE`): the shadow maps see a whole crown as solid, so a leaf behind its sunward layer was lit as in full shade and a crown against the sun read near black-green. A leaf now gets the sun reaching the crown's edge toward it, less `LEAF_PASS_ON` (0.15) for each of the `CROWN_LEAF_LAYERS` (1.5) it crosses on the way, the item's box taken as a ball; sunlit clusters are yellower and shaded ones bluer by `LEAF_SUN_HUE`. Split out of PR 1935 with the plant shadow copies so it reaches main before the real-height trees. `docs/rendering/models.md`.
