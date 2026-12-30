---
date: 2026-12-30
history: Lake and river banks get a darker wet strip, an uneven waterline and more small stones at the edge
pages: Engine-Systems/Terrain, Engine-Systems/Rendering
by: Claude
---
- **A wet strip, an uneven edge and stones along inland banks** (`render/src/terrain.wgsl` `terrain_shore`, `render/src/water.wgsl` `WATERLINE_RAGGED`, `editor/src/terrain_studio/presets.rs` `BANK_SHORE`, `scatter.rs` `BANK_STONES`). A wet shore's film now covers only its wet part at the water (below 0.22 of the band), with the damp part above it darker but matte: with the film over the whole band, a wider band mirrored the sky at standing height and read paler instead of darker. Bank Mud is wet 0.8 units up (was 0.3). On still water (no swell) the edge the ground map gives draws back by up to 1.5 units across the ground, by a noise 3.3 units across and finer, so a lake's or river's waterline isn't one clean curve; seas keep the edge their surf draws. Bank Stones plant more stones, the small pebbles twice as often (Density 26, was 16). `docs/terrain.md`, `docs/rendering/water.md`.
