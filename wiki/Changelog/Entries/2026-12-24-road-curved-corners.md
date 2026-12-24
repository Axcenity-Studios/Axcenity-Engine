---
date: 2026-12-24
---
- **Junction corners follow a curving side road** (`procedural` `junctions.rs` `both_curved`): a corner's arc is now its radius from both roads' real edges, so where a side road bends as it meets another, the arc leaves the side road's own edge instead of a straight line on from the mouth. That straight line left a sliver of ground and a sharp point at the corner of Paul's first road. `docs/architecture/splines.md`, corners on a curving side road.
