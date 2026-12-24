---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **A side road's mouth follows the slope of the road it joins** (`procedural` `paths.rs` `Bigger`, `PavedBeside::grade`; `roads.rs` `Bend`, `junction_pieces`): `meet_majors` brought a smaller road's line to the bigger road's height, but its pieces were level across, and its corners level at the mouth's height, so on an 8% slope a corner's far end stood 0.7 units under the bigger road's edge (road check scene: ground up to 0.6 over a plain junction's corner). Each point of the smaller road near the bigger one is now brought to the bigger road's height where it is, as much as its line is; Apply bends the ground under it the same way. Test `a_corner_meets_a_sloping_road_at_its_height_all_along_its_edge`. Road check: both junctions' through roads and the plain junction now show no ground over them.
- **Roads at a junction leave each other's ground alone** (`procedural` `paths.rs` `PavedBeside::smaller`/`left_to_smaller`, `road_line_held`): a bigger road's Apply now leaves a smaller road's strip and corners to it, and a road that reads its own ground by a junction reads it as it was before meeting the bigger road (undoing `meet_majors`' blend) and keeps it unsmoothed. Re-applying a side road moved it by up to 0.43 units by the junction; now under 0.1, less each time (`applying_a_side_road_leaves_the_height_of_the_road_it_joins_alone`).
