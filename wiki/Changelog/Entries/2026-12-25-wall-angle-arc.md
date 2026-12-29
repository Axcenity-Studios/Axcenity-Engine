---
date: 2026-12-25
by: Claude
---
- **Drawn angle while drawing walls** (`editor` `viewport/angle_arc.rs`, `viewport/floor_plan.rs` `paint`): the Wall and Railing tools draw the angle at the corner a new line leaves from as an arc on the ground between it and the line before, with its degrees beside the arc, or a square corner mark at 90° (a first line's from the plan's X axis, a dashed leg). The ghost line's own label keeps only its length. `docs/editor/floor-plans.md`.
