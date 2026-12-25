---
date: 2026-12-24
by: Claude
---
- **Floor plans: a belly band across each gable's foot** (Paul's 2026-12-23 building realism list, item 5; `procedural` `floor_plan/gables.rs` `belly_bands`, PlanRoof `BellyBand`, on). A `BellyBand` trim board (0.6 by 0.08, `TrimColor`) under a `BellyBandCap` runs across each gable end at the walls' top, over walls with an outside finish or Cladding, standing off by `cladding::outside_reach` (skin plus the finish's furthest relief, `Relief::out`, from the walls thread) so it lies on the siding's or bricks' faces, and runs on flush with the next wall's corner board at outside corners. Shed roofs' filled-up walls get one too. Tests in `floor_plan_belly_band_tests.rs`. `docs/editor/floor-plans.md`.
