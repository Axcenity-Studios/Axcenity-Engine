---
date: 2026-12-25
---
- **Floor plans: a gable's inside face takes the room's finish** (`procedural` `floor_plan/roofs.rs` `gable_triangles`, `gables.rs` `gable_inside_look`): each gable end (and a shed roof's filled-up wall) is two halves; the outer one keeps the wall's outside finish, the inner one (`GableInside`) the inside finish of the wall for the room under it, else the room's WallPaint, else the wall's own material, so a room open to its roof no longer shows brick or siding up its gable. `docs/editor/floor-plans.md`.
