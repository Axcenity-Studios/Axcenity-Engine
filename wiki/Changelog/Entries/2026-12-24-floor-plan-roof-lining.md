---
date: 2026-12-24
by: Claude
---
- **Floor plans: a painted lining under every roof slab** (Paul's 2026-12-24 roof edge audit, "shingles under the overhang"; `procedural` `floor_plan/roof_edges.rs` `line_undersides`, one call each in `roofs.rs` `roof_blocks` and `porches.rs`). A roof slab is one look on every face, and the boxed soffit only covers the eaves, so the covering showed under a gable's rake, under Open or Plain eaves and from inside. Each "Roof" slab now gets a `RoofLining` of painted boards (WoodPlanks in the trim colour) just under it, and the soffit and its end boards use the same look (`soffit_look`).
