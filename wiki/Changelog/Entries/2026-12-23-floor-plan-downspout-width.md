---
date: 2026-12-23
by: Claude
---
- **Floor plans: downspouts keep their width all the way down** (Paul 2026-12-23 hand test; `procedural` `floor_plan/roof_edges.rs`). A downspout bends in toward the wall, goes straight down and kicks out again, so its path turns back on itself in plan. Swept with `up` overhead, the straight-down stretch had no sideways of its own and the stretches either side faced opposite ways, so the mitre at the foot averaged the pipe to a line and it tapered to a point. Its profile is now carried square to the one upright plane the whole pipe bends in (`Sweep::up` along the wall). Test: `eaves_get_a_fascia_a_gutter_on_it_and_downspouts_down_the_walls` checks the pipe is 0.3 across at its foot.
