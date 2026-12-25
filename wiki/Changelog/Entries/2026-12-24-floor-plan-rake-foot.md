---
date: 2026-12-24
by: Claude
---
- **Floor plans: the rake's foot closes cleanly** (`procedural` `floor_plan/roof_edges.rs`). At a gable's rake an open run's `DripEdge` stops at the rake line, and past it only `drip_lip` (its cap over the fascia and its lip) runs on with the fascia, so the flange up the roof no longer climbs out through the rake board's foot (seen in the GPU render of the belly band house). A Boxed eave's box past the gable gets an `EaveReturn` back board along the eave wall's face to the gable wall, so the return no longer hangs loose beside the corner. Test `at_a_gables_rake_the_drip_edge_stops_under_the_rake_board_and_the_eave_box_closes`. `docs/editor/floor-plans.md`.
