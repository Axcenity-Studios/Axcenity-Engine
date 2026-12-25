---
date: 2026-12-24
by: Claude
---
- **Floor plan snaps name the drawing under the plan**: a wall corner snapped to an end of a DXF underlay's line is labelled "Drawing corner" and one along its line "Drawing line", not "Part corner" and "Part edge" (`PlanInput::parts_end`, `SnapKind::DrawingCorner`/`DrawingEdge`). Found in the PC hand test of wall tracing over a drawing. `docs/editor/floor-plans.md`.
