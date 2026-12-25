---
date: 2026-12-25
---
- **Floor plans: roof handles in the Scene view** (`editor` `viewport/floor_plan/roof_handles.rs`, `procedural` `floor_plan/drawn_roofs.rs` `roof_reach`, `roof_shapes.rs` `turned_ends`): a selected roof shows handles for its peak's Height, raising the whole roof (Base), its eaves' Overhang and, on a drawn roof, each corner and side (a click on a side adds a corner, Ctrl-click takes one away). A turn handle switches the new PlanRoof `RidgeTurned`, putting a four-cornered gable roof's ends on its long sides. `docs/editor/floor-plans.md`.
