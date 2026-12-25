---
date: 2026-12-24
---
- **Floor Plan panel polish** (`editor` `app/plan_sheet.rs`, `app/plan_drawing.rs`, `app/floor_plan_panel.rs`, `app/wall_finishes.rs`; `procedural` `floor_plan/wall_sides.rs`), from Paul's 2026-12-24 review: a room's label starts at its clearest middle (away from walls, door swings, stairs and columns; `label_middle`), a label that fits stays inside its room instead of on a wall (`fitted`), the scale bar and the Grid box show their unit, Paint Walls, Baseboards and Crown are boxed switches, the picked step has an outline and the narrow step chips more room, and the default wall finish reads "Match house" ("Match room" on a wall). `docs/editor/floor-plans.md`.
