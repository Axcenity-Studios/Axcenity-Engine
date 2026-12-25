---
date: 2026-12-25
history: Floor plans: garden walls
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---

- **Garden walls** (building gap list item 9): PlanFence `Style` BrickWall, StoneWall and StuccoWall, built by `floor_plan/fences/garden_walls.rs` on the fence's runs, slopes and gates. Each face is laid by `wall_sides::face_finish` in the Red brick, Fieldstone or Stucco wall finish, so the bricks and stones stand out of the mortar as on a house wall and line up with the texture; piers are four thin face shells meeting at their corners. Brick: one brick thick, 1.5 brick piers, double tile creasing and brick on edge coping, stone caps, stone balls on gate piers, a boarded gate. Stone: 18 inches thick, cope stones on edge (cock and hen), stone piers only at ends, turns and gates, a five-bar gate. Stucco: rendered block, pilasters, a precast cap, an ornamental metal gate. A wall's foot is a straight line under the ground all along each bay. `docs/editor/floor-plans.md`, PlanFence.
- **Red brick wall finish at real size**: the Brick finish (houses and garden walls) was ambientCG Bricks059, whose bricks were about 246 x 44 mm (5.6 to 1). `bake.py` `standard_brick` now lays 215 x 65 mm bricks with 10 mm joints in running bond, each face cut from a whole brick of ambientCG Bricks101 and its darkest and palest brought most of the way to the rest; `brick_units.json` is its rectangles. Garden wall copings are cut from the finish's own bricks and stones, the gate pier balls are smooth, cope stones are rough, and a pier's foot goes under the lowest ground at its corners.
