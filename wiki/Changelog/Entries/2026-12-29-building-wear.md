---
date: 2026-12-29
---
- **Wear on buildings** (`procedural` `floor_plan/wear.rs`, `make_plan_item`): under a Weathering, floor plan items make projected decals named Wear where real houses stain: streaks under sills and copings, rust under metal fixtures, lint round a dryer vent, soot on a chimney's top, splash at the foot of outside walls, salt on masonry. Strength from the Weathering's Age (grime, rust, damp); none without one. Pictures drawn in code and kept in memory (`:runtime/wear/`); Bake writes them into `assets/decals/wear/`. Building gap list group 7. `docs/rendering/weathering.md`.
