---
date: 2026-12-26
history: Splines and procedural: wheel tracks on dirt and gravel roads
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **Wheel tracks** (TerrainPath `WheelTracks`, off by default; procedural `paths/wheel_tracks.rs`): a Dirt Road or Gravel Road is worn into two ruts where the wheels run, 1.64 m apart and 0.5 m wide, with ragged edges that wander along the road, sunk by `Dip` and 0.07 m more, and the field's own ground and grass left between them, with bare patches here and there that don't repeat. Applying again wears it no further. Grass now also stands lower wherever its ground grows less of it (`grass_place.wgsl`, `GRASS_THIN_HEIGHT`). `docs/architecture/splines.md`, Wheel tracks; `docs/rendering/grass.md`.
