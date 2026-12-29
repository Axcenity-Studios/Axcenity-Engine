---
date: 2026-12-25
history: Floor plans: fences and gates that follow the ground
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Fences and gates** (Paul's 2026-12-25 missing architecture assets, building list item 9): a new **PlanFence** (Start, End, `Style`, `Height`, `Slope`, `Gate`, `GateAt`, Material, MaterialVariant, Color) and a **Fence** tool in the Floor Plan panel's Porch & Beams step and the ribbon. `floor_plan/fences.rs` builds Picket, Privacy, Ranch, SplitRail and Metal fences at real lumber sizes: posts at the ends, turns and evenly between no more than a bay apart (8 ft, 10 ft for split rail, 6 ft for metal), buried into the ground under them; rails that follow the slope from post to post or level bays that step down it; walk and drive gates on heavier gate posts with strap hinges and a latch. Fences that meet share a post. Pieces of one size and tone share one model. `fence_along(path, ground, look, openings)` and `gate_between` are public for roadside fences and rural gates. `docs/editor/floor-plans.md`, PlanFence.
