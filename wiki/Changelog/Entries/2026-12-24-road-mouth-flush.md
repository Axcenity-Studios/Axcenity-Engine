---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Side roads meet the bigger road flush** (`procedural` `roads.rs` `cut_away_under`, `junctions.rs` `Cuts::under`; Paul 2026-12-24 16:41Z road test): a side road's surface is now cut away along the bigger road's surface edge (its gutter's, with curbs), so the two meet at the same height. It used to sink 1 cm under from where its middle crossed the edge, so on a road coming in at an angle one side sank early and left a step. `docs/architecture/splines.md`.
