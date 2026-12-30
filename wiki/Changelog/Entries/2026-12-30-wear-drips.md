---
date: 2026-12-30
---
- **Rain streaks hang under what drips** (`render` `aging.wgsl` `OPEN_WALL_STREAKS`, `procedural` `floor_plan/wear.rs`): the Weathering shader's grime streaks over open wall are a fifth as strong (a faint unevenness), as walls streak under what water drips from; floor plans' wear decals now also streak the wall from the gutter beside each downspout (`SPOUT_STREAKS`, `SPOUT_STREAK`; none where a roof has no gutters), and rust under a meter or AC disconnect is 1.1 times the box's width. Judged on stucco, brick and painted lap siding from the street. Test `streaks_hang_from_under_the_eave_beside_each_downspout_and_not_without_gutters`. `docs/rendering/weathering.md`.
