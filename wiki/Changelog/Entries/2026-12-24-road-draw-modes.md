---
date: 2026-12-24
history: Splines and procedural: road drawing modes and snapping
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Road drawing modes and snapping** (`editor` `viewport/road_draw.rs`, `viewport/road.rs`, `app/road_panel.rs`, `app/roads.rs`): the Roads panel picks how the Draw Road tool draws: Line (clicks), Curve (two clicks a stretch: where it bends towards, then its end), Freehand (drag, let go to finish) or Grid (two corners: a ring road with rounded corners and streets across it, every street its own road, one undo step). The next point snaps to a road's end, onto a road (a junction in one click), parallel to a road nearby and to whole turns, each with a box under Snap to, all on by default, and a mark at the mouse says which. `docs/architecture/splines.md`, Drawing roads.
