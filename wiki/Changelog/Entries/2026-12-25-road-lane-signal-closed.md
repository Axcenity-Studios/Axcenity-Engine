---
date: 2026-12-25
---
- **Closed lanes on gantry lane signals** (`procedural` `road_props/gantry_signs.rs`): TerrainPath GantryClosedLanes ("R2, L1": R1 the lane next to the middle on the line's right, L1 on its left) turns those lanes' signals to a red LED X (piece GantrySignalClosedLights); every other lane keeps its green arrow. Scripts can set it to open and close lanes as a game runs. `road_props::closed_lanes` / `closed_lanes_text`; Roads panel Closed lanes row, a button per lane each way. GantryMessageBack gives the boards over the traffic coming back their own message (empty: GantryMessage); Roads panel Other way box. `docs/architecture/splines.md`.
