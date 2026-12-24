---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **A side road's mouth follows the slope of the road it joins** (`procedural` `paths.rs` `Bigger`, `PavedBeside::grade`; `roads.rs` `Bend`, `junction_pieces`): `meet_majors` brought a smaller road's line to the bigger road's height, but its pieces were level across, and its corners level at the mouth's height, so on an 8% slope a corner's far end stood 0.7 units under the bigger road's edge (road check scene: ground up to 0.6 over a plain junction's corner). Each point of the smaller road near the bigger one is now brought to the bigger road's height where it is, as much as its line is; Apply bends the ground under it the same way. Test `a_corner_meets_a_sloping_road_at_its_height_all_along_its_edge`. Road check: both junctions' through roads and the plain junction now show no ground over them.
