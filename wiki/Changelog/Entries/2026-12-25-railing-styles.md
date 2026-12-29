---
date: 2026-12-25
history: Floor plans: railing styles and a shared railing along a path
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Railing styles** (Paul wanted styles for stairs and railings): `floor_plan/railings/styles.rs` gives each `PlanRailingStyle` (Porch, Turned, Modern, Metal, Cable, Glass, Pipe) a kit of real-size parts: rail profiles, post sections, infill (square or turned balusters, pickets, cables, glass panes or a mid rail), the most between posts (8 ft wood and pipe, 6 ft metal, 5 ft glass, 4 ft cable) and finishes. PlanRailing `Style`, PlanStair and PlanRamp `RailingStyle`. Posts now stand at least every bay along long runs. Turned balusters of one height share one model (`make_plan_item` reuses a model for pieces sharing one solid). `railing_along(path, &RailingLook)` is the one railing for a path of points with floor heights: posts at its ends and plan turns, bending without one where only the slope changes, posts shared only at the same spot and height. `docs/editor/floor-plans.md`, Stairs and PlanRailing.
