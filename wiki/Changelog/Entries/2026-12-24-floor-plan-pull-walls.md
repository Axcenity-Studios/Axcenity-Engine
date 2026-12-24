---
date: 2026-12-24
by: Claude
---
- **Pull takes a floor plan wall's own faces before Bake** (`procedural` `plan_faces.rs`, editor `viewport/pull.rs` `Target::PlanWall`, `app/pull.rs`): a wall's long side moves the wall along the way it faces and stretches the walls meeting it, its top sets its Height, a free end its length, one undo step each; the Floor Plan Select tool leaves the press to Pull while it's on. **Decision:** a wall's side moves the wall rather than thickening it (Thickness stays a plan setting), since resizing a room is what a plan wall is pulled for; `docs/editor/sketches.md` (On floor plans).
