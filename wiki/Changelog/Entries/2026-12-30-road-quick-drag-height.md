---
date: 2026-12-30
history: none
pages: none
by: Claude
---
- **A road point grabbed before the last drag's ground is in keeps its height** (editor `app/road_ground.rs` `Pressed`, `pressed_over_ground`, `over_ground_in`): its height over the ground is read in the world the pending drags were first pressed on (roads and ground agree there), or as its own pending drag kept it. Read in the live world, an unmoved point beside a moved one read about a unit under the ground (more once 2049 raised the ground behind sidewalks) and its drag left it there: three quick drags ended up to 2.3 units off (found by `road_ground_tests` on main after 2049). The height card over a dragged point says On the ground within `elevation::ON_GROUND_WITHIN`. `docs/architecture/splines.md`, Laid in the background.
