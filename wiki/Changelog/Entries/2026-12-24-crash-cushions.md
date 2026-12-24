---
date: 2026-12-24
---
- **Crash cushions at concrete barrier ends** (`procedural` `road_props/cushions.rs`): TerrainPath `BarrierCushions` (`Enum.TerrainPathCushions` None, SandBarrels, CrashCushion) puts an attenuator before each concrete barrier end that oncoming traffic meets first (the run's start on the right edge, its end on the left, both ends of a median), which then doesn't flare: nine sand-filled barrels (914 mm, rows 3-3-2-1; 2-2-1 centred on a median) with ribbed lids, or a six-bay steel cushion of telescoping thrie-beam panels on diaphragms and ground rails with a rounded striped nose. `road_props/jersey.rs` `Run` now flares each end on its own (`flare_from`, `flare_to`). Roads panel: Barrier ends row. Behaviour: `docs/architecture/splines.md`.
