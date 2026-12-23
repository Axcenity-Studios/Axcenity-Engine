---
date: 2026-12-23
---
- **The Floor Plan panel draws the plan** (editor `app/plan_sheet.rs`, `app/plan_drawing.rs`; Paul 2026-12-23): a Drawing button shows the level being edited as a plan drawing, with walls cut through, door swings, windows, stairs with treads and an arrow up, ramps, railings, columns, beams and skylights, each room's name and floor area (the takeoff's), dimensions round the outside faces and the whole width and depth, a scale bar, and the level below faintly. Clicking selects what was clicked; double-clicking a room names it (its Name, one undo step). Walls and gaps are one mesh each with no soft edges, because egui's feathered convex fills leave a seam where two pieces meet. `docs/editor/floor-plans.md`.
