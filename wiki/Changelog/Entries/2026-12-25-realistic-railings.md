---
date: 2026-12-25
history: Floor plans: railings built as a real porch railing
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Realistic railings** (Paul: "This railing looks very primitive and basic"): every floor plan railing (PlanRailing, stairs, landings, ramps, stairwell guards) is built by `floor_plan/railings/parts.rs` as a porch or deck railing is, at real sizes: a crowned cap rail on a sub-rail instead of a round pole, a 2x4 bottom rail 64 mm off the floor with a support block mid-span on level and sloping runs, 38 mm balusters spaced evenly between the posts' faces (PlanRailing `Spacing` default 0.39: 98 mm gaps), and posts with a base trim, collar and bevelled cap, turned square to their rails. Edges are eased, each piece's tone and grain differ a little, and the built-in Wood's grain runs along swept rails instead of round them. New piece names `BottomRail` and `Support` break like the rest. `docs/editor/floor-plans.md`, Stairs and PlanRailing.
