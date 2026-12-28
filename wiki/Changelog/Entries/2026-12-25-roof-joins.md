---
date: 2026-12-25
---
- **Floor plans: roofs that meet join cleanly** (`procedural` `floor_plan/roof_joins.rs`, hooks in `roofs.rs`, `roof_shapes.rs` `gable_edges`, `roof_faces.rs` shed side): a roof's edge with another roof of the same base beyond carries on into it until under its slopes; both roofs' slab tops are cut where they're inside the other, so they meet in flashed valleys. A lower roof that can climb to a taller wall with a higher roof beyond rises to it, as does one meeting another's gable wall (`Roof::against`, an end on every shape, stopping at the wall's face), flashed up the wall. Gutters, downspouts, boards, swept trims and gable ends inside another roof are cut away. `docs/editor/floor-plans.md`.
