---
date: 2026-12-25
---
- **Fieldstone's dark stones fixed** (`procedural` `floor_plan/wall_sides/relief/units.rs` `inset`): a traced stone's bevelled front was found by moving each side in and meeting neighbours, which on a side shorter than the bevel eats crossed over and folded the front (12 of Fieldstone's stones), so part of it faced the wall and drew black in every copy of the map. Sides eaten by the bevel are now dropped and close to a point (same corner count, so `frustum`'s sides still pair up). A test checks every traced unit's front is convex and inside its foot.
