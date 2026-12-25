---
date: 2026-12-25
history: Splines and procedural: road crossings laid as a whole
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Road crossings from one outline** (`procedural` `crossings.rs`, `junctions.rs` `lay_crossing`, `roads.rs` `corner_pieces`, `arm_stop_pieces`, `core_pieces`, `cut_away_under`): where roads meet, the whole place is worked out at once from all its arms sorted by angle, for any number of roads. Each pair of neighbouring arms gets one rounded corner, every road's paint, edges and curbs stop at the outline they make, and the biggest road fills what no surface covers. A four-way of equal roads, or one where the biggest road ends among the others, is an all-way stop with stop lines on every side; a road ending just past a crossing is cut back to it; arms under 20° apart or a road laid along inside another are refused with the reason. Fixed on the way: a straight road crossing another lost its far side's surface (one long triangle cut across), slivers where several roads end at one spot, and a side road's corners falling far under the ground where several bigger roads blend into it (`paths.rs` `PavedBeside::grade`). Three roads drawn out from one spot now join. `docs/architecture/splines.md`, Junctions.
