---
date: 2026-12-25
by: Claude
---
- **Floor plan corners keep their angles to edit after drawing, and plan Select picks by Vertex, Edge or Face** (`editor` `viewport/floor_plan/corner_edit.rs`, `app/plan_pick.rs`, `viewport/angle_arc.rs` `hit_area`, `paint_with`): a corner clicked with Vertex shows each neighbouring pair's angle and every line's length; drag an arc or type a number to turn the moving line (the one clicked, else the one drawn last, drawn orange), type a length to grow it, and every end joined at its far end follows in one undo step (`PlanAction::SetPoints`). Edge drags whole walls and types a selected wall's length; Face is the Pull tool on wall faces. Floor plan tools now draw and drag freely with Shift only (`free_key`), leaving Ctrl for copy (shared tool rule 7). `docs/editor/floor-plans.md`.
