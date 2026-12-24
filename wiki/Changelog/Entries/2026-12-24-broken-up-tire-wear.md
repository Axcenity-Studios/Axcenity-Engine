---
date: 2026-12-24
history: none
pages: none
by: Claude
---
- **Tire wear on roads comes and goes** (`procedural` `wear_decals.rs` `wheel_paths`, `fewer_skids`; `wear_decals/markings.rs` `wheel_ruts`; TerrainPath `TireWear`): each wheel path wears in short uneven patches with plain road between (a lane's worn stretches run six pieces at most, spaced unevenly, each path patchy on its own and lighter), skid marks are rarer, and `TireWear` (0.5 by default; the road tool's Tire wear) scales both: wheel paths get `Wear × TireWear`, and only that share of skid marks is kept. Paul's 2026-12-24 road brief: "Eliminate excessive continuous tire streaking".
