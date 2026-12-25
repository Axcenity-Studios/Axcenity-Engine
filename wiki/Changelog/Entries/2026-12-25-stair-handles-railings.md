---
date: 2026-12-25
history: Selected stairs and ramps get width, bend, landing and swing handles; the Stairs, Ramp and Porch tools pick a railing as they place
pages: Architecture/Splines-and-Procedural
by: Claude
---
- **Stair handles and railings at creation** (editor `viewport/floor_plan/stair_handles.rs`, `app/stair_handles.rs`, `app/new_railings.rs`): width arrows, a bend dot, a ramp landing's up arrow and a foot ring on a selected flight or ramp piece, in the shared handle shapes, each taking a typed value once clicked; the shared ghost's label counts the stairs' steps and treads, and treads under 10 in show a red warning under it (`Ghost::warning`); a Railing row of pictured cards (None or a `PlanRailingStyle`) in the Stairs, Ramp and Porch tools; PlanPorch gains `RailingStyle`. **Decision:** a bend is two pieces joined at a point, as runs of flights and ramps already are, so no new class or property; a flight's top keeps main's own height handle (`Drag::StairTop`), redrawn as the shared arrow, instead of a second one; too-steep stairs are warned of, not refused (the ghost's red verdict refuses), since the Code Checks already flag them and short flights are drawn on purpose. `docs/editor/floor-plans.md`.
