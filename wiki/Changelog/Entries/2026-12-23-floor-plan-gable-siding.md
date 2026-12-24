---
date: 2026-12-23
by: Claude
---
- **Floor plans: gables take the outside walls' cladding** (Paul 2026-12-23 hand test, building realism item 5; `procedural` `floor_plan/gables.rs` `gable_look`, called from one line in `roofs.rs`). A gable end was always drawn in the wall's own material, so a sided or brick house had a plain triangle above its eaves. Gables and a shed roof's side walls are now drawn in the plan's cladding when it has one. The belly band, corner boards and quoins come next, in the same file.
