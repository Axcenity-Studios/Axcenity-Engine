---
date: 2026-12-30
history: Lake and river banks get a clearly darker wet strip along the water and more small stones at the edge
pages: Engine-Systems/Terrain
by: Claude
---
- **A darker wet strip and more stones along inland banks** (`render/src/terrain.wgsl` `terrain_shore`, `editor/src/terrain_studio/presets.rs` `BANK_SHORE`, `scatter.rs` `BANK_STONES`). A wet shore soaks from 0.8 of its band down (was 0.4) and gathers water from half of it (was 0.22), so the strip along the water has a clear top edge and is clearly darker than the ground above; its film lies only below 0.12 of the band, right at the water, as a film over the whole band mirrored the sky at standing height and a wider band read paler instead of darker. Bank Mud is wet 0.8 units up (was 0.3). Bank Stones plant more stones, the small pebbles twice as often (Density 26, was 16). A ragged draw-back of the water's edge was tried and left out: the line people see is where the water meets the ground, which it didn't move, and it widened the pale shallows along the far edge. `docs/terrain.md`.
