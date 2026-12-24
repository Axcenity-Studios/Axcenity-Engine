---
date: 2026-12-24
by: Claude
---
- **Floor plans: ridge caps follow both slopes with no daylight, and one eave frame** (Paul's 2026-12-24 roof edge audit, part 3; `procedural` `floor_plan/roof_creases.rs` `Crease::other`, `Creases::falls_beside`, `CAP_SEAT`; `floor_plan/roof_edges.rs` `EaveFrame`). Each crease now knows the faces on both sides of it, so a ridge or hip cap's wings are each as steep as the steepest slope on their side along the run (before, both used the first stretch's one face: daylight under a saltbox's gentle side), and the cap is seated 0.01 into the roof instead of floating 0.005 over it. Valley flashing does the same with the least steep slope per side. A pitched roof's slabs past the walls and all its eave trims come from one `EaveFrame` (moved out of `roofs.rs` `pitched_blocks`). Test `a_saltbox_ridge_caps_wings_follow_each_slope_with_no_daylight_under_them`. `docs/editor/floor-plans.md`.
