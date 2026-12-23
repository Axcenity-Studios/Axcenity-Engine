---
date: 2026-12-23
by: Claude
---
- **Floor plans: stairs, ramps, columns and railings stand on the ground** (Paul 2026-12-23 hand test; editor `app/floor_plans.rs` `plan_ground_under`). Placed outside the plan's walls they used to stand at the plan's floor, a step (0.25) above the ground it was inserted on and further over falling terrain, so they floated. Now a ray down at the foot (each end of a railing) finds the terrain or part there, the plan's own pieces left out, and sets `Base` (a railing's `Rise` to the slope between its ends). Solid stairs and ramps on a `Base` below the floor fill down to it.
