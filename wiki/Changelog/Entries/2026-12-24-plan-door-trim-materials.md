---
date: 2026-12-24
---
- **Floor plan doors and trims take material files** (`core` FloorPlan `TrimMaterialVariant`, PlanOpening `LeafMaterialVariant`; `procedural` `floor_plan::trim_look`, `openings.rs`, `finish.rs`; `editor` `app/plan_materials.rs`), from Paul's 2026-12-24 materials list: a Door row in the Floor Plan panel's Doors & Windows step and a Trim row in Finishes pick a material for the selected doors' leaves or the plan's frames, casings, sills, baseboards and crowns, one undo step each, Paint clearing it. The library's woods and brushed metals now run their grain up their maps, as the built-in Wood does, so upright pieces keep it and lying pieces (and baseboard and crown strips, newly) turn 90°; `turn_grain` turns a lying part still at 0 for the dropper.
