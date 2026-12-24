---
date: 2026-12-24
by: Claude
---
- **Floor plans: a flashing collar round each skylight** (Paul's 2026-12-23 building realism list, item 6; `procedural` `floor_plan/skylights.rs` `FLASH_OUT`, `FLASH_UP`). Each PlanSkylight's curb gets eight `SkylightFlashing` sheets of metal in the roof's colour. Four lie on the slope out from the curb's faces (0.35 at the sill, 0.3 at the sides, 0.5 at the head), seated just into the slope's top. Four turn 0.15 up against the curb. The sill and head sheets run past the corners over the side sheets' reach, so no two sheets lie on each other. Test `a_skylight_cuts_its_hole_in_the_slope_and_sits_in_it_with_a_curb_and_glass`. `docs/editor/floor-plans.md`.
