---
date: 2026-12-24
by: Claude
---
- **Sketch tools work on floor plans before Bake** (`procedural` `plan_sketches.rs`, `core` `spline::kept_in_generator`, editor `viewport/sketch/surface.rs`, `app/pull.rs`): a Sketch drawn on a wall or floor goes inside its PlanWall or PlanRoom, which keeps it when it remakes its pieces, follows the wall when it moves (kept in the wall's frame), and has its Cut Extrudes and SketchHoles cut the item's pieces live each time they're made (cut pieces become `:runtime/plancut<N>.glb` MeshParts with their name and look). Pull pushes a shape into a wall as a live cut, the Floor Plan Select tool no longer takes presses from the Sketch drawing tools, deleting a wall keeps its sketches in the plan, and Bake moves them into the baked Model. **Decision:** edits are stored as sketches tied to the item they were drawn on and reapplied every time the plan is remade, rather than requiring a Bake; `docs/editor/sketches.md` (On floor plans).
