---
date: 2026-12-24
by: Claude
---
- **Floor plans: fewer gutters and downspouts** (Paul 2026-12-24: "a ton of gutters placed everywhere"; `procedural` `floor_plan/roof_edges.rs` `GutterLayout`, PlanRoof `GutterLayout` Automatic / AtEveryEnd). Automatic, a new roof's, skips runs of eaves under 18 (about 6 m), so porches, small wings and bays get none, and puts one downspout per 34 of gutter (about 12 m), at spread corners on a hip. Roofs in files saved before it load as AtEveryEnd, the old gutter on every eave with a downspout at each end, through a load-time default in `project` `world_file.rs` (`OLDER_FILES_KEEP`) rather than a format bump. Tests in `floor_plan_gutter_layout_tests.rs`. `docs/editor/floor-plans.md`.
