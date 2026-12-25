---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Road Condition** (`procedural::wear_decals::Condition`, `asphalt_mix`; editor `road_panel.rs` `condition_choice`): New, Lightly used, Aged and Deteriorated set a road's Wear and TireWear in one choice and are read back from Wear, so nothing new is saved; Wear also picks the asphalt's mix of cracks, sealed cracks, patches and potholes, and lengthwise cracks start once a road is lightly used; past Wear 0.75 its places come closer (one every 4 units at 1, not 10). New kinds `PaintWear` (over a road's lines, `paint_wear`, past Wear 0.35) and `CrumbledEdge` (from `crack_lines`, past 0.7); fatigue cracking in runs when deteriorated; lengthwise cracks finer, paler, with gaps; skid marks straighter and fainter.
