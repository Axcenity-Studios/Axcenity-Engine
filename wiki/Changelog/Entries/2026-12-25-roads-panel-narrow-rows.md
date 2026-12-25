---
date: 2026-12-25
---
- **Roads panel rows stay inside a narrow panel** (`editor` `app/road_panel.rs` `panel_right`, `choices_cell`): rows of choices in the options grid measured their room to the panel's clip edge, which takes in its margin, so at 260 pt the panel drew 4 pt too wide. They now measure to the panel's own edge, noted each frame. Condition (New, Lightly used, Aged, Deteriorated) goes on rows of its own under its name when it doesn't fit beside it, as At junctions and Surface do, instead of running over Wear.
