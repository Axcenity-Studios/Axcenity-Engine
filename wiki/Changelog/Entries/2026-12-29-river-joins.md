---
date: 2026-12-29
history: Terrain: a river meeting a lake or another river keeps its width
pages: Engine-Systems/Terrain
by: Claude
---
- **Rivers that meet water** (`terrain::river`, `RiverPlan::head`, `water_near`): a river drawn out of a lake, into one, or onto another river keeps its full width where they meet, spreading a little, and its water meets the other at that water's level with no step. An end at a shore counts too, not only one clicked in the water. Before, a river drawn into a painted lake that stood higher than the river's other end treated the lake end as its spring, so it narrowed to a thread at the shore and touched the lake at a point. Tests `out_of_a_lake_it_starts_at_full_width_and_at_the_lakes_level`, `an_end_beside_a_lake_joins_it`, `a_river_drawn_into_another_meets_it_at_its_level`.
