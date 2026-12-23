---
date: 2026-12-23
---
- **Floor plan foundations reach the terrain on a slope** (new `procedural` `floor_plan/grade.rs` `Grade`; `floor_plan/foundation.rs`; `lib.rs` `plan_entry`, `make_plan_item`; FloorPlan `FoundationBelowGround`; Paul 2026-12-23 building realism list, item 1). The Workspace's terrains are sampled on a grid round each plan once an update, in heights from its floor, and hashed with the plan's inputs, so a house is made again only when the ground under it changes. The footing's underside goes `FoundationBelowGround` (2) under the lowest ground under it, so the downhill corners never float. Only terrain counts, not a part laid as ground. `docs/editor/floor-plans.md`.
