---
date: 2026-12-24
by: Claude
---
- **Floor plans: gutters and downspouts by hand** (Paul 2026-12-24: "can we make it to where we place them manually"; `core` classes PlanGutter and PlanDownspout, PlanRoofGutterLayout `ByHand`; `procedural` `floor_plan/roof_edges.rs` `ByHand`, `pieces`, `spot_by`, `gutters_laid_out`; `editor` `app/plan_gutters.rs`, `viewport/floor_plan/gutters.rs`, PlanTool Gutter and Downspout). The Roof step's Gutters row picks Automatic, By Hand or None. By hand, a roof hangs gutters only on eaves with a PlanGutter by them and downspouts at PlanDownspouts. Picking it, or using either tool, starts from what the roof hangs now, found by recording `Eaves::blocks` (`laid_out`). Clicks are matched at the eave's height, so they work in 3D. `docs/editor/floor-plans.md`.
