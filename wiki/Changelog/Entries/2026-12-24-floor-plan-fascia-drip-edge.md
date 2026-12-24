---
date: 2026-12-24
by: Claude
---
- **Floor plans: a drip edge over the fascia and a 5 inch gutter** (Paul's 2026-12-24 test-house review, item 2: the fascia's top corner jutted past the shingles; `procedural` `floor_plan/roof_edges.rs` `drip_edge`, `GUTTER`). Every fascia gets a `DripEdge` in the roof's colour: a flange tucked 0.01 under the roof's top, on over the fascia's top and 0.04 past its face, and a lip turned 0.12 down into the gutter. The roof's edge now shows over the gutter instead of the fascia's white top. The K-style gutter is 0.4 across and 0.28 deep (about 14 by 10 cm, a 5 inch gutter; was 0.6 by 0.3). Test `a_drip_edge_in_the_roofs_colour_laps_over_the_fascia_into_the_gutter`. `docs/editor/floor-plans.md`.
