---
date: 2026-12-25
history: Splines and procedural: turn arrows at intersections
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Turn arrows at intersections** (`procedural` `roads.rs` `turn_arrows`, `junctions.rs` `Turns`; editor intersection card, More options): each lane coming into a junction gets a pavement arrow saying where it can go, read from where the junction's other roads leave: the leftmost lane left, the rightmost right, the ones between straight on, two lanes each also straight on, a lone lane every way it can go. An Intersection's `TurnArrows` is Automatic (where two or more lanes come in), On or Off. The arrows are the road assets' `wear_decals::lane_arrow` markings, 6 m behind the stop line, aged with the road's Wear. `docs/architecture/splines.md`, Where roads meet.
