---
date: 2026-12-24
by: Claude
---
- **Floor plans: Fewer Gutters for saved houses** (`editor` `app/plan_gutters.rs`). While any roof in a building still has the older `AtEveryEnd` gutter layout (as roofs saved before `GutterLayout` load), the Floor Plan panel's Roof step shows Fewer Gutters after Covering; it sets every such roof in the building, each level's and wing's, to Automatic in one undo step. Test `fewer_gutters_lays_out_every_older_roof_in_the_house_in_one_step`. `docs/editor/floor-plans.md`.
